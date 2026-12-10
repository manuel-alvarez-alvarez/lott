//! The `composer` capability, proved on the `lott` binary in a pseudo-terminal.
//!
//! This test binary is also the fake agent. When the script variable is set,
//! `main` runs the script of the fake agent in place of the tests.

// Other test files use the parts of the module that this file does not use.

use std::ffi::OsStr;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use crate::common::{
    LEAVE_ALTERNATE_SCREEN, QUIT, Terminal, Version, VersionTest, in_both_versions,
};
use libtest_mimic::Trial;
use lott_fake_agent::{SCRIPT_VARIABLE, Script, Step, initialize_result};

const CTRL_G: &[u8] = b"\x07";

/// The trials of this module.
pub fn trials() -> Vec<Trial> {
    let tests: &[VersionTest] = &[
        (
            "the_editor_has_the_primary_screen_and_lott_draws_again_after_it",
            the_editor_has_the_primary_screen_and_lott_draws_again_after_it,
        ),
        (
            "a_message_of_the_agent_during_the_editor_shows_after_it",
            a_message_of_the_agent_during_the_editor_shows_after_it,
        ),
    ];
    in_both_versions(module_path!(), tests)
}

/// A directory for one test, with the link `bin/fake-agent`, the script of
/// the agent and an editor that waits for the file `release`.
struct Fixture {
    dir: tempfile::TempDir,
    version: Version,
}

impl Fixture {
    fn new(version: Version, script: Script) -> Self {
        let dir = tempfile::tempdir().expect("a temporary directory");
        fs::create_dir(dir.path().join("bin")).unwrap();
        let test = std::env::current_exe().expect("the test has a path");
        std::os::unix::fs::symlink(test, dir.path().join("bin/fake-agent")).unwrap();
        script.write_to(&dir.path().join("script.json"));
        let fixture = Fixture { dir, version };
        let editor = fixture.path("editor");
        fs::write(
            &editor,
            format!(
                "#!/bin/sh\ntouch '{}'\nwhile [ ! -e '{}' ]; do sleep 0.05; done\n",
                fixture.path("started").display(),
                fixture.path("release").display()
            ),
        )
        .unwrap();
        fs::set_permissions(&editor, fs::Permissions::from_mode(0o755)).unwrap();
        fixture
    }

    fn path(&self, name: &str) -> PathBuf {
        self.dir.path().join(name)
    }

    /// Start `lott -- <dir>/bin/fake-agent` with the editor of the fixture.
    fn lott(&self) -> Terminal {
        let agent = self.path("bin/fake-agent");
        let args: [&OsStr; 2] = ["--".as_ref(), agent.as_os_str()];
        let mut command = crate::common::command(env!("CARGO_BIN_EXE_lott"));
        self.version.select(&mut command);
        command.args(args);
        command.cwd(self.dir.path());
        command.env(SCRIPT_VARIABLE, self.path("script.json"));
        command.env("VISUAL", self.path("editor"));
        command.env("XDG_STATE_HOME", self.path("state"));
        let terminal = Terminal::start(command);
        terminal.wait_until("the session is ready", |terminal| {
            terminal.screen().contents().contains("Message fake")
        });
        terminal
    }

    /// Let the editor exit.
    fn release(&self) {
        fs::write(self.path("release"), "").unwrap();
    }
}

fn exists(path: &Path) -> bool {
    path.exists()
}

// Scenario: composer > External editor run > Screen during and after the editor
fn the_editor_has_the_primary_screen_and_lott_draws_again_after_it(version: Version) {
    let fixture = Fixture::new(
        version,
        Script::new()
            .handshake(initialize_result(Some("fake"), None))
            .new_session("s1", None),
    );
    let mut terminal = fixture.lott();

    terminal.press(CTRL_G);
    terminal.wait_until("the editor runs", |_| exists(&fixture.path("started")));
    // While the editor runs, the terminal has the primary screen and the
    // input mode from before the start.
    terminal.wait_until("the primary screen is back", |terminal| {
        terminal.output().contains(LEAVE_ALTERNATE_SCREEN) && !terminal.screen().alternate_screen()
    });
    assert!(!terminal.input_mode_changed());

    fixture.release();
    terminal.wait_until("the full screen is back", |terminal| {
        let screen = terminal.screen();
        screen.alternate_screen() && screen.contents().contains("Message fake")
    });
    assert!(terminal.input_mode_changed());

    terminal.press(QUIT);
    terminal.wait_for_exit();
}

// Scenario: composer > External editor run > Agent works while the editor runs
fn a_message_of_the_agent_during_the_editor_shows_after_it(version: Version) {
    let holder = tempfile::tempdir().unwrap();
    let started = holder.path().join("started");
    let sent = holder.path().join("sent");
    let prompted = holder.path().join("prompted");
    let fixture = Fixture::new(
        version,
        Script::new()
            .handshake(initialize_result(Some("fake"), None))
            .new_session("s1", None)
            .read_prompt(None)
            .then(Step::Touch {
                path: prompted.clone(),
            })
            .then(Step::WaitForFile {
                path: started.clone(),
            })
            .agent_message("s1", "Done")
            .then(Step::Touch { path: sent.clone() }),
    );
    let mut terminal = fixture.lott();
    terminal.press(b"go\r");
    // A prompt that waits for its session stays in the queue while the editor
    // runs, so the editor starts after the agent has the prompt.
    terminal.wait_until("the agent got the prompt", |_| exists(&prompted));

    terminal.press(CTRL_G);
    terminal.wait_until("the editor runs", |_| exists(&fixture.path("started")));
    // The agent writes its message while the editor runs.
    fs::write(&started, "").unwrap();
    terminal.wait_until("the agent sent the message", |_| exists(&sent));
    assert!(exists(&fixture.path("started")) && !exists(&fixture.path("release")));

    fixture.release();
    terminal.wait_until("the transcript shows the message", |terminal| {
        let screen = terminal.screen();
        screen.alternate_screen() && screen.contents().contains("Done")
    });
}
