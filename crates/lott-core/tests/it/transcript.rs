//! State and layout tests of the `transcript` capability: message assembly,
//! blocks, thoughts, detail, width, follow, scroll, resize and loading.

use std::path::PathBuf;
use std::time::{Duration, SystemTime};

use lott_core::action;
use lott_core::model::{
    Activity, CompactionStatus, CompactionUpdate, ContentBlock, Field, MessageKind, Note, NoteKind,
    Notice, PendingRequest, PromptId, ReportedState, RequestKind, SessionEvent, SessionUpdate,
    Severity, StateReport, ToolCallId, ToolCallUpdate, ToolStatus,
};
use lott_core::settings::{Detail, Thoughts};
use lott_core::transcript::{HalfRow, RowBg, SpanRole};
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
    // The half rows of the block are the first and the last row.
    assert_eq!(before_answer, ["", "fix the test", ""]);

    state.update(update("s1", agent_chunk(None, "ok")));
    let after_answer = lines(&state, 80, 20);
    assert_eq!(after_answer, ["", "fix the test", "", "ok"]);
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
    assert_eq!(lines(&state, 80, 20), ["", "fix the test", ""]);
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
    assert_eq!(lines(&state, 80, 20), ["", "fix it [1 file]", ""]);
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
    assert_eq!(lines(&state, 80, 20), ["", "fix (2 files)", ""]);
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
    assert_eq!(lines(&state, 80, 20), ["", "fix", ""]);
}

// Scenario: transcript > Thoughts toggle > Show the thoughts
#[test]
fn alt_t_toggles_thoughts_mode_and_sets_footer_message() {
    let mut state = folded_thoughts();
    state.update(opened("s1"));
    state.update(update("s1", thought_chunk(None, "one\n\ntwo")));

    assert_eq!(lines(&state, 80, 20), ["Thought · one"]);

    state.update(key("alt+t"));
    assert_eq!(state.footer_message(), Some("Thoughts shown"));
    assert_eq!(lines(&state, 80, 20), ["one", "", "two"]);

    state.update(key("alt+t"));
    assert_eq!(state.footer_message(), Some("Thoughts folded"));
    assert_eq!(lines(&state, 80, 20), ["Thought · one"]);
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
    assert_eq!(lines(&state, 80, 20), ["Thought · plan B"]);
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
fn ctrl_o_changes_compact_detail_to_full() {
    let mut state = folded_thoughts_in(Detail::Compact);
    state.update(opened("s1"));
    state.update(update("s1", thought_chunk(None, "one\n\ntwo")));
    assert_eq!(state.visible().unwrap().detail(), Detail::Compact);

    state.update(key("ctrl+o"));
    assert_eq!(state.visible().unwrap().detail(), Detail::Full);
    assert_eq!(state.footer_message(), Some("Full detail"));
    assert_eq!(lines(&state, 80, 20), ["one", "", "two"]);
}

// Scenario: transcript > Detail toggle > Other session keeps its detail
#[test]
fn toggling_detail_in_session_a_leaves_session_b_quiet() {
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
    assert_eq!(state.visible().unwrap().detail(), Detail::Compact);

    state.update(session_event(SessionEvent::Closed { id: "a".into() }));
    assert_eq!(state.visible().unwrap().id.0, "b");
    assert_eq!(state.visible().unwrap().detail(), Detail::Quiet);
    assert_eq!(lines(&state, 80, 20), ["Thought · first"]);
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
    assert_eq!(before.first().unwrap(), "row 181");
    assert_eq!(before.last().unwrap(), "row 200");

    state.update(key("pageup"));

    let after = lines(&state, 80, 20);
    assert_eq!(after.first().unwrap(), "row 171");
    assert_eq!(after.last().unwrap(), "row 190");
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
    assert_eq!(before_last, "row 60");

    state.update(key("pageup"));

    let after_last = lines(&state, 80, 19).last().cloned().unwrap();
    assert_ne!(after_last, "row 60");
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
    let mut state = compact_state();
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
    assert_eq!(at_end.last().unwrap(), "Read b.rs");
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
    assert_eq!(lines(&state, 80, 16).last().unwrap(), "item 50");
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
    assert_eq!(rows, ["Rate limit near", "80% of the hour is used"]);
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

    assert_eq!(lines(&state, 80, 20), ["**x**"]);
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
    assert_eq!(lines(&state, 80, 20), ["Quota exceeded"]);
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
    assert_eq!(lines(&state, 80, 20), ["Rate limit near"]);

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
    let mut state = compact_state();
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
        assert_eq!(shown[i - 1], format!("item {i}"));
    }
    assert_eq!(shown[10], "");
    assert_eq!(shown[11], "Context compacted");
}

/// A state with folded thoughts, the setting that these tests check.
fn folded_thoughts() -> State {
    folded_thoughts_in(Detail::default())
}

/// A state with folded thoughts and `detail`.
fn folded_thoughts_in(detail: Detail) -> State {
    let mut settings = Settings::default();
    settings.transcript.thoughts = lott_core::settings::Thoughts::Folded;
    settings.transcript.detail = detail;
    State::new(settings, Vec::new())
}

/// A state with compact detail, for a scenario that names no detail.
fn compact_state() -> State {
    let mut settings = Settings::default();
    settings.transcript.detail = Detail::Compact;
    State::new(settings, Vec::new())
}

// ---- The identity of the transcript: the gutter, the text column, the time. ----

/// A state with one open session, built from the default settings with
/// compact detail.
fn state_with(edit: impl FnOnce(&mut Settings)) -> State {
    let mut settings = Settings::default();
    settings.transcript.detail = Detail::Compact;
    settings.ui.animations = false;
    edit(&mut settings);
    let mut state = State::new(settings, Vec::new());
    state.update(opened("s1"));
    state
}

