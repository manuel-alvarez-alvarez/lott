//! The screen reader mode of the `accessibility` capability, proved on the
//! `lott` binary in a pseudo-terminal, with the fake agent.
//!
//! This test binary is also the fake agent. When the script variable is set,
//! `main` runs the script of the fake agent in place of the tests.

// Other test files use the parts of the module that this file does not use.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use crate::common::{ENTER_ALTERNATE_SCREEN, Terminal, Version, VersionTest, in_both_versions};
use libtest_mimic::Trial;
use lott_fake_agent::{
    SCRIPT_VARIABLE, Script, Step, agent_message_chunk, initialize_result, initialize_result_with,
    initialize_result_with_steering, session_capabilities, session_info_update, session_update,
    tool_call, user_message_chunk,
};
use portable_pty::CommandBuilder;
use serde_json::{Value, json};

/// The trials of this module.
pub fn trials() -> Vec<Trial> {
    // These tests start no agent.
    let tests: &[(&str, fn())] = &[
        (
            "output_on_a_pipe_exits_before_the_agent",
            output_on_a_pipe_exits_before_the_agent,
        ),
        (
            "a_start_failure_prints_its_lines",
            a_start_failure_prints_its_lines,
        ),
    ];
    // These tests start the fake agent. They run in ACP v1 and in ACP v2.
    let versioned: &[VersionTest] = &[
        (
            "the_option_keeps_the_primary_screen_and_shows_the_prompt",
            the_option_keeps_the_primary_screen_and_shows_the_prompt,
        ),
        (
            "the_setting_starts_the_screen_reader_mode",
            the_setting_starts_the_screen_reader_mode,
        ),
        (
            "two_paragraphs_print_as_lines_in_order",
            two_paragraphs_print_as_lines_in_order,
        ),
        ("a_resize_writes_nothing", a_resize_writes_nothing),
        (
            "a_dumb_terminal_receives_no_escape",
            a_dumb_terminal_receives_no_escape,
        ),
        (
            "a_usual_terminal_gets_bracketed_paste_and_no_osc",
            a_usual_terminal_gets_bracketed_paste_and_no_osc,
        ),
        (
            "a_direct_prompt_shows_once_without_a_label",
            a_direct_prompt_shows_once_without_a_label,
        ),
        (
            "a_queued_prompt_prints_when_lott_sends_it",
            a_queued_prompt_prints_when_lott_sends_it,
        ),
        (
            "a_paragraph_prints_when_its_end_arrives",
            a_paragraph_prints_when_its_end_arrives,
        ),
        (
            "the_status_lines_tell_the_start_and_the_end",
            the_status_lines_tell_the_start_and_the_end,
        ),
        (
            "an_interrupted_turn_prints_the_stop_note",
            an_interrupted_turn_prints_the_stop_note,
        ),
        (
            "the_connection_prints_one_line_at_each_end",
            the_connection_prints_one_line_at_each_end,
        ),
        ("up_reads_the_prompt_history", up_reads_the_prompt_history),
        (
            "a_key_of_the_full_screen_key_map_does_nothing",
            a_key_of_the_full_screen_key_map_does_nothing,
        ),
        (
            "a_backslash_continues_the_input",
            a_backslash_continues_the_input,
        ),
        (
            "a_paste_of_two_lines_sends_nothing",
            a_paste_of_two_lines_sends_nothing,
        ),
        (
            "output_waits_while_the_user_types",
            output_waits_while_the_user_types,
        ),
        (
            "a_request_rings_at_once_and_prints_after_the_input",
            a_request_rings_at_once_and_prints_after_the_input,
        ),
        (
            "a_shell_command_prints_its_item",
            a_shell_command_prints_its_item,
        ),
        (
            "actions_without_effect_tell_so",
            actions_without_effect_tell_so,
        ),
        (
            "send_now_takes_the_prompt_as_its_argument",
            send_now_takes_the_prompt_as_its_argument,
        ),
        ("an_action_runs_with_its_id", an_action_runs_with_its_id),
        (
            "help_lists_the_actions_with_an_effect",
            help_lists_the_actions_with_an_effect,
        ),
        (
            "commands_lists_the_agent_commands",
            commands_lists_the_agent_commands,
        ),
        (
            "cancel_without_a_form_tells_so",
            cancel_without_a_form_tells_so,
        ),
        (
            "the_bell_rings_once_for_a_request",
            the_bell_rings_once_for_a_request,
        ),
        (
            "the_bell_rings_once_when_the_agent_exits",
            the_bell_rings_once_when_the_agent_exits,
        ),
        (
            "the_bell_rings_at_the_end_of_a_turn_with_no_osc",
            the_bell_rings_at_the_end_of_a_turn_with_no_osc,
        ),
        (
            "the_events_setting_turns_a_bell_off",
            the_events_setting_turns_a_bell_off,
        ),
        ("ctrl_c_clears_the_line_first", ctrl_c_clears_the_line_first),
        (
            "two_ctrl_c_quit_with_status_0",
            two_ctrl_c_quit_with_status_0,
        ),
        (
            "a_failed_turn_keeps_the_queued_prompt",
            a_failed_turn_keeps_the_queued_prompt,
        ),
        (
            "the_tool_call_lines_print_the_final_status",
            the_tool_call_lines_print_the_final_status,
        ),
        (
            "zero_cancels_the_request_and_the_turn",
            zero_cancels_the_request_and_the_turn,
        ),
        (
            "text_in_place_of_a_number_is_no_prompt",
            text_in_place_of_a_number_is_no_prompt,
        ),
        (
            "a_slash_command_runs_while_a_request_waits",
            a_slash_command_runs_while_a_request_waits,
        ),
        (
            "the_two_front_ends_send_the_same_answer",
            the_two_front_ends_send_the_same_answer,
        ),
        (
            "ctrl_c_interrupts_a_command_and_keeps_the_line",
            ctrl_c_interrupts_a_command_and_keeps_the_line,
        ),
        (
            "the_mode_menu_selects_and_cancels",
            the_mode_menu_selects_and_cancels,
        ),
        (
            "a_number_outside_the_menu_asks_again",
            a_number_outside_the_menu_asks_again,
        ),
        ("zero_cancels_a_menu", zero_cancels_a_menu),
        (
            "a_long_menu_prints_twenty_choices_at_a_time",
            a_long_menu_prints_twenty_choices_at_a_time,
        ),
        (
            "a_text_filters_the_session_menu",
            a_text_filters_the_session_menu,
        ),
        (
            "a_queued_prompt_has_a_menu_of_actions",
            a_queued_prompt_has_a_menu_of_actions,
        ),
        (
            "a_switch_prints_the_waiting_request",
            a_switch_prints_the_waiting_request,
        ),
        (
            "a_stored_session_prints_from_its_last_user_message",
            a_stored_session_prints_from_its_last_user_message,
        ),
        (
            "a_form_asks_one_field_at_a_time",
            a_form_asks_one_field_at_a_time,
        ),
        (
            "an_empty_answer_to_a_required_field_asks_again",
            an_empty_answer_to_a_required_field_asks_again,
        ),
        (
            "a_number_that_is_no_choice_asks_again",
            a_number_that_is_no_choice_asks_again,
        ),
        ("decline_ends_the_form", decline_ends_the_form),
        (
            "a_field_takes_more_than_one_number",
            a_field_takes_more_than_one_number,
        ),
        (
            "a_mention_of_a_file_goes_to_the_prompt",
            a_mention_of_a_file_goes_to_the_prompt,
        ),
        (
            "a_request_prints_its_title_diff_and_options",
            a_request_prints_its_title_diff_and_options,
        ),
        ("a_long_diff_is_cut", a_long_diff_is_cut),
        (
            "the_mode_draws_no_footer_for_a_usage_update",
            the_mode_draws_no_footer_for_a_usage_update,
        ),
    ];
    tests
        .iter()
        .map(|&(name, test)| {
            test_trial!(name, move || {
                test();
                Ok(())
            })
        })
        .chain(in_both_versions(module_path!(), versioned))
        .collect()
}

/// The bracketed paste sequences: the only escape sequences of the mode.
const PASTE_ON: &str = "\x1b[?2004h";
const PASTE_OFF: &str = "\x1b[?2004l";
const BELL: char = '\x07';

/// A directory for one test, with the link `bin/fake-agent` and the files of the agent.
struct Fixture {
    dir: tempfile::TempDir,
    version: Version,
}

impl Fixture {
    /// A fixture for a test that starts no agent.
    fn new(script: Script) -> Self {
        Self::in_version(Version::V1, script)
    }

