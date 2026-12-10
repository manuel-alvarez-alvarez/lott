//! Snapshot and view tests of the `transcript` capability on a backend in memory.

use std::path::PathBuf;
use std::time::{Instant, SystemTime};

use insta::assert_snapshot;
use lott_core::action;
use lott_core::model::{
    Activity, CompactionStatus, CompactionUpdate, ContentBlock, Field, MessageKind, Note, NoteKind,
    Notice, PendingRequest, PromptId, ReportedState, RequestKind, ResourceBody, SessionEvent,
    SessionUpdate, Severity, StateReport, ToolCallId, ToolCallUpdate, ToolStatus,
};
use lott_core::settings::{Detail, Thoughts};
use lott_core::{AgentEvent, Event, Key, KeyCode, SPINNER_FRAME, Settings, State};
use lott_tui::Painter;
use ratatui::Terminal;
use ratatui::backend::{CrosstermBackend, TestBackend};
use ratatui::buffer::Buffer;
use ratatui::style::{Color, Modifier};

use crate::rgb_theme;

fn session_event(event: SessionEvent) -> Event {
    Event::Agent(AgentEvent::Session(event))
}

fn opened(id: &str) -> Event {
    session_event(SessionEvent::Opened {
        id: id.into(),
        cwd: PathBuf::from("/work"),
        additional_directories: Vec::new(),
    })
}

fn update(id: &str, update: SessionUpdate) -> Event {
    session_event(SessionEvent::Update {
        session: id.into(),
        time: Some(SystemTime::UNIX_EPOCH),
        update,
    })
}

fn replayed(id: &str, update: SessionUpdate) -> Event {
    session_event(SessionEvent::Update {
        session: id.into(),
        time: None,
        update,
    })
}

fn running(id: &str) -> Event {
    update(
        id,
        SessionUpdate::State(StateReport {
            state: ReportedState::Running,
            stop_reason: None,
            background: None,
        }),
    )
}

fn agent_chunk(id: Option<&str>, text: &str) -> SessionUpdate {
    SessionUpdate::MessageChunk {
        kind: MessageKind::Agent,
        id: id.map(Into::into),
        block: ContentBlock::Text(text.into()),
    }
}

fn thought_chunk(id: Option<&str>, text: &str) -> SessionUpdate {
    SessionUpdate::MessageChunk {
        kind: MessageKind::Thought,
        id: id.map(Into::into),
        block: ContentBlock::Text(text.into()),
    }
}

fn user_chunk(id: Option<&str>, text: &str) -> SessionUpdate {
    SessionUpdate::MessageChunk {
        kind: MessageKind::User,
        id: id.map(Into::into),
        block: ContentBlock::Text(text.into()),
    }
}

fn tool_call(id: &str, title: Option<&str>, status: Option<ToolStatus>) -> SessionUpdate {
    SessionUpdate::ToolCall(Box::new(ToolCallUpdate {
        id: ToolCallId::from(id),
        title: title.map_or(Field::Keep, |t| Field::Value(t.into())),
        status: status.map_or(Field::Keep, Field::Value),
        ..ToolCallUpdate::default()
    }))
}

fn key(name: &str) -> Event {
    Event::Key(Key::parse(name).expect("valid key"))
}

fn typed(state: &mut State, text: &str) {
    for c in text.chars() {
        state.update(Event::Key(Key::plain(KeyCode::Char(c))));
    }
}

fn draw(state: &State, columns: u16, rows: u16) -> Terminal<TestBackend> {
    let mut terminal = Terminal::new(TestBackend::new(columns, rows)).unwrap();
    terminal
        .draw(|frame| lott_tui::view(state, frame))
        .expect("the screen draws");
    terminal
}

fn transcript_rows(state: &State, columns: u16, rows: u16) -> Vec<String> {
    let terminal = draw(state, columns, rows);
    let buffer = terminal.backend().buffer();
    let area = lott_tui::regions(state, buffer.area).transcript;
    (area.y..area.bottom())
        .map(|y| {
            (area.x..area.right())
                .map(|x| buffer[(x, y)].symbol())
                .collect::<String>()
                .trim_end()
                .to_owned()
        })
        .collect()
}

/// The half row `▄` above a user message, on a screen of `columns` columns,
/// with no trailing space.
fn lower_half(columns: usize) -> String {
    "▄".repeat(columns)
}

/// The half row `▀` below a user message, on a screen of `columns` columns,
/// with no trailing space.
fn upper_half(columns: usize) -> String {
    "▀".repeat(columns)
}

fn row_text(buffer: &Buffer, y: u16) -> String {
    (0..buffer.area.width)
        .map(|x| buffer[(x, y)].symbol())
        .collect::<String>()
}

