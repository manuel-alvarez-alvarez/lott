//! Authentication state, view types and helpers for the `authentication`
//! capability.
//!
//! Covers the login overlay, the terminal login command confirmation dialog
//! (decision D15), risky environment variable detection and shell quoting.

use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use crate::agent::{AgentCommand, AuthKind, AuthMethod, ModelCommand, safe_text};
use crate::safety::{
    DisplayOptions, TextPlace, clean_multiline_with, clean_single_line, display_width, format_link,
    truncate_to_width, wrap_to_width,
};

/// Duration of the key guard on the login command confirmation dialog.
pub const KEY_GUARD: Duration = Duration::from_millis(400);

/// Maximum number of lines shown for an auth method description.
pub const MAX_DESCRIPTION_LINES: usize = 3;

/// Maximum number of agent stderr lines shown when no auth method exists.
pub const NO_METHOD_ERROR_LINES: usize = 10;

/// Whether an environment variable name is risky for a terminal login command.
///
/// Risky entries start off in the confirmation dialog because they can change
/// how a program loads or where its network traffic goes.
pub fn is_risky_env(name: &str) -> bool {
    name.starts_with("LD_")
        || name.starts_with("DYLD_")
        || matches!(
            name,
            "PATH"
                | "NODE_OPTIONS"
                | "PYTHONPATH"
                | "PYTHONSTARTUP"
                | "BASH_ENV"
                | "ENV"
                | "HTTP_PROXY"
                | "HTTPS_PROXY"
                | "ALL_PROXY"
                | "http_proxy"
                | "https_proxy"
                | "all_proxy"
                | "SSL_CERT_FILE"
                | "SSL_CERT_DIR"
                | "NODE_EXTRA_CA_CERTS"
        )
}

/// Quote one argument for display in a POSIX shell command line.
///
/// An argument with only ASCII letters, digits and `-_./=:,@%+` stays unquoted.
/// An empty argument shows as `''`. A single quote inside becomes `'\''`.
pub fn quote_shell_arg(arg: &str) -> String {
    if arg.is_empty() {
        return "''".to_owned();
    }
    let safe = arg.bytes().all(|b| {
        b.is_ascii_alphanumeric()
            || matches!(
                b,
                b'-' | b'_' | b'.' | b'/' | b'=' | b':' | b',' | b'@' | b'%' | b'+'
            )
    });
    if safe {
        arg.to_owned()
    } else {
        format!("'{}'", arg.replace('\'', "'\\''"))
    }
}

/// Format a program and its arguments as one command line with POSIX quoting.
pub fn format_command_line(program: &str, args: &[String]) -> String {
    let mut parts = Vec::with_capacity(1 + args.len());
    parts.push(quote_shell_arg(program));
    for arg in args {
        parts.push(quote_shell_arg(arg));
    }
    parts.join(" ")
}

/// The file name of an agent program path (e.g. `/opt/bin/fake-agent` -> `fake-agent`).
pub fn program_file_name(program: &OsStr) -> String {
    Path::new(program)
        .file_name()
        .unwrap_or(program)
        .to_string_lossy()
        .into_owned()
}

/// Format an auth method description for display in at most [`MAX_DESCRIPTION_LINES`]
/// wrapped lines, cutting a longer description with `…` (or `...` in ASCII).
pub fn format_description_lines(
    description: &str,
    width: usize,
    options: DisplayOptions,
) -> Vec<String> {
    if width == 0 {
        return Vec::new();
    }
    let cleaned = clean_multiline_with(description, TextPlace::Plain, options);
    let rendered = render_markdown_links(&cleaned);
    let mut wrapped = Vec::new();
    for line in rendered.split('\n') {
        wrapped.extend(wrap_to_width(line, width));
    }
    if wrapped.len() <= MAX_DESCRIPTION_LINES {
        return wrapped;
    }
    let ellipsis = if options.ascii { "..." } else { "\u{2026}" };
    let ellipsis_width = display_width(ellipsis);
    wrapped.truncate(MAX_DESCRIPTION_LINES);
    if let Some(last) = wrapped.last_mut() {
        let budget = width.saturating_sub(ellipsis_width);
        let prefix = if display_width(last) > budget {
            truncate_to_width(last, budget)
        } else {
            last.clone()
        };
        *last = format!("{prefix}{ellipsis}");
    }
    wrapped
}

