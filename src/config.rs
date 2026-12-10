//! Hand-editable user config at `~/.config/triage/config.toml`.
//!
//! Single source of truth — no env-var overrides on top. All sections +
//! fields are optional; an empty file (or no file at all) is valid and
//! means "use built-in defaults." Loaded once at startup; no hot reload —
//! restart triage to pick up changes.

use std::fs;
use std::path::PathBuf;

use serde::Deserialize;

use crate::models::ApprovalMode;

/// Default mobile-width threshold for auto-zoom-on-jump. iPhone ~30–80,
/// iPad portrait ~120, iPad landscape ~200, desktop ~200+. 140 catches iPad
/// portrait without false-positive on a narrow desktop split-screen.
pub const DEFAULT_MOBILE_WIDTH: u16 = 140;
pub const DEFAULT_REFRESH_SECONDS: u64 = 2;

#[derive(Debug, Clone, Default)]
pub struct Config {
    pub ntfy: Option<NtfyConfig>,
    pub thresholds: Thresholds,
    pub notifications: NotificationsConfig,
    pub model: ModelConfig,
    pub new_agent: NewAgentConfig,
    pub approval_mode: ApprovalMode,
    pub auditor: AuditorConfig,
    pub interrupt: InterruptConfig,
    pub send: SendConfig,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AuditorBackend {
    #[default]
    Codex,
    Claude,
}

impl AuditorBackend {
    pub fn as_str(self) -> &'static str {
        match self {
            AuditorBackend::Codex => "codex",
            AuditorBackend::Claude => "claude",
        }
    }

    pub fn toggled(self) -> Self {
        match self {
            AuditorBackend::Codex => AuditorBackend::Claude,
            AuditorBackend::Claude => AuditorBackend::Codex,
        }
    }
}

/// `[auditor]`. `backend` picks the startup auditor; the TUI's `B` key
/// switches it for the running session. Each backend keeps its own model
/// settings so switching never hands one CLI the other's model name.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct AuditorConfig {
    pub claude_footer_trims: Vec<String>,
    pub backend: AuditorBackend,
    pub codex: AuditorModel,
    pub claude: AuditorModel,
}

/// Unset fields use the backend's default; an empty string leaves the
/// CLI's own default.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct AuditorModel {
    pub model: Option<String>,
    pub reasoning_effort: Option<String>,
}

impl AuditorConfig {
    fn settings(&self) -> &AuditorModel {
        match self.backend {
            AuditorBackend::Codex => &self.codex,
            AuditorBackend::Claude => &self.claude,
        }
    }

    pub fn effective_model(&self) -> Option<&str> {
        let default = match self.backend {
            AuditorBackend::Codex => "gpt-6-luna",
            AuditorBackend::Claude => "claude-sonnet-5-5",
        };
        configured_or(self.settings().model.as_deref(), default)
    }

    pub fn effective_reasoning_effort(&self) -> Option<&str> {
        configured_or(self.settings().reasoning_effort.as_deref(), "low")
    }
}

