mod agent_comm;
mod approval;
mod auditor;
mod classifier;
mod codex;
mod config;
mod cost_rollup;
mod discovery;
mod mail_view;
mod mailbox;
mod messages;
mod models;
mod notify_os;
mod opencode_api;
mod pane_agents;
mod peer_hooks;
mod persist;
mod reconcile;
mod refresher;
mod snapshot;
mod spawn_agent;
mod tmux;
mod transcript;
mod transport;
mod ui;
mod watcher;

use std::collections::HashMap;
use std::io;
use std::time::{Duration, Instant, SystemTime};

use clap::{Parser, Subcommand};
use crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers};
use crossterm::execute;
use crossterm::terminal::{
    EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode,
};
use ratatui::Terminal;
use ratatui::backend::CrosstermBackend;

use crate::refresher::{Refresher, WorkerGone};
use crate::ui::{AppState, draw};
use crate::watcher::FsWatcher;

const TICK_INTERVAL: Duration = Duration::from_millis(250);
/// Input poll timeout while discovery runs, so its result lands promptly.
const RESULT_POLL: Duration = Duration::from_millis(25);
/// How long discovery may run before the footer says it is stuck.
const DISCOVERY_STALL: Duration = Duration::from_secs(5);
/// Minimum gap between watcher-triggered refreshes. Without this, an actively
/// writing jsonl can fire fs events fast enough that discovery never rests.
/// The configured refresh-interval still
/// applies as the upper bound when nothing is changing.
const WATCHER_DEBOUNCE: Duration = Duration::from_millis(400);
/// Preview-rail re-capture interval for the *same* pane (TRI-138). Selection
/// changes retarget immediately; this just bounds the live-refresh of a pane
/// you're already hovering. 250ms (~4fps) reads as live for watching a pane and
/// costs one `capture-pane` per interval for a single pane.
const PREVIEW_REFRESH: Duration = Duration::from_millis(250);

/// Top-level CLI. A bare `triage` (no subcommand, no mode flag) launches the
/// TUI; everything else is a one-shot. The mode flags are kept as flags (rather
/// than promoted to subcommands) so existing invocations wired into tmux
/// bindings and internal spawn strings — `triage --jump-to-self`,
/// `triage --zoom-on-jump` — keep working unchanged.
#[derive(Parser, Debug)]
#[command(
    name = "triage",
    version,
    about = "TUI to monitor parallel Claude Code sessions across tmux panes",
    after_help = AFTER_HELP,
    group = clap::ArgGroup::new("hook_action").args(["install_hooks", "uninstall_hooks"]).multiple(true)
)]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,

    /// print joined session table (non-TUI smoke test)
    #[arg(long)]
    probe: bool,
    /// install triage's PreToolUse hook into ~/.claude/settings.json
    #[arg(long)]
    install_hooks: bool,
    /// remove triage's PreToolUse hook entries
    #[arg(long)]
    uninstall_hooks: bool,
    /// print manual hook-install instructions
    #[arg(long)]
    install_hooks_hint: bool,
    /// with --install-hooks / --uninstall-hooks: show changes without writing
    #[arg(long, requires = "hook_action")]
    dry_run: bool,
    /// feed the given session pid's pending tool_use to the auditor
    #[arg(long, value_name = "PID")]
    audit: Option<u32>,
    /// print the auditor prompt to stdout
    #[arg(long)]
    audit_prompt: bool,
    /// focus an existing triage pane (tmux-binding entrypoint)
    #[arg(long)]
    jump_to_self: bool,
    /// with --jump-to-self: zoom the target pane (mobile)
    #[arg(long, requires = "jump_to_self")]
    zoom: bool,
    /// exit cleanly after a successful Enter jump (popup-launch mode)
    #[arg(long)]
    exit_on_jump: bool,
    /// force zoom-on-jump regardless of pane width
    #[arg(long)]
    zoom_on_jump: bool,
    /// spawn a new TUI instance even if one is already alive
    #[arg(long)]
    force_new: bool,
}

/// One-shot subcommands. Each captures its remaining args verbatim and hands
/// them to the module's own parser — clap owns top-level routing, `--help`, and
/// unknown-input rejection; the subcommands keep their established flag parsing
/// (and their own `--help`) untouched. `disable_help_flag` lets `--help` pass
/// through to those handlers rather than being intercepted here.
#[derive(Subcommand, Debug)]
enum Command {
    /// Send a one-shot notification: desktop banner + ntfy phone push (both by default)
    #[command(disable_help_flag = true)]
    Notify {
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<String>,
    },
    /// Daily/weekly Claude spend across every transcript
    #[command(disable_help_flag = true)]
    Cost {
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<String>,
    },
    /// List peer agents, or `whoami` to introspect the calling pane
    #[command(disable_help_flag = true)]
    Agents {
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<String>,
    },
    /// Send a guarded message to a live agent pane
    #[command(disable_help_flag = true)]
    Send {
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<String>,
    },
    /// Install, remove or inspect triage's Claude hooks
    #[command(disable_help_flag = true)]
    Hooks {
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<String>,
    },
    /// Show peer messages queued for the calling agent
    #[command(disable_help_flag = true)]
    Inbox {
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<String>,
    },
    /// Review peer messages across agents, or `purge` old ones
    #[command(disable_help_flag = true)]
    Messages {
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<String>,
    },
    /// Interrupt a Codex turn with no observable progress for at least 15 minutes
    #[command(disable_help_flag = true)]
    Interrupt {
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<String>,
    },
    /// Approve (or --deny) a live agent's visible permission prompt
    #[command(disable_help_flag = true)]
    Approve {
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<String>,
    },
    /// Launch a configured Claude/Codex agent tmux window
    #[command(disable_help_flag = true)]
    Launch {
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<String>,
    },
}

const AFTER_HELP: &str = "\
With no subcommand, triage launches the TUI (or silent-attaches to a running
instance in the current tmux session).

In-TUI keybindings:
  ⏎ jump · a/d approve/deny · A toggle auto mode · p preview · > flip preview side
  P phone push · Space detail · r reply · m mute · w watch · * pin · R rename · N new agent · / filter
  l audit log · $ cost overlay · M peer mail · ? keys · q quit

Docs:
  README:      https://github.com/inkless/triage
  config file: ~/.config/triage/config.toml (optional)";

fn main() -> io::Result<()> {
    let cli = Cli::parse();

    // One-shot subcommands: clap routed them; their own parsers handle flags.
    if let Some(command) = cli.command {
        match command {
            Command::Notify { args } => return notify_os::cli_notify(&args),
            Command::Cost { args } => return cost_rollup::cli_cost(&args),
            Command::Agents { args } => std::process::exit(agent_comm::cli_agents(&args)),
            Command::Send { args } => std::process::exit(agent_comm::cli_send(&args)),
            Command::Hooks { args } => std::process::exit(approval::cli_hooks(&args)),
            Command::Inbox { args } => std::process::exit(agent_comm::cli_inbox(&args)),
            Command::Messages { args } => std::process::exit(messages::cli(&args)),
            Command::Interrupt { args } => std::process::exit(agent_comm::cli_interrupt(&args)),
            Command::Approve { args } => std::process::exit(agent_comm::cli_approve(&args)),
            Command::Launch { args } => std::process::exit(spawn_agent::cli_launch(&args)),
        }
    }

    // One-shot mode flags, dispatched in the original precedence order
    // (probe first, then the hook actions, audit, and the jump entrypoint).
    if cli.probe {
        return probe();
    }
    if cli.install_hooks_hint {
        approval::print_install_hint();
        return Ok(());
    }
    if cli.install_hooks {
        approval::install_hooks(cli.dry_run)?;
        return Ok(());
    }
    if cli.uninstall_hooks {
        approval::uninstall_hooks(cli.dry_run)?;
        return Ok(());
    }
    // T-56 spike: feed the selected session's pending tool_use to a separate
    // `claude -p` and print the auditor's verdict. No actual approve/deny.
    if let Some(pid) = cli.audit {
        return auditor::audit(pid);
    }
    if cli.audit_prompt {
        auditor::print_prompt();
        return Ok(());
    }
    // Tmux-binding entrypoint: focus an existing triage pane or spawn one.
    // Skips all discovery / transcript / watcher init so the focus switch is
    // essentially just tmux subprocess overhead (<30ms cold). `--zoom`
    // additionally `resize-pane -Z`s the triage pane so it fills the screen —
    // for the mobile binding (M-/) where pane multitasking is unworkable.
    if cli.jump_to_self {
        return tmux::jump_to_self(cli.zoom);
    }

    let exit_on_jump = cli.exit_on_jump;
    // Per-launch only — not persisted. Mobile users either launch their
    // long-lived triage with this flag (and accept that desktop also zooms on
    // Enter), or rely on the auto-detect path inside Enter.
    let zoom_on_jump = exit_on_jump || cli.zoom_on_jump;
    let force_new = cli.force_new;

    // Silent attach: typing `triage` (no special flags) when one's already
    // running just switches the user to it and exits 0. Skipped when:
    //   - --force-new (explicit "I want a second instance, e.g. for debug")
    //   - --exit-on-jump (popup-launch context — caller handles lifecycle)
    //   - we're not inside tmux (no pane to switch to)
    if !force_new
        && !exit_on_jump
        && std::env::var_os("TMUX").is_some()
        && tmux::attach_if_alive(zoom_on_jump).unwrap_or(false)
    {
        return Ok(());
    }

    // Aliveness guard sticks around for the whole interactive session. The
    // hook checks for ~/.claude/triage/.alive; without this it bails out and
    // Claude's normal permission prompt takes over.
    let _alive = approval::AliveGuard::install();

    let mut terminal = setup_terminal()?;
    let result = run(&mut terminal, exit_on_jump, zoom_on_jump);
    restore_terminal()?;
    result
}

fn probe() -> io::Result<()> {
    let now = SystemTime::now();
    let panes = tmux::list_panes().len();
    let loaded_state = persist::load_state();
    let aliases = loaded_state.aliases.into_iter().collect();
    let mut digest_cache = transcript::DigestCache::new();
    let mut codex_cache = codex::CodexDigestCache::new();
    let sessions = snapshot::discover_sessions(now, &mut digest_cache, &mut codex_cache, &aliases);
    if !codex_cache.discovery_errors.is_empty() {
        return Err(io::Error::other(format!(
            "Codex discovery unavailable: {}",
            codex_cache.discovery_errors.join("; ")
        )));
    }
    let claude_count = sessions
        .iter()
        .filter(|s| s.provider == models::Provider::Claude)
        .count();
    let codex_count = sessions
        .iter()
        .filter(|s| s.provider == models::Provider::Codex)
        .count();
    println!(
        "# discovered {} live sessions ({} Claude, {} Codex), {} tmux panes\n",
        sessions.len(),
        claude_count,
        codex_count,
        panes
    );
    for s in &sessions {
        let pane = s
            .pane
            .as_ref()
            .map(|p| p.target.as_str())
            .unwrap_or("(none)");
        let headline = s
            .headline
            .as_deref()
            .or(s.last_prompt.as_deref())
            .unwrap_or("(no transcript)")
            .replace('\n', " ");
        let head_short: String = headline.chars().take(80).collect();
        let name_short: String = s.name.as_deref().unwrap_or("-").chars().take(28).collect();
        println!(
            "  {:<2} pid={:<6} state={:<6} status={:<5} bg={:<2} pane={:<24} name={:<28} cwd={}",
            s.provider.label(),
            s.pid,
            s.state.label(),
            s.status,
            s.active_background_jobs,
            pane,
            name_short,
            s.cwd.display()
        );
        println!("    headline: {head_short}");
        if let Some(age) = classifier::no_progress_age(s, now) {
            println!("    no progress {}m", age.as_secs() / 60);
        }
        if let Some((n, b)) = &s.last_tool_use {
            let b_short: String = b.chars().take(120).collect();
            println!("    pending:  {n} — {b_short}");
        }
    }
    Ok(())
}

