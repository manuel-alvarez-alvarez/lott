//! State tests of the `vim-mode` capability: modes, keys, motions,
//! operators, text objects, the register, the visual modes and the repeat.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime};

use lott_core::composer::{CursorShape, VimMode};
use lott_core::model::{ReportedState, SessionEvent, SessionUpdate, StateReport};
use lott_core::shell::{Focus, Overlay};
use lott_core::{AgentEvent, EditorOutcome, Event, Exit, Key, KeyCode, Settings, State};

/// A vim state with one idle visible session, so that a submit takes the draft.
fn vim_state() -> State {
    let mut settings = Settings::default();
    settings.composer.vim = true;
    let mut state = State::new(settings, Vec::new());
    state.update(Event::Agent(AgentEvent::Session(SessionEvent::Opened {
        id: "s".into(),
        cwd: PathBuf::from("/work"),
        additional_directories: Vec::new(),
    })));
    state.update(Event::Agent(AgentEvent::Session(SessionEvent::Update {
        session: "s".into(),
        time: Some(SystemTime::UNIX_EPOCH),
        update: SessionUpdate::State(StateReport {
            state: ReportedState::Idle,
            stop_reason: None,
            background: None,
        }),
    })));
    state
}

/// A state in normal mode with the draft `text` and the cursor on the byte
/// `cursor`.
fn normal(text: &str, cursor: usize) -> State {
    let mut state = vim_state();
    state.update(Event::Paste(text.to_owned()));
    state.update(key("esc"));
    state.update(key("0"));
    if text.contains('\n') {
        state.update(key("g"));
        state.update(key("g"));
        state.update(key("0"));
    }
    while state.composer().cursor() < cursor {
        let before = state.composer().cursor();
        state.update(key("l"));
        if state.composer().cursor() == before {
            state.update(key("j"));
            state.update(key("0"));
        }
    }
    assert_eq!(state.composer().cursor(), cursor, "start cursor");
    assert_eq!(state.vim_mode(), Some(VimMode::Normal));
    state
}

fn typed(state: &mut State, text: &str) {
    for c in text.chars() {
        state.update(Event::Key(Key::plain(KeyCode::Char(c))));
    }
}

fn key(name: &str) -> Event {
    Event::Key(Key::parse(name).expect("valid key name"))
}

fn press(state: &mut State, name: &str) {
    state.update(key(name));
}

/// The text under the cursor.
fn under_cursor(state: &State) -> char {
    state.composer().text()[state.composer().cursor()..]
        .chars()
        .next()
        .unwrap_or('\0')
}

fn line_of_cursor(state: &State) -> usize {
    state.composer().text()[..state.composer().cursor()]
        .matches('\n')
        .count()
        + 1
}

fn opened(id: &str) -> Event {
    Event::Agent(AgentEvent::Session(SessionEvent::Opened {
        id: id.into(),
        cwd: PathBuf::from("/work"),
        additional_directories: Vec::new(),
    }))
}

// Scenario: vim-mode > Vim mode setting > Vim mode off
#[test]
fn without_the_vim_mode_i_is_text_and_no_label_shows() {
    let mut state = State::default();
    typed(&mut state, "i");
    assert_eq!(state.draft(), "i");
    assert!(state.border_labels().is_empty());
    assert_eq!(state.vim_mode(), None);
}

// Scenario: vim-mode > Vim mode setting > Key map does not change a vim key
#[test]
fn a_global_binding_of_x_does_not_change_the_vim_x() {
    let mut settings = Settings::default();
    settings.composer.vim = true;
    let global = BTreeMap::from([("app.palette".to_owned(), vec!["x".to_owned()])]);
    settings.keys.insert("global".to_owned(), global);
    let mut state = State::new(settings, Vec::new());
    state.update(Event::Paste("abc".to_owned()));
    press(&mut state, "esc");
    press(&mut state, "0");

    press(&mut state, "x");
    assert_eq!(state.draft(), "bc");
    assert_eq!(state.focus(), Focus::Composer);
}

// Scenario: vim-mode > Modes > Start mode
#[test]
fn a_new_session_starts_in_insert_mode() {
    let mut state = vim_state();
    state.update(opened("s1"));
    typed(&mut state, "hi");
    assert_eq!(state.draft(), "hi");
}

// Scenario: vim-mode > Modes > Insert mode after a submit
#[test]
fn a_submit_from_normal_mode_starts_insert_mode() {
    let mut state = normal("go", 0);
    press(&mut state, "enter");
    assert_eq!(state.take_submitted().as_deref(), Some("go"));
    typed(&mut state, "i");
    assert_eq!(state.draft(), "i");
}

// Scenario: vim-mode > Modes > Mode after the stash
#[test]
fn the_stash_keeps_normal_mode() {
    let mut state = normal("abc", 0);
    press(&mut state, "ctrl+s");
    typed(&mut state, "x");
    assert_eq!(state.draft(), "");
    assert_eq!(state.vim_mode(), Some(VimMode::Normal));
}

#[test]
fn a_clear_with_ctrl_c_starts_insert_mode() {
    let mut state = normal("abc", 0);
    press(&mut state, "ctrl+c");
    assert_eq!(state.draft(), "");
    assert_eq!(state.vim_mode(), Some(VimMode::Insert));
}

// Scenario: vim-mode > Mode label > Mode label table
#[test]
fn each_mode_shows_the_label_of_its_row() {
    let mut state = vim_state();
    assert_eq!(state.border_labels(), ["INSERT"]);
    typed(&mut state, "ab");
    press(&mut state, "esc");
    assert_eq!(state.border_labels(), ["NORMAL"]);
    typed(&mut state, "d");
    assert_eq!(state.vim_mode(), Some(VimMode::OperatorPending));
    assert_eq!(state.border_labels(), ["NORMAL"]);
    press(&mut state, "esc");
    typed(&mut state, "v");
    assert_eq!(state.border_labels(), ["VISUAL"]);
    press(&mut state, "esc");
    typed(&mut state, "V");
    assert_eq!(state.border_labels(), ["V-LINE"]);
}

#[test]
fn the_vim_label_comes_before_stash() {
    let mut state = normal("abc", 0);
    press(&mut state, "ctrl+s");
    assert_eq!(state.border_labels(), ["NORMAL", "stash"]);
}

// Scenario: vim-mode > Cursor shape and place > Shape in two modes
#[test]
fn the_cursor_is_a_block_in_normal_mode_and_a_bar_in_insert_mode() {
    let mut state = vim_state();
    press(&mut state, "esc");
    assert_eq!(state.cursor_shape(), Some(CursorShape::Block));
    typed(&mut state, "i");
    assert_eq!(state.cursor_shape(), Some(CursorShape::Bar));
    assert_eq!(State::default().cursor_shape(), None);
}

// Scenario: vim-mode > Cursor shape and place > Cursor at the end of a line
#[test]
fn esc_puts_the_cursor_on_the_last_character() {
    let mut state = vim_state();
    typed(&mut state, "abc");
    press(&mut state, "esc");
    assert_eq!(under_cursor(&state), 'c');
}

#[test]
fn esc_in_insert_mode_changes_to_normal_mode() {
    let mut state = vim_state();
    typed(&mut state, "ab");
    press(&mut state, "esc");
    assert_eq!(state.vim_mode(), Some(VimMode::Normal));
    assert_eq!(state.draft(), "ab");
}

