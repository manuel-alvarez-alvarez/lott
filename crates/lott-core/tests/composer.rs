//! State tests of the `composer` capability: editing, cursor movement,
//! deletion, line breaks, paste, placeholder and grapheme clusters.

use std::path::PathBuf;

use lott_core::model::{ReportedState, SessionEvent, SessionUpdate, StateReport};
use lott_core::shell::{Dialog, Focus};
use lott_core::{AgentEvent, Event, Exit, Key, KeyCode, Modifiers, Settings, State, action};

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

/// A state with the idle session `s1`, which takes a prompt.
fn idle_session() -> State {
    let mut state = State::default();
    state.update(opened("s1"));
    state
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
    // 42 screen columns -> 40 text columns inside the border.
    state.update(Event::Resize {
        columns: 42,
        rows: 24,
    });
    apply(
        &mut state,
        typed(&format!("{}abcde", "0123456789".repeat(8))),
    );
    let layout = state.composer().layout(40);
    assert_eq!(layout.rows.len(), 3);
    assert_eq!(layout.cursor_row, 2);

    state.update(key("ctrl+a"));

    let layout = state.composer().layout(40);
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
    let mut state = idle_session();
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
    // A large paste is a chip by default. This test needs plain text.
    let mut settings = Settings::default();
    settings.composer.paste_chip_chars = 2_000_000;
    let mut state = State::new(settings, Vec::new());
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

// The advanced functions: kill ring, undo, chips, history, stash, editor and
// prompt suggestions.

use std::time::{Duration, Instant};

use lott_core::composer::{Chip, Segment};
use lott_core::model::ContentBlock;
use lott_core::shell::Overlay;
use lott_core::{EditorOutcome, HistoryEntry};

fn lines(count: usize) -> String {
    (1..=count)
        .map(|n| format!("l{n}"))
        .collect::<Vec<_>>()
        .join("\n")
}

fn kill_words(state: &mut State, words: &[&str]) {
    for word in words {
        apply(state, typed(word));
        state.update(key("ctrl+w"));
    }
}

fn connected(name: &str) -> Event {
    Event::Agent(AgentEvent::Connected { name: name.into() })
}

fn suggestions(session: &str, list: Vec<Vec<ContentBlock>>) -> Event {
    Event::Agent(AgentEvent::Session(SessionEvent::Update {
        session: session.into(),
        time: None,
        update: SessionUpdate::Suggestions(list),
    }))
}

fn text_block(text: &str) -> ContentBlock {
    ContentBlock::Text(text.into())
}

fn with_history(prompts: &[&str]) -> State {
    let mut state = State::default();
    for prompt in prompts {
        assert!(state.add_history(prompt));
    }
    state
}

fn at(state: &mut State, event: Event, base: Instant, millis: u64) {
    state.update_at(event, base + Duration::from_millis(millis));
}

// Scenario: composer > Kill ring > Kill and yank
#[test]
fn a_kill_and_a_yank_move_the_killed_word() {
    let mut state = State::default();
    apply(&mut state, typed("one two"));
    for name in ["ctrl+w", "ctrl+a", "ctrl+y"] {
        state.update(key(name));
    }
    assert_eq!(state.draft(), "twoone ");
}

// Scenario: composer > Kill ring > Eleventh kill
#[test]
fn the_kill_ring_keeps_the_ten_newest_kills() {
    let mut state = State::default();
    let words: Vec<String> = (1..=11).map(|n| format!("w{n}")).collect();
    kill_words(
        &mut state,
        &words.iter().map(String::as_str).collect::<Vec<_>>(),
    );
    assert_eq!(state.draft(), "");

    state.update(run("edit.yank"));
    for _ in 0..9 {
        state.update(run("edit.yank_cycle"));
    }
    assert_eq!(state.draft(), "w2");
    state.update(run("edit.yank_cycle"));
    assert_eq!(state.draft(), "w11");
}

// Scenario: composer > Kill ring > Yank with an empty ring
#[test]
fn a_yank_with_an_empty_ring_changes_nothing() {
    let mut state = State::default();
    apply(&mut state, typed("abc"));
    state.update(key("ctrl+y"));
    assert_eq!(state.draft(), "abc");
}

#[test]
fn a_kill_keeps_the_chips_of_the_killed_text() {
    let mut state = State::default();
    state.update(Event::Paste(lines(10)));
    state.update(key("ctrl+u"));
    assert_eq!(state.draft(), "");
    state.update(key("ctrl+y"));
    assert_eq!(state.composer().display_text(), "[Pasted #1 +10 lines]");
    assert_eq!(state.draft(), lines(10));
}

// Scenario: composer > Yank cycle > Cycle to the kill before
#[test]
fn a_cycle_after_a_yank_gives_the_kill_before() {
    let mut state = State::default();
    kill_words(&mut state, &["first", "second"]);
    state.update(key("ctrl+y"));
    state.update(key("alt+y"));
    assert_eq!(state.draft(), "first");
}

// Scenario: composer > Yank cycle > Cycle without a yank
#[test]
fn a_cycle_without_a_yank_changes_nothing() {
    let mut state = State::default();
    kill_words(&mut state, &["x"]);
    apply(&mut state, typed("abc"));
    state.update(key("alt+y"));
    assert_eq!(state.draft(), "abc");
}

// Scenario: composer > Edit groups > Typing without a pause
#[test]
fn typed_characters_without_a_pause_are_one_group() {
    let mut state = State::default();
    let base = Instant::now();
    for (index, event) in typed("hello world").into_iter().enumerate() {
        at(&mut state, event, base, 100 * index as u64);
    }
    state.update(run("edit.undo"));
    assert_eq!(state.draft(), "");
}

// Scenario: composer > Edit groups > Typing with a pause
#[test]
fn a_pause_of_two_seconds_ends_a_group() {
    let mut state = State::default();
    let base = Instant::now();
    for (index, event) in typed("abc").into_iter().enumerate() {
        at(&mut state, event, base, 10 * index as u64);
    }
    for (index, event) in typed("def").into_iter().enumerate() {
        at(&mut state, event, base, 2_000 + 10 * index as u64);
    }
    state.update(run("edit.undo"));
    assert_eq!(state.draft(), "abc");
}

// Scenario: composer > Edit groups > Paste is one group
#[test]
fn a_paste_is_one_group() {
    let mut state = State::default();
    apply(&mut state, typed("see "));
    state.update(Event::Paste("a\nb\nc".into()));
    assert_eq!(state.draft(), "see a\nb\nc");
    state.update(run("edit.undo"));
    assert_eq!(state.draft(), "see ");
}

// Scenario: composer > Undo and redo > Undo and redo of a kill
#[test]
fn undo_reverts_a_kill_and_redo_applies_it_again() {
    let mut state = State::default();
    apply(&mut state, typed("one two"));
    state.update(key("ctrl+u"));
    assert_eq!(state.draft(), "");
    state.update(run("edit.undo"));
    assert_eq!(state.draft(), "one two");
    assert_eq!(state.composer().cursor(), 7);
    state.update(run("edit.redo"));
    assert_eq!(state.draft(), "");
}

// Scenario: composer > Undo and redo > New change after an undo
#[test]
fn a_new_change_after_an_undo_empties_the_redo_list() {
    let mut state = State::default();
    apply(&mut state, typed("abc"));
    state.update(run("edit.undo"));
    apply(&mut state, typed("x"));
    state.update(run("edit.redo"));
    assert_eq!(state.draft(), "x");
}

// Scenario: composer > Undo depth > More than 100 groups
#[test]
fn the_draft_keeps_the_hundred_newest_groups() {
    let mut state = State::default();
    for _ in 0..101 {
        state.update(Event::Paste("p".into()));
    }
    for _ in 0..101 {
        state.update(run("edit.undo"));
    }
    assert_eq!(state.draft(), "p");
}

// Scenario: composer > Paste chip > Paste of many lines
#[test]
fn a_paste_of_42_lines_shows_as_one_chip() {
    let mut state = State::default();
    state.update(Event::Paste(lines(42)));
    assert_eq!(state.composer().display_text(), "[Pasted #1 +42 lines]");
    assert_eq!(state.draft(), lines(42));
}

// Scenario: composer > Paste chip > Paste of one long line
#[test]
fn a_paste_of_1200_characters_shows_as_one_chip() {
    let mut state = State::default();
    state.update(Event::Paste("x".repeat(1200)));
    assert_eq!(state.composer().display_text(), "[Pasted #1 1200 chars]");
}

// Scenario: composer > Paste chip > Small paste
#[test]
fn a_small_paste_stays_text() {
    let mut state = State::default();
    let text = vec!["a".repeat(19); 5].join("\n");
    assert_eq!(text.chars().count(), 99);
    state.update(Event::Paste(text.clone()));
    assert_eq!(state.composer().display_text(), text);
    assert!(state.composer().chips().is_empty());
}

// Scenario: composer > Paste chip numbers > Two chips in one draft
#[test]
fn a_second_chip_gets_the_next_number() {
    let mut state = State::default();
    state.update(Event::Paste(lines(10)));
    state.update(Event::Paste(lines(10)));
    assert_eq!(
        state.composer().display_text(),
        "[Pasted #1 +10 lines][Pasted #2 +10 lines]"
    );
}

#[test]
fn the_chip_numbers_start_again_after_the_draft_clears() {
    let mut state = State::default();
    state.update(Event::Paste(lines(10)));
    state.update(key("ctrl+c"));
    state.update(Event::Paste(lines(7)));
    assert_eq!(state.composer().display_text(), "[Pasted #1 +7 lines]");
}

// Scenario: composer > Chip as one unit > Cursor steps over a chip
#[test]
fn the_cursor_steps_over_a_chip() {
    let mut state = State::default();
    apply(&mut state, typed("a"));
    state.update(Event::Paste(lines(10)));
    apply(&mut state, typed("b"));
    state.update(key("end"));
    state.update(key("left"));
    state.update(key("left"));
    assert_eq!(state.composer().cursor(), 1);
}

// Scenario: composer > Chip as one unit > Backspace removes a chip
#[test]
fn backspace_removes_the_full_chip() {
    let mut state = State::default();
    apply(&mut state, typed("a"));
    state.update(Event::Paste(lines(10)));
    state.update(key("backspace"));
    assert_eq!(state.draft(), "a");
    assert!(state.composer().chips().is_empty());
}

// Scenario: composer > Expand a paste chip > Expand the chip before the cursor
#[test]
fn alt_e_expands_the_chip_before_the_cursor() {
    let mut state = State::default();
    state.update(Event::Paste(lines(10)));
    state.update(key("alt+e"));
    assert_eq!(state.composer().display_text(), lines(10));
    assert!(state.composer().chips().is_empty());
}

// Scenario: composer > Expand a paste chip > No chip at the cursor
#[test]
fn alt_e_without_a_chip_shows_a_message() {
    let mut state = State::default();
    apply(&mut state, typed("abc"));
    state.update(key("alt+e"));
    assert_eq!(state.footer_message(), Some("No pasted text at the cursor"));
    assert_eq!(state.draft(), "abc");
}

// Scenario: composer > History entry > Entry of a draft with chips
#[test]
fn a_history_entry_holds_the_text_of_each_chip() {
    let mut state = idle_session();
    apply(&mut state, typed("see "));
    state.insert_chip(Chip::mention("@src/main.rs"));
    apply(&mut state, typed(" and "));
    state.update(Event::Paste(lines(10)));
    state.update(key("enter"));
    let pending = state.take_pending_prompt().expect("pending prompt");
    state.update(Event::PromptResolved(Box::new(lott_core::ResolvedPrompt {
        session: pending.session,
        draft: pending.draft,
        resolutions: vec![lott_core::MentionResolution::Link {
            name: "src/main.rs".into(),
            uri: "file:///work/src/main.rs".into(),
            size: Some(12),
            mime_type: None,
        }],
    })));
    let entry = state.history().entries().last().expect("an entry");
    assert_eq!(entry.text, format!("see @src/main.rs and {}", lines(10)));
}

// Scenario: composer > History limits > Same prompt two times
#[test]
fn the_same_prompt_two_times_makes_one_entry() {
    let mut state = idle_session();
    apply(&mut state, typed("run the tests"));
    state.update(key("enter"));
    assert_eq!(state.history().entries().len(), 1);
    // Return to idle and send the exact same prompt again.
    state.update(Event::Agent(AgentEvent::Session(SessionEvent::Update {
        session: "s1".into(),
        time: None,
        update: SessionUpdate::State(StateReport {
            state: ReportedState::Idle,
            stop_reason: None,
            background: None,
        }),
    })));
    apply(&mut state, typed("run the tests"));
    state.update(key("enter"));
    assert!(!state.add_history("  \n"));
    assert_eq!(state.history().entries().len(), 1);
}

// Scenario: composer > History steps > Step back and forward
#[test]
fn up_and_down_step_through_the_history() {
    let mut state = with_history(&["first", "second"]);
    apply(&mut state, typed("new"));
    let mut seen = Vec::new();
    for name in ["up", "up", "down", "down"] {
        state.update(key(name));
        seen.push(state.draft());
    }
    assert_eq!(seen, ["second", "first", "second", "new"]);
}

// Scenario: composer > History steps > Oldest entry
#[test]
fn up_at_the_oldest_entry_changes_nothing() {
    let mut state = with_history(&["only"]);
    state.update(key("up"));
    state.update(key("up"));
    assert_eq!(state.draft(), "only");
}

// Scenario: composer > History steps > Movement inside a draft of two rows
#[test]
fn up_inside_a_draft_of_two_rows_moves_the_cursor() {
    let mut state = with_history(&["old"]);
    apply(&mut state, typed("one"));
    state.update(key("ctrl+j"));
    apply(&mut state, typed("two"));
    state.update(key("up"));
    assert!(state.composer().cursor() <= 3);
    assert_eq!(state.draft(), "one\ntwo");
}

// Scenario: composer > Cursor after a history step > Entry of two lines
#[test]
fn up_puts_the_cursor_at_the_end_of_the_first_row() {
    let mut state = with_history(&["first", "a\nb"]);
    state.update(key("up"));
    assert_eq!(state.draft(), "a\nb");
    assert_eq!(state.composer().cursor(), 1);
    state.update(key("up"));
    assert_eq!(state.draft(), "first");
}

// Scenario: composer > Change of a shown history entry > Edit a shown entry
#[test]
fn a_changed_entry_is_the_draft_and_the_history_stays() {
    let mut state = with_history(&["run tests"]);
    state.update(key("up"));
    apply(&mut state, typed(" now"));
    state.update(key("up"));
    assert_eq!(state.draft(), "run tests");
    state.update(key("down"));
    assert_eq!(state.draft(), "run tests now");
    assert_eq!(state.history().entries().len(), 1);
}

fn search_rows(state: &State) -> Vec<String> {
    let view = state.history_search().expect("the search is open");
    view.rows().into_iter().map(str::to_owned).collect()
}

// Scenario: composer > History search > Filter the history
#[test]
fn the_search_keeps_the_entries_that_contain_the_text() {
    let mut state = with_history(&["Fix the PORT race", "add a test"]);
    state.update(key("ctrl+r"));
    assert_eq!(state.focus(), Focus::Overlay(Overlay::HistorySearch));
    assert_eq!(search_rows(&state), ["add a test", "Fix the PORT race"]);
    apply(&mut state, typed("port"));
    assert_eq!(search_rows(&state), ["Fix the PORT race"]);
}

// Scenario: composer > History search > Empty history
#[test]
fn the_search_of_an_empty_history_shows_a_message() {
    let mut state = State::default();
    state.update(key("ctrl+r"));
    let view = state.history_search().expect("the search is open");
    assert_eq!(
        view.empty_message(state.has_prompt_history()),
        Some("No prompt in the history")
    );
}

#[test]
fn the_search_shows_no_match_for_a_text_that_no_entry_has() {
    let mut state = with_history(&["add a test"]);
    state.update(key("ctrl+r"));
    apply(&mut state, typed("zzz"));
    let view = state.history_search().expect("the search is open");
    assert_eq!(
        view.empty_message(state.has_prompt_history()),
        Some("No match")
    );
}

// Scenario: composer > History search > Match in a later line
#[test]
fn the_search_looks_in_the_full_text_and_shows_the_first_line() {
    let mut state = with_history(&["first line\nneedle here"]);
    state.update(key("ctrl+r"));
    apply(&mut state, typed("needle"));
    assert_eq!(search_rows(&state), ["first line"]);
}

// Scenario: composer > Use of a found history entry > Accept with an empty draft
#[test]
fn accept_puts_the_found_entry_in_the_draft() {
    let mut state = with_history(&["add a test"]);
    state.update(key("ctrl+r"));
    state.update(key("enter"));
    assert_eq!(state.draft(), "add a test");
    assert_eq!(state.focus(), Focus::Composer);
    assert_eq!(state.take_submitted(), None);
}

// Scenario: composer > Use of a found history entry > Accept with a draft
#[test]
fn accept_moves_a_draft_to_the_stash() {
    let mut state = with_history(&["add a test"]);
    apply(&mut state, typed("half a thought"));
    state.update(key("ctrl+r"));
    state.update(key("enter"));
    assert_eq!(state.draft(), "add a test");
    assert_eq!(
        state.composer().stash_text().as_deref(),
        Some("half a thought")
    );
}

#[test]
fn accept_with_a_full_stash_keeps_the_overlay_open() {
    let mut state = with_history(&["add a test"]);
    apply(&mut state, typed("one"));
    state.update(key("ctrl+s"));
    apply(&mut state, typed("two"));
    state.update(key("ctrl+r"));
    state.update(key("enter"));
    assert_eq!(state.focus(), Focus::Overlay(Overlay::HistorySearch));
    assert_eq!(state.draft(), "two");
    assert_eq!(
        state.footer_message(),
        Some("Stash is full · send or clear the draft first")
    );
}

// Scenario: composer > Use of a found history entry > Cancel the search
#[test]
fn escape_closes_the_search_and_keeps_the_draft() {
    let mut state = with_history(&["add a test"]);
    apply(&mut state, typed("half a thought"));
    state.update(key("ctrl+r"));
    state.update(key("esc"));
    assert_eq!(state.focus(), Focus::Composer);
    assert_eq!(state.draft(), "half a thought");
}

#[test]
fn the_stash_keeps_the_text_the_chips_and_the_cursor() {
    let mut state = State::default();
    apply(&mut state, typed("long question "));
    state.insert_chip(Chip::image("[Image #1]"));
    state.update(key("left"));
    state.update(key("ctrl+s"));
    assert_eq!(state.draft(), "");
    assert!(state.composer().has_stash());
    state.update(key("ctrl+s"));
    assert_eq!(
        state.composer().segments(),
        [
            Segment::Text("long question "),
            Segment::Chip(&Chip::image("[Image #1]"))
        ]
    );
    assert_eq!(state.composer().cursor(), "long question ".len());
}

// Scenario: composer > Stash > Nothing to stash
#[test]
fn a_stash_of_an_empty_draft_with_an_empty_slot_changes_nothing() {
    let mut state = State::default();
    state.update(key("ctrl+s"));
    assert_eq!(state.draft(), "");
    assert!(!state.composer().has_stash());
    assert_eq!(state.footer_message(), None);
}

// Scenario: composer > Full stash > Second stash
#[test]
fn a_second_stash_shows_a_message() {
    let mut state = State::default();
    apply(&mut state, typed("one"));
    state.update(key("ctrl+s"));
    apply(&mut state, typed("two"));
    state.update(key("ctrl+s"));
    assert_eq!(
        state.footer_message(),
        Some("Stash is full · send or clear the draft first")
    );
    assert_eq!(state.draft(), "two");
}

// Scenario: composer > Cleared draft in the history > Clear and bring back
#[test]
fn ctrl_c_puts_the_cleared_draft_in_the_history() {
    let mut state = State::default();
    apply(&mut state, typed("fix the test"));
    state.update(key("ctrl+c"));
    assert_eq!(state.draft(), "");
    state.update(key("up"));
    assert_eq!(state.draft(), "fix the test");
}

// Scenario: composer > Result of the external editor > Editor saves a new text
#[test]
fn the_text_of_the_editor_file_replaces_the_draft() {
    let mut state = State::default();
    apply(&mut state, typed("old"));
    state.update(Event::Editor(EditorOutcome::Saved(b"new text\n".to_vec())));
    assert_eq!(state.draft(), "new text");
    assert_eq!(state.composer().cursor(), "new text".len());
    assert_eq!(state.take_submitted(), None);
    state.update(run("edit.undo"));
    assert_eq!(state.draft(), "old");
}

// Scenario: composer > Chips after the external editor > Image chip stays
#[test]
fn an_image_chip_stays_when_its_text_is_in_the_new_text() {
    let mut state = State::default();
    apply(&mut state, typed("look at "));
    state.insert_chip(Chip::image("[Image #1]"));
    let content = b"please look at [Image #1] now".to_vec();
    state.update(Event::Editor(EditorOutcome::Saved(content)));
    assert_eq!(
        state.composer().segments(),
        [
            Segment::Text("please look at "),
            Segment::Chip(&Chip::image("[Image #1]")),
            Segment::Text(" now"),
        ]
    );
}

// Scenario: composer > Chips after the external editor > Chip text removed in the editor
#[test]
fn an_image_chip_goes_when_its_text_is_not_in_the_new_text() {
    let mut state = State::default();
    state.insert_chip(Chip::image("[Image #1]"));
    state.update(Event::Editor(EditorOutcome::Saved(b"no picture".to_vec())));
    assert_eq!(state.composer().segments(), [Segment::Text("no picture")]);
}

// Scenario: composer > Editor file that is not text > Bytes that are not UTF-8
#[test]
fn a_file_that_is_not_utf8_leaves_the_draft() {
    let mut state = State::default();
    apply(&mut state, typed("old"));
    state.update(Event::Editor(EditorOutcome::Saved(vec![0xFF, 0xFE])));
    assert_eq!(state.draft(), "old");
    assert_eq!(state.footer_message(), Some("The file is not UTF-8 text"));
}

fn state_with_agent(name: &str) -> State {
    let mut state = State::default();
    state.update(connected(name));
    state.update(opened("s1"));
    state
}

// Scenario: composer > Prompt suggestion > Suggestion with a block that is not text
#[test]
fn the_first_usable_suggestion_is_the_placeholder() {
    let mut state = state_with_agent("Fake Agent");
    let link = ContentBlock::ResourceLink {
        name: "a".into(),
        uri: "file:///a".into(),
        size: None,
        mime_type: None,
    };
    state.update(suggestions(
        "s1",
        vec![vec![link], vec![text_block("Commit this")]],
    ));
    assert_eq!(state.placeholder().as_deref(), Some("Commit this"));
}

#[test]
fn the_text_of_a_suggestion_joins_its_blocks() {
    let mut state = state_with_agent("Fake Agent");
    state.update(suggestions(
        "s1",
        vec![
            vec![text_block("  "), text_block("")],
            vec![text_block("Run "), text_block("it")],
        ],
    ));
    assert_eq!(state.suggestion().as_deref(), Some("Run it"));
}

// Scenario: composer > Prompt suggestion > No usable suggestion
#[test]
fn a_suggestion_with_only_an_image_leaves_the_name_placeholder() {
    let mut state = state_with_agent("Fake Agent");
    let image = ContentBlock::Image {
        mime_type: "image/png".into(),
        size: 3,
        data: None,
    };
    state.update(suggestions("s1", vec![vec![image]]));
    assert_eq!(state.placeholder().as_deref(), Some("Ask Fake Agent"));
}

// Scenario: composer > Accept a prompt suggestion > Accept with Tab
#[test]
fn tab_puts_the_suggestion_in_the_draft() {
    let mut state = state_with_agent("Fake Agent");
    state.update(suggestions("s1", vec![vec![text_block("Run the tests")]]));
    state.update(key("tab"));
    assert_eq!(state.draft(), "Run the tests");
    assert_eq!(state.composer().cursor(), "Run the tests".len());
    assert_eq!(state.take_submitted(), None);
    assert_eq!(state.suggestion(), None);
}

// Scenario: composer > Accept a prompt suggestion > Enter does not send a suggestion
#[test]
fn enter_does_not_send_the_suggestion() {
    let mut state = state_with_agent("Fake Agent");
    state.update(suggestions("s1", vec![vec![text_block("Run the tests")]]));
    state.update(key("enter"));
    assert_eq!(state.draft(), "");
    assert_ne!(state.take_submitted().as_deref(), Some("Run the tests"));
}

// Scenario: composer > Accept a prompt suggestion > Tab without a suggestion
#[test]
fn tab_without_a_suggestion_changes_nothing() {
    let mut state = state_with_agent("Fake Agent");
    apply(&mut state, typed("abc"));
    state.update(key("tab"));
    assert_eq!(state.draft(), "abc");
}

// Scenario: composer > End of a prompt suggestion > Typing drops the suggestion
#[test]
fn typing_drops_the_suggestion() {
    let mut state = state_with_agent("Fake Agent");
    state.update(suggestions("s1", vec![vec![text_block("Run the tests")]]));
    apply(&mut state, typed("x"));
    state.update(key("backspace"));
    assert_eq!(state.placeholder().as_deref(), Some("Ask Fake Agent"));
}

// Scenario: composer > End of a prompt suggestion > Empty list
#[test]
fn an_empty_list_leaves_no_suggestion() {
    let mut state = state_with_agent("Fake Agent");
    state.update(suggestions("s1", vec![vec![text_block("Run the tests")]]));
    state.update(suggestions("s1", vec![]));
    assert_eq!(state.placeholder().as_deref(), Some("Ask Fake Agent"));
}

// Scenario: composer > End of a prompt suggestion > Suggestion of a child session
#[test]
fn the_suggestion_of_a_child_session_does_not_show() {
    use lott_core::model::SubagentUpdate;
    let mut state = state_with_agent("Fake Agent");
    state.update(Event::Agent(AgentEvent::Session(SessionEvent::Update {
        session: "s1".into(),
        time: None,
        update: SessionUpdate::Subagent(Box::new(SubagentUpdate {
            session: "child".into(),
            ..SubagentUpdate::default()
        })),
    })));
    assert!(state.sessions().get(&"child".into()).is_some());
    state.update(suggestions("child", vec![vec![text_block("Child idea")]]));
    assert_eq!(state.suggestion(), None);
    assert_eq!(state.placeholder().as_deref(), Some("Ask Fake Agent"));
    let child = state
        .sessions()
        .get(&"child".into())
        .expect("the child exists");
    assert!(child.suggestions.is_empty());
}

#[test]
fn a_suggestion_that_the_composer_does_not_show_cannot_be_accepted() {
    let mut state = state_with_agent("Fake Agent");
    state.update(suggestions("s1", vec![vec![text_block("Run the tests")]]));
    state.update(Event::Agent(AgentEvent::Failed(lott_core::AgentFailure {
        kind: lott_core::FailureKind::Exit(lott_core::ProcessEnd::Status(1)),
        error_output: Vec::new(),
    })));
    assert_eq!(
        state.placeholder().as_deref(),
        Some("The agent exited · /restart")
    );
    state.update(key("tab"));
    assert_eq!(state.draft(), "");
}

#[test]
fn a_change_and_its_undo_still_make_the_shown_entry_the_draft() {
    let mut state = with_history(&["first", "second"]);
    state.update(key("up"));
    state.update(key("up"));
    apply(&mut state, typed("x"));
    state.update(key("backspace"));
    state.update(key("up"));
    assert_eq!(state.draft(), "second");
}

#[test]
fn a_history_of_a_smaller_size_drops_the_oldest_entries() {
    let entries = (1..=4)
        .map(|n| HistoryEntry {
            kind: "prompt".into(),
            text: format!("p{n}"),
            cwd: String::new(),
            time: String::new(),
        })
        .collect();
    let mut settings = Settings::default();
    settings.composer.history_size = 3;
    let mut state = State::new(settings, Vec::new());
    state.load_history(entries);
    let texts: Vec<_> = state
        .history()
        .entries()
        .iter()
        .map(|e| e.text.as_str())
        .collect();
    assert_eq!(texts, ["p2", "p3", "p4"]);
}

fn paste_lines(count: usize) -> Event {
    Event::Paste(lines(count))
}

// Scenario: composer > Undo depth > Undo after a submit
#[test]
fn undo_after_a_submit_keeps_the_draft_empty() {
    let mut state = idle_session();
    apply(&mut state, typed("abc"));
    state.update(key("enter"));
    assert_eq!(state.take_submitted().as_deref(), Some("abc"));
    assert_eq!(state.take_commands().len(), 1);
    assert_eq!(state.draft(), "");
    state.update(run("edit.undo"));
    assert_eq!(state.draft(), "");
}

// Scenario: composer > Draft in the external editor > Slash name of the action
#[test]
fn sending_slash_editor_opens_the_editor_with_an_empty_file() {
    let mut state = idle_session();
    apply(&mut state, typed("/editor"));
    state.update(key("enter"));
    assert_eq!(state.take_editor_request().as_deref(), Some(""));
    assert!(state.composer().is_empty());
    assert!(state.take_commands().is_empty());
}

// Scenario: composer > Draft after a submit > Composer after a prompt
#[test]
fn a_submit_gives_the_draft_clears_the_composer_and_adds_the_entry() {
    let mut state = idle_session();
    apply(&mut state, typed("fix the test"));
    state.update(key("enter"));
    assert_eq!(state.take_submitted().as_deref(), Some("fix the test"));
    assert!(state.composer().is_empty());
    assert_eq!(state.composer().cursor(), 0);
    let newest = state.history().entries().last().expect("one entry");
    assert_eq!(newest.text, "fix the test");
}

// Scenario: composer > Paste chip numbers > Chip in the next draft
#[test]
fn the_chip_numbers_start_at_one_after_a_submit() {
    let mut state = idle_session();
    state.update(paste_lines(10));
    state.update(key("enter"));
    state.update(paste_lines(7));
    assert_eq!(state.composer().display_text(), "[Pasted #1 +7 lines]");
}

// Scenario: composer > Paste chip in the prompt > Prompt with a chip
#[test]
fn the_prompt_has_the_full_text_of_a_chip() {
    let mut state = idle_session();
    apply(&mut state, typed("Explain: "));
    state.update(paste_lines(10));
    state.update(key("enter"));
    assert_eq!(
        state.take_submitted(),
        Some(format!("Explain: {}", lines(10)))
    );
}

// Scenario: composer > Invisible characters > Hidden direction change
#[test]
fn a_submit_removes_a_direction_change() {
    let mut state = idle_session();
    apply(&mut state, typed("ab\u{202E}cd"));
    state.update(key("enter"));
    assert_eq!(state.take_submitted().as_deref(), Some("abcd"));
    assert_eq!(
        state.footer_message(),
        Some("Removed 1 invisible character")
    );
    assert_eq!(state.history().entries().last().unwrap().text, "abcd");
}

// Scenario: composer > Invisible characters > Tag characters in a paste chip
#[test]
fn a_submit_removes_the_tag_characters_of_a_chip() {
    let mut state = idle_session();
    state.update(Event::Paste(format!(
        "{}\u{E0041}\u{E0042}\u{E0043}",
        lines(9)
    )));
    assert_eq!(state.composer().chips().len(), 1);
    state.update(key("enter"));
    assert_eq!(state.take_submitted(), Some(lines(9)));
    assert_eq!(
        state.footer_message(),
        Some("Removed 3 invisible characters")
    );
}

// Scenario: composer > Invisible characters > Clean draft
#[test]
fn a_clean_draft_gives_no_message() {
    let mut state = idle_session();
    apply(&mut state, typed("abcd"));
    state.update(key("enter"));
    assert_eq!(state.footer_message(), None);
}

// Scenario: composer > Stash > Stash and bring back
#[test]
fn a_stash_survives_a_submit_with_its_chips() {
    let mut state = idle_session();
    apply(&mut state, typed("long question "));
    state.insert_chip(Chip::image("[Image #1]"));
    state.update(key("ctrl+s"));
    assert!(state.composer().is_empty());
    apply(&mut state, typed("quick one"));
    state.update(key("enter"));
    assert_eq!(state.take_submitted().as_deref(), Some("quick one"));
    state.update(key("ctrl+s"));
    assert_eq!(
        state.composer().segments(),
        [
            Segment::Text("long question "),
            Segment::Chip(&Chip::image("[Image #1]"))
        ]
    );
}

// Scenario: composer > Draft size > Paste of 1 MiB
#[test]
fn a_paste_of_one_mib_is_a_chip_and_a_whole_prompt() {
    let mut state = idle_session();
    state.update(Event::Paste("a".repeat(1_048_576)));
    assert_eq!(state.composer().display_text(), "[Pasted #1 1048576 chars]");
    apply(&mut state, typed("x"));
    assert_eq!(
        state.composer().display_text(),
        "[Pasted #1 1048576 chars]x"
    );
    state.update(key("enter"));
    let prompt = state.take_submitted().expect("a prompt");
    assert_eq!(prompt.chars().count(), 1_048_577);
}

// Scenario: composer > Trigger characters > Trigger character at a different place
#[test]
fn a_trigger_character_inside_a_draft_is_text() {
    let mut state = State::default();
    apply(&mut state, typed("wow!"));
    assert_eq!(state.draft(), "wow!");
}

// Scenario: composer > Trigger characters > Pasted trigger character
#[test]
fn a_pasted_trigger_character_is_text() {
    let mut state = State::default();
    state.update(Event::Paste("?".into()));
    assert_eq!(state.draft(), "?");
    assert_eq!(state.focus(), Focus::Composer);
    assert_eq!(state.views().overlay(), None);
}

fn modes(current: &str, names: &[&str]) -> Event {
    use lott_core::model::{ConfigOption, ConfigValue, SelectValue};
    Event::Agent(AgentEvent::Session(SessionEvent::Update {
        session: "s1".into(),
        time: None,
        update: SessionUpdate::ConfigOptions(vec![ConfigOption {
            id: "mode".into(),
            name: "Mode".into(),
            description: None,
            category: Some("mode".into()),
            value: ConfigValue::Select {
                current: current.into(),
                values: names
                    .iter()
                    .map(|name| SelectValue {
                        id: (*name).into(),
                        name: (*name).into(),
                        description: None,
                        group: None,
                    })
                    .collect(),
            },
        }]),
    }))
}

// Scenario: composer > Border labels > Mode that is not the first
#[test]
fn the_border_shows_a_mode_that_is_not_the_first() {
    let mut state = state_with_agent("Fake Agent");
    state.update(modes("Plan", &["Default", "Plan"]));
    assert_eq!(state.border_labels(), ["Plan"]);
}

// Scenario: composer > Border labels > First mode
#[test]
fn the_border_shows_no_first_mode() {
    let mut state = state_with_agent("Fake Agent");
    state.update(modes("Default", &["Default", "Plan"]));
    assert!(state.border_labels().is_empty());
}

// Scenario: composer > Long mode name > Mode name of 30 characters
#[test]
fn a_long_mode_name_is_cut_to_19_characters_and_an_ellipsis() {
    let mut state = state_with_agent("Fake Agent");
    let long = "m".repeat(30);
    state.update(modes(&long, &["Default", &long]));
    assert_eq!(state.border_labels(), [format!("{}…", "m".repeat(19))]);
}

#[test]
fn the_stash_label_comes_after_the_mode() {
    let mut state = state_with_agent("Fake Agent");
    state.update(modes("Plan", &["Default", "Plan"]));
    apply(&mut state, typed("half"));
    state.update(key("ctrl+s"));
    assert_eq!(state.border_labels(), ["Plan", "stash"]);
}

// Scenario: composer > Draft of each session > Switch between two sessions
#[test]
fn each_session_keeps_its_own_draft_across_a_switch() {
    let mut state = State::default();
    state.update(opened("s1"));
    state.update(opened("s2"));
    // Show `s1`, the session A.
    for _ in 0..2 {
        if state.visible().map(|s| s.id.0.as_str()) != Some("s1") {
            state.update(run("session.next"));
        }
    }
    assert_eq!(state.visible().map(|s| s.id.0.as_str()), Some("s1"));
    apply(&mut state, typed("for A"));

    state.update(run("session.next"));
    assert_eq!(state.visible().map(|s| s.id.0.as_str()), Some("s2"));
    assert_eq!(state.draft(), "");
    apply(&mut state, typed("for B"));
    state.update(run("session.previous"));

    assert_eq!(state.visible().map(|s| s.id.0.as_str()), Some("s1"));
    assert_eq!(state.draft(), "for A");
    let b = state.sessions().get(&"s2".into()).expect("s2 exists");
    assert_eq!(b.draft.text(), "for B");
}

// Scenario: composer > Trigger characters > Trigger table
#[test]
fn each_trigger_character_goes_to_the_capability_of_its_row() {
    // `/` as the first character of the draft opens the slash list.
    let mut state = idle_session();
    apply(&mut state, typed("/"));
    assert!(state.slash_list().is_some(), "the slash list opens");

    // `!` in an empty draft starts shell mode.
    let mut state = idle_session();
    apply(&mut state, typed("!"));
    assert!(state.composer().shell_mode(), "shell mode starts");
    assert_eq!(state.draft(), "");

    // `@` at the start of the draft, or after white space, opens the mention list.
    let mut state = idle_session();
    apply(&mut state, typed("@"));
    assert!(
        state.mention_list().is_some(),
        "the mention list opens at the start"
    );
    let mut state = idle_session();
    apply(&mut state, typed("see @"));
    assert!(
        state.mention_list().is_some(),
        "the mention list opens after a space"
    );

    // `?` in an empty draft opens the help.
    let mut state = idle_session();
    apply(&mut state, typed("?"));
    assert!(state.help().is_some(), "the help opens");
    assert_eq!(state.draft(), "");
}
