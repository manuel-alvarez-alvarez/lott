//! The state rules of the `prompt-turn` capability: the submit, the status
//! row, the elapsed time, the turn end and the interrupt.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime};

use lott_core::model::{
    AdvertisedCommand, ContentBlock, Field, Item, ItemKey, NoteKind, PendingRequest, ReportedState,
    RequestKind, Session, SessionEvent, SessionMessageUpdate, SessionUpdate, StateReport,
    StopReason, TokenUse, ToolCallUpdate, ToolStatus, TurnError,
};
use lott_core::settings::KeyEntries;
use lott_core::shell::{Focus, Overlay};
use lott_core::turn::{format_elapsed, format_tokens, stop_note};
use lott_core::{
    Abilities, AgentEvent, AgentFailure, Chip, Connection, Event, FailureKind, Key, KeyCode,
    ModelCommand, ProcessEnd, Settings, State, action,
};

/// Each row of the queue in the live area: its text, and its fact after `|`.
fn queue_lines(state: &State) -> Vec<String> {
    state
        .queue_rows()
        .into_iter()
        .map(|row| match row.fact {
            Some(fact) => format!("{} | {fact}", row.text),
            None => row.text,
        })
        .collect()
}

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

fn report(state: ReportedState, stop: Option<StopReason>) -> SessionUpdate {
    SessionUpdate::State(StateReport {
        state,
        stop_reason: stop,
        background: None,
    })
}

fn running(id: &str) -> Event {
    update(id, report(ReportedState::Running, None))
}

fn idle(id: &str, stop: Option<StopReason>) -> Event {
    update(id, report(ReportedState::Idle, stop))
}

fn permission(id: &str) -> SessionUpdate {
    SessionUpdate::RequestWaiting(PendingRequest {
        id: id.into(),
        kind: RequestKind::Permission {
            details: None,
            tool_call: None,
            options: Vec::new(),
        },
    })
}

fn tool(id: &str, status: ToolStatus) -> SessionUpdate {
    SessionUpdate::ToolCall(Box::new(ToolCallUpdate {
        id: id.into(),
        status: Field::Value(status),
        ..ToolCallUpdate::default()
    }))
}

fn typed(state: &mut State, text: &str) {
    for c in text.chars() {
        state.update(Event::Key(Key::plain(KeyCode::Char(c))));
    }
}

fn key(name: &str) -> Event {
    Event::Key(Key::parse(name).expect("a valid key name"))
}

fn run(id: &str) -> Event {
    Event::Run(action::action(id).expect("the action exists"))
}

/// A state with the idle session `s1`.
fn idle_session() -> State {
    let mut state = State::default();
    state.update(opened("s1"));
    state
}

fn session<'a>(state: &'a State, id: &str) -> &'a Session {
    state
        .sessions()
        .get(&id.into())
        .expect("the session exists")
}

/// The notes at the end of the timeline of `s1`, with their kinds.
fn notes(state: &State) -> Vec<(NoteKind, String)> {
    session(state, "s1")
        .timeline
        .items()
        .iter()
        .filter_map(|item| match item {
            Item::Note(note) => Some((note.kind, note.text.clone())),
            _ => None,
        })
        .collect()
}

fn prompts(state: &mut State) -> Vec<(String, String)> {
    state
        .take_commands()
        .into_iter()
        .filter_map(|command| match command {
            ModelCommand::Prompt {
                session, content, ..
            } => match content.as_slice() {
                [ContentBlock::Text(text)] => Some((session.0, text.clone())),
                other => panic!("one text block: {other:?}"),
            },
            _ => None,
        })
        .collect()
}

fn cancels(state: &mut State) -> usize {
    state
        .take_commands()
        .into_iter()
        .filter(|command| matches!(command, ModelCommand::Interrupt(_)))
        .count()
}

fn row(state: &State, now: Instant) -> Option<String> {
    state.status_row(now).map(|row| row.text)
}

fn seconds(base: Instant, seconds: u64) -> Instant {
    base + Duration::from_secs(seconds)
}

/// A running session whose turn started at `base`.
fn running_at(base: Instant) -> State {
    let mut state = State::default();
    state.update_at(opened("s1"), base);
    state.update_at(running("s1"), base);
    state
}

// Scenario: prompt-turn > Submit in an idle session > Send a prompt
#[test]
fn enter_sends_the_draft_and_the_session_works() {
    let mut state = idle_session();
    typed(&mut state, "fix the test");

    state.update(key("enter"));

    assert_eq!(
        prompts(&mut state),
        [("s1".to_owned(), "fix the test".to_owned())]
    );
    assert_eq!(state.draft(), "");
    assert_eq!(
        row(&state, Instant::now())
            .as_deref()
            .map(|r| r.starts_with("Working")),
        Some(true)
    );
}

// Scenario: prompt-turn > Empty draft > Draft with only spaces
#[test]
fn a_draft_of_spaces_sends_nothing_and_stays() {
    let mut state = idle_session();
    typed(&mut state, "   ");
    let before = session(&state, "s1").timeline.clone();

    state.update(key("enter"));

    assert!(prompts(&mut state).is_empty());
    assert_eq!(state.draft(), "   ");
    assert_eq!(session(&state, "s1").timeline, before);
}

// Scenario: prompt-turn > Empty draft > Draft with only an image
#[test]
fn a_draft_with_only_an_image_is_sent() {
    let mut state = idle_session();
    state.insert_chip(Chip::image("[Image #1]"));

    state.update(key("enter"));

    let commands = state.take_commands();
    assert_eq!(commands.len(), 1);
    assert!(matches!(
        &commands[0],
        ModelCommand::Prompt { content, .. } if matches!(content.as_slice(), [ContentBlock::Image { .. }])
    ));
}

// Scenario: prompt-turn > Sessions that take no prompt > Reason table
#[test]
fn a_draft_for_no_session_or_a_disconnected_one_stays_with_its_reason() {
    // No session is visible.
    let mut state = State::default();
    typed(&mut state, "hello");
    state.update(key("enter"));
    assert!(prompts(&mut state).is_empty());
    assert_eq!(state.footer_message(), Some("There is no session"));
    assert_eq!(state.draft(), "hello");

    // The visible session is disconnected.
    let mut state = idle_session();
    state.update(Event::Agent(AgentEvent::Failed(AgentFailure {
        kind: FailureKind::Exit(ProcessEnd::Status(1)),
        error_output: Vec::new(),
    })));
    typed(&mut state, "hello");
    state.update(key("enter"));
    assert!(prompts(&mut state).is_empty());
    assert_eq!(state.footer_message(), Some("The session is disconnected"));
    assert_eq!(state.draft(), "hello");
}

