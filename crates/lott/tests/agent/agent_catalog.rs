//! The `agent-catalog` capability, proved on the `lott` binary in a
//! pseudo-terminal with the fake agent.
//!
//! This test binary is also the fake agent. When the script variable is set,
//! `main` runs the script of the fake agent in place of the tests.

use crate::common;

use std::ffi::OsStr;
use std::fs;
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use crate::common::{QUIT, Terminal, Version, VersionTest, in_both_versions};
use libtest_mimic::Trial;
use lott_fake_agent::{Record, SCRIPT_VARIABLE, Script, Step, initialize_result};
use portable_pty::CommandBuilder;

/// The trials of this module.
pub fn trials() -> Vec<Trial> {
    // These tests start no agent.
    let tests: &[(&str, fn())] = &[
        (
            "command_with_a_space_is_not_split_and_fails_to_start",
            command_with_a_space_is_not_split_and_fails_to_start,
        ),
        (
            "command_does_not_expand_tilde_or_variables",
            command_does_not_expand_tilde_or_variables,
        ),
        (
            "invalid_agent_name_shows_note_and_is_absent_from_picker",
            invalid_agent_name_shows_note_and_is_absent_from_picker,
        ),
        (
            "no_agent_at_all_shows_guidance_and_escape_quits_with_status_0",
            no_agent_at_all_shows_guidance_and_escape_quits_with_status_0,
        ),
        (
            "escape_leaves_the_agent_picker_with_status_0_and_starts_no_agent",
            escape_leaves_the_agent_picker_with_status_0_and_starts_no_agent,
        ),
        (
            "named_agent_without_program_shows_looked_for_hint",
            named_agent_without_program_shows_looked_for_hint,
        ),
        (
            "registry_off_lists_only_named_agents_and_sends_no_request",
            registry_off_lists_only_named_agents_and_sends_no_request,
        ),
        (
            "name_only_in_the_registry_shows_the_consent_and_esc_quits_with_status_0",
            name_only_in_the_registry_shows_the_consent_and_esc_quits_with_status_0,
        ),
        (
            "quarantined_agent_on_the_command_line_exits_with_status_2",
            quarantined_agent_on_the_command_line_exits_with_status_2,
        ),
        (
            "package_agent_without_npx_shows_the_reason_and_the_hint",
            package_agent_without_npx_shows_the_reason_and_the_hint,
        ),
        (
            "registry_description_cannot_send_an_escape_sequence",
            registry_description_cannot_send_an_escape_sequence,
        ),
    ];
    // These tests start the fake agent. They run in ACP v1 and in ACP v2.
    let versioned: &[VersionTest] = &[
        (
            "named_agent_starts_with_configured_arguments",
            named_agent_starts_with_configured_arguments,
        ),
        (
            "named_agent_env_replaces_parent_variable_and_keeps_others",
            named_agent_env_replaces_parent_variable_and_keeps_others,
        ),
        (
            "entry_without_a_command_shows_note_and_other_named_agent_starts",
            entry_without_a_command_shows_note_and_other_named_agent_starts,
        ),
        (
            "a_table_with_only_providers_is_not_listed_as_a_configured_agent",
            a_table_with_only_providers_is_not_listed_as_a_configured_agent,
        ),
        (
            "enter_on_named_agent_in_picker_starts_it_without_consent",
            enter_on_named_agent_in_picker_starts_it_without_consent,
        ),
        (
            "program_after_the_separator_sends_no_registry_request",
            program_after_the_separator_sends_no_registry_request,
        ),
        (
            "configured_name_hides_a_registry_id",
            configured_name_hides_a_registry_id,
        ),
        (
            "named_agent_with_a_quarantined_name_starts",
            named_agent_with_a_quarantined_name_starts,
        ),
        (
            "installed_agent_starts_without_the_network",
            installed_agent_starts_without_the_network,
        ),
        (
            "kept_version_starts_without_the_network_and_the_choice_shows_again",
            kept_version_starts_without_the_network_and_the_choice_shows_again,
        ),
    ];
    tests
        .iter()
        .map(|&(name, test)| {
            test_trial!(name, move || {
                test();
                Ok(())
            })
        })
        .chain(in_both_versions(module_path!(), versioned))
        .collect()
}