fn run(
    terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    exit_on_jump: bool,
    zoom_on_jump: bool,
) -> io::Result<()> {
    let mut app = AppState::new();
    app.config = config::Config::load();
    app.approval_mode = app.config.approval_mode;
    app.exit_on_jump = exit_on_jump;
    app.zoom_on_jump = zoom_on_jump;
    let refresh_interval = Duration::from_secs(app.config.thresholds.refresh_seconds.max(1));
    let watcher = FsWatcher::spawn().ok();
    let mut refresher = spawn_discovery(refresh_interval);

    refresher
        .start(Instant::now(), ())
        .map_err(discovery_stopped)?;
    apply_discovery(&mut app, refresher.wait().map_err(discovery_stopped)?);
    let mut frame = FrameClock::default();
    // Preview-rail capture cadence (TRI-138): retarget instantly when the
    // selected pane changes, otherwise re-capture the same pane at most every
    // PREVIEW_REFRESH. Keeps holding `j`/`k` from firing a capture per repeat.
    let mut last_preview = Instant::now();
    let mut last_preview_pane: Option<String> = None;

    loop {
        if app.preview_open {
            let target = app
                .selected_session()
                .and_then(|s| s.pane.as_ref())
                .map(|p| p.pane_id.clone());
            let retargeted = target != last_preview_pane;
            if retargeted || last_preview.elapsed() >= PREVIEW_REFRESH {
                app.capture_selected_preview();
                last_preview = Instant::now();
                last_preview_pane = target;
                frame.mark();
            }
        } else if last_preview_pane.is_some() {
            last_preview_pane = None;
        }
        app.discovery_stalled_secs = refresher
            .running_for(Instant::now())
            .filter(|running| *running >= DISCOVERY_STALL)
            .map(|running| running.as_secs());
        if frame.due(Instant::now()) {
            terminal.draw(|f| draw(f, &mut app, SystemTime::now()))?;
        }

        let timeout = if refresher.in_flight() {
            RESULT_POLL
        } else {
            TICK_INTERVAL
        };
        if event::poll(timeout)? {
            let first = event::read()?;
            let pending = || -> io::Result<Option<Event>> {
                if event::poll(Duration::ZERO)? {
                    event::read().map(Some)
                } else {
                    Ok(None)
                }
            };
            if !handle_events(&mut app, first, pending)? {
                return Ok(());
            }
            frame.mark();
        }

        let triggered = watcher.as_ref().map(|w| w.drain()).unwrap_or(false);
        if let Some(discovery) = refresher
            .try_finish(Instant::now())
            .map_err(discovery_stopped)?
        {
            apply_discovery(&mut app, discovery);
            frame.mark();
        }
        refresher
            .poll_start(Instant::now(), triggered, || ())
            .map_err(discovery_stopped)?;
    }
}

/// Redraws after a change, and otherwise once per tick so ages keep moving.
#[derive(Default)]
struct FrameClock {
    last: Option<Instant>,
    dirty: bool,
}

impl FrameClock {
    fn mark(&mut self) {
        self.dirty = true;
    }

    fn due(&mut self, now: Instant) -> bool {
        let due = self.dirty
            || self
                .last
                .is_none_or(|last| now.saturating_duration_since(last) >= TICK_INTERVAL);
        if due {
            self.dirty = false;
            self.last = Some(now);
        }
        due
    }
}

/// Handles `first` and every event already queued behind it, so a burst of
/// keys is applied before the next redraw. Returns false when a key quits.
fn handle_events(
    app: &mut AppState,
    first: Event,
    mut pending: impl FnMut() -> io::Result<Option<Event>>,
) -> io::Result<bool> {
    let mut next = Some(first);
    while let Some(event) = next {
        if let Event::Key(k) = event
            && k.kind == KeyEventKind::Press
        {
            if !handle_key(app, k.code, k.modifiers) {
                return Ok(false);
            }
            app.clamp_selection();
        }
        next = pending()?;
    }
    Ok(true)
}

struct Discovery {
    client_width: u16,
    sessions: Vec<models::Session>,
    codex_errors: Vec<String>,
}

/// Discovery runs without aliases; the UI thread applies its current ones to
/// each result, so a rename or clear made meanwhile is never undone.
fn spawn_discovery(interval: Duration) -> Refresher<(), Discovery> {
    let mut digest_cache = transcript::DigestCache::new();
    let mut codex_cache = codex::CodexDigestCache::new();
    let no_aliases = HashMap::new();
    Refresher::spawn(interval, WATCHER_DEBOUNCE, move |()| {
        // `should_zoom_on_jump` decides auto-zoom from the calling client's
        // width, not the triage pane's (a laptop split-screen makes a narrow
        // pane on a wide client). Zero outside tmux disables auto-zoom.
        let client_width = tmux::current_client_width().unwrap_or(0);
        let sessions = snapshot::discover_sessions(
            SystemTime::now(),
            &mut digest_cache,
            &mut codex_cache,
            &no_aliases,
        );
        Discovery {
            client_width,
            sessions,
            codex_errors: codex_cache.discovery_errors.clone(),
        }
    })
}

fn discovery_stopped(WorkerGone(reason): WorkerGone) -> io::Error {
    io::Error::other(format!("session discovery stopped: {reason}"))
}