// Scenario: prompt-turn > Sessions that take no prompt > Agent exited
#[test]
fn enter_after_the_agent_exited_keeps_the_draft() {
    let mut state = idle_session();
    state.update(Event::Agent(AgentEvent::Failed(AgentFailure {
        kind: FailureKind::Exit(ProcessEnd::Signal(9)),
        error_output: Vec::new(),
    })));
    assert!(matches!(state.connection(), Connection::Failed(_)));
    typed(&mut state, "hello");

    state.update(key("enter"));

    assert_eq!(state.footer_message(), Some("The session is disconnected"));
    assert_eq!(state.draft(), "hello");
}

// Scenario: prompt-turn > Status row > Status table
#[test]
fn the_status_row_has_the_text_of_each_activity() {
    let base = Instant::now();
    let now = seconds(base, 12);

    let state = running_at(base);
    assert_eq!(row(&state, now).as_deref(), Some("Working · 12s"));
    assert!(state.status_row(now).unwrap().spinner);

    let mut waiting = running_at(base);
    waiting.update_at(update("s1", permission("r1")), now);
    assert_eq!(row(&waiting, now).as_deref(), Some("Waiting for you · 12s"));
    assert!(!waiting.status_row(now).unwrap().spinner);

    let mut unknown = running_at(base);
    unknown.update_at(update("s1", report(ReportedState::Unknown, None)), base);
    assert_eq!(row(&unknown, now).as_deref(), Some("State unknown"));

    let mut busy = running_at(base);
    busy.update_at(
        update("s1", report(ReportedState::Other("_review".into()), None)),
        base,
    );
    assert_eq!(row(&busy, now).as_deref(), Some("Working (_review) · 12s"));

    let mut done = running_at(base);
    done.update_at(idle("s1", Some(StopReason::EndTurn)), now);
    assert_eq!(row(&done, now), None);
}

// Scenario: prompt-turn > Status row > Changed interrupt key
#[test]
fn the_status_row_names_the_configured_interrupt_key() {
    let mut settings = Settings::default();
    let entries: KeyEntries = [("app.interrupt".to_owned(), vec!["ctrl+q".to_owned()])]
        .into_iter()
        .collect();
    settings.keys = BTreeMap::from([("global".to_owned(), entries)]);
    let base = Instant::now();
    let mut state = State::new(settings, Vec::new());
    state.update_at(opened("s1"), base);
    state.update_at(running("s1"), base);

    assert_eq!(row(&state, base).as_deref(), Some("Working · 0s"));
}

// Scenario: prompt-turn > Elapsed time > Time format table
#[test]
fn the_elapsed_time_has_the_format_of_the_table() {
    for (elapsed, text) in [(0, "0s"), (59, "59s"), (62, "1m 02s"), (3662, "1h 01m 02s")] {
        assert_eq!(format_elapsed(Duration::from_secs(elapsed)), text);
    }
    // The status row shows the same text.
    let base = Instant::now();
    let state = running_at(base);
    assert_eq!(
        row(&state, seconds(base, 62)).as_deref(),
        Some("Working · 1m 02s")
    );
}

// Scenario: prompt-turn > Elapsed time > Time while the session waits for the user
#[test]
fn the_time_of_a_request_that_waits_does_not_count() {
    let base = Instant::now();
    let mut state = running_at(base);
    state.update_at(update("s1", permission("r1")), seconds(base, 10));
    state.update_at(
        update("s1", SessionUpdate::RequestEnded("r1".into())),
        seconds(base, 40),
    );

    assert_eq!(
        row(&state, seconds(base, 45)).as_deref(),
        Some("Working · 15s")
    );
}

// Scenario: prompt-turn > Note at the turn end > Stop reason table
#[test]
fn each_stop_reason_writes_its_note() {
    let error = StopReason::Error(Some(TurnError {
        code: -32603,
        message: "boom".into(),
    }));
    let table = [
        (Some(StopReason::EndTurn), None),
        (
            Some(StopReason::MaxTokens),
            Some((NoteKind::Warning, "Stopped: token limit")),
        ),
        (
            Some(StopReason::MaxTurnRequests),
            Some((NoteKind::Warning, "Stopped: request limit")),
        ),
        (
            Some(StopReason::Refusal),
            Some((NoteKind::Warning, "The agent refused")),
        ),
        (
            Some(StopReason::Cancelled),
            Some((NoteKind::Information, "Interrupted")),
        ),
        (Some(error), Some((NoteKind::Error, "Error -32603: boom"))),
        (
            Some(StopReason::Error(None)),
            Some((NoteKind::Error, "Error")),
        ),
        (
            Some(StopReason::Other("paused_for_review".into())),
            Some((NoteKind::Warning, "Stopped: paused_for_review")),
        ),
        (None, None),
    ];
    for (stop, note) in table {
        let base = Instant::now();
        let mut state = running_at(base);
        state.update_at(idle("s1", stop.clone()), seconds(base, 2));
        // One row: the stop note and the time, or `Done in` and the time.
        let expected = match note {
            Some((kind, text)) => (kind, format!("{text} · 2s")),
            None => (NoteKind::Summary, "Done in 2s".to_owned()),
        };
        assert_eq!(notes(&state), [expected], "{stop:?}");
        assert_eq!(
            stop_note(stop.as_ref()),
            note.map(|(kind, text)| (kind, text.to_owned()))
        );
    }
}

// Scenario: prompt-turn > Note at the turn end > Idle state two times
#[test]
fn a_second_idle_state_is_no_second_turn_end() {
    let mut state = idle_session();
    state.update(running("s1"));
    state.update(idle("s1", Some(StopReason::EndTurn)));
    let once = notes(&state);

    state.update(idle("s1", Some(StopReason::EndTurn)));

    assert_eq!(once.len(), 1, "one summary note");
    assert_eq!(notes(&state), once);
}

