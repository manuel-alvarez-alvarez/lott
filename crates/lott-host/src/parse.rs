//! Read a TOML table into the typed settings.
//!
//! A setting with an unknown name, a wrong type or a value outside its range
//! keeps its default and gives one warning note. All other settings apply.

use std::collections::BTreeMap;
use std::ops::RangeInclusive;
use std::path::PathBuf;

use lott_core::settings::{
    AgentSettings, Attachments, Background, Clipboard, Colors, Composer, Detail, Distribution,
    Embed, ExitSettings, Footer, Icons, KeyEntries, Log, Mouse, Notifications, NotifyEvent,
    NotifyMethod, NotifyWhen, Protocol, Registry, Sessions, Shell, Switch, Terminal, Thoughts,
    Transcript, Ui,
};
use lott_core::{Note, Settings};
use toml::{Table, Value};

/// Read `table` into settings. Return the notes for the settings that are not valid.
pub(crate) fn settings(table: &Table) -> (Settings, Vec<Note>) {
    let mut reader = Reader::default();
    let mut settings = Settings::default();
    for (key, value) in table {
        reader.top(key, value, &mut settings);
    }
    (settings, reader.notes)
}

/// Set `$target` to the value that `$read` gives, when the value is valid.
macro_rules! fields {
    ($reader:ident, $key:expr, $path:expr, $value:expr; $($name:literal => $target:expr, $read:ident $(, $arg:expr)*;)*) => {
        match $key {
            $($name => {
                if let Some(value) = $reader.$read($path, $value $(, $arg)*) {
                    $target = value;
                }
                true
            })*
            _ => false,
        }
    };
}

const BACKGROUNDS: &[(&str, Background)] = &[
    ("auto", Background::Auto),
    ("dark", Background::Dark),
    ("light", Background::Light),
];
const COLORS: &[(&str, Colors)] = &[
    ("auto", Colors::Auto),
    ("truecolor", Colors::TrueColor),
    ("256", Colors::Ansi256),
    ("16", Colors::Ansi16),
    ("none", Colors::None),
];
const ICONS: &[(&str, Icons)] = &[
    ("auto", Icons::Auto),
    ("nerd", Icons::Nerd),
    ("unicode", Icons::Unicode),
];
const MICE: &[(&str, Mouse)] = &[
    ("on", Mouse::On),
    ("wheel", Mouse::Wheel),
    ("off", Mouse::Off),
];
const SWITCHES: &[(&str, Switch)] = &[
    ("auto", Switch::Auto),
    ("on", Switch::On),
    ("off", Switch::Off),
];
const DETAILS: &[(&str, Detail)] = &[("compact", Detail::Compact), ("full", Detail::Full)];
const THOUGHTS: &[(&str, Thoughts)] = &[
    ("folded", Thoughts::Folded),
    ("shown", Thoughts::Shown),
    ("hidden", Thoughts::Hidden),
];
const EMBEDS: &[(&str, Embed)] = &[("auto", Embed::Auto), ("link", Embed::Link)];
const DISTRIBUTIONS: &[(&str, Distribution)] = &[
    ("binary", Distribution::Binary),
    ("npx", Distribution::Npx),
    ("uvx", Distribution::Uvx),
];
const METHODS: &[(&str, NotifyMethod)] = &[
    ("auto", NotifyMethod::Auto),
    ("osc9", NotifyMethod::Osc9),
    ("osc777", NotifyMethod::Osc777),
    ("bell", NotifyMethod::Bell),
    ("off", NotifyMethod::Off),
];
const WHENS: &[(&str, NotifyWhen)] = &[
    ("unfocused", NotifyWhen::Unfocused),
    ("always", NotifyWhen::Always),
];
const EVENTS: &[(&str, NotifyEvent)] = &[
    ("turn_end", NotifyEvent::TurnEnd),
    ("needs_you", NotifyEvent::NeedsYou),
    ("error", NotifyEvent::Error),
];
const CLIPBOARDS: &[(&str, Clipboard)] = &[
    ("auto", Clipboard::Auto),
    ("osc52", Clipboard::Osc52),
    ("native", Clipboard::Native),
];

/// No limit for an integer setting without a range.
const ANY: RangeInclusive<i64> = 0..=u32::MAX as i64;

#[derive(Default)]
struct Reader {
    notes: Vec<Note>,
}