    fn in_version(version: Version, script: Script) -> Self {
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

    fn command(&self, args: &[&OsStr]) -> CommandBuilder {
        let mut command = crate::common::command(env!("CARGO_BIN_EXE_lott"));
        self.version.select(&mut command);
        command.args(args);
        command.cwd(self.dir.path());
        command.env(SCRIPT_VARIABLE, self.path("script.json"));
        command.env("TERM", "xterm-256color");
        command
    }

    /// The arguments `--screen-reader -- <dir>/bin/fake-agent`.
    fn reader_args(&self) -> Vec<std::ffi::OsString> {
        vec![
            "--screen-reader".into(),
            "--".into(),
            self.path("bin/fake-agent").into(),
        ]
    }

    /// Start `lott --screen-reader -- <dir>/bin/fake-agent`.
    fn lott(&self) -> Terminal {
        let args = self.reader_args();
        let args: Vec<&OsStr> = args.iter().map(|a| a.as_os_str()).collect();
        Terminal::start(self.command(&args))
    }

    /// Start `lott` with `TERM` set to `term`.
    fn lott_with_term(&self, term: &str) -> Terminal {
        let args = self.reader_args();
        let args: Vec<&OsStr> = args.iter().map(|a| a.as_os_str()).collect();
        let mut command = self.command(&args);
        command.env("TERM", term);
        Terminal::start(command)
    }

    /// Start `lott` with the configuration file `config`.
    fn lott_with_config(&self, config: &str, screen_reader_option: bool) -> Terminal {
        std::fs::write(self.path("config.toml"), config).unwrap();
        let config_path = self.path("config.toml");
        let agent = self.path("bin/fake-agent");
        let mut args: Vec<&OsStr> = vec!["--config".as_ref(), config_path.as_os_str()];
        if screen_reader_option {
            args.push("--screen-reader".as_ref());
        }
        args.extend(["--".as_ref(), agent.as_os_str()]);
        Terminal::start(self.command(&args))
    }

    fn wait_for_lines(&self, name: &str, count: usize) -> Vec<String> {
        let path = self.path(name);
        let start = Instant::now();
        while lines(&path).len() < count {
            assert!(start.elapsed() < Duration::from_secs(10), "timeout: {name}");
            thread::sleep(Duration::from_millis(10));
        }
        lines(&path)
    }

    fn open_gate(&self, name: &str) {
        std::fs::write(self.path(name), "").unwrap();
    }
}

fn lines(path: &Path) -> Vec<String> {
    std::fs::read_to_string(path)
        .map(|text| text.lines().map(str::to_owned).collect())
        .unwrap_or_default()
}

fn agent() -> Value {
    initialize_result(Some("fake"), Some("Fake Agent"))
}

/// The output as text lines: each line break of the mode is `\r\n`.
fn output_lines(terminal: &Terminal) -> Vec<String> {
    terminal
        .output()
        .split("\r\n")
        .map(|line| line.rsplit('\r').next().unwrap_or_default().to_owned())
        .collect()
}

/// Wait until the output has the line `line`.
fn wait_for_line(terminal: &Terminal, line: &str) {
    terminal.wait_until(&format!("the line {line:?} prints"), |terminal| {
        output_lines(terminal).iter().any(|l| l == line)
    });
}

/// Wait until `count` whole lines follow the line `line`, and return them.
/// A line is whole when its line break is in the output.
fn lines_after(terminal: &Terminal, line: &str, count: usize) -> Vec<String> {
    let after = |terminal: &Terminal| {
        let lines = output_lines(terminal);
        let place = lines.iter().position(|l| l == line)?;
        // The last part of the output has no line break yet.
        lines
            .get(place + 1..place + 1 + count)
            .filter(|_| lines.len() > place + 1 + count)
            .map(<[String]>::to_vec)
    };
    terminal.wait_until(
        &format!("{count} lines follow the line {line:?}"),
        |terminal| after(terminal).is_some(),
    );
    after(terminal).expect("the lines follow")
}

/// Wait until the output has `text`.
fn wait_for_output(terminal: &Terminal, text: &str) {
    terminal.wait_until(&format!("the output has {text:?}"), |terminal| {
        terminal.output().contains(text)
    });
}

/// The row of the cursor, as the screen shows it.
fn cursor_row(terminal: &Terminal) -> String {
    let screen = terminal.screen();
    let (row, _) = screen.cursor_position();
    screen
        .rows(0, 200)
        .nth(usize::from(row))
        .unwrap_or_default()
}

/// Wait until the row of the cursor is `row`, with no space at the end.
fn wait_for_input_line(terminal: &Terminal, row: &str) {
    terminal.wait_until(&format!("the input line is {row:?}"), |terminal| {
        cursor_row(terminal).trim_end() == row.trim_end()
    });
}

/// The count of the lines equal to `line`.
fn count_lines(terminal: &Terminal, line: &str) -> usize {
    output_lines(terminal).iter().filter(|l| *l == line).count()
}

/// The place of the first line equal to `line`.
fn place_of(terminal: &Terminal, line: &str) -> usize {
    output_lines(terminal)
        .iter()
        .position(|l| l == line)
        .unwrap_or_else(|| panic!("the line {line:?} prints"))
}

/// Start `lott` and wait until the session `s1` is ready for a prompt.
fn ready(fixture: &Fixture) -> Terminal {
    let terminal = fixture.lott();
    wait_for_ready(&terminal);
    terminal
}

/// Wait until the session is ready for a prompt.
fn wait_for_ready(terminal: &Terminal) {
    wait_for_line(terminal, "Connected: Fake Agent");
    wait_for_line(terminal, "Session ready");
    wait_for_input_line(terminal, "> ");
}

/// Quit with `Ctrl+C`. A key clears the line or interrupts the turn first,
/// so the keys repeat until the exit.
fn quit(terminal: &mut Terminal) {
    let start = Instant::now();
    while terminal.is_running() {
        assert!(
            start.elapsed() < Duration::from_secs(10),
            "timeout: lott quits"
        );
        terminal.press(b"\x03");
        thread::sleep(Duration::from_millis(100));
    }
}

/// The text of the one text block of a `session/prompt` request line.
fn prompt_text(line: &str) -> String {
    let request: Value = serde_json::from_str(line).unwrap();
    assert_eq!(request["method"], "session/prompt", "{line}");
    let blocks = request["params"]["prompt"].as_array().expect("blocks");
    assert_eq!(blocks.len(), 1, "one text block: {line}");
    blocks[0]["text"].as_str().unwrap().to_owned()
}

/// A script that answers one prompt with `messages`, then ends the turn
/// when the file `gate` exists.
fn one_turn(messages: &[String]) -> Script {
    let mut script = Script::new()
        .handshake(agent())
        .new_session("s1", None)
        .read_prompt(Some("prompt.jsonl".into()));
    for line in messages {
        script = script.then(Step::Write { line: line.clone() });
    }
    script
        .then(Step::WaitForFile {
            path: "gate".into(),
        })
        .end_turn("end_turn")
}

// Scenario: accessibility > Screen reader mode > Mode from the option
fn the_option_keeps_the_primary_screen_and_shows_the_prompt(version: Version) {
    let fixture = Fixture::in_version(
        version,
        Script::new().handshake(agent()).new_session("s1", None),
    );
    let mut terminal = ready(&fixture);

    assert!(!terminal.output().contains(ENTER_ALTERNATE_SCREEN));
    assert!(!terminal.screen().alternate_screen());
    assert!(place_of(&terminal, "Connected: Fake Agent") > 0);
    quit(&mut terminal);
}

// Scenario: accessibility > Screen reader mode > Mode from the setting
fn the_setting_starts_the_screen_reader_mode(version: Version) {
    let fixture = Fixture::in_version(
        version,
        Script::new().handshake(agent()).new_session("s1", None),
    );
    let mut terminal = fixture.lott_with_config("[ui]\nscreen_reader = true\n", false);
    wait_for_ready(&terminal);

    assert!(!terminal.output().contains(ENTER_ALTERNATE_SCREEN));
    quit(&mut terminal);
}

// Scenario: accessibility > Output of the screen reader mode > Lines in order
// Scenario: accessibility > Labelled items > Label table
fn two_paragraphs_print_as_lines_in_order(version: Version) {
    let fixture = Fixture::in_version(
        version,
        one_turn(&[agent_message_chunk(
            "s1",
            "First paragraph.\n\nSecond paragraph.",
        )]),
    );
    let mut terminal = ready(&fixture);
    terminal.press(b"go\r");
    fixture.wait_for_lines("prompt.jsonl", 1);
    fixture.open_gate("gate");
    wait_for_line(&terminal, "Second paragraph.");

    let label = place_of(&terminal, "Agent:");
    assert_eq!(place_of(&terminal, "First paragraph."), label + 1);
    assert_eq!(place_of(&terminal, "Second paragraph."), label + 2);
    assert_eq!(
        output_lines(&terminal)[label + 3],
        "",
        "an empty line ends the item"
    );
    // The only escape sequences are the bracketed paste modes: no sequence
    // moves the cursor to a different row.
    let rest = terminal
        .output()
        .replace(PASTE_ON, "")
        .replace(PASTE_OFF, "");
    assert!(!rest.contains('\x1b'), "{rest:?}");
    quit(&mut terminal);
}

// Scenario: accessibility > Output of the screen reader mode > Resize
fn a_resize_writes_nothing(version: Version) {
    let fixture = Fixture::in_version(
        version,
        Script::new().handshake(agent()).new_session("s1", None),
    );
    let mut terminal = ready(&fixture);
    terminal.resize(100, 30);
    let mark = terminal.mark();

    terminal.resize(60, 30);
    // A key after the resize: its echo is the only output.
    terminal.press(b"x");
    wait_for_output(&terminal, "x");

    assert_eq!(terminal.output_since(mark), "x");
    quit(&mut terminal);
}

// Scenario: accessibility > Escape sequences in the screen reader mode > Dumb terminal
// Scenario: terminal-integration > Terminal that cannot show the screen > Dumb terminal with the screen reader mode
// Scenario: accessibility > Terminal for the screen reader mode > Output on a pipe
fn a_dumb_terminal_receives_no_escape(version: Version) {
    let fixture = Fixture::in_version(version, one_turn(&[agent_message_chunk("s1", "Done.")]));
    let mut terminal = fixture.lott_with_term("dumb");
    wait_for_ready(&terminal);
    terminal.press(b"go\r");
    fixture.wait_for_lines("prompt.jsonl", 1);
    fixture.open_gate("gate");
    wait_for_line(&terminal, "Done.");
    quit(&mut terminal);

    assert!(
        !terminal.output().contains('\x1b'),
        "{:?}",
        terminal.output()
    );
}

// Scenario: accessibility > Escape sequences in the screen reader mode > Usual terminal
fn a_usual_terminal_gets_bracketed_paste_and_no_osc(version: Version) {
    let fixture = Fixture::in_version(version, one_turn(&[agent_message_chunk("s1", "Done.")]));
    let mut terminal = fixture.lott_with_term("xterm-256color");
    wait_for_ready(&terminal);
    terminal.press(b"go\r");
    fixture.wait_for_lines("prompt.jsonl", 1);
    fixture.open_gate("gate");
    wait_for_line(&terminal, "Done.");
    quit(&mut terminal);

    let output = terminal.output();
    assert!(output.contains(PASTE_ON));
    assert!(output.contains(PASTE_OFF));
    assert!(!output.contains("\x1b]"), "{output:?}");
}

// Scenario: accessibility > Terminal for the screen reader mode > Output on a pipe
fn output_on_a_pipe_exits_before_the_agent() {
    let fixture = Fixture::new(Script::new().then(Step::Record {
        path: "started.jsonl".into(),
    }));
    let args = fixture.reader_args();
    let output = Command::new(env!("CARGO_BIN_EXE_lott"))
        .args(&args)
        .current_dir(fixture.dir.path())
        .env(SCRIPT_VARIABLE, fixture.path("script.json"))
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .expect("the lott binary runs");

    assert_eq!(output.status.code(), Some(1));
    assert!(!fixture.path("started.jsonl").exists(), "no agent starts");
}

// Scenario: accessibility > Prompt of the user in the output > Direct prompt
// Scenario: accessibility > Input line > Send a prompt
fn a_direct_prompt_shows_once_without_a_label(version: Version) {
    let fixture = Fixture::in_version(version, one_turn(&[]));
    let mut terminal = ready(&fixture);

    terminal.press(b"fix the test\r");

    let sent = fixture.wait_for_lines("prompt.jsonl", 1);
    assert_eq!(prompt_text(&sent[0]), "fix the test");
    wait_for_line(&terminal, "Working.");
    fixture.open_gate("gate");
    terminal.wait_until("the turn ends", |terminal| {
        output_lines(terminal)
            .iter()
            .any(|l| l.starts_with("Done in"))
    });
    assert_eq!(
        count_lines(&terminal, "> fix the test"),
        1,
        "{:?}",
        terminal.output()
    );
    assert_eq!(
        terminal.screen().contents().matches("fix the test").count(),
        1
    );
    assert!(!terminal.output().contains("You:"));
    quit(&mut terminal);
}

// Scenario: accessibility > Prompt of the user in the output > Queued prompt
fn a_queued_prompt_prints_when_lott_sends_it(version: Version) {
    let fixture = Fixture::in_version(
        version,
        one_turn(&[])
            .read_prompt(Some("prompt.jsonl".into()))
            .end_turn("end_turn"),
    );
    let mut terminal = ready(&fixture);
    terminal.press(b"go\r");
    wait_for_line(&terminal, "Working.");

    terminal.press(b"then run it\r");

    wait_for_line(&terminal, "Queued. 1 in the queue.");
    assert!(!terminal.output().contains("You:"));
    fixture.open_gate("gate");
    let sent = fixture.wait_for_lines("prompt.jsonl", 2);
    assert_eq!(prompt_text(&sent[1]), "then run it");
    assert_eq!(lines_after(&terminal, "You:", 1), ["then run it"]);
    quit(&mut terminal);
}

// Scenario: accessibility > Agent message by paragraphs > Chunks of one paragraph
// Scenario: accessibility > Agent message by paragraphs > End of the turn
fn a_paragraph_prints_when_its_end_arrives(version: Version) {
    let fixture = Fixture::in_version(
        version,
        Script::new()
            .handshake(agent())
            .new_session("s1", None)
            .read_prompt(None)
            .agent_message("s1", "The test ")
            .agent_message("s1", "fails.")
            .then(Step::Touch {
                path: "two.txt".into(),
            })
            .wait_for("third")
            .agent_message("s1", "\n\nI fix it")
            .then(Step::Touch {
                path: "three.txt".into(),
            })
            .wait_for("gate")
            .end_turn("end_turn"),
    );
    let mut terminal = ready(&fixture);
    terminal.press(b"go\r");
    fixture.wait_for_lines("two.txt", 1);
    wait_for_line(&terminal, "Working.");
    // The line of the input is the only output after the two chunks.
    thread::sleep(Duration::from_millis(200));
    assert!(!terminal.output().contains("The test"));

    fixture.open_gate("third");
    wait_for_line(&terminal, "The test fails.");
    assert_eq!(
        place_of(&terminal, "Agent:") + 1,
        place_of(&terminal, "The test fails.")
    );
    fixture.wait_for_lines("three.txt", 1);
    thread::sleep(Duration::from_millis(200));
    assert!(!terminal.output().contains("I fix it"));

    fixture.open_gate("gate");
    wait_for_line(&terminal, "I fix it");
    terminal.wait_until("the turn ends", |terminal| {
        output_lines(terminal)
            .iter()
            .any(|l| l.starts_with("Done in"))
    });
    let done = output_lines(&terminal)
        .iter()
        .position(|l| l.starts_with("Done in"))
        .unwrap();
    assert!(place_of(&terminal, "I fix it") < done);
    quit(&mut terminal);
}

// Scenario: accessibility > Status lines > Short turn
fn the_status_lines_tell_the_start_and_the_end(version: Version) {
    let fixture = Fixture::in_version(version, one_turn(&[]));
    let mut terminal = ready(&fixture);
    terminal.press(b"go\r");
    wait_for_line(&terminal, "Working.");
    thread::sleep(Duration::from_millis(1100));

    fixture.open_gate("gate");

    terminal.wait_until("the turn ends", |terminal| {
        output_lines(terminal)
            .iter()
            .any(|l| l.starts_with("Done in"))
    });
    let done = output_lines(&terminal)
        .into_iter()
        .find(|l| l.starts_with("Done in"))
        .unwrap();
    // The turn took 1 second or more. A slow machine can add seconds.
    let seconds: u64 = done
        .strip_prefix("Done in ")
        .and_then(|rest| {
            rest.strip_suffix(" second.")
                .or_else(|| rest.strip_suffix(" seconds."))
        })
        .and_then(|count| count.parse().ok())
        .unwrap_or_else(|| panic!("{done}"));
    assert!(seconds >= 1, "{done}");
    assert_eq!(seconds == 1, done.ends_with(" second."), "{done}");
    quit(&mut terminal);
}

// Scenario: accessibility > Status lines > Turn that the user interrupted
// Scenario: accessibility > Interrupt and quit in the screen reader mode > Interrupt a turn
fn an_interrupted_turn_prints_the_stop_note(version: Version) {
    let fixture = Fixture::in_version(
        version,
        Script::new()
            .handshake(agent())
            .new_session("s1", None)
            .read_prompt(None)
            .then(Step::Read {
                save: Some("cancel.jsonl".into()),
            })
            .end_turn("cancelled"),
    );
    let mut terminal = ready(&fixture);
    terminal.press(b"go\r");
    wait_for_line(&terminal, "Working.");

    terminal.press(b"\x03");

    let cancel: Value =
        serde_json::from_str(&fixture.wait_for_lines("cancel.jsonl", 1)[0]).unwrap();
    assert_eq!(cancel["method"], "session/cancel");
    wait_for_output(&terminal, "Note: Interrupted · ");
    assert!(!terminal.output().contains("Done in"));
    assert!(terminal.is_running());
    quit(&mut terminal);
}

// Scenario: accessibility > Progress in the screen reader mode > Connection
fn the_connection_prints_one_line_at_each_end(version: Version) {
    let fixture = Fixture::in_version(
        version,
        Script::new()
            .then(Step::Read { save: None })
            .then(Step::Sleep { milliseconds: 500 })
            .then(Step::Respond { result: agent() })
            .new_session("s1", None),
    );
    let mut terminal = fixture.lott();

    wait_for_line(&terminal, "Connected: Fake Agent");
    assert_eq!(count_lines(&terminal, "Connecting"), 1);
    assert!(place_of(&terminal, "Connecting") < place_of(&terminal, "Connected: Fake Agent"));
    quit(&mut terminal);
}

// Scenario: accessibility > Progress in the screen reader mode > Start failure
fn a_start_failure_prints_its_lines() {
    let fixture = Fixture::new(Script::new());
    let mut command = fixture.command(&[
        "--screen-reader".as_ref(),
        "--".as_ref(),
        "no-such-program".as_ref(),
    ]);
    command.env("TERM", "xterm-256color");
    let mut terminal = Terminal::start(command);

    terminal.wait_until("the failure prints", |terminal| {
        output_lines(terminal)
            .iter()
            .any(|l| l.starts_with("Agent failed to start: no-such-program: "))
    });
    let line = output_lines(&terminal)
        .into_iter()
        .find(|l| l.starts_with("Agent failed to start"))
        .unwrap();
    assert!(
        line.len() > "Agent failed to start: no-such-program: ".len(),
        "{line}"
    );
    quit(&mut terminal);
}

// Scenario: accessibility > Input line > History
fn up_reads_the_prompt_history(version: Version) {
    let fixture = Fixture::in_version(version, one_turn(&[]));
    let mut terminal = ready(&fixture);
    terminal.press(b"fix the test\r");
    fixture.wait_for_lines("prompt.jsonl", 1);
    fixture.open_gate("gate");
    terminal.wait_until("the turn ends", |terminal| {
        output_lines(terminal)
            .iter()
            .any(|l| l.starts_with("Done in"))
    });
    wait_for_input_line(&terminal, "> ");

    terminal.press(b"\x1b[A");

    wait_for_input_line(&terminal, "> fix the test");
    quit(&mut terminal);
}

// Scenario: accessibility > Input line > Key of the full screen key map
fn a_key_of_the_full_screen_key_map_does_nothing(version: Version) {
    let fixture = Fixture::in_version(
        version,
        Script::new().handshake(agent()).new_session("s1", None),
    );
    let mut terminal = ready(&fixture);
    let mark = terminal.mark();

    terminal.press(b"\x10");
    terminal.press(b"x");
    wait_for_output(&terminal, "x");

    assert_eq!(terminal.output_since(mark), "x");
    quit(&mut terminal);
}

// Scenario: accessibility > Input of more than one line > Two lines
fn a_backslash_continues_the_input(version: Version) {
    let fixture = Fixture::in_version(version, one_turn(&[]));
    let mut terminal = ready(&fixture);

    terminal.press(b"first\\\r");
    wait_for_input_line(&terminal, "more> ");
    terminal.press(b"second\r");

    let sent = fixture.wait_for_lines("prompt.jsonl", 1);
    assert_eq!(prompt_text(&sent[0]), "first\nsecond");
    assert!(terminal.screen().contents().contains("more> second"));
    fixture.open_gate("gate");
    quit(&mut terminal);
}

// Scenario: accessibility > Input of more than one line > Paste of two lines
fn a_paste_of_two_lines_sends_nothing(version: Version) {
    let fixture = Fixture::in_version(version, one_turn(&[]));
    let mut terminal = ready(&fixture);

    terminal.press(b"\x1b[200~a\nb\x1b[201~");

    wait_for_input_line(&terminal, "more> b");
    assert!(terminal.screen().contents().contains("> a"));
    terminal.press(b"\r");
    let sent = fixture.wait_for_lines("prompt.jsonl", 1);
    assert_eq!(
        prompt_text(&sent[0]),
        "a\nb",
        "the first Enter sends the two lines"
    );
    fixture.open_gate("gate");
    quit(&mut terminal);
}

// Scenario: accessibility > Output during input > Agent writes while the user types
fn output_waits_while_the_user_types(version: Version) {
    let fixture = Fixture::in_version(
        version,
        Script::new()
            .handshake(agent())
            .new_session("s1", None)
            .read_prompt(None)
            .wait_for("chunk")
            .agent_message("s1", "A paragraph.\n\n")
            .then(Step::Touch {
                path: "sent.txt".into(),
            })
            .read_prompt(None)
            .wait_for("gate")
            .end_turn("end_turn"),
    );
    let mut terminal = ready(&fixture);
    terminal.press(b"go\r");
    wait_for_line(&terminal, "Working.");
    terminal.press(b"also");
    wait_for_input_line(&terminal, "> also");

    fixture.open_gate("chunk");
    fixture.wait_for_lines("sent.txt", 1);
    thread::sleep(Duration::from_millis(200));
    assert!(!terminal.output().contains("A paragraph."));

    terminal.press(b"\r");
    wait_for_line(&terminal, "A paragraph.");
}

/// A script that asks for a permission when the file `ask` exists.
fn permission_script() -> Script {
    Script::new()
        .handshake(agent())
        .new_session("s1", None)
        .read_prompt(None)
        .wait_for("ask")
        .request_permission(
            7,
            "s1",
            json!({ "toolCallId": "t1", "title": "Edit src/main.rs" }),
            json!([
                { "optionId": "allow-1", "name": "Allow", "kind": "allow_once" },
                { "optionId": "reject-1", "name": "Reject", "kind": "reject_once" },
            ]),
        )
        .then(Step::Touch {
            path: "asked.txt".into(),
        })
        .wait_for("gate")
}

// Scenario: accessibility > Output during input > Request while the user types
fn a_request_rings_at_once_and_prints_after_the_input(version: Version) {
    let fixture = Fixture::in_version(version, permission_script());
    let mut terminal = ready(&fixture);
    terminal.press(b"go\r");
    wait_for_line(&terminal, "Working.");
    terminal.press(b"also");
    wait_for_input_line(&terminal, "> also");

    fixture.open_gate("ask");

    wait_for_output(&terminal, &BELL.to_string());
    assert!(!terminal.output().contains("Waiting for you."));
    terminal.press(b"\x03");
    wait_for_line(&terminal, "Waiting for you.");
}

// Scenario: accessibility > Mentions and shell commands in the input > Shell command
fn a_shell_command_prints_its_item(version: Version) {
    let fixture = Fixture::in_version(
        version,
        Script::new()
            .handshake(agent())
            .new_session("s1", None)
            .then(Step::Read {
                save: Some("after.jsonl".into()),
            }),
    );
    let mut terminal = ready(&fixture);

    terminal.press(b"!echo hi\r");

    assert_eq!(
        lines_after(&terminal, "Shell: echo hi \u{2014} exit 0", 1),
        ["hi"]
    );
    assert!(
        lines(&fixture.path("after.jsonl")).is_empty(),
        "no prompt goes to the agent"
    );
    quit(&mut terminal);
}

// Scenario: accessibility > Actions as slash commands > Actions without effect
fn actions_without_effect_tell_so(version: Version) {
    let fixture = Fixture::in_version(
        version,
        Script::new().handshake(agent()).new_session("s1", None),
    );
    let mut terminal = ready(&fixture);
    let actions = [
        "app.redraw",
        "app.palette",
        "theme.pick",
        "transcript.detail_toggle",
        "transcript.scroll_up",
        "transcript.scroll_down",
        "transcript.top",
        "transcript.bottom",
        "plan.toggle",
        "prompt.submit",
        "prompt.newline",
        "prompt.stash",
        "prompt.history_search",
        "prompt.accept_suggestion",
        "prompt.expand_paste",
        "prompt.paste_image",
    ];

    for (count, action) in actions.iter().enumerate() {
        terminal.press(format!("/{action}\r").as_bytes());
        terminal.wait_until(
            &format!("{action} tells that it has no effect"),
            |terminal| {
                count_lines(terminal, "Not available in the screen reader mode.") == count + 1
            },
        );
    }
    quit(&mut terminal);
}

// Scenario: accessibility > Actions as slash commands > Send now
fn send_now_takes_the_prompt_as_its_argument(version: Version) {
    let fixture = Fixture::in_version(
        version,
        Script::new()
            .handshake(initialize_result_with_steering(
                Some("fake"),
                Some("Fake Agent"),
            ))
            .new_session("s1", None)
            .read_prompt(None)
            .read_steering(Some("steer.jsonl".into()))
            .steer_outcome("injected")
            .wait_for("gate")
            .end_prompt("end_turn"),
    );
    let mut terminal = ready(&fixture);
    terminal.press(b"go\r");
    wait_for_line(&terminal, "Working.");

    terminal.press(b"/prompt.send_now stop and read the log\r");

    let steer: Value = serde_json::from_str(&fixture.wait_for_lines("steer.jsonl", 1)[0]).unwrap();
    // In v2, the send-now action is a `session/prompt` (acp-v2 > Prompt request of version 2).
    let method = match version {
        Version::V1 => "_session/steering",
        Version::V2 => "session/prompt",
    };
    assert_eq!(steer["method"], method);
    assert_eq!(
        steer["params"]["prompt"][0]["text"],
        "stop and read the log"
    );
    fixture.open_gate("gate");
    quit(&mut terminal);
}

// Scenario: accessibility > Actions as slash commands > Action without a slash name
fn an_action_runs_with_its_id(version: Version) {
    let fixture = Fixture::in_version(
        version,
        Script::new()
            .handshake(agent())
            .new_session("s1", None)
            .new_session("s2", Some("new.jsonl".into())),
    );
    let mut terminal = ready(&fixture);
    terminal.press(b"/new\r");
    // The agent saves the request before it answers: wait until `lott` has
    // the new session.
    terminal.wait_until("the new session is ready", |terminal| {
        count_lines(terminal, "Session ready") == 2
    });
    // The new session `s2` is the visible session.
    terminal.press(b"/session.next\r");

    terminal.wait_until("the next session is visible", |terminal| {
        output_lines(terminal)
            .iter()
            .any(|l| l.starts_with("Session ") && l.ends_with('.'))
    });
    quit(&mut terminal);
}

// Scenario: accessibility > Help and agent commands in the screen reader mode > Help list
fn help_lists_the_actions_with_an_effect(version: Version) {
    let fixture = Fixture::in_version(
        version,
        Script::new().handshake(agent()).new_session("s1", None),
    );
    let mut terminal = ready(&fixture);

    terminal.press(b"/help\r");

    wait_for_line(&terminal, "/cancel Cancel the open form");
    let lines = output_lines(&terminal);
    assert!(lines.iter().any(|l| l.starts_with("/sessions ")));
    assert!(lines.iter().any(|l| l.starts_with("/session.next ")));
    assert!(lines.iter().any(|l| l.starts_with("/commands ")));
    assert!(lines.iter().any(|l| l.starts_with("/full ")));
    assert!(lines.iter().any(|l| l.starts_with("/decline ")));
    assert!(!lines.iter().any(|l| l.contains("app.palette")));
    quit(&mut terminal);
}

// Scenario: accessibility > Help and agent commands in the screen reader mode > Agent commands
fn commands_lists_the_agent_commands(version: Version) {
    let fixture = Fixture::in_version(
        version,
        Script::new()
            .handshake(agent())
            .new_session("s1", None)
            .then(Step::Write {
                line: session_update(
                    "s1",
                    json!({
                        "sessionUpdate": "available_commands_update",
                        "availableCommands": [
                            { "name": "web", "description": "Search the web" },
                        ],
                    }),
                ),
            }),
    );
    let mut terminal = ready(&fixture);
    thread::sleep(Duration::from_millis(200));

    terminal.press(b"/commands\r");

    wait_for_line(&terminal, "/web Search the web");
    quit(&mut terminal);
}

// Scenario: accessibility > End of a form > Cancel command without a form
fn cancel_without_a_form_tells_so(version: Version) {
    let fixture = Fixture::in_version(
        version,
        Script::new().handshake(agent()).new_session("s1", None),
    );
    let mut terminal = ready(&fixture);

    terminal.press(b"/cancel\r");

    wait_for_line(&terminal, "No form is open.");
    quit(&mut terminal);
}

// Scenario: accessibility > Bell > Bell for a request
fn the_bell_rings_once_for_a_request(version: Version) {
    let fixture = Fixture::in_version(version, permission_script());
    let mut terminal = ready(&fixture);
    terminal.press(b"go\r");
    wait_for_line(&terminal, "Working.");

    fixture.open_gate("ask");

    wait_for_line(&terminal, "Waiting for you.");
    thread::sleep(Duration::from_millis(200));
    assert_eq!(terminal.output().matches(BELL).count(), 1);
}

// Scenario: accessibility > Bell > Bell when the agent exits
fn the_bell_rings_once_when_the_agent_exits(version: Version) {
    let fixture = Fixture::in_version(
        version,
        Script::new()
            .handshake(agent())
            .new_session("s1", None)
            .wait_for("gate")
            .then(Step::Exit { status: 1 }),
    );
    let mut terminal = ready(&fixture);

    fixture.open_gate("gate");

    wait_for_line(&terminal, "Agent exited: status 1");
    thread::sleep(Duration::from_millis(200));
    assert_eq!(terminal.output().matches(BELL).count(), 1);
    quit(&mut terminal);
}

// Scenario: accessibility > Bell settings > Bell at the end of a turn
fn the_bell_rings_at_the_end_of_a_turn_with_no_osc(version: Version) {
    let fixture = Fixture::in_version(version, one_turn(&[]));
    let mut terminal = fixture.lott_with_config("[notifications]\nmethod = \"osc9\"\n", true);
    wait_for_ready(&terminal);
    terminal.press(b"go\r");
    wait_for_line(&terminal, "Working.");

    fixture.open_gate("gate");

    wait_for_output(&terminal, &BELL.to_string());
    assert_eq!(terminal.output().matches(BELL).count(), 1);
    assert!(!terminal.output().contains("\x1b]"));
    quit(&mut terminal);
}

// Scenario: accessibility > Bell settings > Bell is off
fn the_events_setting_turns_a_bell_off(version: Version) {
    let fixture = Fixture::in_version(version, one_turn(&[]));
    let mut terminal =
        fixture.lott_with_config("[notifications]\nevents = [\"needs_you\"]\n", true);
    wait_for_ready(&terminal);
    terminal.press(b"go\r");
    wait_for_line(&terminal, "Working.");

    fixture.open_gate("gate");

    terminal.wait_until("the turn ends", |terminal| {
        output_lines(terminal)
            .iter()
            .any(|l| l.starts_with("Done in"))
    });
    assert!(!terminal.output().contains(BELL));
    quit(&mut terminal);
}

// Scenario: accessibility > Interrupt and quit in the screen reader mode > Clear the line
fn ctrl_c_clears_the_line_first(version: Version) {
    let fixture = Fixture::in_version(
        version,
        one_turn(&[]).then(Step::Read {
            save: Some("after.jsonl".into()),
        }),
    );
    let mut terminal = ready(&fixture);
    terminal.press(b"go\r");
    wait_for_line(&terminal, "Working.");
    terminal.press(b"abc");
    wait_for_input_line(&terminal, "> abc");

    terminal.press(b"\x03");

    wait_for_input_line(&terminal, "> ");
    thread::sleep(Duration::from_millis(200));
    assert!(
        lines(&fixture.path("after.jsonl")).is_empty(),
        "no session/cancel"
    );
    fixture.open_gate("gate");
    quit(&mut terminal);
}

// Scenario: accessibility > Interrupt and quit in the screen reader mode > Quit with two keys
fn two_ctrl_c_quit_with_status_0(version: Version) {
    let fixture = Fixture::in_version(
        version,
        Script::new().handshake(agent()).new_session("s1", None),
    );
    let mut terminal = ready(&fixture);

    terminal.press(b"\x03");
    wait_for_line(&terminal, "Press Ctrl+C again to quit.");
    terminal.press(b"\x03");

    let status = terminal.wait_for_exit();
    assert_eq!(status.exit_code(), 0);
}

// Scenario: accessibility > Same behaviour in the two front ends > Same queue rule
fn a_failed_turn_keeps_the_queued_prompt(version: Version) {
    let fixture = Fixture::in_version(
        version,
        Script::new()
            .handshake(agent())
            .new_session("s1", None)
            .read_prompt(None)
            .wait_for("gate")
            .fail_turn(-32603, "boom")
            .then(Step::Read {
                save: Some("after.jsonl".into()),
            }),
    );
    let mut terminal = ready(&fixture);
    terminal.press(b"go\r");
    wait_for_line(&terminal, "Working.");
    terminal.press(b"next\r");
    wait_for_line(&terminal, "Queued. 1 in the queue.");

    fixture.open_gate("gate");

    terminal.wait_until("the turn fails", |terminal| {
        output_lines(terminal)
            .iter()
            .any(|l| l.starts_with("Note (error):"))
    });
    thread::sleep(Duration::from_millis(300));
    assert!(
        lines(&fixture.path("after.jsonl")).is_empty(),
        "the queue waits"
    );
    terminal.press(b"\x03\x03");
    terminal.wait_for_exit();
}

// Scenario: accessibility > Tool calls in the screen reader mode > Completed tool call
// Scenario: accessibility > Tool calls in the screen reader mode > Failed tool call
fn the_tool_call_lines_print_the_final_status(version: Version) {
    let fixture = Fixture::in_version(
        version,
        Script::new()
            .handshake(agent())
            .new_session("s1", None)
            .read_prompt(None)
            .tool_call("s1", "t1", "Read src/main.rs", "pending")
            .tool_call_update("s1", "t1", json!({ "status": "in_progress" }))
            .tool_call_update("s1", "t1", json!({ "status": "completed" }))
            .tool_call("s1", "t2", "cargo test", "in_progress")
            .tool_call_update(
                "s1",
                "t2",
                json!({
                    "status": "failed",
                    "content": [{
                        "type": "content",
                        "content": { "type": "text", "text": "error: 2 tests failed" },
                    }],
                }),
            )
            .wait_for("gate")
            .end_turn("end_turn"),
    );
    let mut terminal = ready(&fixture);
    terminal.press(b"go\r");

    wait_for_line(&terminal, "Tool: cargo test \u{2014} failed");
    assert_eq!(
        count_lines(&terminal, "Tool: Read src/main.rs \u{2014} completed"),
        1
    );
    assert!(
        !terminal
            .output()
            .contains("Read src/main.rs \u{2014} in progress")
    );
    assert_eq!(
        lines_after(&terminal, "Tool: cargo test \u{2014} failed", 1),
        ["error: 2 tests failed"]
    );
    fixture.open_gate("gate");
    quit(&mut terminal);
}

/// A script that asks for a permission for the tool call `t1`, with a diff of
/// `old` and `new`, and saves each message of `lott` after it to `saved`.
fn diff_request(old: &str, new: &str, reads: usize) -> Script {
    let mut script = Script::new()
        .handshake(agent())
        .new_session("s1", None)
        .read_prompt(None)
        .tool_call("s1", "t1", "Edit src/main.rs", "pending")
        .tool_call_update(
            "s1",
            "t1",
            json!({
                "kind": "edit",
                "content": [{
                    "type": "diff",
                    "path": "src/main.rs",
                    "oldText": old,
                    "newText": new,
                }],
            }),
        )
        .request_permission(
            7,
            "s1",
            json!({ "toolCallId": "t1", "title": "Edit src/main.rs" }),
            json!([
                { "optionId": "allow-1", "name": "Allow", "kind": "allow_once" },
                { "optionId": "reject-1", "name": "Reject", "kind": "reject_once" },
            ]),
        );
    for _ in 0..reads {
        script = script.read_line(Some("saved.jsonl".into()));
    }
    script
}

fn saved(fixture: &Fixture, count: usize) -> Vec<Value> {
    fixture
        .wait_for_lines("saved.jsonl", count)
        .iter()
        .map(|line| serde_json::from_str(line).expect("a message is JSON"))
        .collect()
}

// Scenario: accessibility > Permission requests in the screen reader mode > Request with a diff
fn a_request_prints_its_title_diff_and_options(version: Version) {
    let fixture = Fixture::in_version(version, diff_request("one\ntwo\n", "one\nTWO\nthree\n", 0));
    let terminal = ready(&fixture);
    let mut terminal = terminal;
    terminal.press(b"go\r");

    wait_for_line(&terminal, "Select with a number, then Enter. 0 cancels.");
    let title = place_of(&terminal, "Edit src/main.rs");
    let lines = output_lines(&terminal);
    assert_eq!(
        lines[title + 1..title + 7],
        [
            "src/main.rs",
            "-two",
            "+TWO",
            "+three",
            "1. Allow",
            "2. Reject",
        ]
    );
    assert!(lines.contains(&"Waiting for you.".to_owned()));
    wait_for_input_line(&terminal, "Number: ");
    terminal.press(b"1\r");
    wait_for_input_line(&terminal, "> ");
}

// Scenario: accessibility > Permission requests in the screen reader mode > Long diff
fn a_long_diff_is_cut(version: Version) {
    let new: String = (1..=100).map(|n| format!("line {n}\n")).collect();
    let fixture = Fixture::in_version(version, diff_request("", &new, 0));
    let mut terminal = ready(&fixture);
    terminal.press(b"go\r");

    wait_for_line(&terminal, "60 more lines. /full prints all.");
    let path = place_of(&terminal, "src/main.rs");
    let lines = output_lines(&terminal);
    assert_eq!(lines[path + 1], "+line 1");
    assert_eq!(lines[path + 40], "+line 40");
    assert_eq!(lines[path + 41], "60 more lines. /full prints all.");
}

// Scenario: accessibility > Permission requests in the screen reader mode > Cancel a request
fn zero_cancels_the_request_and_the_turn(version: Version) {
    let fixture = Fixture::in_version(version, diff_request("a\n", "b\n", 2));
    let mut terminal = ready(&fixture);
    terminal.press(b"go\r");
    wait_for_input_line(&terminal, "Number: ");

    terminal.press(b"0\r");

    let lines = saved(&fixture, 2);
    let cancel = lines
        .iter()
        .find(|line| line["method"] == "session/cancel")
        .expect("lott sends session/cancel");
    assert_eq!(cancel["params"]["sessionId"], "s1");
    let response = lines
        .iter()
        .find(|line| line["id"] == 7)
        .expect("lott answers the request");
    assert_eq!(
        response["result"],
        json!({ "outcome": { "outcome": "cancelled" } })
    );
}

// Scenario: accessibility > Input while a request waits > Text in place of a number
fn text_in_place_of_a_number_is_no_prompt(version: Version) {
    let fixture = Fixture::in_version(version, diff_request("a\n", "b\n", 1));
    let mut terminal = ready(&fixture);
    terminal.press(b"go\r");
    wait_for_input_line(&terminal, "Number: ");

    terminal.press(b"yes\r");

    wait_for_line(&terminal, "Enter a number from 0 to 2.");
    thread::sleep(Duration::from_millis(200));
    assert!(
        lines(&fixture.path("saved.jsonl")).is_empty(),
        "no message to the agent"
    );
    assert!(!terminal.output().contains("Queued"));
    wait_for_input_line(&terminal, "Number: ");
    terminal.press(b"1\r");
    let response = &saved(&fixture, 1)[0];
    assert_eq!(response["id"], 7, "the request was still open");
}

// Scenario: accessibility > Input while a request waits > Slash command during a request
fn a_slash_command_runs_while_a_request_waits(version: Version) {
    let fixture = Fixture::in_version(version, diff_request("a\n", "b\n", 1));
    let mut terminal = ready(&fixture);
    terminal.press(b"go\r");
    wait_for_input_line(&terminal, "Number: ");

    terminal.press(b"/status\r");

    wait_for_line(&terminal, "Agent: Fake Agent");
    wait_for_line(&terminal, "Queue: 0 prompts");
    wait_for_input_line(&terminal, "Number: ");
    terminal.press(b"2\r");
    let response = &saved(&fixture, 1)[0];
    assert_eq!(
        response["result"],
        json!({ "outcome": { "outcome": "selected", "optionId": "reject-1" } })
    );
}

// Scenario: accessibility > Same behaviour in the two front ends > Same permission answer
fn the_two_front_ends_send_the_same_answer(version: Version) {
    let reader = Fixture::in_version(version, diff_request("a\n", "b\n", 1));
    let mut terminal = ready(&reader);
    terminal.press(b"go\r");
    wait_for_input_line(&terminal, "Number: ");
    terminal.press(b"1\r");
    let from_reader = saved(&reader, 1).remove(0);

    let full = Fixture::in_version(version, diff_request("a\n", "b\n", 1));
    let agent = full.path("bin/fake-agent");
    let mut command = full.command(&["--".as_ref(), agent.as_os_str()]);
    command.env("TERM", "xterm-256color");
    let mut terminal = Terminal::start(command);
    terminal.wait_until("the session is ready", |terminal| {
        let screen = terminal.screen().contents();
        screen.contains("Fake Agent") && !screen.contains("Starting session")
    });
    terminal.press(b"go\r");
    terminal.wait_until("the dialog shows", |terminal| {
        terminal.screen().contents().contains("Edit src/main.rs")
    });
    // The key guard of the dialog.
    thread::sleep(Duration::from_millis(600));
    terminal.press(b"1");
    let from_full = saved(&full, 1).remove(0);

    assert_eq!(
        from_reader["result"],
        json!({ "outcome": { "outcome": "selected", "optionId": "allow-1" } })
    );
    assert_eq!(from_reader, from_full);
}

// Scenario: accessibility > Interrupt and quit in the screen reader mode > Interrupt a command before the line
fn ctrl_c_interrupts_a_command_and_keeps_the_line(version: Version) {
    let fixture = Fixture::in_version(
        version,
        Script::new().handshake(agent()).new_session("s1", None),
    );
    let mut terminal = ready(&fixture);
    terminal.press(b"!trap 'echo caught; exit 3' INT; touch started; sleep 60 & wait\r");
    terminal.wait_until("the command runs", |_| fixture.path("started").exists());
    terminal.press(b"abc");
    wait_for_input_line(&terminal, "> abc");

    terminal.press(b"\x03");

    // The shell of the command got `SIGINT`: its trap ends it with status 3.
    // The item waits while the line has text.
    thread::sleep(Duration::from_millis(300));
    wait_for_input_line(&terminal, "> abc");
    assert_eq!(count_lines(&terminal, "caught"), 0);
    terminal.press(b"\x03");
    terminal.wait_until("the item of the command prints", |terminal| {
        output_lines(terminal)
            .iter()
            .any(|l| l.starts_with("Shell: trap") && l.ends_with("\u{2014} exit 3"))
    });
    wait_for_line(&terminal, "caught");
    quit(&mut terminal);
}

/// Wait until the input line asks for a number of a menu.
fn wait_for_number(terminal: &Terminal) {
    wait_for_input_line(terminal, "Number: ");
}

/// The lines after the output position `mark`.
fn lines_since(terminal: &Terminal, mark: usize) -> Vec<String> {
    terminal
        .output_since(mark)
        .split("\r\n")
        .map(|line| line.rsplit('\r').next().unwrap_or_default().to_owned())
        .collect()
}

/// The number of the choice whose text starts with `text`.
fn choice_number(terminal: &Terminal, text: &str) -> String {
    output_lines(terminal)
        .iter()
        .rev()
        .find_map(|line| {
            let (number, rest) = line.split_once(". ")?;
            (number.parse::<usize>().is_ok() && rest.starts_with(text)).then(|| number.to_owned())
        })
        .unwrap_or_else(|| panic!("a choice {text:?}"))
}

/// A select option of the category `mode` with the values `default` and `plan`.
fn mode_option() -> Value {
    json!({
        "id": "mode",
        "name": "Mode",
        "category": "mode",
        "type": "select",
        "currentValue": "default",
        "options": [
            { "value": "default", "name": "default" },
            { "value": "plan", "name": "plan" }
        ]
    })
}

/// A session with the modes `default` and `plan`. The agent saves the next
/// message of `lott` to `saved.jsonl`.
fn mode_script() -> Script {
    Script::new()
        .handshake(agent())
        .new_session_with(
            json!({ "sessionId": "s1", "configOptions": [mode_option()] }),
            None,
        )
        .read_line(Some("saved.jsonl".into()))
}

// Scenario: accessibility > Menus > Mode picker
fn the_mode_menu_selects_and_cancels(version: Version) {
    let fixture = Fixture::in_version(version, mode_script());
    let mut terminal = ready(&fixture);

    terminal.press(b"/mode\r");

    wait_for_line(&terminal, "Select with a number, then Enter. 0 cancels.");
    assert_eq!(count_lines(&terminal, "1. default"), 1);
    assert_eq!(count_lines(&terminal, "2. plan"), 1);
    wait_for_number(&terminal);
    terminal.press(b"2\r");
    let request = &saved(&fixture, 1)[0];
    assert_eq!(request["method"], "session/set_config_option");
    assert_eq!(request["params"]["value"], "plan");
    wait_for_input_line(&terminal, "> ");
}

// Scenario: accessibility > Menus > Number that is not in the menu
fn a_number_outside_the_menu_asks_again(version: Version) {
    let fixture = Fixture::in_version(version, mode_script());
    let mut terminal = ready(&fixture);
    terminal.press(b"/mode\r");
    wait_for_number(&terminal);

    terminal.press(b"7\r");

    wait_for_line(&terminal, "Enter a number from 0 to 2.");
    wait_for_number(&terminal);
    terminal.press(b"2\r");
    assert_eq!(
        saved(&fixture, 1)[0]["params"]["value"],
        "plan",
        "the menu stayed open"
    );
}

// Scenario: accessibility > Menus > Cancel a menu
fn zero_cancels_a_menu(version: Version) {
    let fixture = Fixture::in_version(version, mode_script());
    let mut terminal = ready(&fixture);
    terminal.press(b"/mode\r");
    wait_for_number(&terminal);

    terminal.press(b"0\r");

    wait_for_input_line(&terminal, "> ");
    // A command after the menu: its lines prove that the answer `0` ran.
    terminal.press(b"/log\r");
    wait_for_line(&terminal, "No log file. Start lott with --log <file>.");
    assert!(
        lines(&fixture.path("saved.jsonl")).is_empty(),
        "no request to the agent"
    );
}

/// An agent that lists its sessions, with the session `s1` named `title`.
fn listing_agent(title: &str, stored: Value) -> Script {
    let mut result = initialize_result_with(session_capabilities(true, &["list"]));
    result["agentInfo"] = json!({ "name": "fake", "title": "Fake Agent", "version": "0.0.0" });
    Script::new()
        .handshake(result)
        .new_session("s1", None)
        .then(Step::Write {
            line: session_info_update("s1", Some(Some(title)), None),
        })
        .list_sessions(stored, None, None)
}

/// `count` stored sessions in the directory of the fixture.
fn stored_sessions(fixture_dir: &Path, titles: &[String]) -> Value {
    let cwd = fixture_dir.to_string_lossy().into_owned();
    Value::Array(
        titles
            .iter()
            .enumerate()
            .map(|(n, title)| {
                json!({
                    "sessionId": format!("old{n}"),
                    "cwd": cwd,
                    "title": title,
                    "updatedAt": "2026-12-06T09:00:00Z",
                })
            })
            .collect(),
    )
}

/// A fixture with an agent that lists the sessions `titles`.
fn listing_fixture(version: Version, title: &str, titles: &[String], more: Script) -> Fixture {
    let fixture = Fixture::in_version(version, Script::new());
    let stored = stored_sessions(fixture.dir.path(), titles);
    let mut script = listing_agent(title, stored);
    script.0.extend(more.0);
    script.write_to(&fixture.path("script.json"));
    fixture
}

// Scenario: accessibility > Long menus and row actions > Session list of 45 rows
fn a_long_menu_prints_twenty_choices_at_a_time(version: Version) {
    let titles: Vec<String> = (1..=44).map(|n| format!("Task {n:02}")).collect();
    let fixture = listing_fixture(version, "Live task", &titles, Script::new());
    let mut terminal = ready(&fixture);

    terminal.press(b"/sessions\r");

    wait_for_line(&terminal, "25 more. Press Enter for more.");
    let first = output_lines(&terminal);
    assert!(first.iter().any(|l| l.starts_with("1. ")));
    assert!(first.iter().any(|l| l.starts_with("20. ")));
    assert!(!first.iter().any(|l| l.starts_with("21. ")));
    let mark = terminal.mark();
    wait_for_number(&terminal);
    terminal.press(b"\r");
    wait_for_line(&terminal, "5 more. Press Enter for more.");
    let next = lines_since(&terminal, mark);
    for number in 21..=40 {
        assert!(
            next.iter().any(|l| l.starts_with(&format!("{number}. "))),
            "{number} in {next:?}"
        );
    }
    assert!(!next.iter().any(|l| l.starts_with("20. ")));
}

// Scenario: accessibility > Long menus and row actions > Filter a menu
fn a_text_filters_the_session_menu(version: Version) {
    let fixture = listing_fixture(
        version,
        "Port race",
        &["Fix docs".to_owned()],
        Script::new(),
    );
    let mut terminal = ready(&fixture);
    terminal.press(b"/sessions\r");
    terminal.wait_until("the stored session shows", |terminal| {
        output_lines(terminal)
            .iter()
            .any(|l| l.contains(". Fix docs"))
    });
    wait_for_number(&terminal);
    let mark = terminal.mark();

    terminal.press(b"port\r");

    terminal.wait_until("a new menu prints", |terminal| {
        lines_since(terminal, mark)
            .iter()
            .any(|l| l == "Select with a number, then Enter. 0 cancels.")
    });
    let menu = lines_since(&terminal, mark);
    assert!(
        menu.iter().any(|l| l.starts_with("1. Port race")),
        "{menu:?}"
    );
    assert!(!menu.iter().any(|l| l.contains("Fix docs")), "{menu:?}");
}

// Scenario: accessibility > Long menus and row actions > Actions of a queued prompt
fn a_queued_prompt_has_a_menu_of_actions(version: Version) {
    let fixture = Fixture::in_version(version, one_turn(&[]));
    let mut terminal = ready(&fixture);
    terminal.press(b"go\r");
    wait_for_line(&terminal, "Working.");
    terminal.press(b"first\r");
    wait_for_line(&terminal, "Queued. 1 in the queue.");
    terminal.press(b"second\r");
    wait_for_line(&terminal, "Queued. 2 in the queue.");

    terminal.press(b"/queue\r");
    wait_for_line(&terminal, "2. Queued 2: second");
    wait_for_number(&terminal);
    terminal.press(b"2\r");

    assert_eq!(
        lines_after(&terminal, "Actions of: Queued 2: second", 4),
        ["1. Edit", "2. Remove", "3. Move up", "4. Move down"]
    );
    wait_for_number(&terminal);
    terminal.press(b"2\r");
    terminal.wait_until("the queue has one prompt", |terminal| {
        output_lines(terminal)
            .iter()
            .filter(|l| l.starts_with("1. Queued 1: first"))
            .count()
            == 2
    });
    assert!(count_lines(&terminal, "2. Queued 2: second") == 1);
}

// Scenario: accessibility > Change of the visible session > Switch to a session with a request
// Scenario: accessibility > Sessions in the screen reader mode > Other session needs the user
fn a_switch_prints_the_waiting_request(version: Version) {
    let script = Script::new()
        .handshake(agent())
        .new_session("s1", None)
        .new_session("s2", Some("new.jsonl".into()))
        .then(Step::Write {
            line: session_info_update("s2", Some(Some("Port race")), None),
        })
        .wait_for("ask")
        .request_permission(
            7,
            "s2",
            json!({ "toolCallId": "t1", "title": "Edit src/main.rs" }),
            json!([
                { "optionId": "allow-1", "name": "Allow", "kind": "allow_once" },
                { "optionId": "reject-1", "name": "Reject", "kind": "reject_once" },
            ]),
        );
    // In v2, each agent with sessions lists them (acp-v2 > Capabilities of
    // version 2). So `/sessions` sends `session/list`, and the agent answers it.
    let script = match version {
        Version::V1 => script,
        Version::V2 => script.list_sessions(json!([]), None, None),
    };
    let fixture = Fixture::in_version(version, script.read_line(Some("saved.jsonl".into())));
    let mut terminal = ready(&fixture);
    terminal.press(b"/new\r");
    // The agent saves the request before it answers: wait until `lott` has
    // the new session.
    terminal.wait_until("the new session is ready", |terminal| {
        count_lines(terminal, "Session ready") == 2
    });
    terminal.press(b"/session.next\r");
    wait_for_line(&terminal, "Session New session.");

    fixture.open_gate("ask");
    wait_for_line(&terminal, "Session Port race needs you.");
    assert!(
        !terminal.output().contains("1. Allow"),
        "no menu for the other session"
    );
    terminal.press(b"/sessions\r");
    terminal.wait_until("the session menu shows", |terminal| {
        output_lines(terminal)
            .iter()
            .any(|l| l.contains(". Port race"))
    });
    wait_for_number(&terminal);
    let number = choice_number(&terminal, "Port race");
    let mark = terminal.mark();
    terminal.press(format!("{number}\r").as_bytes());

    wait_for_line(&terminal, "2. Reject");
    let after = lines_since(&terminal, mark);
    let switch = after
        .iter()
        .position(|l| l == "Session Port race.")
        .expect("the line");
    let title = after
        .iter()
        .position(|l| l == "Edit src/main.rs")
        .expect("the menu");
    assert!(switch < title, "{after:?}");
    wait_for_number(&terminal);
    terminal.press(b"1\r");
    assert_eq!(saved(&fixture, 1)[0]["id"], 7);
}

// Scenario: accessibility > Change of the visible session > Stored session with a long history
fn a_stored_session_prints_from_its_last_user_message(version: Version) {
    let mut replay = Script::new().then(Step::Read {
        save: Some("load.jsonl".into()),
    });
    for n in 1..=27 {
        replay = replay.then(Step::Write {
            line: tool_call("old0", &format!("t{n}"), &format!("Step {n}"), "completed"),
        });
    }
    replay = replay
        .then(Step::Write {
            line: user_message_chunk("old0", "Fix the race"),
        })
        .then(Step::Write {
            line: tool_call("old0", "t28", "Read a.rs", "completed"),
        })
        .agent_message("old0", "Done.")
        .then(Step::Respond { result: json!({}) });
    let fixture = listing_fixture(version, "Live task", &["Old work".to_owned()], replay);
    let mut terminal = ready(&fixture);
    terminal.press(b"/sessions\r");
    terminal.wait_until("the stored session shows", |terminal| {
        output_lines(terminal)
            .iter()
            .any(|l| l.contains(". Old work"))
    });
    wait_for_number(&terminal);
    let number = choice_number(&terminal, "Old work");
    let mark = terminal.mark();

    terminal.press(format!("{number}\r").as_bytes());

    let load: Value = serde_json::from_str(&fixture.wait_for_lines("load.jsonl", 1)[0]).unwrap();
    // In v2, a stored session opens with `session/resume` (acp-v2 > Open a stored session with a replay).
    let method = match version {
        Version::V1 => "session/load",
        Version::V2 => "session/resume",
    };
    assert_eq!(load["method"], method);
    wait_for_line(&terminal, "Done.");
    let after: Vec<String> = lines_since(&terminal, mark)
        .into_iter()
        .filter(|l| !l.is_empty())
        .collect();
    let count = after
        .iter()
        .position(|l| l == "27 earlier items. /transcript prints all.")
        .unwrap_or_else(|| panic!("the count line in {after:?}"));
    assert_eq!(
        after[count + 1..count + 6],
        [
            "You:",
            "Fix the race",
            "Tool: Read a.rs \u{2014} completed",
            "Agent:",
            "Done."
        ]
    );
    assert!(!after.iter().any(|l| l.contains("Step 1 ")));
}

/// A form with the required text field `Name` and the choice field
/// `Colour`, with `red` and `blue` and the default `blue`.
fn form_script(reads: usize) -> Script {
    let mut script = Script::new()
        .handshake(agent())
        .new_session("s1", None)
        .read_prompt(None)
        .request_form(
            7,
            "s1",
            "Who are you?",
            json!({
                "type": "object",
                "properties": {
                    "name": { "type": "string", "title": "Name" },
                    "colour": {
                        "type": "string",
                        "title": "Colour",
                        "enum": ["red", "blue"],
                        "default": "blue",
                    },
                },
                "required": ["name"],
            }),
        );
    for _ in 0..reads {
        script = script.read_line(Some("saved.jsonl".into()));
    }
    script
}

/// Start a turn and wait for the first field of the form.
fn form_ready(fixture: &Fixture) -> Terminal {
    let mut terminal = ready(fixture);
    terminal.press(b"go\r");
    wait_for_line(&terminal, "Name");
    wait_for_input_line(&terminal, "Answer: ");
    terminal
}

// Scenario: accessibility > Forms in the screen reader mode > Two fields
fn a_form_asks_one_field_at_a_time(version: Version) {
    let fixture = Fixture::in_version(version, form_script(1));
    let mut terminal = form_ready(&fixture);
    assert_eq!(
        output_lines(&terminal)[place_of(&terminal, "Name") + 1],
        "(required)"
    );
    assert!(!terminal.output().contains("Colour"));

    terminal.press(b"Ada\r");

    wait_for_line(&terminal, "2. blue");
    let colour = place_of(&terminal, "Colour");
    assert_eq!(
        output_lines(&terminal)[colour + 1..colour + 4],
        ["Default: blue", "1. red", "2. blue"]
    );
    wait_for_input_line(&terminal, "Answer: ");
    terminal.press(b"\r");
    let response = &saved(&fixture, 1)[0];
    assert_eq!(
        response["result"],
        json!({ "action": "accept", "content": { "name": "Ada", "colour": "blue" } })
    );
}

// Scenario: accessibility > Form answer that is not valid > Required field with an empty answer
fn an_empty_answer_to_a_required_field_asks_again(version: Version) {
    let fixture = Fixture::in_version(version, form_script(1));
    let mut terminal = form_ready(&fixture);

    terminal.press(b"\r");

    wait_for_line(&terminal, "This field is required.");
    terminal.wait_until("the form asks Name again", |terminal| {
        count_lines(terminal, "Name") == 2
    });
    assert!(!terminal.output().contains("Colour"));
}

// Scenario: accessibility > Form answer that is not valid > Number that is not a choice
fn a_number_that_is_no_choice_asks_again(version: Version) {
    let fixture = Fixture::in_version(version, form_script(1));
    let mut terminal = form_ready(&fixture);
    terminal.press(b"Ada\r");
    wait_for_line(&terminal, "2. blue");
    wait_for_input_line(&terminal, "Answer: ");

    terminal.press(b"5\r");

    wait_for_line(&terminal, "Enter a number from 1 to 2.");
    thread::sleep(Duration::from_millis(200));
    assert!(
        lines(&fixture.path("saved.jsonl")).is_empty(),
        "no answer to the agent"
    );
    terminal.press(b"1\r");
    assert_eq!(saved(&fixture, 1)[0]["result"]["content"]["colour"], "red");
}

// Scenario: accessibility > End of a form > Decline a form
fn decline_ends_the_form(version: Version) {
    let fixture = Fixture::in_version(version, form_script(1));
    let mut terminal = form_ready(&fixture);
    terminal.press(b"Ada\r");
    wait_for_line(&terminal, "2. blue");
    wait_for_input_line(&terminal, "Answer: ");

    terminal.press(b"/decline\r");

    let response = &saved(&fixture, 1)[0];
    assert_eq!(response["result"], json!({ "action": "decline" }));
    wait_for_input_line(&terminal, "> ");
    assert_eq!(count_lines(&terminal, "Colour"), 1, "no more fields");
}

// Scenario: accessibility > End of a form > Two choices
fn a_field_takes_more_than_one_number(version: Version) {
    let fixture = Fixture::in_version(
        version,
        Script::new()
            .handshake(agent())
            .new_session("s1", None)
            .read_prompt(None)
            .request_form(
                7,
                "s1",
                "Which tags?",
                json!({
                    "type": "object",
                    "properties": {
                        "tags": {
                            "type": "array",
                            "title": "Tags",
                            "items": { "type": "string", "enum": ["a", "b", "c"] },
                        },
                    },
                }),
            )
            .read_line(Some("saved.jsonl".into())),
    );
    let mut terminal = ready(&fixture);
    terminal.press(b"go\r");
    wait_for_line(&terminal, "3. c");
    wait_for_input_line(&terminal, "Answer: ");

    terminal.press(b"1 3\r");

    let response = &saved(&fixture, 1)[0];
    assert_eq!(
        response["result"],
        json!({ "action": "accept", "content": { "tags": ["a", "c"] } })
    );
}

// Scenario: accessibility > Mentions and shell commands in the input > Mention of a file
fn a_mention_of_a_file_goes_to_the_prompt(version: Version) {
    let fixture = Fixture::in_version(version, one_turn(&[]));
    std::fs::create_dir(fixture.path("src")).unwrap();
    std::fs::write(fixture.path("src/main.rs"), "fn main() {}\n").unwrap();
    let mut terminal = ready(&fixture);

    terminal.press(b"explain @src/main.rs and @nothing\r");

    let line = &fixture.wait_for_lines("prompt.jsonl", 1)[0];
    let request: Value = serde_json::from_str(line).unwrap();
    let blocks = request["params"]["prompt"].as_array().expect("blocks");
    let mention = blocks
        .iter()
        .find(|block| block["type"] != "text")
        .unwrap_or_else(|| panic!("a mention in {blocks:?}"));
    let uri = mention["uri"]
        .as_str()
        .or_else(|| mention["resource"]["uri"].as_str())
        .expect("a URI");
    assert!(uri.ends_with("src/main.rs"), "{uri}");
    let text: String = blocks
        .iter()
        .filter_map(|block| block["text"].as_str())
        .collect();
    assert!(text.contains("@nothing"), "{text:?}");
    assert!(!text.contains("@src/main.rs"), "{text:?}");
    fixture.open_gate("gate");
    quit(&mut terminal);
}

// Scenario: status-line > No footer in the screen reader mode > Screen reader mode
fn the_mode_draws_no_footer_for_a_usage_update(version: Version) {
    let usage = session_update(
        "s1",
        json!({ "sessionUpdate": "usage_update", "used": 50000, "size": 200000 }),
    );
    let message = agent_message_chunk("s1", "Context is in use.");
    let fixture = Fixture::in_version(version, one_turn(&[usage, message]));
    let mut terminal = ready(&fixture);
    terminal.press(b"go\r");
    fixture.wait_for_lines("prompt.jsonl", 1);
    fixture.open_gate("gate");

    // The agent sent the usage before the message, so `lott` applied it.
    wait_for_line(&terminal, "Context is in use.");
    terminal.wait_until("the turn ends", |terminal| {
        output_lines(terminal)
            .iter()
            .any(|l| l.starts_with("Done in"))
    });

    let lines = output_lines(&terminal);
    assert!(!lines.iter().any(|l| l.contains("ctx 25%")), "{lines:?}");
    assert!(
        !lines
            .iter()
            .any(|l| l.contains("? help · / commands · @ files")),
        "{lines:?}"
    );
    quit(&mut terminal);
}
