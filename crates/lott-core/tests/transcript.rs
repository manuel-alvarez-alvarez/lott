//! State and layout tests of the `transcript` capability: message assembly,
//! blocks, thoughts, detail, width, follow, scroll, resize and loading.

use std::path::PathBuf;
use std::time::SystemTime;

use lott_core::action;
use lott_core::model::{
    Activity, CompactionStatus, CompactionUpdate, ContentBlock, Field, MessageKind, Note, NoteKind,
    Notice, PendingRequest, PromptId, ReportedState, RequestKind, SessionEvent, SessionUpdate,
    Severity, StateReport, ToolCallId, ToolCallUpdate, ToolStatus,
};
use lott_core::settings::{Detail, Thoughts};
use lott_core::transcript::RowBg;
use lott_core::{AgentEvent, Event, Key, KeyCode, Settings, State};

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

fn user_chunk(id: Option<&str>, text: &str) -> SessionUpdate {
    SessionUpdate::MessageChunk {
        kind: MessageKind::User,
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

fn tool_call(id: &str, title: &str, status: ToolStatus) -> SessionUpdate {
    SessionUpdate::ToolCall(Box::new(ToolCallUpdate {
        id: ToolCallId::from(id),
        title: Field::Value(title.into()),
        status: Field::Value(status),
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

fn lines(state: &State, width: u16, height: u16) -> Vec<String> {
    state
        .transcript_frame(width, height)
        .rows
        .into_iter()
        .map(|row| row.plain_text())
        .collect()
}

// Scenario: transcript > Prompt of the user in the timeline > Agent that sends no echo
#[test]
fn submitting_a_prompt_puts_the_user_message_in_the_timeline_before_the_answer() {
    let mut state = State::default();
    state.update(opened("s1"));
    typed(&mut state, "fix the test");
    state.update(key("enter"));

    let before_answer = lines(&state, 80, 20);
    assert_eq!(before_answer, ["> fix the test"]);

    state.update(update("s1", agent_chunk(None, "ok")));
    let after_answer = lines(&state, 80, 20);
    assert_eq!(after_answer, ["> fix the test", "", "ok"]);
}

// Scenario: transcript > Echo of the prompt in v1 > Echo with the same text
#[test]
fn a_v1_echo_after_submit_replaces_without_duplicating_the_prompt() {
    let mut state = State::default();
    state.update(opened("s1"));
    typed(&mut state, "fix the test");
    state.update(key("enter"));
    // Even if `Machine` also emits `PromptSent` for the same prompt ID, it stays one item.
    state.update(update(
        "s1",
        SessionUpdate::PromptSent {
            prompt: PromptId(1),
            content: vec![ContentBlock::Text("fix the test".into())],
        },
    ));
    state.update(update("s1", user_chunk(None, "fix the test")));

    assert_eq!(state.visible().unwrap().timeline.items().len(), 1);
    assert_eq!(lines(&state, 80, 20), ["> fix the test"]);
}

// Scenario: transcript > Echo of the prompt in v1 > Echo in two chunks with other text
#[test]
fn a_two_chunk_echo_replaces_first_and_appends_second() {
    let mut state = State::default();
    state.update(opened("s1"));
    typed(&mut state, "fix it");
    state.update(key("enter"));
    state.update(update("s1", user_chunk(None, "fix it ")));
    state.update(update("s1", user_chunk(None, "[1 file]")));

    assert_eq!(state.visible().unwrap().timeline.items().len(), 1);
    assert_eq!(lines(&state, 80, 20), ["> fix it [1 file]"]);
}

// Scenario: transcript > Prompt with a message ID > Response before the user message
#[test]
fn prompt_accepted_before_user_message_updates_the_prompt_in_place() {
    let mut state = State::default();
    state.update(opened("s1"));
    typed(&mut state, "fix");
    state.update(key("enter"));
    state.update(update(
        "s1",
        SessionUpdate::PromptAccepted {
            prompt: PromptId(1),
            message_id: "u1".into(),
        },
    ));
    state.update(update(
        "s1",
        SessionUpdate::Message {
            kind: MessageKind::User,
            id: "u1".into(),
            content: Field::Value(vec![ContentBlock::Text("fix (2 files)".into())]),
        },
    ));

    assert_eq!(state.visible().unwrap().timeline.items().len(), 1);
    assert_eq!(lines(&state, 80, 20), ["> fix (2 files)"]);
}

// Scenario: transcript > Prompt with a message ID > User message before the response
#[test]
fn user_message_before_prompt_accepted_merges_into_the_prompt_place() {
    let mut state = State::default();
    state.update(opened("s1"));
    typed(&mut state, "fix");
    state.update(key("enter"));
    state.update(update(
        "s1",
        SessionUpdate::Message {
            kind: MessageKind::User,
            id: "u1".into(),
            content: Field::Value(vec![ContentBlock::Text("fix".into())]),
        },
    ));
    state.update(update(
        "s1",
        SessionUpdate::PromptAccepted {
            prompt: PromptId(1),
            message_id: "u1".into(),
        },
    ));

    assert_eq!(state.visible().unwrap().timeline.items().len(), 1);
    assert_eq!(lines(&state, 80, 20), ["> fix"]);
}

// Scenario: transcript > Thoughts toggle > Show the thoughts
#[test]
fn alt_t_toggles_thoughts_mode_and_sets_footer_message() {
    let mut state = folded_thoughts();
    state.update(opened("s1"));
    state.update(update("s1", thought_chunk(None, "one\n\ntwo")));

    assert_eq!(lines(&state, 80, 20), ["▸ Thought: one"]);

    state.update(key("alt+t"));
    assert_eq!(state.footer_message(), Some("Thoughts shown"));
    assert_eq!(lines(&state, 80, 20), ["one", "", "two"]);

    state.update(key("alt+t"));
    assert_eq!(state.footer_message(), Some("Thoughts folded"));
    assert_eq!(lines(&state, 80, 20), ["▸ Thought: one"]);
}

// Scenario: transcript > Thoughts toggle > Other session keeps its mode
#[test]
fn toggling_thoughts_in_session_a_leaves_session_b_folded() {
    let mut state = folded_thoughts();
    state.update(Event::Agent(AgentEvent::Connected {
        name: "Fake".into(),
    }));
    // Session B exists with a thought before session A opens.
    state.update(opened("b"));
    state.update(update("b", thought_chunk(None, "plan B\n\nstep 2")));

    // Open session A and make it visible.
    state.update(Event::Run(action::action("session.new").unwrap()));
    state.update(session_event(SessionEvent::Started {
        local: lott_core::model::LocalId(2),
        id: "a".into(),
        cwd: PathBuf::from("/work"),
        additional_directories: Vec::new(),
        config_options: Vec::new(),
    }));
    assert_eq!(state.visible().unwrap().id.0, "a");
    state.update(update("a", thought_chunk(None, "plan A\n\nstep 2")));
    state.update(Event::Run(
        action::action("transcript.thoughts_toggle").unwrap(),
    ));
    assert_eq!(lines(&state, 80, 20), ["plan A", "", "step 2"]);

    // Make session B visible by closing session A.
    state.update(session_event(SessionEvent::Closed { id: "a".into() }));
    assert_eq!(state.visible().unwrap().id.0, "b");
    assert_eq!(lines(&state, 80, 20), ["▸ Thought: plan B"]);
}

// Scenario: transcript > Detail of a session view > Full detail shows a folded thought
#[test]
fn full_detail_shows_a_folded_thought_without_changing_thoughts_mode() {
    let mut settings = Settings::default();
    settings.transcript.thoughts = Thoughts::Folded;
    settings.transcript.detail = Detail::Full;
    let mut state = State::new(settings, Vec::new());
    state.update(opened("s1"));
    state.update(update("s1", thought_chunk(None, "one\n\ntwo")));

    assert_eq!(lines(&state, 80, 20), ["one", "", "two"]);
}

// Scenario: transcript > Detail toggle > Toggle to full detail
#[test]
fn ctrl_o_toggles_detail_between_compact_and_full() {
    let mut state = folded_thoughts();
    state.update(opened("s1"));
    state.update(update("s1", thought_chunk(None, "one\n\ntwo")));
    assert_eq!(state.visible().unwrap().detail(), Detail::Compact);

    state.update(key("ctrl+o"));
    assert_eq!(state.visible().unwrap().detail(), Detail::Full);
    assert_eq!(state.footer_message(), Some("Full detail"));
    assert_eq!(lines(&state, 80, 20), ["one", "", "two"]);

    state.update(key("ctrl+o"));
    assert_eq!(state.visible().unwrap().detail(), Detail::Compact);
    assert_eq!(state.footer_message(), Some("Compact detail"));
    assert_eq!(lines(&state, 80, 20), ["▸ Thought: one"]);
}

// Scenario: transcript > Detail toggle > Other session keeps its detail
#[test]
fn toggling_detail_in_session_a_leaves_session_b_compact() {
    let mut state = folded_thoughts();
    state.update(Event::Agent(AgentEvent::Connected {
        name: "Fake".into(),
    }));
    state.update(opened("b"));
    state.update(update("b", thought_chunk(None, "first\n\nsecond")));

    state.update(Event::Run(action::action("session.new").unwrap()));
    state.update(session_event(SessionEvent::Started {
        local: lott_core::model::LocalId(2),
        id: "a".into(),
        cwd: PathBuf::from("/work"),
        additional_directories: Vec::new(),
        config_options: Vec::new(),
    }));
    assert_eq!(state.visible().unwrap().id.0, "a");
    state.update(Event::Run(
        action::action("transcript.detail_toggle").unwrap(),
    ));
    assert_eq!(state.visible().unwrap().detail(), Detail::Full);

    state.update(session_event(SessionEvent::Closed { id: "a".into() }));
    assert_eq!(state.visible().unwrap().id.0, "b");
    assert_eq!(state.visible().unwrap().detail(), Detail::Compact);
    assert_eq!(lines(&state, 80, 20), ["▸ Thought: first"]);
}

// Scenario: transcript > Scroll actions > Half a page
#[test]
fn page_up_scrolls_up_by_half_the_transcript_height() {
    let mut state = State::default();
    state.update(Event::Resize {
        columns: 80,
        rows: 24,
    });
    state.update(opened("s1"));
    // 200 rows: 200 consecutive notes (no empty row between notes).
    for i in 1..=200 {
        state.update(update(
            "s1",
            SessionUpdate::Note(Note {
                kind: NoteKind::Information,
                text: format!("row {i}"),
            }),
        ));
    }
    // At the end, transcript (20 rows) shows rows 181..=200.
    let before = lines(&state, 80, 20);
    assert_eq!(before.first().unwrap(), "· row 181");
    assert_eq!(before.last().unwrap(), "· row 200");

    state.update(key("pageup"));

    let after = lines(&state, 80, 20);
    assert_eq!(after.first().unwrap(), "· row 171");
    assert_eq!(after.last().unwrap(), "· row 190");
}

// Scenario: transcript > Scroll actions > Scroll while a permission dialog is open
#[test]
fn page_up_scrolls_while_a_permission_dialog_waits_without_answering_it() {
    let mut state = State::default();
    state.update(Event::Resize {
        columns: 80,
        rows: 24,
    });
    state.update(opened("s1"));
    state.update(running("s1"));
    for i in 1..=60 {
        state.update(update(
            "s1",
            SessionUpdate::Note(Note {
                kind: NoteKind::Information,
                text: format!("row {i}"),
            }),
        ));
    }
    state.update(update(
        "s1",
        SessionUpdate::RequestWaiting(PendingRequest {
            id: "req-1".into(),
            kind: RequestKind::Permission {
                details: None,
                tool_call: Some("t1".into()),
                options: Vec::new(),
            },
        }),
    ));
    state.take_commands();
    let before_last = lines(&state, 80, 19).last().cloned().unwrap();
    assert_eq!(before_last, "· row 60");

    state.update(key("pageup"));

    let after_last = lines(&state, 80, 19).last().cloned().unwrap();
    assert_ne!(after_last, "· row 60");
    assert_eq!(state.visible().unwrap().requests.len(), 1);
    assert!(state.take_commands().is_empty());
}

// Scenario: transcript > Follow the end > New text while the view follows
#[test]
fn new_text_stays_in_view_while_following_the_end() {
    let mut state = State::default();
    state.update(Event::Resize {
        columns: 80,
        rows: 24,
    });
    state.update(opened("s1"));
    for i in 1..=30 {
        state.update(update(
            "s1",
            SessionUpdate::Note(Note {
                kind: NoteKind::Information,
                text: format!("note {i}"),
            }),
        ));
    }
    state.update(update("s1", agent_chunk(None, "new line")));

    assert_eq!(lines(&state, 80, 20).last().unwrap(), "new line");
}

// Scenario: transcript > Follow the end > New text after a scroll up
#[test]
fn new_text_after_scroll_up_keeps_rows_above_the_last_unchanged() {
    let mut state = State::default();
    state.update(Event::Resize {
        columns: 80,
        rows: 24,
    });
    state.update(opened("s1"));
    for i in 1..=40 {
        state.update(update(
            "s1",
            SessionUpdate::Note(Note {
                kind: NoteKind::Information,
                text: format!("row {i}"),
            }),
        ));
    }
    state.update(key("pageup"));
    let before = lines(&state, 80, 20);

    let fifty_lines = (1..=50)
        .map(|n| format!("extra {n}"))
        .collect::<Vec<_>>()
        .join("\n\n");
    state.update(update("s1", agent_chunk(None, &fifty_lines)));
    let after = lines(&state, 80, 20);

    assert_eq!(&before[..19], &after[..19]);
}

// Scenario: transcript > New items row > Three new items
// Scenario: transcript > New items row > Back to the end
#[test]
fn new_items_while_scrolled_up_show_count_until_ctrl_end() {
    let mut state = State::default();
    state.update(Event::Resize {
        columns: 80,
        rows: 24,
    });
    state.update(opened("s1"));
    for i in 1..=40 {
        state.update(update(
            "s1",
            SessionUpdate::Note(Note {
                kind: NoteKind::Information,
                text: format!("row {i}"),
            }),
        ));
    }
    state.update(key("pageup"));

    state.update(update("s1", agent_chunk(None, "hello")));
    state.update(update(
        "s1",
        tool_call("t1", "Read a.rs", ToolStatus::Completed),
    ));
    state.update(update(
        "s1",
        tool_call("t2", "Read b.rs", ToolStatus::Completed),
    ));

    assert_eq!(lines(&state, 80, 20).last().unwrap(), "↓ 3 new");

    state.update(key("ctrl+end"));
    let at_end = lines(&state, 80, 20);
    assert_eq!(at_end.last().unwrap(), "✓ Read b.rs");
    assert!(at_end.iter().all(|row| !row.contains("↓ 3 new")));
}

// Scenario: transcript > New items row > Item that grows
#[test]
fn growing_an_existing_streaming_message_does_not_show_new_row() {
    let mut state = State::default();
    state.update(Event::Resize {
        columns: 80,
        rows: 24,
    });
    state.update(opened("s1"));
    let initial = (1..=30)
        .map(|n| format!("line {n}"))
        .collect::<Vec<_>>()
        .join("  \n");
    state.update(update("s1", agent_chunk(None, &initial)));
    state.update(key("pageup"));

    state.update(update("s1", agent_chunk(None, "  \nmore streaming text")));

    assert!(lines(&state, 80, 20).iter().all(|row| !row.contains("new")));
}

// Scenario: transcript > Resize > Resize after a scroll up
#[test]
fn resize_after_scroll_up_keeps_the_first_character_of_the_top_row() {
    let mut state = State::default();
    state.update(Event::Resize {
        columns: 100,
        rows: 14,
    });
    state.update(opened("s1"));
    // Paragraphs before Step 4 are ~90 columns wide so they take 1 row at 100 cols and 2 rows at 60 cols.
    let p = "alpha beta gamma delta epsilon zeta eta theta iota kappa lambda mu nu xi omicron pi";
    let msg = (1..=15)
        .map(|n| {
            if n == 6 {
                "Step 4: inspect the listener and socket backlog carefully".to_owned()
            } else {
                format!("Step {n}: {p}")
            }
        })
        .collect::<Vec<_>>()
        .join("\n\n");
    state.update(update("s1", agent_chunk(None, &msg)));
    // Transcript height on 14-row screen (idle, empty draft) is 10 rows.
    // Scroll to top, then down so `Step 4` is at row 0.
    state.update(key("ctrl+home"));
    // Step 1..5 take 5 rows + 5 blank rows = 10 rows -> Step 4 (6th item, index 10) is 2 page-downs of 5!
    state.update(key("pagedown"));
    state.update(key("pagedown"));
    assert!(
        lines(&state, 100, 10)[0].starts_with("Step 4"),
        "{:?}",
        lines(&state, 100, 10)
    );

    state.update(Event::Resize {
        columns: 60,
        rows: 14,
    });

    assert!(
        lines(&state, 60, 10)[0].starts_with("Step 4"),
        "{:?}",
        lines(&state, 60, 10)
    );
}

// Scenario: transcript > Resize > Resize while the view follows
#[test]
fn resize_while_following_keeps_the_last_row_in_view() {
    let mut state = State::default();
    state.update(Event::Resize {
        columns: 80,
        rows: 30,
    });
    state.update(opened("s1"));
    for i in 1..=50 {
        state.update(update(
            "s1",
            SessionUpdate::Note(Note {
                kind: NoteKind::Information,
                text: format!("item {i}"),
            }),
        ));
    }

    state.update(Event::Resize {
        columns: 80,
        rows: 20,
    });

    // On 80x20 (idle, empty draft), transcript has 16 rows.
    assert_eq!(lines(&state, 80, 16).last().unwrap(), "· item 50");
}

// Scenario: transcript > Session that loads > End of a load
#[test]
fn loading_session_hides_new_row_and_follows_end_when_loaded() {
    let mut state = State::default();
    state.update(Event::Resize {
        columns: 80,
        rows: 24,
    });
    state.update(opened("s1"));
    state.update(session_event(SessionEvent::LoadStarted { id: "s1".into() }));

    for i in 1..=100 {
        state.update(replayed(
            "s1",
            agent_chunk(Some(&format!("m{i}")), &format!("msg {i}")),
        ));
    }
    // User scrolls up while the load is still replaying.
    state.update(key("pageup"));
    for i in 101..=300 {
        state.update(replayed(
            "s1",
            agent_chunk(Some(&format!("m{i}")), &format!("msg {i}")),
        ));
    }
    // While loading, no row shows `↓ N new`.
    assert!(
        lines(&state, 80, 20).iter().all(|row| !row.contains("new")),
        "no new indicator during load"
    );

    // Load finishes -> transcript jumps to the end and follows it.
    state.update(session_event(SessionEvent::Loaded { id: "s1".into() }));
    let at_end = lines(&state, 80, 20);
    assert_eq!(at_end.last().unwrap(), "msg 300");
    assert!(at_end.iter().all(|row| !row.contains("new")));
    assert_eq!(RowBg::default(), RowBg::None);
}

// Scenario: transcript > Notices from the agent > Warning notice
#[test]
fn warning_notice_shows_bold_title_description_and_opens_no_dialog() {
    let mut state = State::default();
    state.update(opened("s1"));
    state.update(update(
        "s1",
        SessionUpdate::Notice(Notice {
            severity: Severity::Warning,
            title: "Rate limit near".into(),
            description: Some("80% of the hour is used".into()),
        }),
    ));

    let frame = state.transcript_frame(80, 20);
    let rows: Vec<String> = frame.rows.iter().map(|r| r.plain_text()).collect();
    assert_eq!(rows, ["! Rate limit near", "  80% of the hour is used"]);
    assert!(
        frame.rows[0]
            .spans
            .iter()
            .any(|s| s.text == "Rate limit near" && s.style.bold),
        "title must be bold: {:?}",
        frame.rows[0].spans
    );
    assert!(state.views().dialog().is_none());
}

// Scenario: transcript > Notices from the agent > Unknown severity and Markdown marks
#[test]
fn notice_with_unknown_severity_shows_info_mark_and_plain_text_title() {
    let mut state = State::default();
    state.update(opened("s1"));
    state.update(update(
        "s1",
        SessionUpdate::Notice(Notice {
            severity: Severity::Unknown("debug".into()),
            title: "**x**".into(),
            description: None,
        }),
    ));

    assert_eq!(lines(&state, 80, 20), ["· **x**"]);
}

// Scenario: transcript > Notices from the agent > Error notice during a turn
#[test]
fn error_notice_during_a_running_turn_keeps_activity_running() {
    let mut state = State::default();
    state.update(opened("s1"));
    state.update(running("s1"));
    state.update(update(
        "s1",
        SessionUpdate::Notice(Notice {
            severity: Severity::Error,
            title: "Quota exceeded".into(),
            description: None,
        }),
    ));

    assert_eq!(state.visible().unwrap().activity(), Activity::Running);
    assert!(state.views().dialog().is_none());
    assert_eq!(lines(&state, 80, 20), ["✗ Quota exceeded"]);
}

// Scenario: transcript > Notices are not history > Session opened again
#[test]
fn reloading_a_session_without_notice_in_replay_removes_prior_notice() {
    let mut state = State::default();
    state.update(opened("s1"));
    state.update(update(
        "s1",
        SessionUpdate::Notice(Notice {
            severity: Severity::Warning,
            title: "Rate limit near".into(),
            description: None,
        }),
    ));
    assert_eq!(lines(&state, 80, 20), ["! Rate limit near"]);

    // Agent restarts and loads `s1` again with a replay that has no notice.
    state.update(opened("s1"));
    state.update(session_event(SessionEvent::LoadStarted { id: "s1".into() }));
    state.update(replayed("s1", agent_chunk(Some("m1"), "Hello")));
    state.update(session_event(SessionEvent::Loaded { id: "s1".into() }));

    let after = lines(&state, 80, 20);
    assert_eq!(after, ["Hello"]);
    assert!(after.iter().all(|row| !row.contains("Rate limit")));
}

// Scenario: transcript > Compaction items > Compaction table
#[test]
fn compaction_table_shows_expected_text_and_spinner_for_each_status() {
    let cases: [(&str, CompactionStatus, Option<&str>, &str, bool); 6] = [
        (
            "c1",
            CompactionStatus::InProgress,
            None,
            "Compacting context",
            true,
        ),
        (
            "c2",
            CompactionStatus::Completed,
            None,
            "Context compacted",
            false,
        ),
        (
            "c3",
            CompactionStatus::Failed,
            Some("too large"),
            "Compaction failed: too large",
            false,
        ),
        (
            "c4",
            CompactionStatus::Failed,
            None,
            "Compaction failed",
            false,
        ),
        (
            "c5",
            CompactionStatus::Cancelled,
            None,
            "Compaction cancelled",
            false,
        ),
        (
            "c6",
            CompactionStatus::Unknown("archived".into()),
            None,
            "Compacting context",
            true,
        ),
    ];

    for (id, status, error, expected, has_spinner) in cases {
        let mut state = State::default();
        state.update(opened("s1"));
        state.update(update(
            "s1",
            SessionUpdate::Compaction(CompactionUpdate {
                id: id.into(),
                status: Field::Value(status),
                summary: Field::Keep,
                error: error.map_or(Field::Keep, |e| Field::Value(e.into())),
            }),
        ));

        let shown = lines(&state, 80, 20);
        assert_eq!(shown.len(), 1, "case {id}: {shown:?}");
        if has_spinner {
            assert_eq!(shown[0], format!("⠋ {expected}"), "case {id}");
            assert!(
                state.deadline().is_some(),
                "active compaction {id} should schedule spinner tick"
            );
        } else {
            assert_eq!(shown[0], expected, "case {id}");
            assert!(
                state.deadline().is_none(),
                "final compaction {id} should not schedule spinner tick"
            );
        }
    }
}

// Scenario: transcript > Compaction items > Summary in chunks and then replaced
#[test]
fn compaction_summary_chunks_are_replaced_by_update_summary_and_fold_with_detail() {
    let mut state = State::default();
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
            summary: Field::Value(vec![ContentBlock::Text("final".into())]),
            error: Field::Keep,
        }),
    ));

    // Compact detail folds the summary.
    assert_eq!(
        lines(&state, 80, 20),
        ["Context compacted", "▸ Summary (1 line)"]
    );

    // Full detail opens the summary and shows `final`, not `one`.
    state.update(key("ctrl+o"));
    let open = lines(&state, 80, 20);
    assert_eq!(open, ["Context compacted", "▾ Summary (1 line)", "final"]);
    assert!(open.iter().all(|row| !row.contains("one")));
}

// Scenario: transcript > Compaction items > Earlier items stay
#[test]
fn completed_compaction_keeps_all_ten_earlier_items_and_appends_after_them() {
    let mut state = State::default();
    state.update(opened("s1"));
    for i in 1..=10 {
        state.update(update(
            "s1",
            SessionUpdate::Note(Note {
                kind: NoteKind::Information,
                text: format!("item {i}"),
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

    assert_eq!(state.visible().unwrap().timeline.items().len(), 11);
    let shown = lines(&state, 80, 20);
    for i in 1..=10 {
        assert_eq!(shown[i - 1], format!("· item {i}"));
    }
    assert_eq!(shown[10], "");
    assert_eq!(shown[11], "Context compacted");
}

/// A state with folded thoughts, the setting that these tests check.
fn folded_thoughts() -> State {
    let mut settings = Settings::default();
    settings.transcript.thoughts = lott_core::settings::Thoughts::Folded;
    State::new(settings, Vec::new())
}