impl Reader {
    fn note(&mut self, path: &str, cause: impl std::fmt::Display) {
        self.notes.push(Note::warning(format!("{path}: {cause}")));
    }

    fn unknown(&mut self, path: &str) {
        self.notes
            .push(Note::warning(format!("unknown setting {path}")));
    }

    fn top(&mut self, key: &str, value: &Value, s: &mut Settings) {
        match key {
            "default_agent" => {
                if let Some(name) = self.string(key, value) {
                    s.default_agent = Some(name);
                }
            }
            "protocol" => {
                if let Some(protocol) = self.protocol(key, value) {
                    s.protocol = protocol;
                }
            }
            "agents" => self.agents(value, &mut s.agents),
            "keys" => self.keys(value, &mut s.keys),
            "registry" => self.section(key, value, &mut s.registry, Self::registry),
            "sessions" => self.section(key, value, &mut s.sessions, Self::sessions),
            "ui" => self.section(key, value, &mut s.ui, Self::ui),
            "transcript" => self.section(key, value, &mut s.transcript, Self::transcript),
            "composer" => self.section(key, value, &mut s.composer, Self::composer),
            "attachments" => self.section(key, value, &mut s.attachments, Self::attachments),
            "shell" => self.section(key, value, &mut s.shell, Self::shell),
            "footer" => self.section(key, value, &mut s.footer, Self::footer),
            "notifications" => self.section(key, value, &mut s.notifications, Self::notifications),
            "terminal" => self.section(key, value, &mut s.terminal, Self::terminal),
            "exit" => self.section(key, value, &mut s.exit, Self::exit),
            "log" => self.section(key, value, &mut s.log, Self::log),
            _ => self.unknown(key),
        }
    }

    /// Read each field of the table `name` with `field`. The function gives
    /// `false` for an unknown field.
    fn section<T>(
        &mut self,
        name: &str,
        value: &Value,
        target: &mut T,
        field: fn(&mut Self, &str, &Value, &str, &mut T) -> bool,
    ) {
        let Some(table) = self.table(name, value) else {
            return;
        };
        for (key, value) in table {
            let path = format!("{name}.{key}");
            if !field(self, key, value, &path, target) {
                self.unknown(&path);
            }
        }
    }

    fn registry(&mut self, key: &str, v: &Value, p: &str, r: &mut Registry) -> bool {
        fields!(self, key, p, v;
            "enabled" => r.enabled, boolean;
            "url" => r.url, https_url;
            "max_age_hours" => r.max_age_hours, integer, ANY;
            "prefer" => r.prefer, choices, DISTRIBUTIONS;
            "quarantine_url" => r.quarantine_url, https_url;
        )
    }

    fn sessions(&mut self, key: &str, v: &Value, p: &str, s: &mut Sessions) -> bool {
        fields!(self, key, p, v;
            "max_live" => s.max_live, integer, 1..=32;
        )
    }

    fn ui(&mut self, key: &str, v: &Value, p: &str, u: &mut Ui) -> bool {
        if key == "theme" {
            if let Some(name) = self.string(p, v) {
                u.theme = Some(name);
            }
            return true;
        }
        fields!(self, key, p, v;
            "background" => u.background, choice, BACKGROUNDS;
            "colors" => u.colors, choice, COLORS;
            "icons" => u.icons, choice, ICONS;
            "animations" => u.animations, boolean;
            "ascii" => u.ascii, boolean;
            "screen_reader" => u.screen_reader, boolean;
            "mouse" => u.mouse, choice, MICE;
            "hyperlinks" => u.hyperlinks, choice, SWITCHES;
            "max_width" => u.max_width, integer, ANY;
        )
    }

    fn transcript(&mut self, key: &str, v: &Value, p: &str, t: &mut Transcript) -> bool {
        fields!(self, key, p, v;
            "detail" => t.detail, choice, DETAILS;
            "thoughts" => t.thoughts, choice, THOUGHTS;
            "tool_output_lines" => t.tool_output_lines, integer, 1..=100;
            "diff_lines" => t.diff_lines, integer, 1..=1000;
            "syntax_highlight" => t.syntax_highlight, boolean;
        )
    }

