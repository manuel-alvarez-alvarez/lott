//! View tests of the transcript viewer, its search and its copy actions, and
//! of the group rows in the viewer, on a backend in memory.

use std::path::PathBuf;
use std::time::SystemTime;

use insta::assert_snapshot;
use lott_core::model::{
    AnchorEntity, AnchorPosition, CompactionUpdate, ContentBlock, CursorAnchor, CursorUpdate,
    Field, MessageKind, Note, NoteKind, SessionEvent, SessionMessageUpdate, SessionUpdate,
    ToolCallId, ToolCallUpdate, ToolContent, ToolKind, ToolStatus,
};
use lott_core::settings::{Detail, Thoughts};
use lott_core::{AgentEvent, Event, Key, KeyCode, Settings, State};
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::style::Color;

use crate::rgb_theme;

fn session_event(event: SessionEvent) -> Event {
    Event::Agent(AgentEvent::Session(event))
}

fn update(update: SessionUpdate) -> Event {
    session_event(SessionEvent::Update {
        session: "s1".into(),
        time: Some(SystemTime::UNIX_EPOCH),
        update,
    })
}

fn state_with(columns: u16, rows: u16, edit: impl FnOnce(&mut Settings)) -> State {
    let mut settings = Settings::default();
    settings.transcript.detail = Detail::Compact;
    settings.ui.animations = false;
    edit(&mut settings);
    let mut state = State::new(settings, Vec::new());
    state.update(session_event(SessionEvent::Opened {
        id: "s1".into(),
        cwd: PathBuf::from("/work"),
        additional_directories: Vec::new(),
    }));
    state.update(Event::Resize { columns, rows });
    state
}

fn sized(columns: u16, rows: u16) -> State {
    state_with(columns, rows, |_| {})
}

fn chunk(kind: MessageKind, id: &str, text: &str) -> Event {
    update(SessionUpdate::MessageChunk {
        kind,
        id: Some(id.into()),
        block: ContentBlock::Text(text.into()),
    })
}

fn agent(state: &mut State, id: &str, text: &str) {
    state.update(chunk(MessageKind::Agent, id, text));
}

fn user(state: &mut State, id: &str, text: &str) {
    state.update(chunk(MessageKind::User, id, text));
}

fn thought(state: &mut State, id: &str, text: &str) {
    state.update(chunk(MessageKind::Thought, id, text));
}

fn tool(state: &mut State, id: &str, title: &str, kind: ToolKind, status: ToolStatus) {
    state.update(update(SessionUpdate::ToolCall(Box::new(ToolCallUpdate {
        id: ToolCallId::from(id),
        title: Field::Value(title.into()),
        kind: Field::Value(kind),
        status: Field::Value(status),
        ..ToolCallUpdate::default()
    }))));
}

/// A completed tool call with the text content `text` and then 5 more lines.
/// Compact detail shows only the last 5 lines, so `text` shows only in full detail.
fn tool_text(state: &mut State, id: &str, title: &str, text: &str) {
    let text = format!("{text}\nf1\nf2\nf3\nf4\nf5");
    state.update(update(SessionUpdate::ToolCall(Box::new(ToolCallUpdate {
        id: ToolCallId::from(id),
        title: Field::Value(title.into()),
        status: Field::Value(ToolStatus::Completed),
        content: Field::Value(vec![ToolContent::Content(ContentBlock::Text(text))]),
        ..ToolCallUpdate::default()
    }))));
}

fn press(state: &mut State, name: &str) {
    state.update(Event::Key(Key::parse(name).expect("valid key name")));
}

fn typed(state: &mut State, text: &str) {
    for c in text.chars() {
        let code = if c == ' ' {
            KeyCode::Space
        } else {
            KeyCode::Char(c)
        };
        state.update(Event::Key(Key::plain(code)));
    }
}

fn draw(state: &State, columns: u16, rows: u16) -> Terminal<TestBackend> {
    let mut terminal = Terminal::new(TestBackend::new(columns, rows)).unwrap();
    terminal
        .draw(|frame| lott_tui::view(state, frame))
        .expect("the screen draws");
    terminal
}

/// The rows of the screen, with no trailing space.
fn screen(state: &State, columns: u16, rows: u16) -> Vec<String> {
    let terminal = draw(state, columns, rows);
    let buffer = terminal.backend().buffer();
    (0..rows)
        .map(|y| {
            (0..columns)
                .map(|x| buffer[(x, y)].symbol())
                .collect::<String>()
                .trim_end()
                .to_owned()
        })
        .collect()
}

/// The status row of the viewer: the last row above the composer, which has
/// two rows above the footer rule and the footer.
fn status(state: &State, columns: u16, rows: u16) -> String {
    screen(state, columns, rows)[usize::from(rows) - 5].clone()
}

/// The title rule of the viewer: the first row of the screen.
fn title(state: &State, columns: u16, rows: u16) -> String {
    screen(state, columns, rows)[0].clone()
}

fn many_agent_messages(state: &mut State, count: usize) {
    for n in 1..=count {
        agent(state, &format!("m{n}"), &format!("item {n}"));
    }
}

// Scenario: transcript > Transcript viewer > Open the viewer
#[test]
fn the_viewer_opens_on_the_last_item_with_the_mark_and_its_status_row() {
    let mut state = sized(40, 12);
    many_agent_messages(&mut state, 57);
    press(&mut state, "f3");

    let rows = screen(&state, 40, 12);
    assert_eq!(rows[6], "▌◇  item 57", "{rows:#?}");
    assert!(rows[0].starts_with("── Transcript "), "{}", rows[0]);
    assert!(rows[0].ends_with(" item 57 of 57 ──"), "{}", rows[0]);
    assert!(
        rows[1..6].iter().all(|row| !row.starts_with('▌')),
        "only the rows of the cursor item have the mark"
    );
}

// Scenario: transcript > Transcript viewer > Viewer with no item
#[test]
fn the_viewer_of_an_empty_timeline_shows_no_items() {
    let mut state = sized(40, 12);
    press(&mut state, "f3");

    let rows = screen(&state, 40, 12);
    assert_eq!(rows[1], "No items");
}

// Scenario: transcript > Transcript viewer > Close the viewer
#[test]
fn q_closes_the_viewer_and_the_main_screen_has_the_place_from_before() {
    let mut state = sized(40, 12);
    many_agent_messages(&mut state, 20);
    press(&mut state, "pageup");
    let before = screen(&state, 40, 12);
    press(&mut state, "f3");
    press(&mut state, "g");
    press(&mut state, "q");

    assert_eq!(screen(&state, 40, 12), before);
}

// Scenario: transcript > Viewer keeps its position > Items arrive while the viewer is open
#[test]
fn new_items_do_not_move_the_cursor_or_the_rows_of_the_viewer() {
    let mut state = sized(40, 12);
    many_agent_messages(&mut state, 57);
    press(&mut state, "f3");
    press(&mut state, "g");
    for _ in 0..11 {
        press(&mut state, "j");
    }
    let before = screen(&state, 40, 12);
    assert!(title(&state, 40, 12).ends_with(" item 12 of 57 ──"));

    for n in 58..=60 {
        agent(&mut state, &format!("m{n}"), &format!("item {n}"));
    }

    let after = screen(&state, 40, 12);
    assert_eq!(after[1..7], before[1..7]);
    assert!(title(&state, 40, 12).ends_with(" item 12 of 60 ──"));
}