/// Replace inline Markdown links `[label](target)` with safe visible text via
/// [`format_link`], never emitting terminal hyperlinks.
fn render_markdown_links(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(open) = rest.find('[') {
        out.push_str(&rest[..open]);
        let after_open = &rest[open + 1..];
        let Some(mid) = after_open.find("](") else {
            out.push('[');
            rest = after_open;
            continue;
        };
        let label = &after_open[..mid];
        let after_mid = &after_open[mid + 2..];
        let Some(close) = after_mid.find(')') else {
            out.push('[');
            rest = after_open;
            continue;
        };
        let target = &after_mid[..close];
        if label.contains('\n') || target.contains('\n') {
            out.push('[');
            rest = after_open;
            continue;
        }
        out.push_str(&format_link(label, target).display);
        rest = &after_mid[close + 1..];
    }
    out.push_str(rest);
    out
}

/// One row of the login view.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LoginMethodRow {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    pub kind: AuthKind,
}

/// The login overlay view model.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LoginView {
    pub agent_name: String,
    pub filter: String,
    pub selected: usize,
    pub rows: Vec<LoginMethodRow>,
    /// `false` when the agent advertised no auth methods at all.
    pub has_methods: bool,
    /// Method name while an `authenticate` request is pending.
    pub waiting: Option<String>,
    /// Error line from a failed `authenticate` response or failed login command.
    pub error: Option<String>,
    /// Last 10 lines of agent stderr, shown when `has_methods` is `false`.
    pub error_output: Vec<String>,
    /// File name of the agent program, for the manual login hint.
    pub program_name: String,
}

/// One environment variable row in the login command confirmation dialog.
///
/// The secret value is intentionally omitted so the view can never display it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LoginEnvRow {
    pub name: String,
    pub risky: bool,
    pub enabled: bool,
}

/// Semantic role of one wrapped body line in the login command confirmation dialog.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoginConfirmLineKind {
    Command,
    Warning,
    Env {
        index: usize,
        risky: bool,
        selected: bool,
    },
}

/// One pre-wrapped line of the scrollable login command confirmation body.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LoginConfirmLine {
    pub text: String,
    pub kind: LoginConfirmLineKind,
}

/// Pre-wrapped body layout of the login command confirmation dialog for a width.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LoginConfirmLayout {
    pub lines: Vec<LoginConfirmLine>,
    /// `(start, end)` half-open line range in `lines` for each environment entry.
    pub env_ranges: Vec<(usize, usize)>,
}

/// The login command confirmation dialog view model.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LoginCommandConfirmView {
    pub command_line: String,
    pub env: Vec<LoginEnvRow>,
    pub selected: usize,
    pub scroll: usize,
    pub live_sessions: usize,
}

impl LoginCommandConfirmView {
    /// Wrap the command line, optional live-sessions warning, and environment
    /// entry rows to `inner_width` so core scrolling and TUI rendering share
    /// the exact same line layout.
    pub fn layout(&self, inner_width: usize, ascii: bool) -> LoginConfirmLayout {
        let width = inner_width.max(1);
        let mut lines: Vec<LoginConfirmLine> = wrap_to_width(&self.command_line, width)
            .into_iter()
            .map(|text| LoginConfirmLine {
                text,
                kind: LoginConfirmLineKind::Command,
            })
            .collect();
        if self.live_sessions > 0 {
            let warning = if self.live_sessions == 1 {
                "This ends 1 live session".to_owned()
            } else {
                format!("This ends {} live sessions", self.live_sessions)
            };
            for text in wrap_to_width(&warning, width) {
                lines.push(LoginConfirmLine {
                    text,
                    kind: LoginConfirmLineKind::Warning,
                });
            }
        }
        let mask = if ascii { "***" } else { "•••" };
        let warn = if ascii { " ! risky" } else { " ⚠ risky" };
        let mut env_ranges = Vec::with_capacity(self.env.len());
        for (index, entry) in self.env.iter().enumerate() {
            let start = lines.len();
            let check = if entry.enabled { "[x]" } else { "[ ]" };
            let suffix = if entry.risky { warn } else { "" };
            let row = format!("{check} {}={mask}{suffix}", entry.name);
            for text in wrap_to_width(&row, width) {
                lines.push(LoginConfirmLine {
                    text,
                    kind: LoginConfirmLineKind::Env {
                        index,
                        risky: entry.risky,
                        selected: index == self.selected,
                    },
                });
            }
            env_ranges.push((start, lines.len()));
        }
        LoginConfirmLayout { lines, env_ranges }
    }
}

