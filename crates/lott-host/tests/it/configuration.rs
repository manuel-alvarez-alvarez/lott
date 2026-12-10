//! The `configuration` capability, proved on the host API with temporary
//! directories.

use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use lott_core::settings::{
    Background, Clipboard, Colors, Detail, Distribution, Embed, Icons, Mouse, NotifyEvent,
    NotifyMethod, NotifyWhen, Overrides, Protocol, Switch, Thoughts,
};
use lott_core::{McpServer, McpTransport, Note, Settings};
use lott_host::{Config, ConfigError, Dirs, Environment, Loaded, LottFile, Place};
use tempfile::TempDir;

/// A home directory with a configuration file at the default path.
struct Home {
    dir: TempDir,
}

impl Home {
    fn new() -> Self {
        Home {
            dir: tempfile::tempdir().expect("a temporary directory"),
        }
    }

    fn with_file(text: &str) -> Self {
        let home = Home::new();
        home.write(text);
        home
    }

    fn root(&self) -> &Path {
        self.dir.path()
    }

    /// The default path: `~/.config/lott/config.toml`.
    fn config(&self) -> PathBuf {
        self.root().join(".config/lott/config.toml")
    }

    fn write(&self, text: &str) {
        let path = self.config();
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn environment(&self) -> Environment {
        [("HOME", self.root().as_os_str())].into_iter().collect()
    }

    fn load(&self) -> Loaded {
        Config::load(None, Overrides::default(), &self.environment())
            .expect("the configuration loads")
    }
}

fn texts(notes: &[Note]) -> Vec<&str> {
    notes.iter().map(|note| note.text.as_str()).collect()
}

fn mode(path: &Path) -> u32 {
    fs::metadata(path).unwrap().permissions().mode() & 0o777
}

// Scenario: configuration > Configuration file > No configuration file
#[test]
fn no_file_gives_the_default_of_each_setting() {
    let home = Home::new();

    let loaded = home.load();

    assert_eq!(loaded.config.settings(), &Settings::default());
    assert!(loaded.notes.is_empty());
    assert!(!home.config().exists(), "lott does not write the file");
}

// Scenario: configuration > Configuration file > File from the command line
#[test]
fn the_file_from_the_command_line_wins_over_the_default_path() {
    let home = Home::with_file("[ui]\nascii = false\n");
    let given = home.root().join("a.toml");
    fs::write(&given, "[ui]\nascii = true\n").unwrap();

    let loaded = Config::load(Some(&given), Overrides::default(), &home.environment())
        .expect("the configuration loads");

    assert!(loaded.config.settings().ui.ascii);
}

#[test]
fn the_variable_lott_config_wins_over_the_default_path() {
    let home = Home::with_file("[ui]\nascii = false\n");
    let given = home.root().join("b.toml");
    fs::write(&given, "[ui]\nascii = true\n").unwrap();
    let environment = [
        ("HOME", home.root().as_os_str()),
        ("LOTT_CONFIG", given.as_os_str()),
    ]
    .into_iter()
    .collect();

    let loaded = Config::load(None, Overrides::default(), &environment).unwrap();

    assert!(loaded.config.settings().ui.ascii);
}

#[test]
fn xdg_config_home_wins_over_the_home() {
    let home = Home::with_file("[ui]\nascii = false\n");
    let xdg = home.root().join("xdg");
    fs::create_dir_all(xdg.join("lott")).unwrap();
    fs::write(xdg.join("lott/config.toml"), "[ui]\nascii = true\n").unwrap();
    let environment = [
        ("HOME", home.root().as_os_str()),
        ("XDG_CONFIG_HOME", xdg.as_os_str()),
    ]
    .into_iter()
    .collect();

    let loaded = Config::load(None, Overrides::default(), &environment).unwrap();

    assert!(loaded.config.settings().ui.ascii);
}

// Scenario: configuration > Configuration file > Missing file from the command line
#[test]
fn a_missing_file_from_the_command_line_is_an_error_with_status_2() {
    let home = Home::new();
    let given = home.root().join("none.toml");

    let error = Config::load(Some(&given), Overrides::default(), &home.environment())
        .expect_err("a missing file from the command line is an error");

    assert!(error.to_string().contains(given.to_str().unwrap()));
    assert_eq!(error.status(), 2);
}

#[test]
fn a_missing_file_from_lott_config_is_an_error() {
    let home = Home::new();
    let given = home.root().join("none.toml");
    let environment = [("LOTT_CONFIG", given.as_os_str())].into_iter().collect();

    let error = Config::load(None, Overrides::default(), &environment).unwrap_err();

    assert_eq!(error, ConfigError::Missing { path: given });
}

// Scenario: configuration > Settings > Settings table
#[test]
fn an_empty_file_gives_the_default_of_each_row() {
    let home = Home::with_file("");

    let loaded = home.load();
    let s = loaded.config.settings();

    assert_eq!(s.default_agent, None);
    assert_eq!(s.protocol, Protocol::V1);
    assert!(s.agents.is_empty());
    assert!(s.registry.enabled);
    assert_eq!(
        s.registry.url,
        "https://cdn.agentclientprotocol.com/registry/v1/latest/registry.json"
    );
    assert_eq!(s.registry.max_age_hours, 24);
    assert_eq!(
        s.registry.prefer,
        [Distribution::Binary, Distribution::Npx, Distribution::Uvx]
    );
    assert_eq!(
        s.registry.quarantine_url,
        "https://raw.githubusercontent.com/agentclientprotocol/registry/main/quarantine.json"
    );
    assert_eq!(s.sessions.max_live, 8);
    assert_eq!(s.ui.theme, None);
    assert_eq!(s.ui.background, Background::Auto);
    assert_eq!(s.ui.colors, Colors::Auto);
    assert_eq!(s.ui.icons, Icons::Auto);
    assert!(s.ui.animations);
    assert!(!s.ui.ascii);
    assert!(!s.ui.screen_reader);
    assert_eq!(s.ui.mouse, Mouse::On);
    assert_eq!(s.ui.hyperlinks, Switch::Auto);
    assert_eq!(s.ui.max_width, 0);
    assert_eq!(s.transcript.detail, Detail::Quiet);
    assert_eq!(s.transcript.thoughts, Thoughts::Folded);
    assert_eq!(s.transcript.tool_output_lines, 5);
    assert_eq!(s.transcript.failed_output_lines, 20);
    assert_eq!(s.transcript.diff_lines, 40);
    assert!(s.transcript.syntax_highlight);
    assert!(!s.composer.vim);
    assert_eq!(s.composer.max_rows, 10);
    assert_eq!(s.composer.history_size, 1000);
    assert_eq!(s.composer.paste_chip_lines, 5);
    assert_eq!(s.composer.paste_chip_chars, 1000);
    assert_eq!(s.attachments.embed, Embed::Auto);
    assert_eq!(s.attachments.embed_max_bytes, 262_144);
    assert_eq!(s.attachments.image_max_bytes, 5_242_880);
    assert!(s.shell.enabled);
    assert_eq!(s.shell.output_lines, 5);
    assert!(s.shell.attach_output);
    assert_eq!(s.shell.attach_max_chars, 30_000);
    assert_eq!(
        s.footer.items,
        [
            "mode",
            "model",
            "thought_level",
            "context",
            "cost",
            "sessions"
        ]
    );
    assert_eq!(s.notifications.method, NotifyMethod::Auto);
    assert_eq!(s.notifications.when, NotifyWhen::Unfocused);
    assert_eq!(
        s.notifications.events,
        [
            NotifyEvent::TurnEnd,
            NotifyEvent::NeedsYou,
            NotifyEvent::Error
        ]
    );
    assert!(s.terminal.title);
    assert!(s.terminal.progress);
    assert_eq!(s.terminal.clipboard, Clipboard::Auto);
    assert!(s.terminal.program_status);
    assert!(s.exit.print_resume_hint);
    assert!(!s.exit.print_transcript);
    assert_eq!(s.log.file, None);
    assert!(s.keys.is_empty());
    assert!(loaded.notes.is_empty());
}

#[test]
fn the_file_sets_each_kind_of_setting() {
    let home = Home::with_file(
        r#"
default_agent = "fake"
protocol = 2

[agents.fake]
command = "fake-agent"
args = ["--fast"]
env = { A = "1" }
protocol = 1
session_defaults = { mode = "plan" }

[agents.other]
command = "other"

[registry]
prefer = ["uvx"]

[ui]
colors = "256"
max_width = 120

[notifications]
events = ["error"]

[log]
file = "/tmp/a.jsonl"

[keys.global]
"app.palette" = ["ctrl+k"]
"session.new" = []
"#,
    );

    let loaded = home.load();
    let s = loaded.config.settings();

    assert_eq!(texts(&loaded.notes), Vec::<&str>::new());
    assert_eq!(s.default_agent.as_deref(), Some("fake"));
    assert_eq!(s.protocol, Protocol::V2);
    let fake = &s.agents["fake"];
    assert_eq!(fake.command.as_deref(), Some("fake-agent"));
    assert_eq!(fake.args, ["--fast"]);
    assert_eq!(fake.env, BTreeMap::from([("A".into(), "1".into())]));
    assert_eq!(
        fake.session_defaults,
        BTreeMap::from([("mode".into(), "plan".into())])
    );
    assert_eq!(s.agent_protocol("fake"), Protocol::V1);
    // An agent without a protocol takes the value of `protocol`.
    assert_eq!(s.agent_protocol("other"), Protocol::V2);
    assert_eq!(s.registry.prefer, [Distribution::Uvx]);
    assert_eq!(s.ui.colors, Colors::Ansi256);
    assert_eq!(s.ui.max_width, 120);
    assert_eq!(s.notifications.events, [NotifyEvent::Error]);
    assert_eq!(s.log.file.as_deref(), Some(Path::new("/tmp/a.jsonl")));
    let global = &s.keys["global"];
    assert_eq!(global["app.palette"], ["ctrl+k"]);
    assert!(global["session.new"].is_empty());
}

// Scenario: configuration > Settings > Default value
#[test]
fn a_setting_that_the_file_does_not_set_has_its_default() {
    let home = Home::with_file("[ui]\nascii = true\n");

    assert_eq!(home.load().config.settings().sessions.max_live, 8);
}

// Scenario: configuration > Settings > Setting of zero
#[test]
fn setting_of_zero() {
    let home = Home::with_file("[transcript]\ntool_output_lines = 0\n");

    let loaded = home.load();

    assert!(
        texts(&loaded.notes).is_empty(),
        "{:?}",
        texts(&loaded.notes)
    );
    assert_eq!(loaded.config.settings().transcript.tool_output_lines, 0);
}

// Scenario: configuration > Settings > Removed diff setting
#[test]
fn the_diff_setting_gives_no_note() {
    let home = Home::with_file("[transcript]\ndiff_lines = 40\ntool_output_lines = 3\n");

    let loaded = home.load();

    assert!(
        texts(&loaded.notes).is_empty(),
        "{:?}",
        texts(&loaded.notes)
    );
    assert_eq!(loaded.config.settings().transcript.tool_output_lines, 3);
}

// Scenario: configuration > Settings > Diff lines from the file
#[test]
fn diff_lines_from_the_file() {
    let home = Home::with_file("[transcript]\ndiff_lines = 12\n");

    let loaded = home.load();

    assert!(
        texts(&loaded.notes).is_empty(),
        "{:?}",
        texts(&loaded.notes)
    );
    assert_eq!(loaded.config.settings().transcript.diff_lines, 12);
}

// Scenario: configuration > Settings > Diff lines out of the range
#[test]
fn diff_lines_out_of_the_range() {
    let home = Home::with_file("[transcript]\ndiff_lines = 0\n");

    let loaded = home.load();

    let notes = texts(&loaded.notes);
    assert_eq!(notes.len(), 1, "{notes:?}");
    assert!(notes[0].contains("transcript.diff_lines"), "{notes:?}");
    assert_eq!(loaded.config.settings().transcript.diff_lines, 40);
}

// Scenario: configuration > Settings > Output lines of a command
#[test]
fn output_lines_of_a_command() {
    let home = Home::with_file("");

    assert_eq!(home.load().config.settings().shell.output_lines, 5);
}

// Requirement: configuration > Settings: the ranges of the output settings.
#[test]
fn the_output_settings_keep_their_ranges() {
    let home = Home::with_file(
        "[transcript]\nfailed_output_lines = 0\ntool_output_lines = 101\n[shell]\noutput_lines = 101\n",
    );

    let loaded = home.load();
    let s = loaded.config.settings();

    assert_eq!(texts(&loaded.notes).len(), 3, "{:?}", texts(&loaded.notes));
    assert_eq!(s.transcript.failed_output_lines, 20);
    assert_eq!(s.transcript.tool_output_lines, 5);
    assert_eq!(s.shell.output_lines, 5);
}

// Scenario: configuration > Settings > Settings table
#[test]
fn transcript_detail_reads_quiet_compact_and_full() {
    for (text, detail) in [
        ("quiet", Detail::Quiet),
        ("compact", Detail::Compact),
        ("full", Detail::Full),
    ] {
        let home = Home::with_file(&format!("[transcript]\ndetail = \"{text}\"\n"));
        assert_eq!(home.load().config.settings().transcript.detail, detail);
    }
}

// Scenario: configuration > Settings > Value from the file
#[test]
fn a_setting_that_the_file_sets_has_the_value_of_the_file() {
    let home = Home::with_file("[transcript]\ndetail = \"full\"\n");

    assert_eq!(
        home.load().config.settings().transcript.detail,
        Detail::Full
    );
}

// Scenario: configuration > Order of the sources > Sources of settings
#[test]
fn each_source_before_the_file_sets_its_setting() {
    let home = Home::with_file(
        "protocol = 1\nlog.file = \"/tmp/file.jsonl\"\n[ui]\nscreen_reader = false\ncolors = \"16\"\n[agents.fake]\ncommand = \"fake-agent\"\nprotocol = 1\n",
    );
    let command_line = Overrides {
        protocol: Some(Protocol::V2),
        screen_reader: Some(true),
        log_file: Some(PathBuf::from("/tmp/option.jsonl")),
        ..Overrides::default()
    };
    let environment = [
        ("HOME", home.root().as_os_str()),
        ("NO_COLOR", OsStr::new("1")),
    ]
    .into_iter()
    .collect();

    let loaded = Config::load(None, command_line, &environment).unwrap();
    let s = loaded.config.settings();

    assert_eq!(s.protocol, Protocol::V2);
    assert_eq!(s.agent_protocol("fake"), Protocol::V2);
    assert!(s.ui.screen_reader);
    assert_eq!(s.log.file.as_deref(), Some(Path::new("/tmp/option.jsonl")));
    assert_eq!(s.ui.colors, Colors::None);
}

// Scenario: configuration > Order of the sources > Option wins over the file
#[test]
fn the_protocol_option_wins_over_the_file() {
    let home = Home::with_file("protocol = 1\n");
    let command_line = Overrides {
        protocol: Some(Protocol::V2),
        ..Overrides::default()
    };

    let loaded = Config::load(None, command_line, &home.environment()).unwrap();

    assert_eq!(loaded.config.settings().protocol, Protocol::V2);
}

// Scenario: configuration > Order of the sources > No colour
#[test]
fn no_color_wins_over_the_file() {
    let home = Home::with_file("[ui]\ncolors = \"truecolor\"\n");
    let environment = [
        ("HOME", home.root().as_os_str()),
        ("NO_COLOR", OsStr::new("1")),
    ]
    .into_iter()
    .collect();

    let loaded = Config::load(None, Overrides::default(), &environment).unwrap();

    assert_eq!(loaded.config.settings().ui.colors, Colors::None);
}

#[test]
fn an_empty_no_color_changes_nothing() {
    let home = Home::with_file("[ui]\ncolors = \"truecolor\"\n");
    let environment = [
        ("HOME", home.root().as_os_str()),
        ("NO_COLOR", OsStr::new("")),
    ]
    .into_iter()
    .collect();

    let loaded = Config::load(None, Overrides::default(), &environment).unwrap();

    assert_eq!(loaded.config.settings().ui.colors, Colors::TrueColor);
}

#[test]
fn the_command_line_wins_over_the_environment() {
    let home = Home::new();
    let command_line = Overrides {
        colors: Some(Colors::Ansi16),
        ..Overrides::default()
    };
    let environment = [
        ("HOME", home.root().as_os_str()),
        ("NO_COLOR", OsStr::new("1")),
    ]
    .into_iter()
    .collect();

    let loaded = Config::load(None, command_line, &environment).unwrap();

    assert_eq!(loaded.config.settings().ui.colors, Colors::Ansi16);
}

#[test]
fn a_syntax_fault_gives_the_path_the_line_and_the_cause() {
    let home = Home::with_file("[ui]\nascii = true\nui = [\n");

    let error = Config::load(None, Overrides::default(), &home.environment()).unwrap_err();

    let ConfigError::Syntax { path, line, cause } = &error else {
        panic!("a syntax fault: {error:?}");
    };
    assert_eq!(path, &home.config());
    assert_eq!(*line, 3);
    assert!(!cause.is_empty());
    let message = error.to_string();
    assert!(
        message.contains(home.config().to_str().unwrap()),
        "{message}"
    );
    assert!(message.contains("line 3"), "{message}");
    assert_eq!(error.status(), 2);
}

// Scenario: configuration > Setting that is not valid > Value outside the range
#[test]
fn a_value_outside_the_range_keeps_the_default_and_other_settings_apply() {
    let home = Home::with_file("[sessions]\nmax_live = 0\n[ui]\nascii = true\n");

    let loaded = home.load();

    assert_eq!(texts(&loaded.notes).len(), 1);
    assert!(loaded.notes[0].text.contains("sessions.max_live"));
    assert_eq!(loaded.config.settings().sessions.max_live, 8);
    assert!(loaded.config.settings().ui.ascii);
}

#[test]
fn a_wrong_type_keeps_the_default_with_a_note() {
    let home = Home::with_file(
        "[ui]\nascii = \"yes\"\nmouse = \"left\"\n[footer]\nitems = [1]\n[composer]\nmax_rows = 41\n",
    );

    let loaded = home.load();
    let s = loaded.config.settings();

    assert!(!s.ui.ascii);
    assert_eq!(s.ui.mouse, Mouse::On);
    assert_eq!(s.footer.items.len(), 6);
    assert_eq!(s.composer.max_rows, 10);
    let notes = texts(&loaded.notes);
    assert_eq!(notes.len(), 4, "{notes:?}");
    for name in ["ui.ascii", "ui.mouse", "footer.items", "composer.max_rows"] {
        assert!(
            notes.iter().any(|note| note.contains(name)),
            "{name}: {notes:?}"
        );
    }
}

// Scenario: configuration > Setting that is not valid > Unknown setting
#[test]
fn an_unknown_setting_gives_a_note() {
    let home = Home::with_file("[ui]\nsparkle = true\n");

    let loaded = home.load();

    assert_eq!(texts(&loaded.notes), ["unknown setting ui.sparkle"]);
    assert_eq!(loaded.config.settings(), &Settings::default());
}

// Scenario: configuration > Reload > Reload a theme setting
#[test]
fn a_reload_applies_a_changed_theme() {
    let home = Home::with_file("[ui]\ntheme = \"dark\"\n");
    let mut config = home.load().config;

    home.write("[ui]\ntheme = \"light\"\n");
    let notes = config.reload();

    assert_eq!(config.settings().ui.theme.as_deref(), Some("light"));
    assert!(notes.is_empty(), "{notes:?}");
}

// Scenario: configuration > Reload > Reload a broken file
#[test]
fn a_reload_of_a_broken_file_keeps_the_settings() {
    let home = Home::with_file("[ui]\ntheme = \"dark\"\n");
    let mut config = home.load().config;
    let before = config.settings().clone();

    home.write("[ui]\ntheme = \"light\"\nascii = [\n");
    let notes = config.reload();

    assert_eq!(notes.len(), 1);
    assert!(notes[0].text.contains("line 3"), "{notes:?}");
    assert_eq!(config.settings(), &before);
}

#[test]
fn a_reload_keeps_the_settings_of_the_next_start_with_a_note() {
    let home = Home::with_file("protocol = 1\n[ui]\nascii = false\n");
    let mut config = home.load().config;

    home.write(
        "default_agent = \"fake\"\nprotocol = 2\n[agents.fake]\ncommand = \"x\"\n[ui]\nascii = true\nscreen_reader = true\n",
    );
    let notes = config.reload();

    let s = config.settings();
    assert!(s.ui.ascii, "other settings apply");
    assert_eq!(s.default_agent, None);
    assert_eq!(s.protocol, Protocol::V1);
    assert!(s.agents.is_empty());
    assert!(!s.ui.screen_reader);
    let notes = texts(&notes);
    assert_eq!(notes.len(), 4, "{notes:?}");
    for name in ["default_agent", "protocol", "agents", "ui.screen_reader"] {
        assert!(
            notes
                .iter()
                .any(|note| note.starts_with(name) && note.contains("next start")),
            "{name}: {notes:?}"
        );
    }
}

#[test]
fn a_reload_gives_the_notes_of_settings_that_are_not_valid() {
    let home = Home::with_file("");
    let mut config = home.load().config;

    home.write("[ui]\nsparkle = true\n");

    assert_eq!(texts(&config.reload()), ["unknown setting ui.sparkle"]);
}

fn dirs_from(variables: &[(&str, &Path)]) -> Dirs {
    let environment: Environment = variables.iter().copied().collect();
    Dirs::locate(&environment).expect("the directories are set")
}

// Scenario: configuration > State and cache directories > Files of lott
#[test]
fn each_file_of_lott_is_in_the_directory_of_its_row() {
    let home = Home::new();
    let dirs = dirs_from(&[("HOME", home.root())]);
    let state = home.root().join(".local/state/lott");
    let cache = home.root().join(".cache/lott");

    for (file, path) in [
        (LottFile::History, state.join("history.jsonl")),
        (LottFile::Sessions, state.join("sessions.json")),
        (LottFile::Consent, state.join("consent.json")),
        (LottFile::Registry, cache.join("registry.json")),
        (LottFile::Agents, cache.join("agents")),
        (LottFile::Media, cache.join("media")),
    ] {
        assert_eq!(dirs.path(file), path, "{file:?}");
    }
    assert_eq!(dirs.dir(Place::State), state);
    assert_eq!(dirs.dir(Place::Cache), cache);
}

#[test]
fn the_cache_directory_comes_from_its_variable() {
    let home = Home::new();
    let cache = home.root().join("c");
    let dirs = dirs_from(&[("HOME", home.root()), ("XDG_CACHE_HOME", &cache)]);

    dirs.write(LottFile::Registry, b"{}").unwrap();
    let agents = dirs.make_dir(LottFile::Agents).unwrap();

    let file = cache.join("lott/registry.json");
    assert_eq!(fs::read(&file).unwrap(), b"{}");
    assert_eq!(mode(&file), 0o600);
    assert_eq!(agents, cache.join("lott/agents"));
    assert_eq!(mode(&agents), 0o700);
    assert_eq!(mode(&cache.join("lott")), 0o700);
}

// Scenario: configuration > State and cache directories > State directory from the variable
#[test]
fn the_state_directory_comes_from_its_variable() {
    let home = Home::new();
    let state = home.root().join("s");
    let dirs = dirs_from(&[("HOME", home.root()), ("XDG_STATE_HOME", &state)]);

    dirs.write(LottFile::History, b"{\"text\":\"hi\"}\n")
        .unwrap();

    let file = state.join("lott/history.jsonl");
    assert!(file.exists());
    assert_eq!(mode(&file), 0o600);
    assert_eq!(mode(&state.join("lott")), 0o700);
}

#[test]
fn a_write_replaces_the_file_and_leaves_no_temporary_file() {
    let home = Home::new();
    let dirs = dirs_from(&[("HOME", home.root())]);

    dirs.write(LottFile::Consent, b"old").unwrap();
    dirs.write(LottFile::Consent, b"new").unwrap();

    assert_eq!(fs::read(dirs.path(LottFile::Consent)).unwrap(), b"new");
    let names: Vec<_> = fs::read_dir(dirs.dir(Place::State))
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    assert_eq!(names, ["consent.json"]);
}

fn session_index(bytes: &[u8]) -> Option<Vec<String>> {
    serde_json::from_slice(bytes).ok()
}

// Scenario: configuration > Safe writes of state files > Broken state file
#[test]
fn a_broken_state_file_reads_as_empty_and_the_next_write_replaces_it() {
    let home = Home::new();
    let dirs = dirs_from(&[("HOME", home.root())]);
    fs::create_dir_all(dirs.dir(Place::State)).unwrap();
    fs::write(dirs.path(LottFile::Sessions), "not json").unwrap();

    let index = dirs.read(LottFile::Sessions, session_index);

    assert!(index.is_empty());
    dirs.write(LottFile::Sessions, b"[\"abc\"]").unwrap();
    assert_eq!(dirs.read(LottFile::Sessions, session_index), ["abc"]);
}

#[test]
fn a_missing_state_file_reads_as_empty() {
    let home = Home::new();
    let dirs = dirs_from(&[("HOME", home.root())]);

    assert!(dirs.read(LottFile::Sessions, session_index).is_empty());
}

// Requirement: configuration > Settings (the values of ui.icons)
#[test]
fn the_file_sets_the_icon_form() {
    for (text, icons) in [
        ("auto", Icons::Auto),
        ("nerd", Icons::Nerd),
        ("unicode", Icons::Unicode),
    ] {
        let home = Home::with_file(&format!("[ui]\nicons = \"{text}\"\n"));
        let loaded = home.load();
        assert_eq!(loaded.config.settings().ui.icons, icons, "{text}");
        assert!(loaded.notes.is_empty(), "{text}");
    }
    let home = Home::with_file("[ui]\nicons = \"emoji\"\n");
    let loaded = home.load();
    assert_eq!(loaded.config.settings().ui.icons, Icons::Auto);
    assert!(
        texts(&loaded.notes)
            .iter()
            .any(|note| note.contains("ui.icons"))
    );
}

fn servers(home: &Home) -> (Vec<McpServer>, Vec<String>) {
    let loaded = home.load();
    let notes = loaded.notes.iter().map(|note| note.text.clone()).collect();
    (loaded.config.settings().mcp_servers.clone(), notes)
}

fn names(servers: &[McpServer]) -> Vec<(&str, &str)> {
    servers
        .iter()
        .map(|server| (server.name.as_str(), server.transport_name()))
        .collect()
}

// Scenario: mcp-servers > Servers in the configuration file > Server of each transport
#[test]
fn server_of_each_transport() {
    let home = Home::with_file(
        r#"
[mcp_servers.fs]
command = "/usr/bin/mcp-fs"
args = ["--ro"]
env = { ZED = "1", LOG = "2" }

[mcp_servers.docs]
type = "http"
url = "https://docs.example/mcp"
headers = { X-Key = "k1" }

[mcp_servers.old]
type = "sse"
url = "https://old.example/sse"
"#,
    );

    let (servers, notes) = servers(&home);

    assert!(notes.is_empty(), "{notes:?}");
    assert_eq!(
        names(&servers),
        [("fs", "stdio"), ("docs", "http"), ("old", "sse")]
    );
    assert_eq!(
        servers[0].transport,
        McpTransport::Stdio {
            command: "/usr/bin/mcp-fs".into(),
            args: vec!["--ro".into()],
            env: vec![("ZED".into(), "1".into()), ("LOG".into(), "2".into())],
        }
    );
    assert_eq!(
        servers[1].transport,
        McpTransport::Http {
            url: "https://docs.example/mcp".into(),
            headers: vec![("X-Key".into(), "k1".into())],
        }
    );
}

// Scenario: mcp-servers > Servers in the configuration file > Type left out
#[test]
fn type_left_out() {
    let home = Home::with_file("[mcp_servers.fs]\ncommand = \"/usr/bin/mcp-fs\"\n");

    let (servers, notes) = servers(&home);

    assert!(notes.is_empty(), "{notes:?}");
    assert_eq!(names(&servers), [("fs", "stdio")]);
}

// Scenario: mcp-servers > Servers that are not valid > Stdio server with no command
#[test]
fn stdio_server_with_no_command() {
    let home = Home::with_file(
        "[mcp_servers.fs]\ntype = \"stdio\"\n[mcp_servers.docs]\ntype = \"http\"\nurl = \"https://d.example\"\n",
    );

    let (servers, notes) = servers(&home);

    assert_eq!(notes.len(), 1, "{notes:?}");
    assert!(notes[0].contains("mcp_servers.fs"), "{notes:?}");
    assert_eq!(names(&servers), [("docs", "http")]);
}

// Scenario: mcp-servers > Servers that are not valid > Unknown type
#[test]
fn unknown_type() {
    let home = Home::with_file("[mcp_servers.x]\ntype = \"acp\"\n");

    let (servers, notes) = servers(&home);

    assert_eq!(notes.len(), 1, "{notes:?}");
    assert!(notes[0].contains("mcp_servers.x"), "{notes:?}");
    assert!(servers.is_empty());
}

#[test]
fn a_server_with_a_field_of_a_wrong_type_is_dropped() {
    let home = Home::with_file(
        "[mcp_servers.a]\ncommand = \"/a\"\nargs = \"x\"\n[mcp_servers.b]\ncommand = \"/b\"\n",
    );

    let (servers, notes) = servers(&home);

    assert_eq!(notes.len(), 1, "{notes:?}");
    assert!(notes[0].contains("mcp_servers.a.args"), "{notes:?}");
    assert_eq!(names(&servers), [("b", "stdio")]);
}

// Scenario: configuration > Tables of servers and providers > Reload of a server
#[test]
fn reload_of_a_server() {
    let home = Home::with_file("");
    let mut config = home.load().config;

    home.write("[mcp_servers.docs]\ntype = \"http\"\nurl = \"https://d.example\"\n");
    let notes = config.reload();

    assert_eq!(names(&config.settings().mcp_servers), [("docs", "http")]);
    let notes = texts(&notes);
    assert_eq!(notes.len(), 1, "{notes:?}");
    assert!(notes[0].contains("next session"), "{notes:?}");
}

// Scenario: configuration > Tables of servers and providers > Unknown field of a server
#[test]
fn unknown_field_of_a_server() {
    let home =
        Home::with_file("[mcp_servers.fs]\ncommand = \"/usr/bin/mcp-fs\"\ncolor = \"red\"\n");

    let (servers, notes) = servers(&home);

    assert_eq!(notes, ["unknown setting mcp_servers.fs.color"]);
    assert_eq!(names(&servers), [("fs", "stdio")]);
}

// Scenario: configuration > Tables of servers and providers > Unknown field of a server
#[test]
fn an_unknown_field_of_another_transport_keeps_the_server() {
    let home = Home::with_file(
        "[mcp_servers.fs]\ncommand = \"/usr/bin/mcp-fs\"\nurl = 123\n[mcp_servers.docs]\ntype = \"http\"\nurl = \"https://d.example\"\ncommand = 123\n",
    );

    let (servers, notes) = servers(&home);

    assert_eq!(
        notes,
        [
            "unknown setting mcp_servers.fs.url",
            "unknown setting mcp_servers.docs.command"
        ]
    );
    assert_eq!(names(&servers), [("fs", "stdio"), ("docs", "http")]);
}

fn load_with(home: &Home, variables: &[(&str, &str)]) -> Loaded {
    let environment: Environment = std::iter::once(("HOME", home.root().as_os_str()))
        .chain(variables.iter().map(|(k, v)| (*k, OsStr::new(*v))))
        .collect();
    Config::load(None, Overrides::default(), &environment).expect("the configuration loads")
}

const DOCS_WITH_VARIABLE: &str = "[mcp_servers.docs]\ntype = \"http\"\nurl = \"https://d.example\"\nheaders = { Authorization = { env = \"DOCS_KEY\", prefix = \"Bearer \" } }\n";

// Scenario: providers > Header values from the environment > Variable of a server
#[test]
fn variable_of_a_server() {
    let home = Home::with_file(DOCS_WITH_VARIABLE);

    let loaded = load_with(&home, &[("DOCS_KEY", "k1")]);

    assert!(loaded.notes.is_empty(), "{:?}", loaded.notes);
    let server = &loaded.config.settings().mcp_servers[0];
    assert_eq!(
        server.transport,
        McpTransport::Http {
            url: "https://d.example".into(),
            headers: vec![("Authorization".into(), "Bearer k1".into())],
        }
    );
    assert_eq!(server.unset_variable, None);
}

// Scenario: providers > Header values from the environment > Variable of a server
#[test]
fn variable_of_a_server_that_is_not_set() {
    let home = Home::with_file(DOCS_WITH_VARIABLE);

    let loaded = load_with(&home, &[]);

    let notes = texts(&loaded.notes);
    assert_eq!(
        notes,
        ["mcp_servers.docs.headers.Authorization: unset variable DOCS_KEY"]
    );
    let servers = &loaded.config.settings().mcp_servers;
    assert_eq!(names(servers), [("docs", "http")]);
    assert_eq!(servers[0].unset_variable.as_deref(), Some("DOCS_KEY"));
}

#[test]
fn a_header_value_of_a_wrong_type_drops_the_server() {
    let home = Home::with_file(
        "[mcp_servers.docs]\ntype = \"http\"\nurl = \"https://d.example\"\nheaders = { A = 5 }\n",
    );

    let (servers, notes) = servers(&home);

    assert_eq!(notes.len(), 1, "{notes:?}");
    assert!(servers.is_empty());
}

// Scenario: providers > Providers in the configuration file > Provider of a named agent
#[test]
fn provider_of_a_named_agent() {
    let home = Home::with_file(
        "[agents.claude.providers.main]\napi_type = \"anthropic\"\nbase_url = \"https://llm.example\"\n",
    );
    let loaded = load_with(&home, &[]);

    let provider = &loaded.config.settings().agents["claude"].providers["main"];
    assert_eq!(provider.api_type, "anthropic");
    assert_eq!(provider.base_url, "https://llm.example");
    assert!(provider.headers.is_empty());
    assert!(loaded.notes.is_empty(), "{:?}", loaded.notes);
}

// Scenario: providers > Providers in the configuration file > Provider of a different agent
#[test]
fn provider_of_a_different_agent() {
    let home = Home::with_file(
        "[agents.other.providers.main]\napi_type = \"anthropic\"\nbase_url = \"https://llm.example\"\n",
    );
    let loaded = load_with(&home, &[]);

    let agents = &loaded.config.settings().agents;
    assert!(!agents.contains_key("claude"));
    assert!(agents["other"].providers.contains_key("main"));
}

// Scenario: providers > Providers in the configuration file > Provider with no base URL
#[test]
fn provider_with_no_base_url() {
    let home = Home::with_file(
        "[agents.claude]\ncommand = \"claude\"\n[agents.claude.providers.main]\napi_type = \"openai\"\n",
    );
    let loaded = load_with(&home, &[]);

    assert_eq!(
        texts(&loaded.notes),
        ["agents.claude.providers.main: no base_url"]
    );
    assert!(
        loaded.config.settings().agents["claude"]
            .providers
            .is_empty()
    );
}

const WITH_KEY: &str = "[agents.claude.providers.main]
api_type = \"anthropic\"
base_url = \"https://llm.example\"
headers = { Authorization = { env = \"API_KEY\", prefix = \"Bearer \" }, X-Org = \"acme\" }
";

// Scenario: providers > Header values from the environment > Value from a variable
#[test]
fn value_from_a_variable() {
    let loaded = load_with(&Home::with_file(WITH_KEY), &[("API_KEY", "k1")]);

    let headers = &loaded.config.settings().agents["claude"].providers["main"].headers;
    assert_eq!(headers["Authorization"], "Bearer k1");
    assert_eq!(headers["X-Org"], "acme");
}

// Scenario: providers > Header values from the environment > Variable not set
#[test]
fn variable_not_set() {
    let loaded = load_with(&Home::with_file(WITH_KEY), &[]);

    assert_eq!(loaded.notes.len(), 1);
    assert!(
        loaded.notes[0].text.contains("API_KEY"),
        "{:?}",
        loaded.notes
    );
    assert!(
        loaded.config.settings().agents["claude"]
            .providers
            .is_empty()
    );
}