// Scenario: prompt-turn > Time and tokens of the turn end row > Summary with no token use
#[test]
fn the_summary_has_the_elapsed_time() {
    let base = Instant::now();
    let mut state = running_at(base);

    state.update_at(idle("s1", Some(StopReason::EndTurn)), seconds(base, 62));

    assert_eq!(
        notes(&state).last(),
        Some(&(NoteKind::Summary, "Done in 1m 02s".to_owned()))
    );
}

// Scenario: prompt-turn > Time and tokens of the turn end row > Summary with token use
#[test]
fn the_summary_has_the_token_use() {
    let base = Instant::now();
    let mut state = running_at(base);
    let usage = TokenUse {
        input: Some(12345),
        output: Some(950),
        total: 13295,
        thought: None,
        cached_read: None,
        cached_write: None,
    };
    state.update_at(
        update("s1", SessionUpdate::TurnUsage(usage)),
        seconds(base, 62),
    );

    state.update_at(idle("s1", Some(StopReason::EndTurn)), seconds(base, 62));

    assert_eq!(
        notes(&state).last(),
        Some(&(
            NoteKind::Summary,
            "Done in 1m 02s · 12.3k in · 950 out".to_owned()
        ))
    );
}

// Scenario: prompt-turn > Time and tokens of the turn end row > Summary after an interrupt
#[test]
fn an_interrupted_turn_ends_with_one_row() {
    let base = Instant::now();
    let mut state = running_at(base);

    state.update_at(idle("s1", Some(StopReason::Cancelled)), seconds(base, 8));

    assert_eq!(
        notes(&state),
        [(NoteKind::Information, "Interrupted · 8s".to_owned())]
    );
}

// Scenario: prompt-turn > Time and tokens of the turn end row > Row with input tokens only
#[test]
fn a_row_shows_only_the_tokens_that_the_agent_reports() {
    let base = Instant::now();
    let mut state = running_at(base);
    let usage = TokenUse {
        input: Some(48000),
        output: None,
        total: 48000,
        thought: None,
        cached_read: None,
        cached_write: None,
    };
    state.update_at(
        update("s1", SessionUpdate::TurnUsage(usage)),
        seconds(base, 190),
    );

    state.update_at(idle("s1", Some(StopReason::MaxTokens)), seconds(base, 190));

    assert_eq!(
        notes(&state),
        [(
            NoteKind::Warning,
            "Stopped: token limit · 3m 10s · 48.0k in".to_owned()
        )]
    );
}

// Scenario: prompt-turn > Time and tokens of the turn end row > Error with token use
#[test]
fn an_error_row_has_the_time_and_the_tokens() {
    let base = Instant::now();
    let mut state = running_at(base);
    let usage = TokenUse {
        input: None,
        output: Some(950),
        total: 950,
        thought: None,
        cached_read: None,
        cached_write: None,
    };
    state.update_at(
        update("s1", SessionUpdate::TurnUsage(usage)),
        seconds(base, 8),
    );
    let error = StopReason::Error(Some(TurnError {
        code: -32603,
        message: "boom".into(),
    }));

    state.update_at(idle("s1", Some(error)), seconds(base, 8));

    assert_eq!(
        notes(&state),
        [(
            NoteKind::Error,
            "Error -32603: boom · 8s · 950 out".to_owned()
        )]
    );
}

// Scenario: prompt-turn > Note at the turn end > Error on the prompt request in v1
#[test]
fn an_error_turn_has_one_error_row() {
    let mut state = idle_session();
    state.update(running("s1"));
    let error = StopReason::Error(Some(TurnError {
        code: -32603,
        message: "boom".into(),
    }));

    state.update(idle("s1", Some(error)));

    assert_eq!(
        notes(&state),
        [(NoteKind::Error, "Error -32603: boom · 0s".to_owned())]
    );
    assert_eq!(
        session(&state, "s1").activity(),
        lott_core::model::Activity::Idle
    );
}

// Scenario: prompt-turn > Token count format > Count format table
#[test]
fn a_token_count_has_the_format_of_the_table() {
    for (count, text) in [
        (0, "0"),
        (950, "950"),
        (1000, "1.0k"),
        (12345, "12.3k"),
        (999_999, "999.9k"),
        (1_234_567, "1.2M"),
    ] {
        assert_eq!(format_tokens(count), text);
    }
}

// Scenario: prompt-turn > Refusal in v1 > Refused prompt in v2
#[test]
fn a_refusal_without_a_dropped_turn_dims_nothing() {
    let mut state = idle_session();
    state.update(update(
        "s1",
        SessionUpdate::PromptSent {
            prompt: lott_core::model::PromptId(1),
            content: vec![ContentBlock::Text("do it".into())],
        },
    ));
    state.update(running("s1"));

    state.update(idle("s1", Some(StopReason::Refusal)));

    let session = session(&state, "s1");
    assert!((0..session.timeline.items().len()).all(|index| !session.is_dimmed(index)));
}

// Scenario: prompt-turn > Prompt that the agent did not take > Prompt comes back from the history
#[test]
fn a_prompt_that_failed_comes_back_with_up() {
    let mut state = idle_session();
    typed(&mut state, "fix it");
    state.update(key("enter"));
    state.update(idle(
        "s1",
        Some(StopReason::Error(Some(TurnError {
            code: -32603,
            message: "boom".into(),
        }))),
    ));
    assert_eq!(state.draft(), "");

    state.update(key("up"));

    assert_eq!(state.draft(), "fix it");
}

// Scenario: prompt-turn > Interrupt layers > Overlay in a busy session
#[test]
fn esc_closes_an_overlay_before_it_interrupts() {
    let mut state = idle_session();
    state.update(running("s1"));
    state.update(run("session.list"));
    assert!(matches!(state.focus(), Focus::Overlay(_)));
    state.take_commands();

    state.update(key("esc"));

    assert_eq!(state.focus(), Focus::Composer);
    assert_eq!(cancels(&mut state), 0);
}

// Scenario: prompt-turn > Interrupt layers > Busy session
#[test]
fn esc_in_a_busy_session_sends_the_cancel() {
    let mut state = idle_session();
    state.update(running("s1"));
    state.take_commands();

    state.update(key("esc"));

    assert_eq!(
        state.take_commands(),
        [ModelCommand::Interrupt("s1".into())]
    );
}

