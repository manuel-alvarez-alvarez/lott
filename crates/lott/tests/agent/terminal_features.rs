//! The terminal features of the capability `terminal-integration` (task
//! 11.2): the notifications, the title, the progress, the program status,
//! the clipboard and the mouse. They run on the `lott` binary in a
//! pseudo-terminal, with the fake agent.
//!
//! This test binary is also the fake agent. When the script variable is set,
//! `main` runs the script of the fake agent in place of the tests.

// Other test files use the parts of the module that this file does not use.

use std::ffi::OsStr;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use crate::common::{
    LEAVE_ALTERNATE_SCREEN, QUIT, Terminal, Version, VersionTest, flowing_text, in_both_versions,
    in_v1_only,
};
use libtest_mimic::Trial;
use lott_fake_agent::{
    SCRIPT_VARIABLE, Script, Step, agent_message_chunk, initialize_result,
    initialize_result_with_auth, permission_request, request, session_info_update,
};
use serde_json::json;

/// The answer of a terminal that has no feature but the device attributes.
const DEVICE_ATTRIBUTES: &[u8] = b"\x1b[?62;c";
/// The answer of a terminal that has the program status protocol.
const WITH_PROGRAM_STATUS: &[u8] = b"\x1b]7501;?\x1b\\\x1b[?62;c";
const FOCUS_OUT: &[u8] = b"\x1b[O";
const ENTER: &[u8] = b"\r";
const ESCAPE: &[u8] = b"\x1b";

/// The trials of this module.
pub fn trials() -> Vec<Trial> {
    // Each test starts the fake agent. It runs in ACP v1 and in ACP v2.
    let tests: &[VersionTest] = &[
        (
            "wheel_steps_in_one_write_give_few_frames",
            wheel_steps_in_one_write_give_few_frames,
        ),
        (
            "a_click_after_a_wheel_step_hits_the_scrolled_row",
            a_click_after_a_wheel_step_hits_the_scrolled_row,
        ),
        (
            "a_key_after_wheel_steps_in_one_write_reaches_the_draft",
            a_key_after_wheel_steps_in_one_write_reaches_the_draft,
        ),
        (
            "steps_past_the_top_are_not_kept",
            steps_past_the_top_are_not_kept,
        ),
        (
            "a_change_of_direction_in_one_write_adds_each_step",
            a_change_of_direction_in_one_write_adds_each_step,
        ),
        (
            "steps_past_the_end_follow_the_end",
            steps_past_the_end_follow_the_end,
        ),
        (
            "one_step_after_a_quiet_time_draws",
            one_step_after_a_quiet_time_draws,
        ),
        (
            "steps_with_short_times_give_one_frame_for_each_16_ms",
            steps_with_short_times_give_one_frame_for_each_16_ms,
        ),
        (
            "steps_with_no_pause_still_give_frames",
            steps_with_no_pause_still_give_frames,
        ),
        (
            "the_end_of_a_turn_sends_one_notification",
            the_end_of_a_turn_sends_one_notification,
        ),
        ("the_event_table_has_each_row", the_event_table_has_each_row),
        (
            "an_event_that_is_off_sends_nothing",
            an_event_that_is_off_sends_nothing,
        ),
        (
            "an_interrupt_by_the_user_sends_nothing",
            an_interrupt_by_the_user_sends_nothing,
        ),
        (
            "unfocused_notifications_follow_the_focus_reports",
            unfocused_notifications_follow_the_focus_reports,
        ),
        ("each_method_has_its_bytes", each_method_has_its_bytes),
        (
            "the_automatic_method_follows_term_program",
            the_automatic_method_follows_term_program,
        ),
        (
            "the_message_has_100_characters_and_no_separator",
            the_message_has_100_characters_and_no_separator,
        ),
        (
            "a_title_with_an_escape_character_is_safe",
            a_title_with_an_escape_character_is_safe,
        ),
        (
            "the_title_is_saved_set_and_restored",
            the_title_is_saved_set_and_restored,
        ),
        (
            "the_title_follows_the_session",
            the_title_follows_the_session,
        ),
        ("title_off_writes_no_title", title_off_writes_no_title),
        (
            "the_title_is_not_wrapped_inside_tmux",
            the_title_is_not_wrapped_inside_tmux,
        ),
        (
            "a_notification_inside_tmux_is_wrapped",
            a_notification_inside_tmux_is_wrapped,
        ),
        (
            "progress_repeats_each_10_seconds",
            progress_repeats_each_10_seconds,
        ),
        ("progress_off_writes_nothing", progress_off_writes_nothing),
        (
            "two_running_sessions_keep_the_progress",
            two_running_sessions_keep_the_progress,
        ),
        (
            "the_program_status_follows_the_state",
            the_program_status_follows_the_state,
        ),
        ("blocked_wins_over_working", blocked_wins_over_working),
        (
            "no_program_status_without_support_or_with_the_setting_off",
            no_program_status_without_support_or_with_the_setting_off,
        ),
        (
            "the_automatic_clipboard_path_over_ssh_is_the_terminal",
            the_automatic_clipboard_path_over_ssh_is_the_terminal,
        ),
        (
            "the_automatic_clipboard_path_on_a_local_system_is_the_program",
            the_automatic_clipboard_path_on_a_local_system_is_the_program,
        ),
        (
            "the_clipboard_program_is_the_first_of_the_list",
            the_clipboard_program_is_the_first_of_the_list,
        ),
        (
            "native_without_a_program_shows_a_message",
            native_without_a_program_shows_a_message,
        ),
        (
            "the_terminal_clipboard_gets_base64_in_an_osc_52_sequence",
            the_terminal_clipboard_gets_base64_in_an_osc_52_sequence,
        ),
        (
            "a_text_over_the_limit_is_not_written",
            a_text_over_the_limit_is_not_written,
        ),
        (
            "the_message_after_a_copy_names_the_path",
            the_message_after_a_copy_names_the_path,
        ),
        (
            "a_failed_clipboard_program_shows_no_copied_message",
            a_failed_clipboard_program_shows_no_copied_message,
        ),
        (
            "lott_never_queries_the_clipboard",
            lott_never_queries_the_clipboard,
        ),
        (
            "the_terminal_goes_to_the_editor_and_comes_back",
            the_terminal_goes_to_the_editor_and_comes_back,
        ),
        (
            "a_link_is_an_osc_8_hyperlink_with_the_setting_on",
            a_link_is_an_osc_8_hyperlink_with_the_setting_on,
        ),
        (
            "the_automatic_value_follows_the_probe_answers",
            the_automatic_value_follows_the_probe_answers,
        ),
        (
            "a_wrapped_link_has_the_same_id_on_each_row",
            a_wrapped_link_has_the_same_id_on_each_row,
        ),
        (
            "mouse_off_asks_for_no_events_and_ignores_them",
            mouse_off_asks_for_no_events_and_ignores_them,
        ),
        (
            "a_click_with_the_wheel_setting_does_not_open_a_tool_call",
            a_click_with_the_wheel_setting_does_not_open_a_tool_call,
        ),
        (
            "the_click_table_has_its_effects",
            the_click_table_has_its_effects,
        ),
        ("click_on_a_run_row", click_on_a_run_row),
        ("click_on_a_tool_row", click_on_a_tool_row),
        (
            "a_click_during_the_key_guard_sends_no_answer",
            a_click_during_the_key_guard_sends_no_answer,
        ),
        (
            "a_cut_permission_option_answers_with_a_click_on_its_visible_rows",
            a_cut_permission_option_answers_with_a_click_on_its_visible_rows,
        ),
        (
            "a_click_on_plain_text_changes_nothing",
            a_click_on_plain_text_changes_nothing,
        ),
        (
            "the_wheel_scrolls_a_list_a_viewer_and_the_composer",
            the_wheel_scrolls_a_list_a_viewer_and_the_composer,
        ),
        (
            "a_drag_copies_the_selected_rows",
            a_drag_copies_the_selected_rows,
        ),
        (
            "the_next_key_clears_the_selection",
            the_next_key_clears_the_selection,
        ),
        (
            "the_copy_message_names_lines_and_path",
            the_copy_message_names_lines_and_path,
        ),
        (
            "a_wrapped_line_is_one_line_in_the_copy",
            a_wrapped_line_is_one_line_in_the_copy,
        ),
        (
            "mouse_modes_follow_the_setting",
            mouse_modes_follow_the_setting,
        ),
        (
            "the_wheel_scrolls_the_transcript_by_3_rows",
            the_wheel_scrolls_the_transcript_by_3_rows,
        ),
        (
            "a_click_moves_the_caret_only_with_the_on_setting",
            a_click_moves_the_caret_only_with_the_on_setting,
        ),
        (
            "the_help_hints_at_the_selection_with_the_terminal",
            the_help_hints_at_the_selection_with_the_terminal,
        ),
        (
            "nothing_to_undo_when_the_features_are_off",
            nothing_to_undo_when_the_features_are_off,
        ),
        (
            "palette_notifications_are_set_at_the_start_and_reset_at_the_exit",
            palette_notifications_are_set_at_the_start_and_reset_at_the_exit,
        ),
        (
            "palette_notifications_go_off_for_the_editor_and_on_again",
            palette_notifications_go_off_for_the_editor_and_on_again,
        ),
        (
            "palette_notifications_inside_tmux_are_not_wrapped",
            palette_notifications_inside_tmux_are_not_wrapped,
        ),
        (
            "a_light_report_changes_the_colours_of_the_next_frame",
            a_light_report_changes_the_colours_of_the_next_frame,
        ),
        (
            "a_report_changes_nothing_with_a_fixed_background",
            a_report_changes_nothing_with_a_fixed_background,
        ),
        (
            "a_terminal_without_reports_keeps_its_background",
            a_terminal_without_reports_keeps_its_background,
        ),
    ];
    // These tests run only in ACP v1. Each test tells the reason.
    let v1_only: &[VersionTest] = &[(
        "a_diff_copies_without_line_numbers",
        a_diff_copies_without_line_numbers,
    )];
    in_both_versions(module_path!(), tests)
        .into_iter()
        .chain(in_v1_only(module_path!(), v1_only))
        .collect()
}

/// A directory for one test, with the link `bin/fake-agent`, the script and
/// a configuration file.
struct Fixture {
    dir: tempfile::TempDir,
    version: Version,
}

/// The way to start `lott` in a test.
/// The configuration of compact detail, for a scenario that names no detail.
const COMPACT: &str = "[transcript]\ndetail = \"compact\"\n";

struct Start<'a> {
    config: &'a str,
    env: &'a [(&'a str, &'a str)],
    answers: &'a [u8],
}

impl Default for Start<'_> {
    fn default() -> Self {
        Start {
            config: "",
            env: &[],
            answers: DEVICE_ATTRIBUTES,
        }
    }
}

impl Fixture {
    fn new(version: Version) -> Self {
        let dir = tempfile::tempdir().expect("a temporary directory");
        std::fs::create_dir(dir.path().join("bin")).unwrap();
        let test = std::env::current_exe().expect("the test has a path");
        std::os::unix::fs::symlink(test, dir.path().join("bin/fake-agent")).unwrap();
        Fixture { dir, version }
    }

    /// A fixture with the script `script`.
    fn with(version: Version, script: Script) -> Self {
        let fixture = Fixture::new(version);
        fixture.script(script);
        fixture
    }

    fn script(&self, script: Script) {
        script.write_to(&self.path("script.json"));
    }

    fn path(&self, name: &str) -> PathBuf {
        self.dir.path().join(name)
    }

    /// The path of the file that lets the turn of [`turn_script`] end.
    fn go(&self) -> String {
        self.path("go").to_str().unwrap().to_owned()
    }

    /// Start `lott` with the answers of `start` to the probes, and wait for
    /// the first screen.
    fn lott(&self, start: &Start) -> Terminal {
        let terminal = self.spawn(start);
        // A fast agent replaces the start screen with its session, so the
        // version text of the start screen is not a safe condition.
        terminal.wait_until("the full screen shows", |terminal| {
            let screen = terminal.screen();
            screen.alternate_screen() && !screen.contents().trim().is_empty()
        });
        terminal
    }

    /// Start `lott` and answer the probes.
    fn spawn(&self, start: &Start) -> Terminal {
        let config = self.path("config.toml");
        std::fs::write(&config, start.config).unwrap();
        let agent = self.path("bin/fake-agent");
        let args: [&OsStr; 4] = [
            "--config".as_ref(),
            config.as_os_str(),
            "--".as_ref(),
            agent.as_os_str(),
        ];
        let mut command = crate::common::command(env!("CARGO_BIN_EXE_lott"));
        self.version.select(&mut command);
        command.args(args);
        command.cwd(self.dir.path());
        command.env(SCRIPT_VARIABLE, self.path("script.json"));
        for name in ["TMUX", "TERM_PROGRAM", "SSH_CONNECTION", "SSH_TTY"] {
            command.env_remove(name);
        }
        command.env("PATH", self.path_with_bin());
        for (name, value) in start.env {
            command.env(name, value);
        }
        let mut terminal = Terminal::start(command);
        terminal.wait_until("the start probes are written", |terminal| {
            terminal.output().contains("\x1b[c")
        });
        if !start.answers.is_empty() {
            terminal.press(start.answers);
        }
        terminal
    }

