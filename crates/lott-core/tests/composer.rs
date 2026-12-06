//! State tests of the `composer` capability: editing, cursor movement,
//! deletion, line breaks, paste, placeholder and grapheme clusters.

use std::path::PathBuf;

use lott_core::model::{ReportedState, SessionEvent, SessionUpdate, StateReport};
use lott_core::shell::{Dialog, Focus};
use lott_core::{AgentEvent, Event, Exit, Key, KeyCode, Modifiers, State, action};

fn apply(state: &mut State, events: impl IntoIterator<Item = Event>) {
    for event in events {
        state.update(event);
    }
}

fn typed(text: &str) -> Vec<Event> {
    text.chars()
        .map(|c| Event::Key(Key::plain(KeyCode::Char(c))))
        .collect()
}

fn key(name: &str) -> Event {
    Event::Key(Key::parse(name).expect("valid key name"))
}

fn run(id: &str) -> Event {
    Event::Run(action::action(id).expect("action exists"))
}

fn opened(id: &str) -> Event {
    Event::Agent(AgentEvent::Session(SessionEvent::Opened {
        id: id.into(),
        cwd: PathBuf::from("/work"),
        additional_directories: Vec::new(),
    }))
}

fn running(id: &str) -> Event {
    Event::Agent(AgentEvent::Session(SessionEvent::Update {
        session: id.into(),
        time: None,
        update: SessionUpdate::State(StateReport {
            state: ReportedState::Running,
            stop_reason: None,
            background: None,
        }),
    }))
}

// Scenario: composer > Typed text > Type in the middle
#[test]
fn typing_in_the_middle_inserts_at_the_cursor() {
    let mut state = State::default();
    apply(&mut state, typed("ac"));
    state.update(key("left"));

    apply(&mut state, typed("b"));
    assert_eq!(state.draft(), "abc");
    assert_eq!(state.composer().cursor(), 2);

    // The cursor is directly after `b`, so another character lands before `c`.
    apply(&mut state, typed("X"));
    assert_eq!(state.draft(), "abXc");
}

// Scenario: composer > Cursor actions > Cursor action table
#[test]
fn each_cursor_action_moves_to_its_table_position() {
    // edit.char_left across a line break
    let mut state = State::default();
    apply(&mut state, typed("ab"));
    state.update(key("ctrl+j"));
    apply(&mut state, typed("c"));
    state.update(run("edit.char_left"));
    state.update(run("edit.char_left"));
    apply(&mut state, typed("X"));
    assert_eq!(state.draft(), "abX\nc");

    // edit.char_right across a line break
    state.update(run("edit.char_right"));
    apply(&mut state, typed("Y"));
    assert_eq!(state.draft(), "abX\nYc");

    // edit.word_left and edit.word_right
    let mut state = State::default();
    apply(&mut state, typed("one two_three four"));
    state.update(run("edit.word_left"));
    apply(&mut state, typed("|"));
    assert_eq!(state.draft(), "one two_three |four");
    state.update(run("edit.word_right"));
    apply(&mut state, typed("!"));
    assert_eq!(state.draft(), "one two_three |four!");

    // edit.line_start and edit.line_end
    let mut state = State::default();
    apply(&mut state, typed("first"));
    state.update(key("ctrl+j"));
    apply(&mut state, typed("second"));
    state.update(run("edit.line_start"));
    apply(&mut state, typed("["));
    state.update(run("edit.line_end"));
    apply(&mut state, typed("]"));
    assert_eq!(state.draft(), "first\n[second]");

    // edit.up and edit.down
    state.update(run("edit.up"));
    apply(&mut state, typed("^"));
    assert_eq!(state.draft(), "first^\n[second]");
    state.update(run("edit.down"));
    apply(&mut state, typed("v"));
    assert_eq!(state.draft(), "first^\n[seconvd]");

    // No-ops at boundaries change nothing.
    let mut state = State::default();
    apply(&mut state, typed("a"));
    let at_end = state.composer().cursor();
    state.update(run("edit.char_right"));
    state.update(run("edit.down"));
    assert_eq!(state.composer().cursor(), at_end);
    state.update(run("edit.char_left"));
    assert_eq!(state.composer().cursor(), 0);
    state.update(run("edit.char_left"));
    state.update(run("edit.up"));
    assert_eq!(state.composer().cursor(), 0);
}