// Scenario: prompt-turn > Interrupt layers > Idle session
#[test]
fn esc_in_an_idle_session_changes_nothing() {
    let mut state = idle_session();
    typed(&mut state, "text");
    state.take_commands();

    state.update(key("esc"));

    assert!(state.take_commands().is_empty());
    assert_eq!(state.draft(), "text");
    assert_eq!(state.footer_message(), None);
    assert_eq!(state.status_row(Instant::now()), None);
}

// Scenario: prompt-turn > Interrupt of a turn > Interrupt a running turn
#[test]
fn an_interrupt_cancels_the_tool_calls_and_shows_interrupting() {
    let mut state = idle_session();
    state.update(running("s1"));
    state.update(update("s1", tool("t1", ToolStatus::InProgress)));
    state.take_commands();

    state.update(key("esc"));

    assert_eq!(
        state.take_commands(),
        [ModelCommand::Interrupt("s1".into())]
    );
    assert!(row(&state, Instant::now()).is_some_and(|r| r.starts_with("Interrupting · ")));
    assert!(!state.status_row(Instant::now()).unwrap().spinner);
    assert_eq!(tool_status(&state, "t1"), ToolStatus::Cancelled);
}

fn tool_status(state: &State, id: &str) -> ToolStatus {
    match session(state, "s1")
        .timeline
        .get(&ItemKey::ToolCall(id.into()))
    {
        Some(Item::ToolCall(call)) => call.status,
        other => panic!("the tool call exists: {other:?}"),
    }
}

// Scenario: prompt-turn > Interrupt of a turn > Update after the interrupt
#[test]
fn an_update_after_the_interrupt_still_applies() {
    let mut state = idle_session();
    state.update(running("s1"));
    state.update(update("s1", tool("t1", ToolStatus::InProgress)));
    state.update(key("esc"));

    state.update(update("s1", tool("t1", ToolStatus::Completed)));

    assert_eq!(tool_status(&state, "t1"), ToolStatus::Completed);
}

// Scenario: prompt-turn > Interrupt of a turn > Turn ends after the interrupt
#[test]
fn the_turn_end_after_an_interrupt_clears_the_row_and_writes_the_note() {
    let mut state = idle_session();
    state.update(running("s1"));
    state.update(key("esc"));
    assert!(row(&state, Instant::now()).is_some_and(|r| r.starts_with("Interrupting · ")));

    state.update(idle("s1", Some(StopReason::Cancelled)));

    assert_eq!(row(&state, Instant::now()), None);
    assert_eq!(
        notes(&state)[0],
        (NoteKind::Information, "Interrupted · 0s".to_owned())
    );
}

// Scenario: prompt-turn > Interrupt of a turn > Permission request at the interrupt
#[test]
fn an_interrupt_closes_the_permission_request() {
    let mut state = idle_session();
    state.update(running("s1"));
    state.update(update("s1", permission("r1")));
    assert!(!session(&state, "s1").requests.is_empty());

    state.update(key("esc"));

    assert!(session(&state, "s1").requests.is_empty());
}

// Scenario: prompt-turn > Second interrupt > Two interrupts
#[test]
fn a_second_interrupt_sends_nothing_and_tells_why() {
    let mut state = idle_session();
    state.update(running("s1"));
    state.take_commands();
    state.update(key("esc"));

    state.update(key("esc"));

    assert_eq!(cancels(&mut state), 1, "one cancel in total");
    assert_eq!(
        state.footer_message(),
        Some("Waiting for the agent to stop")
    );
}

// Scenario: prompt-turn > Second interrupt > Agent does not stop
#[test]
fn an_interrupted_turn_has_no_time_limit() {
    let base = Instant::now();
    let mut state = running_at(base);
    state.update_at(key("esc"), base);

    state.update_at(Event::Tick, seconds(base, 60));

    assert_eq!(
        row(&state, seconds(base, 60)).as_deref(),
        Some("Interrupting · 1m 00s")
    );
    assert_ne!(
        session(&state, "s1").activity(),
        lott_core::model::Activity::Idle
    );
}

// Scenario: prompt-turn > Interrupt layers > Interrupt table
#[test]
fn esc_does_the_first_step_of_the_table_that_applies() {
    let mut state = idle_session();
    state.update(running("s1"));
    state.update(run("session.list"));
    state.take_commands();

    // Step "Close the view" comes first.
    state.update(key("esc"));
    assert_eq!(state.focus(), Focus::Composer);
    assert_eq!(cancels(&mut state), 0);

    // Step "Interrupt the turn": the visible session is busy.
    state.update(key("esc"));
    assert_eq!(cancels(&mut state), 1);

    // Step "Nothing": the session is idle.
    state.update(idle("s1", Some(StopReason::Cancelled)));
    state.update(key("esc"));
    assert!(state.take_commands().is_empty());
}

#[test]
fn the_status_row_names_no_interrupt_key_with_one_key_or_none() {
    let base = Instant::now();
    for (keys, text) in [
        (vec!["ctrl+q", "ctrl+w"], "Working · 0s"),
        (vec![], "Working · 0s"),
    ] {
        let mut settings = Settings::default();
        let entries: KeyEntries = [(
            "app.interrupt".to_owned(),
            keys.into_iter().map(str::to_owned).collect(),
        )]
        .into_iter()
        .collect();
        settings.keys = BTreeMap::from([("global".to_owned(), entries)]);
        let mut state = State::new(settings, Vec::new());
        state.update_at(opened("s1"), base);
        state.update_at(running("s1"), base);
        assert_eq!(row(&state, base).as_deref(), Some(text));
    }
}

// Scenario: prompt-turn > Queue a prompt > Enter in a busy session
#[test]
fn enter_in_a_busy_session_queues_the_draft() {
    let mut state = idle_session();
    state.update(running("s1"));
    state.take_commands();
    typed(&mut state, "then run the tests");

    state.update(key("enter"));

    assert!(prompts(&mut state).is_empty());
    assert_eq!(state.draft(), "");
    assert_eq!(
        queue_lines(&state),
        ["then run the tests | queued · Alt+Up edit"]
    );
    assert_eq!(
        session(&state, "s1").queue,
        [vec![ContentBlock::Text("then run the tests".into())]]
    );
}