fn handle_key(app: &mut AppState, code: KeyCode, mods: KeyModifiers) -> bool {
    if app.key_help_open {
        match code {
            KeyCode::Char('c') if mods.contains(KeyModifiers::CONTROL) => return false,
            KeyCode::Esc | KeyCode::Char('?') | KeyCode::Char('q') => {
                app.key_help_open = false;
                app.pending_g = false;
            }
            _ => {}
        }
        return true;
    }

    if app.reply_active {
        match code {
            KeyCode::Char('c') if mods.contains(KeyModifiers::CONTROL) => return false,
            KeyCode::Esc => {
                app.cancel_reply();
                app.status_msg = Some("reply canceled".to_string());
            }
            KeyCode::Enter => {
                app.status_msg = Some(send_reply(app));
            }
            KeyCode::Char('w') if mods.contains(KeyModifiers::CONTROL) => {
                delete_prev_word(&mut app.reply_buffer);
            }
            KeyCode::Char('u') if mods.contains(KeyModifiers::CONTROL) => {
                app.reply_buffer.clear();
            }
            KeyCode::Char('h') if mods.contains(KeyModifiers::CONTROL) => {
                app.reply_buffer.pop();
            }
            KeyCode::Backspace => {
                app.reply_buffer.pop();
            }
            KeyCode::Char(c) if !mods.contains(KeyModifiers::CONTROL) => {
                app.reply_buffer.push(c);
            }
            _ => {}
        }
        return true;
    }

    if app.rename_active {
        match code {
            KeyCode::Char('c') if mods.contains(KeyModifiers::CONTROL) => return false,
            KeyCode::Esc => {
                app.cancel_rename();
                app.status_msg = Some("rename canceled".to_string());
            }
            KeyCode::Enter => {
                app.status_msg = app
                    .commit_rename_selected()
                    .or_else(|| Some("no session selected".to_string()));
            }
            KeyCode::Char('w') if mods.contains(KeyModifiers::CONTROL) => {
                delete_prev_word(&mut app.rename_buffer);
            }
            KeyCode::Char('u') if mods.contains(KeyModifiers::CONTROL) => {
                app.rename_buffer.clear();
            }
            KeyCode::Char('h') if mods.contains(KeyModifiers::CONTROL) => {
                app.rename_buffer.pop();
            }
            KeyCode::Backspace => {
                app.rename_buffer.pop();
            }
            KeyCode::Char(c) if !mods.contains(KeyModifiers::CONTROL) => {
                app.rename_buffer.push(c);
            }
            _ => {}
        }
        return true;
    }

    if app.spawn_picker_open {
        match code {
            KeyCode::Char('c') if mods.contains(KeyModifiers::CONTROL) => return false,
            KeyCode::Esc | KeyCode::Char('q') => {
                app.cancel_spawn_picker();
                app.status_msg = Some("new agent canceled".to_string());
            }
            KeyCode::Enter => {
                app.status_msg = Some(launch_new_agent_from_picker(app));
            }
            KeyCode::Char('?') => {
                app.key_help_open = true;
                app.pending_g = false;
            }
            KeyCode::Up | KeyCode::Char('k') => app.move_spawn_selection(-1),
            KeyCode::Down | KeyCode::Char('j') => app.move_spawn_selection(1),
            KeyCode::PageUp => app.move_spawn_selection(-10),
            KeyCode::PageDown => app.move_spawn_selection(10),
            KeyCode::Home => app.spawn_picker_selected = 0,
            KeyCode::End => {
                let len = app.spawn_cwd_choices().len();
                if len > 0 {
                    app.spawn_picker_selected = len - 1;
                }
            }
            _ => {}
        }
        return true;
    }

    // Filter edit mode. Printable keys go into the filter string; the rest
    // are wired to either common readline editing (Ctrl+W / Ctrl+U / Ctrl+H)
    // or table navigation (arrows / PgUp / PgDn) so the user can scroll the
    // filtered rows without first exiting edit mode. Enter keeps the filter
    // applied; Esc exits AND clears.
    if app.filter_active {
        match code {
            KeyCode::Char('c') if mods.contains(KeyModifiers::CONTROL) => return false,
            KeyCode::Esc => {
                app.filter.clear();
                app.filter_active = false;
            }
            KeyCode::Enter => {
                // Exit edit AND jump in one keystroke. Avoids the awkward
                // "press Enter to exit edit, press Enter again to jump"
                // dance — less/vim search confirm-and-go behavior.
                app.filter_active = false;
                return jump_to_selected(app);
            }
            // Readline-style line edits.
            KeyCode::Char('w') if mods.contains(KeyModifiers::CONTROL) => {
                delete_prev_word(&mut app.filter);
            }
            KeyCode::Char('u') if mods.contains(KeyModifiers::CONTROL) => {
                app.filter.clear();
            }
            KeyCode::Char('h') if mods.contains(KeyModifiers::CONTROL) => {
                app.filter.pop();
            }
            KeyCode::Backspace => {
                app.filter.pop();
            }
            // Navigation passes through to the table so the user can scan
            // filtered rows live. j/k are deliberately NOT here — they're
            // letters that must type into the filter.
            KeyCode::Up => app.move_selection(-1),
            KeyCode::Down => app.move_selection(1),
            KeyCode::PageUp => app.move_selection(-10),
            KeyCode::PageDown => app.move_selection(10),
            KeyCode::Char(c) => {
                app.filter.push(c);
            }
            _ => {}
        }
        return true;
    }
    // `g` is the first half of a `gg` chord (jump to top); `G` jumps to
    // bottom. Both the audit-log overlay and the main table support these
    // (and they share `pending_g` since the two key blocks are mutually
    // exclusive). Any non-`g` key clears the pending chord.
    // Audit-log overlay has its own input scheme: ↑↓/jk scrolls instead of
    // moving the table selection. Vim chords + half-page motion supported.
    if app.cost_overlay_open {
        let was_pending_g = app.pending_g;
        if !matches!(code, KeyCode::Char('g')) {
            app.pending_g = false;
        }
        match code {
            KeyCode::Char('q') => return false,
            KeyCode::Char('c') if mods.contains(KeyModifiers::CONTROL) => return false,
            KeyCode::Char('$') | KeyCode::Esc => {
                app.cost_overlay_open = false;
                app.cost_overlay_offset = 0;
                app.pending_g = false;
            }
            KeyCode::Char('?') => {
                app.key_help_open = true;
                app.pending_g = false;
            }
            KeyCode::Up | KeyCode::Char('k') => {
                app.cost_overlay_offset = app.cost_overlay_offset.saturating_sub(1);
            }
            KeyCode::Down | KeyCode::Char('j') => {
                app.cost_overlay_offset = app.cost_overlay_offset.saturating_add(1);
            }
            KeyCode::PageUp => {
                app.cost_overlay_offset = app.cost_overlay_offset.saturating_sub(10);
            }
            KeyCode::PageDown => {
                app.cost_overlay_offset = app.cost_overlay_offset.saturating_add(10);
            }
            KeyCode::Char('d') if mods.contains(KeyModifiers::CONTROL) => {
                app.cost_overlay_offset = app.cost_overlay_offset.saturating_add(10);
            }
            KeyCode::Char('u') if mods.contains(KeyModifiers::CONTROL) => {
                app.cost_overlay_offset = app.cost_overlay_offset.saturating_sub(10);
            }
            KeyCode::Char('g') => {
                if was_pending_g {
                    app.cost_overlay_offset = 0;
                    app.pending_g = false;
                } else {
                    app.pending_g = true;
                }
            }
            KeyCode::Char('G') => {
                app.cost_overlay_offset = u16::MAX;
            }
            KeyCode::Home => app.cost_overlay_offset = 0,
            KeyCode::End => app.cost_overlay_offset = u16::MAX,
            _ => {}
        }
        return true;
    }
    if app.mail.open {
        match code {
            KeyCode::Char('q') => return false,
            KeyCode::Char('c') if mods.contains(KeyModifiers::CONTROL) => return false,
            KeyCode::Char('M') | KeyCode::Esc => app.mail.close(),
            KeyCode::Up | KeyCode::Char('k') => app.mail.move_selection(-1),
            KeyCode::Down | KeyCode::Char('j') => app.mail.move_selection(1),
            KeyCode::PageDown => app.mail.offset = app.mail.offset.saturating_add(10),
            KeyCode::PageUp => app.mail.offset = app.mail.offset.saturating_sub(10),
            KeyCode::Char('d') if mods.contains(KeyModifiers::CONTROL) => {
                app.mail.offset = app.mail.offset.saturating_add(10);
            }
            KeyCode::Char('u') if mods.contains(KeyModifiers::CONTROL) => {
                app.mail.offset = app.mail.offset.saturating_sub(10);
            }
            KeyCode::Char('p') => app.mail.toggle_pending_only(),
            KeyCode::Char('a') => app.mail.toggle_agent_filter(),
            KeyCode::Enter => jump_to_mail_party(app),
            _ => {}
        }
        return true;
    }
    if app.audit_log_open {
        // `g` is special — it might be the first half of a `gg` chord, OR a
        // standalone half-page-down (`Ctrl-d` shape) on its own. We use `gg`
        // for top, `G` for bottom, `Ctrl-d`/`Ctrl-u` for half-page.
        let was_pending_g = app.pending_g;
        // Default: any key that isn't `g` clears the pending chord.
        if !matches!(code, KeyCode::Char('g')) {
            app.pending_g = false;
        }
        match code {
            KeyCode::Char('q') => return false,
            KeyCode::Char('c') if mods.contains(KeyModifiers::CONTROL) => return false,
            KeyCode::Char('l') | KeyCode::Char('H') | KeyCode::Esc => {
                app.audit_log_open = false;
                app.audit_log_offset = 0;
                app.pending_g = false;
            }
            KeyCode::Char('?') => {
                app.key_help_open = true;
                app.pending_g = false;
            }
            KeyCode::Up | KeyCode::Char('k') => {
                app.audit_log_offset = app.audit_log_offset.saturating_sub(1);
            }
            KeyCode::Down | KeyCode::Char('j') => {
                app.audit_log_offset = app.audit_log_offset.saturating_add(1);
            }
            KeyCode::PageUp => {
                app.audit_log_offset = app.audit_log_offset.saturating_sub(10);
            }
            KeyCode::PageDown => {
                app.audit_log_offset = app.audit_log_offset.saturating_add(10);
            }
            KeyCode::Char('d') if mods.contains(KeyModifiers::CONTROL) => {
                // Ctrl-D: half-page down (~10 lines).
                app.audit_log_offset = app.audit_log_offset.saturating_add(10);
            }
            KeyCode::Char('u') if mods.contains(KeyModifiers::CONTROL) => {
                // Ctrl-U: half-page up (~10 lines).
                app.audit_log_offset = app.audit_log_offset.saturating_sub(10);
            }
            KeyCode::Char('g') => {
                if was_pending_g {
                    // gg: jump to top.
                    app.audit_log_offset = 0;
                    app.pending_g = false;
                } else {
                    app.pending_g = true;
                }
            }
            KeyCode::Char('G') => {
                // Jump to bottom. The next draw's clamp will pull this back
                // to (total_lines - visible_height); using u16::MAX here is
                // a "snap to end" sentinel.
                app.audit_log_offset = u16::MAX;
            }
            KeyCode::Home => {
                app.audit_log_offset = 0;
            }
            KeyCode::End => {
                app.audit_log_offset = u16::MAX;
            }
            _ => {}
        }
        return true;
    }

    let was_pending_g = app.pending_g;
    if !matches!(code, KeyCode::Char('g')) {
        app.pending_g = false;
    }
    match code {
        KeyCode::Char('q') => return false,
        KeyCode::Char('c') if mods.contains(KeyModifiers::CONTROL) => return false,
        KeyCode::Up | KeyCode::Char('k') => app.move_selection(-1),
        KeyCode::Down | KeyCode::Char('j') => app.move_selection(1),
        KeyCode::Char('g') => {
            if was_pending_g {
                app.select_first();
                app.pending_g = false;
            } else {
                app.pending_g = true;
            }
        }
        KeyCode::Char('G') => app.select_last(),
        KeyCode::Char('?') => {
            app.key_help_open = true;
            app.status_msg = None;
        }
        KeyCode::Char(' ') => app.toggle_detail(),
        KeyCode::Char('p') => {
            app.toggle_preview();
            app.status_msg = Some(format!(
                "preview {}",
                if app.preview_open { "on" } else { "off" }
            ));
        }
        KeyCode::Char('>') if app.preview_open => {
            let pos = app.flip_preview_pos();
            app.status_msg = Some(format!(
                "preview: {}",
                match pos {
                    ui::PreviewPos::Right => "right",
                    ui::PreviewPos::Bottom => "bottom",
                }
            ));
        }
        KeyCode::Char('m') => {
            app.toggle_mute_selected();
        }
        KeyCode::Char('M') => {
            let hovered = app.selected_session().map(|s| s.pid);
            app.mail.open(&app.sessions, hovered);
        }
        KeyCode::Char('*') => {
            if let Some((now_pinned, label)) = app.toggle_pin_selected() {
                app.status_msg = Some(format!(
                    "{}: {label}",
                    if now_pinned { "pinned" } else { "unpinned" }
                ));
            } else {
                app.status_msg = Some("no session selected".to_string());
            }
        }
        KeyCode::Char('w') => {
            if let Some((now_watching, label)) = app.toggle_watch_selected() {
                app.status_msg = Some(format!(
                    "{}: {label}",
                    if now_watching {
                        "watching"
                    } else {
                        "unwatched"
                    }
                ));
            } else {
                app.status_msg = Some("no session selected".to_string());
            }
        }
        KeyCode::Char('R') => {
            if app.start_rename_selected().is_some() {
                app.status_msg = None;
            } else {
                app.status_msg = Some("no session selected".to_string());
            }
        }
        KeyCode::Char('N') => {
            app.start_spawn_picker();
            app.status_msg = None;
        }
        KeyCode::Char('a') => app.status_msg = Some(deliver_approve(app)),
        KeyCode::Char('d') => app.status_msg = Some(deliver_deny(app)),
        KeyCode::Char('A') => {
            app.toggle_autonomous();
            app.status_msg = Some(format!(
                "autonomous mode: {}",
                if app.autonomous { "ON" } else { "off" }
            ));
        }
        KeyCode::Char('B') => {
            let auditor = &mut app.config.auditor;
            auditor.backend = auditor.backend.toggled();
            app.status_msg = Some(format!(
                "auditor: {} ({}) for this session; [auditor].backend sets the startup default",
                auditor.backend.as_str(),
                auditor.effective_model().unwrap_or("CLI default model")
            ));
        }
        KeyCode::Char('P') => {
            app.toggle_phone_push();
            app.status_msg = Some(format!(
                "phone push: {}",
                if app.phone_push_enabled { "ON" } else { "off" }
            ));
        }
        // `l` = log (the easy primary); `H` = History (kept as an alias so
        // existing muscle memory still works).
        KeyCode::Char('l') | KeyCode::Char('H') => {
            app.toggle_audit_log();
            app.status_msg = Some(format!(
                "audit log {}",
                if app.audit_log_open { "open" } else { "closed" }
            ));
        }
        KeyCode::Char('$') => {
            app.toggle_cost_overlay();
            app.status_msg = Some(format!(
                "cost overlay {}",
                if app.cost_overlay_open {
                    "open"
                } else {
                    "closed"
                }
            ));
        }
        KeyCode::Char('/') => {
            // Enter filter edit mode without clearing the existing query,
            // so the user can keep refining a typed string. Esc inside
            // edit mode is the clear path.
            app.filter_active = true;
            app.pending_g = false;
        }
        KeyCode::Char('r') => {
            if app.start_reply_selected().is_some() {
                app.status_msg = None;
            } else {
                app.status_msg = Some("no tmux pane for reply target".to_string());
            }
        }
        KeyCode::Enter => return jump_to_selected(app),
        _ => {}
    }
    true
}

fn send_reply(app: &mut AppState) -> String {
    if app.reply_buffer.trim().is_empty() {
        return "reply is empty".to_string();
    }
    let Some(target) = app.reply_target.clone() else {
        app.cancel_reply();
        return "no reply target".to_string();
    };
    let body = app.reply_buffer.clone();
    app.cancel_reply();
    match agent_comm::send_user_reply(&target, &body) {
        Ok(msg) => msg,
        Err(e) => format!("reply failed: {e}"),
    }
}

fn launch_new_agent_from_picker(app: &mut AppState) -> String {
    let Some(cwd) = app.selected_spawn_cwd() else {
        app.cancel_spawn_picker();
        return "no working directory selected".to_string();
    };
    let provider = app.config.new_agent.provider.name();
    match spawn_agent::launch(&app.config.new_agent, &cwd) {
        Ok(outcome) => {
            app.cancel_spawn_picker();
            format!(
                "launched {provider} in window {} ({})",
                outcome.window_name,
                cwd.display()
            )
        }
        Err(e) => {
            app.cancel_spawn_picker();
            format!("launch failed: {e}")
        }
    }
}

