//! The `acp-v2` capability on the `lott` binary: the protocol setting selects
//! the version of the `initialize` request.
//!
//! This test binary is also the fake agent. When the script variable is set,
//! `main` runs the script of the fake agent in place of the tests.

// Other test files use the parts of the module that this file does not use.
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
use lott_fake_agent::{SCRIPT_VARIABLE, Script, Step, initialize_result_v2};
use portable_pty::CommandBuilder;
use serde_json::{Value, json};

fn main() -> ExitCode {
    if std::env::var_os(SCRIPT_VARIABLE).is_some() {
        return lott_fake_agent::run_from_env();
    }
    let tests: &[(&str, fn())] = &[
        (
            "no_setting_asks_for_version_1",
            no_setting_asks_for_version_1,
        ),
        (
            "the_setting_of_the_agent_wins_over_the_global_setting",
            the_setting_of_the_agent_wins_over_the_global_setting,
        ),
        (
            "the_option_wins_over_the_setting_of_the_agent",
            the_option_wins_over_the_setting_of_the_agent,
        ),
        (
            "an_agent_without_sessions_gets_no_session_request",
            an_agent_without_sessions_gets_no_session_request,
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

/// An isolated test directory with `bin/fake-agent`, a config home and the
/// script of the fake agent.
struct Fixture {
    dir: tempfile::TempDir,
}

impl Fixture {
    fn new(script: &Script) -> Self {
        let dir = tempfile::tempdir().expect("a temporary directory");
        fs::create_dir(dir.path().join("bin")).unwrap();
        let test = std::env::current_exe().expect("the test has a path");
        std::os::unix::fs::symlink(test, dir.path().join("bin/fake-agent")).unwrap();
        // The saved files are in the test directory.
        let script = Script(
            script
                .0
                .iter()
                .cloned()
                .map(|step| match step {
                    Step::Read { save } => Step::Read {
                        save: save.map(|path| dir.path().join(path)),
                    },
                    Step::ReadAll { save } => Step::ReadAll {
                        save: save.map(|path| dir.path().join(path)),
                    },
                    other => other,
                })
                .collect(),
        );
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

    fn lott(&self, args: &[&str]) -> Terminal {
        let mut command = CommandBuilder::new(env!("CARGO_BIN_EXE_lott"));
        command.args(args.iter().map(OsStr::new));
        command.cwd(self.dir.path());
        command.env(SCRIPT_VARIABLE, self.path("script.json"));
        let mut paths = vec![self.path("bin")];
        paths.extend(std::env::split_paths(
            &std::env::var_os("PATH").unwrap_or_default(),
        ));
        command.env("PATH", std::env::join_paths(paths).unwrap());
        command.env("XDG_CONFIG_HOME", self.path("config"));
        command.env_remove("LOTT_CONFIG");
        let terminal = Terminal::start(command);
        terminal.wait_for_first_screen();
        terminal
    }

    /// The first message in the file `name`, after it has one.
    fn first_message(&self, name: &str) -> Value {
        let path = self.path(name);
        let start = Instant::now();
        loop {
            if let Some(line) = lines(&path).first() {
                return serde_json::from_str(line).expect("a message is JSON");
            }
            assert!(start.elapsed() < Duration::from_secs(10), "timeout: {name}");
            thread::sleep(Duration::from_millis(10));
        }
    }
}

fn lines(path: &Path) -> Vec<String> {
    fs::read_to_string(path)
        .map(|text| text.lines().map(str::to_owned).collect())
        .unwrap_or_default()
}

/// The script of an agent that saves the `initialize` request.
fn saves_initialize() -> Script {
    Script::new().then(Step::Read {
        save: Some("initialize.jsonl".into()),
    })
}

fn quit(mut terminal: Terminal) {
    terminal.press(QUIT);
    terminal.wait_for_exit();
}

// Scenario: acp-v2 > Protocol selection > Default
fn no_setting_asks_for_version_1() {
    let fixture = Fixture::new(&saves_initialize());
    let terminal = fixture.lott(&["--", "fake-agent"]);
    let initialize = fixture.first_message("initialize.jsonl");
    assert_eq!(initialize["method"], "initialize");
    assert_eq!(initialize["params"]["protocolVersion"], 1);
    quit(terminal);
}

// Scenario: acp-v2 > Protocol selection > Setting of one agent
fn the_setting_of_the_agent_wins_over_the_global_setting() {
    let fixture = Fixture::new(&saves_initialize());
    fixture.write_config("protocol = 1\n[agents.claude]\ncommand = \"fake-agent\"\nprotocol = 2\n");
    let terminal = fixture.lott(&["claude"]);
    let initialize = fixture.first_message("initialize.jsonl");
    assert_eq!(initialize["params"]["protocolVersion"], 2);
    quit(terminal);
}

// Scenario: acp-v2 > Protocol selection > Option on the command line
fn the_option_wins_over_the_setting_of_the_agent() {
    let fixture = Fixture::new(&saves_initialize());
    fixture.write_config("[agents.claude]\ncommand = \"fake-agent\"\nprotocol = 2\n");
    let terminal = fixture.lott(&["--protocol", "1", "claude"]);
    let initialize = fixture.first_message("initialize.jsonl");
    assert_eq!(initialize["params"]["protocolVersion"], 1);
    quit(terminal);
}

// Scenario: acp-v2 > Agent without sessions > Result without the session capability
fn an_agent_without_sessions_gets_no_session_request() {
    let script = Script::new()
        .handshake(initialize_result_v2(json!({})))
        .then(Step::ReadAll {
            save: Some("later.jsonl".into()),
        });
    let fixture = Fixture::new(&script);
    fixture.write_config("protocol = 2\n");
    let terminal = fixture.lott(&["--", "fake-agent"]);
    terminal.wait_until(
        "the start view tells that the agent offers no sessions",
        |t| {
            t.screen()
                .contents()
                .contains("The agent offers no sessions")
        },
    );
    // `lott` keeps running until the user quits.
    thread::sleep(Duration::from_millis(200));
    quit(terminal);
    let later = lines(&fixture.path("later.jsonl"));
    assert!(
        later.iter().all(|line| !line.contains("\"session/")),
        "no session method: {later:?}"
    );
}