#[test]
fn esc_after_a_count_drops_only_the_count() {
    let mut state = normal("a b c d", 0);
    typed(&mut state, "3");
    press(&mut state, "esc");
    assert_eq!(state.vim_mode(), Some(VimMode::Normal));
    typed(&mut state, "w");
    assert_eq!(state.composer().cursor(), 2);
}

// Scenario: vim-mode > Escape key > Esc cancels an operator
#[test]
fn esc_after_an_operator_changes_nothing() {
    let mut state = normal("one two", 0);
    typed(&mut state, "d");
    press(&mut state, "esc");
    assert_eq!(state.draft(), "one two");
    assert_eq!(state.vim_mode(), Some(VimMode::Normal));
}

// Scenario: vim-mode > Keys of insert mode > Composer keys in insert mode
#[test]
fn ctrl_w_in_insert_mode_deletes_the_word_before() {
    let mut state = vim_state();
    typed(&mut state, "one two");
    press(&mut state, "ctrl+w");
    assert_eq!(state.draft(), "one ");
}

// Scenario: vim-mode > Keys of insert mode > History search in insert mode
#[test]
fn ctrl_r_in_insert_mode_opens_the_history_search() {
    let mut state = vim_state();
    press(&mut state, "ctrl+r");
    assert_eq!(state.focus(), Focus::Overlay(Overlay::HistorySearch));
}

#[test]
fn a_global_key_in_normal_mode_runs_its_action() {
    let mut state = normal("abc", 0);
    press(&mut state, "f3");
    assert_eq!(state.focus(), Focus::Overlay(Overlay::TranscriptViewer));
}

// Scenario: vim-mode > Key order outside insert mode > Composer action in normal mode
#[test]
fn ctrl_s_in_normal_mode_stashes_the_draft() {
    let mut state = normal("abc", 0);
    press(&mut state, "ctrl+s");
    assert_eq!(state.draft(), "");
    assert_eq!(state.composer().stash_text().as_deref(), Some("abc"));
}

// Scenario: vim-mode > Key order outside insert mode > Edit key in normal mode
#[test]
fn ctrl_w_in_normal_mode_does_nothing() {
    let mut state = normal("one two", 6);
    press(&mut state, "ctrl+w");
    assert_eq!(state.draft(), "one two");
}

// Scenario: vim-mode > Key order outside insert mode > Vim key wins over a composer key
#[test]
fn ctrl_r_in_normal_mode_is_redo() {
    let mut state = vim_state();
    typed(&mut state, "x");
    press(&mut state, "esc");
    typed(&mut state, "u");
    assert_eq!(state.draft(), "");
    press(&mut state, "ctrl+r");
    assert_eq!(state.draft(), "x");
    assert_eq!(state.focus(), Focus::Composer);
}

// Scenario: vim-mode > Quit key outside insert mode > Ctrl+D in normal mode with an empty draft
#[test]
fn ctrl_d_in_normal_mode_with_an_empty_draft_quits() {
    let mut state = vim_state();
    press(&mut state, "esc");
    press(&mut state, "ctrl+d");
    assert_eq!(state.exit(), Some(Exit::Quit));
}

// Scenario: vim-mode > Quit key outside insert mode > Ctrl+D in normal mode with text
#[test]
fn ctrl_d_in_normal_mode_with_text_does_nothing() {
    let mut state = normal("abc", 0);
    press(&mut state, "ctrl+d");
    assert_eq!(state.draft(), "abc");
    assert_eq!(state.exit(), None);
}

// Scenario: vim-mode > Keys with no command > Letter with no command
#[test]
fn a_letter_with_no_command_does_nothing() {
    let mut state = normal("abc", 0);
    typed(&mut state, "qz");
    assert_eq!(state.draft(), "abc");
    assert_eq!(state.vim_mode(), Some(VimMode::Normal));
}

// Scenario: vim-mode > Alias keys > Alias key table
#[test]
fn each_alias_key_acts_as_its_vim_key() {
    // Left and Backspace act as h.
    for alias in ["left", "backspace"] {
        let mut state = normal("abc", 2);
        press(&mut state, alias);
        assert_eq!(state.composer().cursor(), 1, "{alias}");
    }
    // Right and Space act as l.
    for alias in ["right", "space"] {
        let mut state = normal("abc", 0);
        press(&mut state, alias);
        assert_eq!(state.composer().cursor(), 1, "{alias}");
    }
    // Up acts as k, Down acts as j.
    let mut state = normal("ab\ncd", 4);
    press(&mut state, "up");
    assert_eq!(state.composer().cursor(), 1);
    press(&mut state, "down");
    assert_eq!(state.composer().cursor(), 4);
    // Home acts as 0, End acts as $.
    let mut state = normal("abc", 1);
    press(&mut state, "end");
    assert_eq!(state.composer().cursor(), 2);
    press(&mut state, "home");
    assert_eq!(state.composer().cursor(), 0);
    // Delete acts as x.
    press(&mut state, "delete");
    assert_eq!(state.draft(), "bc");
}

// Scenario: vim-mode > Alias keys > Backspace in normal mode
#[test]
fn backspace_in_normal_mode_moves_left() {
    let mut state = normal("abc", 2);
    press(&mut state, "backspace");
    assert_eq!(state.draft(), "abc");
    assert_eq!(under_cursor(&state), 'b');
}

// Scenario: vim-mode > Lines and words > Word and WORD
#[test]
fn w_stops_at_punctuation_and_capital_w_does_not() {
    let mut state = normal("foo.bar baz", 0);
    typed(&mut state, "w");
    assert_eq!(under_cursor(&state), '.');
    typed(&mut state, "0W");
    assert_eq!(state.composer().cursor(), 8);
}

// Scenario: vim-mode > Lines and words > Line motion on a wrapped line
#[test]
fn j_moves_by_logical_line() {
    let mut state = vim_state();
    // The composer text is 78 columns wide on the default screen.
    let long = "word ".repeat(40);
    state.update(Event::Paste(format!("{long}\nend")));
    press(&mut state, "esc");
    typed(&mut state, "gg");
    let layout = state.composer().layout(78);
    assert!(layout.rows.len() >= 4, "the first line wraps to 3 rows");
    assert_eq!(layout.cursor_row, 0);
    typed(&mut state, "j");
    assert_eq!(line_of_cursor(&state), 2);
}

#[test]
fn an_empty_line_is_one_word() {
    let mut state = normal("one\n\ntwo", 0);
    typed(&mut state, "w");
    assert_eq!(state.composer().cursor(), 4);
    typed(&mut state, "w");
    assert_eq!(under_cursor(&state), 't');
    typed(&mut state, "b");
    assert_eq!(state.composer().cursor(), 4);
}

// Scenario: vim-mode > Commands that start insert mode > Insert command table
#[test]
fn each_insert_command_does_its_step_and_starts_insert_mode() {
    let cases: [(&str, &str, usize, &str); 10] = [
        ("i", "abc", 1, "aXbc"),
        ("a", "abc", 1, "abXc"),
        ("I", "  abc", 3, "  Xabc"),
        ("A", "abc", 0, "abcX"),
        ("o", "ab\ncd", 0, "ab\nX\ncd"),
        ("O", "ab\ncd", 3, "ab\nX\ncd"),
        ("2s", "abcd", 1, "aXd"),
        ("S", "  ab\ncd", 2, "X\ncd"),
        ("cc", "ab\ncd", 3, "ab\nX"),
        ("C", "abcd", 1, "aX"),
    ];
    for (keys, text, cursor, expected) in cases {
        let mut state = normal(text, cursor);
        typed(&mut state, keys);
        assert_eq!(state.vim_mode(), Some(VimMode::Insert), "{keys}");
        typed(&mut state, "X");
        assert_eq!(state.draft(), expected, "{keys}");
    }
    // s, S, cc and C put the deleted text in the register.
    for (keys, deleted) in [("s", "a"), ("S", "abcd"), ("cc", "abcd"), ("C", "abcd")] {
        let mut state = normal("abcd", 0);
        typed(&mut state, keys);
        assert_eq!(state.register().expect("register").text, deleted, "{keys}");
    }
}

