use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::model::{Alias, Entry, ErrorPolicy, Event, LogLine, Persisted, RunMode, SessionRecord, Settings, Trigger};
use crate::Sink;

const MAX_LOG_LINES: usize = 5000;

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

struct ProcHandle {
    child: Arc<Mutex<Child>>,
    pid: u32,
    /// Set when the user asks to stop: distinguishes "exited by itself".
    stop_requested: Arc<AtomicBool>,
}

/// Owns the entry list, the spawned processes and their captured output.
///
/// Lives behind an [`Arc`] because every spawned reader/monitor thread needs a
/// handle back to it. All process state is behind short-lived mutexes, so it is
/// safe to call from multiple threads (or async tasks).
pub struct Manager {
    entries: Mutex<Vec<Entry>>,
    aliases: Mutex<Vec<Alias>>,
    logs: Mutex<HashMap<String, Vec<LogLine>>>,
    procs: Mutex<HashMap<String, ProcHandle>>,
    /// Entries whose last run ended with an error (unexpected, non-zero exit).
    last_exits: Mutex<HashMap<String, Option<i32>>>,
    /// Error re-runs performed since the last manual start (per entry).
    rerun_progress: Mutex<HashMap<String, i32>>,
    sessions: Mutex<Vec<SessionRecord>>,
    session_logs: Mutex<HashMap<String, Vec<LogLine>>>,
    current_session: Mutex<HashMap<String, String>>, // entry_id -> session_id
    auto_switch_used: Mutex<std::collections::HashSet<String>>, // session_ids where fallback already attempted
    settings: Mutex<Settings>,
    config_path: PathBuf,
    seq: AtomicU64,
    sink: Sink,
}

impl Manager {
    /// Create a manager and load persisted state from `config_path`.
    pub fn new(sink: Sink, config_path: PathBuf) -> Arc<Self> {
        let manager = Arc::new(Self {
            entries: Mutex::new(Vec::new()),
            aliases: Mutex::new(Vec::new()),
            logs: Mutex::new(HashMap::new()),
            procs: Mutex::new(HashMap::new()),
            last_exits: Mutex::new(HashMap::new()),
            rerun_progress: Mutex::new(HashMap::new()),
            sessions: Mutex::new(Vec::new()),
            session_logs: Mutex::new(HashMap::new()),
            current_session: Mutex::new(HashMap::new()),
            auto_switch_used: Mutex::new(std::collections::HashSet::new()),
            settings: Mutex::new(Settings::default()),
            config_path,
            // Seed from the clock so sequence numbers stay unique across
            // service restarts (clients merge snapshots with live events).
            seq: AtomicU64::new(now_ms().saturating_mul(1000)),
            sink,
        });
        manager.load();
        manager
    }

    // -----------------------------------------------------------------
    // Events & logs
    // -----------------------------------------------------------------

    fn emit(&self, event: Event) {
        (self.sink)(event);
    }

    fn next_seq(&self) -> u64 {
        self.seq.fetch_add(1, Ordering::Relaxed) + 1
    }

    fn push_log(&self, id: &str, stream: &str, text: String) {
        let line = LogLine {
            seq: self.next_seq(),
            stream: stream.to_string(),
            text,
            ts: now_ms(),
        };
        if let Ok(mut logs) = self.logs.lock() {
            let buf = logs.entry(id.to_string()).or_default();
            if buf.len() >= MAX_LOG_LINES {
                let excess = buf.len() + 1 - MAX_LOG_LINES;
                buf.drain(0..excess);
            }
            buf.push(line.clone());
        }
        // Mirror into current session logs (if any)
        if let Ok(cur) = self.current_session.lock() {
            if let Some(sid) = cur.get(id).cloned() {
                drop(cur);
                if let Ok(mut slog) = self.session_logs.lock() {
                    let buf = slog.entry(sid).or_default();
                    if buf.len() >= MAX_LOG_LINES {
                        let excess = buf.len() + 1 - MAX_LOG_LINES;
                        buf.drain(0..excess);
                    }
                    buf.push(line.clone());
                }
            }
        }
        self.emit(Event::Log {
            id: id.to_string(),
            line,
        });
    }

    fn sys(&self, id: &str, text: String) {
        self.push_log(id, "sys", text);
    }

    pub fn logs(&self) -> HashMap<String, Vec<LogLine>> {
        self.logs.lock().map(|l| l.clone()).unwrap_or_default()
    }

