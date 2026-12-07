//! The view rules of the `elicitation` capability, on a backend in memory.
//! The scenarios have their tests in `lott-core`, `lott-acp` and `lott`. These
//! tests prove that the screen draws the dialog.

use std::path::PathBuf;
use std::time::{Instant, SystemTime};

use lott_core::model::{
    FieldKind, FormField, FormSchema, PendingRequest, Question, QuestionMode, RequestKind,
    SessionEvent, SessionUpdate,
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

fn field(name: &str) -> FormField {
    FormField {
        name: name.to_owned(),
        title: None,
        description: None,
        required: false,
        kind: FieldKind::Text {
            choices: None,
            min_length: None,
            max_length: None,
            format: None,
            pattern: None,
        },
        default: None,
    }
}

#[test]
fn a_tall_message_leaves_the_controls_on_the_screen() {
    let base = Instant::now();
    let mut state = State::default();
    state.update_at(
        Event::Resize {
            columns: 40,
            rows: 12,
        },
        base,
    );
    state.update_at(
        Event::Agent(AgentEvent::Connected {
            name: "Fake Agent".to_owned(),
        }),
        base,
    );
    state.update_at(
        Event::Agent(AgentEvent::Session(SessionEvent::Opened {
            id: "s1".into(),
            cwd: PathBuf::from("/work"),
            additional_directories: Vec::new(),
        })),
        base,
    );
    let message = (1..=30)
        .map(|n| format!("line {n}"))
        .collect::<Vec<_>>()
        .join("\n");
    state.update_at(
        Event::Agent(AgentEvent::Session(SessionEvent::Update {
            session: "s1".into(),
            time: Some(SystemTime::UNIX_EPOCH),
            update: SessionUpdate::RequestWaiting(PendingRequest {
                id: "q1".into(),
                kind: RequestKind::Question(Box::new(Question {
                    message,
                    mode: QuestionMode::Form(FormSchema {
                        title: None,
                        description: None,
                        fields: vec![field("first"), field("second")],
                    }),
                    tool_call: None,
                    complete: false,
                })),
            }),
        })),
        base,
    );
    state.update_at(
        Event::Key(Key::parse("tab").unwrap()),
        base + std::time::Duration::from_millis(500),
    );

    let rows = screen_rows(&state, 40, 12);
    let screen = rows.join("\n");

    assert!(screen.contains("Question from Fake Agent"), "{screen}");
    assert!(screen.contains("second"), "{screen}");
    assert!(screen.contains("[ Submit ]  [ Decline ]"), "{screen}");
}