/// A confirmed terminal login command ready to be spawned by the terminal loop.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LoginCommandRequest {
    pub program: OsString,
    pub args: Vec<OsString>,
    /// Command line printed after `Running: ` on the primary screen.
    pub display_line: String,
    /// Environment entries added on top of `lott`'s process environment:
    /// the agent's environment entries plus the method entries that are on.
    pub env: BTreeMap<String, String>,
    pub cwd: PathBuf,
}

/// The outcome of running a terminal login command child process.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LoginCommandOutcome {
    /// The child process exited with status 0.
    Succeeded,
    /// The child process failed to start, exited non-zero, or was killed by a signal.
    Failed(String),
}

#[derive(Clone, Debug)]
pub(crate) struct EnvEntry {
    pub name: String,
    pub value: String,
    pub risky: bool,
    pub enabled: bool,
}

#[derive(Clone, Debug)]
pub(crate) struct PendingCommandConfirm {
    pub program: OsString,
    pub args: Vec<OsString>,
    pub display_line: String,
    pub entries: Vec<EnvEntry>,
    pub selected: usize,
    pub scroll: usize,
    pub opened_at: Instant,
    pub live_sessions: usize,
}

impl PendingCommandConfirm {
    pub(crate) fn view(&self) -> LoginCommandConfirmView {
        let env = self
            .entries
            .iter()
            .map(|entry| LoginEnvRow {
                name: clean_single_line(&entry.name, TextPlace::LoginConfirmation),
                risky: entry.risky,
                enabled: entry.enabled,
            })
            .collect();
        LoginCommandConfirmView {
            command_line: self.display_line.clone(),
            env,
            selected: self.selected.min(self.entries.len().saturating_sub(1)),
            scroll: self.scroll,
            live_sessions: self.live_sessions,
        }
    }

    pub(crate) fn clamp_scroll(&mut self, inner_width: usize, body_height: usize, ascii: bool) {
        let layout = self.view().layout(inner_width, ascii);
        let max_scroll = layout.lines.len().saturating_sub(body_height);
        self.scroll = self.scroll.min(max_scroll);
    }

    pub(crate) fn move_down(&mut self, inner_width: usize, body_height: usize, ascii: bool) {
        let layout = self.view().layout(inner_width, ascii);
        let max_scroll = layout.lines.len().saturating_sub(body_height);
        self.scroll = self.scroll.min(max_scroll);
        if self.entries.is_empty() {
            self.scroll = (self.scroll + 1).min(max_scroll);
            return;
        }
        let selected = self.selected.min(self.entries.len() - 1);
        let (sel_start, sel_end) = layout.env_ranges[selected];
        let view_end = self.scroll + body_height;
        let selected_visible =
            (sel_start >= self.scroll && sel_end <= view_end) || sel_start == self.scroll;
        if selected_visible {
            if selected + 1 < self.entries.len() {
                self.selected = selected + 1;
                let (next_start, next_end) = layout.env_ranges[self.selected];
                if next_end > self.scroll + body_height {
                    self.scroll = next_end
                        .saturating_sub(body_height)
                        .min(next_start)
                        .min(max_scroll);
                }
            } else if self.scroll < max_scroll {
                self.scroll = (self.scroll + 1).min(max_scroll);
            }
        } else if self.scroll < max_scroll {
            self.scroll = (self.scroll + 1).min(max_scroll);
            self.sync_selected_into_view(&layout, body_height);
        } else if selected + 1 < self.entries.len() {
            self.selected = selected + 1;
        }
    }