    pub fn clear_logs(&self, id: &str) {
        if let Ok(mut logs) = self.logs.lock() {
            logs.remove(id);
        }
        self.sys(id, "log cleared".to_string());
    }

    fn new_session_id(&self) -> String {
        format!("run-{}-{}", now_ms(), self.next_seq())
    }

    pub fn sessions_for(&self, entry_id: &str) -> Vec<SessionRecord> {
        self.sessions
            .lock()
            .map(|s| {
                let mut v: Vec<SessionRecord> = s.iter().filter(|r| r.entry_id == entry_id).cloned().collect();
                v.sort_by(|a, b| b.started_at.cmp(&a.started_at));
                v
            })
            .unwrap_or_default()
    }

    pub fn session_logs(&self, session_id: &str) -> Vec<LogLine> {
        self.session_logs.lock().map(|m| m.get(session_id).cloned().unwrap_or_default()).unwrap_or_default()
    }

    pub fn sessions_for_entry_session(&self, session_id: &str) -> Option<SessionRecord> {
        self.sessions.lock().ok().and_then(|s| s.iter().find(|r| r.id == session_id).cloned())
    }

    pub fn set_provider_session_id(&self, session_id: &str, provider_session_id: &str) {
        if let Ok(mut sessions) = self.sessions.lock() {
            if let Some(s) = sessions.iter_mut().find(|s| s.id == session_id) {
                s.provider_session_id = Some(provider_session_id.to_string());
            }
        }
        self.save();
    }

    fn logs_indicate_model_issue(&self, entry_id: &str) -> bool {
        let logs = self.logs.lock().map(|m| m.get(entry_id).cloned().unwrap_or_default()).unwrap_or_default();
        let tail = logs.iter().rev().take(80).map(|l| l.text.to_lowercase()).collect::<Vec<_>>().join("\n");
        tail.contains("model unavailable")
            || tail.contains("model not found")
            || tail.contains("no available model")
            || tail.contains("insufficient")
            || tail.contains("quota")
            || tail.contains("rate limit")
            || tail.contains("tokens")
            || tail.contains("credit")
    }

    // -----------------------------------------------------------------
    // Persistence
    // -----------------------------------------------------------------

    fn load(&self) {
        let Ok(text) = std::fs::read_to_string(&self.config_path) else {
            return;
        };
        let Ok(persisted) = serde_json::from_str::<Persisted>(&text) else {
            return;
        };
        if let Ok(mut entries) = self.entries.lock() {
            *entries = persisted.entries;
        }
        if let Ok(mut aliases) = self.aliases.lock() {
            *aliases = persisted.aliases;
        }
        if let Ok(mut sessions) = self.sessions.lock() {
            *sessions = persisted.sessions;
        }
        if let Ok(mut settings) = self.settings.lock() {
            *settings = Settings {
                autostart: persisted.autostart,
                alias_active: persisted.alias_active,
                alias_command: if persisted.alias_command.trim().is_empty() {
                    "osu".to_string()
                } else {
                    persisted.alias_command
                },
            };
        }
    }

    pub fn save(&self) {
        let (autostart, alias_active, alias_command) = self
            .settings
            .lock()
            .map(|s| (s.autostart, s.alias_active, s.alias_command.clone()))
            .unwrap_or((true, false, "osu".to_string()));
        let persisted = Persisted {
            autostart,
            alias_active,
            alias_command,
            entries: self.entries.lock().map(|e| e.clone()).unwrap_or_default(),
            aliases: self.aliases.lock().map(|a| a.clone()).unwrap_or_default(),
            sessions: self.sessions.lock().map(|s| s.clone()).unwrap_or_default(),
        };
        if let Some(parent) = self.config_path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string_pretty(&persisted) {
            let _ = std::fs::write(&self.config_path, json);
        }
    }

    // -----------------------------------------------------------------
    // Entries
    // -----------------------------------------------------------------

    pub fn entries(&self) -> Vec<Entry> {
        self.entries.lock().map(|e| e.clone()).unwrap_or_default()
    }

    pub fn add_entry(&self, mut entry: Entry) -> Entry {
        entry.id = format!("e{}-{}", now_ms(), self.next_seq());
        entry.last_fired = None;
        if let Ok(mut entries) = self.entries.lock() {
            entries.push(entry.clone());
        }
        self.save();
        self.sys(&entry.id, "entry added".to_string());
        entry
    }