// Scenario: transcript > Order of items > Late update of an earlier tool call
#[test]
fn late_update_changes_earlier_tool_call_in_place_above_later_message() {
    let mut state = State::new(compact_settings(), Vec::new());
    state.update(opened("s1"));
    state.update(update("s1", tool_call("t1", Some("Run check"), None)));
    state.update(update("s1", agent_chunk(None, "Done")));
    state.update(update(
        "s1",
        tool_call("t1", None, Some(ToolStatus::Completed)),
    ));

    let terminal = draw(&state, 40, 10);
    assert_snapshot!(terminal.backend(), @r#"
    " •  Run check                         ✓ "
    "                                        "
    " ◇  Done                                "
    "                                        "
    "                                        "
    "                                        "
    "────────────────────────────────────────"
    " »                                    ⏎ "
    "────────────────────────────────────────"
    " Enter send  F3 select  ? keys          "
    "#);
}

// Scenario: transcript > Chunks with a message ID > Two messages that interleave
#[test]
fn interleaved_message_ids_assemble_in_first_seen_order() {
    let mut state = State::new(compact_settings(), Vec::new());
    state.update(opened("s1"));
    state.update(update("s1", agent_chunk(Some("m1"), "A1")));
    state.update(update("s1", agent_chunk(Some("m2"), "B1")));
    state.update(update("s1", agent_chunk(Some("m1"), "A2")));

    let terminal = draw(&state, 40, 10);
    assert_snapshot!(terminal.backend(), @r#"
    " ◇  A1A2                                "
    "                                        "
    " ◇  B1                                  "
    "                                        "
    "                                        "
    "                                        "
    "────────────────────────────────────────"
    " »                                    ⏎ "
    "────────────────────────────────────────"
    " Enter send  F3 select  ? keys          "
    "#);
}

// Scenario: transcript > Chunks with a message ID > One ID for a thought and a message
#[test]
fn thought_and_agent_message_sharing_an_id_render_as_two_items() {
    let mut state = folded_thoughts();
    state.update(opened("s1"));
    state.update(update("s1", thought_chunk(Some("m1"), "think")));
    state.update(update("s1", agent_chunk(Some("m1"), "say")));

    let shown: Vec<String> = transcript_rows(&state, 40, 10)
        .into_iter()
        .filter(|r| !r.is_empty())
        .collect();
    assert_eq!(shown, [" ∴  Thought · think", " ◇  say"]);
}

// Scenario: transcript > Chunks without a message ID > Chunks of one message
// Scenario: transcript > Chunks without a message ID > Tool call between two chunks
// Scenario: transcript > Chunks without a message ID > Chunk after an item with an ID
#[test]
fn chunks_without_message_id_join_or_split_by_last_item_rules() {
    let mut joined = State::new(compact_settings(), Vec::new());
    joined.update(opened("s1"));
    joined.update(update("s1", agent_chunk(None, "Hel")));
    joined.update(update("s1", agent_chunk(None, "lo")));
    assert_eq!(transcript_rows(&joined, 40, 10)[0], " ◇  Hello");

    let mut split_by_tool = State::new(compact_settings(), Vec::new());
    split_by_tool.update(opened("s1"));
    split_by_tool.update(update("s1", agent_chunk(None, "A")));
    split_by_tool.update(update(
        "s1",
        tool_call("t1", Some("ls"), Some(ToolStatus::Completed)),
    ));
    split_by_tool.update(update("s1", agent_chunk(None, "B")));
    assert_eq!(
        &transcript_rows(&split_by_tool, 40, 10)[..5],
        [
            " ◇  A",
            "",
            " •  ls                                ✓",
            "",
            " ◇  B"
        ]
    );

    let mut after_id = State::new(compact_settings(), Vec::new());
    after_id.update(opened("s1"));
    after_id.update(update("s1", agent_chunk(Some("m1"), "A")));
    after_id.update(update("s1", agent_chunk(None, "B")));
    assert_eq!(
        &transcript_rows(&after_id, 40, 10)[..3],
        [" ◇  A", "", " ◇  B"]
    );
}

// Scenario: transcript > Blocks of one message > Text in three chunks
#[test]
fn three_text_chunks_join_with_no_separator_on_one_line() {
    let mut state = State::new(compact_settings(), Vec::new());
    state.update(opened("s1"));
    state.update(update("s1", agent_chunk(Some("m1"), "one")));
    state.update(update("s1", agent_chunk(Some("m1"), " two")));
    state.update(update("s1", agent_chunk(Some("m1"), " three")));

    assert_eq!(transcript_rows(&state, 40, 10)[0], " ◇  one two three");
}

// Scenario: transcript > Blocks of one message > Image between two texts
#[test]
fn image_block_between_texts_shows_on_its_own_line_between_them() {
    let mut state = State::new(compact_settings(), Vec::new());
    state.update(opened("s1"));
    state.update(update("s1", agent_chunk(Some("m1"), "Before")));
    state.update(update(
        "s1",
        SessionUpdate::MessageChunk {
            kind: MessageKind::Agent,
            id: Some("m1".into()),
            block: ContentBlock::Image {
                mime_type: "image/png".into(),
                size: 2048,
                data: None,
            },
        },
    ));
    state.update(update("s1", agent_chunk(Some("m1"), "After")));

    let terminal = draw(&state, 40, 10);
    assert_snapshot!(terminal.backend(), @r#"
    " ◇  Before                              "
    "    ▣ Image · image/png · 2.0 KiB       "
    "    After                               "
    "                                        "
    "                                        "
    "                                        "
    "────────────────────────────────────────"
    " »                                    ⏎ "
    "────────────────────────────────────────"
    " Enter send  F3 select  ? keys          "
    "#);
}

// Scenario: transcript > Prompt of the user in the timeline > Agent that sends no echo
#[test]
fn user_prompt_shows_before_agent_answer_without_echo() {
    let mut state = State::new(compact_settings(), Vec::new());
    state.update(opened("s1"));
    typed(&mut state, "fix the test");
    state.update(key("enter"));
    state.update(update("s1", agent_chunk(None, "ok")));

    let rows = transcript_rows(&state, 40, 10);
    assert_eq!(
        &rows[..4],
        [
            lower_half(40).as_str(),
            " »  fix the test",
            upper_half(40).as_str(),
            " ◇  ok"
        ]
    );
}

// Scenario: transcript > User chunks at other times > Replay of a stored session
// Scenario: transcript > User chunks at other times > User chunk after the answer started
#[test]
fn user_chunks_outside_prompt_echo_form_distinct_messages() {
    let mut replay = State::new(compact_settings(), Vec::new());
    replay.update(opened("s1"));
    replay.update(replayed("s1", user_chunk(None, "hello")));
    replay.update(replayed("s1", agent_chunk(None, "hi")));
    replay.update(replayed("s1", user_chunk(None, "more")));
    assert_eq!(
        &transcript_rows(&replay, 40, 12)[..7],
        [
            lower_half(40).as_str(),
            " »  hello",
            upper_half(40).as_str(),
            " ◇  hi",
            lower_half(40).as_str(),
            " »  more",
            upper_half(40).as_str(),
        ]
    );

    let mut after_answer = State::new(compact_settings(), Vec::new());
    after_answer.update(opened("s1"));
    typed(&mut after_answer, "a");
    after_answer.update(key("enter"));
    after_answer.update(update("s1", agent_chunk(None, "b")));
    after_answer.update(update("s1", user_chunk(None, "c")));
    assert_eq!(
        &transcript_rows(&after_answer, 40, 12)[..7],
        [
            lower_half(40).as_str(),
            " »  a",
            upper_half(40).as_str(),
            " ◇  b",
            lower_half(40).as_str(),
            " »  c",
            upper_half(40).as_str(),
        ]
    );
}

// Scenario: transcript > Look of a user message > Markdown marks in a prompt
#[test]
fn user_message_shows_literal_markdown_marks_and_user_background() {
    let mut state = State::new(compact_settings(), Vec::new());
    state.update(opened("s1"));
    typed(&mut state, "use **bold** and # here");
    state.update(key("enter"));

    let terminal = draw(&state, 40, 10);
    let buffer = terminal.backend().buffer();
    assert_eq!(
        row_text(buffer, 1).trim_end(),
        " »  use **bold** and # here"
    );
    // The plane covers column 0 to the last column.
    for x in 0..40 {
        assert!(
            buffer[(x, 1)].bg == Color::DarkGray,
            "user_background on cell {x}"
        );
    }
}

// Scenario: transcript > Look of a user message > Prompt with two lines
#[test]
fn second_line_of_user_message_starts_in_column_4_with_user_background() {
    let mut state = State::new(compact_settings(), Vec::new());
    state.update(opened("s1"));
    typed(&mut state, "first");
    state.update(key("ctrl+j"));
    typed(&mut state, "second");
    state.update(key("enter"));

    let terminal = draw(&state, 40, 10);
    let buffer = terminal.backend().buffer();
    assert_snapshot!(terminal.backend(), @r#"
    "▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄"
    " »  first                               "
    "    second                              "
    "▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀"
    "                                        "
    " ⠋  Working · 0s                        "
    "────────────────────────────────────────"
    " »                                    ⏎ "
    "────────────────────────────────────────"
    " Enter queue  Ctrl+X interrupt and send "
    "#);
    // The gutter is empty, and the text starts in column 4 on the plane.
    for x in 0..4 {
        assert_eq!(buffer[(x, 2)].symbol(), " ");
    }
    assert_eq!(buffer[(4, 2)].symbol(), "s");
    assert_eq!(buffer[(2, 2)].bg, Color::DarkGray);
    assert_eq!(buffer[(3, 2)].bg, Color::DarkGray);
    assert_eq!(buffer[(4, 2)].bg, Color::DarkGray);
}

// Scenario: transcript > Attachments in a user message > File and image
#[test]
fn user_message_shows_relative_file_chip_and_numbered_image_chip() {
    let mut state = State::new(compact_settings(), Vec::new());
    state.update(opened("s1"));
    state.update(update(
        "s1",
        SessionUpdate::PromptSent {
            prompt: PromptId(1),
            content: vec![
                ContentBlock::Text("see".into()),
                ContentBlock::ResourceLink {
                    name: "main.rs".into(),
                    title: None,
                    description: None,
                    uri: "file:///work/src/main.rs".into(),
                    size: None,
                    mime_type: None,
                },
                ContentBlock::Image {
                    mime_type: "image/png".into(),
                    size: 1024,
                    data: None,
                },
            ],
        },
    ));

    let terminal = draw(&state, 40, 10);
    assert_snapshot!(terminal.backend(), @r#"
    "▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄"
    " »  see                                 "
    "    @src/main.rs                        "
    "    [Image #1]                          "
    "▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀"
    "                                        "
    "────────────────────────────────────────"
    " »                                    ⏎ "
    "────────────────────────────────────────"
    " Enter send  F3 select  ? keys          "
    "#);
}

// Scenario: transcript > Attachments in a user message > File outside the session directory
#[test]
fn user_message_shows_absolute_path_for_file_outside_session_directory() {
    let mut state = State::new(compact_settings(), Vec::new());
    state.update(opened("s1"));
    state.update(update(
        "s1",
        SessionUpdate::PromptSent {
            prompt: PromptId(1),
            content: vec![ContentBlock::ResourceLink {
                name: "hosts".into(),
                title: None,
                description: None,
                uri: "file:///etc/hosts".into(),
                size: None,
                mime_type: None,
            }],
        },
    ));

    assert_eq!(transcript_rows(&state, 40, 10)[1], " »  @/etc/hosts");
}

// Scenario: transcript > Markdown in an agent message > Markdown table
#[test]
fn agent_message_renders_every_construct_of_the_markdown_table() {
    let mut settings = compact_settings();
    settings.ui.theme = Some("dark".into());
    let mut state = State::new(settings, Vec::new());
    state.update(opened("s1"));
    let md = "\
## Title

**b** *i* ~~s~~ `c`

[text](https://a.example) ![alt](https://a.example/i.png)

- a
  - nested

3. a
3. b

- [ ] a
- [x] b

> q

```rust
let n = 1;
```

    indented

| H1 | H2 |
| --- | --- |
| x | y |

---

hard1  
hard2\\
hard3

soft1
soft2

<b>x</b>";
    state.update(update("s1", agent_chunk(None, md)));

    let terminal = draw(&state, 60, 42);
    let buffer = terminal.backend().buffer();
    let raw = transcript_rows(&state, 60, 42);
    // The text of a row starts in column 4, after the gutter.
    let lines: Vec<String> = raw
        .iter()
        .map(|row| row.chars().skip(4).collect())
        .collect();

    // Heading: `Title` in bold, no `#`.
    assert_eq!(raw[0], " ◇  Title");
    assert!(buffer[(4, 0)].modifier.contains(Modifier::BOLD));

    // Inline styles: bold, italic, strike, inline code with code_background and no backticks.
    assert_eq!(lines[2], "b i s c");
    assert!(buffer[(4, 2)].modifier.contains(Modifier::BOLD));
    assert!(buffer[(6, 2)].modifier.contains(Modifier::ITALIC));
    assert!(buffer[(8, 2)].modifier.contains(Modifier::CROSSED_OUT));
    assert_ne!(
        buffer[(10, 2)].bg,
        Color::Reset,
        "inline code has code_background"
    );

    // Link & Image.
    assert!(lines.contains(&"text (https://a.example) alt (https://a.example/i.png)".to_owned()));

    // Unordered + nested list (+2 cols).
    assert!(lines.contains(&"• a".to_owned()));
    assert!(lines.contains(&"  • nested".to_owned()));

    // Ordered list (`3. a` and then `4. b`).
    assert!(lines.contains(&"3. a".to_owned()));
    assert!(lines.contains(&"4. b".to_owned()));

    // Task list (`[ ] a` and `[x] b`).
    assert!(lines.contains(&"[ ] a".to_owned()));
    assert!(lines.contains(&"[x] b".to_owned()));

    // Block quote (`│ q`) with the colour of the role `text_dim`.
    let q_y = lines
        .iter()
        .position(|l| l == "│ q")
        .expect("blockquote row") as u16;
    assert_ne!(buffer[(4, q_y)].fg, buffer[(4, 2)].fg, "the quote is dim");

    // Fenced code block with label `rust` and indented code block with no label.
    assert!(lines.contains(&"rust".to_owned()));
    assert!(lines.contains(&"let n = 1;".to_owned()));
    assert!(lines.contains(&"indented".to_owned()));

    // Table, horizontal rule, hard breaks, soft breaks, literal HTML.
    assert!(lines.iter().any(|l| l.contains("H1 │ H2")));
    assert!(lines.contains(&"─".repeat(55)));
    assert!(lines.contains(&"hard1".to_owned()));
    assert!(lines.contains(&"hard2".to_owned()));
    assert!(lines.contains(&"hard3".to_owned()));
    assert!(lines.contains(&"soft1 soft2".to_owned()));
    assert!(lines.contains(&"<b>x</b>".to_owned()));

    // Also verify ASCII variants (`- a`, `> q`, `-`).
    let mut ascii_settings = compact_settings();
    ascii_settings.ui.ascii = true;
    let mut ascii_state = State::new(ascii_settings, Vec::new());
    ascii_state.update(opened("s1"));
    ascii_state.update(update("s1", agent_chunk(None, "- a\n\n> q\n\n---")));
    let ascii_lines: Vec<String> = transcript_rows(&ascii_state, 40, 12)
        .iter()
        .map(|row| row.chars().skip(4).collect())
        .collect();
    assert_eq!(&ascii_lines[..5], ["- a", "", "> q", "", &"-".repeat(35)]);
}

// Scenario: transcript > Markdown in an agent message > Construct that is not in the table
#[test]
fn unsupported_markdown_constructs_show_as_source_text() {
    let mut state = State::new(compact_settings(), Vec::new());
    state.update(opened("s1"));
    state.update(update("s1", agent_chunk(None, "Water is H~2~O[^1]")));

    assert_eq!(transcript_rows(&state, 40, 10)[0], " ◇  Water is H~2~O[^1]");
}

// Scenario: transcript > Markdown of a message that is not complete > Open code fence
#[test]
fn open_code_fence_shows_label_and_code_with_no_backticks() {
    let mut state = State::new(compact_settings(), Vec::new());
    state.update(opened("s1"));
    state.update(update("s1", agent_chunk(None, "```rust\nfn main() {")));

    let terminal = draw(&state, 40, 10);
    assert_snapshot!(terminal.backend(), @r#"
    " ◇  rust                                "
    "    fn main() {                         "
    "                                        "
    "                                        "
    "                                        "
    "                                        "
    "────────────────────────────────────────"
    " »                                    ⏎ "
    "────────────────────────────────────────"
    " Enter send  F3 select  ? keys          "
    "#);
}

// Scenario: transcript > Markdown of a message that is not complete > Open bold
#[test]
fn open_bold_shows_text_in_bold_with_no_asterisks() {
    let mut state = State::new(compact_settings(), Vec::new());
    state.update(opened("s1"));
    state.update(update("s1", agent_chunk(None, "**impor")));

    let terminal = draw(&state, 40, 10);
    let buffer = terminal.backend().buffer();
    assert_eq!(row_text(buffer, 0).trim_end(), " ◇  impor");
    assert!(buffer[(4, 0)].modifier.contains(Modifier::BOLD));
}

// Scenario: transcript > Markdown of a message that is not complete > Fence that closes later
#[test]
fn fence_that_closes_in_later_chunk_renders_following_text_outside_block() {
    let mut settings = compact_settings();
    settings.ui.theme = Some("dark".into());
    let mut state = State::new(settings, Vec::new());
    state.update(opened("s1"));
    state.update(update("s1", agent_chunk(None, "```\na")));
    state.update(update("s1", agent_chunk(None, "\n```\nDone")));

    let terminal = draw(&state, 40, 10);
    let buffer = terminal.backend().buffer();
    assert_eq!(row_text(buffer, 0).trim_end(), " ◇  a");
    assert_eq!(row_text(buffer, 1).trim_end(), "    Done");
    assert_ne!(buffer[(4, 0)].bg, Color::Reset, "code block row");
    assert_eq!(buffer[(4, 1)].bg, Color::Reset, "Done is normal text");
}

// Scenario: transcript > Code blocks > Long line
#[test]
fn code_block_wraps_200_character_line_across_3_rows_at_width_80() {
    let mut state = State::new(compact_settings(), Vec::new());
    state.update(opened("s1"));
    let long_code: String = (0..200)
        .map(|i| char::from(b'a' + (i % 26) as u8))
        .collect();
    state.update(update(
        "s1",
        agent_chunk(None, &format!("```\n{long_code}\n```")),
    ));

    // The text column is 75 columns wide: from column 4 to column 78.
    let rows: Vec<String> = transcript_rows(&state, 80, 12)
        .iter()
        .map(|row| row.chars().skip(4).collect())
        .collect();
    assert_eq!(rows[0].chars().count(), 75);
    assert_eq!(rows[1].chars().count(), 75);
    assert_eq!(rows[2].chars().count(), 50);
    assert_eq!(format!("{}{}{}", rows[0], rows[1], rows[2]), long_code);
}

// Scenario: transcript > Code blocks > Block with no label
#[test]
fn code_block_without_language_shows_code_background_and_no_label_row() {
    let mut settings = compact_settings();
    settings.ui.theme = Some("dark".into());
    let mut state = State::new(settings, Vec::new());
    state.update(opened("s1"));
    state.update(update("s1", agent_chunk(None, "```\nx = 1\n```")));

    let terminal = draw(&state, 40, 10);
    let buffer = terminal.backend().buffer();
    assert_eq!(row_text(buffer, 0).trim_end(), " ◇  x = 1");
    assert_eq!(row_text(buffer, 1).trim_end(), "");
    assert_ne!(buffer[(4, 0)].bg, Color::Reset);
}

// Scenario: transcript > Syntax colour > Known label
// Scenario: transcript > Syntax colour > Unknown language
// Scenario: transcript > Syntax colour > Setting is off
#[test]
fn syntax_colour_applies_only_for_known_languages_when_enabled() {
    // Known label (`golang`).
    let mut known = State::new(compact_settings(), Vec::new());
    known.update(opened("s1"));
    known.update(update(
        "s1",
        agent_chunk(None, "```golang\nx := \"a\"\n```"),
    ));
    let t_known = draw(&known, 40, 10);
    let b_known = t_known.backend().buffer();
    let known_colours: std::collections::HashSet<Color> =
        (4..12).map(|x| b_known[(x, 1)].fg).collect();
    assert!(
        known_colours.len() > 1,
        "more than one colour: {known_colours:?}"
    );

    // Unknown language (`zzz`).
    let mut unknown = State::new(compact_settings(), Vec::new());
    unknown.update(opened("s1"));
    unknown.update(update("s1", agent_chunk(None, "```zzz\nx := \"a\"\n```")));
    let t_unknown = draw(&unknown, 40, 10);
    let b_unknown = t_unknown.backend().buffer();
    assert_eq!(row_text(b_unknown, 0).trim_end(), " ◇  zzz");
    let unknown_colours: std::collections::HashSet<Color> =
        (4..12).map(|x| b_unknown[(x, 1)].fg).collect();
    assert_eq!(unknown_colours.len(), 1);

    // Setting is off.
    let mut settings = compact_settings();
    settings.transcript.syntax_highlight = false;
    let mut off = State::new(settings, Vec::new());
    off.update(opened("s1"));
    off.update(update(
        "s1",
        agent_chunk(None, "```rust\nlet x = \"a\";\n```"),
    ));
    let t_off = draw(&off, 40, 10);
    let b_off = t_off.backend().buffer();
    let off_colours: std::collections::HashSet<Color> = (4..16).map(|x| b_off[(x, 1)].fg).collect();
    assert_eq!(off_colours.len(), 1);
}

// Scenario: transcript > Tables > Table that fits
#[test]
fn table_that_fits_uses_widest_cell_widths_without_wrapping() {
    let mut state = State::new(compact_settings(), Vec::new());
    state.update(opened("s1"));
    state.update(update(
        "s1",
        agent_chunk(None, "| Name | Note |\n| --- | --- |\n| a | b |"),
    ));

    let rows = transcript_rows(&state, 80, 10);
    assert_eq!(rows[0], " ◇  Name │ Note");
    assert_eq!(rows[1], "    ─────┼─────");
    assert_eq!(rows[2], "    a    │ b");
}

// Scenario: transcript > Tables > Wide cell
#[test]
fn table_with_wide_cell_keeps_narrow_column_and_wraps_wide_column_within_width() {
    let mut state = State::new(compact_settings(), Vec::new());
    state.update(opened("s1"));
    let two_hundred = "w".repeat(200);
    state.update(update(
        "s1",
        agent_chunk(
            None,
            &format!("| Name | Note |\n| --- | --- |\n| a | {two_hundred} |"),
        ),
    ));

    // The text of a row starts in column 4, after the gutter.
    let rows: Vec<String> = transcript_rows(&state, 60, 14)
        .iter()
        .map(|row| row.chars().skip(4).collect())
        .collect();
    assert!(rows[0].starts_with("Name │ Note"));
    // First body row starts with `a    │ ` (4-col first column).
    assert!(rows[2].starts_with("a    │ "));
    // Second cell wraps across multiple rows (200 chars in 53 cols = 4 rows), none > 60 cols.
    let body_rows: Vec<&String> = rows.iter().skip(2).take_while(|r| !r.is_empty()).collect();
    assert!(body_rows.len() > 1);
    assert!(rows.iter().all(|r| r.chars().count() <= 55));
}

// Scenario: transcript > Tables as stacked records > Ten columns on a narrow screen
#[test]
fn ten_column_table_on_40_col_screen_renders_as_stacked_records() {
    let mut state = State::new(compact_settings(), Vec::new());
    state.update(opened("s1"));
    let headers = (1..=10)
        .map(|i| format!("C{i}"))
        .collect::<Vec<_>>()
        .join(" | ");
    let sep = (1..=10).map(|_| "---").collect::<Vec<_>>().join(" | ");
    let vals = (1..=10)
        .map(|i| format!("v{i}"))
        .collect::<Vec<_>>()
        .join(" | ");
    state.update(update(
        "s1",
        agent_chunk(None, &format!("| {headers} |\n| {sep} |\n| {vals} |")),
    ));

    let terminal = draw(&state, 40, 16);
    assert_snapshot!(terminal.backend(), @r#"
    " ◇  C1: v1                              "
    "    C2: v2                              "
    "    C3: v3                              "
    "    C4: v4                              "
    "    C5: v5                              "
    "    C6: v6                              "
    "    C7: v7                              "
    "    C8: v8                              "
    "    C9: v9                              "
    "    C10: v10                            "
    "                                        "
    "                                        "
    "────────────────────────────────────────"
    " »                                    ⏎ "
    "────────────────────────────────────────"
    " Enter send  F3 select  ? keys          "
    "#);
}

// Scenario: transcript > Blocks that are not text > Block table
#[test]
fn non_text_blocks_render_each_row_of_the_block_table() {
    let forty_lines = (1..=40)
        .map(|n| format!("line {n}"))
        .collect::<Vec<_>>()
        .join("\n");
    let blocks = [
        ContentBlock::Image {
            mime_type: "image/png".into(),
            size: 2048,
            data: None,
        },
        ContentBlock::Audio {
            mime_type: "audio/wav".into(),
            size: 4096,
            data: None,
        },
        ContentBlock::ResourceLink {
            name: "spec".into(),
            title: None,
            description: None,
            uri: "https://a.example/spec".into(),
            size: None,
            mime_type: None,
        },
        ContentBlock::ResourceLink {
            name: "spec".into(),
            title: Some("The spec".into()),
            description: None,
            uri: "https://a.example/spec".into(),
            size: Some(2048),
            mime_type: None,
        },
        ContentBlock::Resource {
            uri: "file:///work/a.rs".into(),
            mime_type: None,
            body: ResourceBody::Text(forty_lines),
        },
        ContentBlock::Resource {
            uri: "file:///work/a.pdf".into(),
            mime_type: Some("application/pdf".into()),
            body: ResourceBody::Blob { size: 512 },
        },
        ContentBlock::Resource {
            uri: "file:///work/a.bin".into(),
            mime_type: None,
            body: ResourceBody::Blob { size: 512 },
        },
        ContentBlock::Unsupported {
            type_name: "video".into(),
        },
    ];
    let mut state = State::new(compact_settings(), Vec::new());
    state.update(opened("s1"));
    for block in blocks {
        state.update(update(
            "s1",
            SessionUpdate::MessageChunk {
                kind: MessageKind::Agent,
                id: Some("m1".into()),
                block,
            },
        ));
    }

    let rows = transcript_rows(&state, 60, 14);
    assert_eq!(
        &rows[..8],
        [
            " ◇  ▣ Image · image/png · 2.0 KiB",
            "    ♪ Audio · audio/wav · 4.0 KiB",
            "    ↗ spec",
            "    ↗ The spec · 2.0 KiB",
            "    ▸ file:///work/a.rs (40 lines)",
            "    [File: file:///work/a.pdf, application/pdf, 512 B]",
            "    [File: file:///work/a.bin, 512 B]",
            "    [Unsupported content: video]",
        ]
    );
}

// Scenario: transcript > Embedded text resource > Open an embedded text
#[test]
fn embedded_text_resource_opens_in_full_detail_with_extension_syntax_colour() {
    let mut settings = compact_settings();
    settings.transcript.detail = Detail::Full;
    let mut state = State::new(settings, Vec::new());
    state.update(opened("s1"));
    state.update(update(
        "s1",
        SessionUpdate::MessageChunk {
            kind: MessageKind::Agent,
            id: Some("m1".into()),
            block: ContentBlock::Resource {
                uri: "file:///work/a.rs".into(),
                mime_type: None,
                body: ResourceBody::Text("fn f() {\n    let s = \"hi\";\n}".into()),
            },
        },
    ));

    let terminal = draw(&state, 40, 10);
    assert_snapshot!(terminal.backend(), @r#"
    " ◇  ▾ file:///work/a.rs (3 lines)       "
    "    fn f() {                            "
    "        let s = "hi";                   "
    "    }                                   "
    "                                        "
    "                                        "
    "────────────────────────────────────────"
    " »                                    ⏎ "
    "────────────────────────────────────────"
    " Enter send  F3 select  ? keys          "
    "#);
    let buf = terminal.backend().buffer();
    // `fn` is highlighted via `.rs` extension.
    assert_ne!(buf[(4, 1)].fg, buf[(10, 1)].fg);
}

// Scenario: transcript > Folded thoughts > Thought that streams
// Scenario: transcript > Folded thoughts > Thought that ended
// Scenario: transcript > Folded thoughts > Long first line
#[test]
fn folded_thoughts_show_newest_line_while_streaming_and_first_line_after_ending() {
    let base = Instant::now();
    let at = |seconds: u64| base + std::time::Duration::from_secs(seconds);
    let mut state = folded_thoughts();
    state.update_at(opened("s1"), base);
    state.update_at(running("s1"), base);
    state.update_at(update("s1", thought_chunk(None, "Read the file\n")), base);
    state.update_at(update("s1", thought_chunk(None, "Check the port")), at(2));

    // Streaming: the time since the first chunk and the newest line.
    assert_eq!(
        transcript_rows_at(&state, 40, 10, at(3))[0],
        " ∴  Thinking 3s · Check the port"
    );

    // Ended when an agent message arrives: the duration and the first line.
    state.update_at(update("s1", agent_chunk(None, "Done")), at(8));
    assert_eq!(
        transcript_rows_at(&state, 40, 10, at(9))[0],
        " ∴  Thought 8s · Read the file"
    );

    // Long first line truncated to 40 columns with `…` in column 38.
    let mut long_state = folded_thoughts();
    long_state.update(opened("s1"));
    long_state.update(update("s1", thought_chunk(None, &"x".repeat(100))));
    let row = &transcript_rows(&long_state, 40, 10)[0];
    assert_eq!(lott_core::safety::display_width(row), 39);
    assert!(row.ends_with('…'));
}

/// The rows of the transcript at `now`, with no trailing space.
fn transcript_rows_at(state: &State, columns: u16, rows: u16, now: Instant) -> Vec<String> {
    let mut terminal = Terminal::new(TestBackend::new(columns, rows)).unwrap();
    terminal
        .draw(|frame| lott_tui::view_at(state, frame, now))
        .expect("the screen draws");
    let buffer = terminal.backend().buffer();
    let area = lott_tui::regions(state, buffer.area).transcript;
    (area.y..area.bottom())
        .map(|y| {
            (area.x..area.right())
                .map(|x| buffer[(x, y)].symbol())
                .collect::<String>()
                .trim_end()
                .to_owned()
        })
        .collect()
}

// Scenario: transcript > Thought modes > Shown thought
// Scenario: transcript > Thought modes > Hidden thought
#[test]
fn shown_thoughts_render_dim_italic_and_hidden_thoughts_take_no_row() {
    let mut shown_settings = compact_settings();
    shown_settings.transcript.thoughts = Thoughts::Shown;
    let mut shown = State::new(shown_settings, Vec::new());
    shown.update(opened("s1"));
    shown.update(update("s1", thought_chunk(None, "one\n\ntwo")));
    let terminal = draw(&shown, 40, 10);
    let buf = terminal.backend().buffer();
    assert_eq!(row_text(buf, 0).trim_end(), " ∴  one");
    assert_eq!(row_text(buf, 2).trim_end(), "    two");
    assert!(buf[(4, 0)].modifier.contains(Modifier::DIM));
    assert!(buf[(4, 0)].modifier.contains(Modifier::ITALIC));

    let mut hidden_settings = compact_settings();
    hidden_settings.transcript.thoughts = Thoughts::Hidden;
    let mut hidden = State::new(hidden_settings, Vec::new());
    hidden.update(opened("s1"));
    hidden.update(update("s1", thought_chunk(None, "secret")));
    hidden.update(update("s1", agent_chunk(None, "Done")));
    let rows = transcript_rows(&hidden, 40, 10);
    assert_eq!(rows[0], " ◇  Done");
    assert!(
        rows.iter()
            .all(|r| !r.contains("secret") && !r.contains("Thought"))
    );
}

// Scenario: transcript > Thoughts toggle > Show the thoughts
// Scenario: transcript > Thoughts toggle > Other session keeps its mode
#[test]
fn thoughts_toggle_updates_visible_session_and_footer_only() {
    let mut state = folded_thoughts();
    state.update(Event::Agent(AgentEvent::Connected {
        name: "Fake".into(),
    }));
    state.update(opened("b"));
    state.update(update("b", thought_chunk(None, "b1\n\nb2")));
    state.update(Event::Run(action::action("session.new").unwrap()));
    state.update(session_event(SessionEvent::Started {
        local: lott_core::model::LocalId(2),
        id: "a".into(),
        cwd: PathBuf::from("/work"),
        additional_directories: Vec::new(),
        config_options: Vec::new(),
    }));
    state.update(update("a", thought_chunk(None, "a1\n\na2")));

    state.update(key("alt+t"));
    let terminal = draw(&state, 40, 10);
    let buf = terminal.backend().buffer();
    assert_eq!(row_text(buf, 0).trim_end(), " ∴  a1");
    assert_eq!(row_text(buf, 2).trim_end(), "    a2");
    // The footer also shows the agent and the session count after the message.
    assert!(row_text(buf, 9).trim_end().starts_with(" Thoughts shown"));

    state.update(session_event(SessionEvent::Closed { id: "a".into() }));
    assert_eq!(transcript_rows(&state, 40, 10)[0], " ∴  Thought · b1");
}

// Scenario: transcript > Detail of a session view > Full detail shows a folded thought
// Scenario: transcript > Detail toggle > Toggle to full detail
#[test]
fn detail_toggle_shows_folded_thought_and_keeps_other_session_compact() {
    let mut state = folded_thoughts();
    state.update(Event::Agent(AgentEvent::Connected {
        name: "Fake".into(),
    }));
    state.update(opened("b"));
    state.update(update("b", thought_chunk(None, "one\n\ntwo")));
    state.update(Event::Run(action::action("session.new").unwrap()));
    state.update(session_event(SessionEvent::Started {
        local: lott_core::model::LocalId(2),
        id: "a".into(),
        cwd: PathBuf::from("/work"),
        additional_directories: Vec::new(),
        config_options: Vec::new(),
    }));
    state.update(update("a", thought_chunk(None, "one\n\ntwo")));

    state.update(key("ctrl+o"));
    let terminal = draw(&state, 40, 10);
    let buf = terminal.backend().buffer();
    assert_eq!(row_text(buf, 0).trim_end(), " ∴  one");
    assert_eq!(row_text(buf, 2).trim_end(), "    two");
    assert!(row_text(buf, 9).trim().starts_with("Full detail"));

    state.update(session_event(SessionEvent::Closed { id: "a".into() }));
    assert_eq!(transcript_rows(&state, 40, 10)[0], " ∴  Thought · one");
}

// Scenario: transcript > Text width > Wide screen with a limit
// Scenario: transcript > Text width > Limit larger than the screen
#[test]
fn ui_max_width_clamps_transcript_wrapping_to_smaller_of_screen_and_limit() {
    let mut settings = compact_settings();
    settings.ui.max_width = 80;
    let mut wide = State::new(settings.clone(), Vec::new());
    wide.update(opened("s1"));
    wide.update(update("s1", agent_chunk(None, &"a".repeat(300))));

    let t_wide = draw(&wide, 120, 14);
    let b_wide = t_wide.backend().buffer();
    let t_area = lott_tui::regions(&wide, b_wide.area).transcript;
    for y in t_area.y..t_area.bottom() {
        // The text column is columns 4 to 83: 80 columns.
        for x in 84..120 {
            assert_eq!(
                b_wide[(x, y)].symbol(),
                " ",
                "no text after col 80 at ({x}, {y})"
            );
        }
    }

    let mut narrow = State::new(settings, Vec::new());
    narrow.update(opened("s1"));
    narrow.update(update("s1", agent_chunk(None, &"b".repeat(120))));
    let rows = transcript_rows(&narrow, 60, 12);
    // The text wraps at 55 columns, in columns 4 to 58.
    assert_eq!(rows[0].chars().count(), 4 + 55);
    assert_eq!(rows[1].chars().count(), 4 + 55);
}

// Scenario: transcript > Follow the end > New text while the view follows
// Scenario: transcript > Follow the end > New text after a scroll up
// Scenario: transcript > New items row > Three new items
// Scenario: transcript > New items row > Back to the end
// Scenario: transcript > New items row > Item that grows
// Scenario: transcript > Scroll actions > Half a page
// Scenario: transcript > Scroll actions > Scroll while a permission dialog is open
#[test]
fn follow_scroll_and_new_items_row_work_on_the_screen() {
    let mut state = State::new(compact_settings(), Vec::new());
    state.update(Event::Resize {
        columns: 60,
        rows: 25,
    });
    state.update(opened("s1"));
    for i in 1..=200 {
        state.update(update(
            "s1",
            SessionUpdate::Note(Note {
                kind: NoteKind::Information,
                text: format!("row {i}"),
            }),
        ));
    }
    // Half a page on 21-row transcript moves up by 10 rows (180..=200 -> 170..=190).
    assert_eq!(
        transcript_rows(&state, 60, 25).last().unwrap(),
        " ·  row 200"
    );
    state.update(key("pageup"));
    let scrolled = transcript_rows(&state, 60, 25);
    assert_eq!(scrolled[0], " ·  row 170");
    assert_eq!(scrolled[20], " ·  row 190");

    // Three new items -> `↓ 3 new` on the last transcript row, rows above stay unchanged.
    state.update(update("s1", agent_chunk(None, &"extra\n\n".repeat(25))));
    state.update(update(
        "s1",
        tool_call("t1", Some("Read 1"), Some(ToolStatus::Completed)),
    ));
    state.update(update(
        "s1",
        tool_call("t2", Some("Read 2"), Some(ToolStatus::Completed)),
    ));
    let with_new = transcript_rows(&state, 60, 25);
    assert_eq!(&scrolled[..20], &with_new[..20]);
    assert_eq!(with_new[20], "    ↓ 3 new");

    // Ctrl+End returns to the end and clears `↓ 3 new`.
    state.update(key("ctrl+end"));
    let back = transcript_rows(&state, 60, 25);
    assert_eq!(
        back[20],
        " •  Read 2                                                ✓"
    );
    assert!(back.iter().all(|r| !r.contains("new")));

    // New text while following stays in view.
    state.update(update("s1", agent_chunk(None, "new line")));
    assert_eq!(transcript_rows(&state, 60, 25)[20], " ◇  new line");

    // Growing item after scroll up shows no `new` row.
    state.update(key("pageup"));
    state.update(update("s1", agent_chunk(None, " appended")));
    assert!(
        transcript_rows(&state, 60, 25)
            .iter()
            .all(|r| !r.contains("↓"))
    );

    // Scroll while a permission request waits keeps the request open.
    state.update(key("ctrl+end"));
    state.update(running("s1"));
    state.update(update(
        "s1",
        SessionUpdate::RequestWaiting(PendingRequest {
            id: "r1".into(),
            kind: RequestKind::Permission {
                details: None,
                tool_call: None,
                options: Vec::new(),
            },
        }),
    ));
    state.update(key("pageup"));
    assert_ne!(
        transcript_rows(&state, 60, 25).last().unwrap(),
        "new line appended"
    );
    assert_eq!(state.visible().unwrap().requests.len(), 1);
}

// Scenario: transcript > Resize > Resize after a scroll up
// Scenario: transcript > Resize > Resize while the view follows
#[test]
fn resize_preserves_top_character_when_scrolled_and_end_when_following() {
    let mut state = State::new(compact_settings(), Vec::new());
    state.update(Event::Resize {
        columns: 100,
        rows: 14,
    });
    state.update(opened("s1"));
    let words =
        "alpha beta gamma delta epsilon zeta eta theta iota kappa lambda mu nu xi omicron pi";
    let body = (1..=15)
        .map(|n| {
            if n == 6 {
                "Step 4: check the connection state".to_owned()
            } else {
                format!("Step {n}: {words}")
            }
        })
        .collect::<Vec<_>>()
        .join("\n\n");
    state.update(update("s1", agent_chunk(None, &body)));

    // Following: resize from 30 rows to 20 rows keeps last row in view.
    state.update(Event::Resize {
        columns: 100,
        rows: 30,
    });
    state.update(Event::Resize {
        columns: 100,
        rows: 20,
    });
    let rows = transcript_rows(&state, 100, 20);
    assert!(rows.last().unwrap().starts_with("    Step 15:"), "{rows:?}");

    // Scrolled to `Step 4` at width 100, then resized to width 60.
    state.update(Event::Resize {
        columns: 100,
        rows: 14,
    });
    state.update(key("ctrl+home"));
    state.update(key("pagedown"));
    state.update(key("pagedown"));
    assert!(transcript_rows(&state, 100, 14)[0].starts_with("    Step 4"));

    state.update(Event::Resize {
        columns: 60,
        rows: 14,
    });
    assert!(transcript_rows(&state, 60, 14)[0].starts_with("    Step 4"));
}

// Scenario: transcript > Sticky prompt > Long answer
// Scenario: transcript > Sticky prompt > Prompt in view
#[test]
fn sticky_prompt_shows_dim_when_scrolled_off_and_not_when_prompt_is_in_view() {
    let mut short = State::new(compact_settings(), Vec::new());
    short.update(opened("s1"));
    typed(&mut short, "hi");
    short.update(key("enter"));
    short.update(update("s1", agent_chunk(None, "ok")));
    let short_rows = transcript_rows(&short, 40, 10);
    assert_eq!(
        short_rows.iter().filter(|r| *r == " »  hi").count(),
        1,
        "shown once when in view"
    );

    let mut long = State::new(compact_settings(), Vec::new());
    long.update(opened("s1"));
    typed(&mut long, "explain the port race");
    long.update(key("enter"));
    let answer = (1..=20)
        .map(|n| format!("paragraph {n}"))
        .collect::<Vec<_>>()
        .join("\n\n");
    long.update(update("s1", agent_chunk(None, &answer)));

    let terminal = draw(&long, 40, 12);
    let buf = terminal.backend().buffer();
    assert_eq!(row_text(buf, 0).trim_end(), " »  explain the port race");
    assert!(buf[(4, 0)].modifier.contains(Modifier::DIM));
    assert_eq!(buf[(4, 0)].bg, Color::DarkGray);
}

// Scenario: transcript > Notes > Note kinds
#[test]
fn notes_show_kind_marks_dim_information_and_ascii_forms() {
    let mut state = State::new(compact_settings(), Vec::new());
    state.update(opened("s1"));
    for kind in [NoteKind::Information, NoteKind::Warning, NoteKind::Error] {
        state.update(update(
            "s1",
            SessionUpdate::Note(Note {
                kind,
                text: "Port 8080 is busy".into(),
            }),
        ));
    }

    let terminal = draw(&state, 40, 10);
    let buf = terminal.backend().buffer();
    assert_snapshot!(terminal.backend(), @r#"
    " ·  Port 8080 is busy                   "
    " !  Port 8080 is busy                   "
    " ✗  Port 8080 is busy                   "
    "                                        "
    "                                        "
    "                                        "
    "────────────────────────────────────────"
    " »                                    ⏎ "
    "────────────────────────────────────────"
    " Enter send  F3 select  ? keys          "
    "#);
    assert!(buf[(4, 0)].modifier.contains(Modifier::DIM));

    let mut ascii_settings = compact_settings();
    ascii_settings.ui.ascii = true;
    let mut ascii_state = State::new(ascii_settings, Vec::new());
    ascii_state.update(opened("s1"));
    for kind in [NoteKind::Information, NoteKind::Warning, NoteKind::Error] {
        ascii_state.update(update(
            "s1",
            SessionUpdate::Note(Note {
                kind,
                text: "Port 8080 is busy".into(),
            }),
        ));
    }
    assert_eq!(
        &transcript_rows(&ascii_state, 40, 10)[..3],
        [
            " -  Port 8080 is busy",
            " !  Port 8080 is busy",
            " x  Port 8080 is busy"
        ]
    );
}

// Scenario: transcript > Space between items > Message, two tool calls, message
#[test]
fn spacing_leaves_one_empty_row_around_messages_and_two_touching_tool_rows() {
    let mut state = State::new(compact_settings(), Vec::new());
    state.update(opened("s1"));
    state.update(update("s1", agent_chunk(None, "First")));
    // Two tool calls of kind `other` with no content: two tool rows that touch.
    for id in ["t1", "t2"] {
        state.update(update(
            "s1",
            SessionUpdate::ToolCall(Box::new(ToolCallUpdate {
                id: ToolCallId::from(id),
                title: Field::Value(format!("Work {id}")),
                kind: Field::Value(lott_core::model::ToolKind::Other),
                status: Field::Value(ToolStatus::Completed),
                ..ToolCallUpdate::default()
            })),
        ));
    }
    state.update(update("s1", agent_chunk(None, "Last")));

    let terminal = draw(&state, 40, 11);
    assert_snapshot!(terminal.backend(), @r#"
    " ◇  First                               "
    "                                        "
    " •  Work t1                           ✓ "
    " •  Work t2                           ✓ "
    "                                        "
    " ◇  Last                                "
    "                                        "
    "────────────────────────────────────────"
    " »                                    ⏎ "
    "────────────────────────────────────────"
    " Enter send  F3 select  ? keys          "
    "#);
}

// Scenario: transcript > Empty session > New session
// Scenario: transcript > Empty session > First item
#[test]
fn empty_session_shows_hint_until_first_item_arrives() {
    let mut state = State::new(compact_settings(), Vec::new());
    state.update(opened("s1"));

    let empty = draw(&state, 40, 11);
    assert_snapshot!(empty.backend(), @r#"
    " ◇  lott 0.1.0                          "
    "                                        "
    "    Write a request. The conversation   "
    "    comes first; select an item with F3 "
    "    to see all its detail.              "
    "                                        "
    "    Connecting                          "
    "────────────────────────────────────────"
    " »                                    ⏎ "
    "────────────────────────────────────────"
    " Enter send  ? keys  / commands         "
    "#);

    typed(&mut state, "hello");
    state.update(key("enter"));
    let rows = transcript_rows(&state, 40, 10);
    assert_eq!(rows[1], " »  hello");
    assert!(rows.iter().all(|r| !r.contains("Type a prompt")));
}

// Scenario: transcript > Session that loads > End of a load
#[test]
fn session_load_shows_end_and_no_new_indicator_on_completion() {
    let mut state = State::new(compact_settings(), Vec::new());
    state.update(Event::Resize {
        columns: 60,
        rows: 24,
    });
    state.update(opened("s1"));
    state.update(session_event(SessionEvent::LoadStarted { id: "s1".into() }));
    for i in 1..=150 {
        state.update(replayed(
            "s1",
            agent_chunk(Some(&format!("m{i}")), &format!("item {i}")),
        ));
    }
    state.update(key("pageup"));
    for i in 151..=300 {
        state.update(replayed(
            "s1",
            agent_chunk(Some(&format!("m{i}")), &format!("item {i}")),
        ));
    }
    assert!(
        transcript_rows(&state, 60, 24)
            .iter()
            .all(|r| !r.contains("new"))
    );

    state.update(session_event(SessionEvent::Loaded { id: "s1".into() }));
    let rows = transcript_rows(&state, 60, 24);
    assert_eq!(rows.last().unwrap(), " ◇  item 300");
    assert!(rows.iter().all(|r| !r.contains("new")));
}

// Scenario: transcript > Draw only what changed > One chunk in a long timeline
#[test]
fn one_chunk_in_10000_item_timeline_writes_fewer_than_two_screens_of_bytes() {
    use std::io::{self, Write};
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[derive(Clone, Default)]
    struct CountingWriter(Arc<AtomicUsize>);

    impl Write for CountingWriter {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            self.0.fetch_add(buf.len(), Ordering::Relaxed);
            Ok(buf.len())
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    let mut state = State::new(compact_settings(), Vec::new());
    state.update(Event::Resize {
        columns: 80,
        rows: 24,
    });
    state.update(opened("s1"));
    for i in 0..10_000 {
        state.update(update(
            "s1",
            agent_chunk(Some(&format!("m{i}")), &format!("message {i}")),
        ));
    }

    let counter = CountingWriter::default();
    let backend = CrosstermBackend::new(counter.clone());
    let mut terminal = Terminal::with_options(
        backend,
        ratatui::TerminalOptions {
            viewport: ratatui::Viewport::Fixed(ratatui::layout::Rect::new(0, 0, 80, 24)),
        },
    )
    .unwrap();
    let mut painter = Painter::default();
    painter.draw(&mut terminal, &state).unwrap();

    // Reset byte count after the initial draw, then stream one chunk `x`.
    counter.0.store(0, Ordering::Relaxed);
    state.update(update("s1", agent_chunk(Some("m9999"), "x")));
    painter.draw(&mut terminal, &state).unwrap();

    let bytes_written = counter.0.load(Ordering::Relaxed);
    assert!(
        bytes_written > 0 && bytes_written < 3840,
        "expected 1..3840 bytes, got {bytes_written}"
    );
    assert_eq!(
        transcript_rows(&state, 80, 24).last().unwrap(),
        " ◇  message 9999x"
    );
}

#[test]
fn agent_text_in_transcript_passes_through_content_safety_clean_functions() {
    let mut state = State::new(compact_settings(), Vec::new());
    state.update(opened("s1"));
    state.update(update(
        "s1",
        agent_chunk(
            None,
            "esc:\u{001b}[2J c1:\u{009b} cr:safe\revil zwsp:pass\u{200b}word [link](https://exa\u{202e}mple.com)",
        ),
    ));

    let row = &transcript_rows(&state, 120, 10)[0];
    assert!(!row.contains('\u{001b}'));
    assert!(!row.contains('\u{009b}'));
    assert!(!row.contains('\r'));
    assert!(!row.contains('\u{200b}'));
    assert!(!row.contains('\u{202e}'));
    assert!(row.contains("esc:\u{fffd}[2J"));
    assert!(row.contains("c1:\u{fffd}"));
    assert!(row.contains("cr:safeevil"));
    assert!(row.contains("zwsp:password"));
    assert!(row.contains("link (https://exa<U+202E>mple.com)"));
}

// Scenario: transcript > Notices from the agent > Warning notice
#[test]
fn warning_notice_renders_with_bold_title_description_below_and_no_dialog() {
    let mut state = State::new(compact_settings(), Vec::new());
    state.update(opened("s1"));
    state.update(update(
        "s1",
        SessionUpdate::Notice(Notice {
            severity: Severity::Warning,
            title: "Rate limit near".into(),
            description: Some("80% of the hour is used".into()),
        }),
    ));

    let terminal = draw(&state, 40, 10);
    let buf = terminal.backend().buffer();
    assert_snapshot!(terminal.backend(), @r#"
    " !  Rate limit near                     "
    "    80% of the hour is used             "
    "                                        "
    "                                        "
    "                                        "
    "                                        "
    "────────────────────────────────────────"
    " »                                    ⏎ "
    "────────────────────────────────────────"
    " Enter send  F3 select  ? keys          "
    "#);
    assert_eq!(buf[(1, 0)].fg, Color::Yellow);
    for x in 4..(4 + "Rate limit near".len() as u16) {
        assert!(
            buf[(x, 0)].modifier.contains(Modifier::BOLD),
            "expected bold on title cell {x}"
        );
    }
    assert!(!buf[(4, 1)].modifier.contains(Modifier::BOLD));
    assert!(state.views().dialog().is_none());
}

// Scenario: transcript > Notices from the agent > Unknown severity and Markdown marks
#[test]
fn unknown_severity_notice_renders_info_mark_and_plain_text_without_markdown() {
    let mut state = State::new(compact_settings(), Vec::new());
    state.update(opened("s1"));
    state.update(update(
        "s1",
        SessionUpdate::Notice(Notice {
            severity: Severity::Unknown("debug".into()),
            title: "**x**".into(),
            description: Some("keep **stars** and `ticks`".into()),
        }),
    ));

    let terminal = draw(&state, 40, 10);
    let buf = terminal.backend().buffer();
    assert_eq!(row_text(buf, 0).trim_end(), " ·  **x**");
    assert_eq!(
        row_text(buf, 1).trim_end(),
        "    keep **stars** and `ticks`"
    );
    assert_eq!(buf[(1, 0)].fg, Color::Blue);
    assert!(buf[(4, 0)].modifier.contains(Modifier::BOLD));

    let mut ascii_settings = compact_settings();
    ascii_settings.ui.ascii = true;
    let mut ascii_state = State::new(ascii_settings, Vec::new());
    ascii_state.update(opened("s1"));
    ascii_state.update(update(
        "s1",
        SessionUpdate::Notice(Notice {
            severity: Severity::Unknown("debug".into()),
            title: "**x**".into(),
            description: None,
        }),
    ));
    assert_eq!(transcript_rows(&ascii_state, 40, 10)[0], " -  **x**");
}

// Scenario: transcript > Notices from the agent > Error notice during a turn
#[test]
fn error_notice_during_running_turn_keeps_running_activity_and_shows_error_mark() {
    let mut state = State::new(compact_settings(), Vec::new());
    state.update(opened("s1"));
    state.update(running("s1"));
    state.update(update(
        "s1",
        SessionUpdate::Notice(Notice {
            severity: Severity::Error,
            title: "Upstream fault".into(),
            description: None,
        }),
    ));

    assert_eq!(state.visible().unwrap().activity(), Activity::Running);
    let terminal = draw(&state, 40, 10);
    let buf = terminal.backend().buffer();
    assert_eq!(row_text(buf, 0).trim_end(), " ✗  Upstream fault");
    assert_eq!(buf[(1, 0)].fg, Color::Red);
    assert!(buf[(4, 0)].modifier.contains(Modifier::BOLD));
    assert!(row_text(buf, 5).contains("Working"));
}

// Scenario: transcript > Notices are not history > Session opened again
#[test]
fn session_reloaded_without_notice_in_replay_clears_notice_from_screen() {
    let mut state = State::new(compact_settings(), Vec::new());
    state.update(opened("s1"));
    state.update(update(
        "s1",
        SessionUpdate::Notice(Notice {
            severity: Severity::Warning,
            title: "Rate limit near".into(),
            description: None,
        }),
    ));
    assert_eq!(transcript_rows(&state, 40, 10)[0], " !  Rate limit near");

    state.update(opened("s1"));
    state.update(session_event(SessionEvent::LoadStarted { id: "s1".into() }));
    state.update(replayed("s1", agent_chunk(Some("m1"), "Replayed")));
    state.update(session_event(SessionEvent::Loaded { id: "s1".into() }));

    let rows = transcript_rows(&state, 40, 10);
    assert_eq!(rows[0], " ◇  Replayed");
    assert!(rows.iter().all(|r| !r.contains("Rate limit")));
}

// Scenario: transcript > Compaction items > Compaction table
#[test]
fn compaction_items_render_every_row_of_the_compaction_table_and_animate_spinner() {
    let t0 = Instant::now();
    let mut state = State::new(compact_settings(), Vec::new());
    state.update_at(opened("s1"), t0);
    let statuses = [
        ("c1", CompactionStatus::InProgress, None),
        ("c2", CompactionStatus::Completed, None),
        ("c3", CompactionStatus::Failed, Some("too large")),
        ("c4", CompactionStatus::Failed, None),
        ("c5", CompactionStatus::Cancelled, None),
        ("c6", CompactionStatus::Unknown("archived".into()), None),
    ];
    for (id, status, error) in statuses {
        state.update_at(
            update(
                "s1",
                SessionUpdate::Compaction(CompactionUpdate {
                    id: id.into(),
                    status: Field::Value(status),
                    summary: Field::Keep,
                    error: error.map_or(Field::Keep, |e| Field::Value(e.into())),
                }),
            ),
            t0,
        );
    }

    let mut terminal = Terminal::new(TestBackend::new(40, 18)).unwrap();
    terminal
        .draw(|frame| lott_tui::view_at(&state, frame, t0))
        .unwrap();
    assert_snapshot!(terminal.backend(), @r#"
    "    ⠋ Compacting context                "
    "                                        "
    "    Context compacted                   "
    "                                        "
    "    Compaction failed: too large        "
    "                                        "
    "    Compaction failed                   "
    "                                        "
    "    Compaction cancelled                "
    "                                        "
    "    ⠋ Compacting context                "
    "                                        "
    "                                        "
    "                                        "
    "────────────────────────────────────────"
    " »                                    ⏎ "
    "────────────────────────────────────────"
    " Enter send  F3 select  ? keys          "
    "#);

    // Spinner advances on the next frame for both `in_progress` and unknown status.
    terminal
        .draw(|frame| lott_tui::view_at(&state, frame, t0 + SPINNER_FRAME))
        .unwrap();
    let buf = terminal.backend().buffer();
    assert_eq!(row_text(buf, 0).trim_end(), "    ⠙ Compacting context");
    assert_eq!(row_text(buf, 10).trim_end(), "    ⠙ Compacting context");
    assert_eq!(buf[(4, 4)].fg, Color::Red);
}

// Scenario: transcript > Compaction items > Summary in chunks and then replaced
#[test]
fn compaction_summary_folds_when_compact_and_renders_markdown_when_open() {
    let mut state = State::new(compact_settings(), Vec::new());
    state.update(opened("s1"));
    state.update(update(
        "s1",
        SessionUpdate::CompactionSummaryChunk {
            id: "c1".into(),
            block: ContentBlock::Text("one".into()),
        },
    ));
    state.update(update(
        "s1",
        SessionUpdate::CompactionSummaryChunk {
            id: "c1".into(),
            block: ContentBlock::Text("two".into()),
        },
    ));
    state.update(update(
        "s1",
        SessionUpdate::Compaction(CompactionUpdate {
            id: "c1".into(),
            status: Field::Value(CompactionStatus::Completed),
            summary: Field::Value(vec![ContentBlock::Text("**final**".into())]),
            error: Field::Keep,
        }),
    ));

    let folded = draw(&state, 40, 10);
    assert_snapshot!(folded.backend(), @r#"
    "    Context compacted                   "
    "    ▸ Summary (1 line)                  "
    "                                        "
    "                                        "
    "                                        "
    "                                        "
    "────────────────────────────────────────"
    " »                                    ⏎ "
    "────────────────────────────────────────"
    " Enter send  F3 select  ? keys          "
    "#);

    // Open the summary with `Ctrl+O`: shows Markdown `final` in bold and not `one`.
    state.update(key("ctrl+o"));
    let open = draw(&state, 40, 10);
    let buf = open.backend().buffer();
    assert_eq!(row_text(buf, 0).trim_end(), "    Context compacted");
    assert_eq!(row_text(buf, 1).trim_end(), "    ▾ Summary (1 line)");
    assert_eq!(row_text(buf, 2).trim_end(), "    final");
    assert!(buf[(4, 2)].modifier.contains(Modifier::BOLD));
    let open_rows = transcript_rows(&state, 40, 10);
    assert!(
        open_rows
            .iter()
            .all(|row| !row.contains("one") && !row.contains("two"))
    );

    // ASCII mode uses `>` and `v` for folded/open summary blocks.
    let mut ascii_settings = compact_settings();
    ascii_settings.ui.ascii = true;
    let mut ascii = State::new(ascii_settings, Vec::new());
    ascii.update(opened("s1"));
    ascii.update(update(
        "s1",
        SessionUpdate::Compaction(CompactionUpdate {
            id: "c1".into(),
            status: Field::Value(CompactionStatus::Completed),
            summary: Field::Value(vec![ContentBlock::Text("line 1\nline 2".into())]),
            error: Field::Keep,
        }),
    ));
    assert_eq!(
        &transcript_rows(&ascii, 40, 10)[..2],
        ["    Context compacted", "    > Summary (2 lines)"]
    );
    ascii.update(key("ctrl+o"));
    assert_eq!(
        &transcript_rows(&ascii, 40, 10)[..2],
        ["    Context compacted", "    v Summary (2 lines)"]
    );
}

// Scenario: transcript > Compaction items > Earlier items stay
#[test]
fn compaction_keeps_ten_earlier_items_on_screen_and_shows_after_them() {
    let mut state = State::new(compact_settings(), Vec::new());
    state.update(opened("s1"));
    for i in 1..=10 {
        state.update(update(
            "s1",
            SessionUpdate::Note(Note {
                kind: NoteKind::Information,
                text: format!("note {i}"),
            }),
        ));
    }
    state.update(update(
        "s1",
        SessionUpdate::Compaction(CompactionUpdate {
            id: "c1".into(),
            status: Field::Value(CompactionStatus::Completed),
            summary: Field::Keep,
            error: Field::Keep,
        }),
    ));

    let rows = transcript_rows(&state, 40, 18);
    for i in 1..=10 {
        assert_eq!(rows[i - 1], format!(" ·  note {i}"));
    }
    assert_eq!(rows[10], "");
    assert_eq!(rows[11], "    Context compacted");
}

/// A state with folded thoughts, the setting that these tests check.
fn folded_thoughts() -> State {
    let mut settings = compact_settings();
    settings.transcript.thoughts = lott_core::settings::Thoughts::Folded;
    State::new(settings, Vec::new())
}

// ---- The identity of the transcript: the planes, the gutter, the roles. ----

/// A session with the custom theme `rgb` at the depth `truecolor`.
fn rgb_with(edit: impl FnOnce(&mut Settings)) -> State {
    let mut settings = compact_settings();
    settings.ui.theme = Some(rgb_theme::NAME.into());
    settings.ui.colors = lott_core::settings::Colors::TrueColor;
    settings.ui.animations = false;
    edit(&mut settings);
    let mut state = State::new(settings, Vec::new());
    state.set_theme_files(vec![rgb_theme::file()]);
    state.update(opened("s1"));
    state
}

const CANVAS: Color = Color::Rgb(0x11, 0x12, 0x14);
const USER_BACKGROUND: Color = Color::Rgb(0x1f, 0x22, 0x27);
const THOUGHT_BACKGROUND: Color = Color::Rgb(0x18, 0x19, 0x1c);
const TEXT: Color = Color::Rgb(0xe4, 0xe6, 0xe9);
const STRONG: Color = Color::Rgb(0xff, 0xff, 0xff);
const DIM: Color = Color::Rgb(0x90, 0x95, 0x9d);
const JADE: Color = Color::Rgb(0x3f, 0xd6, 0xa0);

// Scenario: transcript > Look of a user message > Plane as wide as the text
#[test]
fn the_plane_of_a_user_message_covers_column_0_to_the_last_column() {
    let mut state = State::new(compact_settings(), Vec::new());
    state.update(opened("s1"));
    typed(&mut state, "hi");
    state.update(key("enter"));

    let terminal = draw(&state, 80, 12);
    let buffer = terminal.backend().buffer();
    for x in 0..=79 {
        assert_eq!(
            buffer[(x, 1)].bg,
            Color::DarkGray,
            "user_background, column {x}"
        );
    }
}

// Scenario: transcript > Look of a user message > Plane under each row of a wrapped message
#[test]
fn the_plane_is_under_each_row_of_a_wrapped_message() {
    let mut state = State::new(compact_settings(), Vec::new());
    state.update(opened("s1"));
    // At 52 columns the text column has 47 cells, and the prompt wraps to two rows.
    state
        .set_wall_time(SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(14 * 3600 + 2 * 60));
    typed(
        &mut state,
        "refactor the parser so that it reports the column of each error",
    );
    state.update(key("enter"));

    let terminal = draw(&state, 52, 12);
    let buffer = terminal.backend().buffer();
    let rows = transcript_rows(&state, 52, 12);
    assert!(rows[1].starts_with(" »  refactor the parser"), "{rows:#?}");
    assert!(rows[2].starts_with("    "), "{rows:#?}");
    assert!(rows[2].trim().chars().count() < 47, "{rows:#?}");
    for y in [1, 2] {
        for x in 0..=51 {
            assert_eq!(buffer[(x, y)].bg, Color::DarkGray, "({x}, {y})");
        }
    }
}

// Scenario: transcript > Look of a user message > Block at the smallest screen
#[test]
fn the_block_fits_the_smallest_screen() {
    let mut state = State::new(compact_settings(), Vec::new());
    state.update(opened("s1"));
    typed(&mut state, "fix");
    state.update(key("enter"));

    let terminal = draw(&state, 40, 10);
    let buffer = terminal.backend().buffer();
    let rows = transcript_rows(&state, 40, 10);
    assert_eq!(rows[1], " »  fix");
    for x in 0..=39 {
        assert_eq!(buffer[(x, 1)].bg, Color::DarkGray, "column {x}");
    }
}

// Scenario: transcript > Half rows of a user message > Block at 60 columns
#[test]
fn the_block_at_60_columns_matches_the_sketch() {
    let mut state = State::new(compact_settings(), Vec::new());
    state.update(opened("s1"));
    state
        .set_wall_time(SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(14 * 3600 + 2 * 60));
    typed(
        &mut state,
        "refactor the parser so that it reports the column of each error",
    );
    state.update(key("enter"));

    let rows = transcript_rows(&state, 60, 14);
    let sketch = [
        "▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄",
        " »  refactor the parser so that it reports the        14:02",
        "    column of each error",
        "▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀",
    ];
    assert_eq!(&rows[..4], sketch);
    let terminal = draw(&state, 60, 14);
    let buffer = terminal.backend().buffer();
    for y in [1, 2] {
        for x in 0..=59 {
            assert_eq!(buffer[(x, y)].bg, Color::DarkGray, "({x}, {y})");
        }
    }
}

// Scenario: transcript > Half rows of a user message > Half rows at the smallest screen
#[test]
fn the_half_rows_fit_the_smallest_screen() {
    let mut state = State::new(compact_settings(), Vec::new());
    state.update(opened("s1"));
    typed(&mut state, "fix");
    state.update(key("enter"));

    let terminal = draw(&state, 40, 10);
    let buffer = terminal.backend().buffer();
    for (y, glyph) in [(0, "▄"), (2, "▀")] {
        for x in 0..=39 {
            assert_eq!(buffer[(x, y)].symbol(), glyph, "({x}, {y})");
        }
    }
}

// Scenario: transcript > Space between items > User message between two agent messages
#[test]
fn the_half_rows_take_the_place_of_the_empty_rows() {
    let mut state = State::new(compact_settings(), Vec::new());
    state.update(opened("s1"));
    state.update(update("s1", agent_chunk(None, "a")));
    state.update(update("s1", user_chunk(None, "b")));
    state.update(update("s1", agent_chunk(None, "c")));

    let rows = transcript_rows(&state, 40, 12);
    assert_eq!(
        &rows[..5],
        [
            " ◇  a",
            lower_half(40).as_str(),
            " »  b",
            upper_half(40).as_str(),
            " ◇  c"
        ]
    );
}

// Scenario: transcript > Space between items > User message after a body
#[test]
fn the_half_row_follows_a_body_with_no_empty_row() {
    let mut state = State::new(compact_settings(), Vec::new());
    state.update(opened("s1"));
    state.update(update(
        "s1",
        SessionUpdate::ToolCall(Box::new(ToolCallUpdate {
            id: ToolCallId::from("t1"),
            title: Field::Value("Run rm".into()),
            kind: Field::Value(lott_core::model::ToolKind::Execute),
            status: Field::Value(ToolStatus::Failed),
            content: Field::Value(vec![lott_core::model::ToolContent::Content(
                ContentBlock::Text("Permission denied: rm".into()),
            )]),
            ..ToolCallUpdate::default()
        })),
    ));
    state.update(update("s1", user_chunk(None, "retry")));

    let rows = transcript_rows(&state, 60, 14);
    let body = rows
        .iter()
        .position(|row| row.trim() == "Permission denied: rm")
        .unwrap_or_else(|| panic!("no body: {rows:#?}"));
    assert_eq!(rows[body + 1], lower_half(60), "{rows:#?}");
    assert_eq!(rows[body + 2], " »  retry", "{rows:#?}");
}

// Scenario: transcript > Thought modes > Shown thought
#[test]
fn the_card_of_a_thought_is_a_plane_as_wide_as_its_widest_row() {
    let mut state = rgb_with(|settings| settings.transcript.thoughts = Thoughts::Shown);
    state.update(update("s1", thought_chunk(None, "one\n\nthree words")));

    let terminal = draw(&state, 80, 12);
    let buffer = terminal.backend().buffer();
    // The widest row has 11 cells: the card is columns 3 to 15, on each row of the text.
    for y in [0, 2] {
        for x in 3..=15 {
            assert_eq!(buffer[(x, y)].bg, THOUGHT_BACKGROUND, "({x}, {y})");
        }
        for x in [2, 16, 40] {
            assert_eq!(buffer[(x, y)].bg, CANVAS, "outside the card ({x}, {y})");
        }
    }
    // The thought has the italic style of its role.
    assert!(buffer[(4, 0)].modifier.contains(Modifier::ITALIC));
}

// Scenario: tool-calls > Row of a tool call > Row with two facts
#[test]
fn a_tool_row_ends_with_the_status_icon_and_the_duration_at_the_right_edge() {
    let mut settings = compact_settings();
    settings.ui.animations = false;
    settings.transcript.detail = Detail::Full;
    let mut state = State::new(settings, Vec::new());
    state.update(opened("s1"));
    let base = Instant::now();
    let edit = |status, time| {
        update(
            "s1",
            SessionUpdate::ToolCall(Box::new(ToolCallUpdate {
                id: ToolCallId::from("t1"),
                title: Field::Value("Edit src/main.rs".into()),
                kind: Field::Value(lott_core::model::ToolKind::Edit),
                status: Field::Value(status),
                content: if time {
                    Field::Value(vec![lott_core::model::ToolContent::Diff(
                        lott_core::model::Diff {
                            path: "/work/src/main.rs".into(),
                            old_text: Some("a\nb\nc\nd".into()),
                            new_text: "a\nB\nx\ny\nd".into(),
                        },
                    )])
                } else {
                    Field::Keep
                },
                ..ToolCallUpdate::default()
            })),
        )
    };
    state.update_at(edit(ToolStatus::InProgress, true), base);
    state.update_at(
        edit(ToolStatus::Completed, false),
        base + std::time::Duration::from_millis(2100),
    );

    let terminal = draw(&state, 80, 24);
    let row = row_text(terminal.backend().buffer(), 0);
    assert!(row.starts_with(" ✎  Edit src/main.rs · +3 −2"), "{row:?}");
    // The fact ends in column 78, and column 79 stays empty.
    let cells: Vec<char> = row.chars().collect();
    assert_eq!(cells[73..79].iter().collect::<String>(), "✓ 2.1s");
    assert_eq!(cells[79], ' ');
}

// Scenario: tool-calls > Row of a tool call > Row with no fact
#[test]
fn a_tool_row_with_no_fact_ends_with_only_the_status_icon() {
    let mut state = State::new(compact_settings(), Vec::new());
    state.update(opened("s1"));
    let base = Instant::now();
    let call = |status| {
        update(
            "s1",
            SessionUpdate::ToolCall(Box::new(ToolCallUpdate {
                id: ToolCallId::from("t1"),
                title: Field::Value("Run ls".into()),
                kind: Field::Value(lott_core::model::ToolKind::Execute),
                status: Field::Value(status),
                ..ToolCallUpdate::default()
            })),
        )
    };
    state.update_at(call(ToolStatus::InProgress), base);
    state.update_at(
        call(ToolStatus::Completed),
        base + std::time::Duration::from_millis(200),
    );

    let terminal = draw(&state, 80, 12);
    let row = row_text(terminal.backend().buffer(), 0);
    assert!(row.starts_with(" ▷  Run ls "), "{row:?}");
    // A duration under 1 second does not show.
    let cells: Vec<char> = row.chars().collect();
    assert_eq!(cells[78], '✓');
    assert_eq!(cells[79], ' ');
    assert_eq!(row.trim_end().chars().count(), 79);
    assert_eq!(row.matches("Run ls").count(), 1, "no fact: {row:?}");
}

// Requirement: transcript > Gutter of each item: the icon form `nerd`.
#[test]
fn the_gutter_shows_the_nerd_font_icons_with_ui_icons_nerd() {
    let mut settings = compact_settings();
    settings.ui.icons = lott_core::settings::Icons::Nerd;
    let mut state = State::new(settings, Vec::new());
    state.update(opened("s1"));
    typed(&mut state, "hi");
    state.update(key("enter"));
    state.update(update("s1", agent_chunk(None, "ok")));

    let terminal = draw(&state, 40, 10);
    let buffer = terminal.backend().buffer();
    assert_eq!(buffer[(1, 1)].symbol(), "\u{F0013}", "the user icon");
    assert_eq!(buffer[(1, 3)].symbol(), "\u{F167A}", "the agent icon");
}

// Requirement: transcript > Gutter of each item: each glyph has an ASCII form.
#[test]
fn the_gutter_shows_only_ascii_with_ui_ascii() {
    let mut settings = compact_settings();
    settings.ui.ascii = true;
    let mut state = State::new(settings, Vec::new());
    state.update(opened("s1"));
    typed(&mut state, "hi");
    state.update(key("enter"));
    state.update(update("s1", thought_chunk(None, "plan")));
    state.update(update("s1", agent_chunk(None, "ok")));
    state.update(update(
        "s1",
        SessionUpdate::ToolCall(Box::new(ToolCallUpdate {
            id: ToolCallId::from("t1"),
            title: Field::Value("Run".into()),
            kind: Field::Value(lott_core::model::ToolKind::Execute),
            status: Field::Value(ToolStatus::Failed),
            ..ToolCallUpdate::default()
        })),
    ));

    let terminal = draw(&state, 40, 14);
    let rows = transcript_rows(&state, 40, 14);
    // In ASCII the half rows of the user message are empty rows.
    assert_eq!(rows[0], "");
    assert_eq!(rows[1], " >  hi");
    assert_eq!(rows[2], "");
    assert_eq!(rows[3], " :  Thought - plan");
    assert_eq!(rows[5], " ~  ok");
    assert_eq!(rows[7], format!(" $  Run{}x", " ".repeat(31)));
    let buffer = terminal.backend().buffer();
    for y in 0..9 {
        assert!(row_text(buffer, y).is_ascii(), "{:?}", row_text(buffer, y));
    }
}

// Requirement: themes > Colour roles: each style of the transcript comes from a role.
#[test]
fn each_part_of_the_transcript_takes_its_colour_from_its_role() {
    let mut state = rgb_with(|settings| settings.transcript.detail = Detail::Full);
    typed(&mut state, "hi");
    state.update(key("enter"));
    state.update(update("s1", thought_chunk(None, "plan")));
    state.update(update("s1", agent_chunk(None, "answer")));
    state.update(update(
        "s1",
        SessionUpdate::Note(Note {
            kind: NoteKind::Information,
            text: "information".into(),
        }),
    ));
    state.update(update(
        "s1",
        SessionUpdate::ToolCall(Box::new(ToolCallUpdate {
            id: ToolCallId::from("t1"),
            title: Field::Value("Edit a".into()),
            kind: Field::Value(lott_core::model::ToolKind::Edit),
            status: Field::Value(ToolStatus::Completed),
            content: Field::Value(vec![lott_core::model::ToolContent::Diff(
                lott_core::model::Diff {
                    path: "/work/a.txt".into(),
                    old_text: Some("a".into()),
                    new_text: "b".into(),
                },
            )]),
            ..ToolCallUpdate::default()
        })),
    ));

    let terminal = draw(&state, 80, 24);
    let buffer = terminal.backend().buffer();
    let rows: Vec<String> = (0..24).map(|y| row_text(buffer, y)).collect();
    let at = |needle: &str| {
        let (y, row) = rows
            .iter()
            .enumerate()
            .find(|(_, row)| row.contains(needle))
            .unwrap_or_else(|| panic!("no {needle:?}: {rows:#?}"));
        let x = row[..row.find(needle).unwrap()].chars().count();
        (u16::try_from(x).unwrap(), u16::try_from(y).unwrap())
    };
    let cell = |needle: &str| {
        let (x, y) = at(needle);
        buffer[(x, y)].clone()
    };
    assert_eq!(cell("hi").fg, STRONG, "user");
    assert_eq!(cell("hi").bg, USER_BACKGROUND, "user_background");
    assert_eq!(cell("answer").fg, TEXT, "agent");
    assert_eq!(cell("plan").fg, Color::Rgb(0xbc, 0xc1, 0xc8), "thought");
    assert_eq!(cell("information").fg, DIM, "text_dim");
    assert_eq!(cell("Edit a").fg, DIM, "tool_text");
    assert_eq!(cell("+ b").fg, Color::Rgb(0x9a, 0xe0, 0xad), "diff_added");
    assert_eq!(
        cell("+ b").bg,
        Color::Rgb(0x15, 0x28, 0x1d),
        "diff_added_background"
    );
    assert_eq!(cell("- a").fg, Color::Rgb(0xf5, 0xa3, 0xa3), "diff_removed");
    // The icons have the role of their row.
    let (_, user_row) = at("hi");
    assert_eq!(buffer[(1, user_row)].fg, STRONG, "the user icon");
    let (_, agent_row) = at("answer");
    assert_eq!(buffer[(1, agent_row)].fg, JADE, "the agent icon");
    // The theme gives the styles. No cell of the transcript has a style of its own.
    for y in 0..14 {
        for x in 0..80 {
            assert!(
                !buffer[(x, y)].modifier.contains(Modifier::DIM),
                "no dim style in ({x}, {y})"
            );
        }
    }
}

// Scenario: transcript > Time of a user message > Time on the plane
#[test]
fn the_time_is_on_the_plane() {
    let mut state = State::new(compact_settings(), Vec::new());
    state.update(opened("s1"));
    state
        .set_wall_time(SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(14 * 3600 + 2 * 60));
    typed(&mut state, "fix");
    state.update(key("enter"));

    let terminal = draw(&state, 80, 12);
    let buffer = terminal.backend().buffer();
    let row = row_text(buffer, 1);
    assert_eq!(&row.chars().skip(74).take(5).collect::<String>(), "14:02");
    for x in 74..=78 {
        assert_eq!(buffer[(x, 1)].bg, Color::DarkGray, "column {x}");
    }
    // One column of the plane is after the time.
    assert_eq!(buffer[(79, 1)].symbol(), " ");
    assert_eq!(buffer[(79, 1)].bg, Color::DarkGray);
}

// Scenario: transcript > Attachments in a user message > Attachments on the plane
#[test]
fn the_attachments_are_on_the_plane() {
    let mut state = State::new(compact_settings(), Vec::new());
    state.update(opened("s1"));
    state.update(update(
        "s1",
        SessionUpdate::PromptSent {
            prompt: PromptId(1),
            content: vec![
                ContentBlock::Text("see".into()),
                ContentBlock::ResourceLink {
                    name: "main.rs".into(),
                    title: None,
                    description: None,
                    uri: "file:///work/src/main.rs".into(),
                    size: None,
                    mime_type: None,
                },
            ],
        },
    ));

    let terminal = draw(&state, 80, 12);
    let buffer = terminal.backend().buffer();
    let rows = transcript_rows(&state, 80, 12);
    for (y, text) in [(1, "see"), (2, "@src/main.rs")] {
        assert!(
            rows[y]
                .chars()
                .skip(4)
                .collect::<String>()
                .starts_with(text),
            "{rows:#?}"
        );
        for x in 0..=79 {
            assert_eq!(buffer[(x, y as u16)].bg, Color::DarkGray, "({x}, {y})");
        }
    }
}

// Scenario: transcript > Plane of the sticky prompt > Sticky row on the plane
#[test]
fn the_sticky_row_is_on_the_plane_with_no_half_row() {
    let mut state = State::new(compact_settings(), Vec::new());
    state.update(opened("s1"));
    state
        .set_wall_time(SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(14 * 3600 + 2 * 60));
    typed(&mut state, "explain the port race");
    state.update(key("enter"));
    state.update(update("s1", agent_chunk(None, &long_answer())));

    let terminal = draw(&state, 80, 14);
    let buffer = terminal.backend().buffer();
    let rows = transcript_rows(&state, 80, 14);
    assert_eq!(rows[0], " »  explain the port race");
    assert!(!rows[0].contains("14:02"), "{rows:#?}");
    for x in 0..=79 {
        assert_eq!(buffer[(x, 0)].bg, Color::DarkGray, "column {x}");
    }
    assert!(
        !rows[1].contains('▄') && !rows[1].contains('▀'),
        "{rows:#?}"
    );
}

// Scenario: transcript > Plane of the sticky prompt > Sticky row at the smallest screen
#[test]
fn the_sticky_row_fits_the_smallest_screen() {
    let mut state = State::new(compact_settings(), Vec::new());
    state.update(opened("s1"));
    // The prompt of the scenario has 35 characters, which fit the 35 columns of
    // the text column. One more word makes the row end with `…`.
    typed(&mut state, "explain the port race in the server code");
    state.update(key("enter"));
    state.update(update("s1", agent_chunk(None, &long_answer())));

    let terminal = draw(&state, 40, 10);
    let buffer = terminal.backend().buffer();
    let rows = transcript_rows(&state, 40, 10);
    assert!(
        rows[0].starts_with(" »  explain the port race"),
        "{rows:#?}"
    );
    assert!(rows[0].ends_with('…'), "{rows:#?}");
    // The `…` is in column 38.
    assert_eq!(rows[0].chars().count(), 39, "{rows:#?}");
    for x in 0..=39 {
        assert_eq!(buffer[(x, 0)].bg, Color::DarkGray, "column {x}");
    }
}

/// An answer of twenty paragraphs: more than the transcript shows.
fn long_answer() -> String {
    (1..=20)
        .map(|n| format!("paragraph {n}"))
        .collect::<Vec<_>>()
        .join("\n\n")
}

// ---- The run row of the identity ----

const SUCCESS: Color = Color::Rgb(0x7f, 0xd8, 0x96);
const ERROR: Color = Color::Rgb(0xf5, 0x8a, 0x84);
const AMBER: Color = Color::Rgb(0xff, 0xb0, 0x2e);

fn call_of(id: &str, title: &str, kind: lott_core::model::ToolKind, status: ToolStatus) -> Event {
    update(
        "s1",
        SessionUpdate::ToolCall(Box::new(ToolCallUpdate {
            id: ToolCallId::from(id),
            title: Field::Value(title.into()),
            kind: Field::Value(kind),
            status: Field::Value(status),
            ..ToolCallUpdate::default()
        })),
    )
}

fn waits_for(id: &str, call: &str) -> Event {
    update(
        "s1",
        SessionUpdate::RequestWaiting(PendingRequest {
            id: id.into(),
            kind: RequestKind::Permission {
                tool_call: Some(call.into()),
                options: Vec::new(),
                details: None,
            },
        }),
    )
}

/// The column of the first cell of the row `y` that holds `symbol`.
fn column_of(buffer: &Buffer, y: u16, symbol: &str) -> u16 {
    (0..buffer.area.width)
        .find(|&x| buffer[(x, y)].symbol() == symbol)
        .unwrap_or_else(|| panic!("no {symbol:?} in {:?}", row_text(buffer, y)))
}

// Requirement: tool-calls > Explored row: the Explored icon in column 1, the words from column 4.
// Requirement: themes > Colour roles: the style of an Explored row comes from a role.
#[test]
fn a_folded_explored_row_takes_its_styles_from_the_roles_gutter_tool_text_and_success() {
    let mut state = rgb_with(|_| {});
    state.update(call_of(
        "a",
        "Read a",
        lott_core::model::ToolKind::Read,
        ToolStatus::Completed,
    ));
    state.update(call_of(
        "b",
        "Read b",
        lott_core::model::ToolKind::Read,
        ToolStatus::Completed,
    ));
    let terminal = draw(&state, 80, 12);
    let buffer = terminal.backend().buffer();
    assert_eq!(buffer[(0, 0)].symbol(), " ", "no bar: no request waits");
    assert_eq!(buffer[(1, 0)].symbol(), "⌕");
    assert_eq!(buffer[(1, 0)].fg, DIM, "gutter");
    assert!(row_text(buffer, 0).starts_with(" ⌕  Explored 2 files"));
    assert_eq!(buffer[(4, 0)].fg, DIM, "tool_text");
    let at = column_of(buffer, 0, "✓");
    assert_eq!(buffer[(at, 0)].fg, SUCCESS, "success");
    assert_eq!(buffer[(at + 1, 0)].symbol(), " ", "column 79 stays empty");
}

// Scenario: tool-calls > Status of an Explored row > Status table
#[test]
fn a_failed_explored_row_has_the_failed_icon_with_the_role_error() {
    let mut state = rgb_with(|_| {});
    state.update(call_of(
        "a",
        "Read a",
        lott_core::model::ToolKind::Read,
        ToolStatus::Failed,
    ));
    let terminal = draw(&state, 80, 12);
    let buffer = terminal.backend().buffer();
    let at = column_of(buffer, 0, "✗");
    assert_eq!(buffer[(at, 0)].fg, ERROR);
}

// Requirement: tool-calls > Words of an Explored row: `Exploring` in the role `text` while a tool call is open.
#[test]
fn an_explored_row_that_works_has_its_words_in_the_role_text_and_the_accent_mark() {
    let mut state = rgb_with(|_| {});
    state.update(call_of(
        "a",
        "Read a",
        lott_core::model::ToolKind::Read,
        ToolStatus::InProgress,
    ));
    let terminal = draw(&state, 80, 12);
    let buffer = terminal.backend().buffer();
    assert!(row_text(buffer, 0).starts_with(" ⌕  Exploring Read a"));
    assert_eq!(buffer[(4, 0)].fg, TEXT, "the open words have the role text");
    let at = column_of(buffer, 0, "●");
    assert_eq!(buffer[(at, 0)].fg, JADE, "accent");
}

// Scenario: tool-calls > Tool row that waits for the user > Waiting tool row
#[test]
fn a_tool_row_that_waits_has_the_bar_and_the_words_in_the_role_attention() {
    let mut state = rgb_with(|_| {});
    state.update(call_of(
        "a",
        "Edit a",
        lott_core::model::ToolKind::Edit,
        ToolStatus::Pending,
    ));
    state.update(waits_for("r1", "a"));
    let terminal = draw(&state, 80, 24);
    let buffer = terminal.backend().buffer();
    assert_eq!(buffer[(0, 0)].symbol(), "▌");
    assert_eq!(buffer[(0, 0)].fg, AMBER, "attention");
    let row = row_text(buffer, 0);
    assert!(row.trim_end().ends_with("○ waits for you"), "{row:?}");
    let at = column_of(buffer, 0, "○");
    assert_eq!(buffer[(at, 0)].fg, AMBER);
    assert_eq!(buffer[(at + 3, 0)].fg, AMBER, "the words `waits for you`");
}

// Requirement: tool-calls > Opened Explored row: the open item icon in column 1, and the child rows.
#[test]
fn an_opened_explored_row_has_the_open_icon_in_the_accent_and_the_child_row_has_no_hairline() {
    let mut state = rgb_with(|settings| settings.transcript.detail = Detail::Full);
    state.update(call_of(
        "a",
        "Read a",
        lott_core::model::ToolKind::Read,
        ToolStatus::Completed,
    ));
    let terminal = draw(&state, 80, 12);
    let buffer = terminal.backend().buffer();
    assert_eq!(buffer[(1, 0)].symbol(), "▾");
    assert_eq!(buffer[(1, 0)].fg, JADE, "accent");
    assert_eq!(buffer[(4, 1)].symbol(), "≡", "the kind icon in column 4");
    assert_eq!(buffer[(6, 1)].symbol(), "R", "the title from column 6");
    assert!(
        (0..80).all(|x| buffer[(x, 1)].symbol() != "│"),
        "no hairline"
    );
}

// Requirement: icons > Icon set: the icons of an Explored row in each form.
#[test]
fn the_icons_of_an_explored_row_have_their_nerd_font_unicode_and_ascii_forms() {
    let table = [
        (
            lott_core::settings::Icons::Nerd,
            false,
            ("\u{F0349}", "\u{F0140}", "\u{F09EE}", "\u{F05E1}"),
        ),
        (
            lott_core::settings::Icons::Unicode,
            false,
            ("⌕", "▾", "≡", "✓"),
        ),
        (
            lott_core::settings::Icons::Unicode,
            true,
            ("s", "v", "r", "+"),
        ),
    ];
    for (icons, ascii, (run, open, kind, status)) in table {
        let settings = |detail| {
            let mut settings = compact_settings();
            settings.ui.icons = icons;
            settings.ui.ascii = ascii;
            settings.transcript.detail = detail;
            settings
        };
        let call = || {
            call_of(
                "a",
                "Read a",
                lott_core::model::ToolKind::Read,
                ToolStatus::Completed,
            )
        };
        // Folded.
        let mut state = State::new(settings(Detail::Compact), Vec::new());
        state.update(opened("s1"));
        state.update(call());
        let terminal = draw(&state, 80, 12);
        let buffer = terminal.backend().buffer();
        assert_eq!(buffer[(1, 0)].symbol(), run, "the Explored icon");
        let at = column_of(buffer, 0, status);
        assert!(at > 20, "the status icon {status:?} is at the right edge");
        // Opened.
        let mut state = State::new(settings(Detail::Full), Vec::new());
        state.update(opened("s1"));
        state.update(call());
        let terminal = draw(&state, 80, 12);
        let buffer = terminal.backend().buffer();
        assert_eq!(buffer[(1, 0)].symbol(), open, "the open item icon");
        assert_eq!(buffer[(4, 1)].symbol(), kind, "the kind icon");
    }
}

// Requirement: tool-calls > Tool row that waits for the user: the bar `|` in ASCII.
#[test]
fn the_bar_of_a_tool_row_that_waits_has_an_ascii_form() {
    let mut settings = compact_settings();
    settings.ui.ascii = true;
    let mut state = State::new(settings, Vec::new());
    state.update(opened("s1"));
    state.update(call_of(
        "a",
        "Edit a",
        lott_core::model::ToolKind::Edit,
        ToolStatus::Pending,
    ));
    state.update(waits_for("r1", "a"));
    let terminal = draw(&state, 80, 24);
    let buffer = terminal.backend().buffer();
    assert_eq!(buffer[(0, 0)].symbol(), "|");
    assert!(row_text(buffer, 0).trim_end().ends_with("o waits for you"));
}

fn call_with(
    id: &str,
    title: &str,
    status: ToolStatus,
    edit: impl FnOnce(&mut ToolCallUpdate),
) -> Event {
    let mut call = ToolCallUpdate {
        id: ToolCallId::from(id),
        title: Field::Value(title.into()),
        kind: Field::Value(lott_core::model::ToolKind::Execute),
        status: Field::Value(status),
        ..ToolCallUpdate::default()
    };
    edit(&mut call);
    update("s1", SessionUpdate::ToolCall(Box::new(call)))
}

fn text_content(text: &str) -> Field<Vec<lott_core::model::ToolContent>> {
    Field::Value(vec![lott_core::model::ToolContent::Content(
        ContentBlock::Text(text.into()),
    )])
}

fn settings_of(detail: Detail) -> Settings {
    let mut settings = compact_settings();
    settings.ui.animations = false;
    settings.ui.icons = lott_core::settings::Icons::Unicode;
    settings.transcript.detail = detail;
    settings
}

// Scenario: tool-calls > Body of a tool row > Body table
#[test]
fn body_table() {
    let mut state = State::new(settings_of(Detail::Full), Vec::new());
    state.update(opened("s1"));
    state.update(call_with("t1", "Run all", ToolStatus::Failed, |call| {
        call.content = Field::Value(vec![
            lott_core::model::ToolContent::Content(ContentBlock::Text("a content line".into())),
            lott_core::model::ToolContent::Diff(lott_core::model::Diff {
                path: "/work/a.txt".into(),
                old_text: Some("old".into()),
                new_text: "new".into(),
            }),
            lott_core::model::ToolContent::Terminal("term1".into()),
            lott_core::model::ToolContent::Session("child".into()),
        ]);
        call.locations = Field::Value(vec![lott_core::model::Location {
            path: "/work/a.txt".into(),
            line: Some(3),
        }]);
        call.raw_input = Field::Value("{\"a\":1}".into());
        call.raw_output = Field::Value("{\"b\":2}".into());
    }));
    state.update(update(
        "s1",
        SessionUpdate::PermissionAnswered {
            tool_call: "t1".into(),
            outcome: lott_core::model::PermissionOutcome::Selected {
                name: "Yes".into(),
                kind: lott_core::model::OptionKind::AllowOnce,
            },
        },
    ));
    state.update(update(
        "s1",
        SessionUpdate::Terminal(lott_core::model::TerminalUpdate {
            id: "term1".into(),
            command: Field::Value("make".into()),
            output: Field::Value(b"built\n".to_vec()),
            exit: Field::Value(lott_core::model::TerminalExit {
                code: Some(2),
                signal: None,
            }),
            ..lott_core::model::TerminalUpdate::default()
        }),
    ));
    let rows = transcript_rows(&state, 80, 40);
    let tool_row = rows
        .iter()
        .position(|row| row.starts_with(" ▷  Run all"))
        .unwrap_or_else(|| panic!("no tool row in {rows:?}"));
    assert_eq!(rows[tool_row + 1], "", "an empty row above the body");
    let body: Vec<&String> = rows[tool_row + 1..]
        .iter()
        .filter(|row| !row.is_empty())
        .collect();
    for needle in [
        "a content line",
        "$ make",
        "built",
        "exit 2",
        "Subagent",
        "a.txt:3",
        "Input",
        "Output",
        "a: 1",
        "\"b\"",
        "new",
    ] {
        assert!(
            body.iter().any(|row| row.contains(needle)),
            "no {needle:?} in {body:?}"
        );
    }
    for row in body {
        assert!(row.starts_with("      "), "{row:?}");
    }
}

// Requirement: tool-calls > Body of a tool row: one empty row above a body and one below it.
#[test]
fn the_body_under_a_tool_row_has_empty_rows_around_it() {
    let mut state = State::new(settings_of(Detail::Compact), Vec::new());
    state.update(opened("s1"));
    state.update(call_with("t1", "Run", ToolStatus::Failed, |call| {
        call.content = text_content("Permission denied: rm");
    }));
    state.update(update("s1", agent_chunk(Some("m1"), "done")));
    let rows = transcript_rows(&state, 80, 12);
    assert!(rows[0].starts_with(" ▷  Run"), "{rows:?}");
    assert_eq!(rows[1], "");
    assert_eq!(rows[2], "      Permission denied: rm");
    assert_eq!(rows[3], "");
    assert!(rows[4].contains("done"), "{rows:?}");
}

// Scenario: tool-calls > Body of a tool row > Body at the end of the rows
#[test]
fn body_at_the_end_of_the_rows() {
    let mut state = State::new(settings_of(Detail::Full), Vec::new());
    state.update(opened("s1"));
    state.update(call_with("t1", "Run", ToolStatus::Failed, |call| {
        call.content = text_content("boom");
    }));
    state.update(update("s1", agent_chunk(Some("m1"), "done")));
    let rows = transcript_rows(&state, 80, 12);
    let message = rows
        .iter()
        .position(|row| row.contains("done"))
        .unwrap_or_else(|| panic!("no message in {rows:?}"));
    assert_eq!(rows[message - 2], "      boom", "{rows:?}");
    assert_eq!(rows[message - 1], "", "{rows:?}");
}

// Scenario: tool-calls > Body of a tool row > Body at the smallest screen
#[test]
fn body_at_the_smallest_screen() {
    let mut state = State::new(settings_of(Detail::Compact), Vec::new());
    state.update(opened("s1"));
    state.update(call_with("t1", "make", ToolStatus::InProgress, |call| {
        call.content = Field::Value(vec![lott_core::model::ToolContent::Terminal(
            "term1".into(),
        )]);
    }));
    state.update(update(
        "s1",
        SessionUpdate::Terminal(lott_core::model::TerminalUpdate {
            id: "term1".into(),
            output: Field::Value(b"compiling lott-core\n".to_vec()),
            ..lott_core::model::TerminalUpdate::default()
        }),
    ));
    let rows = transcript_rows(&state, 40, 10);
    let row = rows
        .iter()
        .find(|row| row.contains("compiling lott-core"))
        .unwrap_or_else(|| panic!("no output row in {rows:?}"));
    assert_eq!(row, "      compiling lott-core");
    assert!(row.chars().count() <= 39, "column 39 is empty");
}

// Scenario: tool-calls > Body of a tool row > Body table
#[test]
fn the_line_with_the_count_of_the_rest_starts_in_column_6() {
    let mut state = State::new(settings_of(Detail::Compact), Vec::new());
    state.update(opened("s1"));
    let lines: Vec<String> = (1..=30).map(|n| format!("e{n}")).collect();
    state.update(call_with("t1", "Run", ToolStatus::Failed, |call| {
        call.content = text_content(&lines.join("\n"));
    }));
    let rows = transcript_rows(&state, 80, 30);
    assert_eq!(rows[1], "");
    assert_eq!(rows[2], "      … +10 lines");
    assert_eq!(rows[3], "      e11");
}

// Scenario: tool-calls > Body of a tool row > Body table
#[test]
fn the_background_of_a_diff_row_starts_in_column_6() {
    let mut state = rgb_with(|settings| settings.transcript.detail = Detail::Full);
    state.update(update(
        "s1",
        SessionUpdate::ToolCall(Box::new(ToolCallUpdate {
            id: ToolCallId::from("t1"),
            title: Field::Value("Edit a.txt".into()),
            kind: Field::Value(lott_core::model::ToolKind::Edit),
            status: Field::Value(ToolStatus::Completed),
            content: Field::Value(vec![lott_core::model::ToolContent::Diff(
                lott_core::model::Diff {
                    path: "/work/a.txt".into(),
                    old_text: Some("a\nb\nc".into()),
                    new_text: "a\nB\nc".into(),
                },
            )]),
            ..ToolCallUpdate::default()
        })),
    ));
    let terminal = draw(&state, 80, 20);
    let buffer = terminal.backend().buffer();
    let y = (0..20)
        .find(|&y| row_text(buffer, y).contains("+ B") || row_text(buffer, y).contains("2 + "))
        .expect("an added row");
    assert_ne!(buffer[(60, y)].bg, buffer[(4, y)].bg, "the plane is on");
    assert_eq!(buffer[(4, y)].bg, buffer[(5, y)].bg);
    assert_eq!(
        buffer[(4, y)].bg,
        buffer[(2, y)].bg,
        "columns 4 and 5 are on the canvas"
    );
}

// ---- Tool rows ----

use lott_core::model::{
    Diff, Location, OptionKind, PermissionOutcome, TerminalExit, TerminalUpdate, ToolContent,
    ToolKind,
};
use std::time::Duration;

/// A state with the session `s1` in `detail`, with `edit` on its settings.
fn rows_state(detail: Detail, edit: impl FnOnce(&mut Settings)) -> State {
    let mut settings = settings_of(detail);
    edit(&mut settings);
    let mut state = State::new(settings, Vec::new());
    state.update(opened("s1"));
    state
}

/// A tool call of `kind` with `title` and `status`, and `edit` on the update.
fn call(
    id: &str,
    title: &str,
    kind: ToolKind,
    status: ToolStatus,
    edit: impl FnOnce(&mut ToolCallUpdate),
) -> Event {
    let mut call = ToolCallUpdate {
        id: ToolCallId::from(id),
        title: Field::Value(title.into()),
        kind: Field::Value(kind),
        status: Field::Value(status),
        ..ToolCallUpdate::default()
    };
    edit(&mut call);
    update("s1", SessionUpdate::ToolCall(Box::new(call)))
}

/// A new status for the tool call `id`.
fn status_of(id: &str, status: ToolStatus) -> Event {
    update(
        "s1",
        SessionUpdate::ToolCall(Box::new(ToolCallUpdate {
            id: ToolCallId::from(id),
            status: Field::Value(status),
            ..ToolCallUpdate::default()
        })),
    )
}

fn completed_read(id: &str) -> Event {
    call(
        id,
        &format!("Read {id}"),
        ToolKind::Read,
        ToolStatus::Completed,
        |_| {},
    )
}

/// The display terminal `id` with `lines` of output, and its exit code.
fn terminal_of(id: &str, lines: &[String], exit: Option<i32>) -> Event {
    let mut output = lines.join("\n");
    output.push('\n');
    update(
        "s1",
        SessionUpdate::Terminal(TerminalUpdate {
            id: id.into(),
            command: Field::Value("cargo test".into()),
            output: Field::Value(output.into_bytes()),
            exit: match exit {
                Some(code) => Field::Value(TerminalExit {
                    code: Some(code),
                    signal: None,
                }),
                None => Field::Keep,
            },
            ..TerminalUpdate::default()
        }),
    )
}

fn terminal_content(id: &str) -> Field<Vec<ToolContent>> {
    Field::Value(vec![ToolContent::Terminal(id.into())])
}

fn numbered(prefix: &str, range: std::ops::RangeInclusive<usize>) -> Vec<String> {
    range.map(|n| format!("{prefix}{n}")).collect()
}

fn answered(call: &str, outcome: PermissionOutcome) -> Event {
    update(
        "s1",
        SessionUpdate::PermissionAnswered {
            tool_call: call.into(),
            outcome,
        },
    )
}

fn selected(kind: OptionKind, name: &str) -> PermissionOutcome {
    PermissionOutcome::Selected {
        name: name.into(),
        kind,
    }
}

/// The rows of the transcript at `columns` columns, without the empty rows at the end.
fn shown(state: &State, columns: u16) -> Vec<String> {
    let mut rows = transcript_rows(state, columns, 60);
    while rows.last().is_some_and(String::is_empty) {
        rows.pop();
    }
    rows
}

/// The rows of the transcript with their indent cut, and no empty row.
fn texts(state: &State) -> Vec<String> {
    shown(state, 80)
        .into_iter()
        .map(|row| row.trim().to_owned())
        .filter(|row| !row.is_empty())
        .collect()
}

/// The text of a row from column 4, and its fact at the right edge, cut.
fn row_and_fact(row: &str) -> (String, String) {
    let text: String = row.chars().skip(4).collect();
    match text.trim_end().rsplit_once("  ") {
        Some((text, fact)) => (text.trim_end().to_owned(), fact.trim().to_owned()),
        None => (text.trim_end().to_owned(), String::new()),
    }
}

fn mode_options(current: &str) -> Event {
    let value = |name: &str| lott_core::model::SelectValue {
        id: name.to_lowercase(),
        name: name.into(),
        description: None,
        group: None,
    };
    update(
        "s1",
        SessionUpdate::ConfigOptions(vec![lott_core::model::ConfigOption {
            id: "mode".into(),
            name: "Mode".into(),
            description: None,
            category: Some("mode".into()),
            value: lott_core::model::ConfigValue::Select {
                current: current.to_lowercase(),
                values: vec![value("Plan"), value("Code")],
            },
        }]),
    )
}

// Scenario: tool-calls > Explored row > Reads and a search
#[test]
fn reads_and_a_search() {
    let mut state = rows_state(Detail::Compact, |_| {});
    state.update(completed_read("a"));
    state.update(completed_read("b"));
    state.update(call(
        "c",
        "Search",
        ToolKind::Search,
        ToolStatus::Completed,
        |_| {},
    ));
    let rows = shown(&state, 80);
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert_eq!(
        row_and_fact(&rows[0]),
        ("Explored 2 files, 1 search".into(), "✓".into())
    );
}

// Scenario: tool-calls > Explored row > One read alone
#[test]
fn one_read_alone() {
    let mut state = rows_state(Detail::Compact, |_| {});
    state.update(update("s1", agent_chunk(Some("m1"), "before")));
    state.update(call(
        "t1",
        "Read a.txt",
        ToolKind::Read,
        ToolStatus::Completed,
        |_| {},
    ));
    state.update(update("s1", agent_chunk(Some("m2"), "after")));
    let rows = shown(&state, 80);
    assert!(
        rows.iter()
            .any(|row| row.starts_with(" ⌕  Explored 1 file  ")),
        "{rows:?}"
    );
    assert!(
        !rows.iter().any(|row| row.contains("Read a.txt")),
        "{rows:?}"
    );
}

// Scenario: tool-calls > Explored row > Hidden thought between two reads
#[test]
fn hidden_thought_between_two_reads() {
    let mut state = rows_state(Detail::Compact, |s| {
        s.transcript.thoughts = Thoughts::Hidden
    });
    state.update(completed_read("a"));
    state.update(update("s1", thought_chunk(None, "hmm")));
    state.update(completed_read("b"));
    let rows = shown(&state, 80);
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert_eq!(row_and_fact(&rows[0]).0, "Explored 2 files");
}

// Scenario: tool-calls > Explored row > Shown thought between two reads
#[test]
fn shown_thought_between_two_reads() {
    let mut state = rows_state(Detail::Compact, |s| s.transcript.thoughts = Thoughts::Shown);
    state.update(completed_read("a"));
    state.update(update("s1", thought_chunk(None, "hmm")));
    state.update(completed_read("b"));
    let rows = texts(&state);
    let words: Vec<String> = rows
        .iter()
        .map(|row| row_and_fact(&format!(" {row}")).0)
        .collect();
    assert_eq!(
        words,
        ["Explored 1 file", "hmm", "Explored 1 file"],
        "{rows:?}"
    );
}

// Scenario: tool-calls > Explored row > Edit between two reads
#[test]
fn edit_between_two_reads() {
    let mut state = rows_state(Detail::Compact, |_| {});
    state.update(completed_read("a"));
    state.update(call(
        "e",
        "Edit a.rs",
        ToolKind::Edit,
        ToolStatus::Completed,
        |_| {},
    ));
    state.update(completed_read("b"));
    let rows = shown(&state, 80);
    let words: Vec<String> = rows.iter().map(|row| row_and_fact(row).0).collect();
    assert_eq!(words, ["Explored 1 file", "Edit a.rs", "Explored 1 file"]);
    assert!(rows[1].starts_with(" ✎  "), "{rows:?}");
}

// Scenario: tool-calls > Explored row > Explored icon
#[test]
fn explored_icon() {
    let mut state = rows_state(Detail::Compact, |_| {});
    state.update(completed_read("a"));
    let rows = shown(&state, 80);
    assert!(rows[0].starts_with(" ⌕  Explored 1 file"), "{rows:?}");
}

// Scenario: tool-calls > Words of an Explored row > Count table
#[test]
fn count_table() {
    let read = |id: &str| (id.to_owned(), ToolKind::Read);
    let search = |id: &str| (id.to_owned(), ToolKind::Search);
    let fetch = |id: &str| (id.to_owned(), ToolKind::Fetch);
    let table = [
        (vec![read("a")], "Explored 1 file"),
        (
            vec![read("a"), read("b"), search("c")],
            "Explored 2 files, 1 search",
        ),
        (
            vec![read("a"), read("b"), search("c"), fetch("d")],
            "Explored 2 files, 1 search, 1 page",
        ),
        (vec![search("a"), search("b")], "Explored 2 searches"),
        (vec![fetch("a"), fetch("b"), fetch("c")], "Explored 3 pages"),
    ];
    for (calls, words) in table {
        let mut state = rows_state(Detail::Compact, |_| {});
        for (id, kind) in calls {
            state.update(call(&id, "Work", kind, ToolStatus::Completed, |_| {}));
        }
        assert_eq!(row_and_fact(&shown(&state, 80)[0]).0, words);
    }
}

// Scenario: tool-calls > Words of an Explored row > Open read
#[test]
fn open_read() {
    let mut state = rgb_with(|_| {});
    state.update(completed_read("a"));
    state.update(call(
        "b",
        "Read",
        ToolKind::Read,
        ToolStatus::InProgress,
        |call| {
            call.locations = Field::Value(vec![Location {
                path: "/work/src/parser.rs".into(),
                line: None,
            }]);
        },
    ));
    let terminal = draw(&state, 80, 12);
    let buffer = terminal.backend().buffer();
    assert!(
        row_text(buffer, 0).starts_with(" ⌕  Exploring parser.rs  "),
        "{:?}",
        row_text(buffer, 0)
    );
    for x in 4..23 {
        assert_eq!(buffer[(x, 0)].fg, TEXT, "the role text, column {x}");
    }
}

// Scenario: tool-calls > Words of an Explored row > Words at 40 columns
#[test]
fn words_at_40_columns() {
    let mut state = rows_state(Detail::Compact, |_| {});
    let name = "n".repeat(60);
    state.update(call(
        "a",
        &name,
        ToolKind::Read,
        ToolStatus::InProgress,
        |_| {},
    ));
    let row = &shown(&state, 40)[0];
    let (words, fact) = row_and_fact(row);
    assert!(words.starts_with("Exploring nnn"), "{row:?}");
    assert!(words.ends_with('…'), "{row:?}");
    assert_eq!(fact, "●");
}

// Scenario: tool-calls > Status of an Explored row > Status table
#[test]
fn status_table() {
    let table = [
        (vec![ToolStatus::InProgress, ToolStatus::Failed], "●"),
        (vec![ToolStatus::Pending, ToolStatus::Failed], "○"),
        (vec![ToolStatus::Paused, ToolStatus::Failed], "‖"),
        (vec![ToolStatus::Failed, ToolStatus::Cancelled], "✗"),
        (vec![ToolStatus::Cancelled, ToolStatus::Completed], "⊘"),
        (vec![ToolStatus::Stopped, ToolStatus::Completed], "◌"),
        (vec![ToolStatus::Completed, ToolStatus::Completed], "✓"),
    ];
    for (statuses, mark) in table {
        let mut state = rows_state(Detail::Compact, |_| {});
        for (n, status) in statuses.into_iter().enumerate() {
            state.update(call(
                &format!("t{n}"),
                "Read",
                ToolKind::Read,
                status,
                |_| {},
            ));
        }
        assert_eq!(row_and_fact(&shown(&state, 80)[0]).1, mark);
    }
    // A request that waits comes first, with the role attention.
    let mut state = rgb_with(|_| {});
    state.update(call(
        "t0",
        "Read",
        ToolKind::Read,
        ToolStatus::InProgress,
        |_| {},
    ));
    state.update(call(
        "t1",
        "Read",
        ToolKind::Read,
        ToolStatus::Pending,
        |_| {},
    ));
    state.update(waits_for("r1", "t1"));
    let terminal = draw(&state, 80, 24);
    let buffer = terminal.backend().buffer();
    assert!(row_text(buffer, 0).trim_end().ends_with("○ waits for you"));
    let at = column_of(buffer, 0, "○");
    assert_eq!(buffer[(at, 0)].fg, AMBER, "attention");
}

// Scenario: tool-calls > Status of an Explored row > Explored row in progress
#[test]
fn explored_row_in_progress() {
    let mut state = rows_state(Detail::Compact, |s| s.ui.animations = false);
    let base = Instant::now();
    state.update_at(
        call(
            "a",
            "Read a",
            ToolKind::Read,
            ToolStatus::InProgress,
            |_| {},
        ),
        base,
    );
    let mut terminal = Terminal::new(TestBackend::new(80, 12)).unwrap();
    terminal
        .draw(|frame| lott_tui::view_at(&state, frame, base + Duration::from_secs(3)))
        .expect("the screen draws");
    let row = row_text(terminal.backend().buffer(), 0);
    assert!(row.trim_end().ends_with("● 3s"), "{row:?}");
}

// Scenario: tool-calls > Status of an Explored row > Completed Explored row
#[test]
fn completed_explored_row() {
    let mut state = rows_state(Detail::Compact, |_| {});
    let base = Instant::now();
    state.update_at(
        call(
            "a",
            "Read a",
            ToolKind::Read,
            ToolStatus::InProgress,
            |_| {},
        ),
        base,
    );
    state.update_at(
        call(
            "b",
            "Read b",
            ToolKind::Read,
            ToolStatus::InProgress,
            |_| {},
        ),
        base + Duration::from_secs(1),
    );
    state.update_at(
        status_of("a", ToolStatus::Completed),
        base + Duration::from_secs(2),
    );
    state.update_at(
        status_of("b", ToolStatus::Completed),
        base + Duration::from_millis(4300),
    );
    assert!(
        shown(&state, 80)[0].ends_with("✓ 4.3s"),
        "{:?}",
        shown(&state, 80)
    );
}

// Scenario: tool-calls > Status of an Explored row > Failed read in an Explored row
#[test]
fn failed_read_in_an_explored_row() {
    let mut state = rows_state(Detail::Compact, |_| {});
    state.update(completed_read("a"));
    state.update(completed_read("b"));
    state.update(call(
        "c",
        "Read c",
        ToolKind::Read,
        ToolStatus::Failed,
        |call| {
            call.content = text_content("No such file");
        },
    ));
    state.update(completed_read("d"));
    state.update(completed_read("e"));
    let rows = shown(&state, 80);
    assert_eq!(
        row_and_fact(&rows[0]),
        ("Explored 5 files".into(), "✗".into())
    );
    assert_eq!(rows[1], "");
    assert_eq!(rows[2], "      No such file");
    assert_eq!(rows.len(), 3, "{rows:?}");
}

// Scenario: tool-calls > Output of an Explored row > Completed read with text
#[test]
fn completed_read_with_text() {
    let mut state = rows_state(Detail::Compact, |_| {});
    state.update(call(
        "a",
        "Fetch",
        ToolKind::Fetch,
        ToolStatus::Completed,
        |call| {
            call.content = text_content("page body");
        },
    ));
    let rows = shown(&state, 80);
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert_eq!(row_and_fact(&rows[0]).0, "Explored 1 page");
}

// Scenario: tool-calls > Output of an Explored row > Read in full detail
#[test]
fn read_in_full_detail() {
    let mut state = rows_state(Detail::Full, |_| {});
    state.update(call(
        "a",
        "Read a.rs",
        ToolKind::Read,
        ToolStatus::Completed,
        |call| {
            call.content = text_content("fn main() {}");
        },
    ));
    let rows = shown(&state, 80);
    assert!(
        !rows.iter().any(|row| row.contains("fn main() {}")),
        "{rows:?}"
    );
}

// Scenario: tool-calls > Updates of an Explored row > Read that completes
#[test]
fn read_that_completes() {
    let mut state = rows_state(Detail::Compact, |_| {});
    state.update(completed_read("a"));
    state.update(completed_read("b"));
    state.update(call(
        "c",
        "Read",
        ToolKind::Read,
        ToolStatus::InProgress,
        |call| {
            call.locations = Field::Value(vec![Location {
                path: "/work/c.rs".into(),
                line: None,
            }]);
        },
    ));
    assert_eq!(row_and_fact(&shown(&state, 80)[0]).0, "Exploring c.rs");
    state.update(status_of("c", ToolStatus::Completed));
    let rows = shown(&state, 80);
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert_eq!(row_and_fact(&rows[0]).0, "Explored 3 files");
}

// Scenario: tool-calls > Updates of an Explored row > New read after an Explored row
#[test]
fn new_read_after_an_explored_row() {
    let mut state = rows_state(Detail::Compact, |_| {});
    state.update(completed_read("a"));
    state.update(completed_read("b"));
    assert_eq!(row_and_fact(&shown(&state, 80)[0]).0, "Explored 2 files");
    state.update(completed_read("c"));
    let rows = shown(&state, 80);
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert_eq!(row_and_fact(&rows[0]).0, "Explored 3 files");
}

// Scenario: tool-calls > Tool row that waits for the user > Waiting tool row
#[test]
fn waiting_tool_row() {
    let mut state = rows_state(Detail::Compact, |_| {});
    state.update(call(
        "t1",
        "rm -rf build",
        ToolKind::Execute,
        ToolStatus::Pending,
        |_| {},
    ));
    state.update(waits_for("r1", "t1"));
    let terminal = draw(&state, 80, 24);
    let row = row_text(terminal.backend().buffer(), 0);
    assert!(row.starts_with("▌▷  rm -rf build"), "{row:?}");
    assert!(row.trim_end().ends_with("○ waits for you"), "{row:?}");
}

// Scenario: tool-calls > Tool row that waits for the user > Waiting read
#[test]
fn waiting_read() {
    let mut state = rows_state(Detail::Compact, |_| {});
    state.update(completed_read("a"));
    state.update(call(
        "b",
        "Read b",
        ToolKind::Read,
        ToolStatus::Pending,
        |_| {},
    ));
    state.update(waits_for("r1", "b"));
    let terminal = draw(&state, 80, 24);
    let row = row_text(terminal.backend().buffer(), 0);
    assert!(row.starts_with("▌⌕  "), "{row:?}");
    assert!(row.trim_end().ends_with("○ waits for you"), "{row:?}");
}

// Scenario: tool-calls > Name of a tool call > Edit with a location and no diff
#[test]
fn edit_with_a_location_and_no_diff() {
    let mut state = rows_state(Detail::Compact, |_| {});
    state.update(running("s1"));
    state.update(call(
        "a",
        "Edit",
        ToolKind::Edit,
        ToolStatus::InProgress,
        |call| {
            call.locations = Field::Value(vec![Location {
                path: "/work/src/lib.rs".into(),
                line: None,
            }]);
        },
    ));
    let session = state.visible().expect("the session");
    assert_eq!(
        session.act(lott_core::safety::DisplayOptions::unicode()),
        "Editing lib.rs"
    );
}

// Scenario: tool-calls > Name of a tool call > Read with no location
#[test]
fn read_with_no_location() {
    let mut state = rows_state(Detail::Compact, |_| {});
    state.update(call(
        "a",
        "Read the docs",
        ToolKind::Read,
        ToolStatus::InProgress,
        |_| {},
    ));
    assert_eq!(
        row_and_fact(&shown(&state, 80)[0]).0,
        "Exploring Read the docs"
    );
}

/// The four tool calls of the scenario `Rows with two bodies`, at their times.
fn two_bodies(state: &mut State) {
    let base = Instant::now();
    let at = |ms: u64| base + Duration::from_millis(ms);
    let start = ToolStatus::InProgress;
    let done = ToolStatus::Completed;
    state.update_at(
        call("1", "Read src/lib.rs", ToolKind::Read, start, |_| {}),
        at(0),
    );
    state.update_at(status_of("1", done), at(100));
    state.update_at(
        call("2", "Read src/main.rs", ToolKind::Read, start, |_| {}),
        at(100),
    );
    state.update_at(status_of("2", done), at(200));
    state.update_at(
        call("3", "Edit src/main.rs", ToolKind::Edit, start, |call| {
            call.content = Field::Value(vec![ToolContent::Diff(Diff {
                path: "/work/src/main.rs".into(),
                old_text: Some("let a = 1;\nlet b = 2;".into()),
                new_text: "let a = 1;\nlet b = 3;".into(),
            })]);
        }),
        at(200),
    );
    state.update_at(status_of("3", done), at(2100));
    state.update_at(
        call("4", "Run cargo test", ToolKind::Execute, start, |call| {
            call.content = terminal_content("term1");
        }),
        at(2100),
    );
    state.update_at(
        terminal_of(
            "term1",
            &["test parser::column ... FAILED".to_owned()],
            Some(1),
        ),
        at(2100),
    );
    state.update_at(status_of("4", ToolStatus::Failed), at(6100));
}

// Scenario: tool-calls > Body of a tool row > Rows with two bodies
#[test]
fn rows_with_two_bodies() {
    let mut state = rows_state(Detail::Full, |_| {});
    two_bodies(&mut state);
    assert_eq!(
        shown(&state, 52),
        [
            " ▾  Explored 2 files                              ✓",
            "    ≡ Read src/lib.rs                             ✓",
            "    ≡ Read src/main.rs                            ✓",
            " ✎  Edit src/main.rs · +1 −1                 ✓ 1.9s",
            "",
            "      1 1   let a = 1;",
            "      2   - let b = 2;",
            "        2 + let b = 3;",
            "",
            " ▷  Run cargo test · exit 1                  ✗ 4.0s",
            "",
            "      $ cargo test",
            "      test parser::column ... FAILED",
            "      exit 1",
        ]
    );
}

// Scenario: tool-calls > Body of a tool row > Rows that touch
#[test]
fn rows_that_touch() {
    let mut state = rows_state(Detail::Compact, |_| {});
    state.update(completed_read("a"));
    state.update(call(
        "b",
        "Work",
        ToolKind::Other,
        ToolStatus::Completed,
        |_| {},
    ));
    state.update(call(
        "c",
        "Run",
        ToolKind::Execute,
        ToolStatus::Completed,
        |_| {},
    ));
    let rows = shown(&state, 80);
    let words: Vec<String> = rows.iter().map(|row| row_and_fact(row).0).collect();
    assert_eq!(words, ["Explored 1 file", "Work", "Run"]);
}

// Scenario: tool-calls > Body in compact detail > Compact edit
#[test]
fn compact_edit() {
    let mut state = rows_state(Detail::Compact, |_| {});
    state.update(call(
        "a",
        "Edit a.rs",
        ToolKind::Edit,
        ToolStatus::Completed,
        |call| {
            call.content = Field::Value(vec![ToolContent::Diff(Diff {
                path: "/work/a.rs".into(),
                old_text: Some("a\nb\nc".into()),
                new_text: "a\nB\nc\nd".into(),
            })]);
            call.locations = Field::Value(vec![Location {
                path: "/work/a.rs".into(),
                line: None,
            }]);
        },
    ));
    let rows = texts(&state);
    assert!(rows[0].starts_with("✎  Edit a.rs · +2 −1"), "{rows:?}");
    assert_eq!(rows.len(), 1 + 5, "the 5 lines of the diff: {rows:?}");
    assert!(!rows.iter().any(|row| row == "a.rs"), "{rows:?}");
}

// Scenario: tool-calls > Body in compact detail > Compact raw input
#[test]
fn compact_raw_input() {
    let mut state = rows_state(Detail::Compact, |_| {});
    state.update(call(
        "a",
        "Run",
        ToolKind::Execute,
        ToolStatus::Completed,
        |call| {
            call.raw_input = Field::Value(r#"{"timeout":30}"#.into());
        },
    ));
    assert!(!shown(&state, 80).iter().any(|row| row.contains("timeout")));
}

/// The body rows under the first row, with the indent cut.
fn body_of(state: &State) -> Vec<String> {
    texts(state)[1..].to_vec()
}

fn with_more(more: usize, lines: Vec<String>) -> Vec<String> {
    let mut rows = vec![format!("… +{more} lines")];
    rows.extend(lines);
    rows
}

// Scenario: tool-calls > Output of a tool call > Command that prints
#[test]
fn command_that_prints() {
    let mut state = rows_state(Detail::Compact, |s| s.transcript.tool_output_lines = 5);
    state.update(call(
        "a",
        "Run",
        ToolKind::Execute,
        ToolStatus::InProgress,
        |call| {
            call.content = terminal_content("term1");
        },
    ));
    state.update(terminal_of("term1", &numbered("l", 1..=20), None));
    assert_eq!(body_of(&state), with_more(15, numbered("l", 16..=20)));
}

// Scenario: tool-calls > Output of a tool call > Command that ends well
#[test]
fn command_that_ends_well() {
    let mut state = rows_state(Detail::Compact, |s| s.transcript.tool_output_lines = 5);
    state.update(call(
        "a",
        "Run",
        ToolKind::Execute,
        ToolStatus::InProgress,
        |call| {
            call.content = terminal_content("term1");
        },
    ));
    state.update(terminal_of("term1", &numbered("l", 1..=8), Some(0)));
    state.update(status_of("a", ToolStatus::Completed));
    assert_eq!(body_of(&state), with_more(3, numbered("l", 4..=8)));
}

// Scenario: tool-calls > Output of a tool call > Long text content
#[test]
fn long_text_content() {
    let mut state = rows_state(Detail::Compact, |s| s.transcript.tool_output_lines = 5);
    state.update(call(
        "a",
        "Work",
        ToolKind::Other,
        ToolStatus::Completed,
        |call| {
            call.content = text_content(&numbered("t", 1..=12).join("\n"));
        },
    ));
    assert_eq!(body_of(&state), with_more(7, numbered("t", 8..=12)));
}

// Scenario: tool-calls > Output of a tool call > Short text content
#[test]
fn short_text_content() {
    let mut state = rows_state(Detail::Compact, |_| {});
    state.update(call(
        "a",
        "Work",
        ToolKind::Other,
        ToolStatus::Completed,
        |call| {
            call.content = text_content("ok");
        },
    ));
    assert_eq!(body_of(&state), ["ok"]);
}

// Scenario: tool-calls > Output of a tool call > Setting of zero while the command runs
#[test]
fn setting_of_zero_while_the_command_runs() {
    let mut state = rows_state(Detail::Compact, |s| s.transcript.tool_output_lines = 0);
    state.update(call(
        "a",
        "Run",
        ToolKind::Execute,
        ToolStatus::InProgress,
        |call| {
            call.content = terminal_content("term1");
        },
    ));
    state.update(terminal_of("term1", &numbered("l", 1..=8), None));
    assert_eq!(body_of(&state), with_more(3, numbered("l", 4..=8)));
}

// Scenario: tool-calls > Output of a tool call > Setting of zero after a good end
#[test]
fn setting_of_zero_after_a_good_end() {
    let mut state = rows_state(Detail::Compact, |s| s.transcript.tool_output_lines = 0);
    state.update(call(
        "a",
        "Run",
        ToolKind::Execute,
        ToolStatus::InProgress,
        |call| {
            call.content = terminal_content("term1");
        },
    ));
    state.update(terminal_of("term1", &numbered("l", 1..=8), Some(0)));
    state.update(status_of("a", ToolStatus::Completed));
    let rows = shown(&state, 80);
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert_eq!(row_and_fact(&rows[0]).0, "Run");
}

// Scenario: tool-calls > Output of a failed tool call > Long error text
#[test]
fn long_error_text() {
    let mut state = rows_state(Detail::Compact, |s| s.transcript.failed_output_lines = 20);
    state.update(call(
        "a",
        "Run",
        ToolKind::Execute,
        ToolStatus::Failed,
        |call| {
            call.content = text_content(&numbered("e", 1..=30).join("\n"));
        },
    ));
    assert_eq!(body_of(&state), with_more(10, numbered("e", 11..=30)));
}

// Scenario: tool-calls > Output of a failed tool call > Failed command
#[test]
fn failed_command() {
    let mut state = rows_state(Detail::Compact, |s| s.transcript.failed_output_lines = 20);
    state.update(call(
        "a",
        "Run",
        ToolKind::Execute,
        ToolStatus::Failed,
        |call| {
            call.content = terminal_content("term1");
        },
    ));
    state.update(terminal_of("term1", &numbered("l", 1..=30), Some(1)));
    assert_eq!(body_of(&state), with_more(10, numbered("l", 11..=30)));
}

// Scenario: tool-calls > Output of a failed tool call > Short error text
#[test]
fn short_error_text() {
    let mut state = rows_state(Detail::Compact, |_| {});
    state.update(call(
        "a",
        "rm",
        ToolKind::Execute,
        ToolStatus::Failed,
        |call| {
            call.content = text_content("Permission denied: rm");
        },
    ));
    assert_eq!(body_of(&state), ["Permission denied: rm"]);
}

// Scenario: tool-calls > Output of a failed tool call > Failure with the setting of zero
#[test]
fn failure_with_the_setting_of_zero() {
    let mut state = rows_state(Detail::Compact, |s| s.transcript.tool_output_lines = 0);
    state.update(call(
        "a",
        "Run",
        ToolKind::Execute,
        ToolStatus::Failed,
        |call| {
            call.content = terminal_content("term1");
        },
    ));
    state.update(terminal_of("term1", &numbered("l", 1..=3), Some(1)));
    assert_eq!(body_of(&state), numbered("l", 1..=3));
}

fn think(state: &mut State, seconds: u64, millis: u64, edit: impl FnOnce(&mut ToolCallUpdate)) {
    let base = Instant::now();
    state.update_at(
        call(
            "k",
            "Plan the steps",
            ToolKind::Think,
            ToolStatus::InProgress,
            edit,
        ),
        base,
    );
    state.update_at(
        status_of("k", ToolStatus::Completed),
        base + Duration::from_secs(seconds) + Duration::from_millis(millis),
    );
}

// Scenario: tool-calls > Think tool call > Folded think tool call
#[test]
fn folded_think_tool_call() {
    let mut state = rows_state(Detail::Compact, |s| {
        s.transcript.thoughts = Thoughts::Folded
    });
    think(&mut state, 2, 100, |_| {});
    assert_eq!(shown(&state, 80), [" ∴  Thought 2s · Plan the steps"]);
}

// Scenario: tool-calls > Think tool call > Long think tool call
#[test]
fn long_think_tool_call() {
    let mut state = rows_state(Detail::Compact, |s| {
        s.transcript.thoughts = Thoughts::Folded
    });
    think(&mut state, 65, 400, |_| {});
    assert_eq!(shown(&state, 80), [" ∴  Thought 1m 05s · Plan the steps"]);
}

// Scenario: tool-calls > Think tool call > Shown think tool call
#[test]
fn shown_think_tool_call() {
    let mut state = rows_state(Detail::Compact, |s| s.transcript.thoughts = Thoughts::Shown);
    think(&mut state, 1, 0, |call| {
        call.content = text_content("Read the parser first")
    });
    let rows = texts(&state);
    assert!(
        rows.iter().any(|row| row.ends_with("Plan the steps")),
        "{rows:?}"
    );
    assert!(
        rows.iter().any(|row| row == "Read the parser first"),
        "{rows:?}"
    );
    assert!(
        !rows.iter().any(|row| row.contains('✓')),
        "no tool row: {rows:?}"
    );
}

// Scenario: tool-calls > Mode switch tool call > Mode switch with an update
#[test]
fn mode_switch_with_an_update() {
    let mut state = rows_state(Detail::Compact, |_| {});
    state.update(mode_options("Plan"));
    state.update(call(
        "m",
        "Switch",
        ToolKind::SwitchMode,
        ToolStatus::InProgress,
        |_| {},
    ));
    state.update(mode_options("Code"));
    state.update(status_of("m", ToolStatus::Completed));
    let rows = shown(&state, 80);
    assert!(rows[0].starts_with(" ◐  Plan → Code  "), "{rows:?}");
}

// Scenario: tool-calls > Mode switch tool call > Mode switch before the update
#[test]
fn mode_switch_before_the_update() {
    let mut state = rows_state(Detail::Compact, |_| {});
    state.update(mode_options("Plan"));
    state.update(call(
        "m",
        "Switch",
        ToolKind::SwitchMode,
        ToolStatus::InProgress,
        |_| {},
    ));
    assert_eq!(row_and_fact(&shown(&state, 80)[0]).0, "Plan →");
}

// Scenario: tool-calls > Permission fact > Permission table
#[test]
fn permission_table() {
    let table = [
        (selected(OptionKind::AllowOnce, "Yes"), "allowed once"),
        (
            selected(OptionKind::AllowAlways, "Always"),
            "allowed always",
        ),
        (selected(OptionKind::RejectOnce, "No"), "rejected"),
        (
            selected(OptionKind::RejectAlways, "Never"),
            "rejected always",
        ),
        (
            selected(OptionKind::Unknown("_later".into()), "Ask me later"),
            "Ask me later",
        ),
        (PermissionOutcome::Cancelled, "cancelled"),
    ];
    for (outcome, fact) in table {
        let mut state = rows_state(Detail::Compact, |_| {});
        state.update(call(
            "t1",
            "Run",
            ToolKind::Execute,
            ToolStatus::Completed,
            |_| {},
        ));
        state.update(answered("t1", outcome));
        assert_eq!(
            row_and_fact(&shown(&state, 80)[0]).0,
            format!("Run · {fact}")
        );
    }
    // A second request: the fact of the newest one.
    let mut state = rows_state(Detail::Compact, |_| {});
    state.update(call(
        "t1",
        "Run",
        ToolKind::Execute,
        ToolStatus::Completed,
        |_| {},
    ));
    state.update(answered("t1", selected(OptionKind::RejectOnce, "No")));
    state.update(answered("t1", selected(OptionKind::AllowOnce, "Yes")));
    assert_eq!(row_and_fact(&shown(&state, 80)[0]).0, "Run · allowed once");
}

// Scenario: tool-calls > Permission fact > Fact of a read
#[test]
fn fact_of_a_read() {
    let mut state = rows_state(Detail::Compact, |_| {});
    state.update(completed_read("a"));
    state.update(answered("a", selected(OptionKind::AllowOnce, "Yes")));
    state.update(key("f3"));
    state.update(key("enter"));
    state.update(key("esc"));
    let rows = shown(&state, 80);
    assert_eq!(row_and_fact(&rows[0]).0, "Explored 1 file");
    assert_eq!(row_and_fact(&rows[1]).0, "≡ Read a · allowed once");
}

/// A completed edit with the title `title` and a diff of a new file.
fn new_file(title: &str, path: &str, lines: &str) -> Event {
    call("a", title, ToolKind::Edit, ToolStatus::Completed, |call| {
        call.content = Field::Value(vec![ToolContent::Diff(Diff {
            path: path.into(),
            old_text: None,
            new_text: lines.into(),
        })]);
    })
}

// Scenario: tool-calls > New file fact > New file named by the title
#[test]
fn new_file_named_by_the_title() {
    let mut state = rows_state(Detail::Compact, |_| {});
    state.update(new_file(
        "Write src/lexer.rs",
        "/work/src/lexer.rs",
        "a\nb\nc",
    ));
    let rows = texts(&state);
    assert!(
        rows[0].starts_with("✎  Write src/lexer.rs · +3 −0 · new file  "),
        "{rows:?}"
    );
    assert_eq!(rows[1], "1 + a", "no path row: {rows:?}");
}

// Scenario: tool-calls > New file fact > New file with a path row
#[test]
fn new_file_with_a_path_row() {
    let mut state = rows_state(Detail::Compact, |_| {});
    state.update(new_file("Write", "/work/notes.txt", "a\nb"));
    let rows = texts(&state);
    assert_eq!(row_and_fact(&format!(" {}", rows[0])).0, "Write · +2 −0");
    assert_eq!(rows[1], "notes.txt (new file)");
}

// Scenario: tool-calls > Row of a tool call > Row with a permission fact
#[test]
fn row_with_a_permission_fact() {
    let mut state = rows_state(Detail::Compact, |_| {});
    state.update(call(
        "t1",
        "rm -rf build",
        ToolKind::Execute,
        ToolStatus::Pending,
        |_| {},
    ));
    state.update(answered("t1", selected(OptionKind::AllowOnce, "Yes")));
    state.update(status_of("t1", ToolStatus::Completed));
    assert_eq!(
        row_and_fact(&shown(&state, 80)[0]).0,
        "rm -rf build · allowed once"
    );
}

// Scenario: tool-calls > Row of a tool call > Row at the smallest screen
#[test]
fn row_at_the_smallest_screen() {
    let mut state = rows_state(Detail::Compact, |_| {});
    let base = Instant::now();
    state.update_at(
        call(
            "a",
            "Edit src/lib.rs",
            ToolKind::Edit,
            ToolStatus::InProgress,
            |_| {},
        ),
        base,
    );
    state.update_at(
        status_of("a", ToolStatus::Completed),
        base + Duration::from_millis(1200),
    );
    let rows = transcript_rows(&state, 40, 10);
    let row: Vec<char> = rows[0].chars().collect();
    assert_eq!(row[1], '✎');
    assert_eq!(row[4..19].iter().collect::<String>(), "Edit src/lib.rs");
    assert_eq!(row[33..39].iter().collect::<String>(), "✓ 1.2s");
    assert_eq!(row.get(39), None, "column 39 is empty");
}

// Scenario: tool-calls > Opened run row > Child row at the smallest screen
#[test]
fn child_row_at_the_smallest_screen() {
    let mut state = rows_state(Detail::Quiet, |_| {});
    let base = Instant::now();
    state.update_at(
        call(
            "a",
            "Edit src/lib.rs",
            ToolKind::Edit,
            ToolStatus::InProgress,
            |_| {},
        ),
        base,
    );
    state.update_at(
        status_of("a", ToolStatus::Completed),
        base + Duration::from_millis(1200),
    );
    // The viewer opens the run row, and its child row stays in the transcript.
    for name in ["f3", "enter", "esc"] {
        state.update(key(name));
    }
    let rows = transcript_rows(&state, 40, 10);
    let row: Vec<char> = rows[1].chars().collect();
    assert_eq!(row[4], '✎');
    assert_eq!(row[6..21].iter().collect::<String>(), "Edit src/lib.rs");
    assert_eq!(row[33..39].iter().collect::<String>(), "✓ 1.2s");
}

// Scenario: tool-calls > Full detail > Long output in full detail
#[test]
fn long_output_in_full_detail() {
    let mut state = rows_state(Detail::Full, |_| {});
    state.update(call(
        "a",
        "Run",
        ToolKind::Execute,
        ToolStatus::InProgress,
        |call| {
            call.content = terminal_content("term1");
        },
    ));
    state.update(terminal_of("term1", &numbered("l", 1..=30), Some(0)));
    state.update(status_of("a", ToolStatus::Completed));
    let rows = texts(&state);
    for line in numbered("l", 1..=30) {
        assert!(rows.contains(&line), "no {line} in {rows:?}");
    }
    assert!(!rows.iter().any(|row| row.starts_with("… +")), "{rows:?}");
}

// Scenario: tool-calls > Raw input and raw output > Raw input with a nested value
#[test]
fn raw_input_with_a_nested_value() {
    let mut state = rows_state(Detail::Full, |_| {});
    state.update(call(
        "a",
        "Run",
        ToolKind::Execute,
        ToolStatus::Completed,
        |call| {
            call.raw_input =
                Field::Value(r#"{"command":"ls","env":{"A":"1"},"timeout":30}"#.into());
        },
    ));
    let rows: Vec<String> = shown(&state, 80)[2..]
        .iter()
        .map(|row| row.trim_end().chars().skip(6).collect())
        .collect();
    assert_eq!(
        rows,
        [
            "Input",
            "command: ls",
            "env:",
            "{",
            "  \"A\": \"1\"",
            "}",
            "timeout: 30"
        ]
    );
}

/// A completed edit with `title` and a diff of `path`.
fn edit_of(title: &str, path: &str, old: Option<&str>) -> Event {
    call("a", title, ToolKind::Edit, ToolStatus::Completed, |call| {
        call.content = Field::Value(vec![ToolContent::Diff(Diff {
            path: path.into(),
            old_text: old.map(str::to_owned),
            new_text: "x".into(),
        })]);
    })
}

// Scenario: tool-calls > Header of a diff > Title names the path
#[test]
fn title_names_the_path() {
    let mut state = rows_state(Detail::Compact, |_| {});
    state.update(edit_of("Edit src/a.rs", "/work/src/a.rs", Some("y")));
    let body = body_of(&state);
    assert!(!body.iter().any(|row| row == "src/a.rs"), "{body:?}");
    assert_eq!(body[0], "1   - y");
}

// Scenario: tool-calls > Header of a diff > Title names a new file
#[test]
fn title_names_a_new_file() {
    let mut state = rows_state(Detail::Compact, |_| {});
    state.update(edit_of("Write notes.txt", "/work/notes.txt", None));
    let body = body_of(&state);
    assert!(
        !body.iter().any(|row| row.contains("(new file)")),
        "{body:?}"
    );
}

// Scenario: tool-calls > Header of a diff > Path inside a longer word
#[test]
fn path_inside_a_longer_word() {
    let mut state = rows_state(Detail::Compact, |_| {});
    state.update(edit_of("Edit beta.rs", "/work/a.rs", Some("y")));
    assert_eq!(body_of(&state)[0], "a.rs");
}

// Requirement: tool-calls > Explored row: an item that shows no row does not separate two reads.
// Scenario: tool-calls > Kinds > Think tool call with hidden thoughts
#[test]
fn a_hidden_think_call_between_two_reads_is_not_in_the_explored_row() {
    let mut state = rows_state(Detail::Compact, |s| {
        s.transcript.thoughts = Thoughts::Hidden
    });
    state.update(completed_read("a"));
    state.update(call(
        "k",
        "Plan the steps",
        ToolKind::Think,
        ToolStatus::Failed,
        |_| {},
    ));
    state.update(call(
        "b",
        "Read b",
        ToolKind::Read,
        ToolStatus::Completed,
        |_| {},
    ));
    assert_eq!(
        shown(&state, 80),
        [format!(" ⌕  Explored 2 files{}✓", " ".repeat(58))]
    );
    state.update(status_of("k", ToolStatus::InProgress));
    let rows = shown(&state, 80);
    assert_eq!(
        row_and_fact(&rows[0]),
        ("Explored 2 files".into(), "✓".into())
    );
}

// Requirement: tool-calls > Opened Explored row: one child row for each tool call, and no body on a child row.
// Requirement: tool-calls > Output of an Explored row: the content of a failed tool call shows as a body.
#[test]
fn the_child_rows_of_an_opened_explored_row_touch_and_the_failed_body_follows_them() {
    let mut state = rows_state(Detail::Full, |s| s.transcript.failed_output_lines = 3);
    state.update(completed_read("a"));
    state.update(call(
        "b",
        "Read b",
        ToolKind::Read,
        ToolStatus::Failed,
        |call| {
            call.content = text_content(&numbered("e", 1..=5).join("\n"));
        },
    ));
    state.update(completed_read("c"));
    let rows: Vec<String> = shown(&state, 80)
        .iter()
        .map(|row| row_and_fact(row).0)
        .collect();
    assert_eq!(
        rows[..4],
        ["Explored 3 files", "≡ Read a", "≡ Read b", "≡ Read c"]
    );
    assert_eq!(
        shown(&state, 80)[4..],
        ["", "      … +2 lines", "      e3", "      e4", "      e5"]
    );
}

// Requirement: tool-calls > Mode switch tool call: the new mode is that of the first mode update.
#[test]
fn an_update_of_another_option_does_not_end_the_mode_switch() {
    let mut state = rows_state(Detail::Compact, |_| {});
    let options = |mode: &str, model: &str| {
        let value = |name: &str| lott_core::model::SelectValue {
            id: name.to_lowercase(),
            name: name.into(),
            description: None,
            group: None,
        };
        let option =
            |category: &str, current: &str, values: &[&str]| lott_core::model::ConfigOption {
                id: category.into(),
                name: category.into(),
                description: None,
                category: Some(category.into()),
                value: lott_core::model::ConfigValue::Select {
                    current: current.to_lowercase(),
                    values: values.iter().map(|name| value(name)).collect(),
                },
            };
        update(
            "s1",
            SessionUpdate::ConfigOptions(vec![
                option("mode", mode, &["Plan", "Code"]),
                option("model", model, &["Fast", "Slow"]),
            ]),
        )
    };
    state.update(options("Plan", "Fast"));
    state.update(call(
        "m",
        "Switch",
        ToolKind::SwitchMode,
        ToolStatus::InProgress,
        |_| {},
    ));
    state.update(options("Plan", "Slow"));
    assert_eq!(row_and_fact(&shown(&state, 80)[0]).0, "Plan →");
    state.update(options("Code", "Slow"));
    assert_eq!(row_and_fact(&shown(&state, 80)[0]).0, "Plan → Code");
}

// Requirement: tool-calls > Diff in compact detail: the key of `diff.review` from the key map.
#[test]
fn the_row_under_a_cut_diff_names_the_key_of_the_hint_rule() {
    let mut state = rows_state(Detail::Compact, |s| {
        s.transcript.diff_lines = 1;
        s.keys
            .entry("global".into())
            .or_default()
            .insert("diff.review".into(), vec!["f4".into(), "ctrl+r".into()]);
    });
    state.update(edit_of("Edit a.rs", "/work/a.rs", Some("y\nz")));
    let body = body_of(&state);
    assert_eq!(
        body.last().map(String::as_str),
        Some("… +2 lines · Ctrl+R review"),
        "{body:?}"
    );
}

// Scenario: transcript > Blocks that are not text > Resource link in full detail
#[test]
fn a_resource_link_in_full_detail_shows_its_uri_and_its_description() {
    let mut settings = compact_settings();
    settings.transcript.detail = Detail::Full;
    let mut state = State::new(settings, Vec::new());
    state.update(opened("s1"));
    state.update(update(
        "s1",
        SessionUpdate::MessageChunk {
            kind: MessageKind::Agent,
            id: Some("m1".into()),
            block: ContentBlock::ResourceLink {
                name: "spec".into(),
                title: None,
                description: Some("The API spec".into()),
                uri: "https://a.example/spec".into(),
                size: None,
                mime_type: None,
            },
        },
    ));

    let rows = transcript_rows(&state, 60, 10);
    assert_eq!(
        &rows[..3],
        [
            " ◇  ↗ spec",
            "    https://a.example/spec",
            "    The API spec"
        ]
    );
}

// Scenario: app-shell > Gutter and text column > Plane in the last column
#[test]
fn the_plane_and_the_half_row_of_a_user_message_reach_the_last_column() {
    let mut state = State::new(compact_settings(), Vec::new());
    state.update(opened("s1"));
    typed(&mut state, "hi");
    state.update(key("enter"));

    let terminal = draw(&state, 80, 12);
    let buffer = terminal.backend().buffer();
    assert_eq!(buffer[(79, 1)].symbol(), " ");
    assert_eq!(buffer[(79, 1)].bg, Color::DarkGray);
    assert_eq!(buffer[(79, 0)].symbol(), "▄");
}

// ---- The quiet look: the run rows and their child rows. ----

const DIFF_ADDED: Color = Color::Rgb(0x9a, 0xe0, 0xad);
const DIFF_REMOVED: Color = Color::Rgb(0xf5, 0xa3, 0xa3);

/// The tool calls of the scenario `All segments`.
fn all_segments(state: &mut State) {
    use ToolKind::{Edit, Execute, Read, Search};
    use ToolStatus::{Completed, Failed, InProgress};
    for (id, kind, status) in [
        ("e1", Edit, Completed),
        ("e2", Edit, Completed),
        ("x1", Execute, Failed),
        ("x2", Execute, Completed),
        ("x3", Execute, Completed),
        ("r1", Read, Completed),
        ("r2", Read, Completed),
        ("r3", Read, Completed),
        ("s1", Search, Completed),
        ("r4", Read, InProgress),
    ] {
        state.update(call(id, id, kind, status, |_| {}));
    }
}

/// A completed edit and a failed command: the run of the opened row tests.
fn edit_and_failed_command(state: &mut State) {
    state.update(call(
        "a",
        "Edit src/a.rs",
        ToolKind::Edit,
        ToolStatus::Completed,
        |call| {
            call.content = Field::Value(vec![ToolContent::Diff(lott_core::model::Diff {
                path: "/work/src/a.rs".into(),
                old_text: Some("let a = 1;\n".into()),
                new_text: "let a = 2;\n".into(),
            })]);
        },
    ));
    state.update(call(
        "b",
        "cargo test",
        ToolKind::Execute,
        ToolStatus::Failed,
        |_| {},
    ));
}

/// Open the run row in the viewer, and with `show` the detail of its first
/// child row. Then close the viewer.
fn open_run(state: &mut State, show: bool) {
    let shown: &[&str] = if show { &["j", "enter"] } else { &[] };
    for name in ["f3", "g", "enter"].iter().chain(shown).chain(&["esc"]) {
        state.update(key(name));
    }
}

/// The columns of `text` in the row `y`, which holds only cells of one column.
fn columns_of(buffer: &Buffer, y: u16, text: &str) -> std::ops::Range<u16> {
    let row = row_text(buffer, y);
    let at = row
        .find(text)
        .unwrap_or_else(|| panic!("no {text:?} in {row:?}"));
    let from = u16::try_from(row[..at].chars().count()).unwrap();
    from..from + u16::try_from(text.chars().count()).unwrap()
}

/// Check that each cell of `text` in the row `y` has the colour `colour`.
fn assert_colour(buffer: &Buffer, y: u16, text: &str, colour: Color) {
    for x in columns_of(buffer, y, text) {
        assert_eq!(buffer[(x, y)].fg, colour, "column {x} of {text:?}");
    }
}

// Scenario: tool-calls > Words of a run row > Roles of the segments
// Scenario: themes > Colour roles > Role table
#[test]
fn each_segment_of_a_run_row_has_the_colour_of_its_role() {
    let mut state = rgb_with(|settings| settings.transcript.detail = Detail::Quiet);
    for (id, status) in [("a", ToolStatus::Failed), ("b", ToolStatus::InProgress)] {
        state.update(call(id, id, ToolKind::Execute, status, |_| {}));
    }
    let terminal = draw(&state, 80, 12);
    let buffer = terminal.backend().buffer();
    assert!(row_text(buffer, 0).starts_with(" ▸  Ran 2 commands, 1 running, 1 failed "));
    assert_eq!(buffer[(1, 0)].fg, DIM, "gutter");
    assert_colour(buffer, 0, "Ran 2 commands, ", DIM);
    assert_colour(buffer, 0, "1 running", JADE);
    assert_colour(buffer, 0, "1 failed", ERROR);
    let running = columns_of(buffer, 0, "1 running");
    for x in [running.start - 2, running.end] {
        assert_eq!(buffer[(x, 0)].symbol(), ",");
        assert_eq!(buffer[(x, 0)].fg, DIM, "the comma in column {x}");
    }
}

// Scenario: tool-calls > Status of a run row > Running run row
#[test]
fn a_running_run_row_ends_with_the_running_icon_and_the_seconds() {
    let mut state = rows_state(Detail::Quiet, |_| {});
    let base = Instant::now();
    state.update_at(
        call(
            "a",
            "cargo test",
            ToolKind::Execute,
            ToolStatus::InProgress,
            |_| {},
        ),
        base,
    );
    let mut terminal = Terminal::new(TestBackend::new(80, 12)).unwrap();
    terminal
        .draw(|frame| lott_tui::view_at(&state, frame, base + Duration::from_secs(3)))
        .expect("the screen draws");
    let row = row_text(terminal.backend().buffer(), 0);
    assert!(row.starts_with(" ▸  Ran 1 command, 1 running "), "{row:?}");
    assert!(row.ends_with("● 3s "), "{row:?}");
}

// Scenario: tool-calls > Words of a run row > All segments
#[test]
fn a_run_row_with_all_segments_has_the_running_icon_at_the_right_edge() {
    let mut state = rows_state(Detail::Quiet, |_| {});
    all_segments(&mut state);
    let terminal = draw(&state, 100, 10);
    assert_snapshot!(terminal.backend(), @r#"
    " ▸  Edited 2 files, ran 3 commands, explored 4 files, 1 search, 1 running, 1 failed               ● "
    "                                                                                                    "
    "                                                                                                    "
    "                                                                                                    "
    "                                                                                                    "
    "                                                                                                    "
    "────────────────────────────────────────────────────────────────────────────────────────────────────"
    " »                                                                                                ⏎ "
    "────────────────────────────────────────────────────────────────────────────────────────────────────"
    " Enter send  F3 select  ? keys                                                                      "
    "#);
}

// Scenario: tool-calls > Status of a run row > Failed and open tool calls
#[test]
fn a_run_row_with_a_failed_command_and_an_open_read_has_the_running_icon() {
    let mut state = rows_state(Detail::Quiet, |_| {});
    for (id, kind, status) in [
        ("a", ToolKind::Execute, ToolStatus::Failed),
        ("b", ToolKind::Read, ToolStatus::InProgress),
    ] {
        state.update(call(id, id, kind, status, |_| {}));
    }
    let terminal = draw(&state, 80, 12);
    let row = row_text(terminal.backend().buffer(), 0);
    assert!(row.contains("1 failed"), "{row:?}");
    assert!(row.ends_with("● "), "{row:?}");
}

// Scenario: tool-calls > Status of a run row > Failed tool call and no open one
#[test]
fn a_run_row_with_a_failed_edit_and_no_open_call_ends_with_the_failed_icon() {
    let mut state = rows_state(Detail::Quiet, |_| {});
    for (id, kind, status) in [
        ("a", ToolKind::Edit, ToolStatus::Failed),
        ("b", ToolKind::Read, ToolStatus::Completed),
    ] {
        state.update(call(id, id, kind, status, |_| {}));
    }
    let terminal = draw(&state, 80, 12);
    let row = row_text(terminal.backend().buffer(), 0);
    assert!(row.ends_with("✗ "), "{row:?}");
}

// Scenario: tool-calls > Opened run row > Open a run row
#[test]
fn enter_on_a_run_row_of_an_edit_and_a_read_shows_two_child_rows() {
    let mut state = rows_state(Detail::Quiet, |_| {});
    for (id, title, kind) in [
        ("a", "Edit src/a.rs", ToolKind::Edit),
        ("b", "Read src/b.rs", ToolKind::Read),
    ] {
        state.update(call(id, title, kind, ToolStatus::Completed, |_| {}));
    }
    // The cursor of the viewer is on the run row, and the viewer stays open.
    for name in ["f3", "g", "enter"] {
        state.update(key(name));
    }
    let terminal = draw(&state, 60, 10);
    assert_snapshot!(terminal.backend(), @r#"
    "── Transcript ─────────────────────────────── item 1 of 3 ──"
    "▌▾  Edited 1 file, explored 1 file                        ✓ "
    "▌   ✎ Edit src/a.rs                                       ✓ "
    "▌   ≡ Read src/b.rs                                       ✓ "
    "                                                            "
    " Enter fold  [ ] tool  a all  Esc close                     "
    "────────────────────────────────────────────────────────────"
    " »                                                        ⏎ "
    "────────────────────────────────────────────────────────────"
    "                                                            "
    "#);
}

// Scenario: tool-calls > Opened run row > Facts of a child row
#[test]
fn the_child_row_of_a_new_file_shows_its_facts_and_no_diff() {
    let mut state = rows_state(Detail::Quiet, |_| {});
    state.update(new_file(
        "Write src/lexer.rs",
        "/work/src/lexer.rs",
        "one\ntwo\nthree",
    ));
    open_run(&mut state, false);
    let terminal = draw(&state, 60, 10);
    assert_snapshot!(terminal.backend(), @r#"
    " ▾  Edited 1 file                                         ✓ "
    "    ✎ Write src/lexer.rs · +3 −0 · new file               ✓ "
    "                                                            "
    "                                                            "
    "                                                            "
    "                                                            "
    "────────────────────────────────────────────────────────────"
    " »                                                        ⏎ "
    "────────────────────────────────────────────────────────────"
    " Enter send  F3 select  ? keys                              "
    "#);
}

// Scenario: themes > Colour roles > Role table
#[test]
fn the_parts_of_an_opened_run_have_the_colours_of_their_roles() {
    let mut state = rgb_with(|settings| settings.transcript.detail = Detail::Quiet);
    edit_and_failed_command(&mut state);
    open_run(&mut state, false);
    let terminal = draw(&state, 60, 12);
    let buffer = terminal.backend().buffer();
    assert_eq!(buffer[(1, 0)].symbol(), "▾");
    assert_eq!(buffer[(1, 0)].fg, JADE, "the open item icon has `accent`");
    assert_eq!(buffer[(4, 1)].symbol(), "✎");
    assert_eq!(buffer[(4, 1)].fg, DIM, "gutter");
    assert_colour(buffer, 1, "Edit src/a.rs · ", DIM);
    // The diff counts keep the roles of the diff.
    assert_colour(buffer, 1, "+1", DIFF_ADDED);
    assert_colour(buffer, 1, "−1", DIFF_REMOVED);
    assert_colour(buffer, 1, "✓", SUCCESS);
    assert_colour(buffer, 2, "✗", ERROR);
}

// Scenario: tool-calls > Words of a run row > Words at 40 columns
#[test]
fn the_words_of_a_run_row_are_cut_at_40_columns() {
    let mut state = rows_state(Detail::Quiet, |_| {});
    all_segments(&mut state);
    let terminal = draw(&state, 40, 10);
    assert_snapshot!(terminal.backend(), @r#"
    " ▸  Edited 2 files, ran 3 commands,…  ● "
    "                                        "
    "                                        "
    "                                        "
    "                                        "
    "                                        "
    "────────────────────────────────────────"
    " »                                    ⏎ "
    "────────────────────────────────────────"
    " Enter send  F3 select  ? keys          "
    "#);
}

// Scenario: tool-calls > Opened run row > Child row at the smallest screen
#[test]
fn an_opened_run_at_the_smallest_screen() {
    let mut state = rows_state(Detail::Quiet, |_| {});
    let base = Instant::now();
    state.update_at(
        call(
            "a",
            "Edit src/lib.rs",
            ToolKind::Edit,
            ToolStatus::InProgress,
            |_| {},
        ),
        base,
    );
    state.update_at(
        status_of("a", ToolStatus::Completed),
        base + Duration::from_millis(1200),
    );
    open_run(&mut state, false);
    let terminal = draw(&state, 40, 10);
    assert_snapshot!(terminal.backend(), @r#"
    " ▾  Edited 1 file                ✓ 1.2s "
    "    ✎ Edit src/lib.rs            ✓ 1.2s "
    "                                        "
    "                                        "
    "                                        "
    "                                        "
    "────────────────────────────────────────"
    " »                                    ⏎ "
    "────────────────────────────────────────"
    " Enter send  F3 select  ? keys          "
    "#);
}

// Scenario: tool-calls > Body of a tool row > Body of a child row
#[test]
fn a_shown_child_row_at_16_colours() {
    let mut state = rows_state(Detail::Quiet, |settings| {
        settings.ui.theme = Some("terminal".into());
        settings.ui.colors = lott_core::settings::Colors::Ansi16;
    });
    edit_and_failed_command(&mut state);
    open_run(&mut state, true);
    let terminal = draw(&state, 60, 14);
    assert_snapshot!(terminal.backend(), @r#"
    " ▾  Edited 1 file, ran 1 command, 1 failed                ✗ "
    "    ✎ Edit src/a.rs · +1 −1                               ✓ "
    "                                                            "
    "      1   - let a = 1;                                      "
    "        1 + let a = 2;                                      "
    "                                                            "
    "    ▷ cargo test                                          ✗ "
    "                                                            "
    "                                                            "
    "                                                            "
    "────────────────────────────────────────────────────────────"
    " »                                                        ⏎ "
    "────────────────────────────────────────────────────────────"
    " Enter send  F3 select  ? keys                              "
    "#);
    for cell in &terminal.backend().buffer().content {
        for colour in [cell.fg, cell.bg] {
            assert!(
                !matches!(colour, Color::Rgb(..) | Color::Indexed(16..)),
                "{colour:?} is not one of 16 colours"
            );
        }
    }
}

// Scenario: accessibility > Colour is never the only signal > Signal table
#[test]
fn a_run_row_with_no_colour_says_running_and_failed() {
    let mut state = rows_state(Detail::Quiet, |settings| {
        settings.ui.colors = lott_core::settings::Colors::None;
    });
    all_segments(&mut state);
    let terminal = draw(&state, 100, 10);
    let buffer = terminal.backend().buffer();
    let row = row_text(buffer, 0);
    assert!(row.contains("1 running, 1 failed"), "{row:?}");
    assert!(row.trim_end().ends_with('●'), "the status icon: {row:?}");
    for cell in &buffer.content {
        assert_eq!((cell.fg, cell.bg), (Color::Reset, Color::Reset));
    }
}

// Scenario: tool-calls > Run row > Run row icon
#[test]
fn a_folded_run_row_of_one_edit_has_the_icon_of_each_form() {
    for (ascii, icon) in [(false, "▸"), (true, ">")] {
        let mut state = rows_state(Detail::Quiet, |settings| settings.ui.ascii = ascii);
        state.update(call(
            "a",
            "Edit src/a.rs",
            ToolKind::Edit,
            ToolStatus::Completed,
            |_| {},
        ));
        let terminal = draw(&state, 60, 10);
        let buffer = terminal.backend().buffer();
        assert_eq!(buffer[(1, 0)].symbol(), icon);
        assert_eq!(columns_of(buffer, 0, "Edited 1 file").start, 4);
    }
}

// Requirement: accessibility > ASCII symbols: an opened run has only ASCII.
#[test]
fn an_opened_run_in_ascii() {
    let mut state = rows_state(Detail::Quiet, |settings| settings.ui.ascii = true);
    edit_and_failed_command(&mut state);
    open_run(&mut state, false);
    let terminal = draw(&state, 60, 10);
    assert_snapshot!(terminal.backend(), @r#"
    " v  Edited 1 file, ran 1 command, 1 failed                x "
    "    e Edit src/a.rs - +1 -1                               + "
    "    $ cargo test                                          x "
    "                                                            "
    "                                                            "
    "                                                            "
    "------------------------------------------------------------"
    " >                                                        < "
    "------------------------------------------------------------"
    " Enter send  F3 select  ? keys                              "
    "#);
    for y in 0..3 {
        let row = row_text(terminal.backend().buffer(), y);
        assert!(row.is_ascii(), "{row:?}");
    }
}

/// The default settings with compact detail: a scenario that names no detail
/// starts in compact detail.
fn compact_settings() -> Settings {
    let mut settings = Settings::default();
    settings.transcript.detail = Detail::Compact;
    settings
}