// Scenario: composer > Cursor actions > Word movement
#[test]
fn word_left_two_times_moves_before_the_second_word() {
    let mut state = State::default();
    apply(&mut state, typed("fix the_test now"));

    state.update(run("edit.word_left"));
    state.update(run("edit.word_left"));
    apply(&mut state, typed("!"));

    assert_eq!(state.draft(), "fix !the_test now");
}

// Scenario: composer > Cursor actions > Line start of a wrapped line
#[test]
fn ctrl_a_on_a_wrapped_line_moves_to_the_start_of_the_first_visual_row() {
    let mut state = State::default();
    // 12 screen columns -> 10 text columns inside the border.
    state.update(Event::Resize {
        columns: 12,
        rows: 24,
    });
    apply(&mut state, typed("0123456789abcdefghij12345"));
    let layout = state.composer().layout(10);
    assert_eq!(layout.rows.len(), 3);
    assert_eq!(layout.cursor_row, 2);

    state.update(key("ctrl+a"));

    let layout = state.composer().layout(10);
    assert_eq!(state.composer().cursor(), 0);
    assert_eq!(layout.cursor_row, 0);
    assert_eq!(layout.cursor_col, 0);
}

// Scenario: composer > Column of vertical movement > Short row between long rows
#[test]
fn vertical_movement_keeps_the_starting_column_across_a_short_row() {
    let mut state = State::default();
    apply(&mut state, typed("abcdef"));
    state.update(key("ctrl+j"));
    apply(&mut state, typed("ab"));
    state.update(key("ctrl+j"));
    apply(&mut state, typed("abcdef"));
    // Put cursor after `e` in the third line (one left from the end).
    state.update(key("left"));

    state.update(key("up"));
    assert_eq!(state.composer().cursor(), "abcdef\nab".len());

    state.update(key("up"));
    assert_eq!(state.composer().cursor(), "abcde".len());
    apply(&mut state, typed("!"));
    assert_eq!(state.draft(), "abcde!f\nab\nabcdef");
}

// Scenario: composer > Delete actions > Delete action table
#[test]
fn each_delete_action_removes_the_text_of_its_row() {
    // edit.delete_back
    let mut state = State::default();
    apply(&mut state, typed("abc"));
    state.update(run("edit.delete_back"));
    assert_eq!(state.draft(), "ab");

    // edit.delete_forward
    let mut state = State::default();
    apply(&mut state, typed("abc"));
    state.update(key("left"));
    state.update(key("left"));
    state.update(run("edit.delete_forward"));
    assert_eq!(state.draft(), "ac");

    // edit.delete_forward_or_quit on non-empty draft
    let mut state = State::default();
    apply(&mut state, typed("abc"));
    state.update(key("left"));
    state.update(key("left"));
    state.update(run("edit.delete_forward_or_quit"));
    assert_eq!(state.draft(), "ac");
    assert_eq!(state.exit(), None);

    // edit.delete_word_back
    let mut state = State::default();
    apply(&mut state, typed("one two"));
    state.update(run("edit.delete_word_back"));
    assert_eq!(state.draft(), "one ");

    // edit.delete_word_forward
    let mut state = State::default();
    apply(&mut state, typed("one two"));
    state.update(key("home"));
    state.update(run("edit.delete_word_forward"));
    assert_eq!(state.draft(), " two");

    // edit.kill_line_end
    let mut state = State::default();
    apply(&mut state, typed("one two"));
    state.update(key("home"));
    state.update(key("right"));
    state.update(key("right"));
    state.update(key("right"));
    state.update(run("edit.kill_line_end"));
    assert_eq!(state.draft(), "one");

    // edit.kill_line_start
    let mut state = State::default();
    apply(&mut state, typed("one two"));
    state.update(key("left"));
    state.update(key("left"));
    state.update(key("left"));
    state.update(run("edit.kill_line_start"));
    assert_eq!(state.draft(), "two");

    // A line break counts as one character for delete_back.
    let mut state = State::default();
    apply(&mut state, typed("one"));
    state.update(key("ctrl+j"));
    apply(&mut state, typed("two"));
    state.update(key("home"));
    state.update(key("backspace"));
    assert_eq!(state.draft(), "onetwo");
}

