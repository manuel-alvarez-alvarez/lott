//! The state rules of the `prompt-turn` capability: the submit, the status
//! row, the elapsed time, the turn end and the interrupt.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime};

use lott_core::model::{
    ContentBlock, Item, NoteKind, PendingRequest, ReportedState, RequestKind, Session,
    SessionEvent, SessionUpdate, StateReport, StopReason, TokenUse, ToolCallUpdate, ToolStatus,
    TurnError,
};
use lott_core::model::{Field, ItemKey};
use lott_core::settings::KeyEntries;
use lott_core::shell::Focus;
use lott_core::turn::{format_elapsed, format_tokens, stop_note};
use lott_core::{
    AgentEvent, AgentFailure, Chip, Connection, Event, FailureKind, Key, KeyCode, ModelCommand,
    ProcessEnd, Settings, State, action,
};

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
    assert_eq!(
        row(&state, now).as_deref(),
        Some("Working 12s · Esc to interrupt")
    );
    assert!(state.status_row(now).unwrap().spinner);

    let mut waiting = running_at(base);
    waiting.update_at(update("s1", permission("r1")), base);
    assert_eq!(row(&waiting, now).as_deref(), Some("Waiting for you"));

    let mut unknown = running_at(base);
    unknown.update_at(update("s1", report(ReportedState::Unknown, None)), base);
    assert_eq!(row(&unknown, now).as_deref(), Some("State unknown"));

    let mut busy = running_at(base);
    busy.update_at(
        update("s1", report(ReportedState::Other("_review".into()), None)),
        base,
    );
    assert_eq!(
        row(&busy, now).as_deref(),
        Some("Working (_review) 12s · Esc to interrupt")
    );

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

    assert_eq!(
        row(&state, base).as_deref(),
        Some("Working 0s · Ctrl+Q to interrupt")
    );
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
        Some("Working 1m 02s · Esc to interrupt")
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
        Some("Working 15s · Esc to interrupt")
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
        let mut state = idle_session();
        state.update(running("s1"));
        state.update(idle("s1", stop.clone()));
        // The first note is the note of the stop reason.
        let first = notes(&state).first().cloned();
        let first = first.filter(|(kind, _)| *kind != NoteKind::Summary);
        assert_eq!(
            first,
            note.map(|(kind, text)| (kind, text.to_owned())),
            "{stop:?}"
        );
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

// Scenario: prompt-turn > Turn summary > Summary with no token use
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

// Scenario: prompt-turn > Turn summary > Summary with token use
#[test]
fn the_summary_has_the_token_use() {
    let base = Instant::now();
    let mut state = running_at(base);
    let usage = TokenUse {
        input: 12345,
        output: 950,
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

// Scenario: prompt-turn > Turn summary > Summary after an interrupt
#[test]
fn an_interrupted_turn_ends_with_the_note_and_the_summary() {
    let base = Instant::now();
    let mut state = running_at(base);

    state.update_at(idle("s1", Some(StopReason::Cancelled)), seconds(base, 8));

    assert_eq!(
        notes(&state),
        [
            (NoteKind::Information, "Interrupted".to_owned()),
            (NoteKind::Summary, "Done in 8s".to_owned())
        ]
    );
}

// Scenario: prompt-turn > Turn summary > No summary after an error
#[test]
fn an_error_turn_has_no_summary() {
    let mut state = idle_session();
    state.update(running("s1"));
    let error = StopReason::Error(Some(TurnError {
        code: -32603,
        message: "boom".into(),
    }));

    state.update(idle("s1", Some(error)));

    assert_eq!(
        notes(&state),
        [(NoteKind::Error, "Error -32603: boom".to_owned())]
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
    assert_eq!(row(&state, Instant::now()).as_deref(), Some("Interrupting"));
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
    assert_eq!(row(&state, Instant::now()).as_deref(), Some("Interrupting"));

    state.update(idle("s1", Some(StopReason::Cancelled)));

    assert_eq!(row(&state, Instant::now()), None);
    assert_eq!(
        notes(&state)[0],
        (NoteKind::Information, "Interrupted".to_owned())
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
        Some("Interrupting")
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
fn the_status_row_names_the_last_interrupt_key_or_none() {
    let base = Instant::now();
    for (keys, text) in [
        (vec!["ctrl+q", "ctrl+w"], "Working 0s · Ctrl+W to interrupt"),
        (vec![], "Working 0s"),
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
