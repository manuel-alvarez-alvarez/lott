//! The typed settings of the user, with their defaults.
//!
//! The `configuration` capability owns this table. `lott-host` reads the
//! configuration file into it. Each other capability reads the settings here.

use std::collections::BTreeMap;
use std::path::PathBuf;

/// A note that `lott` writes for the user.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Note {
    pub level: NoteLevel,
    pub text: String,
}

impl Note {
    pub fn warning(text: impl Into<String>) -> Self {
        Note {
            level: NoteLevel::Warning,
            text: text.into(),
        }
    }
}

/// The level of a note.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoteLevel {
    Warning,
}

/// An ACP version.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Protocol {
    #[default]
    V1,
    V2,
}

/// The settings of one named agent.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AgentSettings {
    pub command: Option<String>,
    pub args: Vec<String>,
    pub env: BTreeMap<String, String>,
    /// `None` takes the value of [`Settings::protocol`].
    pub protocol: Option<Protocol>,
    pub session_defaults: BTreeMap<String, String>,
    /// The providers that `lott` sets after the handshake, by provider ID.
    pub providers: BTreeMap<String, Provider>,
}

/// The settings of one LLM provider of an agent.
///
/// The header values are secret: `Debug` shows only the names.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Provider {
    pub api_type: String,
    pub base_url: String,
    /// The header values, with the values of environment variables put in.
    pub headers: BTreeMap<String, String>,
}

impl std::fmt::Debug for Provider {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let headers: Vec<&String> = self.headers.keys().collect();
        f.debug_struct("Provider")
            .field("api_type", &self.api_type)
            .field("base_url", &self.base_url)
            .field("headers", &headers)
            .finish()
    }
}

/// A way to start a registry agent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Distribution {
    Binary,
    Npx,
    Uvx,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Registry {
    pub enabled: bool,
    pub url: String,
    pub max_age_hours: u32,
    pub prefer: Vec<Distribution>,
    pub quarantine_url: String,
}