    /// `PATH` with the directory `bin` only, so that no clipboard program of
    /// the system is found.
    fn path_with_bin(&self) -> std::ffi::OsString {
        self.path("bin").into_os_string()
    }

    /// Install the clipboard program `name`. It writes its input to
    /// `<name>.txt` and exits with `status`.
    fn install_clipboard_program(&self, name: &str, status: u8) -> PathBuf {
        let out = self.path(&format!("{name}.txt"));
        let program = self.path("bin").join(name);
        let script = format!("#!/bin/sh\n/bin/cat > '{}'\nexit {status}\n", out.display());
        std::fs::write(&program, script).unwrap();
        std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
        out
    }

    fn touch_go(&self) {
        std::fs::write(self.path("go"), "").unwrap();
    }
}

fn agent() -> serde_json::Value {
    initialize_result(Some("fake"), Some("Fake Agent"))
}

fn wait_for_text(terminal: &Terminal, text: &str) {
    terminal.wait_until(&format!("the screen shows {text:?}"), |terminal| {
        flowing_text(&terminal.screen()).contains(text)
    });
}

fn wait_for_output(terminal: &Terminal, bytes: &str) {
    terminal.wait_until(&format!("the terminal gets {bytes:?}"), |terminal| {
        terminal.output().contains(bytes)
    });
}

fn wait_for_output_after(terminal: &Terminal, mark: usize, bytes: &str) {
    terminal.wait_until(&format!("the terminal gets {bytes:?} again"), |terminal| {
        terminal.output_since(mark).contains(bytes)
    });
}

/// Quit `lott`. In a busy session, `Ctrl+C` closes a dialog and interrupts
/// the turn, so `/quit` then asks to quit, and `y` confirms.
fn quit(terminal: &mut Terminal) {
    let mark = terminal.mark();
    terminal.press(QUIT);
    let asks = |t: &Terminal| t.screen().contents().contains("Sessions that");
    // The keys quit at once, or open the question, or do neither in a busy
    // session. The exit leaves the alternate screen.
    let ends = |t: &Terminal| asks(t) || t.output_since(mark).contains(LEAVE_ALTERNATE_SCREEN);
    if !terminal.wait_at_most(Duration::from_millis(500), ends) {
        terminal.press(b"/quit\r");
    }
    if terminal.wait_at_most(Duration::from_secs(10), ends) && asks(terminal) {
        terminal.press(b"y");
    }
    terminal.wait_for_exit();
}

/// The session `s1` with the title `title`, and the prompt of a turn that
/// waits for the file `go`. `then` ends the turn.
fn turn_script(fixture: &Fixture, title: &str) -> Script {
    Script::new()
        .handshake(agent())
        .new_session("s1", None)
        .then(Step::Write {
            line: session_info_update("s1", Some(Some(title)), None),
        })
        .read_prompt(None)
        .wait_for(&fixture.go())
}

/// Send the prompt `go` when `ready` is on the terminal, and wait until the
/// turn runs.
fn send_prompt(terminal: &mut Terminal, ready: &str) {
    wait_for_output(terminal, ready);
    terminal.press(b"go");
    terminal.press(ENTER);
    wait_for_text(terminal, "Esc interrupt");
}

/// Run one turn of the title `title` to its end, and return what the
/// terminal got from the moment that the turn runs.
fn turn_output(
    version: Version,
    title: &str,
    start: &Start,
    focus: &[u8],
    ending: fn(Script) -> Script,
) -> String {
    let shown: String = title.chars().take(100).collect();
    turn_output_when(
        version,
        title,
        &format!("{shown} · lott"),
        start,
        focus,
        ending,
    )
}

/// As [`turn_output`], and send the prompt when `ready` is on the terminal.
fn turn_output_when(
    version: Version,
    title: &str,
    ready: &str,
    start: &Start,
    focus: &[u8],
    ending: fn(Script) -> Script,
) -> String {
    let fixture = Fixture::new(version);
    fixture.script(ending(turn_script(&fixture, title)));
    let mut terminal = fixture.lott(start);
    if !focus.is_empty() {
        terminal.press(focus);
    }
    send_prompt(&mut terminal, ready);
    let mark = terminal.mark();
    fixture.touch_go();
    wait_for_text_gone(&terminal, "Esc interrupt");
    let output = terminal.output_since(mark);
    quit(&mut terminal);
    output
}

fn wait_for_text_gone(terminal: &Terminal, text: &str) {
    terminal.wait_until(&format!("the screen shows no {text:?}"), |terminal| {
        !flowing_text(&terminal.screen()).contains(text)
    });
}

fn end_turn(script: Script) -> Script {
    script.end_turn("end_turn")
}

const OSC9: &str = "[notifications]\nmethod = \"osc9\"\nwhen = \"always\"\n";

// Scenario: terminal-integration > Time of a notification > Terminal lost the focus
fn the_end_of_a_turn_sends_one_notification(version: Version) {
    let start = Start {
        config: "[notifications]\nmethod = \"osc9\"\nwhen = \"unfocused\"\n",
        ..Start::default()
    };
    let output = turn_output(version, "Port race", &start, FOCUS_OUT, end_turn);
    assert_eq!(
        osc9_notifications(&output),
        ["Port race: done"],
        "{output:?}"
    );
}

/// Each cause of the event table sends its notification with its message:
/// a turn that ends, a permission request, a question, a turn that fails,
/// and the exit of the agent.
// Scenario: terminal-integration > Notification events > Event table
fn the_event_table_has_each_row(version: Version) {
    the_end_of_a_turn_sends_one_notification(version);
    a_permission_request_sends_needs_you(version);
    a_question_sends_needs_you(version);
    an_error_sends_error_and_not_done(version);
    the_exit_of_the_agent_sends_error(version);
}

fn a_question_sends_needs_you(version: Version) {
    let fixture = Fixture::new(version);
    fixture.script(
        Script::new()
            .handshake(agent())
            .new_session("s1", None)
            .then(Step::Write {
                line: session_info_update("s1", Some(Some("Port race")), None),
            })
            .then(Step::Write {
                line: request(
                    "q1",
                    "elicitation/create",
                    json!({
                        "sessionId": "s1",
                        "mode": "form",
                        "message": "Name it",
                        "requestedSchema": {
                            "type": "object",
                            "properties": { "name": { "type": "string", "title": "Name" } },
                        },
                    }),
                ),
            })
            .then(Step::ReadAll { save: None }),
    );
    let terminal = fixture.lott(&Start {
        config: OSC9,
        ..Start::default()
    });
    wait_for_output(&terminal, "\x1b]9;Port race: needs you\x1b\\");
}

fn a_permission_request_sends_needs_you(version: Version) {
    let fixture = Fixture::new(version);
    fixture.script(
        Script::new()
            .handshake(agent())
            .new_session("s1", None)
            .then(Step::Write {
                line: session_info_update("s1", Some(Some("Port race")), None),
            })
            .read_prompt(None)
            .then(Step::Write {
                line: permission_request(
                    "p1",
                    "s1",
                    json!({ "toolCallId": "tc1", "title": "Run test" }),
                    json!([{ "optionId": "allow", "name": "Allow", "kind": "allow_once" }]),
                ),
            })
            .then(Step::ReadAll { save: None }),
    );
    let mut terminal = fixture.lott(&Start {
        config: OSC9,
        ..Start::default()
    });
    send_prompt_without_wait(&mut terminal, "Port race · lott");
    wait_for_output(&terminal, "\x1b]9;Port race: needs you\x1b\\");
    let output = terminal.output();
    assert!(!output.contains("done"), "{output:?}");
    quit(&mut terminal);
}

/// Send the prompt `go` when `ready` is on the terminal.
fn send_prompt_without_wait(terminal: &mut Terminal, ready: &str) {
    wait_for_output(terminal, ready);
    terminal.press(b"go");
    terminal.press(ENTER);
}

fn an_error_sends_error_and_not_done(version: Version) {
    let output = turn_output(
        version,
        "Port race",
        &Start {
            config: OSC9,
            ..Start::default()
        },
        &[],
        |script| script.fail_turn(1, "boom"),
    );
    assert!(
        output.contains("\x1b]9;Port race: error\x1b\\"),
        "{output:?}"
    );
    assert!(!output.contains("Port race: done"), "{output:?}");
}

fn the_exit_of_the_agent_sends_error(version: Version) {
    let fixture = Fixture::new(version);
    fixture.script(
        Script::new()
            .handshake(agent())
            .new_session("s1", None)
            .then(Step::Write {
                line: session_info_update("s1", Some(Some("Port race")), None),
            })
            .wait_for(&fixture.go())
            .then(Step::Exit { status: 1 }),
    );
    let mut terminal = fixture.lott(&Start {
        config: OSC9,
        ..Start::default()
    });
    wait_for_output(&terminal, "Port race · lott");
    fixture.touch_go();
    wait_for_output(&terminal, "\x1b]9;Fake Agent: exited\x1b\\");
    quit(&mut terminal);
}

// Scenario: terminal-integration > Notification events > Event that is off
fn an_event_that_is_off_sends_nothing(version: Version) {
    let output = turn_output(
        version,
        "Port race",
        &Start {
            config: "[notifications]\nmethod = \"osc9\"\nwhen = \"always\"\nevents = [\"needs_you\"]\n",
            ..Start::default()
        },
        &[],
        end_turn,
    );
    assert!(osc9_notifications(&output).is_empty(), "{output:?}");
}

// Scenario: terminal-integration > Notification events > Interrupt by the user
fn an_interrupt_by_the_user_sends_nothing(version: Version) {
    let fixture = Fixture::new(version);
    fixture.script(
        Script::new()
            .handshake(agent())
            .new_session("s1", None)
            .then(Step::Write {
                line: session_info_update("s1", Some(Some("Port race")), None),
            })
            .read_prompt(None)
            .then(Step::Read { save: None })
            .end_turn("cancelled"),
    );
    let mut terminal = fixture.lott(&Start {
        config: OSC9,
        ..Start::default()
    });
    send_prompt(&mut terminal, "Port race · lott");
    let mark = terminal.mark();
    terminal.press(ESCAPE);
    wait_for_text_gone(&terminal, "Esc interrupt");
    let output = terminal.output_since(mark);
    assert!(osc9_notifications(&output).is_empty(), "{output:?}");
    quit(&mut terminal);
}

// Scenario: terminal-integration > Time of a notification > Terminal has the focus
// Scenario: terminal-integration > Time of a notification > Terminal without focus reports
fn unfocused_notifications_follow_the_focus_reports(version: Version) {
    let start = Start {
        config: "[notifications]\nmethod = \"osc9\"\nwhen = \"unfocused\"\n",
        ..Start::default()
    };
    let focused = turn_output(version, "Port race", &start, b"\x1b[O\x1b[I", end_turn);
    assert!(osc9_notifications(&focused).is_empty(), "{focused:?}");
    let silent = turn_output(version, "Port race", &start, &[], end_turn);
    assert!(osc9_notifications(&silent).is_empty(), "{silent:?}");
}

// Scenario: terminal-integration > Notification methods > Method table
fn each_method_has_its_bytes(version: Version) {
    for (method, bytes) in [
        ("osc9", Some("\x1b]9;Port race: done\x1b\\")),
        ("osc777", Some("\x1b]777;notify;lott;Port race: done\x1b\\")),
        ("bell", Some("\x07")),
        ("off", None),
    ] {
        let start = Start {
            config: &format!("[notifications]\nmethod = \"{method}\"\nwhen = \"always\"\n"),
            ..Start::default()
        };
        let output = turn_output(version, "Port race", &start, &[], end_turn);
        match bytes {
            Some(bytes) => assert!(output.contains(bytes), "{method}: {output:?}"),
            None => assert!(
                osc9_notifications(&output).is_empty()
                    && !output.contains("\x1b]777;")
                    && !output.contains('\x07'),
                "{method}: {output:?}"
            ),
        }
    }
}

// Scenario: terminal-integration > Automatic notification method > Automatic method table
fn the_automatic_method_follows_term_program(version: Version) {
    for (program, bytes) in [
        (Some("iTerm.app"), "\x1b]9;Port race: done\x1b\\"),
        (Some("ghostty"), "\x1b]9;Port race: done\x1b\\"),
        (
            Some("WezTerm"),
            "\x1b]777;notify;lott;Port race: done\x1b\\",
        ),
        (Some("Apple_Terminal"), "\x07"),
        (Some("tmux"), "\x07"),
        (None, "\x07"),
    ] {
        let env: Vec<(&str, &str)> = program.map(|p| ("TERM_PROGRAM", p)).into_iter().collect();
        let start = Start {
            config: "[notifications]\nmethod = \"auto\"\nwhen = \"always\"\n",
            env: &env,
            ..Start::default()
        };
        let output = turn_output(version, "Port race", &start, &[], end_turn);
        assert!(output.contains(bytes), "{program:?}: {output:?}");
        if bytes != "\x07" {
            assert!(!output.contains('\x07'), "{program:?}: {output:?}");
        }
    }
}