// Scenario: transcript > Movement in the viewer > Up at the first item
#[test]
fn k_at_the_first_item_keeps_the_cursor() {
    let mut state = sized(40, 12);
    many_agent_messages(&mut state, 5);
    press(&mut state, "f3");
    press(&mut state, "g");
    press(&mut state, "k");

    assert!(title(&state, 40, 12).ends_with(" item 1 of 5 ──"));
}

// Scenario: transcript > Movement in the viewer > Half a page down
#[test]
fn ctrl_d_scrolls_half_the_viewer_height_and_the_cursor_has_a_row_in_view() {
    // 26 rows: the viewer has 20 rows of items and its status row.
    let mut state = sized(40, 26);
    many_agent_messages(&mut state, 60);
    press(&mut state, "f3");
    press(&mut state, "g");
    let before = screen(&state, 40, 26);
    assert_eq!(before[1], "▌◇  item 1");

    press(&mut state, "ctrl+d");

    let after = screen(&state, 40, 26);
    // The item rows are every second row: item n is at row 2 * (n - 1).
    assert_eq!(after[1], "▌◇  item 6");
    let cursor_rows: Vec<&String> = after[1..20].iter().filter(|r| r.starts_with('▌')).collect();
    assert_eq!(cursor_rows.len(), 1, "the cursor item has a row in view");
}

// Scenario: transcript > Jumps in the viewer > Next tool call
#[test]
fn the_next_tool_key_moves_to_the_tool_call_below() {
    let mut state = sized(40, 20);
    user(&mut state, "u1", "fix it");
    agent(&mut state, "a1", "one");
    agent(&mut state, "a2", "two");
    tool(
        &mut state,
        "t1",
        "Run check",
        ToolKind::Execute,
        ToolStatus::Completed,
    );
    press(&mut state, "f3");
    press(&mut state, "g");
    press(&mut state, "]");

    assert!(title(&state, 40, 20).ends_with(" item 4 of 4 ──"));
    let rows = screen(&state, 40, 20);
    assert!(rows.iter().any(|row| row.starts_with("▌▷  Run check")));
}

// Scenario: transcript > Jumps in the viewer > No earlier prompt
#[test]
fn the_previous_prompt_key_at_the_first_user_message_keeps_the_cursor() {
    let mut state = sized(40, 20);
    user(&mut state, "u1", "fix it");
    agent(&mut state, "a1", "done");
    press(&mut state, "f3");
    press(&mut state, "g");
    press(&mut state, "{");

    assert!(title(&state, 40, 20).ends_with(" item 1 of 2 ──"));
}

// Scenario: transcript > Open and fold in the viewer > Open one thought
#[test]
fn enter_opens_only_the_thought_of_the_cursor() {
    let mut state = state_with(40, 20, |settings| {
        settings.transcript.thoughts = Thoughts::Folded;
    });
    thought(&mut state, "k1", "first one\nsecond one");
    thought(&mut state, "k2", "other one\nmore of it");
    press(&mut state, "f3");
    press(&mut state, "g");
    press(&mut state, "enter");

    let rows = screen(&state, 40, 20).join("\n");
    assert!(
        rows.contains("second one"),
        "the thought shows its full text"
    );
    assert!(
        !rows.contains("more of it"),
        "each other thought shows one row"
    );
}

// Scenario: transcript > Open and fold in the viewer > Open all and fold all
#[test]
fn the_all_key_opens_each_item_and_then_folds_each_item() {
    let mut state = state_with(40, 20, |settings| {
        settings.transcript.detail = Detail::Compact
    });
    tool_text(&mut state, "t1", "One", "out one\nout two");
    tool_text(&mut state, "t2", "Two", "out three\nout four");
    press(&mut state, "f3");

    press(&mut state, "a");
    let open = screen(&state, 40, 20).join("\n");
    assert!(open.contains("out two") && open.contains("out four"));

    press(&mut state, "a");
    let folded = screen(&state, 40, 20).join("\n");
    assert!(!folded.contains("out two") && !folded.contains("out four"));
}

/// A compact state with two tool calls, and the tool call `t2` opened in the
/// viewer. The viewer is closed again.
fn one_tool_call_opened_in_the_viewer() -> State {
    let mut state = state_with(40, 20, |settings| {
        settings.transcript.detail = Detail::Compact
    });
    tool_text(&mut state, "t1", "One", "out one\nout two");
    tool_text(&mut state, "t2", "Two", "out three\nout four");
    let before = screen(&state, 40, 20).join("\n");
    assert!(!before.contains("out two") && !before.contains("out four"));
    press(&mut state, "f3");
    // The cursor is on the tool row of `t2`. `Enter` opens it.
    press(&mut state, "enter");
    press(&mut state, "q");
    state
}

// Scenario: transcript > Items that the user opened or folded > Opened item stays open
#[test]
fn an_item_opened_in_the_viewer_stays_open_in_the_transcript() {
    let state = one_tool_call_opened_in_the_viewer();
    let rows = screen(&state, 40, 20).join("\n");
    assert!(
        rows.contains("out four"),
        "the opened tool call is full: {rows}"
    );
    assert!(
        !rows.contains("out two"),
        "the other tool call is compact: {rows}"
    );
}

// Scenario: transcript > Items that the user opened or folded > Detail toggle clears the state
#[test]
fn the_detail_toggle_clears_the_opened_state() {
    let mut state = one_tool_call_opened_in_the_viewer();
    // Compact, full, quiet and compact again.
    for _ in 0..3 {
        press(&mut state, "ctrl+o");
    }
    assert_eq!(state.visible().unwrap().detail(), Detail::Compact);
    let rows = screen(&state, 40, 20);
    // A compact tool row: the kind icon in column 1, and its last output
    // lines under a cut row.
    assert!(
        rows.iter().any(|row| row.starts_with(" •  Two")),
        "the tool row of Two: {rows:?}"
    );
    assert!(
        rows.iter().any(|row| row.trim() == "… +2 lines"),
        "{rows:?}"
    );
    let rows = rows.join("\n");
    assert!(
        !rows.contains("out four") && !rows.contains("out two"),
        "each tool call is compact: {rows}"
    );
}

// Scenario: transcript > Viewer actions with no target > Stop on a message
#[test]
fn x_on_a_message_shows_nothing_to_stop_and_sends_nothing() {
    let mut state = sized(40, 12);
    agent(&mut state, "a1", "hello");
    press(&mut state, "f3");
    state.take_commands();
    press(&mut state, "x");

    assert_eq!(state.footer_message(), Some("Nothing to stop here"));
    assert!(state.take_commands().is_empty());
}

// Scenario: transcript > Search input > Run a search
#[test]
fn slash_opens_the_input_and_enter_runs_the_search() {
    let mut state = sized(40, 12);
    agent(&mut state, "a1", "the port is open");
    press(&mut state, "f3");
    press(&mut state, "/");
    assert_eq!(status(&state, 40, 12), "/");
    typed(&mut state, "port");
    press(&mut state, "enter");

    assert!(status(&state, 40, 12).ends_with("/port 1/1"));
}