// Scenario: vim-mode > Commands that start insert mode > Append at the end of the line
#[test]
fn capital_a_appends_at_the_end_of_the_line() {
    let mut state = normal("abc", 0);
    typed(&mut state, "Ad");
    assert_eq!(state.draft(), "abcd");
}

// Scenario: vim-mode > Commands that start insert mode > Open a line below
#[test]
fn o_opens_a_line_below() {
    let mut state = normal("one", 0);
    typed(&mut state, "otwo");
    assert_eq!(state.draft(), "one\ntwo");
}

// Scenario: vim-mode > Commands that start insert mode > Change a full line
#[test]
fn cc_changes_the_full_line() {
    let mut state = normal("one\ntwo", 0);
    typed(&mut state, "ccnew");
    assert_eq!(state.draft(), "new\ntwo");
}

// Scenario: vim-mode > Motions > Motion table
#[test]
fn each_motion_moves_to_the_target_of_its_row() {
    // (keys, draft, start, end)
    let cases: [(&str, &str, usize, usize); 22] = [
        ("h", "abc", 2, 1),
        ("h", "ab\ncd", 3, 3),
        ("l", "abc", 1, 2),
        ("l", "abc", 2, 2),
        ("j", "abcd\nxy\nabcd", 3, 6),
        ("jj", "abcd\nxy\nabcd", 3, 11),
        ("k", "ab\ncd", 4, 1),
        ("w", "ab cd", 0, 3),
        ("W", "a.b cd", 0, 4),
        ("b", "ab cd", 4, 3),
        ("bb", "ab cd", 4, 0),
        ("B", "ab c.d", 5, 3),
        ("e", "ab cd", 0, 1),
        ("ee", "ab cd", 0, 4),
        ("E", "a.b cd", 0, 2),
        ("0", "abc", 2, 0),
        ("^", "  abc", 4, 2),
        ("$", "abc", 0, 2),
        ("2$", "ab\ncde", 0, 5),
        ("gg", "ab\n  cd", 5, 0),
        ("G", "ab\n  cd", 0, 5),
        ("%", "(a)", 0, 2),
    ];
    for (keys, text, start, end) in cases {
        let mut state = normal(text, start);
        typed(&mut state, keys);
        assert_eq!(state.composer().cursor(), end, "{keys} on {text:?}");
    }
    // In `abcabca`: (keys, start, end).
    let finds: [(&str, usize, usize); 6] = [
        ("fc", 3, 5),
        ("tc", 3, 4),
        ("Fa", 3, 0),
        ("Ta", 3, 1),
        ("fa;", 0, 6),
        ("fa;,", 0, 3),
    ];
    for (keys, start, end) in finds {
        let mut state = normal("abcabca", start);
        typed(&mut state, keys);
        assert_eq!(state.composer().cursor(), end, "{keys}");
    }
    // After t, ; finds the next character, not the one beside the cursor.
    let mut state = normal("a,b,c", 0);
    typed(&mut state, "t,");
    assert_eq!(state.composer().cursor(), 0);
    typed(&mut state, ";");
    assert_eq!(state.composer().cursor(), 2);
}

// Scenario: vim-mode > Motions > Find a character
#[test]
fn f_and_semicolon_find_the_next_comma() {
    let mut state = normal("a,b,c", 0);
    typed(&mut state, "f,");
    assert_eq!(state.composer().cursor(), 1);
    typed(&mut state, ";");
    assert_eq!(state.composer().cursor(), 3);
}

// Scenario: vim-mode > Motions > Matching bracket
#[test]
fn percent_goes_to_the_matching_bracket() {
    let mut state = normal("f(a[1], b)", 0);
    typed(&mut state, "%");
    assert_eq!(state.composer().cursor(), 9);
}

// Scenario: vim-mode > Motions > Line number
#[test]
fn a_count_before_capital_g_goes_to_that_line() {
    let mut state = normal("1\n2\n3\n4\n5", 0);
    typed(&mut state, "3G");
    assert_eq!(line_of_cursor(&state), 3);
}

#[test]
fn a_motion_in_visual_mode_moves_the_end_and_after_an_operator_gives_the_range() {
    let mut state = normal("abcd", 0);
    typed(&mut state, "vl");
    assert_eq!(state.vim_selection(), Some((0, 2)));
    press(&mut state, "esc");
    typed(&mut state, "0dl");
    assert_eq!(state.draft(), "bcd");
}

// Scenario: vim-mode > Motion that cannot move > Character that is not in the line
#[test]
fn a_find_with_no_target_cancels_the_operator() {
    let mut state = normal("abc", 0);
    typed(&mut state, "dfx");
    assert_eq!(state.draft(), "abc");
    assert_eq!(state.vim_mode(), Some(VimMode::Normal));
}

// Scenario: vim-mode > Motion that cannot move > Count larger than the draft
#[test]
fn a_count_larger_than_the_draft_goes_to_the_last_line() {
    let mut state = normal("a\nb\nc", 0);
    typed(&mut state, "9j");
    assert_eq!(line_of_cursor(&state), 3);
}

// Scenario: vim-mode > History from normal mode > Older prompt with k
#[test]
fn k_on_the_first_line_steps_back_in_the_history() {
    let mut state = vim_state();
    state.add_history("first");
    state.add_history("second");
    press(&mut state, "esc");
    typed(&mut state, "k");
    assert_eq!(state.draft(), "second");
    typed(&mut state, "k");
    assert_eq!(state.draft(), "first");
    typed(&mut state, "j");
    assert_eq!(state.draft(), "second");
}

// Scenario: vim-mode > History from normal mode > Operator on the last line
#[test]
fn dj_on_the_only_line_changes_nothing() {
    let mut state = vim_state();
    state.add_history("old");
    state.update(Event::Paste("abc".to_owned()));
    press(&mut state, "esc");
    typed(&mut state, "dj");
    assert_eq!(state.draft(), "abc");
}

// Scenario: vim-mode > Counts > Count before a motion
#[test]
fn three_w_moves_three_words() {
    let mut state = normal("a b c d e", 0);
    typed(&mut state, "3w");
    assert_eq!(under_cursor(&state), 'd');
}

// Scenario: vim-mode > Counts > Count before a doubled operator
#[test]
fn two_dd_deletes_two_lines() {
    let mut state = normal("one\ntwo\nthree", 0);
    typed(&mut state, "2dd");
    assert_eq!(state.draft(), "three");
}

// Scenario: vim-mode > Counts > Count inside an operator
#[test]
fn d2w_deletes_two_words() {
    let mut state = normal("a b c d", 0);
    typed(&mut state, "d2w");
    assert_eq!(state.draft(), "c d");
}