/// The bodies of the `OSC 9` notifications in `output`. A progress report
/// is an `OSC 9` sequence that starts with `4;`.
fn osc9_notifications(output: &str) -> Vec<String> {
    output
        .split("\x1b]9;")
        .skip(1)
        .filter(|rest| !rest.starts_with("4;"))
        .map(|rest| rest[..rest.find("\x1b\\").expect("an ST")].to_owned())
        .collect()
}

/// The body of the first `OSC 9` notification in `output`.
fn notification_body(output: &str) -> String {
    osc9_notifications(output).remove(0)
}

// Scenario: terminal-integration > Notification text > Long title
// Scenario: terminal-integration > Notification text > Title with a field separator
fn the_message_has_100_characters_and_no_separator(version: Version) {
    let output = turn_output(
        version,
        &"x".repeat(300),
        &Start {
            config: OSC9,
            ..Start::default()
        },
        &[],
        end_turn,
    );
    assert_eq!(
        notification_body(&output).chars().count(),
        100,
        "{output:?}"
    );
    let output = turn_output(
        version,
        "4;3",
        &Start {
            config: OSC9,
            ..Start::default()
        },
        &[],
        end_turn,
    );
    assert!(output.contains("\x1b]9;4 3: done\x1b\\"), "{output:?}");
}

// Scenario: terminal-integration > Notification text > Title with an escape character
fn a_title_with_an_escape_character_is_safe(version: Version) {
    let output = turn_output_when(
        version,
        "a\u{1b}b",
        "b · lott",
        &Start {
            config: OSC9,
            ..Start::default()
        },
        &[],
        end_turn,
    );
    assert!(!notification_body(&output).contains('\x1b'), "{output:?}");
}

const SAVE_TITLE: &str = "\x1b[22;2t";
const RESTORE_TITLE: &str = "\x1b[23;2t";

/// An agent that never answers the handshake, so that no session shows.
fn silent_agent() -> Script {
    Script::new().then(Step::ReadAll { save: None })
}

// Scenario: terminal-integration > Form of the sequences > End of a written sequence
// Scenario: terminal-integration > Terminal title > Title at the start
// Scenario: terminal-integration > Terminal title > Title at the exit
fn the_title_is_saved_set_and_restored(version: Version) {
    let fixture = Fixture::with(version, silent_agent());
    let mut terminal = fixture.lott(&Start::default());
    let output = terminal.output();
    let save = output.find(SAVE_TITLE).expect("the title is saved");
    let set = output.find("\x1b]2;lott\x1b\\").expect("the title is set");
    assert!(save < set, "{output:?}");
    let mark = terminal.mark();
    terminal.press(QUIT);
    terminal.wait_for_exit();
    assert!(
        terminal.output_since(mark).contains(RESTORE_TITLE),
        "{:?}",
        terminal.output_since(mark)
    );
}

// Scenario: terminal-integration > Terminal title > Title off
fn title_off_writes_no_title(version: Version) {
    let fixture = Fixture::with(version, silent_agent());
    let mut terminal = fixture.lott(&Start {
        config: "[terminal]\ntitle = false\n",
        ..Start::default()
    });
    terminal.press(QUIT);
    terminal.wait_for_exit();
    let output = terminal.output();
    assert!(!output.contains("\x1b]2;"), "{output:?}");
    assert!(!output.contains(SAVE_TITLE), "{output:?}");
    assert!(!output.contains(RESTORE_TITLE), "{output:?}");
}

// Scenario: terminal-integration > Text of the terminal title > Title follows the session
// Scenario: terminal-integration > Text of the terminal title > Title follows the visible session
// Scenario: terminal-integration > Text of the terminal title > Escape character in a title
fn the_title_follows_the_session(version: Version) {
    let fixture = Fixture::new(version);
    fixture.script(
        Script::new()
            .handshake(agent())
            .new_session("s1", None)
            .then(Step::Write {
                line: session_info_update("s1", Some(Some("Port race")), None),
            })
            .read_prompt(None)
            .new_session("s2", None)
            .then(Step::Write {
                line: session_info_update("s2", Some(Some("Docs")), None),
            })
            .then(Step::ReadAll { save: None }),
    );
    let mut terminal = fixture.lott(&Start::default());
    wait_for_output(&terminal, "\x1b]2;○ Port race · lott\x1b\\");
    terminal.press(b"go");
    terminal.press(ENTER);
    wait_for_output(&terminal, "\x1b]2;● Port race · lott\x1b\\");
    terminal.press(b"\x0e");
    wait_for_output(&terminal, "Docs · lott\x1b\\");
    let output = terminal.output();
    let title = output.rfind("\x1b]2;").expect("a title");
    let sequence = &output[title..];
    let end = sequence.find("\x1b\\").expect("an ST") + 2;
    assert_eq!(sequence[..end].matches('\x1b').count(), 2, "{sequence:?}");
    quit(&mut terminal);

    let fixture = Fixture::with(
        version,
        Script::new()
            .handshake(agent())
            .new_session("s1", None)
            .then(Step::Write {
                line: session_info_update("s1", Some(Some("a\u{1b}b")), None),
            })
            .then(Step::ReadAll { save: None }),
    );
    let mut terminal = fixture.lott(&Start::default());
    wait_for_output(&terminal, "b · lott");
    let output = terminal.output();
    let title = output.rfind("\x1b]2;").expect("a title");
    let end = output[title..].find("\x1b\\").expect("an ST") + 2;
    assert_eq!(output[title..title + end].matches('\x1b').count(), 2);
    quit(&mut terminal);
}

// Scenario: terminal-integration > Sequences inside tmux > Title inside tmux
fn the_title_is_not_wrapped_inside_tmux(version: Version) {
    let fixture = Fixture::with(version, silent_agent());
    let mut terminal = fixture.lott(&Start {
        env: &[("TMUX", "/tmp/tmux-1/default,1,0")],
        ..Start::default()
    });
    let output = terminal.output();
    assert!(output.contains("\x1b]2;lott\x1b\\"), "{output:?}");
    assert!(!output.contains("\x1bPtmux;\x1b\x1b]2;"), "{output:?}");
    terminal.press(QUIT);
    terminal.wait_for_exit();
}

// Scenario: terminal-integration > Sequences inside tmux > Notification inside tmux
fn a_notification_inside_tmux_is_wrapped(version: Version) {
    let output = turn_output(
        version,
        "a",
        &Start {
            config: OSC9,
            env: &[("TMUX", "/tmp/tmux-1/default,1,0")],
            ..Start::default()
        },
        &[],
        end_turn,
    );
    assert!(
        output.contains("\x1bPtmux;\x1b\x1b]9;a: done\x1b\x1b\\\x1b\\"),
        "{output:?}"
    );
}

const PROGRESS_ON: &str = "\x1b]9;4;3\x1b\\";
const PROGRESS_OFF: &str = "\x1b]9;4;0\x1b\\";

// Scenario: terminal-integration > Progress report > Turn of 25 seconds
fn progress_repeats_each_10_seconds(version: Version) {
    let fixture = Fixture::with(
        version,
        Script::new()
            .handshake(agent())
            .new_session("s1", None)
            .then(Step::Write {
                line: session_info_update("s1", Some(Some("Port race")), None),
            })
            .read_prompt(None)
            .then(Step::Sleep {
                milliseconds: 25_000,
            })
            .end_turn("end_turn"),
    );
    let mut terminal = fixture.lott(&Start::default());
    send_prompt(&mut terminal, "Port race · lott");
    terminal.wait_until_within(Duration::from_secs(40), "the progress ends", |t| {
        t.output().contains(PROGRESS_OFF)
    });
    let output = terminal.output();
    assert_eq!(output.matches(PROGRESS_ON).count(), 3, "{output:?}");
    assert!(
        output.rfind(PROGRESS_ON) < output.rfind(PROGRESS_OFF),
        "{output:?}"
    );
    quit(&mut terminal);
}

// Scenario: terminal-integration > Progress report > Progress off
fn progress_off_writes_nothing(version: Version) {
    let output = turn_output(
        version,
        "Port race",
        &Start {
            config: "[terminal]\nprogress = false\n",
            ..Start::default()
        },
        &[],
        end_turn,
    );
    assert!(!output.contains("\x1b]9;4"), "{output:?}");
}

// Scenario: terminal-integration > Progress report > Two sessions
fn two_running_sessions_keep_the_progress(version: Version) {
    let fixture = Fixture::new(version);
    fixture.script(
        Script::new()
            .handshake(agent())
            .new_session("s1", None)
            .then(Step::Write {
                line: session_info_update("s1", Some(Some("Port race")), None),
            })
            .read_prompt(None)
            .new_session("s2", None)
            .read_prompt(None)
            .wait_for(&fixture.go())
            .end_prompt("end_turn")
            .then(Step::ReadAll { save: None }),
    );
    let mut terminal = fixture.lott(&Start {
        config: OSC9,
        ..Start::default()
    });
    send_prompt(&mut terminal, "Port race · lott");
    terminal.press(b"\x0e");
    wait_for_text(&terminal, "Ctrl+");
    terminal.press(b"two");
    terminal.press(ENTER);
    wait_for_output(&terminal, "● two · lott");
    let mark = terminal.mark();
    fixture.touch_go();
    wait_for_output_after(&terminal, mark, "\x1b]9;Port race: done\x1b\\");
    let output = terminal.output_since(mark);
    assert!(!output.contains(PROGRESS_OFF), "{output:?}");
    quit(&mut terminal);
}

fn program_status(pairs: &str) -> String {
    format!("\x1b]7501;{pairs}:app=lott\x1b\\")
}

// Scenario: terminal-integration > Program status > Program status table
// Scenario: terminal-integration > Program status > Clear at the exit
fn the_program_status_follows_the_state(version: Version) {
    // The rows `question` and `auth` of the table.
    a_question_and_a_login_block_the_program_status(version);
    let fixture = Fixture::new(version);
    let go = fixture.go();
    fixture.script(
        Script::new()
            .handshake(agent())
            .new_session("s1", None)
            .then(Step::Write {
                line: session_info_update("s1", Some(Some("Port race")), None),
            })
            .read_prompt(None)
            .wait_for(&go)
            .then(Step::Write {
                line: permission_request(
                    "p1",
                    "s1",
                    json!({ "toolCallId": "tc1", "title": "Run test" }),
                    json!([{ "optionId": "allow", "name": "Allow", "kind": "allow_once" }]),
                ),
            })
            .then(Step::ReadAll { save: None }),
    );
    let mut terminal = fixture.lott(&Start {
        answers: WITH_PROGRAM_STATUS,
        ..Start::default()
    });
    wait_for_output(&terminal, &program_status("state=idle"));
    // The status is idle from the start. Send the prompt when the session
    // has its title, so that the prompt has a session to go to.
    send_prompt_without_wait(&mut terminal, "Port race · lott");
    wait_for_output(&terminal, &program_status("state=working"));
    fixture.touch_go();
    wait_for_output(&terminal, &program_status("state=blocked:kind=permission"));
    let mark = terminal.mark();
    quit(&mut terminal);
    let restore = terminal.output_since(mark);
    assert!(
        restore.contains("\x1b]7501;state=clear:app=lott\x1b\\"),
        "{restore:?}"
    );
}

fn a_question_and_a_login_block_the_program_status(version: Version) {
    let fixture = Fixture::new(version);
    fixture.script(
        Script::new()
            .handshake(agent())
            .new_session("s1", None)
            .then(Step::Write {
                line: request(
                    "q1",
                    "elicitation/create",
                    json!({
                        "sessionId": "s1",
                        "mode": "form",
                        "message": "Name it",
                        "requestedSchema": {
                            "type": "object",
                            "properties": { "name": { "type": "string", "title": "Name" } },
                        },
                    }),
                ),
            })
            .then(Step::ReadAll { save: None }),
    );
    let terminal = fixture.lott(&Start {
        answers: WITH_PROGRAM_STATUS,
        ..Start::default()
    });
    wait_for_output(&terminal, &program_status("state=blocked:kind=question"));
    drop(terminal);

    let fixture = Fixture::with(
        version,
        Script::new()
            .then(Step::Read { save: None })
            .then(Step::Respond {
                result: initialize_result_with_auth(
                    Some("fake"),
                    Some("Fake Agent"),
                    json!({}),
                    json!([{ "id": "key", "name": "API key", "type": "agent" }]),
                ),
            })
            .new_session_error(-32000, "login required")
            .then(Step::ReadAll { save: None }),
    );
    let terminal = fixture.lott(&Start {
        answers: WITH_PROGRAM_STATUS,
        ..Start::default()
    });
    wait_for_output(&terminal, &program_status("state=blocked:kind=auth"));
}