// Scenario: transcript > Search input > Leave the input
#[test]
fn esc_closes_the_input_and_keeps_the_search_from_before() {
    let mut state = sized(40, 12);
    agent(&mut state, "a1", "the port is open");
    press(&mut state, "f3");
    press(&mut state, "/");
    typed(&mut state, "port");
    press(&mut state, "enter");
    press(&mut state, "/");
    typed(&mut state, "xyz");
    press(&mut state, "esc");

    assert!(status(&state, 40, 12).contains("/port"));
    assert!(!status(&state, 40, 12).contains("xyz"));
}

fn searched(state: &mut State, text: &str) {
    press(state, "f3");
    press(state, "/");
    typed(state, text);
    press(state, "enter");
}

// Scenario: transcript > Search matches > Lower case text
#[test]
fn a_lower_case_search_ignores_the_case() {
    let mut state = sized(60, 12);
    agent(&mut state, "a1", "Port and port");
    searched(&mut state, "port");

    assert!(status(&state, 60, 12).ends_with("/port 1/2"));
}

// Scenario: transcript > Search matches > Text with an upper case letter
#[test]
fn a_search_with_an_upper_case_letter_counts_the_case() {
    let mut state = sized(60, 12);
    agent(&mut state, "a1", "Port and port");
    searched(&mut state, "Port");

    assert!(status(&state, 60, 12).ends_with("/Port 1/1"));
}

// Scenario: transcript > Search matches > Match in folded detail
#[test]
fn the_search_reads_the_output_that_compact_detail_folds() {
    let mut state = state_with(60, 12, |settings| {
        settings.transcript.detail = Detail::Compact
    });
    tool_text(&mut state, "t1", "Run it", "bind: port in use");
    searched(&mut state, "bind:");

    assert!(status(&state, 60, 12).ends_with("/bind: 1/1"));
}

// Scenario: transcript > Current match > Count in the status row
// Scenario: transcript > Next and previous match > Wrap at the end
// Scenario: transcript > Next and previous match > Wrap at the start
#[test]
fn the_status_row_counts_the_matches_and_n_wraps_at_both_ends() {
    let mut state = sized(60, 12);
    for n in 1..=17 {
        agent(&mut state, &format!("m{n}"), &format!("port {n}"));
    }
    searched(&mut state, "port");
    // The cursor is on the last item, so the first match at or after it is the 17th.
    assert!(status(&state, 60, 12).ends_with("/port 17/17"));

    press(&mut state, "n");
    assert!(status(&state, 60, 12).ends_with("/port 1/17"));
    press(&mut state, "N");
    assert!(status(&state, 60, 12).ends_with("/port 17/17"));
    press(&mut state, "N");
    press(&mut state, "N");
    assert!(status(&state, 60, 12).ends_with("/port 15/17"));
}

// Scenario: transcript > Current match > Count in the status row
#[test]
fn the_current_match_of_a_new_search_is_the_first_at_or_after_the_cursor() {
    let mut state = sized(60, 12);
    for n in 1..=17 {
        agent(&mut state, &format!("m{n}"), &format!("port {n}"));
    }
    press(&mut state, "f3");
    press(&mut state, "g");
    press(&mut state, "j");
    press(&mut state, "j");
    press(&mut state, "/");
    typed(&mut state, "port");
    press(&mut state, "enter");

    assert!(status(&state, 60, 12).ends_with("/port 3/17"));
}

// Scenario: transcript > Current match > Match opens a folded item
#[test]
fn the_current_match_opens_a_folded_tool_call_and_has_the_current_background() {
    let mut state = state_with(60, 12, |settings| {
        settings.transcript.detail = Detail::Compact;
        settings.ui.theme = Some("dark".into());
        settings.ui.colors = lott_core::settings::Colors::TrueColor;
    });
    tool_text(&mut state, "t1", "Run it", "bind: port and port");
    searched(&mut state, "port");

    let terminal = draw(&state, 60, 12);
    let buffer = terminal.backend().buffer();
    let rows = screen(&state, 60, 12);
    let y = rows
        .iter()
        .position(|row| row.contains("bind: port and port"))
        .expect("the tool call shows open");
    let first = rows[y][..rows[y].find("port").unwrap()].chars().count();
    let second = rows[y][..rows[y].rfind("port").unwrap()].chars().count();
    let y = u16::try_from(y).unwrap();
    assert_eq!(
        buffer[(u16::try_from(first).unwrap(), y)].bg,
        Color::Rgb(120, 80, 0),
        "the current match"
    );
    assert_eq!(
        buffer[(u16::try_from(second).unwrap(), y)].bg,
        Color::Rgb(84, 76, 0),
        "a match that is not the current one"
    );
}

// Scenario: transcript > Search with no match > No match
#[test]
fn a_search_with_no_match_says_so_and_keeps_the_cursor() {
    let mut state = sized(60, 12);
    agent(&mut state, "a1", "one");
    agent(&mut state, "a2", "two");
    press(&mut state, "f3");
    press(&mut state, "g");
    let before = screen(&state, 60, 12);
    press(&mut state, "/");
    typed(&mut state, "zzzz");
    press(&mut state, "enter");

    assert!(status(&state, 60, 12).ends_with("/zzzz No match"));
    assert_eq!(screen(&state, 60, 12)[..6], before[..6]);
}

// Scenario: transcript > Find action > Find with text
#[test]
fn find_with_text_opens_the_viewer_with_the_search_and_sends_no_prompt() {
    let mut state = sized(60, 12);
    agent(&mut state, "a1", "the port race");
    state.take_commands();
    typed(&mut state, "/find port race");
    press(&mut state, "enter");

    assert!(status(&state, 60, 12).ends_with("/port race 1/1"));
    assert!(state.take_commands().is_empty());
}

// Scenario: transcript > Find action > Find with no text
#[test]
fn find_with_no_text_opens_the_viewer_with_an_empty_search_input() {
    let mut state = sized(60, 12);
    agent(&mut state, "a1", "text");
    typed(&mut state, "/find");
    press(&mut state, "enter");

    assert_eq!(status(&state, 60, 12), "/");
}

// Scenario: transcript > Copy an item > Copy an agent message
#[test]
fn y_copies_the_source_of_an_agent_message() {
    let mut state = sized(40, 12);
    agent(&mut state, "a1", "**Done**\nok");
    press(&mut state, "f3");
    press(&mut state, "y");

    let copy = state.take_copy().expect("a copy");
    assert_eq!(copy.text, "**Done**\nok");
    assert!(copy.label.starts_with("Copied 2 lines"));
}

// Scenario: transcript > Copy an item > Copy a user message
#[test]
fn y_copies_a_user_message_with_no_prompt_mark() {
    let mut state = sized(40, 12);
    user(&mut state, "u1", "fix it");
    press(&mut state, "f3");
    press(&mut state, "y");

    let copy = state.take_copy().expect("a copy");
    assert_eq!(copy.text, "fix it");
    assert!(copy.label.starts_with("Copied 1 line"));
    assert!(!copy.label.starts_with("Copied 1 lines"));
}