impl Default for Registry {
    fn default() -> Self {
        Registry {
            enabled: true,
            url: "https://cdn.agentclientprotocol.com/registry/v1/latest/registry.json".into(),
            max_age_hours: 24,
            prefer: vec![Distribution::Binary, Distribution::Npx, Distribution::Uvx],
            quarantine_url:
                "https://raw.githubusercontent.com/agentclientprotocol/registry/main/quarantine.json"
                    .into(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sessions {
    /// From 1 to 32.
    pub max_live: u32,
}

impl Default for Sessions {
    fn default() -> Self {
        Sessions { max_live: 8 }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Background {
    #[default]
    Auto,
    Dark,
    Light,
}

/// The colour depth.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Colors {
    #[default]
    Auto,
    TrueColor,
    Ansi256,
    Ansi16,
    None,
}

/// The setting `ui.icons`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Icons {
    #[default]
    Auto,
    Nerd,
    Unicode,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mouse {
    #[default]
    On,
    Wheel,
    Off,
}

/// A setting with the values `auto`, `on` and `off`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Switch {
    #[default]
    Auto,
    On,
    Off,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ui {
    /// `None`: the default theme, `terminal` at each colour depth.
    pub theme: Option<String>,
    pub background: Background,
    pub colors: Colors,
    pub icons: Icons,
    pub animations: bool,
    pub ascii: bool,
    pub screen_reader: bool,
    pub mouse: Mouse,
    pub hyperlinks: Switch,
    /// 0 is no limit.
    pub max_width: u32,
}

impl Default for Ui {
    fn default() -> Self {
        Ui {
            theme: None,
            background: Background::Auto,
            colors: Colors::Auto,
            icons: Icons::Auto,
            animations: true,
            ascii: false,
            screen_reader: false,
            mouse: Mouse::On,
            hyperlinks: Switch::Auto,
            max_width: 0,
        }
    }
}

/// The detail level of a session view.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Detail {
    /// Tool calls that follow each other show as one folded run row.
    #[default]
    Quiet,
    Compact,
    Full,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Thoughts {
    Folded,
    #[default]
    Shown,
    Hidden,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Transcript {
    pub detail: Detail,
    pub thoughts: Thoughts,
    /// From 0 to 100. 0 shows output only while a tool call runs and after it fails.
    pub tool_output_lines: u32,
    /// From 1 to 100. The output lines of a failed tool call.
    pub failed_output_lines: u32,
    /// From 1 to 1000. The diff lines of a failed tool call in compact detail.
    pub diff_lines: u32,
    pub syntax_highlight: bool,
}

impl Default for Transcript {
    fn default() -> Self {
        Transcript {
            detail: Detail::Quiet,
            thoughts: Thoughts::Folded,
            tool_output_lines: 5,
            failed_output_lines: 20,
            diff_lines: 40,
            syntax_highlight: true,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Composer {
    pub vim: bool,
    /// From 3 to 40.
    pub max_rows: u32,
    /// From 0 to 100000.
    pub history_size: u32,
    pub paste_chip_lines: u32,
    pub paste_chip_chars: u32,
}

impl Default for Composer {
    fn default() -> Self {
        Composer {
            vim: false,
            max_rows: 10,
            history_size: 1000,
            paste_chip_lines: 5,
            paste_chip_chars: 1000,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Embed {
    #[default]
    Auto,
    Link,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Attachments {
    pub embed: Embed,
    pub embed_max_bytes: u64,
    pub image_max_bytes: u64,
}

impl Default for Attachments {
    fn default() -> Self {
        Attachments {
            embed: Embed::Auto,
            embed_max_bytes: 262_144,
            image_max_bytes: 5_242_880,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shell {
    pub enabled: bool,
    /// From 1 to 100. The output lines of a `!` command in compact detail.
    pub output_lines: u32,
    pub attach_output: bool,
    pub attach_max_chars: u64,
}

impl Default for Shell {
    fn default() -> Self {
        Shell {
            enabled: true,
            output_lines: 5,
            attach_output: true,
            attach_max_chars: 30_000,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Footer {
    /// The item names. The `status-line` capability checks them.
    pub items: Vec<String>,
}

impl Default for Footer {
    fn default() -> Self {
        let items = [
            "mode",
            "model",
            "thought_level",
            "context",
            "cost",
            "sessions",
        ];
        Footer {
            items: items.map(String::from).to_vec(),
        }
    }
}

/// The names of the footer items.
pub const FOOTER_ITEMS: [&str; 11] = [
    "agent",
    "mode",
    "model",
    "thought_level",
    "context",
    "cost",
    "sessions",
    "tokens",
    "cwd",
    "session",
    "protocol",
];

/// The names of `footer.items` that show, in order: each known name at its
/// first place only.
pub fn footer_names(footer: &Footer) -> Vec<&str> {
    let mut names: Vec<&str> = Vec::new();
    for name in &footer.items {
        if FOOTER_ITEMS.contains(&name.as_str()) && !names.contains(&name.as_str()) {
            names.push(name);
        }
    }
    names
}

/// A warning note for each name of `footer.items` that is not an item.
pub fn footer_notes(footer: &Footer) -> Vec<Note> {
    footer
        .items
        .iter()
        .filter(|name| !FOOTER_ITEMS.contains(&name.as_str()))
        .map(|name| Note::warning(format!("footer.items: unknown item {name}")))
        .collect()
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NotifyMethod {
    #[default]
    Auto,
    Osc9,
    Osc777,
    Bell,
    Off,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NotifyWhen {
    #[default]
    Unfocused,
    Always,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotifyEvent {
    TurnEnd,
    NeedsYou,
    Error,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Notifications {
    pub method: NotifyMethod,
    pub when: NotifyWhen,
    pub events: Vec<NotifyEvent>,
}

impl Default for Notifications {
    fn default() -> Self {
        Notifications {
            method: NotifyMethod::Auto,
            when: NotifyWhen::Unfocused,
            events: vec![
                NotifyEvent::TurnEnd,
                NotifyEvent::NeedsYou,
                NotifyEvent::Error,
            ],
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Clipboard {
    #[default]
    Auto,
    Osc52,
    Native,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Terminal {
    pub title: bool,
    pub progress: bool,
    pub clipboard: Clipboard,
    pub program_status: bool,
}

impl Default for Terminal {
    fn default() -> Self {
        Terminal {
            title: true,
            progress: true,
            clipboard: Clipboard::Auto,
            program_status: true,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExitSettings {
    pub print_resume_hint: bool,
    pub print_transcript: bool,
}

impl Default for ExitSettings {
    fn default() -> Self {
        ExitSettings {
            print_resume_hint: true,
            print_transcript: false,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Log {
    pub file: Option<PathBuf>,
}

/// The raw entries of one key context: each action ID with its key names.
/// The `keymap` capability checks them.
pub type KeyEntries = BTreeMap<String, Vec<String>>;

/// All settings. [`Settings::default`] gives the default of each row of the
/// settings table.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Settings {
    pub default_agent: Option<String>,
    pub protocol: Protocol,
    pub agents: BTreeMap<String, AgentSettings>,
    pub registry: Registry,
    pub sessions: Sessions,
    pub ui: Ui,
    pub transcript: Transcript,
    pub composer: Composer,
    pub attachments: Attachments,
    pub shell: Shell,
    pub footer: Footer,
    pub notifications: Notifications,
    pub terminal: Terminal,
    pub exit: ExitSettings,
    pub log: Log,
    /// The key entries by context.
    pub keys: BTreeMap<String, KeyEntries>,
    /// The MCP servers, in the order of the file.
    pub mcp_servers: Vec<crate::mcp::McpServer>,
}

/// Values from a source that comes before the configuration file: the
/// command line or the environment. `None` leaves the setting as it is.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Overrides {
    /// Sets `protocol` and the protocol of each named agent.
    pub protocol: Option<Protocol>,
    pub screen_reader: Option<bool>,
    pub log_file: Option<PathBuf>,
    pub colors: Option<Colors>,
}

/// The names of the settings that apply only at the next start.
const RESTART_ONLY: [&str; 4] = ["default_agent", "protocol", "agents", "ui.screen_reader"];

impl Settings {
    /// The ACP version for the agent `name`.
    pub fn agent_protocol(&self, name: &str) -> Protocol {
        self.agents
            .get(name)
            .and_then(|agent| agent.protocol)
            .unwrap_or(self.protocol)
    }

    /// Put the values of `overrides` in place of the values here.
    ///
    /// Apply the sources from the last to the first of the order: the
    /// environment, then the command line.
    pub fn apply(&mut self, overrides: &Overrides) {
        if let Some(protocol) = overrides.protocol {
            self.protocol = protocol;
            for agent in self.agents.values_mut() {
                agent.protocol = Some(protocol);
            }
        }
        if let Some(screen_reader) = overrides.screen_reader {
            self.ui.screen_reader = screen_reader;
        }
        if let Some(file) = &overrides.log_file {
            self.log.file = Some(file.clone());
        }
        if let Some(colors) = overrides.colors {
            self.ui.colors = colors;
        }
    }

    /// The settings after a reload that read `new`.
    ///
    /// The settings that apply only at the next start keep their value here.
    /// The notes say which of them changed.
    pub fn reload(&self, new: Settings) -> (Settings, Vec<Note>) {
        let changed = [
            self.default_agent != new.default_agent,
            self.protocol != new.protocol,
            self.agents != new.agents,
            self.ui.screen_reader != new.ui.screen_reader,
        ];
        let mut notes: Vec<Note> = RESTART_ONLY
            .iter()
            .zip(changed)
            .filter(|(_, changed)| *changed)
            .map(|(name, _)| Note::warning(format!("{name} changed: it applies at the next start")))
            .collect();
        if self.mcp_servers != new.mcp_servers {
            notes.push(Note::warning(
                "mcp_servers changed: it applies to the next session",
            ));
        }
        let mut settings = new;
        settings.default_agent = self.default_agent.clone();
        settings.protocol = self.protocol;
        settings.agents = self.agents.clone();
        settings.ui.screen_reader = self.ui.screen_reader;
        (settings, notes)
    }
}
