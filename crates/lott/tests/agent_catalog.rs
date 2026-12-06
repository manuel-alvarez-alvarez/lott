//! The `agent-catalog` capability, proved on the `lott` binary in a
//! pseudo-terminal with the fake agent.
//!
//! This test binary is also the fake agent. When the script variable is set,
//! `main` runs the script of the fake agent in place of the tests.

#[allow(dead_code)]
mod common;

use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::thread;
use std::time::{Duration, Instant};

use common::{QUIT, Terminal};
use libtest_mimic::{Arguments, Trial};
use lott_fake_agent::{Record, SCRIPT_VARIABLE, Script, Step, initialize_result};
use portable_pty::CommandBuilder;

fn main() -> ExitCode {
    if std::env::var_os(SCRIPT_VARIABLE).is_some() {
        return lott_fake_agent::run_from_env();
    }
    let tests: &[(&str, fn())] = &[
        (
            "named_agent_starts_with_configured_arguments",
            named_agent_starts_with_configured_arguments,
        ),
        (
            "command_with_a_space_is_not_split_and_fails_to_start",
            command_with_a_space_is_not_split_and_fails_to_start,
        ),
        (
            "command_does_not_expand_tilde_or_variables",
            command_does_not_expand_tilde_or_variables,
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
            "invalid_agent_name_shows_note_and_is_absent_from_picker",
            invalid_agent_name_shows_note_and_is_absent_from_picker,
        ),
        (
            "no_agent_at_all_shows_guidance_and_escape_quits_with_status_0",
            no_agent_at_all_shows_guidance_and_escape_quits_with_status_0,
        ),
        (
            "enter_on_named_agent_in_picker_starts_it_without_consent",
            enter_on_named_agent_in_picker_starts_it_without_consent,
        ),
        (
            "escape_leaves_the_agent_picker_with_status_0_and_starts_no_agent",
            escape_leaves_the_agent_picker_with_status_0_and_starts_no_agent,
        ),
        (
            "named_agent_without_program_shows_looked_for_hint",
            named_agent_without_program_shows_looked_for_hint,
        ),
    ];
    let trials = tests
        .iter()
        .map(|&(name, test)| {
            Trial::test(name, move || {
                test();
                Ok(())
            })
        })
        .collect();
    libtest_mimic::run(&Arguments::from_args(), trials).exit_code()
}

struct Fixture {
    dir: tempfile::TempDir,
}

impl Fixture {
    fn new(script: Script) -> Self {
        let dir = tempfile::tempdir().expect("a temporary directory");
        fs::create_dir(dir.path().join("bin")).unwrap();
        let test = std::env::current_exe().expect("the test has a path");
        std::os::unix::fs::symlink(test, dir.path().join("bin/fake-agent")).unwrap();
        script.write_to(&dir.path().join("script.json"));
        Fixture { dir }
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
        let mut command = CommandBuilder::new(env!("CARGO_BIN_EXE_lott"));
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
fn named_agent_starts_with_configured_arguments() {
    let fixture = Fixture::new(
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
fn named_agent_env_replaces_parent_variable_and_keeps_others() {
    let fixture = Fixture::new(Script::new().then(record("start.jsonl")));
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
fn entry_without_a_command_shows_note_and_other_named_agent_starts() {
    let fixture = Fixture::new(Script::new().then(record("start.jsonl")));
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
fn enter_on_named_agent_in_picker_starts_it_without_consent() {
    let fixture = Fixture::new(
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
    wait_for_text(&terminal, "Connected: Fake Agent");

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
