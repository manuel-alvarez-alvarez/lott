//! The restore of the terminal after a crash. The test runs itself in a
//! pseudo-terminal. That second process takes the terminal and then panics.

use crate::common::{LEAVE_ALTERNATE_SCREEN, Terminal};
use libtest_mimic::Trial;
use lott_core::State;
use portable_pty::CommandBuilder;

const CRASH: &str = "LOTT_TEST_CRASH";
const MESSAGE: &str = "an internal error for the test";

/// Crash, when the test runs itself to crash.
pub fn helper() {
    if std::env::var_os(CRASH).is_some() {
        crash();
    }
}

/// The trials of this module.
pub fn trials() -> Vec<Trial> {
    vec![test_trial!(
        "a_crash_restores_the_terminal_and_then_shows_the_error",
        || {
            a_crash_restores_the_terminal_and_then_shows_the_error();
            Ok(())
        }
    )]
}

fn crash() {
    let _ = lott_tui::with_terminal(|terminal| -> std::io::Result<()> {
        terminal.draw(|frame| lott_tui::view(&State::default(), frame))?;
        panic!("{MESSAGE}");
    });
}

// Scenario: app-shell > Terminal restore > Restore after a crash
fn a_crash_restores_the_terminal_and_then_shows_the_error() {
    let test = std::env::current_exe().expect("the test has a path");
    let mut command = CommandBuilder::new(test);
    command.env(CRASH, "1");
    let mut terminal = Terminal::start(command);

    let status = terminal.wait_for_exit();

    assert_ne!(status.exit_code(), 0);
    terminal.wait_until("the error message appears", |terminal| {
        terminal.output().contains(MESSAGE)
    });
    terminal.assert_restored();
    let output = terminal.output();
    assert!(output.find(LEAVE_ALTERNATE_SCREEN) < output.find(MESSAGE));
    assert!(terminal.screen().contents().contains(MESSAGE));
}