// Scenario: terminal-integration > Program status > Blocked wins over working
fn blocked_wins_over_working(version: Version) {
    let fixture = Fixture::new(version);
    fixture.script(
        Script::new()
            .handshake(agent())
            .new_session("s1", None)
            .then(Step::Write {
                line: session_info_update("s1", Some(Some("Port race")), None),
            })
            .read_prompt(None)
            .new_session("s2", None)
            .then(Step::Write {
                line: permission_request(
                    "p1",
                    "s2",
                    json!({ "toolCallId": "tc1", "title": "Run test" }),
                    json!([{ "optionId": "allow", "name": "Allow", "kind": "allow_once" }]),
                ),
            })
            .then(Step::ReadAll { save: None }),
    );
    let mut terminal = fixture.lott(&Start {
        answers: WITH_PROGRAM_STATUS,
        ..Start::default()
    });
    send_prompt(&mut terminal, "Port race · lott");
    wait_for_output(&terminal, &program_status("state=working"));
    terminal.press(b"\x0e");
    wait_for_output(&terminal, &program_status("state=blocked:kind=permission"));
    quit(&mut terminal);
}

// Scenario: terminal-integration > No program status without support > Terminal without the protocol
// Scenario: terminal-integration > No program status without support > Setting is off
fn no_program_status_without_support_or_with_the_setting_off(version: Version) {
    let output = turn_output(version, "Port race", &Start::default(), &[], end_turn);
    assert!(!output.contains("\x1b]7501;state="), "{output:?}");
    let output = turn_output(
        version,
        "Port race",
        &Start {
            config: "[terminal]\nprogram_status = false\n",
            answers: WITH_PROGRAM_STATUS,
            ..Start::default()
        },
        &[],
        end_turn,
    );
    assert!(!output.contains("\x1b]7501"), "{output:?}");
}

// Scenario: terminal-integration > Restore of each terminal feature > Nothing to undo
fn nothing_to_undo_when_the_features_are_off(version: Version) {
    let fixture = Fixture::with(version, silent_agent());
    let mut terminal = fixture.lott(&Start {
        config: "[ui]\nmouse = \"off\"\n[terminal]\ntitle = false\n",
        ..Start::default()
    });
    terminal.press(QUIT);
    terminal.wait_for_exit();
    let output = terminal.output();
    for mode in ["1000", "1002", "1003", "1006"] {
        assert!(!output.contains(&format!("\x1b[?{mode}")), "{output:?}");
    }
    assert!(!output.contains("\x1b]2;"), "{output:?}");
    assert!(!output.contains(SAVE_TITLE), "{output:?}");
    assert!(!output.contains(RESTORE_TITLE), "{output:?}");
}

const PALETTE_ON: &str = "\x1b[?2031h";
const PALETTE_OFF: &str = "\x1b[?2031l";

// Scenario: terminal-integration > Palette notifications > Mode set at the start
// Scenario: terminal-integration > Restore of each terminal feature > Restore table
fn palette_notifications_are_set_at_the_start_and_reset_at_the_exit(version: Version) {
    let fixture = Fixture::with(version, silent_agent());
    let mut terminal = fixture.lott(&Start::default());
    let output = terminal.output();
    assert!(output.contains(PALETTE_ON), "{output:?}");
    assert!(!output.contains(PALETTE_OFF), "{output:?}");

    let mark = terminal.mark();
    terminal.press(QUIT);
    terminal.wait_for_exit();
    let restore = terminal.output_since(mark);
    assert!(restore.contains(PALETTE_OFF), "{restore:?}");
    assert!(!restore.contains(PALETTE_ON), "{restore:?}");
}

// Scenario: terminal-integration > Palette notifications > Mode reset when the terminal goes back
fn palette_notifications_go_off_for_the_editor_and_on_again(version: Version) {
    let fixture = Fixture::with(version, silent_agent());
    let editor = fixture.path("bin/editor");
    let started = fixture.path("started");
    let release = fixture.path("release");
    std::fs::write(
        &editor,
        format!(
            "#!/bin/sh\ntouch '{}'\nwhile [ ! -e '{}' ]; do sleep 0.05; done\n",
            started.display(),
            release.display()
        ),
    )
    .unwrap();
    std::fs::set_permissions(&editor, std::fs::Permissions::from_mode(0o755)).unwrap();
    let mut terminal = fixture.lott(&Start {
        env: &[
            ("VISUAL", editor.to_str().unwrap()),
            ("PATH", "/usr/bin:/bin"),
        ],
        ..Start::default()
    });
    let mark = terminal.mark();
    terminal.press(b"\x07");
    terminal.wait_until("the editor runs", |_| started.exists());
    // The editor can start before the test reads the bytes of `lott`.
    wait_for_output_after(&terminal, mark, PALETTE_OFF);
    let before = terminal.output_since(mark);
    assert!(!before.contains(PALETTE_ON), "{before:?}");
    let back = terminal.mark();
    std::fs::write(&release, "").unwrap();
    wait_for_output_after(&terminal, back, PALETTE_ON);
    quit(&mut terminal);
}

// Scenario: terminal-integration > Palette notifications > Mode set inside tmux
fn palette_notifications_inside_tmux_are_not_wrapped(version: Version) {
    let fixture = Fixture::with(version, silent_agent());
    let mut terminal = fixture.lott(&Start {
        env: &[("TMUX", "/tmp/tmux-1/default,1,0")],
        ..Start::default()
    });
    let output = terminal.output();
    assert!(output.contains(PALETTE_ON), "{output:?}");
    assert!(!output.contains("\x1bPtmux;"), "{output:?}");
    quit(&mut terminal);
}

const DARK_BACKGROUND: &[u8] = b"\x1b]11;rgb:1e1e/1e1e/1e1e\x1b\\\x1b[?62;c";
const LIGHT_REPORT: &[u8] = b"\x1b[?997;2n";
const DARK_REPORT: &[u8] = b"\x1b[?997;1n";

/// The background colours that the screen uses, in the cells that hold text
/// and in the empty ones, without repeats.
fn backgrounds(terminal: &Terminal) -> Vec<vt100::Color> {
    let screen = terminal.screen();
    let (rows, columns) = screen.size();
    let mut colours = Vec::new();
    for row in 0..rows.get() {
        for column in 0..columns.get() {
            let colour = screen.cell(row, column).expect("a cell").bgcolor();
            if !colours.contains(&colour) {
                colours.push(colour);
            }
        }
    }
    colours
}

/// A start where the user message shows. Its role `user_background` is
/// bright black on a dark background and white on a light one.
fn with_a_user_message(version: Version, start: &Start) -> (Fixture, Terminal) {
    let fixture = agent_said(version, "hi");
    let mut terminal = fixture.lott(start);
    wait_for_text(&terminal, "hi");
    terminal.press(b"hello\r");
    terminal.wait_until("the user message shows", |t| {
        backgrounds(t)
            .iter()
            .any(|colour| *colour != vt100::Color::Default)
    });
    (fixture, terminal)
}

// Scenario: themes > Live background change > Terminal turns light
// Scenario: terminal-integration > Palette reports > Light report
// Scenario: terminal-integration > Palette reports > Dark report
fn a_light_report_changes_the_colours_of_the_next_frame(version: Version) {
    let (_fixture, mut terminal) = with_a_user_message(
        version,
        &Start {
            answers: DARK_BACKGROUND,
            ..Start::default()
        },
    );
    terminal.wait_until("the dark column shows", |t| {
        backgrounds(t).contains(&vt100::Color::Idx(8))
    });

    terminal.press(LIGHT_REPORT);
    terminal.wait_until("the light column shows", |t| {
        let colours = backgrounds(t);
        colours.contains(&vt100::Color::Idx(7)) && !colours.contains(&vt100::Color::Idx(8))
    });
    let screen = terminal.screen().contents();
    assert!(
        !screen.contains("997") && !screen.contains(";2n"),
        "{screen}"
    );

    // A dark report brings the dark column back, and the draft stays empty.
    terminal.press(DARK_REPORT);
    terminal.wait_until("the dark column shows again", |t| {
        let colours = backgrounds(t);
        colours.contains(&vt100::Color::Idx(8)) && !colours.contains(&vt100::Color::Idx(7))
    });
    terminal.press(b"z");
    terminal.wait_until("only the key z reaches the draft", |t| {
        let screen = flowing_text(&t.screen());
        screen.contains("z") && !screen.contains("997")
    });
    quit(&mut terminal);
}

// Scenario: themes > Reports that change nothing > Setting wins over the report
fn a_report_changes_nothing_with_a_fixed_background(version: Version) {
    let (_fixture, mut terminal) = with_a_user_message(
        version,
        &Start {
            config: "[ui]\nbackground = \"dark\"\n",
            answers: DARK_BACKGROUND,
            ..Start::default()
        },
    );
    terminal.wait_until("the dark column shows", |t| {
        backgrounds(t).contains(&vt100::Color::Idx(8))
    });

    terminal.press(LIGHT_REPORT);
    // A key after the report proves that `lott` read the report first.
    terminal.press(b"z");
    terminal.wait_until("the key z shows", |t| {
        flowing_text(&t.screen()).contains("z")
    });
    let colours = backgrounds(&terminal);
    assert!(colours.contains(&vt100::Color::Idx(8)), "{colours:?}");
    assert!(!colours.contains(&vt100::Color::Idx(7)), "{colours:?}");
    quit(&mut terminal);
}

// Scenario: terminal-integration > Palette notifications > Terminal without mode 2031
fn a_terminal_without_reports_keeps_its_background(version: Version) {
    let (_fixture, mut terminal) = with_a_user_message(
        version,
        &Start {
            answers: DARK_BACKGROUND,
            ..Start::default()
        },
    );
    terminal.press(b"z");
    terminal.wait_until("the key z shows", |t| {
        flowing_text(&t.screen()).contains("z")
    });
    let colours = backgrounds(&terminal);
    assert!(colours.contains(&vt100::Color::Idx(8)), "{colours:?}");
    assert!(!colours.contains(&vt100::Color::Idx(7)), "{colours:?}");
    quit(&mut terminal);
}

const COPY_LAST: &[u8] = b"\x1bc";

/// A fixture whose agent has said `text` in the session `s1`.
fn agent_said(version: Version, text: &str) -> Fixture {
    Fixture::with(
        version,
        Script::new()
            .handshake(agent())
            .new_session("s1", None)
            .then(Step::Write {
                line: agent_message_chunk("s1", text),
            })
            .then(Step::ReadAll { save: None }),
    )
}

/// Wait until the bytes `bytes` of the file `path` are there.
fn wait_for_file(terminal: &Terminal, path: &std::path::Path, text: &str) {
    terminal.wait_until(&format!("{path:?} holds {text:?}"), |_| {
        std::fs::read_to_string(path).is_ok_and(|content| content == text)
    });
}

const OSC52: &str = "\x1b]52;c;";

// Scenario: terminal-integration > Clipboard path > Automatic path over SSH
fn the_automatic_clipboard_path_over_ssh_is_the_terminal(version: Version) {
    let fixture = agent_said(version, "hi");
    let pbcopy = fixture.install_clipboard_program("pbcopy", 0);
    let mut terminal = fixture.lott(&Start {
        env: &[("SSH_TTY", "/dev/pts/3")],
        ..Start::default()
    });
    wait_for_text(&terminal, "hi");
    terminal.press(COPY_LAST);
    wait_for_text(&terminal, "(osc52)");
    assert!(terminal.output().contains(OSC52));
    assert!(!pbcopy.exists(), "pbcopy started");
    quit(&mut terminal);
}

// Scenario: terminal-integration > Clipboard path > Automatic path on a local system
fn the_automatic_clipboard_path_on_a_local_system_is_the_program(version: Version) {
    let fixture = agent_said(version, "hi");
    let wl_copy = fixture.install_clipboard_program("wl-copy", 0);
    let mut terminal = fixture.lott(&Start::default());
    wait_for_text(&terminal, "hi");
    terminal.press(COPY_LAST);
    wait_for_file(&terminal, &wl_copy, "hi");
    wait_for_text(&terminal, "(wl-copy)");
    assert!(!terminal.output().contains(OSC52));
    quit(&mut terminal);
}

// Scenario: terminal-integration > Clipboard program > Second program of the list
fn the_clipboard_program_is_the_first_of_the_list(version: Version) {
    let fixture = agent_said(version, "hi");
    let wl_copy = fixture.install_clipboard_program("wl-copy", 0);
    let xclip = fixture.install_clipboard_program("xclip", 0);
    let mut terminal = fixture.lott(&Start {
        config: "[terminal]\nclipboard = \"native\"\n",
        ..Start::default()
    });
    wait_for_text(&terminal, "hi");
    terminal.press(COPY_LAST);
    wait_for_file(&terminal, &wl_copy, "hi");
    assert!(!xclip.exists(), "xclip started");
    quit(&mut terminal);
}