/// Approve via whichever path is wired: in Hook mode, prefer the hook decision
/// file; if there's no pending UUID (e.g. Claude is in `permission_mode=auto`
/// and our hook bailed), fall back to tmux send-keys when the selected session
/// is genuinely paused. Tmux mode always sends keys directly. Returns the
/// status-bar string to show.
fn deliver_approve(app: &AppState) -> String {
    let Some(selected) = app.selected_session() else {
        return "no session selected".to_string();
    };
    match selected.provider {
        models::Provider::Pi => return PI_HAS_NO_PROMPTS.to_string(),
        models::Provider::Opencode => return deliver_opencode_decision(selected, true),
        models::Provider::Codex => return deliver_codex_decision(selected, true),
        models::Provider::Claude => {}
    }

    if app.approval_mode == models::ApprovalMode::Hook
        && let Some(uuid) = app.oldest_pending_uuid()
    {
        approval::approve(&uuid);
        return "approved (hook)".to_string();
    }
    let target = app
        .selected_session()
        .filter(|s| s.status == "waiting" || s.pane_blocked)
        .and_then(|s| s.pane.as_ref().map(|p| p.target.clone()));
    let Some(t) = target else {
        return "session not at a prompt (or no pane)".to_string();
    };
    // Just Enter — Claude's permission prompt defaults the highlight to
    // option 1 (Yes). Sending a literal "1" first used to be belt-and-
    // suspenders, but in the status-stale window where the prompt has
    // already been dismissed the "1" lands as text in the chat input.
    // Enter on an empty prompt is a no-op; "1" is visible damage.
    match tmux::send_keys(&t, &["Enter"]) {
        Ok(()) if app.approval_mode == models::ApprovalMode::Hook => {
            format!("approved → {t} (tmux fallback)")
        }
        Ok(()) => format!("approved → {t}"),
        Err(e) => format!("approve failed: {e}"),
    }
}

fn deliver_deny(app: &AppState) -> String {
    let Some(selected) = app.selected_session() else {
        return "no session selected".to_string();
    };
    match selected.provider {
        models::Provider::Pi => return PI_HAS_NO_PROMPTS.to_string(),
        models::Provider::Opencode => return deliver_opencode_decision(selected, false),
        models::Provider::Codex => return deliver_codex_decision(selected, false),
        models::Provider::Claude => {}
    }

    if app.approval_mode == models::ApprovalMode::Hook
        && let Some(uuid) = app.oldest_pending_uuid()
    {
        approval::deny(&uuid, "denied via triage");
        return "denied (hook)".to_string();
    }
    let target = app
        .selected_session()
        .filter(|s| s.status == "waiting" || s.pane_blocked)
        .and_then(|s| s.pane.as_ref().map(|p| p.target.clone()));
    let Some(t) = target else {
        return "session not at a prompt (or no pane)".to_string();
    };
    match tmux::send_keys(&t, &["Escape"]) {
        Ok(()) if app.approval_mode == models::ApprovalMode::Hook => {
            format!("denied → {t} (tmux fallback)")
        }
        Ok(()) => format!("denied → {t}"),
        Err(e) => format!("deny failed: {e}"),
    }
}

const PI_HAS_NO_PROMPTS: &str = "pi has no permission prompts to answer";

/// The dashboard waits at most this long on the opencode server.
const OPENCODE_DECISION_TIMEOUT: Duration = Duration::from_secs(1);

fn deliver_opencode_decision(s: &models::Session, approve: bool) -> String {
    match agent_comm::decide_seen_opencode_permission(
        s,
        approve,
        OPENCODE_DECISION_TIMEOUT,
        "triage dashboard",
    ) {
        Ok(summary) if approve => format!("approved opencode once: {summary}"),
        Ok(summary) => format!("denied opencode: {summary}"),
        Err(e) if approve => format!("opencode approve failed: {e}"),
        Err(e) => format!("opencode deny failed: {e}"),
    }
}

fn deliver_codex_decision(s: &models::Session, approve: bool) -> String {
    if s.state != models::AttentionState::Blocked || !s.approval_prompt_pending {
        return "codex session not blocked".to_string();
    }
    let Some(target) = s.pane.as_ref().map(|p| p.target.clone()) else {
        return "codex session has no pane".to_string();
    };
    match route_codex_decision(&target, approve) {
        Ok(()) if approve => format!("approved codex → {target}"),
        Ok(()) => format!("denied codex → {target}"),
        Err(e) if approve => format!("codex approve failed: {e}"),
        Err(e) => format!("codex deny failed: {e}"),
    }
}

fn route_codex_decision(target: &str, approve: bool) -> Result<(), String> {
    let Some(content) = tmux::capture_pane_tail(target, 80) else {
        return Err(format!("prompt check failed: {target}"));
    };
    if !tmux::has_codex_permission_prompt(&content) {
        return Err("prompt no longer visible".to_string());
    }
    let Some(selected) = tmux::codex_selected_permission_choice(&content) else {
        return Err("prompt has no selected choice".to_string());
    };
    if approve && selected != tmux::CodexPromptChoice::Yes {
        return Err("Yes is not selected".to_string());
    }

    let key = if approve { "Enter" } else { "Escape" };
    tmux::send_keys(target, &[key]).map_err(|e| e.to_string())
}

fn apply_discovery(app: &mut AppState, discovery: Discovery) {
    app.last_client_width = discovery.client_width;
    let mut sessions = discovery.sessions;
    ui::apply_aliases_to_sessions(&mut sessions, &app.aliases);

    if !discovery.codex_errors.is_empty() {
        app.status_msg = Some(format!(
            "Codex discovery unavailable: {}",
            discovery.codex_errors.join("; ")
        ));
        return;
    }
    if app
        .status_msg
        .as_deref()
        .is_some_and(|message| message.starts_with("Codex discovery unavailable:"))
    {
        app.status_msg = None;
    }

    snapshot::retain_dashboard_sessions(&mut sessions);

    // Auto-unmute any session whose user-text timestamp has advanced past the
    // mute-at time. The user typing in a muted pane is the strongest possible
    // signal that they want it surfaced again. Mute entries for sessions that
    // are no longer live are kept on disk — the session might come back when
    // the user opens that pane again.
    let mute_count_before = app.muted.len();
    app.muted.retain(|key, mute_at| {
        let session = sessions
            .iter()
            .find(|s| s.cwd == key.cwd && s.started_at_ms == key.started_at_ms);
        match session {
            // Not currently live — keep the entry; it'll apply if the session
            // shows up again, and become orphaned otherwise (still harmless).
            None => true,
            Some(s) => !matches!(s.last_prompt_at, Some(ts) if ts > *mute_at),
        }
    });
    for s in &mut sessions {
        let key = crate::persist::MuteKey {
            cwd: s.cwd.clone(),
            started_at_ms: s.started_at_ms,
        };
        s.muted = app.muted.contains_key(&key);
        s.watched = app.watched.contains(&key);
        // Pin and mute are mutually exclusive; toggles enforce it, but guard
        // here too so any legacy state.json with both set honors mute-wins.
        s.pinned = app.pinned.contains(&key) && !s.muted;
    }
    if app.muted.len() != mute_count_before {
        app.persist_state();
    }

    drive_autonomous(app, &sessions);

    snapshot::sort_sessions(&mut sessions);

    // Fire notifications when a session transitions into an actionable state.
    // The first refresh only establishes a baseline so restarting triage does
    // not replay alerts for sessions that were already Blocked or Error.
    //
    // A Blocked transition with an auditor actually in flight is deferred:
    // APPROVE/DENY need no user action, while WAIT (including audit/routing
    // failure) emits the full alert from `drive_autonomous`. If auto mode
    // cannot start an audit because there is no captured request, alert now.
    for s in &sessions {
        if s.muted {
            continue;
        }
        let auto_audit_in_flight = app.audit_in_flight.contains_key(&s.pid);
        if !should_alert_actionable_transition(
            app.notifications_armed,
            s.state,
            app.last_states.get(&s.pid).copied(),
            auto_audit_in_flight,
        ) {
            continue;
        }
        notify_os::alert(s, &app.config, app.phone_push_enabled);
    }
    // T-81 watch fire: any watched session that just transitioned into
    // `JustFinished` gets a "finished" banner (Mac local + ntfy gated on the
    // phone toggle). Watch is sticky — we deliberately do NOT remove from
    // `app.watched`; the user clears it with `w` when they're done.
    for s in &sessions {
        if !s.watched {
            continue;
        }
        if s.state != models::AttentionState::JustFinished {
            continue;
        }
        let prev = app.last_states.get(&s.pid).copied();
        if prev == Some(models::AttentionState::JustFinished) {
            continue;
        }
        notify_os::notify_session_done(s, &app.config, app.phone_push_enabled);
    }
    app.last_states = sessions.iter().map(|s| (s.pid, s.state)).collect();
    app.notifications_armed = true;

    app.replace_sessions(sessions);
    maintain_mailbox(app);
    app.status_msg = None;
}

fn should_alert_actionable_transition(
    notifications_armed: bool,
    state: models::AttentionState,
    previous: Option<models::AttentionState>,
    auto_audit_in_flight: bool,
) -> bool {
    if !notifications_armed || previous == Some(state) {
        return false;
    }
    match state {
        models::AttentionState::Error => true,
        models::AttentionState::Blocked => !auto_audit_in_flight,
        _ => false,
    }
}

fn audit_verdict_needs_attention(decision: &str) -> bool {
    decision == "WAIT"
}

fn is_auto_auditable_blocked(s: &models::Session) -> bool {
    s.provider != models::Provider::Pi && s.state == models::AttentionState::Blocked
}

#[derive(Debug)]
struct AutoAuditPayload {
    tool_name: String,
    tool_input: String,
    pending: Option<approval::PendingApproval>,
    claude_prompt: Option<tmux::ClaudePermissionPrompt>,
    opencode_request: Option<opencode_api::Permission>,
}

/// Identity of the prompt on screen: the hook's pending uuid or opencode's
/// request id when there is one, otherwise the tool name plus its full input.
fn prompt_fingerprint(payload: &AutoAuditPayload) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    match (&payload.pending, &payload.opencode_request) {
        (Some(pending), _) => pending.uuid.hash(&mut hasher),
        (None, Some(request)) => request.id.hash(&mut hasher),
        // The tool name is left out: a pane-scraped prompt is first seen as
        // "?" and gets its name a tick later, which must not re-audit it.
        (None, None) => payload.tool_input.hash(&mut hasher),
    }
    hasher.finish()
}

fn audit_payload_for_session(
    s: &models::Session,
    mode: models::ApprovalMode,
) -> Option<AutoAuditPayload> {
    match s.provider {
        models::Provider::Claude => audit_payload_for_claude(s, mode),
        models::Provider::Pi => None,
        models::Provider::Opencode => {
            let [request] = s.opencode_permissions.as_slice() else {
                return None;
            };
            Some(AutoAuditPayload {
                tool_name: request.action.clone(),
                tool_input: request.summary(),
                pending: None,
                claude_prompt: None,
                opencode_request: Some(request.clone()),
            })
        }
        models::Provider::Codex => {
            audit_payload_for_codex(s).map(|(tool_name, tool_input)| AutoAuditPayload {
                tool_name,
                tool_input,
                pending: None,
                claude_prompt: None,
                opencode_request: None,
            })
        }
    }
}