fn steering_abilities() -> Event {
    Event::Agent(AgentEvent::Abilities {
        abilities: Abilities {
            steering: true,
            ..Abilities::default()
        },
        auth_methods: Vec::new(),
    })
}

fn queue_texts(state: &State, id: &str) -> Vec<String> {
    session(state, id)
        .queue
        .iter()
        .map(|content| {
            content
                .iter()
                .filter_map(|block| match block {
                    ContentBlock::Text(text) => Some(text.as_str()),
                    _ => None,
                })
                .collect()
        })
        .collect()
}

fn connected_starting() -> State {
    let mut state = State::default();
    state.set_directory(PathBuf::from("/work"));
    state.update(Event::Agent(AgentEvent::Connected {
        name: "Fake Agent".into(),
    }));
    state.take_commands();
    state
}

fn busy_with_queue(items: &[&str]) -> State {
    let mut state = idle_session();
    state.update(running("s1"));
    state.take_commands();
    for item in items {
        typed(&mut state, item);
        state.update(key("enter"));
    }
    state.take_commands();
    state
}

// `prompt.send_now` obeys the same rules of `Sessions that take no prompt`.
#[test]
fn send_now_for_no_session_or_a_disconnected_one_stays_with_its_reason() {
    let mut state = State::default();
    typed(&mut state, "hello");
    state.update(key("ctrl+x"));
    assert!(state.take_commands().is_empty());
    assert_eq!(state.footer_message(), Some("There is no session"));
    assert_eq!(state.draft(), "hello");

    let mut state = idle_session();
    state.update(Event::Agent(AgentEvent::Failed(AgentFailure {
        kind: FailureKind::Exit(ProcessEnd::Status(1)),
        error_output: Vec::new(),
    })));
    typed(&mut state, "hello");
    state.update(key("ctrl+x"));
    assert!(state.take_commands().is_empty());
    assert_eq!(state.footer_message(), Some("The session is disconnected"));
    assert_eq!(state.draft(), "hello");
}

// Scenario: prompt-turn > Prompt for a session that is not ready > Prompt while the session starts
#[test]
fn enter_while_the_session_starts_queues_the_draft() {
    let mut state = connected_starting();
    typed(&mut state, "hello");

    state.update(key("enter"));

    assert!(prompts(&mut state).is_empty());
    assert_eq!(state.draft(), "");
    assert_eq!(queue_lines(&state), ["hello | queued · Alt+Up edit"]);
}

// Scenario: prompt-turn > Prompt for a session that is not ready > Session becomes ready
#[test]
fn a_queued_prompt_sends_when_the_starting_session_becomes_ready() {
    let mut state = connected_starting();
    typed(&mut state, "hello");
    state.update(key("enter"));
    assert!(prompts(&mut state).is_empty());

    state.update(opened("s1"));

    assert_eq!(prompts(&mut state), [("s1".to_owned(), "hello".to_owned())]);
    assert!(session(&state, "s1").queue.is_empty());
}

// Scenario: prompt-turn > Queue a prompt > Enter while the session waits for the user
#[test]
fn submit_while_the_session_waits_for_the_user_queues_the_draft() {
    let mut state = idle_session();
    state.update(running("s1"));
    // A permission dialog takes the keys, so the session waits by its report.
    state.update(update("s1", report(ReportedState::RequiresAction, None)));
    state.take_commands();
    typed(&mut state, "next");

    state.update(run("prompt.submit"));

    assert!(prompts(&mut state).is_empty());
    assert_eq!(queue_texts(&state, "s1"), ["next"]);
}

// Scenario: prompt-turn > Queue rows > Two queued prompts
#[test]
fn two_queued_prompts_show_in_order() {
    let state = busy_with_queue(&["a", "b"]);

    assert_eq!(
        queue_lines(&state),
        ["a | queued", "b | queued · Alt+Up edit"]
    );
}

// Scenario: prompt-turn > Queue rows > Five queued prompts
#[test]
fn five_queued_prompts_show_three_and_a_count_row() {
    let state = busy_with_queue(&["one", "two", "three", "four", "five"]);

    assert_eq!(
        queue_lines(&state),
        ["one | queued", "two | queued", "three | queued", "+2 more"]
    );
}

// Scenario: prompt-turn > Queue rows > Prompt with many lines
#[test]
fn a_queued_prompt_with_a_blank_first_line_shows_the_first_non_blank_line() {
    let mut state = idle_session();
    state.update(running("s1"));
    state.update(key("ctrl+j"));
    typed(&mut state, "fix the bug");
    state.update(key("ctrl+j"));
    typed(&mut state, "third line");

    state.update(key("enter"));

    assert_eq!(queue_lines(&state), ["fix the bug | queued · Alt+Up edit"]);
}

// Scenario: prompt-turn > Queue rows > Prompt with only an image
#[test]
fn a_queued_prompt_with_only_an_image_shows_no_text() {
    let mut state = idle_session();
    state.update(running("s1"));
    state.insert_chip(Chip::image("[Image #1]"));

    state.update(key("enter"));

    assert_eq!(queue_lines(&state), ["(no text) | queued · Alt+Up edit"]);
}

// The full `Turn ends with a queue` scenario (with timeline user message order)
// is proved in `crates/lott-acp/tests/prompt_turn.rs`.
#[test]
fn a_normal_turn_end_sends_the_first_queued_prompt() {
    let mut state = busy_with_queue(&["a", "b"]);

    state.update(idle("s1", Some(StopReason::EndTurn)));

    assert_eq!(prompts(&mut state), [("s1".to_owned(), "a".to_owned())]);
    assert_eq!(queue_lines(&state), ["b | queued · Alt+Up edit"]);
    assert!(
        notes(&state)
            .last()
            .is_some_and(|(kind, text)| *kind == NoteKind::Summary && text.starts_with("Done in"))
    );
}

// Scenario: prompt-turn > Queue after a normal end > Session that is not visible
#[test]
fn a_turn_end_in_a_hidden_session_sends_its_queued_prompt() {
    let mut state = connected_starting();
    state.update(opened("s1"));
    state.update(running("s1"));
    typed(&mut state, "a");
    state.update(key("enter"));
    state.update(run("session.new"));
    state.update(opened("s2"));
    assert_eq!(state.visible().unwrap().id.0, "s2");
    state.take_commands();

    state.update(idle("s1", Some(StopReason::EndTurn)));

    assert_eq!(prompts(&mut state), [("s1".to_owned(), "a".to_owned())]);
    assert!(session(&state, "s1").queue.is_empty());
}