    pub(crate) fn move_up(&mut self, inner_width: usize, body_height: usize, ascii: bool) {
        let layout = self.view().layout(inner_width, ascii);
        let max_scroll = layout.lines.len().saturating_sub(body_height);
        self.scroll = self.scroll.min(max_scroll);
        if self.entries.is_empty() {
            self.scroll = self.scroll.saturating_sub(1);
            return;
        }
        let selected = self.selected.min(self.entries.len() - 1);
        let (sel_start, sel_end) = layout.env_ranges[selected];
        let view_end = self.scroll + body_height;
        let selected_visible =
            (sel_start >= self.scroll && sel_end <= view_end) || sel_start == self.scroll;
        if selected_visible {
            if selected > 0 {
                self.selected = selected - 1;
                let (prev_start, _) = layout.env_ranges[self.selected];
                if prev_start < self.scroll {
                    self.scroll = prev_start;
                }
            } else {
                self.scroll = self.scroll.saturating_sub(1);
            }
        } else if self.scroll > 0 {
            self.scroll = self.scroll.saturating_sub(1);
            self.sync_selected_into_view(&layout, body_height);
        } else if selected > 0 {
            self.selected = selected - 1;
        }
    }

    pub(crate) fn scroll_by(
        &mut self,
        delta: isize,
        inner_width: usize,
        body_height: usize,
        ascii: bool,
    ) {
        let layout = self.view().layout(inner_width, ascii);
        let max_scroll = layout.lines.len().saturating_sub(body_height);
        self.scroll = if delta < 0 {
            self.scroll.saturating_sub(delta.unsigned_abs())
        } else {
            self.scroll
                .saturating_add(delta.unsigned_abs())
                .min(max_scroll)
        };
        self.sync_selected_into_view(&layout, body_height);
    }

    pub(crate) fn scroll_top(&mut self) {
        self.scroll = 0;
        self.selected = 0;
    }

    pub(crate) fn scroll_bottom(&mut self, inner_width: usize, body_height: usize, ascii: bool) {
        let layout = self.view().layout(inner_width, ascii);
        let max_scroll = layout.lines.len().saturating_sub(body_height);
        self.scroll = max_scroll;
        if !self.entries.is_empty() {
            self.selected = self.entries.len() - 1;
        }
    }

    pub(crate) fn toggle_selected(&mut self, inner_width: usize, body_height: usize, ascii: bool) {
        if self.entries.is_empty() {
            return;
        }
        let layout = self.view().layout(inner_width, ascii);
        let max_scroll = layout.lines.len().saturating_sub(body_height);
        self.scroll = self.scroll.min(max_scroll);
        let selected = self.selected.min(self.entries.len() - 1);
        let (sel_start, sel_end) = layout.env_ranges[selected];
        let view_end = self.scroll + body_height;
        // Do not silently toggle an environment entry that is scrolled off-screen.
        if sel_end > self.scroll && sel_start < view_end {
            self.entries[selected].enabled = !self.entries[selected].enabled;
        }
    }

    fn sync_selected_into_view(&mut self, layout: &LoginConfirmLayout, body_height: usize) {
        if self.entries.is_empty() {
            return;
        }
        let selected = self.selected.min(self.entries.len() - 1);
        let view_start = self.scroll;
        let view_end = self.scroll + body_height;
        let (sel_start, sel_end) = layout.env_ranges[selected];
        if sel_end > view_start && sel_start < view_end {
            return;
        }
        let mut visible = layout
            .env_ranges
            .iter()
            .enumerate()
            .filter(|(_, (start, end))| *end > view_start && *start < view_end)
            .map(|(index, _)| index);
        if sel_start < view_start {
            if let Some(first) = visible.next() {
                self.selected = first;
            }
        } else if let Some(last) = visible.next_back() {
            self.selected = last;
        }
    }
}