struct Fixture {
    dir: tempfile::TempDir,
    version: Version,
}

impl Fixture {
    /// A fixture for a test that starts no agent, or that runs only in v1.
    fn new(script: Script) -> Self {
        Self::in_version(Version::V1, script)
    }

    fn in_version(version: Version, script: Script) -> Self {
        let dir = tempfile::tempdir().expect("a temporary directory");
        fs::create_dir(dir.path().join("bin")).unwrap();
        let test = std::env::current_exe().expect("the test has a path");
        std::os::unix::fs::symlink(test, dir.path().join("bin/fake-agent")).unwrap();
        script.write_to(&dir.path().join("script.json"));
        Fixture { dir, version }
    }

    fn path(&self, name: &str) -> PathBuf {
        self.dir.path().join(name)
    }

    fn write_config(&self, text: &str) {
        let path = self.path("config/lott/config.toml");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn search_path(&self) -> std::ffi::OsString {
        let mut paths = vec![self.path("bin")];
        paths.extend(std::env::split_paths(
            &std::env::var_os("PATH").unwrap_or_default(),
        ));
        std::env::join_paths(paths).unwrap()
    }

    fn command(&self, args: &[&str]) -> CommandBuilder {
        let mut command = crate::common::command(env!("CARGO_BIN_EXE_lott"));
        self.version.select(&mut command);
        command.args(args.iter().map(OsStr::new));
        command.cwd(self.dir.path());
        command.env(SCRIPT_VARIABLE, self.path("script.json"));
        command.env("PATH", self.search_path());
        command.env("XDG_CONFIG_HOME", self.path("config"));
        command.env("HOME", self.dir.path());
        command.env_remove("LOTT_CONFIG");
        command
    }

    fn lott(&self, args: &[&str]) -> Terminal {
        let terminal = Terminal::start(self.command(args));
        terminal.wait_for_first_screen();
        terminal
    }

    fn lott_raw(&self, args: &[&str]) -> Terminal {
        Terminal::start(self.command(args))
    }

    fn records(&self, name: &str) -> Vec<Record> {
        lines(&self.path(name))
            .iter()
            .map(|line| serde_json::from_str(line).expect("a record is JSON"))
            .collect()
    }

    fn wait_for_lines(&self, name: &str, count: usize) -> Vec<String> {
        let path = self.path(name);
        wait_for(&format!("{count} lines in {name}"), || {
            lines(&path).len() >= count
        });
        lines(&path)
    }
}

fn lines(path: &Path) -> Vec<String> {
    fs::read_to_string(path)
        .map(|text| text.lines().map(str::to_owned).collect())
        .unwrap_or_default()
}

fn wait_for(claim: &str, holds: impl Fn() -> bool) {
    let start = Instant::now();
    while !holds() {
        assert!(
            start.elapsed() < Duration::from_secs(10),
            "timeout: {claim}"
        );
        thread::sleep(Duration::from_millis(10));
    }
}

fn wait_for_text(terminal: &Terminal, text: &str) {
    terminal.wait_until(&format!("the screen shows {text:?}"), |terminal| {
        terminal.screen().contents().contains(text)
    });
}

fn quit(terminal: &mut Terminal) -> u32 {
    terminal.press(QUIT);
    terminal.wait_for_exit().exit_code()
}

fn record(path: &str) -> Step {
    Step::Record { path: path.into() }
}

// Scenario: agent-catalog > Named agent > Named agent with arguments
fn named_agent_starts_with_configured_arguments(version: Version) {
    let fixture = Fixture::in_version(
        version,
        Script::new()
            .then(record("start.jsonl"))
            .handshake(initialize_result(Some("fake"), Some("Fake Agent"))),
    );
    fixture.write_config(
        r#"
[agents.fake]
command = "fake-agent"
args = ["--flag", "two words"]
"#,
    );

    let mut terminal = fixture.lott(&["fake"]);
    fixture.wait_for_lines("start.jsonl", 1);

    assert_eq!(
        fixture.records("start.jsonl")[0].args,
        ["--flag", "two words"]
    );
    assert_eq!(quit(&mut terminal), 0);
}

// Scenario: agent-catalog > Named agent > Command with a space
fn command_with_a_space_is_not_split_and_fails_to_start() {
    let fixture = Fixture::new(Script::new().then(record("start.jsonl")));
    fixture.write_config(
        r#"
[agents.fake]
command = "fake-agent --flag"
"#,
    );

    let mut terminal = fixture.lott(&["fake"]);
    wait_for_text(&terminal, "Agent failed to start");

    let screen = terminal.screen().contents();
    assert!(
        screen.contains("Looked for fake-agent --flag in PATH"),
        "{screen}"
    );
    assert!(fixture.records("start.jsonl").is_empty());
    assert_eq!(quit(&mut terminal), 0);
}

fn command_does_not_expand_tilde_or_variables() {
    let fixture = Fixture::new(Script::new().then(record("start.jsonl")));
    fixture.write_config(
        r#"
[agents.tilde]
command = "~/bin/fake-agent"

[agents.dollar]
command = "$HOME/bin/fake-agent"
"#,
    );

    let mut terminal = fixture.lott(&["tilde"]);
    wait_for_text(&terminal, "Agent failed to start");
    wait_for_text(&terminal, "Looked for ~/bin/fake-agent");
    assert!(fixture.records("start.jsonl").is_empty());
    assert_eq!(quit(&mut terminal), 0);

    let mut terminal = fixture.lott(&["dollar"]);
    wait_for_text(&terminal, "Agent failed to start");
    wait_for_text(&terminal, "Looked for $HOME/bin/fake-agent");
    assert!(fixture.records("start.jsonl").is_empty());
    assert_eq!(quit(&mut terminal), 0);
}

// Scenario: agent-catalog > Environment of a named agent > Entry replaces a variable
fn named_agent_env_replaces_parent_variable_and_keeps_others(version: Version) {
    let fixture = Fixture::in_version(version, Script::new().then(record("start.jsonl")));
    fixture.write_config(
        r#"
[agents.fake]
command = "fake-agent"
env = { FAKE_MODE = "b" }
"#,
    );

    let mut command = fixture.command(&["fake"]);
    command.env("FAKE_MODE", "a");
    let mut terminal = Terminal::start(command);
    terminal.wait_for_first_screen();
    fixture.wait_for_lines("start.jsonl", 1);

    let env = &fixture.records("start.jsonl")[0].env;
    assert!(env.contains(&("FAKE_MODE".into(), "b".into())), "{env:?}");
    assert!(
        env.contains(&(
            "HOME".into(),
            fixture.dir.path().to_string_lossy().into_owned()
        )),
        "{env:?}"
    );
    assert_eq!(quit(&mut terminal), 0);
}

// Scenario: agent-catalog > Faults of a named agent > Entry without a command
fn entry_without_a_command_shows_note_and_other_named_agent_starts(version: Version) {
    let fixture = Fixture::in_version(version, Script::new().then(record("start.jsonl")));
    fixture.write_config(
        r#"
[registry]
enabled = false

[agents.broken]
args = ["x"]

[agents.fake]
command = "fake-agent"
"#,
    );

    let mut terminal = fixture.lott(&["fake"]);
    fixture.wait_for_lines("start.jsonl", 1);
    wait_for_text(&terminal, "agents.broken: no command");
    assert_eq!(quit(&mut terminal), 0);

    // `broken` is not known as an agent.
    let mut unknown = fixture.lott_raw(&["broken"]);
    let status = unknown.wait_for_exit();
    assert_eq!(status.exit_code(), 2);
    unknown.wait_until("unknown agent broken", |t| {
        t.output().contains("lott: unknown agent broken")
    });
}

// Scenario: command-line > Unknown agent name > Name that nobody has
// A table with only providers is not a configured agent.
fn a_table_with_only_providers_is_not_listed_as_a_configured_agent(version: Version) {
    let fixture = Fixture::in_version(version, Script::new());
    fixture.write_config(
        r#"
[registry]
enabled = false

[agents.claude.providers.main]
api_type = "anthropic"
base_url = "https://llm.example"

[agents.fake]
command = "fake-agent"
"#,
    );

    let mut unknown = fixture.lott_raw(&["claude"]);
    let status = unknown.wait_for_exit();
    assert_eq!(status.exit_code(), 2);
    unknown.wait_until("the configured agents", |t| {
        let output = t.output();
        output.contains("lott: unknown agent claude") && output.contains("configured agents: fake")
    });
    assert!(!unknown.output().contains("configured agents: claude"));
}

// Scenario: agent-catalog > Faults of a named agent > Name that is not valid
fn invalid_agent_name_shows_note_and_is_absent_from_picker() {
    let fixture = Fixture::new(Script::new());
    fixture.write_config(
        r#"
[registry]
enabled = false

[agents.My_Agent]
command = "fake-agent"
"#,
    );

    let mut terminal = fixture.lott_raw(&[]);
    wait_for_text(&terminal, "agents.My_Agent: name is not valid");
    let screen = terminal.screen().contents();
    assert!(
        screen.contains("No agents. Add [agents.<name>] to the configuration."),
        "{screen}"
    );
    // No agent row for `My_Agent` (it only appears in the warning line).
    assert!(
        !screen
            .lines()
            .any(|line| line.contains("My_Agent") && line.contains("ready")),
        "{screen}"
    );
    terminal.press(b"\x1b");
    assert_eq!(terminal.wait_for_exit().exit_code(), 0);
}

// Scenario: agent-catalog > Agent picker > No agent at all
fn no_agent_at_all_shows_guidance_and_escape_quits_with_status_0() {
    let fixture = Fixture::new(Script::new().then(record("start.jsonl")));
    fixture.write_config("[registry]\nenabled = false\n");

    let mut terminal = fixture.lott_raw(&[]);
    wait_for_text(
        &terminal,
        "No agents. Add [agents.<name>] to the configuration.",
    );

    terminal.press(b"\x1b");
    assert_eq!(terminal.wait_for_exit().exit_code(), 0);
    assert!(fixture.records("start.jsonl").is_empty());
}

// Scenario: agent-catalog > Use of the agent picker > Start a named agent
fn enter_on_named_agent_in_picker_starts_it_without_consent(version: Version) {
    let fixture = Fixture::in_version(
        version,
        Script::new()
            .then(record("start.jsonl"))
            .handshake(initialize_result(Some("fake"), Some("Fake Agent"))),
    );
    fixture.write_config(
        r#"
[registry]
enabled = false

[agents.fake]
command = "fake-agent"
args = ["--picked"]
"#,
    );

    let mut terminal = fixture.lott_raw(&[]);
    wait_for_text(&terminal, "fake-agent");
    // No agent process runs before Enter.
    assert!(fixture.records("start.jsonl").is_empty());

    terminal.press(b"\r");
    fixture.wait_for_lines("start.jsonl", 1);
    wait_for_text(&terminal, "Fake Agent");

    assert_eq!(fixture.records("start.jsonl")[0].args, ["--picked"]);
    assert!(!terminal.screen().contents().contains("Start fake?"));

    // Restarting after selecting from the picker starts the same named agent again.
    terminal.press(b"/restart\r");
    fixture.wait_for_lines("start.jsonl", 2);
    assert_eq!(fixture.records("start.jsonl")[1].args, ["--picked"]);
    assert_eq!(quit(&mut terminal), 0);
}

// Scenario: agent-catalog > Use of the agent picker > Leave the picker
fn escape_leaves_the_agent_picker_with_status_0_and_starts_no_agent() {
    let fixture = Fixture::new(Script::new().then(record("start.jsonl")));
    fixture.write_config(
        r#"
[registry]
enabled = false

[agents.fake]
command = "fake-agent"
"#,
    );

    let mut terminal = fixture.lott_raw(&[]);
    wait_for_text(&terminal, "fake-agent");

    terminal.press(b"\x1b");
    assert_eq!(terminal.wait_for_exit().exit_code(), 0);
    thread::sleep(Duration::from_millis(200));
    assert!(fixture.records("start.jsonl").is_empty());
}

// Scenario: agent-catalog > Failure hints > Named agent without its program
fn named_agent_without_program_shows_looked_for_hint() {
    let fixture = Fixture::new(Script::new());
    fixture.write_config(
        r#"
[agents.fake]
command = "no-such-program"

[agents.abs]
command = "/no/such/program"
"#,
    );

    let mut terminal = fixture.lott(&["fake"]);
    wait_for_text(&terminal, "Agent failed to start");
    wait_for_text(&terminal, "Looked for no-such-program in PATH");
    assert_eq!(quit(&mut terminal), 0);

    // Command with `/` omits ` in PATH`.
    let mut terminal = fixture.lott(&["abs"]);
    wait_for_text(&terminal, "Agent failed to start");
    wait_for_text(&terminal, "Looked for /no/such/program");
    let screen = terminal.screen().contents();
    assert!(
        !screen.contains("Looked for /no/such/program in PATH"),
        "{screen}"
    );
    assert_eq!(quit(&mut terminal), 0);
}

/// A listener that counts the connections. A registry address that points to
/// it shows each request of `lott`, with no real network.
struct Trap {
    count: Arc<AtomicUsize>,
    port: u16,
}

impl Trap {
    fn new() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("a local port");
        let port = listener.local_addr().unwrap().port();
        let count = Arc::new(AtomicUsize::new(0));
        let seen = Arc::clone(&count);
        thread::spawn(move || {
            for _ in listener.incoming() {
                seen.fetch_add(1, Ordering::SeqCst);
            }
        });
        Trap { count, port }
    }