// Scenario: composer > Delete actions > Kill at the end of a line
#[test]
fn ctrl_k_at_the_end_of_a_line_removes_the_line_break() {
    let mut state = State::default();
    apply(&mut state, typed("one"));
    state.update(key("ctrl+j"));
    apply(&mut state, typed("two"));
    assert_eq!(state.draft(), "one\ntwo");
    state.update(key("up"));
    state.update(key("end"));

    state.update(key("ctrl+k"));

    assert_eq!(state.draft(), "onetwo");
}

// Scenario: composer > Delete actions > Delete a word back
#[test]
fn ctrl_w_removes_the_word_before_the_cursor() {
    let mut state = State::default();
    apply(&mut state, typed("run the tests"));

    state.update(key("ctrl+w"));

    assert_eq!(state.draft(), "run the ");
}

// Scenario: composer > Delete forward in an empty draft > Ctrl+D in an empty draft
#[test]
fn ctrl_d_in_an_empty_draft_runs_app_quit() {
    let mut state = State::default();

    state.update(key("ctrl+d"));

    assert_eq!(state.exit(), Some(Exit::Quit));

    // When a session works, app.quit opens the quit confirmation dialog.
    let mut busy = State::default();
    apply(&mut busy, [opened("s1"), running("s1"), key("ctrl+d")]);
    assert_eq!(busy.exit(), None);
    assert_eq!(busy.focus(), Focus::Dialog(Dialog::Quit { working: 1 }));
}

// Scenario: composer > Delete forward in an empty draft > Ctrl+D at the end of a draft with text
#[test]
fn ctrl_d_at_the_end_of_a_non_empty_draft_does_not_quit() {
    let mut state = State::default();
    apply(&mut state, typed("abc"));

    state.update(key("ctrl+d"));

    assert_eq!(state.draft(), "abc");
    assert_eq!(state.exit(), None);
}

// Scenario: composer > Delete forward in an empty draft > Ctrl+D in a draft with text
#[test]
fn ctrl_d_in_a_draft_deletes_the_character_after_the_cursor() {
    let mut state = State::default();
    apply(&mut state, typed("abc"));
    state.update(key("left"));
    state.update(key("left"));

    state.update(key("ctrl+d"));

    assert_eq!(state.draft(), "ac");
    assert_eq!(state.exit(), None);
}

// Scenario: composer > Delete forward in an empty draft > Delete in an empty draft
#[test]
fn delete_in_an_empty_draft_does_not_quit() {
    let mut state = State::default();

    state.update(key("delete"));

    assert_eq!(state.draft(), "");
    assert_eq!(state.exit(), None);
}

// Scenario: composer > Line break > New line action
#[test]
fn ctrl_j_inserts_a_line_break_without_submitting() {
    let mut state = State::default();
    apply(&mut state, typed("one"));

    state.update(key("ctrl+j"));
    apply(&mut state, typed("two"));

    assert_eq!(state.draft(), "one\ntwo");
    assert_eq!(state.take_submitted(), None);
}