// Scenario: prompt-turn > Queue after a normal end > Idle state with no stop reason in v2
#[test]
fn an_idle_state_with_no_stop_reason_sends_the_queued_prompt() {
    let mut state = busy_with_queue(&["a"]);

    state.update(idle("s1", None));

    assert_eq!(prompts(&mut state), [("s1".to_owned(), "a".to_owned())]);
    assert!(session(&state, "s1").queue.is_empty());
}

// Scenario: prompt-turn > Paused queue > Turn ends with an interrupt
#[test]
fn a_cancelled_turn_pauses_the_queue() {
    let mut state = busy_with_queue(&["a"]);

    state.update(idle("s1", Some(StopReason::Cancelled)));

    assert!(prompts(&mut state).is_empty());
    assert_eq!(
        queue_lines(&state),
        ["Queue paused | Ctrl+X send", "a | queued · Alt+Up edit"]
    );
}

// Scenario: prompt-turn > Paused queue > Turn ends with an error
#[test]
fn an_error_turn_pauses_the_queue() {
    let mut state = busy_with_queue(&["a"]);
    let error = StopReason::Error(Some(TurnError {
        code: -32603,
        message: "boom".into(),
    }));

    state.update(idle("s1", Some(error)));

    assert!(prompts(&mut state).is_empty());
    assert_eq!(
        queue_lines(&state),
        ["Queue paused | Ctrl+X send", "a | queued · Alt+Up edit"]
    );
}

// Scenario: prompt-turn > Paused queue > Paused and empty
#[test]
fn an_empty_queue_shows_no_paused_row() {
    let mut state = idle_session();
    state.update(running("s1"));

    state.update(idle("s1", Some(StopReason::MaxTokens)));

    assert!(queue_lines(&state).is_empty());
}

#[test]
fn the_paused_row_names_the_last_send_now_key_or_none() {
    for (keys, expected) in [
        (vec!["ctrl+enter", "alt+s"], "Queue paused | Alt+S send"),
        (vec![], "Queue paused"),
    ] {
        let mut settings = Settings::default();
        let entries: KeyEntries = [(
            "prompt.send_now".to_owned(),
            keys.into_iter().map(str::to_owned).collect(),
        )]
        .into_iter()
        .collect();
        settings.keys = BTreeMap::from([("composer".to_owned(), entries)]);
        let mut state = State::new(settings, Vec::new());
        state.update(opened("s1"));
        state.update(running("s1"));
        typed(&mut state, "a");
        state.update(key("enter"));

        state.update(idle("s1", Some(StopReason::Cancelled)));

        assert_eq!(queue_lines(&state)[0], expected);
    }
}

// Scenario: prompt-turn > Continue a paused queue > Send the first queued prompt
#[test]
fn ctrl_x_with_an_empty_draft_sends_the_first_paused_prompt_and_resumes_the_queue() {
    let mut state = busy_with_queue(&["a", "b"]);
    state.update(idle("s1", Some(StopReason::Cancelled)));
    state.take_commands();

    state.update(key("ctrl+x"));
    assert_eq!(prompts(&mut state), [("s1".to_owned(), "a".to_owned())]);
    assert_eq!(queue_lines(&state), ["b | queued · Alt+Up edit"]);

    state.update(idle("s1", Some(StopReason::EndTurn)));
    assert_eq!(prompts(&mut state), [("s1".to_owned(), "b".to_owned())]);
    assert!(queue_lines(&state).is_empty());
}

// Scenario: prompt-turn > Continue a paused queue > New prompt goes first
#[test]
fn enter_with_a_draft_in_an_idle_session_sends_the_draft_and_resumes_the_paused_queue() {
    let mut state = busy_with_queue(&["a"]);
    state.update(idle("s1", Some(StopReason::Cancelled)));
    state.take_commands();
    typed(&mut state, "first");

    state.update(key("enter"));
    assert_eq!(prompts(&mut state), [("s1".to_owned(), "first".to_owned())]);
    assert_eq!(queue_lines(&state), ["a | queued · Alt+Up edit"]);

    state.update(idle("s1", Some(StopReason::EndTurn)));
    assert_eq!(prompts(&mut state), [("s1".to_owned(), "a".to_owned())]);
}

// Scenario: prompt-turn > Continue a paused queue > Nothing to send
#[test]
fn ctrl_x_with_an_empty_draft_and_empty_queue_does_nothing() {
    let mut state = idle_session();
    state.take_commands();

    state.update(key("ctrl+x"));

    assert!(state.take_commands().is_empty());
    assert_eq!(state.footer_message(), None);
}

// Scenario: prompt-turn > Pull the last queued prompt > Pull into an empty draft
#[test]
fn alt_up_moves_the_last_queued_prompt_to_the_draft() {
    let mut state = busy_with_queue(&["a", "b"]);

    state.update(key("alt+up"));

    assert_eq!(state.draft(), "b");
    assert_eq!(queue_texts(&state, "s1"), ["a"]);
}

#[test]
fn alt_up_keeps_attachments_with_the_pulled_prompt() {
    let mut state = busy_with_queue(&["a"]);
    typed(&mut state, "b ");
    state.insert_chip(Chip::image("[Image #1]"));
    state.update(key("enter"));

    state.update(key("alt+up"));

    assert_eq!(state.draft(), "b [Image #1]");
    assert_eq!(state.composer().chips().len(), 1);
    assert_eq!(queue_texts(&state, "s1"), ["a"]);
}

// Scenario: prompt-turn > Pull the last queued prompt > Draft has text
#[test]
fn alt_up_with_a_non_empty_draft_shows_clear_the_draft_first() {
    let mut state = busy_with_queue(&["a"]);
    typed(&mut state, "x");

    state.update(key("alt+up"));

    assert_eq!(state.draft(), "x");
    assert_eq!(queue_texts(&state, "s1"), ["a"]);
    assert_eq!(state.footer_message(), Some("Clear the draft first"));
}