/// The rows of the transcript, as rows of the model.
fn rows(state: &State, width: u16, height: u16) -> Vec<lott_core::transcript::TranscriptRow> {
    state.transcript_frame(width, height).rows
}

/// The icon in column 1 of a row, with its role.
fn gutter(row: &lott_core::transcript::TranscriptRow) -> Option<(String, SpanRole)> {
    row.gutter
        .as_ref()
        .map(|icon| (icon.text.clone(), icon.style.role))
}

/// The row that has `text` as its text.
fn row_of<'a>(
    rows: &'a [lott_core::transcript::TranscriptRow],
    text: &str,
) -> &'a lott_core::transcript::TranscriptRow {
    rows.iter()
        .find(|row| row.plain_text() == text)
        .unwrap_or_else(|| panic!("no row {text:?}"))
}

fn note(kind: NoteKind, text: &str) -> SessionUpdate {
    SessionUpdate::Note(Note {
        kind,
        text: text.into(),
    })
}

fn edit(id: &str) -> SessionUpdate {
    SessionUpdate::ToolCall(Box::new(ToolCallUpdate {
        id: ToolCallId::from(id),
        title: Field::Value(format!("Edit {id}")),
        kind: Field::Value(lott_core::model::ToolKind::Edit),
        status: Field::Value(ToolStatus::Completed),
        ..ToolCallUpdate::default()
    }))
}

fn read(id: &str) -> SessionUpdate {
    SessionUpdate::ToolCall(Box::new(ToolCallUpdate {
        id: ToolCallId::from(id),
        title: Field::Value(format!("Read {id}")),
        kind: Field::Value(lott_core::model::ToolKind::Read),
        status: Field::Value(ToolStatus::Completed),
        ..ToolCallUpdate::default()
    }))
}

// Scenario: transcript > Gutter of each item > Gutter table
#[test]
fn the_first_row_of_each_item_has_the_icon_of_its_row_with_the_role_of_its_row() {
    let mut state = state_with(|_| {});
    typed(&mut state, "hi");
    state.update(key("enter"));
    state.update(update("s1", thought_chunk(None, "plan")));
    state.update(update("s1", agent_chunk(None, "answer")));
    state.update(update("s1", note(NoteKind::Information, "information")));
    state.update(update("s1", note(NoteKind::Warning, "warning")));
    state.update(update("s1", note(NoteKind::Error, "error")));
    state.update(update(
        "s1",
        SessionUpdate::Notice(Notice {
            severity: Severity::Warning,
            title: "careful".into(),
            description: Some("second row".into()),
        }),
    ));
    state.update(update("s1", read("a")));
    state.update(update("s1", read("b")));
    state.update(update("s1", edit("e")));
    state.update(update(
        "s1",
        SessionUpdate::ToolCall(Box::new(ToolCallUpdate {
            id: ToolCallId::from("m"),
            title: Field::Value("Switch".into()),
            kind: Field::Value(lott_core::model::ToolKind::SwitchMode),
            status: Field::Value(ToolStatus::Completed),
            ..ToolCallUpdate::default()
        })),
    ));
    state.update(update(
        "s1",
        SessionUpdate::Subagent(Box::new(lott_core::model::SubagentUpdate {
            session: "c1".into(),
            title: Field::Value("Explore".into()),
            ..Default::default()
        })),
    ));

    let shown = rows(&state, 80, 40);
    let icon = |text: &str| gutter(row_of(&shown, text));
    assert_eq!(icon("hi"), Some(("»".into(), SpanRole::User)));
    assert_eq!(
        icon("Thought · plan"),
        Some(("∴".into(), SpanRole::Thought))
    );
    assert_eq!(icon("answer"), Some(("◇".into(), SpanRole::Avatar)));
    assert_eq!(icon("information"), Some(("·".into(), SpanRole::Info)));
    assert_eq!(icon("warning"), Some(("!".into(), SpanRole::Warning)));
    assert_eq!(icon("error"), Some(("✗".into(), SpanRole::Error)));
    assert_eq!(icon("careful"), Some(("!".into(), SpanRole::Warning)));
    assert_eq!(
        icon("Explored 2 files"),
        Some(("⌕".into(), SpanRole::Gutter)),
        "the folded Explored row"
    );
    assert_eq!(icon("Edit e"), Some(("✎".into(), SpanRole::Gutter)));
    assert_eq!(
        icon("Switch"),
        Some(("◐".into(), SpanRole::Gutter)),
        "the mode switch row"
    );
    assert_eq!(icon("Explore"), Some(("◈".into(), SpanRole::Gutter)));
    // The icon shows only on the first row of an item.
    assert_eq!(icon("second row"), None);
}

// Scenario: transcript > Gutter of each item > Gutter table
#[test]
fn the_first_row_of_an_opened_run_has_the_open_item_icon_with_the_role_accent() {
    let mut state =
        state_with(|settings| settings.transcript.detail = lott_core::settings::Detail::Full);
    state.update(update("s1", read("a")));
    state.update(update("s1", read("b")));
    let shown = rows(&state, 80, 10);
    assert_eq!(
        gutter(row_of(&shown, "Explored 2 files")),
        Some(("▾".into(), SpanRole::Accent))
    );
}