/// Internal authentication workflow state owned by [`crate::State`].
#[derive(Debug, Default)]
pub(crate) struct LoginState {
    /// The request that triggered a `-32000` login need, to replay once after login.
    pub failed_action: Option<ModelCommand>,
    pub filter: String,
    pub selected: usize,
    /// Method name while `authenticate` is pending and the view shows `Waiting for <name>`.
    pub waiting: Option<String>,
    /// True after `list.cancel` cancelled a pending `authenticate` request; a late
    /// success response still counts as a successful login.
    pub cancelled_wait: bool,
    /// Error line shown inside the login view.
    pub error: Option<String>,
    /// State of the open terminal login command confirmation dialog.
    pub confirm: Option<PendingCommandConfirm>,
    /// Confirmed login command waiting for the terminal loop to execute.
    pub command_request: Option<LoginCommandRequest>,
    /// True while the terminal login child process is running.
    pub command_running: bool,
}

impl LoginState {
    pub(crate) fn reset_for_open(&mut self, failed_action: Option<ModelCommand>) {
        self.failed_action = failed_action;
        self.filter.clear();
        self.selected = 0;
        self.waiting = None;
        self.cancelled_wait = false;
        self.error = None;
        self.confirm = None;
        self.command_request = None;
        self.command_running = false;
    }

    pub(crate) fn filtered_methods(&self, methods: &[AuthMethod]) -> Vec<LoginMethodRow> {
        let query = self.filter.to_lowercase();
        methods
            .iter()
            .filter(|method| {
                query.is_empty()
                    || method.name.to_lowercase().contains(&query)
                    || method.id.to_lowercase().contains(&query)
                    || method
                        .description
                        .as_deref()
                        .is_some_and(|d| d.to_lowercase().contains(&query))
            })
            .map(|method| LoginMethodRow {
                id: method.id.clone(),
                name: safe_text(&method.name),
                description: method.description.clone(),
                kind: method.kind.clone(),
            })
            .collect()
    }

    pub(crate) fn build_confirm(
        method: &AuthMethod,
        agent_command: Option<&AgentCommand>,
        live_sessions: usize,
        now: Instant,
    ) -> Option<PendingCommandConfirm> {
        let (program, args, env_pairs) = match &method.kind {
            AuthKind::Agent => return None,
            AuthKind::Terminal { args, env } => {
                let (prog, mut full_args) = match agent_command {
                    Some(cmd) => (cmd.program.clone(), cmd.args.clone()),
                    None => (OsString::from("agent"), Vec::new()),
                };
                full_args.extend(args.iter().map(OsString::from));
                (prog, full_args, env)
            }
            AuthKind::LegacyTerminal { command, args, env } => {
                let prog = OsString::from(command);
                let full_args = args.iter().map(OsString::from).collect();
                (prog, full_args, env)
            }
        };
        let display_program = program.to_string_lossy().into_owned();
        let display_args: Vec<String> = args
            .iter()
            .map(|a| a.to_string_lossy().into_owned())
            .collect();
        let display_line = clean_single_line(
            &format_command_line(&display_program, &display_args),
            TextPlace::LoginConfirmation,
        );
        let entries = env_pairs
            .iter()
            .map(|(name, value)| {
                let risky = is_risky_env(name);
                EnvEntry {
                    name: name.clone(),
                    value: value.clone(),
                    risky,
                    enabled: !risky,
                }
            })
            .collect();
        Some(PendingCommandConfirm {
            program,
            args,
            display_line,
            entries,
            selected: 0,
            scroll: 0,
            opened_at: now,
            live_sessions,
        })
    }

    pub(crate) fn confirm_view(&self) -> Option<LoginCommandConfirmView> {
        self.confirm.as_ref().map(PendingCommandConfirm::view)
    }

    pub(crate) fn build_request(
        confirm: &PendingCommandConfirm,
        agent_command: Option<&AgentCommand>,
        cwd: PathBuf,
    ) -> LoginCommandRequest {
        let mut env = agent_command.map(|cmd| cmd.env.clone()).unwrap_or_default();
        for entry in &confirm.entries {
            if entry.enabled {
                env.insert(entry.name.clone(), entry.value.clone());
            }
        }
        LoginCommandRequest {
            program: confirm.program.clone(),
            args: confirm.args.clone(),
            display_line: confirm.display_line.clone(),
            env,
            cwd,
        }
    }
}