// Scenario: prompt-turn > Pull the last queued prompt > Empty queue
#[test]
fn alt_up_with_an_empty_queue_has_no_effect() {
    let mut state = idle_session();
    typed(&mut state, "x");

    state.update(key("alt+up"));

    assert_eq!(state.draft(), "x");
    assert_eq!(state.footer_message(), None);
}

// Scenario: prompt-turn > Queue overlay > Open the queue
#[test]
fn slash_queue_opens_the_queue_overlay_with_every_queued_prompt() {
    let mut state = busy_with_queue(&["one", "two", "three", "four", "five"]);
    typed(&mut state, "/queue");

    state.update(key("enter"));

    assert_eq!(state.focus(), Focus::Overlay(Overlay::Queue));
    let view = state.queue_view().expect("queue overlay is open");
    let rows: Vec<&str> = view.rows.iter().map(|r| r.text.as_str()).collect();
    assert_eq!(
        rows,
        [
            "Queued 1: one",
            "Queued 2: two",
            "Queued 3: three",
            "Queued 4: four",
            "Queued 5: five",
        ]
    );
}

// Scenario: prompt-turn > Queue overlay > Edit a queued prompt
#[test]
fn enter_in_the_queue_overlay_moves_the_selected_prompt_to_the_draft_and_closes() {
    let mut state = busy_with_queue(&["a", "b", "c"]);
    state.update(run("queue.open"));
    state.update(key("down"));

    state.update(key("enter"));

    assert_eq!(state.draft(), "b");
    assert_eq!(queue_texts(&state, "s1"), ["a", "c"]);
    assert_eq!(state.focus(), Focus::Composer);
    assert!(state.queue_view().is_none());
}

#[test]
fn queue_open_on_an_empty_queue_reports_empty() {
    let mut state = idle_session();

    state.update(run("queue.open"));

    assert_eq!(state.focus(), Focus::Overlay(Overlay::Queue));
    let view = state.queue_view().expect("queue overlay is open");
    assert!(view.empty);
    assert!(view.rows.is_empty());
}

#[test]
fn enter_in_the_queue_overlay_with_a_draft_keeps_the_overlay_open() {
    let mut state = busy_with_queue(&["a", "b"]);
    typed(&mut state, "draft");
    state.update(run("queue.open"));

    state.update(key("enter"));

    assert_eq!(state.draft(), "draft");
    assert_eq!(queue_texts(&state, "s1"), ["a", "b"]);
    assert_eq!(state.focus(), Focus::Overlay(Overlay::Queue));
    assert_eq!(state.footer_message(), Some("Clear the draft first"));
}

// Scenario: prompt-turn > Remove and move queued prompts > Remove a prompt
#[test]
fn delete_in_the_queue_overlay_removes_the_selected_prompt_and_stays_open() {
    let mut state = busy_with_queue(&["a", "b", "c"]);
    state.update(run("queue.open"));
    state.update(key("down"));

    state.update(key("delete"));

    assert_eq!(queue_texts(&state, "s1"), ["a", "c"]);
    assert_eq!(state.focus(), Focus::Overlay(Overlay::Queue));
}

// Scenario: prompt-turn > Remove and move queued prompts > Move a prompt up
#[test]
fn alt_up_in_the_queue_overlay_moves_the_selected_prompt_up_and_keeps_selection() {
    let mut state = busy_with_queue(&["a", "b", "c"]);
    state.update(run("queue.open"));
    state.update(key("down"));
    state.update(key("down"));

    state.update(key("alt+up"));
    state.update(key("alt+up"));

    assert_eq!(queue_texts(&state, "s1"), ["c", "a", "b"]);
    let view = state.queue_view().expect("queue overlay is open");
    assert_eq!(view.selected, 0);
    assert_eq!(view.rows[0].text, "Queued 1: c");
}

// Scenario: prompt-turn > Remove and move queued prompts > Move past the end
#[test]
fn moving_past_the_start_or_end_of_the_queue_has_no_effect() {
    let mut state = busy_with_queue(&["a", "b"]);
    state.update(run("queue.open"));
    state.update(key("alt+up"));
    assert_eq!(queue_texts(&state, "s1"), ["a", "b"]);

    state.update(key("down"));
    state.update(key("alt+down"));
    assert_eq!(queue_texts(&state, "s1"), ["a", "b"]);
    assert_eq!(state.queue_view().unwrap().selected, 1);
}

#[test]
fn ctrl_x_with_steering_sends_send_now_without_cancel() {
    let mut state = idle_session();
    state.update(steering_abilities());
    state.update(running("s1"));
    state.take_commands();
    typed(&mut state, "use the other file");

    state.update(key("ctrl+x"));

    assert_eq!(state.draft(), "");
    let commands = state.take_commands();
    assert_eq!(commands.len(), 1);
    assert!(matches!(
        &commands[0],
        ModelCommand::SendNow { session, content, .. }
            if session.0 == "s1" && content == &[ContentBlock::Text("use the other file".into())]
    ));
    assert_eq!(queue_lines(&state), ["use the other file | sending"]);
}

// Scenario: prompt-turn > Send now > Idle session
#[test]
fn ctrl_x_in_an_idle_session_sends_the_prompt_immediately() {
    let mut state = idle_session();
    typed(&mut state, "hello");

    state.update(key("ctrl+x"));

    assert_eq!(prompts(&mut state), [("s1".to_owned(), "hello".to_owned())]);
    assert_eq!(state.draft(), "");
}

// Scenario: prompt-turn > Send now with an interrupt > Interrupt and send
#[test]
fn ctrl_x_without_steering_puts_the_draft_first_and_interrupts() {
    let mut state = busy_with_queue(&["later"]);
    typed(&mut state, "stop that");

    state.update(key("ctrl+x"));

    assert_eq!(state.draft(), "");
    assert_eq!(
        state.take_commands(),
        [ModelCommand::Interrupt("s1".into())]
    );
    assert_eq!(
        queue_lines(&state),
        ["stop that | queued", "later | queued · Alt+Up edit"]
    );
}

// Scenario: prompt-turn > Send now with an interrupt > Turn ends after the interrupt
#[test]
fn the_turn_end_after_send_now_interrupt_sends_the_prompt_without_pausing() {
    let mut state = busy_with_queue(&["later"]);
    typed(&mut state, "stop that");
    state.update(key("ctrl+x"));
    state.take_commands();

    state.update(idle("s1", Some(StopReason::Cancelled)));

    assert_eq!(
        prompts(&mut state),
        [("s1".to_owned(), "stop that".to_owned())]
    );
    assert_eq!(queue_lines(&state), ["later | queued · Alt+Up edit"]);
}

