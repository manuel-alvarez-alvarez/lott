//! View tests of the Shell command item and the shell chips of the
//! `shell-commands` capability.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use lott_core::model::SessionEvent;
use lott_core::settings::Ui;
use lott_core::{
    AgentEvent, Event, Key, KeyCode, Settings, ShellEvent, ShellExit, ShellRequest, State, action,
};
use lott_tui::view_at;
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::style::Color;

fn key(name: &str) -> Event {
    Event::Key(Key::parse(name).expect("valid key"))
}

fn typed(state: &mut State, text: &str, at: Instant) {
    for c in text.chars() {
        state.update_at(Event::Key(Key::plain(KeyCode::Char(c))), at);
    }
}

fn state_with(settings: Settings) -> State {
    let mut state = State::new(settings, Vec::new());
    state.set_directory(PathBuf::from("/work/app"));
    state.update(Event::Agent(AgentEvent::Connected {
        name: "Fake".into(),
    }));
    state.update(Event::Agent(AgentEvent::Session(SessionEvent::Opened {
        id: "s1".into(),
        cwd: PathBuf::from("/work/app"),
        additional_directories: Vec::new(),
    })));
    let _ = state.take_commands();
    state
}

fn session() -> State {
    state_with(Settings::default())
}

/// Run the command and return its number.
fn run_command(state: &mut State, command: &str, at: Instant) -> u64 {
    typed(state, "!", at);
    typed(state, command, at);
    state.update_at(key("enter"), at);
    match state.take_shell_requests().as_slice() {
        [ShellRequest::Start { id, .. }] => *id,
        other => panic!("one start request expected, got {other:?}"),
    }
}

fn output(state: &mut State, id: u64, bytes: &[u8]) {
    state.update(Event::Shell(ShellEvent::Output {
        id,
        bytes: bytes.to_vec(),
    }));
}

fn ended(state: &mut State, id: u64, exit: ShellExit, seconds: f64) {
    state.update(Event::Shell(ShellEvent::Ended {
        id,
        exit,
        duration: Duration::from_secs_f64(seconds),
    }));
}

fn draw(state: &State, at: Instant) -> Terminal<TestBackend> {
    let mut terminal = Terminal::new(TestBackend::new(80, 24)).expect("terminal");
    terminal
        .draw(|frame| view_at(state, frame, at))
        .expect("draw succeeds");
    terminal
}

fn rows_of(terminal: &Terminal<TestBackend>) -> Vec<String> {
    let buffer = terminal.backend().buffer();
    (0..buffer.area.height)
        .map(|y| {
            let line: String = (0..buffer.area.width)
                .map(|x| buffer[(x, y)].symbol())
                .collect();
            line.trim_end().to_owned()
        })
        .collect()
}

fn screen_rows(state: &State, at: Instant) -> Vec<String> {
    rows_of(&draw(state, at))
}

fn row_with<'a>(rows: &'a [String], text: &str) -> &'a str {
    rows.iter()
        .find(|row| row.contains(text))
        .unwrap_or_else(|| panic!("no row has {text:?} in {rows:#?}"))
}