// Scenario: terminal-integration > Clipboard program > No program
fn native_without_a_program_shows_a_message(version: Version) {
    let fixture = agent_said(version, "hi");
    let mut terminal = fixture.lott(&Start {
        config: "[terminal]\nclipboard = \"native\"\n",
        ..Start::default()
    });
    wait_for_text(&terminal, "hi");
    terminal.press(COPY_LAST);
    wait_for_text(&terminal, "No clipboard program found");
    quit(&mut terminal);
}

// Scenario: terminal-integration > Terminal clipboard > Short text
fn the_terminal_clipboard_gets_base64_in_an_osc_52_sequence(version: Version) {
    let fixture = agent_said(version, "hi");
    let mut terminal = fixture.lott(&Start {
        config: "[terminal]\nclipboard = \"osc52\"\n",
        ..Start::default()
    });
    wait_for_text(&terminal, "hi");
    terminal.press(COPY_LAST);
    wait_for_output(&terminal, "\x1b]52;c;aGk=\x1b\\");
    quit(&mut terminal);
}

// Scenario: terminal-integration > Terminal clipboard > Text over the limit
fn a_text_over_the_limit_is_not_written(version: Version) {
    let fixture = agent_said(version, &"a".repeat(100_001));
    let mut terminal = fixture.lott(&Start {
        config: "[terminal]\nclipboard = \"osc52\"\n",
        ..Start::default()
    });
    wait_for_text(&terminal, "aaaa");
    terminal.press(COPY_LAST);
    wait_for_text(
        &terminal,
        "Too large for the terminal clipboard · use /export",
    );
    assert!(!terminal.output().contains(OSC52));
    quit(&mut terminal);
}

// Scenario: terminal-integration > Message after a copy > Copy text of a different capability
fn the_message_after_a_copy_names_the_path(version: Version) {
    let fixture = agent_said(version, "hi");
    let pbcopy = fixture.install_clipboard_program("pbcopy", 0);
    let mut terminal = fixture.lott(&Start::default());
    wait_for_text(&terminal, "hi");
    terminal.press(b"/status");
    terminal.press(ENTER);
    wait_for_text(&terminal, "Status");
    terminal.press(b"y");
    wait_for_text(&terminal, "Copied the status (pbcopy)");
    assert!(std::fs::read_to_string(pbcopy).unwrap().contains("lott"));
    terminal.press(b"q");
    quit(&mut terminal);
}

// Scenario: terminal-integration > Message after a copy > Failed write
fn a_failed_clipboard_program_shows_no_copied_message(version: Version) {
    let fixture = agent_said(version, "hi");
    fixture.install_clipboard_program("pbcopy", 1);
    let mut terminal = fixture.lott(&Start::default());
    wait_for_text(&terminal, "hi");
    terminal.press(COPY_LAST);
    wait_for_text(&terminal, "Could not copy: pbcopy failed");
    assert!(!flowing_text(&terminal.screen()).contains("Copied"));
    quit(&mut terminal);
}

// Scenario: terminal-integration > No text from the clipboard > No clipboard query
fn lott_never_queries_the_clipboard(version: Version) {
    let fixture = agent_said(version, "hi");
    let mut terminal = fixture.lott(&Start {
        config: "[terminal]\nclipboard = \"osc52\"\n",
        ..Start::default()
    });
    wait_for_text(&terminal, "hi");
    terminal.press(b"\x1b[200~pasted text\x1b[201~");
    wait_for_text(&terminal, "pasted text");
    terminal.press(COPY_LAST);
    wait_for_output(&terminal, OSC52);
    assert!(!terminal.output().contains("\x1b]52;c;?"));
    terminal.press(b"\x03");
    quit(&mut terminal);
}

/// The text of each row of the screen, without the spaces at the end.
fn rows(terminal: &Terminal) -> Vec<String> {
    let screen = terminal.screen();
    let (_, columns) = screen.size();
    screen
        .rows(0, columns.get())
        .map(|row| row.trim_end().to_owned())
        .collect()
}

/// `SGR` mouse report: the wheel up at the 1-based cell `column`, `row`.
fn wheel_up(column: u16, row: u16) -> Vec<u8> {
    format!("\x1b[<64;{column};{row}M").into_bytes()
}

/// An agent message of 50 paragraphs: 99 rows with the blank rows between.
fn long_message(version: Version) -> Fixture {
    let paragraphs: Vec<String> = (0..50).map(|n| format!("line {n:03}")).collect();
    agent_said(version, &paragraphs.join("\n\n"))
}

// Scenario: terminal-integration > Mouse wheel > Wheel over the transcript
// Scenario: terminal-integration > Mouse wheel > Wheel over the footer
fn the_wheel_scrolls_the_transcript_by_3_rows(version: Version) {
    let fixture = long_message(version);
    let mut terminal = fixture.lott(&Start::default());
    wait_for_text(&terminal, "line 049");
    let before = rows(&terminal);
    let screen_rows = u16::from(terminal.screen().size().0);
    // The wheel over the footer, the last row, scrolls no view.
    terminal.press(&wheel_up(10, screen_rows));
    // The wheel over the transcript scrolls it by one step.
    terminal.press(&wheel_up(10, 5));
    terminal.wait_until("the transcript scrolled", |t| rows(t) != before);
    let after = rows(&terminal);
    assert_eq!(after[3..10], before[..7], "{after:?}");
    quit(&mut terminal);
}

/// A click on a cell of the text of the composer moves the caret with
/// `ui.mouse = "on"` and does nothing with `wheel`.
fn a_click_moves_the_caret_only_with_the_on_setting(version: Version) {
    for (mouse, expected) in [("on", "aXbc"), ("wheel", "abcX")] {
        let fixture = agent_said(version, "hi");
        let mut terminal = fixture.lott(&Start {
            config: &format!("[ui]\nmouse = \"{mouse}\"\n"),
            ..Start::default()
        });
        wait_for_text(&terminal, "hi");
        terminal.press(b"abc");
        wait_for_text(&terminal, "abc");
        let screen_rows = u16::from(terminal.screen().size().0);
        // The composer text is the row above the footer rule. Its first cell is
        // the column 5.
        let row = screen_rows - 2;
        terminal.press(format!("\x1b[<0;6;{row}M\x1b[<0;6;{row}m").as_bytes());
        terminal.press(b"X");
        wait_for_text(&terminal, expected);
        terminal.press(b"\x03");
        quit(&mut terminal);
    }
}

/// The setting `on` asks for button, drag and wheel events, and `wheel` asks
/// for button and wheel events. The restore undoes what `lott` asked for.
fn mouse_modes_follow_the_setting(version: Version) {
    for (mouse, on, off) in [
        ("on", "\x1b[?1002h", "\x1b[?1000h"),
        ("wheel", "\x1b[?1000h", "\x1b[?1002h"),
    ] {
        let fixture = Fixture::with(version, silent_agent());
        let mut terminal = fixture.lott(&Start {
            config: &format!("[ui]\nmouse = \"{mouse}\"\n"),
            ..Start::default()
        });
        let output = terminal.output();
        assert!(output.contains(on), "{mouse}: {output:?}");
        assert!(output.contains("\x1b[?1006h"), "{mouse}: {output:?}");
        assert!(!output.contains(off), "{mouse}: {output:?}");
        let mark = terminal.mark();
        terminal.press(QUIT);
        terminal.wait_for_exit();
        let restore = terminal.output_since(mark);
        assert!(restore.contains(&on.replace('h', "l")), "{restore:?}");
        assert!(restore.contains("\x1b[?1006l"), "{restore:?}");
    }
}

// Scenario: terminal-integration > Selection with the terminal > Hint in the help
// Scenario: terminal-integration > Selection with the terminal > No hint with the mouse off
fn the_help_hints_at_the_selection_with_the_terminal(version: Version) {
    for (mouse, hint) in [("on", true), ("off", false)] {
        let fixture = Fixture::with(version, silent_agent());
        let mut terminal = fixture.lott(&Start {
            config: &format!("[ui]\nmouse = \"{mouse}\"\n"),
            ..Start::default()
        });
        terminal.press(b"\x1bOP");
        wait_for_text(&terminal, "── Keys");
        // The hint is on the last row of the help, after the heading. The
        // help draws a second frame only after the first: move the selection,
        // and look at the frame that shows the move.
        let selected = |t: &Terminal| {
            let screen = t.screen();
            (0..30u16).find(|&row| screen.cell(row, 1).is_some_and(|cell| cell.inverse()))
        };
        terminal.wait_until("the help selects a row", |t| selected(t).is_some());
        let first = selected(&terminal);
        terminal.press(b"\x1b[B");
        terminal.wait_until("the selection moved", |t| {
            selected(t).is_some() && selected(t) != first
        });
        let shown = flowing_text(&terminal.screen()).contains("Hold Shift");
        assert_eq!(shown, hint, "{mouse}: {}", terminal.screen().contents());
        terminal.press(b"\x1b");
        wait_for_text_gone(&terminal, "── Keys");
        quit(&mut terminal);
    }
}

// Scenario: terminal-integration > Terminal for a different program > External editor
fn the_terminal_goes_to_the_editor_and_comes_back(version: Version) {
    let fixture = Fixture::with(version, silent_agent());
    let editor = fixture.path("bin/editor");
    let started = fixture.path("started");
    let release = fixture.path("release");
    std::fs::write(
        &editor,
        format!(
            "#!/bin/sh\ntouch '{}'\nwhile [ ! -e '{}' ]; do sleep 0.05; done\n",
            started.display(),
            release.display()
        ),
    )
    .unwrap();
    std::fs::set_permissions(&editor, std::fs::Permissions::from_mode(0o755)).unwrap();
    let mut terminal = fixture.lott(&Start {
        // The script of the editor needs `touch` and `sleep`.
        env: &[
            ("VISUAL", editor.to_str().unwrap()),
            ("PATH", "/usr/bin:/bin"),
        ],
        ..Start::default()
    });
    let mark = terminal.mark();
    terminal.press(b"\x07");
    terminal.wait_until("the editor runs", |_| started.exists());
    // The editor can start before the test reads the bytes of `lott`.
    wait_for_output_after(&terminal, mark, "\x1b[?1002l");
    wait_for_output_after(&terminal, mark, "\x1b[?2004l");
    let back = terminal.mark();
    std::fs::write(&release, "").unwrap();
    wait_for_output_after(&terminal, back, "\x1b[?1002h");
    let after = terminal.output_since(back);
    assert!(after.contains("\x1b[?2004h"), "{after:?}");
    quit(&mut terminal);
}

const LINK_OPEN: &str = "\x1b]8;id=";
const LINK_CLOSE: &str = "\x1b]8;;\x1b\\";

// Scenario: terminal-integration > Hyperlinks > Link in an agent message
fn a_link_is_an_osc_8_hyperlink_with_the_setting_on(version: Version) {
    let fixture = agent_said(version, "See [docs](https://example.com/docs) now");
    let mut terminal = fixture.lott(&Start {
        config: "[ui]\nhyperlinks = \"on\"\n",
        ..Start::default()
    });
    wait_for_text(&terminal, "now");
    let output = terminal.output();
    let open = output
        .find(";https://example.com/docs\x1b\\")
        .expect("the link opens");
    assert!(output[..open].contains(LINK_OPEN), "{output:?}");
    let text = output[open..].find("docs").expect("the text of the link") + open;
    let close = output[text..].find(LINK_CLOSE).expect("the link closes") + text;
    assert!(open < text && text < close, "{output:?}");
    quit(&mut terminal);

    // With `off`, no OSC 8 sequence.
    let mut terminal = fixture.lott(&Start {
        config: "[ui]\nhyperlinks = \"off\"\n",
        ..Start::default()
    });
    wait_for_text(&terminal, "now");
    assert!(!terminal.output().contains("\x1b]8;"));
    quit(&mut terminal);
}

// Scenario: terminal-integration > Hyperlinks > Automatic value with a silent terminal
// Scenario: terminal-integration > Hyperlinks > Automatic value with an answer
fn the_automatic_value_follows_the_probe_answers(version: Version) {
    let fixture = agent_said(version, "See [docs](https://example.com/docs) now");
    let mut terminal = fixture.lott(&Start {
        config: "[ui]\nhyperlinks = \"auto\"\n",
        answers: &[],
        ..Start::default()
    });
    wait_for_text(&terminal, "now");
    assert!(!terminal.output().contains("\x1b]8;"));
    quit(&mut terminal);

    let mut terminal = fixture.lott(&Start {
        config: "[ui]\nhyperlinks = \"auto\"\n",
        ..Start::default()
    });
    wait_for_text(&terminal, "now");
    wait_for_output(&terminal, ";https://example.com/docs\x1b\\");
    quit(&mut terminal);
}