#[test]
fn counts_before_and_inside_an_operator_multiply() {
    let mut state = normal("a b c d e f g", 0);
    typed(&mut state, "2d3w");
    assert_eq!(state.draft(), "g");
}

#[test]
fn a_count_stops_at_9999() {
    let mut state = normal(&"x".repeat(20), 0);
    typed(&mut state, "99999l");
    assert_eq!(state.composer().cursor(), 19);
    typed(&mut state, "0");
    // The digits after the count of 1234 do nothing.
    typed(&mut state, "123456x");
    assert_eq!(state.draft(), "");
}

// Scenario: vim-mode > Counts > Zero as a motion and as a digit
#[test]
fn zero_is_a_motion_first_and_a_digit_after_a_digit() {
    let mut state = normal(&"x".repeat(12), 11);
    typed(&mut state, "0");
    assert_eq!(state.composer().cursor(), 0);
    typed(&mut state, "10l");
    assert_eq!(state.composer().cursor(), 10);
}

// Scenario: vim-mode > Commands without a count > Count before i
#[test]
fn a_count_before_i_has_no_effect() {
    let mut state = vim_state();
    press(&mut state, "esc");
    typed(&mut state, "3iab");
    press(&mut state, "esc");
    assert_eq!(state.draft(), "ab");
}

#[test]
fn a_count_before_a_text_object_has_no_effect() {
    let mut state = normal("a b c", 0);
    typed(&mut state, "d3iw");
    assert_eq!(state.draft(), " b c");
}

// Scenario: vim-mode > Operators > Delete a word
#[test]
fn dw_deletes_the_word_and_its_space() {
    let mut state = normal("one two three", 4);
    typed(&mut state, "dw");
    assert_eq!(state.draft(), "one three");
    assert_eq!(state.register().expect("register").text, "two ");
    assert_eq!(state.composer().cursor(), 4);
}

// Scenario: vim-mode > Operators > Change to the end of a word
#[test]
fn ce_changes_to_the_end_of_the_word() {
    let mut state = normal("one two", 0);
    typed(&mut state, "ce1");
    assert_eq!(state.draft(), "1 two");
    assert_eq!(state.vim_mode(), Some(VimMode::Insert));
}

// Scenario: vim-mode > Operators > Yank changes no text
#[test]
fn y_dollar_yanks_to_the_end_of_the_line() {
    let mut state = normal("one two", 4);
    typed(&mut state, "y$");
    assert_eq!(state.draft(), "one two");
    assert_eq!(state.register().expect("register").text, "two");
    assert_eq!(state.composer().cursor(), 4);
}

// Scenario: vim-mode > Key that ends an operator > Wrong key after an operator
#[test]
fn a_wrong_key_after_an_operator_cancels_it() {
    let mut state = normal("one two", 0);
    typed(&mut state, "dq");
    assert_eq!(state.draft(), "one two");
    assert_eq!(state.vim_mode(), Some(VimMode::Normal));
    // The key has no other effect: `w` after the cancel is a motion.
    typed(&mut state, "w");
    assert_eq!(state.draft(), "one two");
}

// Scenario: vim-mode > Range of a motion > Inclusive motion
#[test]
fn an_inclusive_motion_deletes_its_target() {
    let mut state = normal("a(b)c", 0);
    typed(&mut state, "df)");
    assert_eq!(state.draft(), "c");
}

// Scenario: vim-mode > Range of a motion > Exclusive motion
#[test]
fn an_exclusive_motion_keeps_its_target() {
    let mut state = normal("abcd", 2);
    typed(&mut state, "d0");
    assert_eq!(state.draft(), "cd");
}

// Scenario: vim-mode > Range of a motion > Linewise motion
#[test]
fn a_linewise_motion_deletes_full_lines() {
    let mut state = normal("one\ntwo\nthree", 0);
    typed(&mut state, "dj");
    assert_eq!(state.draft(), "three");
}

#[test]
fn c_with_a_linewise_range_leaves_one_empty_line() {
    let mut state = normal("one\ntwo\nthree", 0);
    typed(&mut state, "cjX");
    assert_eq!(state.draft(), "X\nthree");
}

// Scenario: vim-mode > Line forms of the operators > Line form table
#[test]
fn each_line_form_has_the_effect_of_its_row() {
    let mut state = normal("a\nb\nc", 0);
    typed(&mut state, "2dd");
    assert_eq!(state.draft(), "c");
    assert!(state.register().expect("register").linewise);

    let mut state = normal("a\nb\nc", 0);
    typed(&mut state, "2ccX");
    assert_eq!(state.draft(), "X\nc");

    let mut state = normal("a\nb\nc", 0);
    typed(&mut state, "2yy");
    let register = state.register().expect("register");
    assert_eq!((register.text.as_str(), register.linewise), ("a\nb", true));

    let mut state = normal("one two", 3);
    typed(&mut state, "D");
    assert_eq!(state.draft(), "one");

    let mut state = normal("one two", 3);
    typed(&mut state, "CX");
    assert_eq!(state.draft(), "oneX");

    let mut state = normal("a\nb", 0);
    typed(&mut state, "Y");
    let register = state.register().expect("register");
    assert_eq!((register.text.as_str(), register.linewise), ("a", true));
}

// Scenario: vim-mode > Line forms of the operators > Delete the only line
#[test]
fn dd_on_the_only_line_empties_the_draft() {
    let mut state = normal("abc", 0);
    typed(&mut state, "dd");
    assert_eq!(state.draft(), "");
    assert_eq!(state.vim_mode(), Some(VimMode::Normal));
}

// Scenario: vim-mode > Line forms of the operators > Delete to the end of the line
#[test]
fn capital_d_deletes_to_the_end_of_the_line() {
    let mut state = normal("one two", 3);
    typed(&mut state, "D");
    assert_eq!(state.draft(), "one");
}

// Scenario: vim-mode > Word motions after an operator > Change a word keeps the space
#[test]
fn cw_keeps_the_space_after_the_word() {
    let mut state = normal("one two", 0);
    typed(&mut state, "cw1");
    assert_eq!(state.draft(), "1 two");
}

// Scenario: vim-mode > Word motions after an operator > Delete the last word of a line
#[test]
fn dw_on_the_last_word_of_a_line_keeps_the_line_break() {
    let mut state = normal("one two\nthree", 4);
    typed(&mut state, "dw");
    assert_eq!(state.draft(), "one \nthree");
}

