//! The view rules of the `permissions` capability, on a backend in memory.
//! The scenarios have their tests in `lott-core`, `lott-acp` and `lott`. These
//! tests prove that the screen draws the dialog.

use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime};

use lott_core::model::{
    Diff, Field, OptionKind, PendingRequest, PermissionOption, RequestKind, SessionEvent,
    SessionUpdate, ToolCallUpdate, ToolContent,
};
use lott_core::{AgentEvent, Event, Key, State};
use ratatui::Terminal;
use ratatui::backend::TestBackend;

fn screen_rows(state: &State, columns: u16, rows: u16) -> Vec<String> {
    let mut terminal = Terminal::new(TestBackend::new(columns, rows)).unwrap();
    terminal
        .draw(|frame| lott_tui::view(state, frame))
        .expect("the screen draws");
    let buffer = terminal.backend().buffer();
    let width = usize::from(buffer.area.width);
    buffer
        .content
        .chunks(width)
        .map(|row| {
            row.iter()
                .map(|cell| cell.symbol())
                .collect::<String>()
                .trim_end()
                .to_owned()
        })
        .collect()
}

fn asking(columns: u16, rows: u16) -> (State, Instant) {
    let base = Instant::now();
    let mut state = State::default();
    state.update_at(Event::Resize { columns, rows }, base);
    state.update_at(
        Event::Agent(AgentEvent::Session(SessionEvent::Opened {
            id: "s1".into(),
            cwd: PathBuf::from("/work"),
            additional_directories: Vec::new(),
        })),
        base,
    );
    let session = |update| {
        Event::Agent(AgentEvent::Session(SessionEvent::Update {
            session: "s1".into(),
            time: Some(SystemTime::UNIX_EPOCH),
            update,
        }))
    };
    state.update_at(
        session(SessionUpdate::ToolCall(Box::new(ToolCallUpdate {
            id: "t1".into(),
            title: Field::Value("Edit a.rs".into()),
            content: Field::Value(vec![ToolContent::Diff(Diff {
                path: "/work/a.rs".into(),
                old_text: Some("old\n".into()),
                new_text: "new\n".into(),
            })]),
            ..ToolCallUpdate::default()
        }))),
        base,
    );
    state.update_at(
        session(SessionUpdate::RequestWaiting(PendingRequest {
            id: "r1".into(),
            kind: RequestKind::Permission {
                details: None,
                tool_call: Some("t1".into()),
                options: vec![
                    PermissionOption {
                        id: "y".into(),
                        name: "Yes".into(),
                        kind: OptionKind::AllowOnce,
                    },
                    PermissionOption {
                        id: "n".into(),
                        name: "No".into(),
                        kind: OptionKind::RejectOnce,
                    },
                ],
            },
        })),
        base,
    );
    (state, base)
}

#[test]
fn the_dialog_replaces_the_composer_rows() {
    let (state, _) = asking(60, 16);
    let rows = screen_rows(&state, 60, 16);
    let text = rows.join("\n");
    assert!(text.contains("Permission · Edit a.rs"), "{text}");
    assert!(text.contains("- old"), "{text}");
    assert!(text.contains("+ new"), "{text}");
    assert!(text.contains("❯ 1. [y] Yes"), "{text}");
    assert!(
        text.contains("Esc: interrupt · Ctrl+F: full view"),
        "{text}"
    );
    assert!(!text.contains("Ask "), "the composer is not drawn: {text}");
}

#[test]
fn the_full_view_takes_the_screen_above_the_footer() {
    let (mut state, base) = asking(60, 16);
    state.update_at(
        Event::Key(Key::parse("ctrl+f").unwrap()),
        base + Duration::from_millis(10),
    );
    let rows = screen_rows(&state, 60, 16);
    assert!(rows[0].starts_with('┌'), "{rows:?}");
    assert!(rows[1].contains("Permission · Edit a.rs"), "{rows:?}");
    assert!(rows[13].contains("Esc: back"), "{rows:?}");
    assert!(rows[14].starts_with('└'), "{rows:?}");
    assert!(!rows[15].is_empty(), "the footer stays: {rows:?}");
}

#[test]
fn an_overlay_sets_the_dialog_aside_and_the_composer_rows_say_so() {
    let (mut state, base) = asking(60, 16);
    state.update_at(
        Event::Key(Key::parse("f2").unwrap()),
        base + Duration::from_millis(10),
    );
    let text = screen_rows(&state, 60, 16).join("\n");
    assert!(
        text.contains("A request waits. Close this view to answer."),
        "{text}"
    );
    assert!(!text.contains("❯ 1."), "{text}");
}