// Scenario: terminal-integration > Hyperlink on more than one row > Wrapped link
fn a_wrapped_link_has_the_same_id_on_each_row(version: Version) {
    let label = vec!["word"; 30].join(" ");
    let fixture = agent_said(version, &format!("[{label}](https://example.com/docs) end"));
    let mut terminal = fixture.lott(&Start {
        config: "[ui]\nhyperlinks = \"on\"\n",
        ..Start::default()
    });
    wait_for_text(&terminal, "word word");
    let output = terminal.output();
    let ids: Vec<&str> = output
        .split(LINK_OPEN)
        .skip(1)
        .filter_map(|rest| rest.split_once(';'))
        .filter(|(_, rest)| rest.starts_with("https://example.com/docs\x1b\\"))
        .map(|(id, _)| id)
        .collect();
    assert!(ids.len() >= 2, "{output:?}");
    assert!(ids.iter().all(|id| *id == ids[0]), "{ids:?}");
    quit(&mut terminal);
}

/// The 1-based `SGR` mouse report of `button` at the 0-based cell.
fn report(button: u8, release: bool, column: u16, row: u16) -> Vec<u8> {
    let end = if release { 'm' } else { 'M' };
    format!("\x1b[<{button};{};{}{end}", column + 1, row + 1).into_bytes()
}

fn click(terminal: &mut Terminal, column: u16, row: u16) {
    terminal.press(&report(0, false, column, row));
    terminal.press(&report(0, true, column, row));
}

/// The wait for an answer before the next click on a dialog in its key guard.
const GUARD_RETRY: Duration = Duration::from_millis(50);

/// Click on a dialog until `answered` is true. A click during the key guard
/// of the dialog does nothing, so the first click after the guard answers.
fn click_after_the_key_guard(
    terminal: &mut Terminal,
    column: u16,
    row: u16,
    claim: &str,
    answered: impl Fn() -> bool,
) {
    let start = Instant::now();
    while !answered() {
        assert!(
            start.elapsed() < Duration::from_secs(10),
            "timeout: {claim}"
        );
        click(terminal, column, row);
        terminal.wait_at_most(GUARD_RETRY, |_| answered());
    }
}

/// Drag with the left button from one 0-based cell to another.
fn drag(terminal: &mut Terminal, from: (u16, u16), to: (u16, u16)) {
    terminal.press(&report(0, false, from.0, from.1));
    terminal.press(&report(32, false, to.0, to.1));
    terminal.press(&report(0, true, to.0, to.1));
}

/// The 0-based row of the first screen row that holds `text`.
fn row_of(terminal: &Terminal, text: &str) -> u16 {
    rows(terminal)
        .iter()
        .position(|row| row.contains(text))
        .unwrap_or_else(|| panic!("no row with {text:?}: {:#?}", rows(terminal)))
        .try_into()
        .unwrap()
}

fn column_of(terminal: &Terminal, row: u16, text: &str) -> u16 {
    let row = &rows(terminal)[usize::from(row)];
    let at = row.find(text).expect("the text is on the row");
    u16::try_from(row[..at].chars().count()).unwrap()
}

// Scenario: terminal-integration > Mouse setting > Mouse off
fn mouse_off_asks_for_no_events_and_ignores_them(version: Version) {
    let fixture = agent_said(version, "hi");
    let mut terminal = fixture.lott(&Start {
        config: "[ui]\nmouse = \"off\"\n",
        ..Start::default()
    });
    wait_for_text(&terminal, "hi");
    // A report that the terminal sends anyway changes nothing.
    terminal.press(b"abc");
    wait_for_text(&terminal, "abc");
    let row = row_of(&terminal, "abc");
    click(&mut terminal, 2, row);
    terminal.press(b"X");
    wait_for_text(&terminal, "abcX");
    let output = terminal.output();
    for mode in ["1000", "1002", "1003", "1006"] {
        assert!(!output.contains(&format!("?{mode}")), "{output:?}");
    }
    terminal.press(b"\x03");
    quit(&mut terminal);
}

/// An agent with a tool call whose content is the lines of a diff.
fn tool_call_with_diff(version: Version) -> Fixture {
    Fixture::with(
        version,
        Script::new()
            .handshake(agent())
            .new_session("s1", None)
            .tool_call("s1", "t1", "Edit a.txt", "completed")
            .tool_call_update(
                "s1",
                "t1",
                json!({
                    "kind": "edit",
                    "content": [{
                        "type": "diff",
                        "path": "/work/a.txt",
                        "oldText": "one\ntwo\nthree\n",
                        "newText": "one\nTWO\nthree\nfour\n",
                    }],
                }),
            )
            .then(Step::ReadAll { save: None }),
    )
}

/// A completed tool call with a text of four lines. The compact row hides the
/// text, and the open item shows it. The message `Ready.` follows the text. The text has the same form in v1 and v2.
fn tool_call_with_text(version: Version) -> Fixture {
    Fixture::with(
        version,
        Script::new()
            .handshake(agent())
            .new_session("s1", None)
            .tool_call("s1", "t1", "Edit a.txt", "completed")
            .tool_call_update(
                "s1",
                "t1",
                json!({
                    "content": [{
                        "type": "content",
                        "content": { "type": "text", "text": "one\n\ntwo\n\nthree\n\nfour" },
                    }],
                }),
            )
            // The message comes after the text, so the text is there when it shows.
            .then(Step::Write {
                line: agent_message_chunk("s1", "Ready."),
            })
            .then(Step::ReadAll { save: None }),
    )
}

// Scenario: terminal-integration > Mouse setting > Click with the wheel setting
fn a_click_with_the_wheel_setting_does_not_open_a_tool_call(version: Version) {
    let mut shown = Vec::new();
    for mouse in ["on", "wheel"] {
        let fixture = tool_call_with_text(version);
        let mut terminal = fixture.lott(&Start {
            config: &format!("[ui]\nmouse = \"{mouse}\"\n{COMPACT}"),
            ..Start::default()
        });
        wait_for_text(&terminal, "Ready.");
        let before = transcript_rows(&terminal);
        let row = row_of(&terminal, "Edit a.txt");
        click(&mut terminal, 4, row);
        // The draft is empty, and a key still reaches it. The key comes after
        // the click, so the click is done when the key shows.
        terminal.press(b"k");
        terminal.wait_until("the key reaches the draft", |t| composer_text(t) == "k");
        shown.push((
            transcript_rows(&terminal) != before,
            composer_text(&terminal),
        ));
        terminal.press(b"\x03");
        quit(&mut terminal);
    }
    assert_eq!(shown[0], (true, "k".to_owned()), "{shown:?}");
    assert_eq!(shown[1], (false, "k".to_owned()), "{shown:?}");
}

/// The rows above the composer and the footer.
fn transcript_rows(terminal: &Terminal) -> Vec<String> {
    let mut all = rows(terminal);
    all.truncate(all.len() - 4);
    all
}

/// The text of the rows under the rule of the composer, from column 4 and
/// with no send icon.
fn composer_rows(terminal: &Terminal) -> Vec<String> {
    let all = rows(terminal);
    let rule = all[..all.len() - 2]
        .iter()
        .rposition(|row| row.starts_with('─'))
        .expect("the rule of the composer");
    // The footer rule and the footer are the last two rows.
    all[rule + 1..all.len() - 2]
        .iter()
        .map(|row| {
            let text: String = row.chars().skip(4).collect();
            text.trim_end().trim_end_matches('⏎').trim_end().to_owned()
        })
        .collect()
}

/// The text of the first composer row, with no gutter.
fn composer_text(terminal: &Terminal) -> String {
    composer_rows(terminal)
        .into_iter()
        .next()
        .expect("a composer row")
}

/// A script with a permission request for the visible session `s1`.
fn permission_script() -> Script {
    Script::new()
        .handshake(agent())
        .new_session("s1", None)
        .then(Step::Write {
            line: permission_request(
                "p1",
                "s1",
                json!({ "toolCallId": "tc1", "title": "Run test" }),
                json!([
                    { "optionId": "allow", "name": "Allow", "kind": "allow_once" },
                    { "optionId": "deny", "name": "Deny", "kind": "reject_once" },
                ]),
            ),
        })
}

// Scenario: terminal-integration > Mouse click > Click table
fn the_click_table_has_its_effects(version: Version) {
    // An option of a dialog: select the option and answer with it.
    let fixture = Fixture::new(version);
    let saved = fixture.path("answers.jsonl");
    fixture.script(permission_script().then(Step::Read {
        save: Some(saved.clone()),
    }));
    let mut terminal = fixture.lott(&Start::default());
    wait_for_text(&terminal, "Permission · Run test");
    // The second option is not the selected one: the click selects it too.
    let row = row_of(&terminal, "n  Deny");
    click_after_the_key_guard(&mut terminal, 6, row, "the agent got the answer", || {
        std::fs::read_to_string(&saved).is_ok_and(|text| text.contains("\"deny\""))
    });
    drop(terminal);

    // A row of a list: select the row and accept it.
    let fixture = agent_said(version, "hi");
    let mut terminal = fixture.lott(&Start::default());
    wait_for_text(&terminal, "hi");
    terminal.press(b"\x10");
    // The filter keeps the row on the first page of the palette.
    terminal.press(b"status");
    // The partial filters "st" and "sta" show the row lower on the screen.
    // Wait until the full filter moves it to the top.
    terminal.wait_until("the filter moved the row to the top", |t| {
        rows(t)
            .iter()
            .position(|r| r.contains("Open the status view"))
            .is_some_and(|at| at < 6)
    });
    let row = row_of(&terminal, "Open the status view");
    click(&mut terminal, 6, row);
    wait_for_text(&terminal, "Status");
    wait_for_text_gone(&terminal, "Open the status view");
    drop(terminal);

    // A tool call row of the transcript: open the item, and fold it again.
    let fixture = tool_call_with_text(version);
    let mut terminal = fixture.lott(&Start {
        config: COMPACT,
        ..Start::default()
    });
    wait_for_text(&terminal, "Ready.");
    let folded = rows(&terminal);
    let row = row_of(&terminal, "Edit a.txt");
    click(&mut terminal, 4, row);
    terminal.wait_until("the tool call opens", |t| rows(t) != folded);
    // The transcript follows the end, so the row moved up.
    let row = row_of(&terminal, "Edit a.txt");
    click(&mut terminal, 4, row);
    terminal.wait_until("the tool call folds", |t| rows(t) == folded);
    drop(terminal);

    // A run row and a child row of the transcript: open each, and fold it again.
    let fixture = tool_call_with_text(version);
    let mut terminal = fixture.lott(&Start::default());
    wait_for_text(&terminal, "Ready.");
    let folded = rows(&terminal);
    let run_row = row_of(&terminal, "Used 1 tool");
    click(&mut terminal, 4, run_row);
    wait_for_text(&terminal, "Edit a.txt");
    let opened = rows(&terminal);
    let child = row_of(&terminal, "Edit a.txt");
    click(&mut terminal, 6, child);
    wait_for_text(&terminal, "four");
    // The transcript follows the end, so the row moved up.
    let child = row_of(&terminal, "Edit a.txt");
    click(&mut terminal, 6, child);
    terminal.wait_until("the child row folds", |t| rows(t) == opened);
    let run_row = row_of(&terminal, "Used 1 tool");
    click(&mut terminal, 4, run_row);
    terminal.wait_until("the run row folds", |t| rows(t) == folded);
    drop(terminal);

    // A thought row of the transcript: open the item, and fold it again.
    let fixture = Fixture::with(
        version,
        Script::new()
            .handshake(agent())
            .new_session("s1", None)
            .then(Step::Write {
                line: lott_fake_agent::session_update(
                    "s1",
                    json!({
                        "sessionUpdate": "agent_thought_chunk",
                        "content": { "type": "text", "text": "first thought\n\nsecond thought" },
                    }),
                ),
            })
            .then(Step::ReadAll { save: None }),
    );
    let mut terminal = fixture.lott(&Start {
        config: "[transcript]\nthoughts = \"folded\"\n",
        ..Start::default()
    });
    wait_for_text(&terminal, "Thought ·");
    assert!(!flowing_text(&terminal.screen()).contains("second thought"));
    let folded = rows(&terminal);
    let row = row_of(&terminal, "Thought ·");
    click(&mut terminal, 4, row);
    wait_for_text(&terminal, "second thought");
    // The open thought has no mark row: click its first row.
    let row = row_of(&terminal, "first thought");
    click(&mut terminal, 4, row);
    terminal.wait_until("the thought folds", |t| rows(t) == folded);
    drop(terminal);

    // A cell of the composer: move the caret there.
    let fixture = agent_said(version, "hi");
    let mut terminal = fixture.lott(&Start::default());
    wait_for_text(&terminal, "hi");
    terminal.press(b"abc");
    wait_for_text(&terminal, "abc");
    let row = row_of(&terminal, "abc");
    click(&mut terminal, 5, row);
    terminal.press(b"X");
    wait_for_text(&terminal, "aXbc");
    drop(terminal);

    // The mark `↓ N new`: scroll to the end and follow.
    let fixture = Fixture::new(version);
    let paragraphs: Vec<String> = (0..50).map(|n| format!("line {n:03}")).collect();
    fixture.script(
        Script::new()
            .handshake(agent())
            .new_session("s1", None)
            .then(Step::Write {
                line: agent_message_chunk("s1", &paragraphs.join("\n\n")),
            })
            .wait_for(&fixture.go())
            .tool_call("s1", "t9", "Late tool", "completed")
            .then(Step::ReadAll { save: None }),
    );
    let mut terminal = fixture.lott(&Start {
        config: COMPACT,
        ..Start::default()
    });
    wait_for_text(&terminal, "line 049");
    terminal.press(&wheel_up(10, 5));
    terminal.wait_until("the transcript scrolled", |t| {
        !flowing_text(&t.screen()).contains("line 049")
    });
    fixture.touch_go();
    wait_for_text(&terminal, "1 new");
    let row = row_of(&terminal, "1 new");
    click(&mut terminal, 3, row);
    wait_for_text(&terminal, "Late tool");
    wait_for_text_gone(&terminal, "1 new");
}