    pub fn update_entry(&self, entry: Entry) -> Result<(), String> {
        {
            let mut entries = self.entries.lock().map_err(|_| "state poisoned".to_string())?;
            let existing = entries
                .iter_mut()
                .find(|e| e.id == entry.id)
                .ok_or_else(|| "entry not found".to_string())?;
            *existing = entry;
        }
        self.save();
        Ok(())
    }

    pub fn reorder_entries(&self, ids: Vec<String>) -> Result<(), String> {
        let mut entries = self.entries.lock().map_err(|_| "state poisoned".to_string())?;
        let mut by_id: std::collections::HashMap<String, Entry> = entries.drain(..).map(|e| (e.id.clone(), e)).collect();
        let mut next = Vec::with_capacity(by_id.len());
        for id in ids {
            if let Some(e) = by_id.remove(&id) {
                next.push(e);
            }
        }
        // append any entries not included (safety)
        let mut rest: Vec<Entry> = by_id.into_values().collect();
        rest.sort_by(|a, b| a.id.cmp(&b.id));
        next.extend(rest);
        *entries = next;
        drop(entries);
        self.save();
        Ok(())
    }

    pub fn remove_entry(&self, id: &str) -> Result<(), String> {
        if self.is_running(id) {
            return Err("stop the process before removing it".into());
        }
        {
            let mut entries = self.entries.lock().map_err(|_| "state poisoned".to_string())?;
            let before = entries.len();
            entries.retain(|e| e.id != id);
            if entries.len() == before {
                return Err("entry not found".into());
            }
        }
        if let Ok(mut logs) = self.logs.lock() {
            logs.remove(id);
        }
        self.save();
        Ok(())
    }

    // -----------------------------------------------------------------
    // Aliases
    // -----------------------------------------------------------------

    pub fn aliases(&self) -> Vec<Alias> {
        self.aliases.lock().map(|a| a.clone()).unwrap_or_default()
    }

    pub fn add_alias(&self, mut alias: Alias) -> Result<Alias, String> {
        alias.normalize();
        if alias.name.is_empty() {
            return Err("alias name is required".into());
        }
        if alias.commands.is_empty() {
            return Err("at least one command is required".into());
        }
        for c in &alias.commands {
            if let Some(rule) = &c.rule {
                if rule.args.is_empty() {
                    return Err("alias rule must have at least one arg".into());
                }
                if rule.args.iter().any(|a| a.chars().any(char::is_whitespace)) {
                    return Err("alias rule args cannot contain whitespace".into());
                }
            }
        }
        if alias
            .name
            .chars()
            .any(|c| c.is_whitespace() || c == '/' || c == '\\')
        {
            return Err("alias name cannot contain spaces or slashes".into());
        }
        let mut aliases = self.aliases.lock().map_err(|_| "state poisoned".to_string())?;
        if aliases.iter().any(|a| a.name.eq_ignore_ascii_case(&alias.name)) {
            return Err("alias name already exists".into());
        }
        alias.id = format!("a{}-{}", now_ms(), self.next_seq());
        aliases.push(alias.clone());
        drop(aliases);
        self.save();
        Ok(alias)
    }

    pub fn update_alias(&self, mut alias: Alias) -> Result<(), String> {
        alias.normalize();
        if alias.name.is_empty() {
            return Err("alias name is required".into());
        }
        if alias.commands.is_empty() {
            return Err("at least one command is required".into());
        }
        for c in &alias.commands {
            if let Some(rule) = &c.rule {
                if rule.args.is_empty() {
                    return Err("alias rule must have at least one arg".into());
                }
                if rule.args.iter().any(|a| a.chars().any(char::is_whitespace)) {
                    return Err("alias rule args cannot contain whitespace".into());
                }
            }
        }
        if alias
            .name
            .chars()
            .any(|c| c.is_whitespace() || c == '/' || c == '\\')
        {
            return Err("alias name cannot contain spaces or slashes".into());
        }
        let mut aliases = self.aliases.lock().map_err(|_| "state poisoned".to_string())?;
        if aliases
            .iter()
            .any(|a| a.id != alias.id && a.name.eq_ignore_ascii_case(&alias.name))
        {
            return Err("alias name already exists".into());
        }
        let existing = aliases
            .iter_mut()
            .find(|a| a.id == alias.id)
            .ok_or_else(|| "alias not found".to_string())?;
        *existing = alias;
        drop(aliases);
        self.save();
        Ok(())
    }

