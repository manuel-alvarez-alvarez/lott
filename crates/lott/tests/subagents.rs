//! The `subagents` capability, proved on the `lott` binary in a
//! pseudo-terminal, with the fake agent.
//!
//! This test binary is also the fake agent. When the script variable is set,
//! `main` runs the script of the fake agent in place of the tests.

// Other test files use the parts of the module that this file does not use.
#[allow(dead_code)]
mod common;

use std::ffi::OsStr;
use std::path::PathBuf;
use std::process::ExitCode;

use common::{QUIT, Terminal, Version, VersionTest, in_both_versions};
use libtest_mimic::Arguments;
use lott_fake_agent::{SCRIPT_VARIABLE, Script, initialize_result};
use portable_pty::CommandBuilder;
use serde_json::{Value, json};

fn main() -> ExitCode {
    if std::env::var_os(SCRIPT_VARIABLE).is_some() {
        return lott_fake_agent::run_from_env();
    }
    let tests: &[VersionTest] = &[
        (
            "an_announced_child_shows_its_item_and_the_subagents_row",
            an_announced_child_shows_its_item_and_the_subagents_row,
        ),
        (
            "ctrl_x_in_the_list_sends_cancel_for_the_child_only",
            ctrl_x_in_the_list_sends_cancel_for_the_child_only,
        ),
        (
            "the_child_view_opens_from_the_list_and_escape_goes_back",
            the_child_view_opens_from_the_list_and_escape_goes_back,
        ),
        (
            "a_session_message_shows_in_the_timeline_of_the_child",
            a_session_message_shows_in_the_timeline_of_the_child,
        ),
        (
            "the_agent_exit_makes_the_child_unknown",
            the_agent_exit_makes_the_child_unknown,
        ),
    ];
    libtest_mimic::run(&Arguments::from_args(), in_both_versions(tests)).exit_code()
}

/// A directory for one test, with the link `bin/fake-agent` and the script.
struct Fixture {
    dir: tempfile::TempDir,
    version: Version,
}

impl Fixture {
    fn new(version: Version, script: Script) -> Self {
        let dir = tempfile::tempdir().expect("a temporary directory");
        std::fs::create_dir(dir.path().join("bin")).unwrap();
        let test = std::env::current_exe().expect("the test has a path");
        std::os::unix::fs::symlink(test, dir.path().join("bin/fake-agent")).unwrap();
        script.write_to(&dir.path().join("script.json"));
        Fixture { dir, version }
    }

    fn path(&self, name: &str) -> PathBuf {
        self.dir.path().join(name)
    }

    /// Start `lott -- <dir>/bin/fake-agent` in the directory of the fixture,
    /// and wait until the session is ready.
    fn lott(&self) -> Terminal {
        let agent = self.path("bin/fake-agent");
        let args: [&OsStr; 2] = ["--".as_ref(), agent.as_os_str()];
        let mut command = CommandBuilder::new(env!("CARGO_BIN_EXE_lott"));
        self.version.select(&mut command);
        command.args(args);
        command.cwd(self.dir.path());
        command.env(SCRIPT_VARIABLE, self.path("script.json"));
        let terminal = Terminal::start(command);
        terminal.wait_until("the session is ready", |terminal| {
            let screen = terminal.screen().contents();
            screen.contains("Fake Agent") && !screen.contains("Starting session")
        });
        terminal
    }
}

fn wait_for_text(terminal: &Terminal, text: &str) {
    terminal.wait_until(&format!("the screen shows {text:?}"), |terminal| {
        terminal.screen().contents().contains(text)
    });
}

fn wait_for_absence(terminal: &Terminal, text: &str) {
    terminal.wait_until(&format!("the screen shows no {text:?}"), |terminal| {
        !terminal.screen().contents().contains(text)
    });
}

fn quit(terminal: &mut Terminal) {
    terminal.press(QUIT);
    terminal.wait_for_exit();
}

fn agent() -> Value {
    initialize_result(Some("fake"), Some("Fake Agent"))
}

fn explore() -> Value {
    json!({
        "title": "Explore",
        "description": "Reads the parser",
        "state": { "state": "running" },
        "capabilities": { "cancel": {} },
    })
}

/// A script that announces the running child `c1` on `s1`.
fn announced() -> Script {
    Script::new()
        .handshake(agent())
        .new_session("s1", None)
        .subagent_update("s1", "c1", explore())
}

// Scenario: subagents > Subagent item > Item of a running child
// Scenario: subagents > Subagents row > Children that work and wait
fn an_announced_child_shows_its_item_and_the_subagents_row(version: Version) {
    let fixture = Fixture::new(version, announced().wait_for("gate"));
    let mut terminal = fixture.lott();

    wait_for_text(&terminal, "◈  Explore · Reads the parser");
    wait_for_text(&terminal, "Subagents: 1 working");

    std::fs::write(fixture.path("gate"), "").unwrap();
    quit(&mut terminal);
}