// Scenario: vim-mode > Text objects > Text object table
#[test]
fn each_text_object_selects_the_range_of_its_row() {
    // (keys, draft, cursor, draft after the delete)
    let cases: [(&str, &str, usize, &str); 33] = [
        ("diw", "ab cd ef", 3, "ab  ef"),
        ("diw", "ab   cd", 3, "abcd"),
        ("daw", "ab cd ef", 3, "ab ef"),
        ("daw", "ab cd", 3, "ab"),
        ("diW", "a.b c", 1, " c"),
        ("daW", "a.b c", 1, "c"),
        ("di\"", "x \"ab\" y", 3, "x \"\" y"),
        ("da\"", "x \"ab\" y", 3, "x y"),
        ("di'", "x 'ab' y", 3, "x '' y"),
        ("da'", "x 'ab' y", 3, "x y"),
        ("di`", "x `ab` y", 3, "x `` y"),
        ("da`", "x `ab` y", 3, "x y"),
        ("di(", "f(ab)", 2, "f()"),
        ("di)", "f(ab)", 2, "f()"),
        ("dib", "f(ab)", 2, "f()"),
        ("da(", "f(ab)", 2, "f"),
        ("da)", "f(ab)", 2, "f"),
        ("dab", "f(ab)", 2, "f"),
        ("di[", "x[ab]", 2, "x[]"),
        ("da]", "x[ab]", 2, "x"),
        ("di{", "x{ab}", 2, "x{}"),
        ("diB", "x{ab}", 2, "x{}"),
        ("da}", "x{ab}", 2, "x"),
        ("daB", "x{ab}", 2, "x"),
        ("di<", "x<ab>", 2, "x<>"),
        ("da>", "x<ab>", 2, "x"),
        ("di]", "x[ab]", 2, "x[]"),
        ("da[", "x[ab]", 2, "x"),
        ("di}", "x{ab}", 2, "x{}"),
        ("da{", "x{ab}", 2, "x"),
        ("di>", "x<ab>", 2, "x<>"),
        ("da<", "x<ab>", 2, "x"),
        // With no white space after the pair, the white space before it.
        ("da\"", "x \"ab\"", 3, "x"),
    ];
    for (keys, text, cursor, expected) in cases {
        let mut state = normal(text, cursor);
        typed(&mut state, keys);
        assert_eq!(state.draft(), expected, "{keys} on {text:?}");
    }
    // The other operators take a text object too.
    let mut state = normal("ab cd", 3);
    typed(&mut state, "yiw");
    assert_eq!(state.register().expect("register").text, "cd");
    typed(&mut state, "ciwX");
    assert_eq!(state.draft(), "ab X");
}

// Scenario: vim-mode > Text objects > Change inside a word
#[test]
fn ciw_changes_the_word() {
    let mut state = normal("fix the test", 5);
    typed(&mut state, "ciwa");
    assert_eq!(state.draft(), "fix a test");
}

// Scenario: vim-mode > Text objects > Delete a word with its space
#[test]
fn daw_deletes_the_word_and_the_space_after_it() {
    let mut state = normal("fix the test", 5);
    typed(&mut state, "daw");
    assert_eq!(state.draft(), "fix test");
}

// Scenario: vim-mode > Text objects > No bracket around the cursor
#[test]
fn di_paren_without_brackets_changes_nothing() {
    let mut state = normal("plain text", 0);
    typed(&mut state, "di(");
    assert_eq!(state.draft(), "plain text");
    assert_eq!(state.vim_mode(), Some(VimMode::Normal));
}

// Scenario: vim-mode > Pairs of text objects > Quote object from before the quote
#[test]
fn a_quote_object_before_the_first_quote_uses_the_first_pair() {
    let mut state = normal("say \"hi there\" now", 0);
    typed(&mut state, "di\"");
    assert_eq!(state.draft(), "say \"\" now");
}

// Scenario: vim-mode > Pairs of text objects > Quote object with its space
#[test]
fn da_quote_deletes_the_quotes_and_the_space_after() {
    let mut state = normal("say \"hi\" now", 5);
    typed(&mut state, "da\"");
    assert_eq!(state.draft(), "say now");
}

// Scenario: vim-mode > Pairs of text objects > Nested brackets
#[test]
fn di_paren_uses_the_nearest_pair() {
    let mut state = normal("f(a, g(b), c)", 7);
    typed(&mut state, "di(");
    assert_eq!(state.draft(), "f(a, g(), c)");
}

// Scenario: vim-mode > Pairs of text objects > Brackets on two lines
#[test]
fn a_bracket_pair_can_span_lines() {
    let mut state = normal("{ a\nb }", 4);
    typed(&mut state, "da{");
    assert_eq!(state.draft(), "");
}

// Scenario: vim-mode > Other commands of normal mode > Normal command table
#[test]
fn each_normal_command_has_the_effect_of_its_row() {
    // (keys, draft, cursor, draft after)
    let cases: [(&str, &str, usize, &str); 13] = [
        ("x", "abc", 0, "bc"),
        ("2x", "abc", 0, "c"),
        ("5x", "ab\ncd", 0, "\ncd"),
        ("X", "abc", 2, "ac"),
        ("2X", "abc", 2, "c"),
        ("2rx", "abc", 0, "xxc"),
        ("4rx", "abc", 0, "abc"),
        ("2~", "aBc", 0, "Abc"),
        ("J", "a\nb", 0, "a b"),
        ("3J", "a\nb\nc", 0, "a b c"),
        ("2>>", "a\nb\nc", 0, "  a\n  b\nc"),
        ("<<", "    a", 4, "  a"),
        ("<<", " a", 1, "a"),
    ];
    for (keys, text, cursor, expected) in cases {
        let mut state = normal(text, cursor);
        typed(&mut state, keys);
        assert_eq!(state.draft(), expected, "{keys} on {text:?}");
    }
    // x and X fill the register.
    let mut state = normal("abc", 1);
    typed(&mut state, "X");
    assert_eq!(state.register().expect("register").text, "a");
    // p, P and counts.
    let mut state = normal("ab", 0);
    typed(&mut state, "yl2p");
    assert_eq!(state.draft(), "aaab");
    typed(&mut state, "0P");
    assert_eq!(state.draft(), "aaaab");
    // u and Ctrl+R with a count.
    let mut state = normal("abc", 0);
    typed(&mut state, "xx2u");
    assert_eq!(state.draft(), "abc");
    press(&mut state, "2");
    press(&mut state, "ctrl+r");
    assert_eq!(state.draft(), "c");
    // . repeats the last change.
    let mut state = normal("abcd", 0);
    typed(&mut state, "x.");
    assert_eq!(state.draft(), "cd");
}

// Scenario: vim-mode > Other commands of normal mode > Replace a character
#[test]
fn r_replaces_the_character_under_the_cursor() {
    let mut state = normal("cat", 0);
    typed(&mut state, "rb");
    assert_eq!(state.draft(), "bat");
    assert_eq!(state.vim_mode(), Some(VimMode::Normal));
}

// Scenario: vim-mode > Other commands of normal mode > Change of case
#[test]
fn tilde_changes_the_case_and_moves_right() {
    let mut state = normal("abc", 0);
    typed(&mut state, "2~");
    assert_eq!(state.draft(), "ABc");
    assert_eq!(under_cursor(&state), 'c');
}

// Scenario: vim-mode > Other commands of normal mode > Indent and remove the indent
#[test]
fn indent_adds_and_removes_two_spaces() {
    let mut state = normal("item", 0);
    typed(&mut state, ">>");
    assert_eq!(state.draft(), "  item");
    typed(&mut state, "<<");
    assert_eq!(state.draft(), "item");
}

// Scenario: vim-mode > Join of lines > Join two lines
#[test]
fn j_joins_with_one_space() {
    let mut state = normal("one\n  two", 0);
    typed(&mut state, "J");
    assert_eq!(state.draft(), "one two");
}

// Scenario: vim-mode > Join of lines > Join with an empty line
#[test]
fn j_with_an_empty_line_adds_no_space() {
    let mut state = normal("one\n", 0);
    typed(&mut state, "J");
    assert_eq!(state.draft(), "one");
}

#[test]
fn j_after_white_space_or_on_the_last_line_adds_no_space() {
    let mut state = normal("one \ntwo", 0);
    typed(&mut state, "J");
    assert_eq!(state.draft(), "one two");
    typed(&mut state, "J");
    assert_eq!(state.draft(), "one two");
}