    fn composer(&mut self, key: &str, v: &Value, p: &str, c: &mut Composer) -> bool {
        fields!(self, key, p, v;
            "vim" => c.vim, boolean;
            "max_rows" => c.max_rows, integer, 3..=40;
            "history_size" => c.history_size, integer, 0..=100_000;
            "paste_chip_lines" => c.paste_chip_lines, integer, ANY;
            "paste_chip_chars" => c.paste_chip_chars, integer, ANY;
        )
    }

    fn attachments(&mut self, key: &str, v: &Value, p: &str, a: &mut Attachments) -> bool {
        fields!(self, key, p, v;
            "embed" => a.embed, choice, EMBEDS;
            "embed_max_bytes" => a.embed_max_bytes, integer, 0..=i64::MAX;
            "image_max_bytes" => a.image_max_bytes, integer, 0..=i64::MAX;
        )
    }

    fn shell(&mut self, key: &str, v: &Value, p: &str, s: &mut Shell) -> bool {
        fields!(self, key, p, v;
            "enabled" => s.enabled, boolean;
            "attach_output" => s.attach_output, boolean;
            "attach_max_chars" => s.attach_max_chars, integer, 0..=i64::MAX;
        )
    }

    fn footer(&mut self, key: &str, v: &Value, p: &str, f: &mut Footer) -> bool {
        fields!(self, key, p, v;
            "items" => f.items, strings;
        )
    }

    fn notifications(&mut self, key: &str, v: &Value, p: &str, n: &mut Notifications) -> bool {
        fields!(self, key, p, v;
            "method" => n.method, choice, METHODS;
            "when" => n.when, choice, WHENS;
            "events" => n.events, choices, EVENTS;
        )
    }

    fn terminal(&mut self, key: &str, v: &Value, p: &str, t: &mut Terminal) -> bool {
        fields!(self, key, p, v;
            "title" => t.title, boolean;
            "progress" => t.progress, boolean;
            "clipboard" => t.clipboard, choice, CLIPBOARDS;
            "program_status" => t.program_status, boolean;
        )
    }

    fn exit(&mut self, key: &str, v: &Value, p: &str, e: &mut ExitSettings) -> bool {
        fields!(self, key, p, v;
            "print_resume_hint" => e.print_resume_hint, boolean;
            "print_transcript" => e.print_transcript, boolean;
        )
    }

    fn log(&mut self, key: &str, v: &Value, p: &str, l: &mut Log) -> bool {
        match key {
            "file" => {
                if let Some(file) = self.string(p, v) {
                    l.file = Some(PathBuf::from(file));
                }
                true
            }
            _ => false,
        }
    }

    fn agents(&mut self, value: &Value, agents: &mut BTreeMap<String, AgentSettings>) {
        let Some(table) = self.table("agents", value) else {
            return;
        };
        for (name, value) in table {
            let path = format!("agents.{name}");
            if !lott_core::catalog::is_valid_agent_name(name) {
                self.note(&path, "name is not valid");
                continue;
            }
            let Some(entry_table) = self.table(&path, value) else {
                continue;
            };
            let mut agent = AgentSettings::default();
            for (key, field_value) in entry_table {
                let field_path = format!("{path}.{key}");
                if !self.agent(key, field_value, &field_path, &mut agent) {
                    self.unknown(&field_path);
                }
            }
            match agent.command.as_deref() {
                Some(cmd) if !cmd.is_empty() => {
                    agents.insert(name.clone(), agent);
                }
                Some(_) => {
                    self.note(&path, "no command");
                }
                None => {
                    if !entry_table.contains_key("command") {
                        self.note(&path, "no command");
                    }
                }
            }
        }
    }

    fn agent(&mut self, key: &str, v: &Value, p: &str, a: &mut AgentSettings) -> bool {
        match key {
            "command" => {
                if let Some(command) = self.string(p, v) {
                    a.command = Some(command);
                }
            }
            "protocol" => {
                if let Some(protocol) = self.protocol(p, v) {
                    a.protocol = Some(protocol);
                }
            }
            _ => {
                return fields!(self, key, p, v;
                    "args" => a.args, strings;
                    "env" => a.env, string_table;
                    "session_defaults" => a.session_defaults, string_table;
                );
            }
        }
        true
    }