// Scenario: transcript > Gutter of each item > Shell command item
#[test]
fn the_row_of_a_shell_command_has_an_empty_gutter_and_starts_with_the_command() {
    let mut state = state_with(|_| {});
    typed(&mut state, "!sleep 60");
    state.update(key("enter"));

    let shown = rows(&state, 80, 10);
    assert_eq!(gutter(&shown[0]), None);
    assert!(shown[0].plain_text().starts_with("$ sleep 60"));
}

// Scenario: transcript > Look of an agent message > Agent message rows
#[test]
fn an_agent_message_has_its_icon_on_the_first_row_only_and_the_role_agent_in_its_text() {
    let mut state = state_with(|_| {});
    let text = "word ".repeat(24);
    state.update(update("s1", agent_chunk(None, text.trim_end())));

    let shown = rows(&state, 80, 10);
    assert_eq!(shown.len(), 2, "120 characters wrap at 75 columns");
    assert_eq!(gutter(&shown[0]), Some(("◇".into(), SpanRole::Avatar)));
    assert_eq!(gutter(&shown[1]), None);
    for row in &shown {
        assert_eq!(row.bg, RowBg::None, "an agent message has no plane");
        assert!(
            row.spans
                .iter()
                .all(|span| span.style.role == SpanRole::Agent)
        );
    }
}

// Requirement: transcript > Look of an agent message: each message shows the agent icon.
#[test]
fn two_agent_messages_in_a_row_each_show_the_agent_icon() {
    let mut state = state_with(|_| {});
    state.update(update("s1", agent_chunk(Some("m1"), "one")));
    state.update(update("s1", agent_chunk(Some("m2"), "two")));

    let shown = rows(&state, 80, 10);
    let icon = |text: &str| gutter(row_of(&shown, text));
    assert_eq!(icon("one"), Some(("◇".into(), SpanRole::Avatar)));
    assert_eq!(icon("two"), Some(("◇".into(), SpanRole::Avatar)));
}

/// Send the prompt `fix` at the wall time `hours:minutes` UTC.
fn sent_at(state: &mut State, hours: u64, minutes: u64) {
    state.set_wall_time(SystemTime::UNIX_EPOCH + Duration::from_secs(hours * 3600 + minutes * 60));
    typed(state, "fix");
    state.update(key("enter"));
}

fn fact(row: &lott_core::transcript::TranscriptRow) -> String {
    row.fact.iter().map(|span| span.text.as_str()).collect()
}

// Scenario: transcript > Time of a user message > Time on a wide screen
#[test]
fn a_user_message_shows_the_time_of_its_send_at_the_right_edge_on_a_wide_screen() {
    let mut state = state_with(|_| {});
    sent_at(&mut state, 14, 2);

    let shown = rows(&state, 80, 10);
    assert_eq!(fact(&shown[1]), "14:02");
    assert_eq!(shown[1].fact[0].style.role, SpanRole::TextDim);
}

// Scenario: transcript > Time of a user message > Time on a wide screen
#[test]
fn the_time_of_a_user_message_is_the_local_time() {
    let mut state = state_with(|_| {});
    state.set_utc_offset(-5 * 3600);
    sent_at(&mut state, 3, 30);

    // 03:30 UTC is 22:30 of the day before, five hours west of UTC.
    assert_eq!(fact(&rows(&state, 80, 10)[1]), "22:30");
}

// Scenario: transcript > Time of a user message > No time on a narrow screen
#[test]
fn a_user_message_shows_no_time_on_a_screen_of_less_than_60_columns() {
    let mut state = state_with(|_| {});
    sent_at(&mut state, 14, 2);

    assert_eq!(fact(&rows(&state, 59, 10)[1]), "");
    assert_eq!(fact(&rows(&state, 40, 10)[1]), "");
    assert_eq!(fact(&rows(&state, 60, 10)[1]), "14:02");
}

// Scenario: transcript > Time of a user message > Replayed user message
#[test]
fn a_user_message_of_a_replay_shows_no_time() {
    let mut state = state_with(|_| {});
    state.update(replayed("s1", user_chunk(None, "from the past")));

    let shown = rows(&state, 80, 10);
    assert_eq!(shown[1].plain_text(), "from the past");
    assert_eq!(fact(&shown[1]), "");
}

// Scenario: transcript > Thought modes > Thoughts fold by default
#[test]
fn the_thoughts_fold_when_the_configuration_does_not_set_the_mode() {
    let mut state = state_with(|_| {});
    state.update(update("s1", thought_chunk(None, "one\n\ntwo")));
    state.update(update("s1", agent_chunk(None, "Done")));

    let shown = rows(&state, 80, 10);
    assert_eq!(shown[0].plain_text(), "Thought · one");
    assert!(shown.iter().all(|row| !row.plain_text().contains("two")));
}

// Scenario: transcript > Thought modes > Shown thought
#[test]
fn a_shown_thought_has_the_card_with_the_role_thought() {
    let mut state = state_with(|settings| settings.transcript.thoughts = Thoughts::Shown);
    state.update(update("s1", thought_chunk(None, "one\n\ntwo")));

    let shown = rows(&state, 80, 10);
    assert_eq!(shown[0].plain_text(), "one");
    assert_eq!(shown[2].plain_text(), "two");
    assert_eq!(gutter(&shown[0]), Some(("∴".into(), SpanRole::Thought)));
    for row in [&shown[0], &shown[2]] {
        assert_eq!(row.bg, RowBg::Thought);
        assert!(
            row.spans
                .iter()
                .all(|span| span.style.role == SpanRole::Thought)
        );
    }
}

#[test]
fn the_card_of_a_thought_is_as_wide_as_its_widest_row() {
    let mut state = state_with(|settings| settings.transcript.thoughts = Thoughts::Shown);
    state.update(update("s1", thought_chunk(None, "one\n\nthree words")));

    let shown = rows(&state, 80, 10);
    assert_eq!(shown[0].plane_width, "three words".len());
    assert_eq!(shown[2].plane_width, "three words".len());
}