// Scenario: vim-mode > Register > Yank a line and put it
#[test]
fn yy_and_p_put_the_line_below() {
    let mut state = normal("one\ntwo", 0);
    typed(&mut state, "yyp");
    assert_eq!(state.draft(), "one\none\ntwo");
}

// Scenario: vim-mode > Register > Put text that is not linewise
#[test]
fn yl_and_p_put_after_the_cursor() {
    let mut state = normal("ab", 0);
    typed(&mut state, "ylp");
    assert_eq!(state.draft(), "aab");
}

#[test]
fn p_with_an_empty_kill_ring_changes_nothing() {
    let mut state = normal("ab", 0);
    typed(&mut state, "pP");
    assert_eq!(state.draft(), "ab");
}

// Scenario: vim-mode > Register > Kill in insert mode and put in normal mode
#[test]
fn a_kill_in_insert_mode_is_the_register_of_p() {
    let mut state = vim_state();
    typed(&mut state, "one two");
    press(&mut state, "ctrl+w");
    press(&mut state, "esc");
    typed(&mut state, "P");
    assert!(state.draft().contains("two"), "{}", state.draft());
    assert!(!state.register().expect("register").linewise);
}

// Scenario: vim-mode > Register > Yank in normal mode and the yank action
#[test]
fn a_vim_yank_is_the_entry_of_ctrl_y() {
    let mut state = normal("word", 0);
    typed(&mut state, "yiwA");
    press(&mut state, "ctrl+y");
    assert_eq!(state.draft(), "wordword");
}

// Scenario: vim-mode > Visual modes > Select and delete characters
#[test]
fn v_l_l_d_deletes_three_characters() {
    let mut state = normal("abcdef", 1);
    typed(&mut state, "vll");
    assert_eq!(state.vim_selection(), Some((1, 4)));
    typed(&mut state, "d");
    assert_eq!(state.draft(), "aef");
    assert_eq!(state.vim_mode(), Some(VimMode::Normal));
}

// Scenario: vim-mode > Visual modes > Select and yank lines
#[test]
fn capital_v_j_y_yanks_two_lines() {
    let mut state = normal("one\ntwo\nthree", 0);
    typed(&mut state, "Vj");
    assert_eq!(state.vim_selection(), Some((0, 7)));
    typed(&mut state, "y");
    let register = state.register().expect("register");
    assert_eq!(
        (register.text.as_str(), register.linewise),
        ("one\ntwo", true)
    );
    assert_eq!(state.draft(), "one\ntwo\nthree");
}

// Scenario: vim-mode > Visual modes > Text object in visual mode
#[test]
fn a_text_object_sets_the_selection() {
    let mut state = normal("call(a, b)", 5);
    typed(&mut state, "vi(");
    assert_eq!(state.vim_selection(), Some((5, 9)));
    typed(&mut state, "d");
    assert_eq!(state.draft(), "call()");
}

// Scenario: vim-mode > Commands of the visual modes > Visual command table
#[test]
fn each_visual_command_has_the_effect_of_its_row() {
    // (keys, draft, cursor, draft after, mode after)
    let cases: [(&str, &str, usize, &str, VimMode); 11] = [
        ("vld", "abcd", 1, "ad", VimMode::Normal),
        ("vlx", "abcd", 1, "ad", VimMode::Normal),
        ("vlcX", "abcd", 1, "aXd", VimMode::Insert),
        ("vly", "abcd", 1, "abcd", VimMode::Normal),
        ("Vj>", "a\nb\nc", 0, "  a\n  b\nc", VimMode::Normal),
        ("Vj<", "  a\n  b", 0, "a\nb", VimMode::Normal),
        ("vl~", "abcd", 1, "aBCd", VimMode::Normal),
        ("VjJ", "a\nb\nc", 0, "a b\nc", VimMode::Normal),
        ("vJ", "a\nb", 0, "a b", VimMode::Normal),
        ("vv", "ab", 0, "ab", VimMode::Normal),
        ("Vv", "ab", 0, "ab", VimMode::Visual),
    ];
    for (keys, text, cursor, expected, mode) in cases {
        let mut state = normal(text, cursor);
        typed(&mut state, keys);
        assert_eq!(state.draft(), expected, "{keys} on {text:?}");
        assert_eq!(state.vim_mode(), Some(mode), "{keys}");
    }
    // y puts the cursor at the start of the selection.
    let mut state = normal("abcd", 2);
    typed(&mut state, "vhhy");
    assert_eq!(state.composer().cursor(), 0);
    assert_eq!(state.register().expect("register").text, "abc");
    // vV changes to visual line mode, and VV changes to normal mode.
    let mut state = normal("ab", 0);
    typed(&mut state, "vV");
    assert_eq!(state.vim_mode(), Some(VimMode::VisualLine));
    typed(&mut state, "V");
    assert_eq!(state.vim_mode(), Some(VimMode::Normal));
    // p replaces the selection with the register, and the replaced text
    // becomes the register.
    let mut state = normal("abc", 0);
    typed(&mut state, "ylvlp");
    assert_eq!(state.draft(), "ac");
    assert_eq!(state.vim_mode(), Some(VimMode::Normal));
    assert_eq!(state.register().expect("register").text, "ab");
    // o moves the cursor to the other end, and the selection stays.
    let mut state = normal("abcd", 1);
    typed(&mut state, "vlo");
    assert_eq!(state.composer().cursor(), 1);
    assert_eq!(state.vim_selection(), Some((1, 3)));
    assert_eq!(state.vim_mode(), Some(VimMode::Visual));
}

// Scenario: vim-mode > Commands of the visual modes > Other end of the selection
#[test]
fn o_moves_to_the_other_end_of_the_selection() {
    let mut state = normal("abcdef", 2);
    typed(&mut state, "vlohd");
    assert_eq!(state.draft(), "aef");
}

// Scenario: vim-mode > Commands of the visual modes > Replace the selection with the register
#[test]
fn p_in_visual_mode_swaps_the_selection_and_the_register() {
    let mut state = normal("old new", 4);
    typed(&mut state, "yiw0vep");
    assert_eq!(state.draft(), "new new");
    assert_eq!(state.register().expect("register").text, "old");
}

// Scenario: vim-mode > Commands of the visual modes > Change between the visual modes
#[test]
fn capital_v_two_times_ends_in_normal_mode() {
    let mut state = normal("ab", 0);
    typed(&mut state, "v");
    typed(&mut state, "V");
    assert_eq!(state.border_labels(), ["V-LINE"]);
    typed(&mut state, "V");
    assert_eq!(state.border_labels(), ["NORMAL"]);
}

// Scenario: vim-mode > Submit from the vim mode > Enter in normal mode
#[test]
fn enter_in_normal_mode_submits_the_draft() {
    let mut state = normal("run the tests", 0);
    press(&mut state, "enter");
    assert_eq!(state.take_submitted().as_deref(), Some("run the tests"));
}

#[test]
fn enter_in_visual_mode_submits_the_draft() {
    let mut state = normal("run", 0);
    typed(&mut state, "vl");
    press(&mut state, "enter");
    assert_eq!(state.take_submitted().as_deref(), Some("run"));
    assert_eq!(state.vim_mode(), Some(VimMode::Insert));
}

// Scenario: vim-mode > Submit from the vim mode > Enter after an operator
#[test]
fn enter_after_an_operator_only_cancels_it() {
    let mut state = normal("run the tests", 0);
    typed(&mut state, "d");
    press(&mut state, "enter");
    assert_eq!(state.take_submitted(), None);
    assert_eq!(state.draft(), "run the tests");
    assert_eq!(state.vim_mode(), Some(VimMode::Normal));
}

