//! The restore of the terminal after a crash. The test runs itself in a
//! pseudo-terminal. That second process takes the terminal and then panics.

// `app_shell.rs` uses the parts of the module that this file does not use.
#[allow(dead_code)]
mod common;

use common::{LEAVE_ALTERNATE_SCREEN, Terminal};
use lott_core::State;
use portable_pty::CommandBuilder;

const CRASH: &str = "LOTT_TEST_CRASH";
const MESSAGE: &str = "an internal error for the test";

fn main() {
    if std::env::var_os(CRASH).is_some() {
        crash();
    } else {
        a_crash_restores_the_terminal_and_then_shows_the_error();
        println!("test a_crash_restores_the_terminal_and_then_shows_the_error ... ok");
    }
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
