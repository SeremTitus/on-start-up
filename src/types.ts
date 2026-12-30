/** When a process should run. */
export type Trigger =
  | { kind: "startup" }
  | { kind: "keepAlive" }
  | { kind: "once"; date: string; time: string }
  | { kind: "daily"; time: string }
  | { kind: "interval"; days: number; hours: number; minutes: number; seconds: number }
  | { kind: "weekly"; days: number[]; time: string }
  | { kind: "cron"; expr: string };

/** A custom, user-imported sound (data URL). */
export interface CustomSound {
  id: string;
  name: string;
  data: string;
}

/** Optional sound alerts for a process's own lifecycle events. */
export interface Alerts {
  start: boolean;
  startSound: string;
  exit: boolean;
  exitSound: string;
  /** Played instead of `exitSound` when the exit is an error; "" = same. */
  errorSound: string;
  sounds: CustomSound[];
}

/** What to do when a process exits with an error. */
export type ErrorPolicy = "ignore" | "stopRuns" | "rerun";

export type RunMode = "command" | "agentPrompt";

export interface AgentCliInfo {
  id: string;
  label: string;
  command: string;
}

export interface TerminalInfo {
  id: string;
  label: string;
  available: boolean;
}

export interface AgentOptionsResponse {
  agent: string;
  models: string[];
  efforts: string[];
}

export interface Entry {
  id: string;
  label: string;
  dir: string;
  /** Shell command (used when runMode is "command" or unset). */
  command: string;
  trigger: Trigger;
  alerts: Alerts;
  errorPolicy: ErrorPolicy;
  /** Show a popup on error; independent of `errorPolicy`. */
  errorPopup: boolean;
  /** Times to re-run after an error for the "rerun" policy; -1 = infinite. */
  errorReruns: number;
  /** Seconds to wait before a re-run (base delay for the backoff). */
  rerunDelay: number;
  /** Grow the re-run delay exponentially. */
  rerunBackoff: boolean;
  /** Whether the entry is active. Deactivated entries do not run automatically. */
  active: boolean;
  lastFired?: string;
  /** How this entry runs. Missing means "command" (backward compatible). */
  runMode?: RunMode;
  /** Agent CLI id when runMode is "agentPrompt". */
  agentCli?: string;
  /** Optional model name/id passed to the agent CLI. */
  agentModel?: string;
  /** Optional effort level passed to the agent CLI. */
  agentEffort?: string;
  /** Prompt text when runMode is "agentPrompt". */
  agentPrompt?: string;
  /** Optional shell command to run before the main action. */
  preCommand?: string;
  /** Optional shell command to run after the main action (runs only if prior steps succeeded). */
  postCommand?: string;
  /** For agentPrompt mode: if selected model is unavailable/depleted, retry once with another available model (next run tries selected model first). */
  autoSwitchModel?: boolean;
  /** Terminal/shell used to run command-mode entries (e.g. "default", "cmd", "powershell", "bash"). */
  terminal?: string;
}

/** Payload for creating an entry (the service assigns id and bookkeeping). */
export type EntryPayload = Omit<Entry, "id" | "lastFired">;

export type LogStream = "stdout" | "stderr" | "sys" | "user" | "assistant" | "text";

export interface LogLine {
  /** Monotonic id, used to merge snapshots and live events without duplicates. */
  seq: number;
  stream: LogStream;
  text: string;
  /** Unix timestamp in milliseconds. */
  ts: number;
}

export interface SessionRecord {
  id: string;
  entryId: string;
  startedAt: number;
  endedAt?: number;
  exitCode?: number | null;
  name: string;
  prompt?: string;
  agentCli?: string;
  agentModel?: string;
  agentEffort?: string;
  providerSessionId?: string;
}

export type AliasRuleMode = "active" | "deactive";
export type AliasRuleOp = "and" | "or";

export interface AliasArgRule {
  mode: AliasRuleMode;
  operator: AliasRuleOp;
  args: string[];
}

export interface AliasCommand {
  command: string;
  acceptsArgs: boolean;
  rule?: AliasArgRule | null;
}

export interface Alias {
  id: string;
  name: string;
  commands: AliasCommand[];
  dir: string;
}

export type AliasPayload = Omit<Alias, "id">;

export interface Settings {
  /** Register the background service to start when the user logs in. */
  autostart: boolean;
  /** Register the command alias shim on the user's PATH. */
  aliasActive: boolean;
  /** CLI command name registered on PATH (default: "osu"). */
  aliasCommand: string;
}

export interface ServerState {
  entries: Entry[];
  aliases: Alias[];
  logs: Record<string, LogLine[]>;
  running: Record<string, boolean>;
  /** Entries whose last run ended with an error (unexpected, non-zero exit). */
  exits: Record<string, number | null>;
  settings: Settings;
}

export type StreamEvent =
  | { type: "hello" }
  | { type: "lagged"; count: number }
  | { type: "log"; id: string; line: LogLine }
  | {
      type: "status";
      id: string;
      running: boolean;
      exitCode: number | null;
      /** The user asked for this change (e.g. a Stop click). */
      expected: boolean;
      /** Started on its own (boot/schedule) rather than by the user. */
      auto: boolean;
    };

export interface ServerInfo {
  url: string;
  port: number;
  serverExe: string | null;
}

export interface EnsureResult {
  running: boolean;
  started: boolean;
  error?: string;
}