// Scenario: vim-mode > Trigger characters in the vim mode > Slash in normal mode
#[test]
fn slash_in_normal_mode_does_nothing() {
    let mut state = vim_state();
    press(&mut state, "esc");
    typed(&mut state, "/");
    assert_eq!(state.draft(), "");
    assert_eq!(state.focus(), Focus::Composer);
    assert!(state.slash_list().is_none(), "no slash popup shows");
}

// Scenario: vim-mode > Trigger characters in the vim mode > Slash in insert mode
#[test]
fn slash_in_insert_mode_opens_the_slash_popup() {
    let mut state = vim_state();
    assert_eq!(state.vim_mode(), Some(VimMode::Insert));
    typed(&mut state, "/");
    assert!(state.slash_list().is_some(), "the slash popup shows");
}

// Scenario: vim-mode > Popups in the vim mode > Esc with an open popup
#[test]
fn esc_closes_the_popup_and_keeps_insert_mode() {
    let mut state = vim_state();
    typed(&mut state, "/co");
    assert!(state.slash_list().is_some(), "the slash popup is open");
    press(&mut state, "esc");
    assert!(state.slash_list().is_none(), "the popup is closed");
    assert_eq!(state.vim_mode(), Some(VimMode::Insert));
}

// Scenario: vim-mode > Key order outside insert mode > Global key in normal mode
#[test]
fn ctrl_p_in_normal_mode_opens_the_palette() {
    let mut state = normal("abc", 0);
    press(&mut state, "ctrl+p");
    assert!(state.palette().is_some(), "the command palette opens");
    assert_eq!(state.draft(), "abc");
}

// Scenario: vim-mode > Change of the vim setting > Turn the vim mode off in normal mode
#[test]
fn a_reload_that_turns_the_vim_mode_off_keeps_the_draft() {
    let mut state = normal("abc", 0);
    state.update(Event::Run(
        lott_core::action::action("config.reload").expect("the action exists"),
    ));
    assert!(state.take_reload(), "the loop reads the file again");
    state.apply_reload(Settings::default(), Vec::new(), None);

    assert_eq!(state.draft(), "abc");
    assert_eq!(state.vim_mode(), None);
    typed(&mut state, "x");
    assert_eq!(state.draft(), "xabc");
}

// Scenario: vim-mode > Paste outside insert mode > Paste in normal mode
#[test]
fn a_paste_in_normal_mode_goes_before_the_cursor() {
    let mut state = normal("ad", 1);
    state.update(Event::Paste("bc".to_owned()));
    assert_eq!(state.draft(), "abcd");
    assert_eq!(state.vim_mode(), Some(VimMode::Normal));
}

// Scenario: vim-mode > Paste outside insert mode > Pasted text is no command
#[test]
fn pasted_text_is_no_command() {
    let mut state = normal("keep this", 0);
    state.update(Event::Paste("dd".to_owned()));
    assert!(state.draft().contains("keep this"));
    assert!(state.draft().contains("dd"));
}

#[test]
fn a_paste_replaces_the_selection_and_keeps_the_register() {
    let mut state = normal("abcd", 1);
    typed(&mut state, "ylvl");
    state.update(Event::Paste("X".to_owned()));
    assert_eq!(state.draft(), "aXd");
    assert_eq!(state.vim_mode(), Some(VimMode::Normal));
    assert_eq!(state.register().expect("register").text, "b");

    let mut state = normal("ab", 0);
    typed(&mut state, "d");
    state.update(Event::Paste("X".to_owned()));
    assert_eq!(state.draft(), "Xab");
    assert_eq!(state.vim_mode(), Some(VimMode::Normal));
}

// Scenario: vim-mode > Undo steps in the vim mode > Undo one stay in insert mode
#[test]
fn one_stay_in_insert_mode_is_one_undo_step() {
    let mut state = vim_state();
    let start = Instant::now();
    for (i, c) in "hello".chars().enumerate() {
        state.update_at(Event::Key(Key::plain(KeyCode::Char(c))), start + ms(i));
    }
    let later = start + Duration::from_secs(3);
    for (i, c) in " world".chars().enumerate() {
        state.update_at(Event::Key(Key::plain(KeyCode::Char(c))), later + ms(i));
    }
    state.update_at(key("esc"), later + Duration::from_secs(1));
    state.update_at(key("u"), later + Duration::from_secs(2));
    assert_eq!(state.draft(), "");
}

fn ms(n: usize) -> Duration {
    Duration::from_millis(u64::try_from(n).unwrap_or(0) * 10)
}

// Scenario: vim-mode > Undo steps in the vim mode > Undo a change command
#[test]
fn u_reverts_a_change_command_and_its_typed_text() {
    let mut state = normal("one two", 0);
    typed(&mut state, "cw1");
    press(&mut state, "esc");
    typed(&mut state, "u");
    assert_eq!(state.draft(), "one two");
}

// Scenario: vim-mode > Undo steps in the vim mode > Redo
#[test]
fn ctrl_r_redoes_the_undone_command() {
    let mut state = normal("abc", 0);
    typed(&mut state, "xu");
    assert_eq!(state.draft(), "abc");
    press(&mut state, "ctrl+r");
    assert_eq!(state.draft(), "bc");
}

#[test]
fn each_command_in_normal_mode_is_one_undo_step() {
    let mut state = normal("abcd", 0);
    typed(&mut state, "xxu");
    assert_eq!(state.draft(), "bcd");
}

// Scenario: vim-mode > Repeat of the last change > Repeat a delete
#[test]
fn dot_repeats_dw() {
    let mut state = normal("a b c d", 0);
    typed(&mut state, "dw.");
    assert_eq!(state.draft(), "c d");
}

// Scenario: vim-mode > Repeat of the last change > Repeat a change with typed text
#[test]
fn dot_repeats_cw_with_its_text() {
    let mut state = normal("x x", 0);
    typed(&mut state, "cwyes");
    press(&mut state, "esc");
    typed(&mut state, "w.");
    assert_eq!(state.draft(), "yes yes");
}

// Scenario: vim-mode > Repeat of the last change > New count for a repeat
#[test]
fn a_count_before_dot_replaces_the_count() {
    let mut state = normal("abcdef", 0);
    typed(&mut state, "x3.");
    assert_eq!(state.draft(), "ef");
}

#[test]
fn a_motion_a_yank_and_an_undo_are_no_change() {
    let mut state = normal("abcdef", 0);
    typed(&mut state, ".");
    assert_eq!(state.draft(), "abcdef");
    typed(&mut state, "xylu.");
    assert_eq!(state.draft(), "bcdef");
}

// Scenario: vim-mode > Repeat of a visual change > Repeat a delete of two characters
#[test]
fn dot_after_a_visual_delete_deletes_as_many_characters() {
    let mut state = normal("abcdef", 0);
    typed(&mut state, "vld.");
    assert_eq!(state.draft(), "ef");
}

#[test]
fn dot_after_a_visual_line_change_acts_on_as_many_lines() {
    let mut state = normal("a\nb\nc\nd\ne", 0);
    typed(&mut state, "Vjd.");
    assert_eq!(state.draft(), "e");
}