    pub fn remove_alias(&self, id: &str) -> Result<(), String> {
        let mut aliases = self.aliases.lock().map_err(|_| "state poisoned".to_string())?;
        let before = aliases.len();
        aliases.retain(|a| a.id != id);
        if aliases.len() == before {
            return Err("alias not found".into());
        }
        drop(aliases);
        self.save();
        Ok(())
    }

    // -----------------------------------------------------------------
    // Settings
    // -----------------------------------------------------------------

    pub fn settings(&self) -> Settings {
        self.settings.lock().map(|s| s.clone()).unwrap_or_default()
    }

    pub fn set_settings(&self, settings: Settings) {
        if let Ok(mut s) = self.settings.lock() {
            *s = settings;
        }
        self.save();
    }

    // -----------------------------------------------------------------
    // Process lifecycle
    // -----------------------------------------------------------------

    pub fn is_running(&self, id: &str) -> bool {
        self.procs.lock().map(|p| p.contains_key(id)).unwrap_or(false)
    }

    pub fn running(&self) -> HashMap<String, bool> {
        self.procs
            .lock()
            .map(|p| p.keys().map(|k| (k.clone(), true)).collect())
            .unwrap_or_default()
    }

    /// Entries whose last run ended with an error (unexpected, non-zero exit).
    pub fn exits(&self) -> HashMap<String, Option<i32>> {
        self.last_exits
            .lock()
            .map(|e| e.clone())
            .unwrap_or_default()
    }

    /// Start one entry (user-initiated). Captured output is pushed through the
    /// sink line by line as it arrives.
    pub fn start(self: &Arc<Self>, id: &str) -> Result<(), String> {
        self.start_as(id, false)
    }

