//! The `composer` capability, proved on the `lott` binary in a pseudo-terminal.

// Other test files use the parts of the module that this file does not use.
#[allow(dead_code)]
mod common;

use std::fs;
use std::os::unix::fs::PermissionsExt;

use common::{LEAVE_ALTERNATE_SCREEN, NAME_AND_VERSION, QUIT, Terminal};
use portable_pty::CommandBuilder;

const CTRL_G: &[u8] = b"\x07";

// Scenario: composer > External editor run > Screen during and after the editor
#[test]
fn the_editor_has_the_primary_screen_and_lott_draws_again_after_it() {
    let root = tempfile::tempdir().expect("a temporary directory");
    let editor = root.path().join("editor");
    let started = root.path().join("started");
    let release = root.path().join("release");
    fs::write(
        &editor,
        format!(
            "#!/bin/sh\ntouch '{}'\nwhile [ ! -e '{}' ]; do sleep 0.05; done\n",
            started.display(),
            release.display()
        ),
    )
    .unwrap();
    fs::set_permissions(&editor, fs::Permissions::from_mode(0o755)).unwrap();

    let mut command = CommandBuilder::new(env!("CARGO_BIN_EXE_lott"));
    command.args(["--", "fake-agent"]);
    command.env("VISUAL", &editor);
    command.env("XDG_STATE_HOME", root.path().join("state"));
    let mut terminal = Terminal::start(command);
    terminal.wait_for_first_screen();

    terminal.press(CTRL_G);
    terminal.wait_until("the editor runs", |_| started.exists());
    // While the editor runs, the terminal has the primary screen and the
    // input mode from before the start.
    terminal.wait_until("the primary screen is back", |terminal| {
        terminal.output().contains(LEAVE_ALTERNATE_SCREEN) && !terminal.screen().alternate_screen()
    });
    assert!(!terminal.input_mode_changed());

    fs::write(&release, "").unwrap();
    terminal.wait_until("the full screen is back", |terminal| {
        let screen = terminal.screen();
        screen.alternate_screen() && screen.contents().contains(NAME_AND_VERSION)
    });
    assert!(terminal.input_mode_changed());

    terminal.press(QUIT);
    terminal.wait_for_exit();
}