const SPINNERS: [&str; 10] = ["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];

fn has_spinner(row: &str) -> bool {
    SPINNERS.iter().any(|frame| row.contains(frame))
}

// Scenario: shell-commands > Shell command item > Item of a new command
#[test]
fn a_new_command_shows_its_row_and_a_spinner_at_the_end_of_the_timeline() {
    let t0 = Instant::now();
    let mut state = session();

    let _ = run_command(&mut state, "sleep 60", t0);

    let rows = screen_rows(&state, t0);
    let row = row_with(&rows, "$ sleep 60");
    assert!(has_spinner(row), "{row}");
}

// Scenario: shell-commands > Shell command item > Command of two lines
#[test]
fn a_command_of_two_lines_shows_its_first_line_in_compact_detail() {
    let t0 = Instant::now();
    let mut state = session();
    typed(&mut state, "!echo a", t0);
    state.update_at(Event::Run(action::action("prompt.newline").unwrap()), t0);
    typed(&mut state, "echo b", t0);
    state.update_at(key("enter"), t0);
    let _ = state.take_shell_requests();

    let rows = screen_rows(&state, t0);

    assert!(row_with(&rows, "$ echo a").contains("$ echo a\u{2026}"));
    assert!(!rows.iter().any(|row| row.contains("echo b")));
}

// Scenario: shell-commands > State of a command > Command state table
#[test]
fn the_first_row_shows_the_state_of_each_case_of_the_table() {
    let t0 = Instant::now();
    let cases: [(Option<ShellExit>, &str); 4] = [
        (None, "spinner"),
        (Some(ShellExit::Code(0)), "\u{2713}"),
        (Some(ShellExit::Code(3)), "exit 3"),
        (
            Some(ShellExit::Signal("SIGKILL".to_owned())),
            "signal SIGKILL",
        ),
    ];
    for (exit, expected) in cases {
        let mut state = session();
        let id = run_command(&mut state, "job", t0);
        if let Some(exit) = exit {
            ended(&mut state, id, exit, 0.0);
        }

        let rows = screen_rows(&state, t0);
        let row = row_with(&rows, "$ job");

        if expected == "spinner" {
            assert!(has_spinner(row), "{row}");
        } else {
            assert!(row.contains(expected), "{row} lacks {expected}");
        }
    }
    // The shell program did not start.
    let mut state = session();
    let id = run_command(&mut state, "job", t0);
    state.update(Event::Shell(ShellEvent::NotStarted {
        id,
        error: "Permission denied (os error 13)".to_owned(),
    }));
    let rows = screen_rows(&state, t0);
    assert!(row_with(&rows, "$ job").contains("Could not start: Permission denied (os error 13)"));
    // With `ui.ascii` the mark of success is `+`.
    let mut state = state_with(Settings {
        ui: Ui {
            ascii: true,
            ..Ui::default()
        },
        ..Settings::default()
    });
    let id = run_command(&mut state, "job", t0);
    ended(&mut state, id, ShellExit::Code(0), 0.0);
    let rows = screen_rows(&state, t0);
    assert!(row_with(&rows, "$ job").contains("+"));
    assert!(!row_with(&rows, "$ job").contains('\u{2713}'));
}

// Scenario: shell-commands > State of a command > Failed command
#[test]
fn a_failed_command_shows_its_exit_status() {
    let t0 = Instant::now();
    let mut state = session();
    let id = run_command(&mut state, "false", t0);

    ended(&mut state, id, ShellExit::Code(1), 0.0);

    let rows = screen_rows(&state, t0);
    let row = row_with(&rows, "$ false");
    assert!(row.contains("exit 1"), "{row}");
}

// Scenario: shell-commands > State of a command > Unknown command
#[test]
fn an_unknown_command_shows_exit_127_and_the_error_text_of_the_shell() {
    let t0 = Instant::now();
    let mut state = session();
    let id = run_command(&mut state, "no-such-command-x", t0);
    output(&mut state, id, b"sh: 1: no-such-command-x: not found\n");

    ended(&mut state, id, ShellExit::Code(127), 0.0);

    let rows = screen_rows(&state, t0);
    assert!(row_with(&rows, "$ no-such-command-x").contains("exit 127"));
    assert!(
        rows.iter()
            .any(|row| row.trim() == "sh: 1: no-such-command-x: not found")
    );
}

// Scenario: shell-commands > Shell program that does not start > Shell that does not exist
#[test]
fn a_shell_that_did_not_start_shows_its_error_and_no_chip() {
    let t0 = Instant::now();
    let mut state = session();
    let id = run_command(&mut state, "ls", t0);

    state.update(Event::Shell(ShellEvent::NotStarted {
        id,
        error: "No such file or directory (os error 2)".to_owned(),
    }));

    let rows = screen_rows(&state, t0);
    let row = row_with(&rows, "$ ls");
    assert!(row.contains("Could not start: No such file or directory (os error 2)"));
    assert!(!has_spinner(row));
    assert!(!rows.iter().any(|row| row.contains("[Shell:")));
}

// Scenario: shell-commands > Duration of a command > Slow command
#[test]
fn a_command_of_two_seconds_shows_its_duration() {
    let t0 = Instant::now();
    let mut state = session();
    let id = run_command(&mut state, "sleep 2", t0);

    ended(&mut state, id, ShellExit::Code(0), 2.0);

    let rows = screen_rows(&state, t0);
    let row = row_with(&rows, "$ sleep 2");
    assert!(row.contains('\u{2713}') && row.contains("2.0s"), "{row}");
}

// Scenario: shell-commands > Duration of a command > Fast command
#[test]
fn a_command_under_one_second_shows_no_duration() {
    let t0 = Instant::now();
    let mut state = session();
    let id = run_command(&mut state, "true", t0);

    ended(&mut state, id, ShellExit::Code(0), 0.4);

    let rows = screen_rows(&state, t0);
    let row = row_with(&rows, "$ true");
    assert!(row.contains('\u{2713}'));
    assert!(!row.contains("0.4s") && !row.contains("0s"), "{row}");
}

// Scenario: shell-commands > Output of a command > Live output
#[test]
fn the_item_shows_the_output_while_the_command_runs() {
    let t0 = Instant::now();
    let mut state = session();
    let id = run_command(&mut state, "echo one; sleep 5; echo two", t0);

    output(&mut state, id, b"one\n");

    let rows = screen_rows(&state, t0);
    assert!(has_spinner(row_with(&rows, "$ echo one")));
    assert!(rows.iter().any(|row| row.trim() == "one"));
}

fn twelve_lines() -> String {
    (1..=12).map(|n| format!("l{n}\n")).collect()
}

// Scenario: shell-commands > Output of a command > Long output in compact detail
#[test]
fn compact_detail_shows_the_last_lines_and_counts_the_earlier_ones() {
    let t0 = Instant::now();
    let mut state = state_with(Settings {
        shell: lott_core::settings::Shell {
            output_lines: 5,
            ..lott_core::settings::Shell::default()
        },
        ..Settings::default()
    });
    let id = run_command(&mut state, "seq", t0);
    output(&mut state, id, twelve_lines().as_bytes());
    ended(&mut state, id, ShellExit::Code(0), 0.0);

    let rows = screen_rows(&state, t0);
    let trimmed: Vec<&str> = rows.iter().map(|row| row.trim()).collect();

    let at = trimmed
        .iter()
        .position(|row| *row == "\u{2026} +7 lines")
        .expect("the count of earlier lines");
    assert_eq!(&trimmed[at + 1..at + 6], ["l8", "l9", "l10", "l11", "l12"]);
    assert!(!trimmed.contains(&"l7"));
}

// Scenario: shell-commands > Output of a command > Long output in full detail
#[test]
fn full_detail_shows_all_the_kept_output() {
    let t0 = Instant::now();
    let mut settings = Settings::default();
    settings.transcript.detail = lott_core::settings::Detail::Compact;
    let mut state = state_with(settings);
    let id = run_command(&mut state, "seq", t0);
    output(&mut state, id, twelve_lines().as_bytes());
    ended(&mut state, id, ShellExit::Code(0), 0.0);

    state.update_at(
        Event::Run(action::action("transcript.detail_toggle").unwrap()),
        t0,
    );

    let rows = screen_rows(&state, t0);
    let trimmed: Vec<&str> = rows.iter().map(|row| row.trim()).collect();
    let at = trimmed.iter().position(|row| *row == "l1").expect("l1");
    let expected: Vec<String> = (1..=12).map(|n| format!("l{n}")).collect();
    assert_eq!(
        trimmed[at..at + 12],
        expected.iter().map(String::as_str).collect::<Vec<_>>()[..]
    );
}

// Scenario: shell-commands > Output of a command > Silent command
#[test]
fn a_command_with_no_output_shows_no_output() {
    let t0 = Instant::now();
    let mut state = session();
    let id = run_command(&mut state, "true", t0);

    ended(&mut state, id, ShellExit::Code(0), 0.0);

    let rows = screen_rows(&state, t0);
    assert!(rows.iter().any(|row| row.trim() == "(no output)"));
}

// Scenario: shell-commands > Safe output > Colour in the output
#[test]
fn colour_sequences_in_the_output_give_colour() {
    let t0 = Instant::now();
    let mut state = session();
    let id = run_command(&mut state, "printf", t0);
    output(&mut state, id, b"\x1b[32mok\x1b[0m\n");

    let terminal = draw(&state, t0);

    let buffer = terminal.backend().buffer();
    let found = (0..buffer.area.height).any(|y| {
        (0..buffer.area.width.saturating_sub(1)).any(|x| {
            buffer[(x, y)].symbol() == "o"
                && buffer[(x + 1, y)].symbol() == "k"
                && buffer[(x, y)].fg == Color::Green
                && buffer[(x + 1, y)].fg == Color::Green
        })
    });
    assert!(found, "{:#?}", rows_of(&terminal));
}

// Scenario: shell-commands > Safe output > Title sequence in the output
#[test]
fn a_title_sequence_in_the_output_does_not_reach_the_terminal() {
    let t0 = Instant::now();
    let mut state = session();
    let id = run_command(&mut state, "printf", t0);

    output(&mut state, id, b"\x1b]0;pwned\x07after\n");

    let rows = screen_rows(&state, t0);
    assert!(
        rows.iter()
            .all(|row| !row.contains('\u{1b}') && !row.contains("pwned"))
    );
    assert!(rows.iter().any(|row| row.trim() == "after"));
}

#[test]
fn bytes_that_are_not_utf8_show_as_the_replacement_character() {
    let t0 = Instant::now();
    let mut state = session();
    let id = run_command(&mut state, "printf", t0);

    output(&mut state, id, b"a\xffb\n");

    let rows = screen_rows(&state, t0);
    assert!(rows.iter().any(|row| row.trim() == "a\u{fffd}b"));
}

#[test]
fn the_chips_show_on_rows_above_the_draft_and_the_border_shows_shell_mode() {
    let t0 = Instant::now();
    let mut state = session();
    for command in ["echo 1", "echo 2"] {
        let id = run_command(&mut state, command, t0);
        ended(&mut state, id, ShellExit::Code(0), 0.0);
    }
    typed(&mut state, "!ls", t0);

    let rows = screen_rows(&state, t0);

    let first = rows
        .iter()
        .position(|row| row.contains("[Shell: echo 1]"))
        .unwrap();
    assert!(rows[first + 1].contains("[Shell: echo 2]"));
    assert!(rows[first + 2].contains("ls"));
    assert!(rows.iter().any(|row| row.contains(" shell ")));
}

#[test]
fn a_private_use_character_in_the_output_is_not_a_spinner() {
    let t0 = Instant::now();
    let mut state = session();
    let id = run_command(&mut state, "printf", t0);
    output(&mut state, id, "a\u{e000}b\n".as_bytes());
    ended(&mut state, id, ShellExit::Code(0), 0.0);

    let rows = screen_rows(&state, t0);

    let row = row_with(&rows, "a");
    assert!(row.contains('b'));
    assert!(!has_spinner(row), "{row}");
}

/// The rows of the output of a command that wrote 12 lines and ended, with
/// `edit` on the settings.
fn twelve_lines_with(edit: impl FnOnce(&mut Settings)) -> Vec<String> {
    let t0 = Instant::now();
    let mut settings = Settings::default();
    edit(&mut settings);
    let mut state = state_with(settings);
    let id = run_command(&mut state, "seq", t0);
    output(&mut state, id, twelve_lines().as_bytes());
    ended(&mut state, id, ShellExit::Code(0), 0.0);
    let rows = screen_rows(&state, t0);
    let trimmed: Vec<String> = rows.iter().map(|row| row.trim().to_owned()).collect();
    let at = trimmed
        .iter()
        .position(|row| row.starts_with("$ seq"))
        .expect("the row of the command");
    trimmed[at + 1..]
        .iter()
        .take_while(|row| !row.is_empty())
        .cloned()
        .collect()
}

// Scenario: shell-commands > Output of a command > Setting for the output of a command
#[test]
fn setting_for_the_output_of_a_command() {
    let rows = twelve_lines_with(|settings| settings.shell.output_lines = 3);
    assert_eq!(rows, ["\u{2026} +9 lines", "l10", "l11", "l12"]);
}

// Scenario: shell-commands > Output of a command > Setting of the tool calls at zero
#[test]
fn setting_of_the_tool_calls_at_zero() {
    let rows = twelve_lines_with(|settings| {
        settings.transcript.tool_output_lines = 0;
        settings.shell.output_lines = 5;
    });
    assert_eq!(rows, ["\u{2026} +7 lines", "l8", "l9", "l10", "l11", "l12"]);
}