    /// Start one entry; `auto` marks starts that happen on their own (boot or
    /// schedule) so clients can treat them differently from user clicks.
    pub fn start_as(self: &Arc<Self>, id: &str, auto: bool) -> Result<(), String> {
        if self.is_running(id) {
            return Err("already running".into());
        }

        let entry = self
            .entries
            .lock()
            .map_err(|_| "state poisoned".to_string())?
            .iter()
            .find(|e| e.id == id)
            .cloned()
            .ok_or_else(|| "entry not found".to_string())?;

        if !entry.active && auto {
            return Err("entry is deactivated".into());
        }

        if !entry.dir.trim().is_empty() && !Path::new(entry.dir.trim()).is_dir() {
            return Err(format!("directory does not exist: {}", entry.dir));
        }

        let command = if entry.run_mode == RunMode::AgentPrompt {
            let agent_cli = entry.agent_cli.as_deref().unwrap_or("").trim().to_string();
            let prompt = entry.agent_prompt.as_deref().unwrap_or("").trim().to_string();
            if agent_cli.is_empty() {
                return Err("agent CLI is not set".into());
            }
            if prompt.is_empty() {
                return Err("prompt is empty".into());
            }
            let model = entry.agent_model.as_deref().unwrap_or("").trim();
            let effort = entry.agent_effort.as_deref().unwrap_or("").trim();
            let model = if model.eq_ignore_ascii_case("default") { "" } else { model };
            let effort = if effort.eq_ignore_ascii_case("default") { "" } else { effort };
            // Simple escaping for shell double-quoted strings (MVP; may be fragile).
            let escaped_prompt = prompt
                .replace('\\', "\\\\")
                .replace('"', "\\\"")
                .replace('\r', " ")
                .replace('\n', " ");
            let mut agent_cmd = match agent_cli.as_str() {
                "opencode" | "opencode2" => {
                    let bin = agent_cli.as_str();
                    let title = prompt
                        .chars()
                        .take(50)
                        .collect::<String>()
                        .replace('\\', " ")
                        .replace('"', "'")
                        .replace('\r', " ")
                        .replace('\n', " ");
                    let mut c = format!("{} run --title \"on-start-up: {}\"", bin, title);
                    if !model.is_empty() {
                        c.push_str(&format!(" --model \"{}\"", model.replace('"', "\\\"")));
                    }
                    // OpenCode CLI does not take a generic --effort flag in this integration.
                    c.push_str(&format!(" -- \"{}\"", escaped_prompt));
                    c
                }
                "claude" => {
                    let mut c = format!("claude -p \"{}\"", escaped_prompt);
                    if !model.is_empty() {
                        c.push_str(&format!(" --model \"{}\"", model.replace('"', "\\\"")));
                    }
                    if !effort.is_empty() {
                        c.push_str(&format!(" --effort \"{}\"", effort.replace('"', "\\\"")));
                    }
                    c
                }
                "codex" => {
                    let mut c = format!("codex exec \"{}\"", escaped_prompt);
                    if !model.is_empty() {
                        c.push_str(&format!(" --model \"{}\"", model.replace('"', "\\\"")));
                    }
                    if !effort.is_empty() {
                        // Codex CLI supports reasoning effort via config override.
                        c.push_str(&format!(" -c model_reasoning_effort=\"{}\"", effort.replace('"', "\\\"")));
                    }
                    c
                }
                "grok" => {
                    format!("grok \"{}\"", escaped_prompt)
                }
                "cursor-agent" | "cursor" => {
                    let bin = agent_cli.as_str();
                    let mut c = format!("{} \"{}\"", bin, escaped_prompt);
                    if !model.is_empty() {
                        c.push_str(&format!(" --model \"{}\"", model.replace('"', "\\\"")));
                    }
                    c
                }
                "copilot" => {
                    let mut c = format!("copilot -p \"{}\"", escaped_prompt);
                    if !model.is_empty() {
                        c.push_str(&format!(" --model \"{}\"", model.replace('"', "\\\"")));
                    }
                    c
                }
                "gh" => {
                    // assumes `gh copilot suggest` style is interactive; not ideal for prompt mode
                    format!("gh copilot suggest \"{}\"", escaped_prompt)
                }
                "gemini" => {
                    let mut c = format!("gemini \"{}\"", escaped_prompt);
                    if !model.is_empty() {
                        c.push_str(&format!(" --model \"{}\"", model.replace('"', "\\\"")));
                    }
                    c
                }
                "aider" => {
                    let mut c = format!("aider --message \"{}\"", escaped_prompt);
                    if !model.is_empty() {
                        c.push_str(&format!(" --model \"{}\"", model.replace('"', "\\\"")));
                    }
                    c
                }
                "amp" => {
                    format!("amp \"{}\"", escaped_prompt)
                }
                other => {
                    // Generic fallback: try passing prompt as a quoted argument
                    format!("{} \"{}\"", other.replace('"', ""), escaped_prompt)
                }
            };
            let pre = entry.pre_command.as_deref().unwrap_or("").trim();
            let post = entry.post_command.as_deref().unwrap_or("").trim();
            if !pre.is_empty() {
                agent_cmd = format!("{} && {}", pre, agent_cmd);
            }
            if !post.is_empty() {
                agent_cmd = format!("{} && {}", agent_cmd, post);
            }
            agent_cmd
        } else {
            let command = entry.command.trim().to_string();
            if command.is_empty() {
                return Err("command is empty".into());
            }
            command
        };

        self.sys(id, format!("exec: {}", command));

        // Commands run through the platform shell so things like
        // "npm run dev" or "python main.py" work verbatim.
        let mut cmd = {
            #[cfg(windows)]
            {
                use std::os::windows::process::CommandExt;
                const CREATE_NO_WINDOW: u32 = 0x0800_0000;
                // Write command to a temp .cmd file to avoid cmd.exe inline-quote parsing bugs.
                let safe_id: String = id.chars().map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { c } else { '_' }).collect();
                let script_path = std::env::temp_dir().join(format!("on-start-up-{}.cmd", safe_id));
                let script_body = format!("@echo off\r\n{}\r\n", command);
                let mut c = Command::new("cmd");
                if std::fs::write(&script_path, script_body).is_ok() {
                    c.args(["/C", &script_path.to_string_lossy().to_string()]);
                } else {
                    c.args(["/C", &command]);
                }
                c.creation_flags(CREATE_NO_WINDOW);
                c
            }
            #[cfg(not(windows))]
            {
                use std::os::unix::process::CommandExt;
                let mut c = Command::new("sh");
                c.args(["-c", &command]);
                // Own process group so the whole tree can be killed on stop.
                c.process_group(0);
                c
            }
        };
        cmd.stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        // Working directory is optional: empty means the user's home directory.
        let workdir = if entry.dir.trim().is_empty() {
            dirs::home_dir()
        } else {
            Some(PathBuf::from(entry.dir.trim()))
        };
        if let Some(workdir) = workdir {
            cmd.current_dir(workdir);
        }