    /// Read the raw entries of the key map. The `keymap` capability checks
    /// the contexts, the actions and the key names.
    fn keys(&mut self, value: &Value, keys: &mut BTreeMap<String, KeyEntries>) {
        let Some(table) = self.table("keys", value) else {
            return;
        };
        for (context, value) in table {
            let path = format!("keys.{context}");
            let Some(entries) = self.table(&path, value) else {
                continue;
            };
            let entries = entries
                .iter()
                .filter_map(|(action, value)| {
                    let keys = self.strings(&format!("{path}.{action}"), value)?;
                    Some((action.clone(), keys))
                })
                .collect();
            keys.insert(context.clone(), entries);
        }
    }

    fn table<'a>(&mut self, path: &str, value: &'a Value) -> Option<&'a Table> {
        let table = value.as_table();
        if table.is_none() {
            self.note(path, "expected a table");
        }
        table
    }

    fn boolean(&mut self, path: &str, value: &Value) -> Option<bool> {
        let boolean = value.as_bool();
        if boolean.is_none() {
            self.note(path, "expected true or false");
        }
        boolean
    }

    fn string(&mut self, path: &str, value: &Value) -> Option<String> {
        let string = value.as_str().map(String::from);
        if string.is_none() {
            self.note(path, "expected a string");
        }
        string
    }

    /// A string that is an `https` address.
    fn https_url(&mut self, path: &str, value: &Value) -> Option<String> {
        let url = self.string(path, value)?;
        if url
            .get(..8)
            .is_some_and(|p| p.eq_ignore_ascii_case("https://"))
            && url.len() > 8
        {
            Some(url)
        } else {
            self.note(path, "expected an https address");
            None
        }
    }

    fn integer<T: TryFrom<i64>>(
        &mut self,
        path: &str,
        value: &Value,
        range: RangeInclusive<i64>,
    ) -> Option<T> {
        let Some(integer) = value.as_integer() else {
            self.note(path, "expected an integer");
            return None;
        };
        if !range.contains(&integer) {
            let (low, high) = range.into_inner();
            self.note(path, format!("{integer} is outside {low} to {high}"));
            return None;
        }
        T::try_from(integer).ok()
    }

    fn protocol(&mut self, path: &str, value: &Value) -> Option<Protocol> {
        let protocol = match value.as_integer() {
            Some(1) => Some(Protocol::V1),
            Some(2) => Some(Protocol::V2),
            _ => None,
        };
        if protocol.is_none() {
            self.note(path, "expected 1 or 2");
        }
        protocol
    }

    fn choice<T: Copy>(&mut self, path: &str, value: &Value, names: &[(&str, T)]) -> Option<T> {
        let choice = value
            .as_str()
            .and_then(|text| names.iter().find(|(name, _)| *name == text))
            .map(|(_, choice)| *choice);
        if choice.is_none() {
            self.note(path, format!("expected one of {}", list(names)));
        }
        choice
    }

    fn choices<T: Copy>(
        &mut self,
        path: &str,
        value: &Value,
        names: &[(&str, T)],
    ) -> Option<Vec<T>> {
        let choices = value.as_array().and_then(|items| {
            items
                .iter()
                .map(|item| {
                    let text = item.as_str()?;
                    names
                        .iter()
                        .find(|(name, _)| *name == text)
                        .map(|(_, choice)| *choice)
                })
                .collect::<Option<Vec<T>>>()
        });
        if choices.is_none() {
            self.note(path, format!("expected a list of {}", list(names)));
        }
        choices
    }

    fn strings(&mut self, path: &str, value: &Value) -> Option<Vec<String>> {
        let strings = value.as_array().and_then(|items| {
            items
                .iter()
                .map(|item| item.as_str().map(String::from))
                .collect::<Option<Vec<_>>>()
        });
        if strings.is_none() {
            self.note(path, "expected a list of strings");
        }
        strings
    }

    fn string_table(&mut self, path: &str, value: &Value) -> Option<BTreeMap<String, String>> {
        let table = value.as_table().and_then(|table| {
            table
                .iter()
                .map(|(key, value)| Some((key.clone(), value.as_str()?.to_string())))
                .collect::<Option<BTreeMap<_, _>>>()
        });
        if table.is_none() {
            self.note(path, "expected a table of strings");
        }
        table
    }
}

fn list<T>(names: &[(&str, T)]) -> String {
    names
        .iter()
        .map(|(name, _)| *name)
        .collect::<Vec<_>>()
        .join(", ")
}