// Scenario: terminal-integration > Mouse click > Click on a run row
fn click_on_a_run_row(version: Version) {
    let fixture = tool_call_with_text(version);
    let mut terminal = fixture.lott(&Start::default());
    wait_for_text(&terminal, "Ready.");
    let folded = rows(&terminal);
    let row = row_of(&terminal, "Used 1 tool");
    click(&mut terminal, 4, row);
    wait_for_text(&terminal, "Edit a.txt");
    // The scenario has a second between the clicks. The wait is for that
    // time, not for an effect.
    terminal.wait_at_most(Duration::from_secs(1), |_| false);
    let row = row_of(&terminal, "Used 1 tool");
    click(&mut terminal, 4, row);
    terminal.wait_until("the run row folds", |t| rows(t) == folded);
}

// Scenario: terminal-integration > Mouse click > Click on a tool row
fn click_on_a_tool_row(version: Version) {
    let fixture = Fixture::with(
        version,
        Script::new()
            .handshake(agent())
            .new_session("s1", None)
            .tool_call("s1", "t1", "Run ls", "completed")
            .tool_call_update(
                "s1",
                "t1",
                json!({
                    "kind": "execute",
                    "content": [{
                        "type": "content",
                        "content": { "type": "text", "text": "l1\n\nl2\n\nl3" },
                    }],
                }),
            )
            .then(Step::Write {
                line: agent_message_chunk("s1", "Ready."),
            })
            .then(Step::ReadAll { save: None }),
    );
    let mut terminal = fixture.lott(&Start {
        config: COMPACT,
        ..Start::default()
    });
    wait_for_text(&terminal, "Ready.");
    let folded = rows(&terminal);
    assert!(!flowing_text(&terminal.screen()).contains("l3"));
    let row = row_of(&terminal, "Run ls");
    click(&mut terminal, 4, row);
    wait_for_text(&terminal, "l3");
    // The scenario has a second between the clicks. The wait is for that
    // time, not for an effect.
    terminal.wait_at_most(Duration::from_secs(1), |_| false);
    // The transcript follows the end, so the row moved up.
    let row = row_of(&terminal, "Run ls");
    click(&mut terminal, 4, row);
    terminal.wait_until("the tool row folds", |t| rows(t) == folded);
}

/// A permission option that the window of the dialog cuts still answers with
/// a click on its visible rows.
fn a_cut_permission_option_answers_with_a_click_on_its_visible_rows(version: Version) {
    let long = vec!["wrapping"; 40].join(" ");
    let fixture = Fixture::new(version);
    let saved = fixture.path("answers.jsonl");
    fixture.script(
        Script::new()
            .handshake(agent())
            .new_session("s1", None)
            .then(Step::Write {
                line: permission_request(
                    "p1",
                    "s1",
                    json!({ "toolCallId": "tc1", "title": "Run test" }),
                    json!([
                        { "optionId": "allow", "name": "Allow", "kind": "allow_once" },
                        { "optionId": "long", "name": long, "kind": "allow_always" },
                        { "optionId": "deny", "name": "Deny", "kind": "reject_once" },
                    ]),
                ),
            })
            .then(Step::Read {
                save: Some(saved.clone()),
            }),
    );
    let mut terminal = fixture.lott(&Start::default());
    wait_for_text(&terminal, "Permission · Run test");
    // A short screen: the window shows a part of the long option only. The
    // screen of the test replays the old frames at the new size, so wait
    // for the frame that `lott` draws after the resize: it clears the screen.
    let mark = terminal.mark();
    terminal.resize(100, 10);
    terminal.wait_until("the long option is cut", |t| {
        let all = rows(t);
        t.output_since(mark).contains("\x1b[2J")
            && all.iter().any(|row| row.contains("a  wrapping"))
            && !all.iter().any(|row| row.contains("n  Deny"))
    });
    // The last visible row of the long option is a wrapped row without its number.
    let all = rows(&terminal);
    let first = all
        .iter()
        .position(|row| row.contains("a  wrapping"))
        .unwrap();
    let last = all
        .iter()
        .rposition(|row| row.contains("wrapping"))
        .unwrap();
    assert!(last >= first);
    let last = u16::try_from(last).unwrap();
    click_after_the_key_guard(
        &mut terminal,
        20,
        last,
        "the agent got the cut option",
        || std::fs::read_to_string(&saved).is_ok_and(|text| text.contains("\"long\"")),
    );
}

// Scenario: terminal-integration > Mouse click > Click during the key guard
fn a_click_during_the_key_guard_sends_no_answer(version: Version) {
    let fixture = Fixture::new(version);
    let saved = fixture.path("answers.jsonl");
    fixture.script(permission_script().then(Step::Read {
        save: Some(saved.clone()),
    }));
    let mut terminal = fixture.lott(&Start::default());
    wait_for_text(&terminal, "Permission · Run test");
    let row = row_of(&terminal, "y  Allow");
    click(&mut terminal, 4, row);
    // `lott` reads its input in order. After the guard, the key `n` answers
    // "deny". So the first answer is "deny" only if the click sent none.
    let answered = || saved.exists();
    while !answered() {
        terminal.press(b"n");
        terminal.wait_at_most(GUARD_RETRY, |_| answered());
    }
    terminal.wait_until("the agent got the answer", |_| {
        std::fs::read_to_string(&saved).is_ok_and(|text| text.ends_with('\n'))
    });
    let answer = std::fs::read_to_string(&saved).unwrap();
    assert!(answer.contains("\"deny\""), "{answer}");
    assert!(
        !answer.contains("\"allow\""),
        "the click answered: {answer}"
    );
}

// Scenario: terminal-integration > Mouse click > Click on plain text
fn a_click_on_plain_text_changes_nothing(version: Version) {
    let fixture = agent_said(version, "plain words");
    let mut terminal = fixture.lott(&Start::default());
    wait_for_text(&terminal, "plain words");
    let before = rows(&terminal);
    let row = row_of(&terminal, "plain words");
    click(&mut terminal, 3, row);
    terminal.press(b"k");
    wait_for_text(&terminal, "k");
    let mut after = rows(&terminal);
    let mut expected = before;
    // Only the composer line and the footer differ. The hint of the footer
    // follows the draft, and the draft now has `k`.
    let composer = after.len() - 3;
    let footer = after.len() - 1;
    for row in [composer, footer] {
        after[row] = String::new();
        expected[row] = String::new();
    }
    assert_eq!(after, expected);
}

fn the_wheel_scrolls_a_list_a_viewer_and_the_composer(version: Version) {
    // A list: the wheel moves the selection by 3 rows.
    let fixture = agent_said(version, "hi");
    let mut terminal = fixture.lott(&Start::default());
    wait_for_text(&terminal, "hi");
    terminal.press(b"\x10");
    wait_for_text(&terminal, "Send the draft, or put it in the queue");
    let selected = |t: &Terminal| -> usize {
        let screen = t.screen();
        (0..30u16)
            .find(|&row| screen.cell(row, 1).is_some_and(|cell| cell.inverse()))
            .map_or(usize::MAX, usize::from)
    };
    let first = selected(&terminal);
    terminal.press(&report(65, false, 10, first as u16 + 1));
    terminal.wait_until("the selection moved by 3", |t| selected(t) == first + 3);
    drop(terminal);

    // The composer: the wheel scrolls the view by 3 rows, and the caret stays.
    let fixture = agent_said(version, "hi");
    let mut terminal = fixture.lott(&Start::default());
    wait_for_text(&terminal, "hi");
    let lines: Vec<String> = (1..=15).map(|n| format!("row{n:02}")).collect();
    // A backslash before Enter makes a line break.
    terminal.press(lines.join("\\\r").as_bytes());
    wait_for_text(&terminal, "row15");
    let before = composer_rows(&terminal);
    assert_eq!(before.first().map(String::as_str), Some("row06"));
    let screen_rows = u16::from(terminal.screen().size().0);
    terminal.press(&wheel_up(2, screen_rows - 3));
    terminal.wait_until("the view scrolled by 3 rows", |t| {
        composer_rows(t).first().map(String::as_str) == Some("row03")
    });
    // The caret stayed at the end of the draft, so a key inserts there.
    terminal.press(b"X");
    wait_for_text(&terminal, "row15X");
    drop(terminal);

    // A viewer: the wheel scrolls it by 3 rows.
    let items: Vec<String> = (0..60).map(|n| format!("- item {n:03}")).collect();
    let fixture = agent_said(version, &items.join("\n"));
    let mut terminal = fixture.lott(&Start::default());
    wait_for_text(&terminal, "item 059");
    terminal.press(b"\x1bOR");
    // The viewer opens at the end. Its title rule shows the item count, and
    // the frame that draws the viewer draws that rule with the rows.
    terminal.wait_until("the viewer shows its end", |t| {
        rows(t).iter().any(|row| row.contains("item 1 of 1"))
    });
    let before = rows(&terminal);
    terminal.press(&wheel_up(10, 5));
    terminal.wait_until("the viewer scrolled by 3 rows", |t| {
        rows(t)[4..9] == before[1..6]
    });
}

/// A fixture whose agent said the paragraphs `texts`, with the clipboard program `pbcopy`.
fn said_paragraphs(version: Version, texts: &[&str]) -> (Fixture, PathBuf) {
    let fixture = agent_said(version, &texts.join("\n\n"));
    let pbcopy = fixture.install_clipboard_program("pbcopy", 0);
    (fixture, pbcopy)
}

// Scenario: terminal-integration > Mouse selection > Drag over two rows
fn a_drag_copies_the_selected_rows(version: Version) {
    // The two lines of a code block are two adjacent rows.
    let fixture = agent_said(version, "```\nalpha one\nbeta two\n```");
    let pbcopy = fixture.install_clipboard_program("pbcopy", 0);
    let mut terminal = fixture.lott(&Start::default());
    wait_for_text(&terminal, "beta two");
    let first = row_of(&terminal, "alpha one");
    let second = row_of(&terminal, "beta two");
    assert_eq!(second, first + 1);
    let column = column_of(&terminal, first, "alpha one");
    drag(&mut terminal, (column + 6, first), (column + 3, second));
    // The footer shows `Copied 2 lines` and ` (` with the clipboard path.
    wait_for_text(&terminal, "Copied 2 lines (pbcopy)");
    wait_for_file(&terminal, &pbcopy, "one\nbeta");
    drop(terminal);

    let (fixture, pbcopy) = said_paragraphs(version, &["alpha one", "beta two"]);
    let mut terminal = fixture.lott(&Start::default());
    wait_for_text(&terminal, "beta two");
    let first = row_of(&terminal, "alpha one");
    // The text starts after the gutter: the copy leaves the gutter out.
    let column = column_of(&terminal, first, "alpha one");
    drag(&mut terminal, (column, first), (column + 8, first));
    wait_for_text(&terminal, "Copied 1 line (pbcopy)");
    wait_for_file(&terminal, &pbcopy, "alpha one");
}

// Scenario: terminal-integration > Mouse selection > Key after a selection
fn the_next_key_clears_the_selection(version: Version) {
    let (fixture, _) = said_paragraphs(version, &["alpha one", "beta two"]);
    let mut terminal = fixture.lott(&Start::default());
    wait_for_text(&terminal, "beta two");
    let first = row_of(&terminal, "alpha one");
    let inverse_cells = |t: &Terminal| -> usize {
        let screen = t.screen();
        (0..26u16)
            .flat_map(|row| (0..40u16).map(move |col| (row, col)))
            .filter(|&(row, col)| screen.cell(row, col).is_some_and(|cell| cell.inverse()))
            .count()
    };
    assert_eq!(inverse_cells(&terminal), 0);
    drag(&mut terminal, (0, first), (8, first));
    wait_for_text(&terminal, "Copied 1 line");
    // The selection shows with the role of the theme.
    assert_eq!(inverse_cells(&terminal), 9);
    terminal.press(b"\x1b[B");
    terminal.wait_until("no cell shows as selected", |t| inverse_cells(t) == 0);
}