// Scenario: transcript > Copy a code block > One code block
#[test]
fn c_copies_the_one_code_block_with_no_fence() {
    let mut state = sized(40, 12);
    agent(&mut state, "a1", "Run:\n```sh\na\nb\n```");
    press(&mut state, "f3");
    press(&mut state, "c");

    let copy = state.take_copy().expect("a copy");
    assert_eq!(copy.text, "a\nb");
    assert!(copy.label.starts_with("Copied 2 lines"));
}

// Scenario: transcript > Copy a code block > Two code blocks
#[test]
fn c_with_two_code_blocks_opens_a_list_of_labels_and_first_lines() {
    let mut state = sized(40, 14);
    agent(
        &mut state,
        "a1",
        "```rust\nfn main() {\n}\n```\n```sh\ncargo run\n```",
    );
    press(&mut state, "f3");
    press(&mut state, "c");

    let rows = screen(&state, 40, 14);
    assert!(rows.iter().any(|row| row.ends_with("rust  fn main() {")));
    assert!(rows.iter().any(|row| row.ends_with("sh  cargo run")));
    press(&mut state, "down");
    press(&mut state, "enter");
    assert_eq!(state.take_copy().expect("a copy").text, "cargo run");
}

// Scenario: transcript > Copy a code block > No code block
#[test]
fn c_on_a_note_shows_no_code_block_here() {
    let mut state = sized(40, 12);
    state.update(update(SessionUpdate::Note(Note {
        kind: NoteKind::Information,
        text: "a plain note".into(),
    })));
    press(&mut state, "f3");
    assert!(screen(&state, 40, 12)[1].starts_with("▌·  a plain note"));
    press(&mut state, "c");

    assert_eq!(state.footer_message(), Some("No code block here"));
}