        let mut child = match cmd.spawn() {
            Ok(child) => child,
            Err(e) => {
                let msg = format!("failed to spawn: {e}");
                self.sys(id, msg.clone());
                return Err(msg);
            }
        };

        let pid = child.id();
        let stdout = child.stdout.take();
        let stderr = child.stderr.take();
        let child = Arc::new(Mutex::new(child));
        let stop_requested = Arc::new(AtomicBool::new(false));

        // Create a session record for this run
        let session_id = self.new_session_id();
        let session_name = if entry.run_mode == RunMode::AgentPrompt {
            let agent = entry.agent_cli.as_deref().unwrap_or("agent");
            let prompt = entry.agent_prompt.as_deref().unwrap_or("").trim();
            let short: String = prompt.chars().take(40).collect();
            if short.is_empty() { format!("{} session", agent) } else { format!("{}: {}", agent, short) }
        } else {
            let short: String = entry.command.trim().chars().take(40).collect();
            if short.is_empty() { "command session".to_string() } else { short }
        };
        let session_record = SessionRecord {
            id: session_id.clone(),
            entry_id: id.to_string(),
            started_at: now_ms(),
            ended_at: None,
            exit_code: None,
            name: session_name,
            prompt: entry.agent_prompt.clone(),
            agent_cli: entry.agent_cli.clone(),
            agent_model: entry.agent_model.clone(),
            agent_effort: entry.agent_effort.clone(),
            provider_session_id: None,
        };
        if let Ok(mut sessions) = self.sessions.lock() {
            sessions.push(session_record);
        }
        if let Ok(mut cur) = self.current_session.lock() {
            cur.insert(id.to_string(), session_id.clone());
        }
        self.save();

        if let Ok(mut procs) = self.procs.lock() {
            procs.insert(
                id.to_string(),
                ProcHandle {
                    child: child.clone(),
                    pid,
                    stop_requested: stop_requested.clone(),
                },
            );
        }
        if let Ok(mut exits) = self.last_exits.lock() {
            exits.remove(id);
        }
        if !auto {
            // A manual start resets the error re-run budget and reactivates an
            // entry deactivated by "stop future runs".
            if let Ok(mut p) = self.rerun_progress.lock() {
                p.remove(id);
            }
            if !entry.active {
                if let Ok(mut entries) = self.entries.lock() {
                    if let Some(e) = entries.iter_mut().find(|e| e.id == id) {
                        e.active = true;
                    }
                }
                self.save();
            }
        }

        if let Some(out) = stdout {
            self.spawn_reader(id.to_string(), "stdout", out);
        }
        if let Some(err) = stderr {
            self.spawn_reader(id.to_string(), "stderr", err);
        }

        self.sys(id, format!("started (pid {pid})"));
        self.emit(Event::Status {
            id: id.to_string(),
            running: true,
            exit_code: None,
            expected: false,
            auto,
        });