// Scenario: terminal-integration > Message after a copy > Three lines with the terminal clipboard
// Scenario: terminal-integration > Message after a copy > One line with a program
fn the_copy_message_names_lines_and_path(version: Version) {
    let fixture = agent_said(version, "one\n\ntwo\n\nthree");
    let mut terminal = fixture.lott(&Start {
        config: "[terminal]\nclipboard = \"osc52\"\n",
        ..Start::default()
    });
    wait_for_text(&terminal, "three");
    let first = row_of(&terminal, "one");
    // `one`, a blank row and `two`: three lines.
    drag(&mut terminal, (0, first), (2, first + 2));
    wait_for_text(&terminal, "Copied 3 lines (osc52)");
    drop(terminal);

    let (fixture, _) = said_paragraphs(version, &["solo"]);
    let mut terminal = fixture.lott(&Start::default());
    wait_for_text(&terminal, "solo");
    let row = row_of(&terminal, "solo");
    drag(&mut terminal, (0, row), (3, row));
    wait_for_text(&terminal, "Copied 1 line (pbcopy)");
}

// Scenario: terminal-integration > Text of a mouse selection > Wrapped line
fn a_wrapped_line_is_one_line_in_the_copy(version: Version) {
    // A wrap between words that have more than one space keeps the spaces.
    let spaced = vec!["word"; 20].join("   ");
    let (fixture, pbcopy) = said_paragraphs(version, &[&spaced]);
    let mut terminal = fixture.lott(&Start::default());
    wait_for_text(&terminal, "word");
    let first = row_of(&terminal, "word");
    drag(&mut terminal, (0, first), (99, first + 1));
    wait_for_text(&terminal, "Copied 1 line (pbcopy)");
    wait_for_file(&terminal, &pbcopy, &spaced);
    drop(terminal);
    // A wrap inside a word or a code line adds no space to the copy.
    let token = "x".repeat(150);
    let (fixture, pbcopy) = said_paragraphs(version, &[&token]);
    let mut terminal = fixture.lott(&Start::default());
    wait_for_text(&terminal, "xxxx");
    let first = row_of(&terminal, "xxxx");
    drag(&mut terminal, (0, first), (99, first + 1));
    wait_for_text(&terminal, "Copied 1 line (pbcopy)");
    wait_for_file(&terminal, &pbcopy, &token);
    drop(terminal);
    let code = format!("a {}", "b ".repeat(60));
    let (fixture, pbcopy) = said_paragraphs(version, &[&format!("```\n{}\n```", code.trim_end())]);
    let mut terminal = fixture.lott(&Start::default());
    wait_for_text(&terminal, "b b b");
    let first = row_of(&terminal, "a b b");
    drag(&mut terminal, (0, first), (99, first + 1));
    wait_for_text(&terminal, "Copied 1 line (pbcopy)");
    wait_for_file(&terminal, &pbcopy, code.trim_end());
    drop(terminal);

    let words = vec!["word"; 30].join(" ");
    let (fixture, pbcopy) = said_paragraphs(version, &[&words]);
    let mut terminal = fixture.lott(&Start::default());
    wait_for_text(&terminal, "word");
    let first = row_of(&terminal, "word");
    drag(&mut terminal, (0, first), (99, first + 1));
    wait_for_text(&terminal, "Copied 1 line (pbcopy)");
    wait_for_file(&terminal, &pbcopy, &words);
}

// Scenario: terminal-integration > Text of a mouse selection > Diff with line numbers
// Only v1: line numbers come from `oldText` and `newText`. A v2 diff shows its `patch`
// lines with no line numbers (acp-v2 > Diff content of version 2, tool-calls).
fn a_diff_copies_without_line_numbers(version: Version) {
    let fixture = tool_call_with_diff(version);
    let pbcopy = fixture.install_clipboard_program("pbcopy", 0);
    let mut terminal = fixture.lott(&Start {
        // A diff shows only in an opened run: full detail opens each run.
        config: "[transcript]\ndetail = \"full\"\n",
        ..Start::default()
    });
    wait_for_text(&terminal, "four");
    let top = row_of(&terminal, "one");
    drag(&mut terminal, (0, top), (30, top + 2));
    wait_for_text(&terminal, "Copied 3 lines (pbcopy)");
    terminal.wait_until("the diff is copied", |_| {
        std::fs::read_to_string(&pbcopy).is_ok_and(|text| {
            text.lines().count() == 3 && !text.chars().any(|c| c.is_ascii_digit())
        })
    });
}

const WHEEL_UP: &[u8] = b"\x1b[<64;10;5M";
const WHEEL_DOWN: &[u8] = b"\x1b[<65;10;5M";
const BEGIN_FRAME: &str = "\x1b[?2026h";
const END_FRAME: &str = "\x1b[?2026l";
const SYNC_ANSWER: &[u8] = b"\x1b[?2026;2$y\x1b[?62;c";

/// Number every row so a test can see the exact scroll distance.
fn numbered_rows(count: usize) -> String {
    let lines: Vec<_> = (0..count).map(|row| format!("row {row:03}")).collect();
    lines.join("  \n")
}

fn numbered_timeline(version: Version, count: usize) -> Fixture {
    agent_said(version, &numbered_rows(count))
}

fn scroll_terminal(fixture: &Fixture, last: &str) -> Terminal {
    let terminal = fixture.lott(&Start {
        answers: SYNC_ANSWER,
        ..Start::default()
    });
    terminal.wait_until("the timeline frame is complete", |t| {
        let output = t.output();
        output.rfind(END_FRAME) > output.rfind(BEGIN_FRAME) && t.screen().contents().contains(last)
    });
    terminal
}

fn top_scroll_row(terminal: &Terminal) -> Option<String> {
    rows(terminal)
        .into_iter()
        .find_map(|row| row.find("row ").map(|index| row[index..].to_owned()))
}

fn wait_for_scroll_row(terminal: &Terminal, mark: usize, row: &str) {
    terminal.wait_until(row, |t| {
        t.output_since(mark).ends_with(END_FRAME) && top_scroll_row(t).as_deref() == Some(row)
    });
}

// Scenario: terminal-integration > Burst of events > Wheel steps in one write
fn wheel_steps_in_one_write_give_few_frames(version: Version) {
    let fixture = numbered_timeline(version, 500);
    let mut terminal = scroll_terminal(&fixture, "row 499");
    let mark = terminal.mark();
    terminal.press(&WHEEL_UP.repeat(40));
    wait_for_scroll_row(&terminal, mark, "row 354");
    let output = terminal.output_since(mark);
    assert!(output.matches(BEGIN_FRAME).count() <= 4, "{output:?}");
}

// Scenario: terminal-integration > Burst of events > Click after a wheel step in one write
fn a_click_after_a_wheel_step_hits_the_scrolled_row(version: Version) {
    let fixture = Fixture::with(
        version,
        Script::new()
            .handshake(agent())
            .new_session("s1", None)
            .then(Step::Write {
                line: agent_message_chunk("s1", &["first"; 10].join("  \n")),
            })
            .tool_call("s1", "t1", "Edit a.txt", "completed")
            .then(Step::Write {
                line: agent_message_chunk("s1", &["filler"; 18].join("  \n")),
            })
            .then(Step::ReadAll { save: None }),
    );
    let mut terminal = scroll_terminal(&fixture, "filler");
    let folded = row_of(&terminal, "Used 1 tool");
    let mut burst = WHEEL_UP.to_vec();
    burst.extend(report(0, false, 4, folded + 3));
    burst.extend(report(0, true, 4, folded + 3));
    terminal.press(&burst);
    wait_for_text(&terminal, "Edit a.txt");
}

// Scenario: terminal-integration > Burst of events > Key after wheel steps in one write
fn a_key_after_wheel_steps_in_one_write_reaches_the_draft(version: Version) {
    let fixture = numbered_timeline(version, 500);
    let mut terminal = scroll_terminal(&fixture, "row 499");
    let mark = terminal.mark();
    let mut burst = WHEEL_UP.repeat(5);
    burst.push(b'x');
    terminal.press(&burst);
    wait_for_scroll_row(&terminal, mark, "row 459");
    terminal.wait_until("the draft shows x", |t| composer_text(t) == "x");
}

// Scenario: terminal-integration > Wheel steps in a burst > Steps past the top
fn steps_past_the_top_are_not_kept(version: Version) {
    let fixture = numbered_timeline(version, 60);
    let mut terminal = scroll_terminal(&fixture, "row 059");
    let mark = terminal.mark();
    terminal.resize(100, 24);
    wait_for_scroll_row(&terminal, mark, "row 040");
    let mark = terminal.mark();
    terminal.press(&[WHEEL_UP.repeat(100), WHEEL_DOWN.to_vec()].concat());
    wait_for_scroll_row(&terminal, mark, "row 003");
}

// Scenario: terminal-integration > Wheel steps in a burst > Change of direction
fn a_change_of_direction_in_one_write_adds_each_step(version: Version) {
    let fixture = numbered_timeline(version, 500);
    let mut terminal = scroll_terminal(&fixture, "row 499");
    let mark = terminal.mark();
    terminal.press(&[WHEEL_UP.repeat(10), WHEEL_DOWN.repeat(4)].concat());
    wait_for_scroll_row(&terminal, mark, "row 456");
}

// Scenario: terminal-integration > Wheel steps in a burst > Steps past the end
fn steps_past_the_end_follow_the_end(version: Version) {
    let fixture = Fixture::new(version);
    fixture.script(
        Script::new()
            .handshake(agent())
            .new_session("s1", None)
            .then(Step::Write {
                line: agent_message_chunk("s1", &numbered_rows(500)),
            })
            .wait_for(&fixture.go())
            .then(Step::Write {
                line: agent_message_chunk("s1", "  \nnew last row"),
            })
            .then(Step::ReadAll { save: None }),
    );
    let mut terminal = scroll_terminal(&fixture, "row 499");
    let mark = terminal.mark();
    terminal.press(&WHEEL_UP.repeat(2));
    wait_for_scroll_row(&terminal, mark, "row 468");
    let mark = terminal.mark();
    terminal.press(&WHEEL_DOWN.repeat(10));
    wait_for_scroll_row(&terminal, mark, "row 474");
    fixture.touch_go();
    wait_for_text(&terminal, "new last row");
}

// Scenario: terminal-integration > Frame pacing > One step after a quiet time
fn one_step_after_a_quiet_time_draws(version: Version) {
    let fixture = numbered_timeline(version, 500);
    let mut terminal = scroll_terminal(&fixture, "row 499");
    // The scenario requires a quiet interval before the input.
    let quiet = terminal.mark();
    assert!(!terminal.wait_at_most(Duration::from_secs(1), |t| {
        t.output_since(quiet).contains(BEGIN_FRAME)
    }));
    let mark = terminal.mark();
    terminal.press(WHEEL_UP);
    wait_for_scroll_row(&terminal, mark, "row 471");
}

// Scenario: terminal-integration > Frame pacing > Steps with short times between them
fn steps_with_short_times_give_one_frame_for_each_16_ms(version: Version) {
    let fixture = numbered_timeline(version, 500);
    let mut terminal = scroll_terminal(&fixture, "row 499");
    let mark = terminal.mark();
    let start = Instant::now();
    for step in 0..100 {
        // Set the input rate specified by the scenario.
        let at = start + Duration::from_millis(2 * step);
        std::thread::sleep(at.saturating_duration_since(Instant::now()));
        terminal.press(WHEEL_UP);
    }
    wait_for_scroll_row(&terminal, mark, "row 174");
    let limit = start.elapsed().as_millis() / 16 + 1;
    let frames = terminal.output_since(mark).matches(BEGIN_FRAME).count();
    assert!(frames as u128 <= limit, "{frames} frames, limit {limit}");
}

// Scenario: terminal-integration > Frame pacing > Steps with no pause
fn steps_with_no_pause_still_give_frames(version: Version) {
    let fixture = numbered_timeline(version, 500);
    let mut terminal = scroll_terminal(&fixture, "row 499");
    let mark = terminal.mark();
    let deadline = Instant::now() + Duration::from_secs(2);
    loop {
        terminal.press(&WHEEL_UP.repeat(40));
        if terminal.output_since(mark).contains(END_FRAME)
            && top_scroll_row(&terminal).as_deref() != Some("row 474")
        {
            break;
        }
        assert!(Instant::now() < deadline, "no frame during the burst");
    }
}