// Scenario: tool-calls > Tool rows in the viewer > Open an Explored row
#[test]
fn open_an_explored_row() {
    let mut state = sized(40, 12);
    tool(
        &mut state,
        "a",
        "Read a",
        ToolKind::Read,
        ToolStatus::Completed,
    );
    tool(
        &mut state,
        "b",
        "Read b",
        ToolKind::Read,
        ToolStatus::Completed,
    );
    press(&mut state, "f3");
    let terminal = draw(&state, 40, 12);
    assert_snapshot!(terminal.backend(), @r#"
    "── Transcript ─────────── item 1 of 1 ──"
    "▌⌕  Explored 2 files                  ✓ "
    "                                        "
    "                                        "
    "                                        "
    "                                        "
    "                                        "
    " Enter open  [ ] tool  a all  Esc close "
    "────────────────────────────────────────"
    " »                                    ⏎ "
    "────────────────────────────────────────"
    "                                        "
    "#);

    press(&mut state, "enter");
    let terminal = draw(&state, 40, 12);
    assert_snapshot!(terminal.backend(), @r#"
        "── Transcript ─────────── item 1 of 3 ──"
        "▌▾  Explored 2 files                  ✓ "
        "▌   ≡ Read a                          ✓ "
        "▌   ≡ Read b                          ✓ "
        "                                        "
        "                                        "
        "                                        "
        " Enter fold  [ ] tool  a all  Esc close "
        "────────────────────────────────────────"
        " »                                    ⏎ "
        "────────────────────────────────────────"
        "                                        "
    "#);
}

// Requirement: transcript > Search matches (the search reads a line before its wrap)
#[test]
fn a_match_that_crosses_a_wrapped_row_is_highlighted_in_both_rows() {
    let mut state = state_with(40, 12, |settings| {
        settings.ui.theme = Some("dark".into());
        settings.ui.colors = lott_core::settings::Colors::TrueColor;
    });
    agent(
        &mut state,
        "a1",
        "alpha beta gamma delta epsilon port race gamma",
    );
    searched(&mut state, "port race");

    let rows = screen(&state, 40, 12);
    assert_eq!(rows[1], "▌◇  alpha beta gamma delta epsilon port");
    assert_eq!(rows[2], "▌   race gamma");
    let terminal = draw(&state, 40, 12);
    let buffer = terminal.backend().buffer();
    let current = Color::Rgb(120, 80, 0);
    // The text of a row starts in column 4, after the gutter.
    for x in 35..=38 {
        assert_eq!(buffer[(x, 1)].bg, current, "port, column {x}");
    }
    for x in 4..=7 {
        assert_eq!(buffer[(x, 2)].bg, current, "race, column {x}");
    }
    assert_ne!(buffer[(9, 2)].bg, current, "gamma has no highlight");
}

// Scenario: transcript > Copy a code block > One code block
#[test]
fn c_copies_an_indented_code_block() {
    let mut state = sized(40, 12);
    agent(&mut state, "a1", "Run:\n\n    a\n    b\n\ndone");
    press(&mut state, "f3");
    press(&mut state, "c");

    let copy = state.take_copy().expect("a copy");
    assert_eq!(copy.text, "a\nb");
    assert!(copy.label.starts_with("Copied 2 lines"));
}

// Requirement: tool-calls > Tool rows in the viewer: the child rows of an opened Explored row are items.
#[test]
fn the_selected_explored_row_marks_each_of_its_rows_with_the_bar_in_the_role_accent() {
    let mut state = state_with(60, 12, |settings| {
        settings.ui.theme = Some(rgb_theme::NAME.into());
        settings.ui.colors = lott_core::settings::Colors::TrueColor;
    });
    state.set_theme_files(vec![rgb_theme::file()]);
    tool(
        &mut state,
        "a",
        "Read a",
        ToolKind::Read,
        ToolStatus::Completed,
    );
    tool(
        &mut state,
        "b",
        "Read b",
        ToolKind::Read,
        ToolStatus::Completed,
    );
    press(&mut state, "f3");
    press(&mut state, "enter");
    let terminal = draw(&state, 60, 12);
    let buffer = terminal.backend().buffer();
    for y in 1..4 {
        assert_eq!(buffer[(0, y)].symbol(), "▌", "row {y}");
        assert_eq!(
            buffer[(0, y)].fg,
            Color::Rgb(0x3f, 0xd6, 0xa0),
            "accent, row {y}"
        );
    }
    // The cursor moves to the first child row: the Explored row has no bar.
    press(&mut state, "down");
    let terminal = draw(&state, 60, 12);
    let buffer = terminal.backend().buffer();
    assert_eq!(buffer[(0, 1)].symbol(), " ");
    assert_eq!(buffer[(0, 2)].symbol(), "▌");
    assert_eq!(buffer[(0, 3)].symbol(), " ");
}

fn run_in_viewer() -> State {
    let mut state = state_with(80, 20, |settings| {
        settings.transcript.detail = Detail::Compact
    });
    tool_text(&mut state, "t1", "One", "out one\nout two");
    tool_text(&mut state, "t2", "Two", "out three\nout four");
    press(&mut state, "f3");
    state
}

// Scenario: transcript > Hints of the viewer > Hint of a folded item
#[test]
fn the_status_row_of_the_viewer_offers_open_on_a_folded_tool_row() {
    let state = run_in_viewer();
    let row = status(&state, 80, 20);
    assert!(row.starts_with(" Enter open"), "{row}");
}

// Scenario: transcript > Hints of the viewer > Hints of the viewer
#[test]
fn the_status_row_of_the_viewer_shows_its_hints_on_an_opened_tool_row() {
    let mut state = run_in_viewer();
    press(&mut state, "enter");
    let row = status(&state, 80, 20);
    assert!(
        row.starts_with(" Enter fold  [ ] tool  a all  Esc close"),
        "{row}"
    );
}

// Scenario: transcript > Hints of the viewer > Hints of the viewer
#[test]
fn an_open_thought_that_cannot_fold_has_no_toggle_hint() {
    let mut state = state_with(80, 20, |settings| {
        settings.transcript.thoughts = Thoughts::Shown;
    });
    thought(&mut state, "k1", "first one\nsecond one");
    press(&mut state, "f3");
    let row = status(&state, 80, 20);
    assert!(row.starts_with(" [ ] tool  a all  Esc close"), "{row}");
}

/// A run of four tool calls with two bodies, at the times of the sketch of the
/// change `refine-transcript-look`.
fn sketch_run(state: &mut State) {
    use std::time::{Duration, Instant};
    let base = Instant::now();
    let at = |ms: u64| base + Duration::from_millis(ms);
    let call = |id: &str, title: &str, kind, status, content: Field<Vec<ToolContent>>| {
        update(SessionUpdate::ToolCall(Box::new(ToolCallUpdate {
            id: ToolCallId::from(id),
            title: Field::Value(title.into()),
            kind: Field::Value(kind),
            status: Field::Value(status),
            content,
            ..ToolCallUpdate::default()
        })))
    };
    let start = ToolStatus::InProgress;
    let done = ToolStatus::Completed;
    let none = || Field::Keep;
    state.update_at(
        call("1", "Read src/lib.rs", ToolKind::Read, start, none()),
        at(0),
    );
    state.update_at(
        call("1", "Read src/lib.rs", ToolKind::Read, done, none()),
        at(100),
    );
    state.update_at(
        call("2", "Read src/main.rs", ToolKind::Read, start, none()),
        at(100),
    );
    state.update_at(
        call("2", "Read src/main.rs", ToolKind::Read, done, none()),
        at(200),
    );
    let edit = Field::Value(vec![ToolContent::Diff(lott_core::model::Diff {
        path: "/work/src/main.rs".into(),
        old_text: Some("let a = 1;\nlet b = 2;".into()),
        new_text: "let a = 1;\nlet b = 3;".into(),
    })]);
    state.update_at(
        call("3", "Edit src/main.rs", ToolKind::Edit, start, edit),
        at(200),
    );
    state.update_at(
        call("3", "Edit src/main.rs", ToolKind::Edit, done, none()),
        at(2100),
    );
    state.update_at(
        call(
            "4",
            "Run cargo test",
            ToolKind::Execute,
            start,
            Field::Value(vec![ToolContent::Terminal("term1".into())]),
        ),
        at(2100),
    );
    state.update_at(
        update(SessionUpdate::Terminal(lott_core::model::TerminalUpdate {
            id: "term1".into(),
            command: Field::Value("cargo test".into()),
            output: Field::Value(b"test parser::column ... FAILED\n".to_vec()),
            exit: Field::Value(lott_core::model::TerminalExit {
                code: Some(1),
                signal: None,
            }),
            ..lott_core::model::TerminalUpdate::default()
        })),
        at(2100),
    );
    state.update_at(
        call(
            "4",
            "Run cargo test",
            ToolKind::Execute,
            ToolStatus::Failed,
            none(),
        ),
        at(6100),
    );
}

// Requirement: tool-calls > Opened Explored row: one child row for each tool call, with no body.
#[test]
fn the_child_rows_of_an_opened_explored_row_touch() {
    let mut state = state_with(52, 12, |s| {
        s.ui.icons = lott_core::settings::Icons::Unicode;
        s.transcript.detail = Detail::Full;
    });
    for id in ["a", "b", "c"] {
        tool(
            &mut state,
            id,
            &format!("Read {id}"),
            ToolKind::Read,
            ToolStatus::Completed,
        );
    }
    press(&mut state, "f3");
    let rows = screen(&state, 52, 12);
    assert_eq!(
        rows[1..5],
        [
            " ▾  Explored 3 files                              ✓",
            "    ≡ Read a                                      ✓",
            "    ≡ Read b                                      ✓",
            "▌   ≡ Read c                                      ✓",
        ]
    );
}

// Scenario: tool-calls > Opened Explored row > Child row at the smallest screen
#[test]
fn child_row_at_the_smallest_screen() {
    use std::time::{Duration, Instant};
    let mut state = state_with(40, 10, |s| {
        s.ui.icons = lott_core::settings::Icons::Unicode;
        s.transcript.detail = Detail::Full;
    });
    let base = Instant::now();
    for (status, at) in [(ToolStatus::InProgress, 0), (ToolStatus::Completed, 1200)] {
        state.update_at(
            update(SessionUpdate::ToolCall(Box::new(ToolCallUpdate {
                id: ToolCallId::from("a"),
                title: Field::Value("Read src/lib.rs".into()),
                kind: Field::Value(ToolKind::Read),
                status: Field::Value(status),
                ..ToolCallUpdate::default()
            }))),
            base + Duration::from_millis(at),
        );
    }
    press(&mut state, "f3");
    let row: Vec<char> = screen(&state, 40, 10)[2].chars().collect();
    assert_eq!(row[4], '≡');
    assert_eq!(row[6..21].iter().collect::<String>(), "Read src/lib.rs");
    assert_eq!(row[33..39].iter().collect::<String>(), "✓ 1.2s");
    assert_eq!(row.get(39), None, "column 39 is empty");
}

// Requirement: tool-calls > Tool rows in the viewer: each tool row is one item, with its body.
#[test]
fn the_bar_marks_each_row_of_a_selected_tool_row_with_its_body() {
    let mut state = state_with(52, 24, |s| {
        s.ui.icons = lott_core::settings::Icons::Unicode;
        s.transcript.detail = Detail::Full;
    });
    sketch_run(&mut state);
    press(&mut state, "f3");
    let rows = screen(&state, 52, 24);
    let first = rows
        .iter()
        .position(|row| row.contains("Run cargo test"))
        .expect("the tool row");
    let last = rows
        .iter()
        .position(|row| row.contains("exit 1"))
        .expect("the last body row");
    for row in &rows[..first] {
        assert!(!row.starts_with('▌'), "{row:?}");
    }
    for row in &rows[first..=last] {
        assert!(row.starts_with('▌'), "{row:?}");
    }
}

// Scenario: tool-calls > Opened Explored row > Explored row opened with Enter
#[test]
fn explored_row_opened_with_enter() {
    let mut state = state_with(60, 12, |s| s.ui.icons = lott_core::settings::Icons::Unicode);
    tool(
        &mut state,
        "a",
        "Read src/parser.rs",
        ToolKind::Read,
        ToolStatus::Completed,
    );
    tool(
        &mut state,
        "b",
        "Search for parse",
        ToolKind::Search,
        ToolStatus::Completed,
    );
    press(&mut state, "f3");
    press(&mut state, "enter");
    let rows = screen(&state, 60, 12);
    assert_eq!(rows[1].chars().nth(1), Some('▾'));
    let from_column_4 = |row: &str| row.chars().skip(4).collect::<String>();
    assert!(
        from_column_4(&rows[2]).starts_with("≡ Read src/parser.rs"),
        "{rows:?}"
    );
    assert!(
        from_column_4(&rows[3]).starts_with("⌕ Search for parse"),
        "{rows:?}"
    );
}

// Scenario: tool-calls > Tool rows in the viewer > Count of the items
#[test]
fn count_of_the_items() {
    let mut state = sized(60, 20);
    user(&mut state, "u1", "fix it");
    agent(&mut state, "a1", "looking");
    tool(
        &mut state,
        "r1",
        "Read a",
        ToolKind::Read,
        ToolStatus::Completed,
    );
    tool(
        &mut state,
        "r2",
        "Read b",
        ToolKind::Read,
        ToolStatus::Completed,
    );
    tool(
        &mut state,
        "e1",
        "Edit a",
        ToolKind::Edit,
        ToolStatus::Completed,
    );
    agent(&mut state, "a2", "done");
    press(&mut state, "f3");
    press(&mut state, "up");
    assert!(
        title(&state, 60, 20).ends_with(" item 4 of 5 ──"),
        "{}",
        status(&state, 60, 20)
    );
}

fn think_call(state: &mut State) {
    state.update(update(SessionUpdate::ToolCall(Box::new(ToolCallUpdate {
        id: ToolCallId::from("k"),
        title: Field::Value("Plan the steps".into()),
        kind: Field::Value(ToolKind::Think),
        status: Field::Value(ToolStatus::Completed),
        ..ToolCallUpdate::default()
    }))));
}

// Scenario: tool-calls > Kinds > Think tool call with hidden thoughts
#[test]
fn the_search_does_not_read_a_hidden_think_call() {
    let mut state = state_with(60, 12, |s| s.transcript.thoughts = Thoughts::Hidden);
    agent(&mut state, "a1", "hello");
    think_call(&mut state);
    searched(&mut state, "steps");
    assert!(
        status(&state, 60, 12).ends_with("No match"),
        "{}",
        status(&state, 60, 12)
    );
}

// Requirement: tool-calls > Think tool call: a think call follows the thoughts mode.
// Scenario: transcript > Hints of the viewer > Hints of the viewer
#[test]
fn a_shown_think_call_has_no_toggle_hint() {
    let mut state = state_with(80, 20, |s| s.transcript.thoughts = Thoughts::Shown);
    think_call(&mut state);
    press(&mut state, "f3");
    let row = status(&state, 80, 20);
    assert!(row.starts_with(" [ ] tool  a all  Esc close"), "{row}");
}

// ---- The media of an item ----

fn image_block(mime_type: &str, bytes: usize, kept: bool) -> ContentBlock {
    ContentBlock::Image {
        mime_type: mime_type.into(),
        size: bytes as u64,
        data: kept.then(|| vec![7u8; bytes].into()),
    }
}

/// A viewer with the agent message `m1` of the blocks `blocks`, and the cursor on it.
fn viewer_on(blocks: Vec<ContentBlock>) -> State {
    let mut state = sized(80, 14);
    for block in blocks {
        state.update(update(SessionUpdate::MessageChunk {
            kind: MessageKind::Agent,
            id: Some("m1".into()),
            block,
        }));
    }
    press(&mut state, "f3");
    state
}

// Scenario: transcript > Open a media item > Media table
#[test]
fn each_type_of_the_table_opens_with_the_extension_of_its_row() {
    for (mime, extension) in [
        ("image/png", "png"),
        ("image/jpeg", "jpg"),
        ("image/gif", "gif"),
        ("image/webp", "webp"),
        ("audio/wav", "wav"),
        ("audio/mpeg", "mp3"),
        ("audio/ogg", "ogg"),
    ] {
        let block = if mime.starts_with("audio") {
            ContentBlock::Audio {
                mime_type: mime.into(),
                size: 4,
                data: Some(vec![1u8, 2, 3, 4].into()),
            }
        } else {
            image_block(mime, 4, true)
        };
        let mut state = viewer_on(vec![block]);

        press(&mut state, "shift+o");

        let request = state.take_media_request().expect(mime);
        assert_eq!(request.extension, extension, "{mime}");
        assert_eq!(request.data.len(), 4);
    }
}

// Scenario: transcript > Open a media item > Open an image
#[test]
fn an_image_goes_to_the_host_with_its_bytes() {
    let mut state = viewer_on(vec![image_block("image/png", 2048, true)]);

    press(&mut state, "shift+o");

    let request = state.take_media_request().expect("a request");
    assert_eq!(request.extension, "png");
    assert_eq!(&*request.data, vec![7u8; 2048].as_slice());
    assert_eq!(state.take_media_request(), None);
}

// Scenario: transcript > Open a media item > Two media blocks
#[test]
fn two_media_blocks_open_a_sheet_and_enter_opens_the_selected_one() {
    let mut state = viewer_on(vec![
        image_block("image/png", 2048, true),
        image_block("image/png", 2048, true),
    ]);

    press(&mut state, "shift+o");

    let rows = screen(&state, 80, 14);
    let title = rows
        .iter()
        .position(|row| row.starts_with("── Media "))
        .unwrap_or_else(|| panic!("no title rule: {rows:#?}"));
    assert!(rows[title].ends_with(" 2 ──"), "{}", rows[title]);
    // The bar is in column 0, the icon in column 1 and the text from column 4.
    assert_eq!(rows[title + 1], "▌▣  Image · image/png · 2.0 KiB");
    assert_eq!(rows[title + 2], " ▣  Image · image/png · 2.0 KiB");
    assert_eq!(state.take_media_request(), None);

    press(&mut state, "down");
    press(&mut state, "enter");
    assert!(state.take_media_request().is_some());
}

// Scenario: transcript > Open a media item > Data that lott dropped
#[test]
fn an_image_with_no_data_says_that_the_data_is_gone() {
    let mut state = viewer_on(vec![image_block("image/png", 2048, false)]);

    press(&mut state, "shift+o");

    assert_eq!(
        state.footer_message(),
        Some("The data of this item is gone")
    );
    assert_eq!(state.take_media_request(), None);
}

// Scenario: transcript > Open a media item > Type with no extension
#[test]
fn a_type_that_the_table_does_not_have_does_not_open() {
    let mut state = viewer_on(vec![image_block("image/x-icon", 16, true)]);

    press(&mut state, "shift+o");

    assert_eq!(state.footer_message(), Some("lott cannot open this type"));
    assert_eq!(state.take_media_request(), None);
}

// Scenario: transcript > Open a media item > Opener that fails
#[test]
fn an_opener_that_fails_tells_the_user() {
    let mut state = viewer_on(vec![image_block("image/png", 16, true)]);
    press(&mut state, "shift+o");
    assert!(state.take_media_request().is_some());

    state.update(Event::MediaOpen(lott_core::OpenOutcome::Failed));

    assert_eq!(
        state.footer_message(),
        Some("The system viewer did not open the file")
    );
}

// Scenario: transcript > Viewer actions with no target > Open media on a message with no media
#[test]
fn open_media_on_a_message_with_only_text_shows_no_media_here() {
    let mut state = sized(80, 14);
    agent(&mut state, "m1", "only text");
    press(&mut state, "f3");

    press(&mut state, "shift+o");

    assert_eq!(state.footer_message(), Some("No media here"));
    assert_eq!(state.take_media_request(), None);
}

// Scenario: transcript > Look of a user message > Selected user message in the viewer
#[test]
fn a_selected_user_message_has_the_bar_and_the_plane_to_the_last_column() {
    let mut state = sized(80, 12);
    user(&mut state, "u1", "hi");
    press(&mut state, "f3");

    let terminal = draw(&state, 80, 12);
    let buffer = terminal.backend().buffer();
    let row = (0..12)
        .find(|&y| buffer[(4, y)].symbol() == "h" && buffer[(5, y)].symbol() == "i")
        .expect("the row of the message");
    assert_eq!(buffer[(0, row)].symbol(), "▌");
    for x in 1..=79 {
        assert_eq!(buffer[(x, row)].bg, Color::DarkGray, "column {x}");
    }
}

// Requirement: app-shell > Gutter and text column: a sheet row keeps the last column empty.
#[test]
fn a_long_row_of_the_media_sheet_keeps_the_last_column_empty() {
    let long = format!("image/{}", "x".repeat(100));
    let mut state = viewer_on(vec![
        image_block(&long, 16, true),
        image_block("image/png", 16, true),
    ]);

    press(&mut state, "shift+o");

    let terminal = draw(&state, 80, 14);
    let buffer = terminal.backend().buffer();
    let y = (0..14)
        .find(|&y| buffer[(0, y)].symbol() == "▌" && buffer[(4, y)].symbol() == "I")
        .expect("the selected row of the sheet");
    assert_eq!(buffer[(1, y)].symbol(), "▣");
    assert_eq!(buffer[(78, y)].symbol(), "…");
    assert_eq!(buffer[(79, y)].symbol(), " ");
}

// Scenario: transcript > Transcript viewer > Gutter of the viewer
#[test]
fn gutter_of_the_viewer() {
    let mut state = sized(80, 12);
    agent(&mut state, "a1", "hello there");
    press(&mut state, "f3");

    let rows = screen(&state, 80, 12);
    let row: Vec<char> = rows
        .iter()
        .find(|row| row.contains("hello there"))
        .expect("the row of the message")
        .chars()
        .collect();
    assert_eq!(row[1], '◇', "the agent icon is in column 1");
    assert_eq!(row[2..4], [' ', ' '], "the gutter is empty");
    assert_eq!(row[4..15].iter().collect::<String>(), "hello there");
}

// Scenario: transcript > Copy a code block > Sheet of the code blocks
#[test]
fn sheet_of_the_code_blocks() {
    let mut state = sized(80, 14);
    agent(
        &mut state,
        "a1",
        "```rust\nfn main() {\n}\n```\n```sh\ncargo run\n```",
    );
    press(&mut state, "f3");
    press(&mut state, "c");

    let rows = screen(&state, 80, 14);
    let at = rows
        .iter()
        .position(|row| row.starts_with("── Code blocks "))
        .expect("the title rule of the sheet");
    assert!(rows[at].ends_with(" 2 ──"), "{}", rows[at]);
    assert!(
        rows[at + 1].starts_with("▌   rust  fn main() {"),
        "{rows:#?}"
    );
    assert!(rows[at + 2].starts_with("    sh  cargo run"), "{rows:#?}");
    assert!(
        rows.iter()
            .all(|row| !row.contains('│') && !row.contains('┌')),
        "the list has no box border: {rows:#?}"
    );
}

// Scenario: transcript > Hints of the viewer > Status row with no count
#[test]
fn status_row_with_no_count() {
    let mut state = sized(60, 12);
    many_agent_messages(&mut state, 57);
    press(&mut state, "f3");

    assert!(title(&state, 60, 12).ends_with(" item 57 of 57 ──"));
    let row = status(&state, 60, 12);
    assert!(row.starts_with(" [ ] tool"), "{row}");
    assert!(!row.contains("item 57 of 57"), "{row}");
}

// The fork fact of a cursor

fn cursor(state: &mut State, id: &str, entity: AnchorEntity, position: AnchorPosition) {
    state.update(update(SessionUpdate::Cursor(CursorUpdate {
        id: id.into(),
        anchor: Some(CursorAnchor { entity, position }),
        forkable: Field::Value(true),
    })));
}

fn fork_rows(rows: &[String]) -> Vec<usize> {
    rows.iter()
        .enumerate()
        .filter(|(_, row)| row.contains(" fork after") || row.contains(" fork before"))
        .map(|(at, _)| at)
        .collect()
}

// Scenario: session-cursors > Fork fact > Anchor table
#[test]
fn anchor_table() {
    type Make = fn(&mut State);
    let table: [(&str, AnchorEntity, Make, &str); 6] = [
        (
            "user_message",
            AnchorEntity::UserMessage("a1".into()),
            |state| user(state, "a1", "ask the thing"),
            "ask the thing",
        ),
        (
            "agent_message",
            AnchorEntity::AgentMessage("a1".into()),
            |state| agent(state, "a1", "the answer"),
            "the answer",
        ),
        (
            "agent_thought",
            AnchorEntity::AgentThought("a1".into()),
            |state| thought(state, "a1", "pondering"),
            "pondering",
        ),
        (
            "session_message",
            AnchorEntity::SessionMessage("a1".into()),
            |state| {
                state.update(update(SessionUpdate::SessionMessage(Box::new(
                    SessionMessageUpdate {
                        id: "a1".into(),
                        content: Field::Value(vec![ContentBlock::Text("hello peer".into())]),
                        ..SessionMessageUpdate::default()
                    },
                ))));
            },
            "hello peer",
        ),
        (
            "tool_call",
            AnchorEntity::ToolCall("a1".into()),
            |state| {
                tool(
                    state,
                    "a1",
                    "Run tests",
                    ToolKind::Execute,
                    ToolStatus::Completed,
                )
            },
            "Run tests",
        ),
        (
            "compaction",
            AnchorEntity::Compaction("a1".into()),
            |state| {
                state.update(update(SessionUpdate::Compaction(CompactionUpdate {
                    id: "a1".into(),
                    ..CompactionUpdate::default()
                })));
            },
            "ompact",
        ),
    ];
    for (name, entity, make, text) in table {
        // The item has a forkable cursor, and another item has none.
        let mut state = state_with(60, 14, |settings| {
            settings.transcript.thoughts = Thoughts::Shown;
        });
        make(&mut state);
        agent(&mut state, "other", "an item with no cursor");
        cursor(&mut state, "c1", entity, AnchorPosition::After);
        press(&mut state, "f3");
        let rows = screen(&state, 60, 14);
        let facts = fork_rows(&rows);
        assert_eq!(facts.len(), 1, "{name}: {rows:#?}");
        let item = rows
            .iter()
            .position(|row| row.contains(text))
            .unwrap_or_else(|| panic!("{name}: no row with {text}: {rows:#?}"));
        assert!(item < facts[0], "{name}: {rows:#?}");
        assert!(
            rows[item + 1..facts[0]]
                .iter()
                .all(|row| row.trim().is_empty() || row.contains(text)),
            "{name}: the fact is in the item: {rows:#?}"
        );
    }
}

// Scenario: session-cursors > Fork fact > Fact after a message
#[test]
fn fact_after_a_message() {
    let mut state = state_with(60, 14, |settings| {
        settings.ui.theme = Some(rgb_theme::NAME.into());
        settings.ui.colors = lott_core::settings::Colors::TrueColor;
    });
    state.set_theme_files(vec![rgb_theme::file()]);
    agent(&mut state, "m1", "one");
    agent(&mut state, "m2", "two");
    cursor(
        &mut state,
        "c2",
        AnchorEntity::AgentMessage("m2".into()),
        AnchorPosition::After,
    );
    press(&mut state, "f3");
    let rows = screen(&state, 60, 14);
    let fact = fork_rows(&rows);
    assert_eq!(fact.len(), 1, "{rows:#?}");
    assert!(rows[fact[0] - 1].contains("two"), "{rows:#?}");
    assert!(rows[fact[0]].ends_with("⑂ fork after"), "{rows:#?}");
    // The fact has the role `text_dim`.
    let terminal = draw(&state, 60, 14);
    let buffer = terminal.backend().buffer();
    let x = u16::try_from(rows[fact[0]].chars().position(|c| c == '⑂').unwrap()).unwrap();
    let y = u16::try_from(fact[0]).unwrap();
    assert_eq!(buffer[(x, y)].fg, Color::Rgb(0x90, 0x95, 0x9d));
    assert_eq!(buffer[(x + 4, y)].fg, Color::Rgb(0x90, 0x95, 0x9d));
}

// Scenario: session-cursors > Fork fact > Fact before a tool call
#[test]
fn fact_before_a_tool_call() {
    let mut state = sized(60, 14);
    tool(
        &mut state,
        "call_1",
        "Run tests",
        ToolKind::Execute,
        ToolStatus::Completed,
    );
    cursor(
        &mut state,
        "c1",
        AnchorEntity::ToolCall("call_1".into()),
        AnchorPosition::Before,
    );
    press(&mut state, "f3");
    let rows = screen(&state, 60, 14);
    let fact = fork_rows(&rows);
    assert_eq!(fact.len(), 1, "{rows:#?}");
    assert!(rows[fact[0]].ends_with("⑂ fork before"), "{rows:#?}");
    assert!(rows[fact[0] - 1].contains("Run tests"), "{rows:#?}");
}

// Scenario: session-cursors > Fork fact > Fact in each icon form
#[test]
fn fact_in_each_icon_form() {
    for (icons, ascii, icon) in [
        (lott_core::settings::Icons::Nerd, false, "\u{F0617}"),
        (lott_core::settings::Icons::Unicode, false, "⑂"),
        (lott_core::settings::Icons::Unicode, true, "Y"),
    ] {
        let mut state = state_with(60, 14, |settings| {
            settings.ui.icons = icons;
            settings.ui.ascii = ascii;
        });
        agent(&mut state, "m2", "two");
        cursor(
            &mut state,
            "c2",
            AnchorEntity::AgentMessage("m2".into()),
            AnchorPosition::After,
        );
        press(&mut state, "f3");
        let rows = screen(&state, 60, 14);
        let fact = fork_rows(&rows);
        assert_eq!(fact.len(), 1, "{rows:#?}");
        let text = rows[fact[0]].trim_start_matches(['▌', '|', ' ']);
        assert!(text.starts_with(icon), "{icon}: {rows:#?}");
        assert!(text.ends_with(" fork after"), "{icon}: {rows:#?}");
        let width: usize = lott_core::safety::display_width(icon);
        assert_eq!(width, 1);
    }
}

// Scenario: session-cursors > Fork fact > Both positions
#[test]
fn both_positions() {
    let mut state = sized(60, 14);
    agent(&mut state, "m2", "two");
    for (id, position) in [
        ("c1", AnchorPosition::Before),
        ("c2", AnchorPosition::After),
    ] {
        cursor(
            &mut state,
            id,
            AnchorEntity::AgentMessage("m2".into()),
            position,
        );
    }
    press(&mut state, "f3");
    let rows = screen(&state, 60, 14);
    let fact = fork_rows(&rows);
    assert_eq!(fact.len(), 1, "{rows:#?}");
    assert!(rows[fact[0]].ends_with("⑂ fork after"), "{rows:#?}");
}

// Scenario: session-cursors > Fork fact > Main view
#[test]
fn main_view() {
    let mut state = sized(60, 14);
    agent(&mut state, "m2", "two");
    cursor(
        &mut state,
        "c2",
        AnchorEntity::AgentMessage("m2".into()),
        AnchorPosition::After,
    );
    let before = screen(&state, 60, 14);
    assert!(fork_rows(&before).is_empty(), "{before:#?}");
    press(&mut state, "f3");
    assert_eq!(fork_rows(&screen(&state, 60, 14)).len(), 1);
    press(&mut state, "q");
    assert_eq!(screen(&state, 60, 14), before);
}

// Scenario: session-cursors > Items with no usable cursor > Unknown anchor type
#[test]
fn unknown_anchor_type() {
    let mut state = sized(60, 14);
    agent(&mut state, "m2", "two");
    press(&mut state, "f3");
    let before = screen(&state, 60, 14);
    state.update(update(SessionUpdate::Cursor(CursorUpdate {
        id: "c1".into(),
        anchor: Some(CursorAnchor {
            entity: AnchorEntity::Unknown,
            position: AnchorPosition::Other,
        }),
        forkable: Field::Value(true),
    })));
    assert_eq!(screen(&state, 60, 14), before);
}

// Scenario: session-cursors > Items with no usable cursor > Unknown position
#[test]
fn unknown_position() {
    let mut state = sized(60, 14);
    agent(&mut state, "m2", "two");
    press(&mut state, "f3");
    let before = screen(&state, 60, 14);
    cursor(
        &mut state,
        "c1",
        AnchorEntity::AgentMessage("m2".into()),
        AnchorPosition::Other,
    );
    assert_eq!(screen(&state, 60, 14), before);
}

// Scenario: session-cursors > Items with no usable cursor > Message not in the timeline
#[test]
fn message_not_in_the_timeline() {
    let mut state = sized(60, 14);
    agent(&mut state, "m2", "two");
    press(&mut state, "f3");
    let before = screen(&state, 60, 14);
    cursor(
        &mut state,
        "c1",
        AnchorEntity::AgentMessage("m9".into()),
        AnchorPosition::After,
    );
    assert_eq!(screen(&state, 60, 14), before);
}