// Requirement: transcript > Gutter of each item: each icon has its ASCII form.
#[test]
fn the_icons_of_the_gutter_have_an_ascii_form() {
    let mut state = state_with(|settings| settings.ui.ascii = true);
    typed(&mut state, "hi");
    state.update(key("enter"));
    state.update(update("s1", thought_chunk(None, "plan")));
    state.update(update("s1", agent_chunk(None, "answer")));
    state.update(update("s1", note(NoteKind::Information, "information")));
    state.update(update("s1", note(NoteKind::Warning, "warning")));
    state.update(update("s1", note(NoteKind::Error, "error")));
    state.update(update("s1", read("a")));
    state.update(update("s1", read("b")));
    state.update(update("s1", edit("e")));

    let shown = rows(&state, 80, 40);
    let icon = |text: &str| gutter(row_of(&shown, text)).map(|(glyph, _)| glyph);
    assert_eq!(icon("hi").as_deref(), Some(">"));
    assert_eq!(icon("Thought - plan").as_deref(), Some(":"));
    assert_eq!(icon("answer").as_deref(), Some("~"));
    assert_eq!(icon("information").as_deref(), Some("-"));
    assert_eq!(icon("warning").as_deref(), Some("!"));
    assert_eq!(icon("error").as_deref(), Some("x"));
    assert_eq!(icon("Explored 2 files").as_deref(), Some("s"));
    assert_eq!(icon("Edit e").as_deref(), Some("e"));
    // No glyph of the transcript is outside ASCII.
    for row in &shown {
        assert!(row.plain_text().is_ascii(), "{:?}", row.plain_text());
        assert!(fact(row).is_ascii(), "{:?}", fact(row));
    }
}

// Requirement: transcript > Look of a user message: the text has the role `user`.
#[test]
fn the_text_of_a_user_message_has_the_role_user_and_the_plane_user_background() {
    let mut state = state_with(|_| {});
    typed(&mut state, "first");
    state.update(key("ctrl+j"));
    typed(&mut state, "second");
    state.update(key("enter"));

    let shown = rows(&state, 80, 10);
    // The half rows are the first and the last row.
    for row in &shown[1..3] {
        assert_eq!(row.bg, RowBg::User);
        assert!(
            row.spans
                .iter()
                .all(|span| span.style.role == SpanRole::User
                    && !span.style.bold
                    && !span.style.dim)
        );
    }
    // Only the first row has the icon.
    assert!(shown[1].gutter.is_some());
    assert!(shown[2].gutter.is_none());
}

// Scenario: transcript > Text width > Limit larger than the screen
#[test]
fn the_text_column_of_a_screen_of_60_columns_is_55_columns_wide() {
    let mut state = state_with(|settings| settings.ui.max_width = 80);
    state.update(update("s1", agent_chunk(None, &"a".repeat(120))));

    let frame = state.transcript_frame(60, 10);
    assert_eq!(frame.text_width, 55);
    assert_eq!(frame.rows[0].plain_text().chars().count(), 55);
}

// Scenario: transcript > Text width > Wide screen with a limit
#[test]
fn ui_max_width_limits_the_text_column_from_column_4() {
    let mut state = state_with(|settings| settings.ui.max_width = 80);
    state.update(update("s1", agent_chunk(None, &"a".repeat(300))));

    let frame = state.transcript_frame(120, 10);
    assert_eq!(frame.text_width, 80, "columns 4 to 83");
    for row in &frame.rows {
        assert!(row.plain_text().chars().count() <= 80);
    }
}

// Scenario: transcript > Folded thoughts > Long first line
#[test]
fn a_long_first_line_of_a_folded_thought_ends_with_an_ellipsis_in_column_38() {
    let mut state = state_with(|settings| settings.transcript.thoughts = Thoughts::Folded);
    state.update(update("s1", thought_chunk(None, &"x".repeat(100))));

    let shown = rows(&state, 40, 10);
    let text = shown[0].plain_text();
    assert!(text.starts_with("Thought · x"));
    assert!(text.ends_with('…'));
    // The text starts in column 4: its last cell is column 4 + 35 - 1 = 38.
    assert_eq!(4 + text.chars().count() - 1, 38);
}

// Scenario: transcript > Time of a user message > Time on a wide screen
#[test]
fn a_long_first_line_leaves_room_for_the_time_and_loses_no_text() {
    let mut state = state_with(|_| {});
    state.set_wall_time(SystemTime::UNIX_EPOCH + Duration::from_secs(14 * 3600 + 2 * 60));
    let prompt = "word ".repeat(20).trim_end().to_owned();
    typed(&mut state, &prompt);
    state.update(key("enter"));

    let shown = rows(&state, 80, 10);
    assert_eq!(fact(&shown[1]), "14:02");
    // The text and the gap of 2 columns leave room for the 5 columns of the time.
    assert!(shown[1].plain_text().chars().count() <= 75 - 7);
    let text: Vec<String> = shown
        .iter()
        .map(|row| row.plain_text())
        .filter(|row| !row.is_empty())
        .collect();
    assert!(text.iter().all(|row| !row.contains('…')), "{text:?}");
    assert_eq!(text.join(" "), prompt);
}