// Scenario: prompt-turn > Send now with an interrupt > Second send now
#[test]
fn a_second_ctrl_x_while_interrupting_keeps_the_draft_and_tells_why() {
    let mut state = idle_session();
    state.update(running("s1"));
    state.update(key("esc"));
    state.take_commands();
    typed(&mut state, "and this");

    state.update(key("ctrl+x"));

    assert_eq!(state.draft(), "and this");
    assert!(state.take_commands().is_empty());
    assert_eq!(
        state.footer_message(),
        Some("Waiting for the agent to stop")
    );
}

// Scenario: prompt-turn > One prompt that waits for the agent > Second send now before the answer
#[test]
fn a_second_ctrl_x_while_sending_keeps_the_draft_and_shows_the_message() {
    let mut state = idle_session();
    state.update(steering_abilities());
    state.update(running("s1"));
    typed(&mut state, "use the other file");
    state.update(key("ctrl+x"));
    state.take_commands();
    typed(&mut state, "and the tests");

    state.update(key("ctrl+x"));

    assert!(state.take_commands().is_empty());
    assert_eq!(state.draft(), "and the tests");
    assert_eq!(
        state.footer_message(),
        Some("The agent has not taken the last prompt")
    );
}

// Scenario: prompt-turn > One prompt that waits for the agent > Enter before the answer
#[test]
fn enter_while_sending_queues_after_the_sending_row() {
    let mut state = idle_session();
    state.update(steering_abilities());
    state.update(running("s1"));
    typed(&mut state, "use the other file");
    state.update(key("ctrl+x"));
    state.take_commands();
    typed(&mut state, "and the tests");

    state.update(key("enter"));

    assert!(state.take_commands().is_empty());
    assert_eq!(
        queue_lines(&state),
        [
            "use the other file | sending",
            "and the tests | queued · Alt+Up edit"
        ]
    );
}

// Scenario: prompt-turn > Send-now hint > Send-now hint table
#[test]
fn the_send_now_hint_names_the_v1_effect_with_and_without_steering() {
    let mut state = idle_session();
    assert_eq!(state.send_now_hint(), None);
    state.update(running("s1"));
    assert_eq!(
        state
            .send_now_hint()
            .map(|hint| hint.to_string())
            .as_deref(),
        Some("Ctrl+X interrupt and send")
    );

    state.update(steering_abilities());
    assert_eq!(
        state
            .send_now_hint()
            .map(|hint| hint.to_string())
            .as_deref(),
        Some("Ctrl+X steer")
    );
}

// Scenario: prompt-turn > No prompt without the user > Prompt suggestion arrives
#[test]
fn a_prompt_suggestion_sends_no_prompt() {
    let mut state = idle_session();
    state.take_commands();

    state.update(update(
        "s1",
        SessionUpdate::Suggestions(vec![vec![ContentBlock::Text("Run the tests".into())]]),
    ));

    assert!(prompts(&mut state).is_empty());
}

// Scenario: prompt-turn > No prompt without the user > Session message arrives
#[test]
fn a_session_message_sends_no_prompt() {
    let mut state = idle_session();
    state.take_commands();

    state.update(update(
        "s1",
        SessionUpdate::SessionMessage(Box::new(SessionMessageUpdate {
            id: "sm1".into(),
            content: Field::Value(vec![ContentBlock::Text("hello".into())]),
            ..SessionMessageUpdate::default()
        })),
    ));

    assert!(prompts(&mut state).is_empty());
}

// Scenario: prompt-turn > Queue of each session > Change of the visible session
#[test]
fn each_session_keeps_its_own_queue_across_visibility_changes() {
    let mut state = connected_starting();
    state.update(opened("s1"));
    state.update(running("s1"));
    typed(&mut state, "a");
    state.update(key("enter"));
    assert_eq!(queue_lines(&state), ["a | queued · Alt+Up edit"]);

    state.update(run("session.new"));
    state.update(opened("s2"));
    assert!(queue_lines(&state).is_empty());

    state.update(session_event(SessionEvent::Closed { id: "s2".into() }));
    assert_eq!(state.visible().unwrap().id.0, "s1");
    assert_eq!(queue_lines(&state), ["a | queued · Alt+Up edit"]);
}

// Scenario: prompt-turn > Queue of each session > Agent exits with a queue
#[test]
fn an_agent_exit_keeps_and_pauses_the_queue() {
    let mut state = busy_with_queue(&["a"]);

    state.update(Event::Agent(AgentEvent::Failed(AgentFailure {
        kind: FailureKind::Exit(ProcessEnd::Status(1)),
        error_output: Vec::new(),
    })));

    assert!(prompts(&mut state).is_empty());
    assert_eq!(
        queue_lines(&state),
        ["Queue paused | Ctrl+X send", "a | queued · Alt+Up edit"]
    );
}

// Scenario: prompt-turn > Queue of each session > Pull a prompt back after the agent exited
#[test]
fn alt_up_pulls_a_queued_prompt_after_the_agent_exited() {
    let mut state = busy_with_queue(&["a"]);
    state.update(Event::Agent(AgentEvent::Failed(AgentFailure {
        kind: FailureKind::Exit(ProcessEnd::Status(1)),
        error_output: Vec::new(),
    })));

    state.update(key("alt+up"));

    assert_eq!(state.draft(), "a");
    assert!(queue_lines(&state).is_empty());
}

// Scenario: prompt-turn > Agent command as a prompt > Agent command in a busy session
#[test]
fn an_agent_command_in_a_busy_session_is_queued() {
    let mut state = idle_session();
    state.update(update(
        "s1",
        SessionUpdate::Commands(vec![AdvertisedCommand {
            name: "compact".into(),
            description: "Compact context".into(),
            hint: None,
            skill: false,
        }]),
    ));
    state.update(running("s1"));
    state.take_commands();
    typed(&mut state, "/compact");

    state.update(key("enter"));

    assert!(prompts(&mut state).is_empty());
    assert_eq!(queue_lines(&state), ["/compact | queued · Alt+Up edit"]);
}