fn lines_one_to_ten() -> String {
    let ten: Vec<String> = (1..=10).map(|n| format!("l{n}")).collect();
    ten.join("\n")
}

fn chip_draft() -> State {
    let mut state = vim_state();
    typed(&mut state, "a");
    state.update(Event::Paste(lines_one_to_ten()));
    typed(&mut state, "b");
    press(&mut state, "esc");
    press(&mut state, "h");
    state
}

// Scenario: vim-mode > Chips and character clusters > Delete a chip with x
#[test]
fn x_deletes_a_chip_as_one_character() {
    let mut state = chip_draft();
    assert_eq!(state.composer().chips()[0].label, "[Pasted #1 +10 lines]");
    typed(&mut state, "x");
    assert_eq!(state.draft(), "ab");
}

// Scenario: vim-mode > Chips and character clusters > Put a chip back
#[test]
fn p_puts_a_deleted_chip_back() {
    let mut state = chip_draft();
    typed(&mut state, "x");
    assert!(state.composer().chips().is_empty());
    typed(&mut state, "P");
    assert_eq!(state.draft(), format!("a{}b", lines_one_to_ten()));
    let labels: Vec<&str> = state
        .composer()
        .chips()
        .into_iter()
        .map(|chip| chip.label.as_str())
        .collect();
    assert_eq!(labels, ["[Pasted #1 +10 lines]"]);
}

#[test]
fn r_and_tilde_keep_a_chip_and_a_chip_is_a_word() {
    let mut state = chip_draft();
    typed(&mut state, "h3rx");
    assert_eq!(state.composer().chips().len(), 1);
    assert!(state.draft().starts_with('x'));
    assert!(state.draft().ends_with('x'));
    typed(&mut state, "0w");
    assert_eq!(state.composer().cursor(), 1);
}

// Scenario: vim-mode > Chips and character clusters > Wide character
#[test]
fn a_wide_character_is_one_character() {
    let mut state = normal("日本語", 0);
    typed(&mut state, "lx");
    assert_eq!(state.draft(), "日語");
}

fn vim_state_with_composer_keys(id: &str, keys: &[&str]) -> State {
    let mut settings = Settings::default();
    settings.composer.vim = true;
    let entry = BTreeMap::from([(
        id.to_owned(),
        keys.iter().map(|k| (*k).to_owned()).collect(),
    )]);
    settings.keys.insert("composer".to_owned(), entry);
    State::new(settings, Vec::new())
}

#[test]
fn a_character_key_of_a_composer_action_runs_it_in_normal_mode() {
    let mut state = vim_state_with_composer_keys("prompt.stash", &["q"]);
    typed(&mut state, "abc");
    press(&mut state, "esc");
    typed(&mut state, "q");
    assert_eq!(state.draft(), "");
    assert_eq!(state.composer().stash_text().as_deref(), Some("abc"));
}

#[test]
fn a_character_key_of_a_composer_action_after_an_operator_only_cancels_it() {
    let mut state = vim_state_with_composer_keys("prompt.stash", &["q"]);
    typed(&mut state, "abc");
    press(&mut state, "esc");
    typed(&mut state, "dq");
    assert_eq!(state.draft(), "abc");
    assert!(!state.composer().has_stash());
    assert_eq!(state.vim_mode(), Some(VimMode::Normal));
}

#[test]
fn a_character_quit_key_quits_in_normal_mode_with_an_empty_draft() {
    let mut state = vim_state_with_composer_keys("edit.delete_forward_or_quit", &["q"]);
    press(&mut state, "esc");
    typed(&mut state, "q");
    assert_eq!(state.exit(), Some(Exit::Quit));
}

#[test]
fn an_editor_edit_in_normal_mode_keeps_the_cursor_on_a_character() {
    let mut state = normal("old", 0);
    state.update(Event::Editor(EditorOutcome::Saved(b"new text\n".to_vec())));
    assert_eq!(state.draft(), "new text");
    assert_eq!(under_cursor(&state), 't');
    assert_eq!(state.composer().cursor(), 7);
}

#[test]
fn a_history_entry_in_visual_mode_keeps_the_selection_in_the_draft() {
    let mut state = vim_state();
    state.add_history("日本語");
    state.update(Event::Paste("0123456789".to_owned()));
    press(&mut state, "esc");
    typed(&mut state, "v");
    press(&mut state, "ctrl+r");
    assert_eq!(state.focus(), Focus::Overlay(Overlay::HistorySearch));
    press(&mut state, "enter");
    assert_eq!(state.draft(), "日本語");
    typed(&mut state, "d");
    assert_eq!(state.vim_mode(), Some(VimMode::Normal));
    assert_eq!(state.draft().chars().count(), 2);
}

#[test]
fn an_expanded_paste_in_visual_mode_keeps_the_ends_on_characters() {
    let mut state = vim_state();
    state.update(Event::Paste("a\n😀\n2\n3\n4\n5".to_owned()));
    typed(&mut state, "xyz");
    press(&mut state, "esc");
    typed(&mut state, "0v");
    press(&mut state, "alt+e");
    assert_eq!(state.draft(), "a\n😀\n2\n3\n4\n5xyz");
    typed(&mut state, "d");
    assert_eq!(state.vim_mode(), Some(VimMode::Normal));
}

#[test]
fn insert_and_esc_with_no_text_keep_the_last_change() {
    let mut state = normal("abcd", 0);
    typed(&mut state, "xi");
    press(&mut state, "esc");
    typed(&mut state, ".");
    assert_eq!(state.draft(), "cd");

    let mut state = normal("abcd", 2);
    typed(&mut state, "i");
    press(&mut state, "esc");
    assert_eq!(state.composer().cursor(), 1);
    typed(&mut state, ".");
    assert_eq!(state.composer().cursor(), 1);
    assert_eq!(state.draft(), "abcd");
}

#[test]
fn a_visual_line_command_ending_on_an_empty_line_takes_only_the_selected_lines() {
    let mut state = normal("\n  item", 0);
    typed(&mut state, "v<");
    assert_eq!(state.draft(), "\n  item");

    let mut state = normal("a\n\nc", 0);
    typed(&mut state, "vj>");
    assert_eq!(state.draft(), "  a\n  \nc");

    let mut state = normal("a\n\nc", 0);
    typed(&mut state, "vjJ");
    assert_eq!(state.draft(), "a\nc");
}

#[test]
fn j_after_dollar_keeps_the_column_where_the_run_started() {
    let mut state = normal("ab\nabcdef", 0);
    typed(&mut state, "$");
    assert_eq!(state.composer().cursor(), 1);
    typed(&mut state, "j");
    assert_eq!(state.composer().cursor(), 4);
}

#[test]
fn a_paste_in_normal_mode_ends_the_second_ctrl_c_step() {
    let mut state = vim_state();
    press(&mut state, "esc");
    let start = Instant::now();
    state.update_at(key("ctrl+c"), start);
    assert!(state.quit_hint());
    state.update_at(
        Event::Paste("hello".to_owned()),
        start + Duration::from_millis(500),
    );
    state.update_at(key("ctrl+c"), start + Duration::from_secs(1));
    assert_eq!(state.exit(), None);
    assert_eq!(state.draft(), "");
    assert_eq!(state.vim_mode(), Some(VimMode::Insert));
}

#[test]
fn r_with_a_chip_character_changes_nothing() {
    let mut state = normal("abc", 0);
    typed(&mut state, "r\u{F0000}");
    assert_eq!(state.draft(), "abc");
}