/// A state with a user message of the lines `prompt`, and an answer of `paragraphs`.
fn asked(prompt: &[&str], paragraphs: usize, screen_rows: u16) -> State {
    let mut state = State::default();
    state.update(Event::Resize {
        columns: 80,
        rows: screen_rows,
    });
    state.update(opened("s1"));
    for (index, line) in prompt.iter().enumerate() {
        if index > 0 {
            state.update(key("ctrl+j"));
        }
        typed(&mut state, line);
    }
    state.update(key("enter"));
    let answer = (1..=paragraphs)
        .map(|n| format!("paragraph {n}"))
        .collect::<Vec<_>>()
        .join("\n\n");
    state.update(update("s1", agent_chunk(None, &answer)));
    state
}

// Scenario: transcript > Resize > Resize after a scroll up
#[test]
fn a_resize_at_the_top_keeps_the_text_of_a_user_message_in_view() {
    let mut state = asked(&["hi"], 20, 14);
    state.update(key("ctrl+home"));
    assert_eq!(
        rows(&state, 80, 10)[0].half,
        Some(HalfRow::Lower),
        "{:?}",
        lines(&state, 80, 10)
    );

    state.update(Event::Resize {
        columns: 60,
        rows: 14,
    });

    let shown = rows(&state, 60, 10);
    // The text of the prompt is in view, with its half row under it. The view
    // did not jump to that half row.
    let at = shown
        .iter()
        .position(|row| row.plain_text() == "hi")
        .expect("the text of the prompt shows");
    assert!(at <= 1, "{at}");
    assert_eq!(shown[at + 1].half, Some(HalfRow::Upper));
}

// Scenario: transcript > Sticky prompt > Prompt in view
#[test]
fn the_text_of_the_prompt_in_view_stays_when_only_the_half_row_is_above() {
    // 3 rows of the block and 8 rows of the answer: one row more than the view.
    let state = asked(&["explain"], 4, 14);
    let total = rows(&state, 80, 100).len();
    let shown = rows(&state, 80, u16::try_from(total - 1).unwrap());

    assert_eq!(shown[0].plain_text(), "explain");
    assert_eq!(shown[0].spans[0].style.role, SpanRole::User);
}

// Scenario: transcript > Plane of the sticky prompt > Sticky row on the plane
#[test]
fn the_sticky_row_leaves_no_half_row_under_it() {
    let state = asked(&["first", "second"], 4, 14);
    let total = rows(&state, 80, 100).len();
    // The first row of the text and the half row above it are out of the view.
    let shown = rows(&state, 80, u16::try_from(total - 2).unwrap());

    assert_eq!(shown[0].plain_text(), "first");
    assert_eq!(shown[0].spans[0].style.role, SpanRole::TextDim);
    assert_eq!(shown[1].half, None);
}

// ---- The thoughts and the media of the items ----

use std::sync::Arc;
use std::time::Instant;

/// The text of the rows of the frame at `now`.
fn texts_at(state: &State, now: Instant) -> Vec<String> {
    state
        .transcript_frame_at(80, 10, now)
        .rows
        .iter()
        .map(|row| row.plain_text())
        .collect()
}

fn after(base: Instant, seconds: f64) -> Instant {
    base + Duration::from_secs_f64(seconds)
}

/// A running session with one thought that has the text `text`, whose first
/// chunk is at `base`, and a message that arrives `seconds` later.
fn thought_that_ends_after(seconds: f64, text: &str) -> (State, Instant) {
    let base = Instant::now();
    let mut state = state_with(|_| {});
    state.update_at(running("s1"), base);
    state.update_at(update("s1", thought_chunk(None, text)), base);
    state.update_at(
        update("s1", agent_chunk(None, "Done")),
        after(base, seconds),
    );
    (state, after(base, seconds))
}

// Scenario: transcript > Thought modes > Hidden thought
#[test]
fn a_hidden_thought_shows_no_row() {
    let mut state = state_with(|settings| settings.transcript.thoughts = Thoughts::Hidden);
    state.update(update("s1", thought_chunk(None, "secret")));
    state.update(update("s1", agent_chunk(None, "Done")));

    let shown = rows(&state, 80, 10);
    assert_eq!(shown.len(), 1);
    assert_eq!(shown[0].plain_text(), "Done");
}

// Scenario: transcript > Duration of a thought > Duration of an ended thought
#[test]
fn an_ended_thought_shows_its_duration_in_whole_seconds() {
    let (state, now) = thought_that_ends_after(8.6, "one");

    assert_eq!(texts_at(&state, now)[0], "Thought 8s · one");
}

// Scenario: transcript > Duration of a thought > Duration of an ended thought
#[test]
fn a_whole_thought_message_shows_its_duration() {
    let base = Instant::now();
    let mut state = state_with(|_| {});
    state.update_at(running("s1"), base);
    state.update_at(
        update(
            "s1",
            SessionUpdate::Message {
                kind: MessageKind::Thought,
                id: "t1".into(),
                content: Field::Value(vec![ContentBlock::Text("one".into())]),
            },
        ),
        base,
    );
    state.update_at(update("s1", agent_chunk(None, "Done")), after(base, 8.6));

    assert_eq!(texts_at(&state, after(base, 8.6))[0], "Thought 8s · one");
}

// Scenario: transcript > Duration of a thought > Short thought
#[test]
fn a_thought_of_less_than_a_second_shows_no_duration() {
    let (state, now) = thought_that_ends_after(0.4, "one");

    assert_eq!(texts_at(&state, now)[0], "Thought · one");
}

// Scenario: transcript > Duration of a thought > Long thought
#[test]
fn a_long_thought_shows_minutes_and_seconds() {
    let (state, now) = thought_that_ends_after(65.0, "one");

    assert_eq!(texts_at(&state, now)[0], "Thought 1m 05s · one");
}

