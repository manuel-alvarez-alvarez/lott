//! The `app-shell` capability, proved on the `lott` binary in a pseudo-terminal.

// `crash.rs` uses the parts of the module that this file does not use.

use std::io::Read;
use std::process::{Command, Stdio};
use std::thread;
use std::time::Duration;

use crate::common::{
    ENTER_ALTERNATE_SCREEN, LEAVE_ALTERNATE_SCREEN, NAME_AND_VERSION, QUIT, Terminal, screen_of,
};
use lott_tui::QUIT_HINT;

const CTRL_C: &[u8] = b"\x03";

fn lott() -> Terminal {
    let mut command = crate::common::command(env!("CARGO_BIN_EXE_lott"));
    command.args(["--", "fake-agent"]);
    let terminal = Terminal::start(command);
    terminal.wait_for_first_screen();
    terminal
}

fn rows(terminal: &Terminal) -> Vec<String> {
    let screen = terminal.screen();
    let (_, columns) = screen.size();
    screen
        .rows(0, columns.get())
        .map(|row| row.trim_end().to_owned())
        .collect()
}

fn footer(terminal: &Terminal) -> String {
    rows(terminal).pop().unwrap_or_default()
}

// Scenario: app-shell > First screen > Start in a terminal
#[test]
fn lott_draws_the_first_screen_on_the_alternate_screen() {
    let mut terminal = lott();

    assert!(terminal.output().contains(ENTER_ALTERNATE_SCREEN));
    let screen = terminal.screen();
    assert!(screen.alternate_screen());
    assert!(screen.contents().contains(NAME_AND_VERSION));

    terminal.press(QUIT);
    terminal.wait_for_exit();
}

// Scenario: app-shell > Terminal size change > Terminal shrinks
#[test]
fn lott_draws_the_screen_again_when_the_terminal_shrinks() {
    let mut terminal = lott();
    let seen = terminal.mark();

    terminal.resize(60, 20);

    // The composer has rows 17 and 18, the footer rule has row 19 and the
    // footer has row 20, with the hints.
    terminal.wait_until("lott draws for 60x20", |terminal| {
        let screen = screen_of(terminal.output_since(seen).as_bytes(), 60, 20);
        let rows: Vec<String> = screen.rows(0, 60).collect();
        rows[16].starts_with('─')
            && rows[17].starts_with(" »")
            && rows[18].starts_with('─')
            && rows[19].starts_with(" Enter send")
    });
    // The parser of a 60-column screen keeps no wider row.
    let new_output = &terminal.output().into_bytes()[seen..];
    let wide = screen_of(new_output, 100, 20);
    assert!(wide.rows(60, 40).all(|rest| rest.trim().is_empty()));

    terminal.press(QUIT);
    terminal.wait_for_exit();
}

// Scenario: app-shell > Quit key > User presses Ctrl+C
#[test]
fn two_ctrl_c_quit_with_status_0() {
    let mut terminal = lott();

    terminal.press(CTRL_C);
    terminal.press(CTRL_C);

    assert_eq!(terminal.wait_for_exit().exit_code(), 0);
}

#[test]
fn one_ctrl_c_shows_the_hint_and_does_not_quit() {
    let mut terminal = lott();

    terminal.press(CTRL_C);
    terminal.wait_until("the footer shows the hint", |t| {
        footer(t).trim() == QUIT_HINT
    });
    thread::sleep(Duration::from_secs(3));

    assert!(terminal.is_running());
    // The hint ends with the 2 seconds of the second `Ctrl+C`.
    assert_eq!(footer(&terminal).trim(), "Enter send  ? keys  / commands");
    terminal.press(QUIT);
    terminal.wait_for_exit();
}

#[test]
fn q_does_not_quit() {
    let mut terminal = lott();

    terminal.press(b"q");
    terminal.wait_until("the composer shows q", |t| {
        rows(t).iter().any(|row| row.starts_with(" »  q "))
    });

    assert!(terminal.is_running());
    terminal.press(CTRL_C);
    terminal.press(QUIT);
    terminal.wait_for_exit();
}

// Scenario: app-shell > Quit > Quit with no work
#[test]
fn the_quit_command_with_no_work_exits_with_status_0() {
    let mut terminal = lott();

    terminal.press(b"/quit\r");

    assert_eq!(terminal.wait_for_exit().exit_code(), 0);
    terminal.assert_restored();
}

// Scenario: app-shell > Lines after the exit > No session with a prompt
#[test]
fn a_quit_before_a_prompt_writes_no_line_after_the_restore() {
    let mut terminal = lott();

    terminal.press(QUIT);
    assert_eq!(terminal.wait_for_exit().exit_code(), 0);

    terminal.assert_restored();
    let output = terminal.output();
    let after = &output[output.rfind(LEAVE_ALTERNATE_SCREEN).unwrap()..];
    let screen = screen_of(after.as_bytes(), 80, 24);
    assert_eq!(screen.contents().trim(), "");
}

// Scenario: app-shell > Terminal restore > Restore after the quit key
#[test]
fn the_quit_key_restores_the_terminal() {
    let mut terminal = lott();
    assert!(terminal.input_mode_changed());

    terminal.press(QUIT);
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