    fn config(&self) -> String {
        format!(
            "[registry]\nurl = \"https://127.0.0.1:{0}/registry.json\"\nquarantine_url = \"https://127.0.0.1:{0}/quarantine.json\"\n",
            self.port
        )
    }

    fn requests(&self) -> usize {
        thread::sleep(Duration::from_millis(200));
        self.count.load(Ordering::SeqCst)
    }
}

fn now_seconds() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs()
}

impl Fixture {
    /// Write a fresh cache of the index and of the quarantine list.
    fn write_registry_cache(&self, agents: &str, quarantine: &str) {
        let dir = self.path(".cache/lott");
        fs::create_dir_all(&dir).unwrap();
        let time = now_seconds();
        fs::write(
            dir.join("registry.json"),
            format!(r#"{{"etag":null,"time":{time},"body":{{"agents":[{agents}]}}}}"#),
        )
        .unwrap();
        fs::write(
            dir.join("quarantine.json"),
            format!(r#"{{"etag":null,"time":{time},"body":{quarantine}}}"#),
        )
        .unwrap();
    }

    fn write_consent(&self, id: &str, version: &str, kind: &str) {
        let dir = self.path(".local/state/lott");
        fs::create_dir_all(&dir).unwrap();
        fs::write(
            dir.join("consent.json"),
            format!(r#"{{"approvals":[{{"id":"{id}","version":"{version}","kind":"{kind}"}}]}}"#),
        )
        .unwrap();
    }
}

const NPX_AMP: &str = r#"{"id":"amp-acp","name":"Amp","version":"0.13.0","description":"ACP wrapper","distribution":{"npx":{"package":"amp-acp@0.13.0"}}}"#;

fn npx_in_path(fixture: &Fixture) {
    let npx = fixture.path("bin/npx");
    std::os::unix::fs::symlink(fixture.path("bin/fake-agent"), npx).unwrap();
}

// Scenario: agent-catalog > Time of the index request > Program after the separator
fn program_after_the_separator_sends_no_registry_request(version: Version) {
    let fixture = Fixture::in_version(version, Script::new().then(record("start.jsonl")));
    let trap = Trap::new();
    fixture.write_config(&trap.config());
    let mut terminal = fixture.lott(&["--", "fake-agent"]);
    fixture.wait_for_lines("start.jsonl", 1);
    assert_eq!(trap.requests(), 0);
    quit(&mut terminal);
}

// Scenario: agent-catalog > Registry switch > Registry off
fn registry_off_lists_only_named_agents_and_sends_no_request() {
    let fixture = Fixture::new(Script::new().then(record("start.jsonl")));
    let trap = Trap::new();
    fixture.write_config(&format!(
        "[agents.fake]\ncommand = \"fake-agent\"\n{}",
        trap.config()
            .replace("[registry]\n", "[registry]\nenabled = false\n")
    ));
    let mut terminal = fixture.lott_raw(&[]);
    wait_for_text(&terminal, "fake");
    let screen = terminal.screen().contents();
    assert!(!screen.contains("Loading the registry"), "{screen}");
    assert_eq!(trap.requests(), 0);
    terminal.press(b"\x1b");
    assert_eq!(terminal.wait_for_exit().exit_code(), 0);
}

// Scenario: agent-catalog > Resolution order > Configured name hides a registry ID
fn configured_name_hides_a_registry_id(version: Version) {
    let fixture = Fixture::in_version(
        version,
        Script::new()
            .then(record("start.jsonl"))
            .handshake(initialize_result(Some("fake"), Some("Fake Agent"))),
    );
    let trap = Trap::new();
    fixture.write_config(&format!(
        "[agents.amp-acp]\ncommand = \"fake-agent\"\n{}",
        trap.config()
    ));
    fixture.write_registry_cache(NPX_AMP, "{}");
    let mut terminal = fixture.lott(&["amp-acp"]);
    fixture.wait_for_lines("start.jsonl", 1);
    assert!(!terminal.screen().contents().contains("Start Amp?"));
    quit(&mut terminal);
}

// Scenario: agent-catalog > Resolution order > Name only in the registry
// Scenario: agent-catalog > Back from a consent or a download > Back with a named agent
// Scenario: agent-catalog > Consent dialog > First start asks
fn name_only_in_the_registry_shows_the_consent_and_esc_quits_with_status_0() {
    let fixture = Fixture::new(Script::new().then(record("start.jsonl")));
    npx_in_path(&fixture);
    fixture.write_config(&Trap::new().config());
    fixture.write_registry_cache(NPX_AMP, "{}");
    let mut terminal = fixture.lott_raw(&["amp-acp"]);
    wait_for_text(&terminal, "Start Amp?");
    wait_for_text(&terminal, "Command: npx --yes amp-acp@0.13.0");
    thread::sleep(Duration::from_millis(300));
    assert!(fixture.records("start.jsonl").is_empty());
    terminal.press(b"\x1b");
    assert_eq!(terminal.wait_for_exit().exit_code(), 0);
    assert!(fixture.records("start.jsonl").is_empty());
}

// Scenario: agent-catalog > Quarantined agent > Quarantined agent on the command line
fn quarantined_agent_on_the_command_line_exits_with_status_2() {
    let fixture = Fixture::new(Script::new().then(record("start.jsonl")));
    npx_in_path(&fixture);
    fixture.write_config(&Trap::new().config());
    fixture.write_registry_cache(NPX_AMP, r#"{"amp-acp":"Broken wheel"}"#);
    let mut terminal = fixture.lott_raw(&["amp-acp"]);
    assert_eq!(terminal.wait_for_exit().exit_code(), 2);
    terminal.wait_until("the report arrives", |t| {
        t.output().contains("is quarantined")
    });
    let output = terminal.output();
    assert!(
        output.contains("lott: agent amp-acp is quarantined: Broken wheel"),
        "{output:?}"
    );
    assert!(!output.contains(common::ENTER_ALTERNATE_SCREEN));
    assert!(fixture.records("start.jsonl").is_empty());
}

// Scenario: agent-catalog > Quarantined agent > Named agent with a quarantined name
fn named_agent_with_a_quarantined_name_starts(version: Version) {
    let fixture = Fixture::in_version(
        version,
        Script::new()
            .then(record("start.jsonl"))
            .handshake(initialize_result(Some("fake"), Some("Fake Agent"))),
    );
    fixture.write_config(&format!(
        "[agents.amp-acp]\ncommand = \"fake-agent\"\n{}",
        Trap::new().config()
    ));
    fixture.write_registry_cache(NPX_AMP, r#"{"amp-acp":"Broken wheel"}"#);
    let mut terminal = fixture.lott(&["amp-acp"]);
    fixture.wait_for_lines("start.jsonl", 1);
    quit(&mut terminal);
}

/// The index entry of `amp-acp` at `version`, with a `binary` target for each
/// platform key.
fn binary_amp(version: &str) -> String {
    let target = r#"{"archive":"https://example.com/amp.tar.gz","cmd":"./amp-acp"}"#;
    let targets: Vec<String> = [
        "darwin-aarch64",
        "darwin-x86_64",
        "linux-aarch64",
        "linux-x86_64",
        "linux-aarch64-musl",
        "linux-x86_64-musl",
    ]
    .iter()
    .map(|key| format!(r#""{key}":{target}"#))
    .collect();
    format!(
        r#"{{"id":"amp-acp","name":"Amp","version":"{version}","distribution":{{"binary":{{{}}}}}}}"#,
        targets.join(",")
    )
}

// Scenario: agent-catalog > Update choice dialog > Older version on disk
// Scenario: agent-catalog > Update choice dialog > Dialog shows at each start
// Scenario: agent-catalog > Keep the installed version > Keep with an approval
// Scenario: agent-catalog > Keep the installed version > Kept version stays after the handshake
fn kept_version_starts_without_the_network_and_the_choice_shows_again(version: Version) {
    let fixture = Fixture::in_version(
        version,
        Script::new()
            .then(record("start.jsonl"))
            .handshake(initialize_result(Some("fake"), Some("Fake Agent"))),
    );
    let trap = Trap::new();
    fixture.write_config(&trap.config());
    fixture.write_registry_cache(&binary_amp("0.13.0"), "{}");
    fixture.write_consent("amp-acp", "0.12.0", "binary");
    let dir = fixture.path(".cache/lott/agents/amp-acp/0.12.0");
    fs::create_dir_all(&dir).unwrap();
    std::os::unix::fs::symlink(fixture.path("bin/fake-agent"), dir.join("amp-acp")).unwrap();

    let mut terminal = fixture.lott_raw(&["amp-acp"]);
    wait_for_text(&terminal, "Keep 0.12.0");
    assert!(!terminal.screen().contents().contains("Start Amp?"));
    // The dialog drops `Enter` during its key guard of 400 ms.
    thread::sleep(Duration::from_millis(500));
    terminal.press(b"\x1b[B");
    terminal.press(b"\r");
    fixture.wait_for_lines("start.jsonl", 1);
    wait_for_text(&terminal, "Fake Agent");
    assert_eq!(trap.requests(), 0);
    quit(&mut terminal);
    assert!(dir.exists());

    // No choice is stored: the next start asks again.
    let mut terminal = fixture.lott_raw(&["amp-acp"]);
    wait_for_text(&terminal, "Update to 0.13.0");
    terminal.press(b"\x1b");
    assert_eq!(terminal.wait_for_exit().exit_code(), 0);
    assert_eq!(fixture.records("start.jsonl").len(), 1);
    assert!(dir.exists());
}

// Scenario: agent-catalog > Installed version > Start without the network
fn installed_agent_starts_without_the_network(version: Version) {
    let fixture = Fixture::in_version(
        version,
        Script::new()
            .then(record("start.jsonl"))
            .handshake(initialize_result(Some("fake"), Some("Fake Agent"))),
    );
    let trap = Trap::new();
    fixture.write_config(&trap.config());
    let target = r#"{"archive":"https://example.com/amp.tar.gz","cmd":"./amp-acp"}"#;
    let targets: Vec<String> = [
        "darwin-aarch64",
        "darwin-x86_64",
        "linux-aarch64",
        "linux-x86_64",
        "linux-aarch64-musl",
        "linux-x86_64-musl",
    ]
    .iter()
    .map(|key| format!(r#""{key}":{target}"#))
    .collect();
    fixture.write_registry_cache(
        &format!(
            r#"{{"id":"amp-acp","name":"Amp","version":"0.13.0","distribution":{{"binary":{{{}}}}}}}"#,
            targets.join(",")
        ),
        "{}",
    );
    fixture.write_consent("amp-acp", "0.13.0", "binary");
    let dir = fixture.path(".cache/lott/agents/amp-acp/0.13.0");
    fs::create_dir_all(&dir).unwrap();
    std::os::unix::fs::symlink(fixture.path("bin/fake-agent"), dir.join("amp-acp")).unwrap();
    let mut terminal = fixture.lott(&["amp-acp"]);
    fixture.wait_for_lines("start.jsonl", 1);
    assert!(!terminal.screen().contents().contains("Start Amp?"));
    assert_eq!(trap.requests(), 0);
    quit(&mut terminal);
}

// Scenario: agent-catalog > Failure hints > Registry agent without npx
fn package_agent_without_npx_shows_the_reason_and_the_hint() {
    let fixture = Fixture::new(Script::new().then(record("start.jsonl")));
    fixture.write_config(&Trap::new().config());
    fixture.write_registry_cache(
        r#"{"id":"auggie","name":"Auggie CLI","version":"0.37.0","distribution":{"npx":{"package":"auggie@0.37.0"}}}"#,
        "{}",
    );
    let mut command = fixture.command(&["auggie"]);
    command.env("PATH", fixture.path("bin"));
    let mut terminal = Terminal::start(command);
    wait_for_text(&terminal, "Agent failed to start");
    wait_for_text(&terminal, "Not available here: needs npx");
    wait_for_text(&terminal, "Install Node.js");
    assert!(terminal.is_running());
    assert!(fixture.records("start.jsonl").is_empty());
    quit(&mut terminal);
}

// Scenario: agent-catalog > Registry text is agent text > Escape sequence in a description
fn registry_description_cannot_send_an_escape_sequence() {
    let fixture = Fixture::new(Script::new().then(record("start.jsonl")));
    fixture.write_config(&Trap::new().config());
    fixture.write_registry_cache(
        r#"{"id":"amp-acp","name":"Amp","version":"0.13.0","description":"x\u001b]0;PWNED\u0007y","distribution":{"npx":{"package":"amp-acp@0.13.0"}}}"#,
        "{}",
    );
    let mut terminal = fixture.lott_raw(&[]);
    wait_for_text(&terminal, "Amp");
    wait_for_text(&terminal, "PWNED");
    assert!(!terminal.output().contains("\x1b]0;PWNED"));
    terminal.press(b"\x1b");
    assert_eq!(terminal.wait_for_exit().exit_code(), 0);
}