        // Watch for exit in the background so the UI always gets a final event.
        let manager = Arc::clone(self);
        let id = id.to_string();
        let session_id_for_exit = session_id.clone();
        std::thread::spawn(move || {
            let exit_code = loop {
                let mut result: Option<Option<i32>> = None;
                if let Ok(mut c) = child.lock() {
                    match c.try_wait() {
                        Ok(Some(status)) => result = Some(status.code()),
                        Ok(None) => {}
                        Err(_) => result = Some(None),
                    }
                }
                if let Some(code) = result {
                    break code;
                }
                std::thread::sleep(Duration::from_millis(200));
            };

            if let Ok(mut procs) = manager.procs.lock() {
                let stale = procs.get(&id).map(|p| p.pid == pid).unwrap_or(false);
                if stale {
                    procs.remove(&id);
                }
            }

            let expected = stop_requested.load(Ordering::Relaxed);
            {
                // Remember unexpected error exits (red dot in the UI).
                let mut exits = manager.last_exits.lock().unwrap_or_else(|e| e.into_inner());
                if !expected && exit_code != Some(0) {
                    exits.insert(id.clone(), exit_code);
                } else {
                    exits.remove(&id);
                }
            }

            // Auto-switch model fallback (one attempt per session): try selected model first next run.
            let mut fallback_started = false;
            if !expected && exit_code != Some(0) {
                let entry_opt = manager.entries.lock().ok().and_then(|entries| entries.iter().find(|e| e.id == id).cloned());
                if let Some(entry) = entry_opt {
                    if entry.run_mode == RunMode::AgentPrompt && entry.auto_switch_model {
                        let already = manager.auto_switch_used.lock().map(|s| s.contains(&session_id_for_exit)).unwrap_or(false);
                        let has_model = entry.agent_model.as_deref().map(|m| !m.trim().is_empty() && !m.eq_ignore_ascii_case("default")).unwrap_or(false);
                        if !already && has_model && manager.logs_indicate_model_issue(&id) {
                            if let Ok(mut s) = manager.auto_switch_used.lock() { s.insert(session_id_for_exit.clone()); }
                            let original_model = entry.agent_model.clone();
                            manager.sys(&id, format!("auto-switch: model '{}' unavailable/depleted, retrying once with default/available model", original_model.clone().unwrap_or_default()));
                            if let Ok(mut entries) = manager.entries.lock() {
                                if let Some(e) = entries.iter_mut().find(|e| e.id == id) { e.agent_model = None; }
                            }
                            let started = manager.start_as(&id, true).is_ok();
                            if let Ok(mut entries) = manager.entries.lock() {
                                if let Some(e) = entries.iter_mut().find(|e| e.id == id) { e.agent_model = original_model; }
                            }
                            fallback_started = started;
                        }
                    }
                }
            }

            // Apply the entry's on-error policy.
            if !expected && exit_code != Some(0) && !fallback_started {
                let entry = manager.entries().into_iter().find(|e| e.id == id);
                if let Some(entry) = entry {
                    match entry.error_policy {
                        ErrorPolicy::StopRuns => {
                            if let Ok(mut entries) = manager.entries.lock() {
                                if let Some(e) = entries.iter_mut().find(|e| e.id == id) {
                                    e.active = false;
                                }
                            }
                            manager.save();
                            manager.sys(
                                &id,
                                "deactivated after error — start manually to resume".to_string(),
                            );
                        }
                        ErrorPolicy::Rerun => {
                            let done = manager
                                .rerun_progress
                                .lock()
                                .map(|p| p.get(&id).copied().unwrap_or(0))
                                .unwrap_or(0);
                            if entry.error_reruns < 1 || done < entry.error_reruns {
                                if let Ok(mut p) = manager.rerun_progress.lock() {
                                    p.insert(id.clone(), done + 1);
                                }
                                // Wait before re-running (optionally growing
                                // exponentially) so a crash loop doesn't hammer
                                // the machine.
                                let attempt = done + 1;
                                let mut delay = entry.rerun_delay;
                                if entry.rerun_backoff {
                                    delay = delay
                                        .saturating_mul(1u64 << (attempt.min(6) - 1).min(5));
                                }
                                let delay = delay.min(600);
                                manager.sys(
                                    &id,
                                    format!("re-running after error ({attempt}) in {delay}s"),
                                );
                                let m = Arc::clone(&manager);
                                let rid = id.clone();
                                std::thread::spawn(move || {
                                    std::thread::sleep(Duration::from_secs(delay));
                                    let _ = m.start_as(&rid, true);
                                });
                            } else {
                                // Circuit breaker: the fixed rerun budget is
                                // spent — give up and stop future runs.
                                if let Ok(mut entries) = manager.entries.lock() {
                                    if let Some(e) = entries.iter_mut().find(|e| e.id == id) {
                                        e.active = false;
                                    }
                                }
                                manager.save();
                                manager.sys(
                                    &id,
                                    "rerun limit reached — deactivated (start manually to resume)"
                                        .to_string(),
                                );
                            }
                        }
                        ErrorPolicy::Ignore => {}
                    }
                }
            }

            // Finalize session record
            if let Ok(mut sessions) = manager.sessions.lock() {
                if let Some(s) = sessions.iter_mut().find(|s| s.id == session_id_for_exit) {
                    s.ended_at = Some(now_ms());
                    s.exit_code = exit_code;
                }
            }
            if let Ok(mut cur) = manager.current_session.lock() {
                if cur.get(&id).map(|v| v.as_str()) == Some(session_id_for_exit.as_str()) {
                    cur.remove(&id);
                }
            }
            manager.save();

            let text = match exit_code {
                Some(code) => format!("process exited with code {code}"),
                None => "process exited".to_string(),
            };
            manager.sys(&id, text);
            manager.emit(Event::Status {
                id,
                running: false,
                exit_code,
                expected,
                auto: false,
            });
        });