// Scenario: transcript > Duration of a thought > Replayed thought
#[test]
fn a_replayed_thought_shows_no_duration() {
    let mut state = state_with(|_| {});
    state.update(replayed("s1", thought_chunk(None, "Read the file")));
    state.update(replayed("s1", agent_chunk(None, "Done")));

    assert_eq!(
        rows(&state, 80, 10)[0].plain_text(),
        "Thought · Read the file"
    );
}

// Scenario: transcript > Folded thoughts > Thought that streams
#[test]
fn a_streaming_thought_shows_the_time_and_its_newest_line() {
    let base = Instant::now();
    let mut state = state_with(|_| {});
    state.update_at(running("s1"), base);
    state.update_at(update("s1", thought_chunk(None, "Read the file\n")), base);
    state.update_at(
        update("s1", thought_chunk(None, "Check the port")),
        after(base, 1.0),
    );

    assert_eq!(
        texts_at(&state, after(base, 3.0))[0],
        "Thinking 3s · Check the port"
    );
}

// Scenario: transcript > Folded thoughts > Thought with no text yet
#[test]
fn a_thought_with_no_text_yet_shows_no_separator() {
    let base = Instant::now();
    let mut state = state_with(|_| {});
    state.update_at(running("s1"), base);
    state.update_at(update("s1", thought_chunk(None, "\n")), base);

    assert_eq!(texts_at(&state, after(base, 2.0))[0], "Thinking 2s");
}

fn image_chunk(id: &str, bytes: usize) -> SessionUpdate {
    SessionUpdate::MessageChunk {
        kind: MessageKind::Agent,
        id: Some(id.into()),
        block: ContentBlock::Image {
            mime_type: "image/png".into(),
            size: bytes as u64,
            data: Some(Arc::from(vec![0u8; bytes])),
        },
    }
}

// Scenario: transcript > Media data > Data over the limit
#[test]
fn the_data_of_the_oldest_images_goes_over_the_limit_of_50_mib() {
    let mut state = state_with(|_| {});
    for index in 1..=6 {
        state.update(update("s1", image_chunk(&format!("i{index}"), 10 << 20)));
    }

    let session = state.visible().expect("a session");
    let kept: Vec<bool> = session
        .timeline
        .items()
        .iter()
        .map(|item| match item {
            lott_core::model::Item::Message(message) => matches!(
                message.content[0],
                ContentBlock::Image { data: Some(_), .. }
            ),
            other => panic!("an unexpected item: {other:?}"),
        })
        .collect();
    assert_eq!(kept, [false, true, true, true, true, true]);
    let labels = rows(&state, 80, 40)
        .iter()
        .filter(|row| row.plain_text() == "▣ Image · image/png · 10.0 MiB")
        .count();
    assert_eq!(labels, 6);
}