fn is_auto_auditable_claude_tool(tool_name: &str) -> bool {
    !matches!(
        tool_name
            .rsplit(['.', ':'])
            .next()
            .unwrap_or(tool_name)
            .to_ascii_lowercase()
            .as_str(),
        "askuserquestion"
            | "userquestion"
            | "exitplanmode"
            | "request_user_input"
            | "request_user_input_async"
    )
}

/// Why a Blocked Claude session shows a permission prompt that auto mode could
/// not read, plus the screen it failed on. `None` when the prompt is readable,
/// is a question or plan for the human, or there is no prompt at all.
fn unreadable_claude_prompt(content: &str) -> Option<&'static str> {
    if !tmux::has_claude_option_menu(&tmux::strip_ansi(content))
        || tmux::has_claude_user_choice_prompt(content)
    {
        return None;
    }
    tmux::claude_permission_prompt_checked(content).err()
}

const UNPARSED_CAPTURES_KEPT: usize = 20;

/// Save the screen auto mode could not read, so the next parser regression
/// becomes a fixture instead of a guess. Prunes to the newest captures.
fn save_unparsed_capture(pid: u32, content: &str) -> Option<std::path::PathBuf> {
    let dir = std::path::PathBuf::from(std::env::var_os("HOME")?).join(".config/triage/unparsed");
    std::fs::create_dir_all(&dir).ok()?;
    let ts = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let path = dir.join(format!("{ts}-{pid}.txt"));
    std::fs::write(&path, content).ok()?;
    let mut files: Vec<_> = std::fs::read_dir(&dir)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .collect();
    files.sort();
    let excess = files.len().saturating_sub(UNPARSED_CAPTURES_KEPT);
    for old in &files[..excess] {
        let _ = std::fs::remove_file(old);
    }
    Some(path)
}

/// Auto mode skips a prompt it cannot read, which otherwise looks like it
/// simply is not running. Say so in the audit note, keep the screen, and
/// alert if the session was already Blocked (a fresh transition alerts on its
/// own).
fn note_unreadable_prompt(app: &mut ui::AppState, s: &models::Session) {
    use std::hash::{Hash, Hasher};
    if s.provider != models::Provider::Claude {
        return;
    }
    let Some(content) = s
        .pane
        .as_ref()
        .and_then(|pane| tmux::capture_pane_visible_ansi(&pane.target))
    else {
        return;
    };
    let Some(reason) = unreadable_claude_prompt(&content) else {
        return;
    };
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    reason.hash(&mut hasher);
    content.hash(&mut hasher);
    let fp = hasher.finish();
    if app.auto_skip_noted.insert(s.pid, fp) == Some(fp) {
        return;
    }
    let saved = save_unparsed_capture(s.pid, &content)
        .map(|p| format!(" (screen saved to {})", p.display()))
        .unwrap_or_default();
    app.audit_notes.insert(
        s.pid,
        (
            SystemTime::now(),
            format!("WAIT — auto mode could not read this prompt: {reason}{saved}"),
        ),
    );
    if app.last_states.get(&s.pid) == Some(&models::AttentionState::Blocked) {
        notify_os::alert(s, &app.config, app.phone_push_enabled);
    }
}

fn audit_payload_for_claude(
    s: &models::Session,
    mode: models::ApprovalMode,
) -> Option<AutoAuditPayload> {
    let content = s
        .pane
        .as_ref()
        .and_then(|pane| tmux::capture_pane_visible_ansi(&pane.target));
    claude_audit_payload(s, content.as_deref(), mode)
}

fn claude_audit_payload(
    s: &models::Session,
    content: Option<&str>,
    mode: models::ApprovalMode,
) -> Option<AutoAuditPayload> {
    if content.is_some_and(tmux::has_claude_user_choice_prompt) {
        return None;
    }
    let claude_prompt = content.and_then(tmux::claude_permission_prompt);
    if mode == models::ApprovalMode::Hook
        && let Some(pending) = s
            .pending_approvals
            .iter()
            .find(|pending| pending.session_id == s.session_id && pending.cwd == s.cwd)
    {
        if !is_auto_auditable_claude_tool(&pending.tool_name) {
            return None;
        }
        return Some(AutoAuditPayload {
            tool_name: pending.tool_name.clone(),
            tool_input: pending.tool_input_full.clone(),
            pending: Some(pending.clone()),
            claude_prompt,
            opencode_request: None,
        });
    }
    let prompt = claude_prompt?;
    let tool_name = s
        .last_tool_use
        .as_ref()
        .map(|(name, _)| name.clone())
        .or_else(|| {
            s.waiting_for
                .as_deref()
                .and_then(|w| w.strip_prefix("approve "))
                .map(String::from)
        })
        .unwrap_or_else(|| "?".to_string());
    if !is_auto_auditable_claude_tool(&tool_name) {
        return None;
    }
    Some(AutoAuditPayload {
        tool_name,
        tool_input: prompt.body.clone(),
        pending: None,
        claude_prompt: Some(prompt),
        opencode_request: None,
    })
}

fn audit_payload_for_codex(s: &models::Session) -> Option<(String, String)> {
    let pane = s.pane.as_ref()?;
    let content = tmux::capture_pane_tail(&pane.target, 80)?;
    if !tmux::has_codex_permission_prompt(&content)
        || tmux::codex_selected_permission_choice(&content).is_none()
    {
        return None;
    }
    let tool_name = s
        .last_tool_use
        .as_ref()
        .map(|(name, _)| name.clone())
        .unwrap_or_else(|| "codex tool".to_string());
    let tool_input = tmux::parse_codex_pending_full(&content)
        .or_else(|| s.last_tool_use.as_ref().map(|(_, brief)| brief.clone()))?;
    Some((tool_name, tool_input))
}

/// T-56: autonomous-mode driver. Runs every refresh tick whether the toggle is
/// on or off — drains finished verdicts (so an in-flight worker doesn't leak
/// channel capacity after toggle-off) and clears stale `audit_decided` entries.
/// Only the spawn-new-workers path is gated on `app.autonomous`.
///
/// Invariants:
/// - one worker per pid at a time (`audit_in_flight`)
/// - one decision per (cwd, started_at_ms) per Blocked spell (`audit_decided`,
///   reset when the session leaves Blocked)
/// - muted sessions are skipped in both routing and spawning
/// - if the user toggled autonomous off while a worker was running, the
///   returning verdict is logged in `audit_notes` for visibility but NOT
///   actioned
fn drive_autonomous(app: &mut ui::AppState, sessions: &[models::Session]) {
    use std::collections::HashSet;

    // Reset audit_decided for sessions that have left the Blocked state. Next
    // time they pause on a permission prompt we'll audit again.
    let blocked_keys: HashSet<persist::MuteKey> = sessions
        .iter()
        .filter(|s| is_auto_auditable_blocked(s))
        .map(|s| persist::MuteKey {
            cwd: s.cwd.clone(),
            started_at_ms: s.started_at_ms,
        })
        .collect();
    app.audit_decided.retain(|k, _| blocked_keys.contains(k));
    let blocked_pids: HashSet<u32> = sessions
        .iter()
        .filter(|s| is_auto_auditable_blocked(s))
        .map(|s| s.pid)
        .collect();
    app.auto_skip_noted
        .retain(|pid, _| blocked_pids.contains(pid));

    // Drain returning verdicts. Routing happened in the worker thread (so the
    // decision file lands before the claim is removed and the hook reacts).
    // Here we just record state + emit a status message. Action gated on
    // app.autonomous: if the user toggled off mid-flight, we still want the
    // note for visibility, but the worker already routed — that's a known
    // race, mitigated by the "session no longer Blocked" check the worker
    // would skip on.
    while let Ok(v) = app.audit_rx.try_recv() {
        app.audit_in_flight.remove(&v.pid);
        // Include cost + duration alongside the decision so the user can see
        // what each audit ran them ($) and how long Sonnet took (rate-limit
        // diagnosis). Both fields are None on subprocess failures.
        let perf = match (v.cost_usd, v.duration_ms) {
            (Some(c), Some(ms)) => {
                format!(" ({:.1}s, ${:.4})", ms as f64 / 1000.0, c)
            }
            (Some(c), None) => format!(" (${:.4})", c),
            (None, Some(ms)) => format!(" ({:.1}s)", ms as f64 / 1000.0),
            (None, None) => String::new(),
        };
        let note = format!("{}{} — {}", v.decision, perf, v.reason);
        app.audit_notes.insert(v.pid, (SystemTime::now(), note));
        if !app.autonomous {
            continue;
        }
        let Some(s) = sessions
            .iter()
            .find(|s| s.pid == v.pid && is_auto_auditable_blocked(s) && !s.muted)
        else {
            continue;
        };
        let key = persist::MuteKey {
            cwd: s.cwd.clone(),
            started_at_ms: s.started_at_ms,
        };
        app.audit_decided.insert(key, v.prompt_fp);
        app.status_msg = Some(format!(
            "auditor {}: pid {} ({})",
            v.decision, v.pid, v.tool_name
        ));
        // WAIT is the first point where this prompt actually needs the user.
        // Audit subprocess failures and APPROVE/DENY routing failures are
        // normalized to WAIT, so they take the same desktop + optional phone
        // path. APPROVE/DENY remain silent.
        if audit_verdict_needs_attention(&v.decision) {
            notify_os::alert(s, &app.config, app.phone_push_enabled);
        }
    }

    if !app.autonomous {
        return;
    }

    // Spawn new workers for Blocked sessions not in flight, not yet decided,
    // not muted, and with an actual tool_use to feed the auditor.
    for s in sessions
        .iter()
        .filter(|s| is_auto_auditable_blocked(s) && !s.muted)
    {
        if app.audit_in_flight.contains_key(&s.pid) {
            continue;
        }
        let key = persist::MuteKey {
            cwd: s.cwd.clone(),
            started_at_ms: s.started_at_ms,
        };
        let Some(payload) = audit_payload_for_session(s, app.approval_mode) else {
            note_unreadable_prompt(app, s);
            continue;
        };
        let prompt_fp = prompt_fingerprint(&payload);
        if app.audit_decided.get(&key) == Some(&prompt_fp) {
            continue;
        }
        if s.provider == models::Provider::Claude
            && (app.approval_mode != models::ApprovalMode::Hook || payload.pending.is_none())
            && payload.claude_prompt.is_none()
        {
            continue;
        }
        let intent = s
            .last_prompt
            .clone()
            .unwrap_or_else(|| "(unknown)".to_string());
        // Pass the away_summary recap as broader work context so the auditor
        // doesn't have to anchor the entire decision on the most recent
        // user message (which is often a refinement question, not a
        // green-light directive).
        let recent_recap = s.headline.clone();
        let pid = s.pid;
        let cwd = s.cwd.clone();
        // Capture everything the worker thread needs to route the decision
        // synchronously (so the decision file lands BEFORE remove_claim
        // signals the hook). The hook path needs the uuid; tmux fallback
        // needs the pane target; we capture both and let the worker pick.
        let uuid = payload.pending.as_ref().map(|a| a.uuid.clone());
        let pane_target = s.pane.as_ref().map(|p| p.target.clone());
        let pane_id = s.pane.as_ref().map(|p| p.pane_id.clone());
        let opencode_target = (s.provider == models::Provider::Opencode).then(|| s.clone());
        let audit_input = match (&payload.pending, &payload.claude_prompt) {
            (None, Some(prompt)) => prompt.audit_body(&app.config.auditor.claude_footer_trims),
            _ => &payload.tool_input,
        }
        .to_string();
        let provider = s.provider;
        let approval_mode = app.approval_mode;
        let tx = app.audit_tx.clone();
        let auditor_config = app.config.auditor.clone();
        // Stake the claim BEFORE spawning so the hook sees it on its next
        // poll (within 500ms) and extends its deadline.
        if let Some(ref uuid) = uuid {
            approval::write_claim(uuid);
        }
        app.audit_in_flight.insert(pid, SystemTime::now());
        std::thread::spawn(move || {
            let prepared = match (&opencode_target, &payload.opencode_request) {
                (Some(target), Some(seen)) => {
                    agent_comm::opencode_audit_input(&target.session_id, seen)
                        .map(|(input, prompt)| (input, prompt.unwrap_or(intent)))
                }
                _ => Ok((audit_input, intent)),
            };
            let mut v = match prepared {
                Ok((tool_input, intent)) => auditor::run_audit(
                    pid,
                    &cwd,
                    recent_recap.as_deref(),
                    &intent,
                    &payload.tool_name,
                    &tool_input,
                    &auditor_config,
                ),
                Err(reason) => auditor::Verdict {
                    pid,
                    decision: "WAIT".to_string(),
                    reason,
                    tool_name: payload.tool_name.clone(),
                    cost_usd: None,
                    duration_ms: None,
                    prompt_fp: 0,
                },
            };
            v.prompt_fp = prompt_fp;
            // Route APPROVE/DENY here so the decision file lands BEFORE
            // remove_claim. WAIT writes nothing — the hook sees claim removal
            // with no decision and bails to Claude's native flow. Codex has
            // no hook path, so route it through the same fresh prompt check
            // as manual `a`/`d`.
            let route_result = match (provider, v.decision.as_str()) {
                (models::Provider::Claude, "APPROVE" | "DENY") => route_auto_claude_decision(
                    approval_mode,
                    &payload,
                    pane_target.as_deref(),
                    v.decision == "APPROVE",
                    &v.reason,
                ),
                (models::Provider::Codex, "APPROVE") => {
                    if let Some(target) = pane_target.as_deref() {
                        route_codex_decision(target, true)
                    } else {
                        Err("codex session has no pane".to_string())
                    }
                }
                (models::Provider::Codex, "DENY") => {
                    if let Some(target) = pane_target.as_deref() {
                        route_codex_decision(target, false)
                    } else {
                        Err("codex session has no pane".to_string())
                    }
                }
                (models::Provider::Opencode, "APPROVE" | "DENY") => match &opencode_target {
                    Some(target) => agent_comm::decide_seen_opencode_permission(
                        target,
                        v.decision == "APPROVE",
                        OPENCODE_DECISION_TIMEOUT,
                        "triage auditor",
                    )
                    .map(|_| ()),
                    None => Err("no opencode session".to_string()),
                },
                _ => Ok(()), // WAIT: leave for human
            };
            if let Err(e) = route_result {
                let audited_decision = v.decision.clone();
                v.decision = "WAIT".to_string();
                v.reason = format!("auditor {audited_decision} but routing failed: {e}");
            }
            // A hook denial carries its reason in the block message. Every other
            // denial is an Escape, which the agent reads as its user rejecting
            // the call, so say who really denied it and why.
            let hook_denied =
                approval_mode == models::ApprovalMode::Hook && payload.pending.is_some();
            let denial_notice = (v.decision == "DENY" && !hook_denied)
                .then(|| pane_id.map(|id| (id, v.tool_name.clone(), v.reason.clone())))
                .flatten();
            let _ = tx.send(v);
            if let Some(uuid) = uuid {
                approval::remove_claim(&uuid);
            }
            if let Some((id, tool, reason)) = denial_notice {
                let _ = agent_comm::send_auditor_denial(&id, &tool, &reason);
            }
        });
    }
}

