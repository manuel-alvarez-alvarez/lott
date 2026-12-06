//! The `app-shell` capability, proved on the `lott` binary in a pseudo-terminal.

// `crash.rs` uses the parts of the module that this file does not use.
#[allow(dead_code)]
mod common;

use std::io::Read;
use std::process::{Command, Stdio};
use std::thread;
use std::time::Duration;

use common::{ENTER_ALTERNATE_SCREEN, Terminal, screen_of};
use portable_pty::CommandBuilder;

const CTRL_C: &[u8] = b"\x03";

fn lott() -> Terminal {
    let mut command = CommandBuilder::new(env!("CARGO_BIN_EXE_lott"));
    command.args(["--", "fake-agent"]);
    let terminal = Terminal::start(command);
    terminal.wait_for_first_screen();
    terminal
}

// Scenario: app-shell > First screen > Start in a terminal
#[test]
fn lott_draws_the_first_screen_on_the_alternate_screen() {
    let mut terminal = lott();

    assert!(terminal.output().contains(ENTER_ALTERNATE_SCREEN));
    let screen = terminal.screen();
    assert!(screen.alternate_screen());
    assert!(screen.contents().starts_with("lott"));
    assert!(screen.contents().contains("Ctrl+C: quit"));

    terminal.press(CTRL_C);
    terminal.wait_for_exit();
}

// Scenario: app-shell > Terminal size change > Terminal shrinks
#[test]
fn lott_draws_the_screen_again_when_the_terminal_shrinks() {
    let mut terminal = lott();
    let seen = terminal.output().len();

    terminal.resize(60, 20);

    // The hint moves from the last of 30 rows to the last of 20 rows.
    terminal.wait_until("lott draws for 60x20", |terminal| {
        let new_output = &terminal.output().into_bytes()[seen..];
        let rows: Vec<String> = screen_of(new_output, 60, 20).rows(0, 60).collect();
        rows[0].starts_with("lott") && rows[19].starts_with("Ctrl+C: quit")
    });

    terminal.press(CTRL_C);
    terminal.wait_for_exit();
}

// Scenario: app-shell > Quit key > User presses Ctrl+C
#[test]
fn ctrl_c_quits_with_status_0() {
    let mut terminal = lott();

    terminal.press(CTRL_C);

    assert_eq!(terminal.wait_for_exit().exit_code(), 0);
}

// Scenario: app-shell > Quit key > User presses q
#[test]
fn q_does_not_quit() {
    let mut terminal = lott();

    terminal.press(b"q");
    thread::sleep(Duration::from_millis(500));

    assert!(terminal.is_running());
    terminal.press(CTRL_C);
    terminal.wait_for_exit();
}

// Scenario: app-shell > Terminal restore > Restore after the quit key
#[test]
fn the_quit_key_restores_the_terminal() {
    let mut terminal = lott();
    assert!(terminal.input_mode_changed());

    terminal.press(CTRL_C);
    terminal.wait_for_exit();

    terminal.assert_restored();
}

fn assert_signal_restores_and_exits(signal: &str, status: u32) {
    let mut terminal = lott();
    assert!(terminal.input_mode_changed());

    terminal.signal(signal);

    assert_eq!(terminal.wait_for_exit().exit_code(), status);
    terminal.assert_restored();
}

// Scenario: app-shell > Terminal restore > Restore after SIGINT
#[test]
fn sigint_restores_the_terminal_and_exits_with_status_130() {
    assert_signal_restores_and_exits("INT", 130);
}

// Scenario: app-shell > Terminal restore > Restore after SIGTERM
#[test]
fn sigterm_restores_the_terminal_and_exits_with_status_143() {
    assert_signal_restores_and_exits("TERM", 143);
}

// Scenario: app-shell > Terminal restore > Restore after SIGHUP
#[test]
fn sighup_restores_the_terminal_and_exits_with_status_129() {
    assert_signal_restores_and_exits("HUP", 129);
}

// A closed terminal sends `SIGHUP` too, and it gives no more input.
#[test]
fn lott_exits_when_its_terminal_closes() {
    let terminal = lott();

    let status = terminal.close();

    assert_eq!(status.exit_code(), 129);
}

fn assert_refused(stdin: Stdio, stdout: Stdio) {
    let mut child = Command::new(env!("CARGO_BIN_EXE_lott"))
        .args(["--", "fake-agent"])
        .stdin(stdin)
        .stdout(stdout)
        .stderr(Stdio::piped())
        .spawn()
        .expect("the lott binary starts");
    let status = child.wait().expect("lott exits");
    let mut error = String::new();
    child
        .stderr
        .take()
        .expect("standard error is a pipe")
        .read_to_string(&mut error)
        .expect("standard error is text");

    assert_eq!(status.code(), Some(1));
    assert!(error.contains("terminal"), "standard error: {error:?}");
}

// Scenario: app-shell > Terminal necessary > Output goes to a pipe
#[test]
fn lott_refuses_to_start_with_output_on_a_pipe() {
    assert_refused(Stdio::null(), Stdio::piped());
}
