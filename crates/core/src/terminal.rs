use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::process::{Command, Stdio};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TerminalInfo {
    pub id: String,
    pub label: String,
    pub available: bool,
}

fn command_exists(cmd: &str) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        Command::new("where")
            .arg(cmd)
            .creation_flags(CREATE_NO_WINDOW)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
    }
    #[cfg(not(windows))]
    {
        Command::new("sh")
            .args(["-lc", &format!("command -v {} >/dev/null 2>&1", shell_escape(cmd))])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
    }
}

#[cfg(not(windows))]
fn shell_escape(s: &str) -> String {
    s.chars().filter(|c| c.is_alphanumeric() || *c == '-' || *c == '_' || *c == '.').collect()
}

fn has_wsl() -> bool {
    #[cfg(windows)]
    { command_exists("wsl") }
    #[cfg(not(windows))]
    { false }
}

fn git_bash_path() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        let candidates = [
            r"C:\Program Files\Git\bin\bash.exe",
            r"C:\Program Files (x86)\Git\bin\bash.exe",
            r"C:\Program Files\Git\usr\bin\bash.exe",
        ];
        for p in candidates {
            let pb = PathBuf::from(p);
            if pb.exists() { return Some(pb); }
        }
        None
    }
    #[cfg(not(windows))]
    { None }
}

fn has_git_bash() -> bool {
    #[cfg(windows)]
    { git_bash_path().is_some() || command_exists("git-bash") }
    #[cfg(not(windows))]
    { false }
}

pub fn detect_terminals() -> Vec<TerminalInfo> {
    let mut out: Vec<TerminalInfo> = Vec::new();
    out.push(TerminalInfo { id: "default".into(), label: "Default (system)".into(), available: true });

    #[cfg(windows)]
    let candidates: Vec<(&str, &str, bool)> = vec![
        ("cmd", "Command Prompt (cmd)", true),
        ("powershell", "Windows PowerShell", command_exists("powershell")),
        ("pwsh", "PowerShell 7 (pwsh)", command_exists("pwsh")),
        ("git-bash", "Git Bash", has_git_bash()),
        ("wsl", "WSL", has_wsl()),
        ("bash", "Bash", command_exists("bash")),
        ("nu", "Nushell (nu)", command_exists("nu")),
        ("zsh", "Zsh", command_exists("zsh")),
        ("fish", "Fish", command_exists("fish")),
        ("sh", "sh", command_exists("sh")),
    ];

    #[cfg(target_os = "macos")]
    let candidates: Vec<(&str, &str, bool)> = vec![
        ("zsh", "Zsh", command_exists("zsh")),
        ("bash", "Bash", command_exists("bash")),
        ("sh", "sh", command_exists("sh")),
        ("fish", "Fish", command_exists("fish")),
        ("nu", "Nushell (nu)", command_exists("nu")),
        ("pwsh", "PowerShell (pwsh)", command_exists("pwsh")),
        ("dash", "Dash", command_exists("dash")),
        ("ksh", "KornShell (ksh)", command_exists("ksh")),
        ("tcsh", "tcsh", command_exists("tcsh")),
    ];

    #[cfg(all(not(windows), not(target_os = "macos")))]
    let candidates: Vec<(&str, &str, bool)> = vec![
        ("bash", "Bash", command_exists("bash")),
        ("sh", "sh", command_exists("sh")),
        ("zsh", "Zsh", command_exists("zsh")),
        ("fish", "Fish", command_exists("fish")),
        ("dash", "Dash", command_exists("dash")),
        ("nu", "Nushell (nu)", command_exists("nu")),
        ("pwsh", "PowerShell (pwsh)", command_exists("pwsh")),
        ("ksh", "KornShell (ksh)", command_exists("ksh")),
        ("tcsh", "tcsh", command_exists("tcsh")),
    ];

    for (id, label, available) in candidates {
        if id == "default" { continue; }
        out.push(TerminalInfo { id: id.into(), label: label.into(), available });
    }
    out
}

pub fn available_terminals() -> Vec<TerminalInfo> {
    detect_terminals().into_iter().filter(|t| t.available).collect()
}

fn safe_id(id: &str) -> String {
    id.chars().map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { c } else { '_' }).collect()
}

/// Build a platform command that runs `command_text` using the selected terminal.
/// `entry_id` is used only for temp script naming.
pub fn build_shell_command(terminal_id: &str, entry_id: &str, command_text: &str) -> Command {
    let id = terminal_id.trim().to_lowercase();
    let id = if id.is_empty() { "default".to_string() } else { id };

    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let mut c = match id.as_str() {
            "default" | "cmd" => {
                let script_path = std::env::temp_dir().join(format!("on-start-up-{}.cmd", safe_id(entry_id)));
                let script_body = format!("@echo off\r\n{}\r\n", command_text);
                let mut c = Command::new("cmd");
                if std::fs::write(&script_path, script_body).is_ok() {
                    c.args(["/C", &script_path.to_string_lossy().to_string()]);
                } else {
                    c.args(["/C", command_text]);
                }
                c
            }
            "powershell" => {
                let script_path = std::env::temp_dir().join(format!("on-start-up-{}.ps1", safe_id(entry_id)));
                let mut c = Command::new("powershell");
                if std::fs::write(&script_path, command_text).is_ok() {
                    c.args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File", &script_path.to_string_lossy().to_string()]);
                } else {
                    c.args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", command_text]);
                }
                c
            }
            "pwsh" => {
                let script_path = std::env::temp_dir().join(format!("on-start-up-{}.ps1", safe_id(entry_id)));
                let mut c = Command::new("pwsh");
                if std::fs::write(&script_path, command_text).is_ok() {
                    c.args(["-NoProfile", "-File", &script_path.to_string_lossy().to_string()]);
                } else {
                    c.args(["-NoProfile", "-Command", command_text]);
                }
                c
            }
            "git-bash" => {
                let bash = git_bash_path().unwrap_or_else(|| PathBuf::from("bash"));
                let mut c = Command::new(bash);
                c.args(["-lc", command_text]);
                c
            }
            "wsl" => {
                let mut c = Command::new("wsl");
                c.args(["--", "bash", "-lc", command_text]);
                c
            }
            "nu" => {
                let mut c = Command::new("nu");
                c.args(["-c", command_text]);
                c
            }
            "bash" | "sh" | "zsh" | "fish" | "dash" | "ksh" | "tcsh" => {
                let mut c = Command::new(&id);
                c.args(["-c", command_text]);
                c
            }
            other => {
                // Unknown terminal id: try to run it as "<other> -c <command>"
                let mut c = Command::new(other);
                c.args(["-c", command_text]);
                c
            }
        };
        c.creation_flags(CREATE_NO_WINDOW);
        return c;
    }

    #[cfg(not(windows))]
    {
        use std::os::unix::process::CommandExt;
        let mut c = match id.as_str() {
            "default" | "sh" => {
                let mut c = Command::new("sh");
                c.args(["-c", command_text]);
                c
            }
            "bash" | "zsh" | "fish" | "dash" | "ksh" | "tcsh" => {
                let mut c = Command::new(&id);
                c.args(["-c", command_text]);
                c
            }
            "pwsh" => {
                let mut c = Command::new("pwsh");
                c.args(["-NoProfile", "-Command", command_text]);
                c
            }
            "nu" => {
                let mut c = Command::new("nu");
                c.args(["-c", command_text]);
                c
            }
            other => {
                let mut c = Command::new(other);
                c.args(["-c", command_text]);
                c
            }
        };
        // Own process group so the whole tree can be killed on stop.
        c.process_group(0);
        c
    }
}