fn configured_or<'a>(value: Option<&'a str>, default: &'a str) -> Option<&'a str> {
    match value.map(str::trim) {
        None => Some(default),
        Some("") => None,
        Some(value) => Some(value),
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct InterruptConfig {
    /// Session-long MCP servers started as `uv tool uvx --from <from>
    /// <command>`, which `triage interrupt` treats as baseline services.
    pub uvx_services: Vec<UvxService>,
    /// Session-long MCP servers started as `npm exec <package>@<version>`,
    /// whose `node .../node_modules/.bin/<bin>` child is also a baseline.
    pub npm_services: Vec<NpmService>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct NpmService {
    pub package: String,
    pub bin: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct UvxService {
    pub from: String,
    pub command: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SendMode {
    Legacy,
    #[default]
    Mailbox,
}

impl SendMode {
    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "legacy" => Some(SendMode::Legacy),
            "mailbox" => Some(SendMode::Mailbox),
            _ => None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct SendConfig {
    pub mode: SendMode,
    pub pointer_grace_secs: u64,
    pub retention_days: u64,
}

impl Default for SendConfig {
    fn default() -> Self {
        Self {
            mode: SendMode::default(),
            pointer_grace_secs: 3,
            retention_days: 30,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct NtfyConfig {
    pub url: String,
    pub user: Option<String>,
    pub token: Option<String>,
}

#[derive(Debug, Clone)]
pub struct Thresholds {
    pub mobile_width: u16,
    pub refresh_seconds: u64,
}

impl Default for Thresholds {
    fn default() -> Self {
        Self {
            mobile_width: DEFAULT_MOBILE_WIDTH,
            refresh_seconds: DEFAULT_REFRESH_SECONDS,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct NotificationsConfig {
    pub terminal_bundle: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct ModelConfig {
    /// Override per-session context-window detection. None → fall back to the
    /// auto-detect chain (see `transcript.rs`).
    pub context_window: Option<u64>,
}

#[derive(Debug, Clone)]
pub struct NewAgentConfig {
    pub provider: NewAgentProvider,
    pub command: String,
    pub window_name: String,
}

impl Default for NewAgentConfig {
    fn default() -> Self {
        let provider = NewAgentProvider::Claude;
        Self {
            provider,
            command: provider.default_command().to_string(),
            window_name: "agent-{provider}-{cwd_basename}".to_string(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NewAgentProvider {
    Claude,
    Codex,
}

impl NewAgentProvider {
    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "claude" | "cc" | "claude-code" => Some(NewAgentProvider::Claude),
            "codex" | "cx" => Some(NewAgentProvider::Codex),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            NewAgentProvider::Claude => "claude",
            NewAgentProvider::Codex => "codex",
        }
    }

    pub fn default_command(self) -> &'static str {
        match self {
            NewAgentProvider::Claude => "claude",
            NewAgentProvider::Codex => "codex",
        }
    }
}

/// On-disk shape (TOML deserialization target). Each section optional; merged
/// into `Config` via `From`.
#[derive(Debug, Default, Deserialize)]
struct DiskConfig {
    #[serde(default)]
    ntfy: Option<NtfyConfig>,
    #[serde(default)]
    thresholds: Option<DiskThresholds>,
    #[serde(default)]
    notifications: Option<DiskNotifications>,
    #[serde(default)]
    model: Option<DiskModel>,
    #[serde(default)]
    new_agent: Option<DiskNewAgent>,
    #[serde(default)]
    approval: Option<DiskApproval>,
    #[serde(default)]
    auditor: AuditorConfig,
    #[serde(default)]
    interrupt: InterruptConfig,
    #[serde(default)]
    send: Option<DiskSend>,
}

#[derive(Debug, Default, Deserialize)]
struct DiskSend {
    #[serde(default)]
    mode: Option<String>,
    #[serde(default)]
    pointer_grace_secs: Option<u64>,
    #[serde(default)]
    retention_days: Option<u64>,
}

#[derive(Debug, Default, Deserialize)]
struct DiskThresholds {
    #[serde(default)]
    mobile_width: Option<u16>,
    #[serde(default)]
    refresh_seconds: Option<u64>,
}

#[derive(Debug, Default, Deserialize)]
struct DiskNotifications {
    #[serde(default)]
    terminal_bundle: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
struct DiskModel {
    #[serde(default)]
    context_window: Option<u64>,
}

#[derive(Debug, Default, Deserialize)]
struct DiskNewAgent {
    #[serde(default)]
    provider: Option<String>,
    #[serde(default)]
    command: Option<String>,
    #[serde(default)]
    window_name: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
struct DiskApproval {
    #[serde(default)]
    mode: Option<String>,
}

impl Config {
    /// Read `~/.config/triage/config.toml` if present. Missing file is fine
    /// — returns built-in defaults. Parse errors print a warning to stderr
    /// and fall back to defaults; we don't crash on a bad config because
    /// triage is a TUI that wants to keep running.
    pub fn load() -> Self {
        match read_disk() {
            Ok(disk) => disk.into(),
            Err(e) => {
                if !is_missing(&e) {
                    eprintln!("[warn] failed to read config: {e}; using defaults");
                }
                Config::default()
            }
        }
    }
}

fn config_path() -> Option<PathBuf> {
    std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config/triage/config.toml"))
}

fn read_disk() -> std::io::Result<DiskConfig> {
    let path = config_path()
        .ok_or_else(|| std::io::Error::other("HOME not set; cannot resolve config path"))?;
    let bytes = fs::read(&path)?;
    // World/group-readable files are a footgun for `[ntfy].token`. Refuse to
    // load a config with permissive perms — better to noisily revert to
    // defaults than silently leak credentials. (Unix-only check; Windows
    // skips.)
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = fs::metadata(&path)?.permissions().mode();
        if mode & 0o077 != 0 {
            eprintln!(
                "[warn] {} has permissive perms ({:o}); refusing to load. \
                 Run `chmod 600 {}` to fix.",
                path.display(),
                mode & 0o777,
                path.display(),
            );
            return Ok(DiskConfig::default());
        }
    }
    let text = std::str::from_utf8(&bytes)
        .map_err(|e| std::io::Error::other(format!("config not utf-8: {e}")))?;
    toml::from_str::<DiskConfig>(text)
        .map_err(|e| std::io::Error::other(format!("config parse error: {e}")))
}

fn is_missing(e: &std::io::Error) -> bool {
    e.kind() == std::io::ErrorKind::NotFound
        || e.kind() == std::io::ErrorKind::PermissionDenied
            && e.to_string().contains("No such file")
}

impl From<DiskConfig> for Config {
    fn from(d: DiskConfig) -> Self {
        let mut cfg = Config {
            ntfy: d.ntfy,
            auditor: d.auditor,
            interrupt: d.interrupt,
            ..Default::default()
        };
        if let Some(t) = d.thresholds {
            if let Some(v) = t.mobile_width {
                cfg.thresholds.mobile_width = v;
            }
            if let Some(v) = t.refresh_seconds {
                cfg.thresholds.refresh_seconds = v;
            }
        }
        if let Some(n) = d.notifications {
            cfg.notifications.terminal_bundle = n.terminal_bundle;
        }
        if let Some(m) = d.model {
            cfg.model.context_window = m.context_window;
        }
        if let Some(a) = d.new_agent {
            let explicit_provider = a.provider.and_then(|p| {
                let parsed = NewAgentProvider::parse(&p);
                if parsed.is_none() {
                    eprintln!(
                        "[warn] unknown [new_agent].provider {:?}; using default",
                        p.trim()
                    );
                }
                parsed
            });
            if let Some(provider) = explicit_provider {
                cfg.new_agent.provider = provider;
                cfg.new_agent.command = provider.default_command().to_string();
            }
            if let Some(command) = a.command.map(|c| c.trim().to_string())
                && !command.is_empty()
            {
                if explicit_provider.is_none()
                    && let Some(provider) = infer_new_agent_provider_from_command(&command)
                {
                    cfg.new_agent.provider = provider;
                }
                cfg.new_agent.command = command;
            }
            if let Some(window_name) = a.window_name.map(|n| n.trim().to_string())
                && !window_name.is_empty()
            {
                cfg.new_agent.window_name = window_name;
            }
        }
        if let Some(a) = d.approval
            && let Some(mode) = a.mode
        {
            match parse_approval_mode(&mode) {
                Some(mode) => cfg.approval_mode = mode,
                None => eprintln!(
                    "[warn] unknown [approval].mode {:?}; using default",
                    mode.trim()
                ),
            }
        }
        if let Some(send) = d.send {
            if let Some(mode) = send.mode {
                match SendMode::parse(&mode) {
                    Some(mode) => cfg.send.mode = mode,
                    None => eprintln!(
                        "[warn] unknown [send].mode {:?}; using default",
                        mode.trim()
                    ),
                }
            }
            if let Some(secs) = send.pointer_grace_secs {
                cfg.send.pointer_grace_secs = secs;
            }
            if let Some(days) = send.retention_days {
                cfg.send.retention_days = days;
            }
        }
        cfg
    }
}

fn parse_approval_mode(value: &str) -> Option<ApprovalMode> {
    match value.trim().to_ascii_lowercase().as_str() {
        "hook" => Some(ApprovalMode::Hook),
        "tmux" => Some(ApprovalMode::Tmux),
        _ => None,
    }
}

fn infer_new_agent_provider_from_command(command: &str) -> Option<NewAgentProvider> {
    let first = command.split_whitespace().next()?;
    let binary = PathBuf::from(first);
    let name = binary.file_name().and_then(|n| n.to_str()).unwrap_or(first);
    NewAgentProvider::parse(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auditor_model_and_effort_default_and_override() {
        let auditor = Config::default().auditor;
        assert_eq!(auditor.backend, AuditorBackend::Codex);
        assert_eq!(auditor.effective_model(), Some("gpt-6-luna"));
        assert_eq!(auditor.effective_reasoning_effort(), Some("low"));
        let omitted: DiskConfig = toml::from_str("[auditor]\nclaude_footer_trims = []").unwrap();
        assert_eq!(
            Config::from(omitted).auditor.effective_model(),
            Some("gpt-6-luna")
        );
        let custom: DiskConfig = toml::from_str(
            "[auditor]\n[auditor.codex]\nmodel = \"gpt-6.2-sol\"\nreasoning_effort = \"\"\n[auditor.claude]\nmodel = \"claude-haiku-5-5\"",
        )
        .unwrap();
        let mut auditor = Config::from(custom).auditor;
        assert_eq!(auditor.effective_model(), Some("gpt-6.2-sol"));
        assert_eq!(auditor.effective_reasoning_effort(), None);
        auditor.backend = auditor.backend.toggled();
        assert_eq!(auditor.backend, AuditorBackend::Claude);
        assert_eq!(auditor.effective_model(), Some("claude-haiku-5-5"));
        assert_eq!(auditor.effective_reasoning_effort(), Some("low"));
        let claude: DiskConfig = toml::from_str("[auditor]\nbackend = \"claude\"").unwrap();
        let auditor = Config::from(claude).auditor;
        assert_eq!(auditor.backend, AuditorBackend::Claude);
        assert_eq!(auditor.effective_model(), Some("claude-sonnet-5-5"));
        assert!(toml::from_str::<DiskConfig>("[auditor]\nbackend = \"gemini\"").is_err());
    }

    #[test]
    fn interrupt_uvx_services_are_read_from_config() {
        assert!(Config::default().interrupt.uvx_services.is_empty());
        let disk: DiskConfig = toml::from_str(
            "[interrupt]\nuvx_services = [{ from = \"git+ssh://git@example.com/org/mcp\", command = \"mcp_setup\" }]",
        )
        .unwrap();
        assert_eq!(
            Config::from(disk).interrupt.uvx_services,
            [UvxService {
                from: "git+ssh://git@example.com/org/mcp".into(),
                command: "mcp_setup".into(),
            }]
        );
    }

    #[test]
    fn claude_footer_trims_can_be_replaced_or_disabled() {
        assert!(Config::default().auditor.claude_footer_trims.is_empty());
        let omitted: DiskConfig = toml::from_str("[auditor]").unwrap();
        assert!(Config::from(omitted).auditor.claude_footer_trims.is_empty());
        let custom: DiskConfig =
            toml::from_str("[auditor]\nclaude_footer_trims = [\"Custom footer.\"]").unwrap();
        assert_eq!(
            Config::from(custom).auditor.claude_footer_trims,
            ["Custom footer."]
        );
        let disabled: DiskConfig = toml::from_str("[auditor]\nclaude_footer_trims = []").unwrap();
        assert!(
            Config::from(disabled)
                .auditor
                .claude_footer_trims
                .is_empty()
        );
    }

    #[test]
    fn send_defaults_to_mailbox_and_legacy_can_be_chosen() {
        assert_eq!(Config::default().send.mode, SendMode::Mailbox);
        let disk: DiskConfig = toml::from_str("[send]\nmode = \"legacy\"\n").unwrap();
        assert_eq!(Config::from(disk).send.mode, SendMode::Legacy);
    }

    #[test]
    fn new_agent_defaults_to_claude() {
        let cfg = Config::default();

        assert_eq!(cfg.new_agent.provider, NewAgentProvider::Claude);
        assert_eq!(cfg.new_agent.command, "claude");
    }

    #[test]
    fn new_agent_provider_sets_default_command() {
        let disk: DiskConfig = toml::from_str(
            r#"
            [new_agent]
            provider = "codex"
            "#,
        )
        .unwrap();

        let cfg = Config::from(disk);

        assert_eq!(cfg.new_agent.provider, NewAgentProvider::Codex);
        assert_eq!(cfg.new_agent.command, "codex");
    }

    #[test]
    fn new_agent_command_overrides_provider_default() {
        let disk: DiskConfig = toml::from_str(
            r#"
            [new_agent]
            provider = "codex"
            command = "codex --model gpt-5"
            window_name = "cx-{cwd_basename}"
            "#,
        )
        .unwrap();

        let cfg = Config::from(disk);

        assert_eq!(cfg.new_agent.provider, NewAgentProvider::Codex);
        assert_eq!(cfg.new_agent.command, "codex --model gpt-5");
        assert_eq!(cfg.new_agent.window_name, "cx-{cwd_basename}");
    }

    #[test]
    fn new_agent_provider_can_be_inferred_from_command() {
        let disk: DiskConfig = toml::from_str(
            r#"
            [new_agent]
            command = "codex --model gpt-5"
            "#,
        )
        .unwrap();

        let cfg = Config::from(disk);

        assert_eq!(cfg.new_agent.provider, NewAgentProvider::Codex);
        assert_eq!(cfg.new_agent.command, "codex --model gpt-5");
    }

    #[test]
    fn approval_mode_defaults_to_hook() {
        let cfg = Config::default();

        assert_eq!(cfg.approval_mode, ApprovalMode::Hook);
    }

    #[test]
    fn approval_mode_can_be_configured() {
        let disk: DiskConfig = toml::from_str(
            r#"
            [approval]
            mode = "tmux"
            "#,
        )
        .unwrap();

        let cfg = Config::from(disk);

        assert_eq!(cfg.approval_mode, ApprovalMode::Tmux);
    }
}