fn route_auto_claude_decision(
    mode: models::ApprovalMode,
    payload: &AutoAuditPayload,
    target: Option<&str>,
    approve: bool,
    reason: &str,
) -> Result<(), String> {
    let content = target.and_then(tmux::capture_pane_visible_ansi);
    if target.is_some() && content.is_none() {
        return Err("permission capture failed".to_string());
    }
    if content
        .as_deref()
        .is_some_and(tmux::has_claude_user_choice_prompt)
    {
        return Err("user-choice prompt is visible".to_string());
    }
    if mode == models::ApprovalMode::Hook
        && let Some(expected) = &payload.pending
    {
        let pending = approval::read_pending();
        if !pending
            .iter()
            .any(|current| same_pending_permission(expected, current))
        {
            return Err("hook permission changed or ended".to_string());
        }
        if approve {
            approval::approve(&expected.uuid);
        } else {
            approval::deny(&expected.uuid, reason);
        }
        return Ok(());
    }
    let expected = payload
        .claude_prompt
        .as_ref()
        .ok_or("no audited pane permission")?;
    let current = content
        .as_deref()
        .and_then(tmux::claude_permission_prompt)
        .ok_or("permission prompt no longer visible")?;
    validate_claude_auto_route(expected, &current, approve)?;
    tmux::send_keys(
        target.ok_or("session has no pane")?,
        &[if approve { "Enter" } else { "Escape" }],
    )
    .map_err(|e| e.to_string())
}

fn same_pending_permission(
    expected: &approval::PendingApproval,
    current: &approval::PendingApproval,
) -> bool {
    expected.uuid == current.uuid
        && expected.session_id == current.session_id
        && expected.cwd == current.cwd
        && expected.tool_name == current.tool_name
        && expected.tool_input_full == current.tool_input_full
        && is_auto_auditable_claude_tool(&current.tool_name)
}

fn validate_claude_auto_route(
    expected: &tmux::ClaudePermissionPrompt,
    current: &tmux::ClaudePermissionPrompt,
    approve: bool,
) -> Result<(), String> {
    if expected.body != current.body {
        return Err("permission action changed during audit".to_string());
    }
    if approve && !current.approval_selected {
        return Err("an approval option is not selected".to_string());
    }
    Ok(())
}

fn setup_terminal() -> io::Result<Terminal<CrosstermBackend<io::Stdout>>> {
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen)?;
    Terminal::new(CrosstermBackend::new(stdout))
}

fn restore_terminal() -> io::Result<()> {
    disable_raw_mode()?;
    execute!(io::stdout(), LeaveAlternateScreen)?;
    Ok(())
}

/// Readline-style Ctrl+W: delete the last word from `s`. Strips trailing
/// whitespace first (so `foo bar  <^W>` becomes `foo `), then pops
/// non-whitespace until the word is gone (so the next press gets `foo`).
fn delete_prev_word(s: &mut String) {
    while s.ends_with(char::is_whitespace) {
        s.pop();
    }
    while let Some(c) = s.chars().last() {
        if c.is_whitespace() {
            break;
        }
        s.pop();
    }
}

/// Jump to the currently-selected session's pane. Returns the value to
/// propagate from `handle_key` — `false` only when `exit_on_jump` is set
/// and the jump succeeded (popup-launch lifecycle). On success the filter
/// is cleared so the next visit starts unfiltered; on failure the filter
/// stays so the user can retry without retyping.
fn jump_to_mail_party(app: &mut AppState) {
    let target = app
        .mail
        .jump_pid()
        .and_then(|pid| app.sessions.iter().find(|s| s.pid == pid))
        .and_then(|s| s.pane.as_ref())
        .map(|p| p.target.clone());
    let Some(target) = target else {
        app.status_msg = Some("that agent has no live pane".to_string());
        return;
    };
    match tmux::jump_to(&target, app.should_zoom_on_jump()) {
        Ok(()) => {
            app.mail.close();
            app.status_msg = Some(format!("jumped → {target}"));
        }
        Err(e) => app.status_msg = Some(format!("jump failed: {e}")),
    }
}

/// Reconcile, nudge wake helpers for mail that has waited, and apply
/// retention once a day — off the draw thread, one pass at a time.
fn maintain_mailbox(app: &mut AppState) {
    use std::sync::atomic::Ordering;
    const NUDGE_AFTER_MS: u64 = 10_000;
    const PURGE_EVERY: Duration = Duration::from_secs(24 * 60 * 60);
    if app.mail.due() {
        app.mail.rescan(&app.sessions);
    } else {
        return;
    }
    if app.mail_worker_busy.swap(true, Ordering::SeqCst) {
        return;
    }
    let purge_days = app
        .mail_purged_at
        .is_none_or(|t| t.elapsed() >= PURGE_EVERY)
        .then_some(app.config.send.retention_days);
    if purge_days.is_some() {
        app.mail_purged_at = Some(std::time::Instant::now());
    }
    let busy = app.mail_worker_busy.clone();
    std::thread::spawn(move || {
        let store = mailbox::Store::open_default();
        if let Err(e) = reconcile::reconcile_all(&store) {
            store.log_hook_error("tui reconcile", &e);
        }
        let now = mailbox::now_ms();
        for agent in store.agents() {
            let Ok(mailbox) = store.mailbox(&agent) else {
                continue;
            };
            let waited = mailbox.ids(mailbox::State::Pending).iter().any(|id| {
                mailbox
                    .read(mailbox::State::Pending, id)
                    .is_ok_and(|m| now.saturating_sub(m.created_at_ms) >= NUDGE_AFTER_MS)
            });
            if waited && let Err(e) = transport::nudge_helper(&store, &agent) {
                store.log_hook_error("tui nudge", &e);
            }
        }
        if let Some(days) = purge_days
            && let Err(e) = messages::purge(&store, days)
        {
            store.log_hook_error("tui purge", &e);
        }
        busy.store(false, Ordering::SeqCst);
    });
}