// Scenario: subagents > Stop a child session > Stop a child from the list
// Scenario: subagents > Child session that stops > Wait for the agent
fn ctrl_x_in_the_list_sends_cancel_for_the_child_only(version: Version) {
    let cancel = {
        let dir = std::env::temp_dir();
        // The two versions run at the same time, so each has its own file.
        dir.join(format!("lott-subagents-{}-{version:?}", std::process::id()))
    };
    let _ = std::fs::remove_file(&cancel);
    let fixture = Fixture::new(version, announced().read_to(&cancel).wait_for("gate"));
    let mut terminal = fixture.lott();
    wait_for_text(&terminal, "Subagents: 1 working");

    terminal.press(b"/subagents\r");
    wait_for_text(&terminal, "Explore  Reads the parser");
    terminal.press(b"\x18");

    wait_for_text(&terminal, "stopping");
    terminal.wait_until("the agent read the cancel", |_| cancel.exists());
    let sent = std::fs::read_to_string(&cancel).unwrap();
    assert!(sent.contains("session/cancel"), "{sent}");
    assert!(sent.contains("\"c1\""), "{sent}");
    assert!(!sent.contains("\"s1\""), "{sent}");
    let _ = std::fs::remove_file(&cancel);

    // Close the list, so that the quit keys reach the application.
    terminal.press(b"\x1b");
    wait_for_text(&terminal, "Subagents: 1 working");
    std::fs::write(fixture.path("gate"), "").unwrap();
    quit(&mut terminal);
}

// Scenario: subagents > Open a child view > Open from the list
// Scenario: subagents > Leave a child view > Back to the parent
fn the_child_view_opens_from_the_list_and_escape_goes_back(version: Version) {
    let fixture = Fixture::new(
        version,
        announced()
            .agent_message("c1", "Found 3 files")
            .agent_message("s1", "Parent says hi")
            .wait_for("gate"),
    );
    let mut terminal = fixture.lott();
    wait_for_text(&terminal, "Parent says hi");

    terminal.press(b"/subagents\r");
    wait_for_text(&terminal, "Explore  Reads the parser");
    terminal.press(b"\r");

    wait_for_text(&terminal, "Subagent Explore · read only");
    wait_for_text(&terminal, "Found 3 files");
    wait_for_absence(&terminal, "Parent says hi");

    terminal.press(b"\x1b");

    wait_for_text(&terminal, "Parent says hi");
    wait_for_absence(&terminal, "read only");

    std::fs::write(fixture.path("gate"), "").unwrap();
    quit(&mut terminal);
}

// Scenario: subagents > Session messages > Message to a child
// Scenario: subagents > Label of a session message > Label table
fn a_session_message_shows_in_the_timeline_of_the_child(version: Version) {
    let fixture = Fixture::new(
        version,
        announced()
            .session_message(
                "c1",
                "m1",
                json!({
                    "senderSessionId": "s1",
                    "content": [{ "type": "text", "text": "Find the parser" }],
                }),
            )
            .wait_for("gate"),
    );
    let mut terminal = fixture.lott();
    wait_for_text(&terminal, "Subagents: 1 working");

    terminal.press(b"/subagents\r");
    wait_for_text(&terminal, "Explore  Reads the parser");
    terminal.press(b"\r");

    wait_for_text(&terminal, "Find the parser");
    wait_for_text(&terminal, "From ");

    std::fs::write(fixture.path("gate"), "").unwrap();
    quit(&mut terminal);
}

// Scenario: subagents > End of a child session with its parent > Agent exits
fn the_agent_exit_makes_the_child_unknown(version: Version) {
    let fixture = Fixture::new(
        version,
        announced()
            .wait_for("gate")
            .then(lott_fake_agent::Step::Exit { status: 1 }),
    );
    let mut terminal = fixture.lott();
    // The row of the Subagent item has its state mark at the right edge.
    let item_ends_with = |mark: &'static str| {
        move |terminal: &Terminal| {
            terminal
                .screen()
                .contents()
                .lines()
                .any(|row| row.contains("◈  Explore") && row.trim_end().ends_with(mark))
        }
    };
    terminal.wait_until(
        "the item of the running child ends with ●",
        item_ends_with("●"),
    );

    std::fs::write(fixture.path("gate"), "").unwrap();

    terminal.wait_until("the item of the child ends with ?", item_ends_with("?"));
    quit(&mut terminal);
}