// Scenario: composer > Line break > Backslash and Enter
#[test]
fn backslash_before_cursor_and_enter_inserts_a_line_break() {
    let mut state = State::default();
    apply(&mut state, typed(r"one\"));

    state.update(Event::Key(Key::new(Modifiers::NONE, KeyCode::Enter)));

    assert_eq!(state.draft(), "one\n");
    assert_eq!(state.take_submitted(), None);
}

// Scenario: composer > Line break > Backslash that is not before the cursor
#[test]
fn enter_with_backslash_not_before_cursor_runs_prompt_submit() {
    let mut state = State::default();
    apply(&mut state, typed(r"a\b"));

    state.update(Event::Key(Key::new(Modifiers::NONE, KeyCode::Enter)));

    assert_eq!(state.take_submitted().as_deref(), Some(r"a\b"));
}

// Scenario: composer > Paste as text > Paste with line breaks
#[test]
fn bracketed_paste_with_line_breaks_inserts_lines_without_submitting() {
    let mut state = State::default();

    state.update(Event::Paste("one\ntwo\n".into()));

    assert_eq!(state.draft(), "one\ntwo\n");
    assert_eq!(state.composer().cursor(), "one\ntwo\n".len());
    assert_eq!(state.take_submitted(), None);
}

// Scenario: composer > Paste as text > Paste of a slash name
#[test]
fn pasted_slash_name_and_line_break_does_not_run_an_action() {
    let mut state = State::default();

    state.update(Event::Paste("/quit\n".into()));

    assert_eq!(state.exit(), None);
    assert!(state.draft().starts_with("/quit"));
    assert_eq!(state.draft(), "/quit\n");
    assert_eq!(state.take_submitted(), None);
}

// Scenario: composer > Clean pasted text > Paste with control characters
#[test]
fn paste_removes_control_characters_and_normalizes_crlf() {
    let mut state = State::default();

    state.update(Event::Paste(
        "a\u{001B}[31mb\r\nc\u{0000}\u{007F}\u{009B}".into(),
    ));

    assert_eq!(state.draft(), "a[31mb\nc");
}

// Scenario: composer > Clean pasted text > Paste with old line ends
#[test]
fn paste_turns_carriage_returns_into_line_feeds() {
    let mut state = State::default();

    state.update(Event::Paste("a\rb".into()));

    assert_eq!(state.draft(), "a\nb");
}

// Scenario: composer > Reason that the session takes no prompt > Typing while the agent connects
#[test]
fn typing_while_connecting_updates_the_draft() {
    let mut state = State::default();

    apply(&mut state, typed("hello"));

    assert_eq!(state.draft(), "hello");
}

// Scenario: composer > Draft of each session > Draft across an overlay
#[test]
fn draft_and_cursor_stay_across_the_transcript_viewer() {
    let mut state = State::default();
    apply(&mut state, typed("half"));
    state.update(key("left"));
    state.update(key("left"));

    state.update(run("transcript.view"));
    state.update(key("ctrl+c"));

    assert_eq!(state.draft(), "half");
    assert_eq!(state.composer().cursor(), 2);
    apply(&mut state, typed("|"));
    assert_eq!(state.draft(), "ha|lf");
}

// Scenario: composer > Grapheme clusters > Combined character
#[test]
fn backspace_removes_a_combined_grapheme_cluster_as_one_character() {
    let mut state = State::default();
    apply(&mut state, typed("e\u{0301}"));

    state.update(key("backspace"));

    assert_eq!(state.draft(), "");
}

#[test]
fn draft_lives_in_the_visible_session_and_inherits_pre_session_text() {
    let mut state = State::default();
    apply(&mut state, typed("early"));

    state.update(opened("s1"));
    assert_eq!(state.visible().unwrap().draft.text(), "early");

    apply(&mut state, typed(" edit"));
    assert_eq!(state.visible().unwrap().draft.text(), "early edit");
    assert_eq!(state.draft(), "early edit");
}

#[test]
fn dialog_keeps_draft_and_cursor_untouched() {
    let mut state = State::default();
    apply(&mut state, [opened("s1"), running("s1")]);
    apply(&mut state, typed("next step"));
    state.update(key("left"));

    state.update(run(action::QUIT));
    assert_eq!(state.focus(), Focus::Dialog(Dialog::Quit { working: 1 }));
    apply(&mut state, typed("x"));
    state.update(Event::Paste("ignored".into()));
    state.update(key("esc"));

    assert_eq!(state.focus(), Focus::Composer);
    assert_eq!(state.draft(), "next step");
    apply(&mut state, typed("|"));
    assert_eq!(state.draft(), "next ste|p");
}

#[test]
fn editing_actions_work_on_a_one_mib_draft() {
    let mut state = State::default();
    let big = "a".repeat(1_048_576);

    state.update(Event::Paste(big));
    apply(&mut state, typed("x"));
    assert_eq!(state.draft().len(), 1_048_577);

    state.update(key("left"));
    state.update(key("delete"));
    assert_eq!(state.draft().len(), 1_048_576);

    state.update(key("home"));
    assert_eq!(state.composer().cursor(), 0);
    state.update(key("end"));
    assert_eq!(state.composer().cursor(), 1_048_576);
}