        Ok(())
    }

    pub fn stop(&self, id: &str) -> Result<(), String> {
        let handle = self
            .procs
            .lock()
            .map_err(|_| "state poisoned".to_string())?
            .get(id)
            .map(|p| (p.child.clone(), p.pid, p.stop_requested.clone()))
            .ok_or_else(|| "not running".to_string())?;
        let (child, pid, stop_requested) = handle;
        stop_requested.store(true, Ordering::Relaxed);
        kill_tree(pid, &child);
        self.sys(id, "stop requested".to_string());
        Ok(())
    }

    /// Start every active entry (manual "Start all"); returns errors for failures.
    pub fn start_all(self: &Arc<Self>) -> Vec<String> {
        self.start_matching(|e| e.active && !e.command.trim().is_empty(), false)
    }

    /// Start the entries triggered by service start — used once at boot.
    pub fn start_startup_entries(self: &Arc<Self>) -> Vec<String> {
        self.start_matching(
            |e| {
                e.trigger == Trigger::Startup
                    && e.active
                    && !e.command.trim().is_empty()
            },
            true,
        )
    }

    fn start_matching(
        self: &Arc<Self>,
        filter: impl Fn(&Entry) -> bool,
        auto: bool,
    ) -> Vec<String> {
        let ids: Vec<String> = self
            .entries
            .lock()
            .map(|entries| {
                entries
                    .iter()
                    .filter(|e| filter(e))
                    .map(|e| e.id.clone())
                    .collect()
            })
            .unwrap_or_default();

        let mut errors = Vec::new();
        for id in ids {
            if let Err(e) = self.start_as(&id, auto) {
                errors.push(format!("{id}: {e}"));
            }
        }
        errors
    }

    /// Record that a scheduled instant fired, so it never fires twice.
    pub fn mark_fired(&self, id: &str, stamp: &str) {
        if let Ok(mut entries) = self.entries.lock() {
            if let Some(entry) = entries.iter_mut().find(|e| e.id == id) {
                entry.last_fired = Some(stamp.to_string());
            }
        }
        self.save();
    }

    pub fn stop_all(&self) {
        let ids: Vec<String> = self
            .procs
            .lock()
            .map(|p| p.keys().cloned().collect())
            .unwrap_or_default();
        for id in ids {
            let _ = self.stop(&id);
        }
    }

    /// Stop everything and wait briefly so shells don't outlive us.
    pub fn shutdown(&self) {
        self.stop_all();
        for _ in 0..20 {
            if self.procs.lock().map(|p| p.is_empty()).unwrap_or(true) {
                break;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }

    // -----------------------------------------------------------------
    // Internals
    // -----------------------------------------------------------------

    fn spawn_reader(self: &Arc<Self>, id: String, stream: &'static str, reader: impl Read + Send + 'static) {
        let manager = Arc::clone(self);
        std::thread::spawn(move || {
            for line in BufReader::new(reader).lines() {
                match line {
                    Ok(text) => manager.push_log(&id, stream, text),
                    Err(_) => break,
                }
            }
        });
    }
}

/// Kill a spawned command and everything below it.
///
/// Commands run through a shell, so killing just the shell would leak the real
/// program. On Windows `taskkill /T` takes the whole tree down; elsewhere we
/// fall back to killing the shell child directly.
#[cfg(windows)]
fn kill_tree(pid: u32, child: &Arc<Mutex<Child>>) {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    let ok = Command::new("taskkill")
        .args(["/PID", &pid.to_string(), "/T", "/F"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    if !ok {
        if let Ok(mut c) = child.lock() {
            let _ = c.kill();
        }
    }
}

#[cfg(not(windows))]
fn kill_tree(pid: u32, child: &Arc<Mutex<Child>>) {
    // The shell runs as its own process group (pgid = pid), so signalling the
    // group takes the whole tree down instead of orphaning grandchildren.
    let _ = Command::new("kill")
        .args(["-TERM", &format!("-{pid}")])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    if let Ok(mut c) = child.lock() {
        let _ = c.kill();
    }
}