fn jump_to_selected(app: &mut AppState) -> bool {
    let Some(s) = app.selected_session() else {
        return true;
    };
    let Some(pane) = &s.pane else {
        app.status_msg = Some("no tmux pane for this session".to_string());
        return true;
    };
    let target = pane.target.clone();
    match tmux::jump_to(&target, app.should_zoom_on_jump()) {
        Ok(()) => {
            app.status_msg = Some(format!("jumped → {target}"));
            app.filter.clear();
            if app.exit_on_jump {
                return false;
            }
        }
        Err(e) => {
            app.status_msg = Some(format!("jump failed: {e}"));
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::{
        AutoAuditPayload, Cli, Command, FrameClock, TICK_INTERVAL, audit_payload_for_claude,
        audit_payload_for_session, audit_verdict_needs_attention, handle_events,
        is_auto_auditable_blocked, is_auto_auditable_claude_tool, prompt_fingerprint,
        should_alert_actionable_transition,
    };
    use crate::approval::PendingApproval;
    use crate::models::{AttentionState, Provider, Session};
    use clap::{CommandFactory, Parser};
    use std::path::PathBuf;
    use std::time::SystemTime;

    fn parse(parts: &[&str]) -> Result<Cli, clap::Error> {
        Cli::try_parse_from(std::iter::once("triage").chain(parts.iter().copied()))
    }

    #[test]
    fn frames_are_drawn_on_change_or_once_per_tick() {
        let t0 = std::time::Instant::now();
        let mut frame = FrameClock::default();
        assert!(frame.due(t0));
        assert!(!frame.due(t0 + TICK_INTERVAL / 10));
        assert!(!frame.due(t0 + TICK_INTERVAL / 2));
        frame.mark();
        assert!(frame.due(t0 + TICK_INTERVAL / 2));
        assert!(!frame.due(t0 + TICK_INTERVAL));
        assert!(frame.due(t0 + TICK_INTERVAL * 3 / 2));
    }

    #[test]
    fn queued_keys_are_all_handled_before_the_next_redraw() {
        use crossterm::event::{Event, KeyCode, KeyEvent};
        let key = |c| Event::Key(KeyEvent::from(KeyCode::Char(c)));
        let mut app = crate::ui::AppState::new();
        app.filter.clear();
        app.sessions = (1..=5)
            .map(|pid| Session {
                pid,
                ..auto_test_session()
            })
            .collect();
        app.selected.select(Some(0));
        let mut queued = vec![key('j'), key('j'), key('k'), key('j')].into_iter();

        let keep_running = handle_events(&mut app, key('j'), || Ok(queued.next())).unwrap();

        assert!(keep_running);
        assert_eq!(app.selected.selected(), Some(3));
        assert!(queued.next().is_none());
    }

    #[test]
    fn clap_config_is_valid() {
        // Catches derive misconfigurations (conflicting flags, bad arg specs).
        Cli::command().debug_assert();
    }

    #[test]
    fn bare_invocation_is_a_tui_launch() {
        let cli = parse(&[]).unwrap();
        assert!(cli.command.is_none());
        assert!(!cli.jump_to_self && !cli.probe && !cli.force_new);
    }

    #[test]
    fn mode_flags_parse() {
        let cli = parse(&["--jump-to-self", "--zoom"]).unwrap();
        assert!(cli.jump_to_self && cli.zoom);
        assert_eq!(parse(&["--audit", "1234"]).unwrap().audit, Some(1234));
    }

    #[test]
    fn audit_requires_numeric_pid() {
        assert!(parse(&["--audit", "notapid"]).is_err());
    }

    #[test]
    fn subcommand_args_pass_through_verbatim() {
        // Everything after the subcommand name (including flags) is captured
        // raw for the module parser — clap must not try to interpret it.
        match parse(&["agents", "whoami", "--json"]).unwrap().command {
            Some(Command::Agents { args }) => assert_eq!(args, ["whoami", "--json"]),
            other => panic!("expected agents passthrough, got {other:?}"),
        }
        match parse(&["send", "--to", "%1", "hello"]).unwrap().command {
            Some(Command::Send { args }) => assert_eq!(args, ["--to", "%1", "hello"]),
            other => panic!("expected send passthrough, got {other:?}"),
        }
        match parse(&["approve", "--to", "%1", "--deny"]).unwrap().command {
            Some(Command::Approve { args }) => assert_eq!(args, ["--to", "%1", "--deny"]),
            other => panic!("expected approve passthrough, got {other:?}"),
        }
    }

    #[test]
    fn unknown_subcommand_or_flag_is_rejected() {
        assert!(parse(&["bogus"]).is_err());
        assert!(parse(&["--prob"]).is_err());
    }

    // Regression guards vs the pre-clap dispatch (parity audit).

    #[test]
    fn help_word_is_still_accepted() {
        // `triage help` printed top-level help before clap; clap's built-in
        // help subcommand must remain enabled so this keeps working.
        let err = parse(&["help"]).unwrap_err();
        assert_eq!(err.kind(), clap::error::ErrorKind::DisplayHelp);
    }

    #[test]
    fn meaningless_flag_combos_are_rejected() {
        // Old TRI-124 strictness: these no-op-on-their-own flags must error
        // rather than silently launch the TUI.
        assert!(parse(&["--zoom"]).is_err(), "--zoom needs --jump-to-self");
        assert!(
            parse(&["--dry-run"]).is_err(),
            "--dry-run needs a hook action"
        );
        // ...but the valid pairings still parse.
        assert!(parse(&["--jump-to-self", "--zoom"]).is_ok());
        assert!(parse(&["--install-hooks", "--dry-run"]).is_ok());
        assert!(parse(&["--uninstall-hooks", "--dry-run"]).is_ok());
    }

    #[test]
    fn actionable_notifications_are_silent_during_startup_baseline() {
        assert!(!should_alert_actionable_transition(
            false,
            AttentionState::Blocked,
            None,
            false,
        ));
        assert!(!should_alert_actionable_transition(
            false,
            AttentionState::Error,
            None,
            false,
        ));
    }

    #[test]
    fn actionable_notifications_fire_once_for_unhandled_transitions() {
        assert!(should_alert_actionable_transition(
            true,
            AttentionState::Blocked,
            Some(AttentionState::Working),
            false,
        ));
        assert!(should_alert_actionable_transition(
            true,
            AttentionState::Error,
            Some(AttentionState::Working),
            false,
        ));
        assert!(!should_alert_actionable_transition(
            true,
            AttentionState::Blocked,
            Some(AttentionState::Blocked),
            false,
        ));
        assert!(!should_alert_actionable_transition(
            true,
            AttentionState::Working,
            Some(AttentionState::Blocked),
            false,
        ));
    }

    #[test]
    fn auto_audit_defers_blocked_but_not_error_notifications() {
        assert!(!should_alert_actionable_transition(
            true,
            AttentionState::Blocked,
            Some(AttentionState::Working),
            true,
        ));
        assert!(should_alert_actionable_transition(
            true,
            AttentionState::Error,
            Some(AttentionState::Working),
            true,
        ));
    }

    #[test]
    fn only_wait_verdicts_need_user_attention() {
        assert!(!audit_verdict_needs_attention("APPROVE"));
        assert!(!audit_verdict_needs_attention("DENY"));
        assert!(audit_verdict_needs_attention("WAIT"));
    }

    fn auto_test_session() -> Session {
        Session::new(
            Provider::Claude,
            123,
            "test-session".into(),
            PathBuf::from("/repo"),
            None,
            "waiting".into(),
            1,
            2,
            None,
        )
    }

    #[test]
    fn pane_questions_are_excluded_with_unknown_stale_and_hook_metadata() {
        for name in [
            "UserQuestion",
            "ASKUSERQUESTION",
            "functions.request_user_input",
            "tools:AskUserQuestion",
            "ExitPlanMode",
            "request_user_input_async",
        ] {
            assert!(!is_auto_auditable_claude_tool(name), "{name}");
        }
        let mut session = auto_test_session();
        let shell = include_str!("../tests/fixtures/claude-prompts/shell.txt");
        let questions = [
            include_str!("../tests/fixtures/claude-prompts/layout-question.txt"),
            include_str!("../tests/fixtures/claude-prompts/comment-question.txt"),
            include_str!("../tests/fixtures/claude-prompts/multi-question.txt"),
            include_str!("../tests/fixtures/claude-prompts/plan-approval.txt"),
            include_str!("../tests/fixtures/claude-prompts/free-text-question.txt"),
        ];
        for name in [
            "?",
            "Bash",
            "ExitPlanMode",
            "AskUserQuestion",
            "UserQuestion",
            "functions.request_user_input",
        ] {
            session.last_tool_use = Some((name.into(), "old command".into()));
            for question in questions {
                assert!(
                    super::claude_audit_payload(
                        &session,
                        Some(question),
                        crate::models::ApprovalMode::Hook
                    )
                    .is_none()
                );
            }
            assert!(
                super::claude_audit_payload(&session, None, crate::models::ApprovalMode::Hook)
                    .is_none()
            );
        }
        session.last_tool_use = Some(("Bash".into(), "old command".into()));
        let allowed =
            super::claude_audit_payload(&session, Some(shell), crate::models::ApprovalMode::Tmux)
                .unwrap();
        assert!(allowed.tool_input.contains("cargo test"));
        assert!(!allowed.tool_input.contains("old command"));
        session.last_tool_use = None;
        assert_eq!(
            super::claude_audit_payload(&session, Some(shell), crate::models::ApprovalMode::Tmux)
                .unwrap()
                .tool_name,
            "?"
        );
        session.pending_approvals.push(PendingApproval {
            uuid: "permission".into(),
            session_id: "test-session".into(),
            cwd: PathBuf::from("/repo"),
            tool_name: "Bash".into(),
            tool_input_brief: "cargo test".into(),
            tool_input_full: r#"{"command":"cargo test"}"#.into(),
            created_at: SystemTime::now(),
            pending_path: PathBuf::new(),
        });
        for question in questions {
            assert!(
                super::claude_audit_payload(
                    &session,
                    Some(question),
                    crate::models::ApprovalMode::Hook
                )
                .is_none()
            );
        }
        let visible = shell.replace("cargo test", "git push --force");
        let pane_payload = super::claude_audit_payload(
            &session,
            Some(&visible),
            crate::models::ApprovalMode::Tmux,
        )
        .unwrap();
        assert!(pane_payload.pending.is_none());
        assert!(pane_payload.tool_input.contains("git push --force"));
        assert!(!pane_payload.tool_input.contains("cargo test"));
        session.pending_approvals[0].session_id = "another-session".into();
        let hook_mode = super::claude_audit_payload(
            &session,
            Some(&visible),
            crate::models::ApprovalMode::Hook,
        )
        .unwrap();
        assert!(hook_mode.pending.is_none());
        assert!(hook_mode.tool_input.contains("git push --force"));
        session.pending_approvals[0].session_id = session.session_id.clone();
        for name in [
            "UserQuestion",
            "functions.request_user_input",
            "tools:ASKUSERQUESTION",
        ] {
            session.last_tool_use = Some((name.into(), "command".into()));
            assert!(
                super::claude_audit_payload(
                    &session,
                    Some(shell),
                    crate::models::ApprovalMode::Tmux
                )
                .is_none()
            );
            session.pending_approvals[0].tool_name = name.into();
            assert!(
                super::claude_audit_payload(&session, None, crate::models::ApprovalMode::Hook)
                    .is_none()
            );
        }
    }

    #[test]
    fn automatic_claude_routing_checks_the_live_prompt() {
        use std::fs;
        use std::os::unix::fs::PermissionsExt;
        use std::process::Command as ProcessCommand;
        if let Ok(root) = std::env::var("TRIAGE_AUTO_ROUTE_TEST_ROOT") {
            let scenario = std::env::var("TRIAGE_AUTO_ROUTE_SCENARIO").unwrap();
            let audited_screen = if scenario.starts_with("managed-") {
                include_str!("../tests/fixtures/claude-prompts/managed-confirmation.txt")
            } else {
                include_str!("../tests/fixtures/claude-prompts/shell.txt")
            };
            let mut payload = super::claude_audit_payload(
                &auto_test_session(),
                Some(audited_screen),
                crate::models::ApprovalMode::Tmux,
            )
            .unwrap();
            let mode = if scenario.starts_with("hook-") {
                crate::models::ApprovalMode::Hook
            } else {
                crate::models::ApprovalMode::Tmux
            };
            if mode == crate::models::ApprovalMode::Hook {
                payload.pending = Some(PendingApproval {
                    uuid: "permission".into(),
                    session_id: "test-session".into(),
                    cwd: PathBuf::from("/repo"),
                    tool_name: "Bash".into(),
                    tool_input_brief: "cargo test".into(),
                    tool_input_full: r#"{"command":"cargo test"}"#.into(),
                    created_at: SystemTime::now(),
                    pending_path: PathBuf::new(),
                });
            }
            let approve = !scenario.ends_with("deny");
            let result = super::route_auto_claude_decision(
                mode,
                &payload,
                Some("fixture:1.0"),
                approve,
                "test reason",
            );
            fs::write(
                PathBuf::from(root).join("result"),
                if result.is_ok() { "applied" } else { "refused" },
            )
            .unwrap();
            return;
        }
        let shell = include_str!("../tests/fixtures/claude-prompts/shell.txt");
        let question = include_str!("../tests/fixtures/claude-prompts/layout-question.txt");
        let managed = include_str!("../tests/fixtures/claude-prompts/managed-confirmation.txt");
        let no = shell
            .replace("❯ 1. Yes", "  1. Yes")
            .replace("  3. No", "❯ 3. No");
        let changed = shell.replace("cargo test", "git push");
        let managed_changed = managed.replace("pr edit 42", "pr edit 43");
        let quoted = shell
            .lines()
            .map(|line| format!("│ {line}\n"))
            .collect::<String>();
        for (scenario, content, expected) in [
            ("approve", shell, "Enter"),
            ("deny", shell, "Escape"),
            ("question", question, ""),
            ("question-deny", question, ""),
            ("managed-approve", managed, "Enter"),
            ("managed-deny", managed, "Escape"),
            ("managed-changed", managed_changed.as_str(), ""),
            ("changed", changed.as_str(), ""),
            ("no-selected", no.as_str(), ""),
            ("dismissed", "❯ empty composer\n", ""),
            ("unreadable", shell, ""),
            ("quoted", quoted.as_str(), ""),
            ("hook-approve", shell, "hook"),
            ("hook-deny", shell, "hook"),
            ("hook-session", shell, ""),
            ("hook-cwd", shell, ""),
            ("hook-tool", shell, ""),
            ("hook-uuid", shell, ""),
            ("hook-question", question, ""),
            ("hook-question-deny", question, ""),
            ("hook-changed", shell, ""),
            ("hook-ended", shell, ""),
            ("hook-unreadable", shell, ""),
        ] {
            let dir = std::env::temp_dir().join(format!(
                "triage-auto-route-{}-{scenario}",
                std::process::id()
            ));
            fs::create_dir_all(&dir).unwrap();
            fs::write(dir.join("current.txt"), content).unwrap();
            let tmux = dir.join("tmux");
            fs::write(
                &tmux,
                r#"#!/bin/sh
case "$1" in
capture-pane)
 case "$TRIAGE_AUTO_ROUTE_SCENARIO" in *unreadable) exit 1;; esac
 /bin/cat "$TRIAGE_AUTO_ROUTE_TEST_ROOT/current.txt" ;;
send-keys) printf '%s\n' "$*" >> "$TRIAGE_AUTO_ROUTE_TEST_ROOT/keys" ;;
esac
"#,
            )
            .unwrap();
            fs::set_permissions(&tmux, fs::Permissions::from_mode(0o755)).unwrap();
            if scenario.starts_with("hook-") && scenario != "hook-ended" {
                let pending = dir.join(".claude/triage/pending");
                fs::create_dir_all(&pending).unwrap();
                fs::write(pending.join(if scenario == "hook-uuid" { "other.json" } else { "permission.json" }), serde_json::json!({"session_id": if scenario == "hook-session" { "another-session" } else { "test-session" }, "cwd": if scenario == "hook-cwd" { "/other" } else { "/repo" }, "tool_name": if scenario == "hook-tool" { "Edit" } else { "Bash" }, "tool_input":{"command": if scenario == "hook-changed" { "git push" } else { "cargo test" }}}).to_string()).unwrap();
            }
            let output = ProcessCommand::new(std::env::current_exe().unwrap())
                .args([
                    "--exact",
                    "tests::automatic_claude_routing_checks_the_live_prompt",
                    "--nocapture",
                ])
                .env("TRIAGE_AUTO_ROUTE_TEST_ROOT", &dir)
                .env("TRIAGE_AUTO_ROUTE_SCENARIO", scenario)
                .env("HOME", &dir)
                .env("PATH", &dir)
                .output()
                .unwrap();
            assert!(
                output.status.success(),
                "{scenario}: {}",
                String::from_utf8_lossy(&output.stderr)
            );
            let keys = fs::read_to_string(dir.join("keys")).unwrap_or_default();
            let decision = dir.join(".claude/triage/decisions/permission.json");
            assert_eq!(
                fs::read_to_string(dir.join("result")).unwrap(),
                if expected.is_empty() {
                    "refused"
                } else {
                    "applied"
                },
                "{scenario}"
            );
            if expected == "hook" {
                assert!(keys.is_empty());
                let record: serde_json::Value =
                    serde_json::from_slice(&fs::read(decision).unwrap()).unwrap();
                assert_eq!(
                    record["decision"],
                    if scenario.ends_with("deny") {
                        "block"
                    } else {
                        "approve"
                    }
                );
                if scenario.ends_with("deny") {
                    assert_eq!(record["reason"], "test reason");
                }
            } else if expected.is_empty() {
                assert!(keys.is_empty(), "{scenario}: {keys}");
                assert!(!decision.exists(), "{scenario}");
            } else {
                assert!(
                    keys.ends_with(&format!("{expected}\n")),
                    "{scenario}: {keys}"
                );
                assert!(!decision.exists());
            }
            fs::remove_dir_all(dir).unwrap();
        }
    }

    #[test]
    fn consecutive_prompts_of_one_tool_get_distinct_fingerprints() {
        let payload = |input: &str| AutoAuditPayload {
            tool_name: "mcp__jira__createJiraIssue".to_string(),
            tool_input: input.to_string(),
            pending: None,
            claude_prompt: None,
            opencode_request: None,
        };

        // Back-to-back Jira creates arrive inside one refresh tick, so the
        // session never visibly leaves Blocked; only the fingerprint tells
        // the second prompt from the one already audited.
        assert_eq!(
            prompt_fingerprint(&payload("summary: first")),
            prompt_fingerprint(&payload("summary: first"))
        );
        assert_ne!(
            prompt_fingerprint(&payload("summary: first")),
            prompt_fingerprint(&payload("summary: second"))
        );
    }

    #[test]
    fn a_resolved_tool_name_is_the_same_prompt() {
        let payload = |tool: &str| AutoAuditPayload {
            tool_name: tool.to_string(),
            tool_input: "Bash command\n│ gh run rerun 1 --failed".to_string(),
            pending: None,
            claude_prompt: None,
            opencode_request: None,
        };
        assert_eq!(
            prompt_fingerprint(&payload("?")),
            prompt_fingerprint(&payload("Bash"))
        );
    }

    #[test]
    fn a_repeated_opencode_call_is_a_new_prompt() {
        let payload = |request: &str| AutoAuditPayload {
            tool_name: "shell".to_string(),
            tool_input: "cargo test".to_string(),
            pending: None,
            claude_prompt: None,
            opencode_request: Some(seen(request)),
        };
        assert_ne!(
            prompt_fingerprint(&payload("per_1")),
            prompt_fingerprint(&payload("per_2"))
        );
    }

    fn seen(id: &str) -> crate::opencode_api::Permission {
        crate::opencode_api::Permission {
            id: id.to_string(),
            action: "shell".to_string(),
            resources: vec!["cargo test".to_string()],
            source: None,
        }
    }

    #[test]
    fn auto_mode_audits_the_request_discovery_saw_without_asking_again() {
        let mut s = Session::new(
            Provider::Opencode,
            1,
            "ses_a".to_string(),
            PathBuf::from("/w"),
            None,
            "busy".to_string(),
            0,
            0,
            None,
        );
        s.opencode_permissions = vec![seen("per_1")];
        let payload = audit_payload_for_session(&s, crate::models::ApprovalMode::Tmux).unwrap();
        assert_eq!(payload.opencode_request, Some(seen("per_1")));
        assert_eq!(payload.tool_input, "shell: cargo test");
        s.opencode_permissions.push(seen("per_2"));
        assert!(audit_payload_for_session(&s, crate::models::ApprovalMode::Tmux).is_none());
    }

    #[test]
    fn blocked_opencode_rows_are_audited_and_pi_rows_never() {
        let mut s = Session::new(
            Provider::Opencode,
            1,
            "ses_a".to_string(),
            PathBuf::from("/w"),
            None,
            "busy".to_string(),
            0,
            0,
            None,
        );
        s.state = AttentionState::Blocked;
        assert!(is_auto_auditable_blocked(&s));
        s.provider = Provider::Pi;
        assert!(!is_auto_auditable_blocked(&s));
    }

    #[test]
    fn user_choice_prompts_are_never_auto_audited() {
        assert!(!is_auto_auditable_claude_tool("AskUserQuestion"));
        assert!(is_auto_auditable_claude_tool("Bash"));
        assert!(is_auto_auditable_claude_tool("Edit"));

        let mut session = Session::new(
            Provider::Claude,
            123,
            "session".to_string(),
            PathBuf::from("/repo"),
            None,
            "waiting".to_string(),
            1,
            2,
            Some("approve AskUserQuestion".to_string()),
        );
        session.pending_approvals.push(PendingApproval {
            uuid: "choice".to_string(),
            session_id: "session".to_string(),
            cwd: PathBuf::from("/repo"),
            tool_name: "AskUserQuestion".to_string(),
            tool_input_brief: "Pick one".to_string(),
            tool_input_full: r#"{"questions":[]}"#.to_string(),
            created_at: SystemTime::now(),
            pending_path: PathBuf::from("/tmp/choice.json"),
        });

        assert!(audit_payload_for_claude(&session, crate::models::ApprovalMode::Hook).is_none());

        session.pending_approvals[0].tool_name = "Bash".to_string();
        assert_eq!(
            audit_payload_for_claude(&session, crate::models::ApprovalMode::Hook)
                .map(|p| (p.tool_name, p.tool_input)),
            Some(("Bash".to_string(), r#"{"questions":[]}"#.to_string()))
        );
    }

    #[test]
    fn unreadable_prompts_are_reported_but_questions_and_readable_prompts_are_not() {
        let shell = include_str!("../tests/fixtures/claude-prompts/shell.txt");
        assert_eq!(super::unreadable_claude_prompt(shell), None);
        assert_eq!(super::unreadable_claude_prompt("just a transcript"), None);
        for question in [
            include_str!("../tests/fixtures/claude-prompts/layout-question.txt"),
            include_str!("../tests/fixtures/claude-prompts/plan-approval.txt"),
            include_str!("../tests/fixtures/claude-prompts/free-text-question.txt"),
        ] {
            assert_eq!(super::unreadable_claude_prompt(question), None);
        }
        assert_eq!(
            super::unreadable_claude_prompt(&format!("{shell}\nsomething new below\n")),
            Some("extra lines below the 'Esc to cancel' footer")
        );
        // A future footer wording must surface as unreadable, not go quiet.
        assert_eq!(
            super::unreadable_claude_prompt(&shell.replace("Esc to cancel", "esc to close")),
            Some("no 'Esc to cancel' footer on screen")
        );
    }
}