// Scenario: diagnostics > Note of ignored messages > Three ignored messages in a turn
#[test]
fn the_note_of_ignored_messages_follows_its_item_when_an_echoed_message_merges() {
    use lott_core::diagnostics::{ClockTime, Direction, EntryKind, IgnoreReason, LogEntry};
    let ignored = || {
        Event::Agent(lott_core::AgentEvent::LogEntry(Box::new(
            LogEntry::from_wire(
                std::time::SystemTime::UNIX_EPOCH,
                ClockTime::default(),
                Direction::Receive,
                EntryKind::InvalidLine,
                None,
                None,
                None,
                1,
                "x".into(),
                Some(IgnoreReason::InvalidLine),
            ),
        )))
    };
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
    state.update(ignored());
    state.update(update(
        "s1",
        SessionUpdate::PromptAccepted {
            prompt: PromptId(1),
            message_id: "u1".into(),
        },
    ));
    state.update(ignored());

    let notes: Vec<String> = state
        .visible()
        .unwrap()
        .timeline
        .items()
        .iter()
        .filter_map(|item| match item {
            lott_core::model::Item::Note(note) => Some(note.text.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(notes, ["lott ignored 2 messages · F12 log"]);
}

// ---- Quiet detail: the run rows in the transcript and in the viewer. ----

/// A state with one open session in quiet detail and folded thoughts.
fn quiet_state() -> State {
    state_with(|settings| {
        settings.transcript.detail = Detail::Quiet;
        settings.transcript.thoughts = Thoughts::Folded;
    })
}

/// A completed tool call of kind `other` with the text content `text`.
fn work(id: &str, text: &str) -> SessionUpdate {
    SessionUpdate::ToolCall(Box::new(ToolCallUpdate {
        id: ToolCallId::from(id),
        title: Field::Value(format!("Work {id}")),
        kind: Field::Value(lott_core::model::ToolKind::Other),
        status: Field::Value(ToolStatus::Completed),
        content: Field::Value(vec![lott_core::model::ToolContent::Content(
            ContentBlock::Text(text.into()),
        )]),
        ..ToolCallUpdate::default()
    }))
}

/// The icons of the run rows of the transcript, in order.
fn run_icons(state: &State) -> Vec<String> {
    rows(state, 80, 40)
        .into_iter()
        .filter(|row| row.explored)
        .filter_map(|row| row.gutter.map(|gutter| gutter.text))
        .collect()
}

fn viewer_fact(state: &State) -> String {
    state.viewer_frame(80, 30).expect("the viewer").fact
}

// Scenario: transcript > Detail of a session view > Default detail of a new view
#[test]
fn a_new_session_view_has_quiet_detail_with_an_empty_configuration() {
    let mut state = State::new(Settings::default(), Vec::new());
    state.update(opened("s1"));
    assert_eq!(state.visible().unwrap().detail(), Detail::Quiet);
}

// Scenario: transcript > Detail of a session view > Quiet detail folds a thought
#[test]
fn quiet_detail_folds_a_thought() {
    let mut state = quiet_state();
    state.update(update("s1", thought_chunk(None, "one\n\ntwo")));
    assert_eq!(lines(&state, 80, 20), ["Thought · one"]);
}

// Scenario: transcript > Detail toggle > Cycle of the three levels
#[test]
fn ctrl_o_cycles_quiet_compact_and_full() {
    let mut state = quiet_state();
    for (detail, message) in [
        (Detail::Compact, "Compact detail"),
        (Detail::Full, "Full detail"),
        (Detail::Quiet, "Quiet detail"),
    ] {
        state.update(key("ctrl+o"));
        assert_eq!(state.visible().unwrap().detail(), detail);
        assert_eq!(state.footer_message(), Some(message));
    }
}

// Scenario: transcript > Items that the user opened or folded > Opened run row stays open
#[test]
fn a_run_row_that_the_user_opened_stays_open_after_the_viewer_closes() {
    let mut state = quiet_state();
    state.update(update("s1", edit("a")));
    state.update(update("s1", agent_chunk(None, "between")));
    state.update(update("s1", edit("b")));
    state.update(key("f3"));
    state.update(key("up"));
    state.update(key("up"));
    state.update(key("enter"));
    state.update(key("esc"));
    assert_eq!(run_icons(&state), ["▾", "▸"]);
    assert!(lines(&state, 80, 20).contains(&"✎ Edit a".to_owned()));
    assert!(!lines(&state, 80, 20).contains(&"✎ Edit b".to_owned()));
}

// Scenario: transcript > Items that the user opened or folded > Detail toggle folds a run row
#[test]
fn the_detail_toggle_folds_a_run_row_and_its_child_row() {
    let mut state = quiet_state();
    state.update(update("s1", work("a", "body text")));
    state.update(key("f3"));
    state.update(key("enter"));
    state.update(key("down"));
    state.update(key("enter"));
    state.update(key("esc"));
    assert!(lines(&state, 80, 20).contains(&"  body text".to_owned()));
    for _ in 0..3 {
        state.update(key("ctrl+o"));
    }
    assert_eq!(state.visible().unwrap().detail(), Detail::Quiet);
    assert_eq!(run_icons(&state), ["▸"]);
    state.update(key("f3"));
    state.update(key("enter"));
    let shown = lines(&state, 80, 20);
    assert_eq!(shown, ["Used 1 tool", "• Work a"]);
}

// Scenario: transcript > Space between items > Run row between messages
#[test]
fn a_run_row_has_one_empty_row_above_and_one_below() {
    let mut state = quiet_state();
    state.update(update("s1", agent_chunk(None, "first")));
    state.update(update("s1", edit("a")));
    state.update(update("s1", edit("b")));
    state.update(update("s1", agent_chunk(None, "last")));
    assert_eq!(
        lines(&state, 80, 20),
        ["first", "", "Edited 2 files", "", "last"]
    );
}

// Scenario: transcript > Space between items > Child rows touch
#[test]
fn the_child_rows_of_an_opened_run_row_touch_it() {
    let mut state = quiet_state();
    for id in ["a", "b", "c"] {
        state.update(update("s1", read(id)));
    }
    state.update(key("f3"));
    state.update(key("enter"));
    assert_eq!(
        lines(&state, 80, 20),
        ["Explored 3 files", "≡ Read a", "≡ Read b", "≡ Read c"]
    );
}

// Scenario: transcript > Jumps in the viewer > Next run row
#[test]
fn the_next_tool_key_moves_from_a_user_message_to_a_run_row() {
    let mut state = quiet_state();
    state.update(update("s1", user_chunk(None, "question")));
    state.update(update("s1", edit("a")));
    state.update(update("s1", edit("b")));
    state.update(key("f3"));
    state.update(key("g"));
    assert_eq!(viewer_fact(&state), "item 1 of 2");
    state.update(key("]"));
    assert_eq!(viewer_fact(&state), "item 2 of 2");
}

// Scenario: transcript > Jumps in the viewer > Next child row of a run
#[test]
fn the_next_tool_key_moves_from_an_opened_run_row_to_its_first_child_row() {
    let mut state = quiet_state();
    state.update(update("s1", read("a")));
    state.update(update("s1", read("b")));
    state.update(key("f3"));
    state.update(key("enter"));
    assert_eq!(viewer_fact(&state), "item 1 of 3");
    state.update(key("]"));
    assert_eq!(viewer_fact(&state), "item 2 of 3");
    assert_eq!(state.viewer_cursor(), Some(0));
}

// Scenario: transcript > Open and fold in the viewer > Open all in quiet detail
#[test]
fn open_all_opens_each_run_row_and_each_child_row_and_folds_them_again() {
    let mut state = quiet_state();
    state.update(update("s1", work("a", "detail a")));
    state.update(update("s1", agent_chunk(None, "between")));
    state.update(update("s1", work("b", "detail b")));
    state.update(key("f3"));
    state.update(key("a"));
    assert_eq!(run_icons(&state), ["▾", "▾"]);
    let open = lines(&state, 80, 40);
    assert!(open.contains(&"  detail a".to_owned()), "{open:?}");
    assert!(open.contains(&"  detail b".to_owned()), "{open:?}");
    state.update(key("a"));
    assert_eq!(run_icons(&state), ["▸", "▸"]);
    assert_eq!(
        lines(&state, 80, 40),
        ["Used 1 tool", "", "between", "", "Used 1 tool"]
    );
}

// Scenario: transcript > Gutter of each item > Gutter table
#[test]
fn a_folded_run_row_has_the_folded_item_icon_and_an_opened_one_the_open_item_icon() {
    let mut state = quiet_state();
    state.update(update("s1", edit("a")));
    let first = rows(&state, 80, 10).remove(0);
    assert_eq!(gutter(&first), Some(("▸".into(), SpanRole::Gutter)));
    state.update(key("f3"));
    state.update(key("enter"));
    let first = rows(&state, 80, 10).remove(0);
    assert_eq!(gutter(&first), Some(("▾".into(), SpanRole::Accent)));
}

// Scenario: transcript > Gutter of each item > Gutter of a child row
#[test]
fn a_child_row_has_an_empty_gutter_and_the_edit_icon_with_the_role_gutter() {
    let mut state = quiet_state();
    state.update(update("s1", edit("a")));
    state.update(key("f3"));
    state.update(key("enter"));
    let child = rows(&state, 80, 10).remove(1);
    assert_eq!(gutter(&child), None);
    assert_eq!(child.spans[0].text, "✎");
    assert_eq!(child.spans[0].style.role, SpanRole::Gutter);
}

// Scenario: terminal-integration > Mouse click > Click on a run row
#[test]
fn a_click_on_a_run_row_opens_it_and_a_second_click_folds_it() {
    let mut state = quiet_state();
    state.update(update("s1", edit("a")));
    let click = |state: &mut State| {
        let at = rows(state, 80, 20)
            .iter()
            .position(|row| row.explored)
            .expect("the run row");
        state.update(Event::Click(lott_core::mouse::Click::TranscriptRow {
            row: u16::try_from(at).unwrap(),
            width: 80,
            height: 20,
        }));
    };
    click(&mut state);
    assert_eq!(run_icons(&state), ["▾"]);
    click(&mut state);
    assert_eq!(run_icons(&state), ["▸"]);
}

// Requirement transcript > New items row: an item is new when it shows a row.
// A tool call that joins a folded run row shows none.
#[test]
fn a_tool_call_that_joins_a_folded_run_row_is_not_a_new_item() {
    let mut state = state_with(|settings| settings.transcript.detail = Detail::Quiet);
    state.update(Event::Resize {
        columns: 80,
        rows: 24,
    });
    for i in 1..=40 {
        state.update(update(
            "s1",
            SessionUpdate::Note(Note {
                kind: NoteKind::Information,
                text: format!("row {i}"),
            }),
        ));
    }
    state.update(update("s1", edit("a")));
    state.update(key("pageup"));
    state.update(update("s1", edit("b")));
    state.update(update("s1", edit("c")));
    let shown = lines(&state, 80, 20);
    assert!(shown.iter().all(|row| !row.contains("new")), "{shown:?}");
    state.update(update("s1", agent_chunk(None, "done")));
    state.update(update("s1", edit("d")));
    assert_eq!(lines(&state, 80, 20).last().unwrap(), "↓ 2 new");
}

// Scenario: transcript > Open and fold in the viewer > Open all in quiet detail
#[test]
fn open_all_in_quiet_detail_also_opens_a_thought_and_a_compaction_summary() {
    let mut state = quiet_state();
    state.update(update("s1", thought_chunk(None, "one\n\ntwo")));
    state.update(update("s1", work("a", "detail a")));
    state.update(update(
        "s1",
        SessionUpdate::Compaction(CompactionUpdate {
            id: "c1".into(),
            status: Field::Value(CompactionStatus::Completed),
            summary: Field::Value(vec![ContentBlock::Text("final".into())]),
            error: Field::Keep,
        }),
    ));
    let folded = lines(&state, 80, 40);
    state.update(key("f3"));
    state.update(key("a"));
    let open = lines(&state, 80, 40);
    for text in ["two", "  detail a", "final"] {
        assert!(open.contains(&text.to_owned()), "{text}: {open:?}");
    }
    state.update(key("a"));
    assert_eq!(lines(&state, 80, 40), folded);
}

// Scenario: transcript > Open and fold in the viewer > Open all in quiet detail
#[test]
fn open_all_in_quiet_detail_opens_the_text_resource_of_a_user_message() {
    for uri in ["memo://notes", "file:///work/notes.txt"] {
        let mut state = quiet_state();
        state.update(update(
            "s1",
            SessionUpdate::MessageChunk {
                kind: MessageKind::User,
                id: None,
                block: ContentBlock::Resource {
                    uri: uri.into(),
                    mime_type: Some("text/plain".into()),
                    body: lott_core::model::ResourceBody::Text("resource body".into()),
                },
            },
        ));
        state.update(update("s1", work("a", "detail a")));
        let folded = lines(&state, 80, 40);
        assert!(
            !folded.iter().any(|row| row.contains("resource body")),
            "{uri}: {folded:?}"
        );
        assert_eq!(run_icons(&state), ["▸"], "{uri}");
        state.update(key("f3"));
        state.update(key("a"));
        // Each run row opens, each child row shows its detail, and the
        // resource shows its text.
        let open = lines(&state, 80, 40);
        assert_eq!(run_icons(&state), ["▾"], "{uri}");
        for text in ["• Work a", "  detail a"] {
            assert!(open.contains(&text.to_owned()), "{uri}: {text}: {open:?}");
        }
        assert!(
            open.iter().any(|row| row.contains("resource body")),
            "{uri}: {open:?}"
        );
        state.update(key("a"));
        assert_eq!(run_icons(&state), ["▸"], "{uri}");
        assert_eq!(lines(&state, 80, 40), folded, "{uri}");
    }
}
