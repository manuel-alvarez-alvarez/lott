//! State tests of the model of `design.md`: events in, state out.

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use lott_core::model::{
    Activity, BackgroundWork, ChildState, CompactionStatus, CompactionUpdate, ConfigOption,
    ConfigValue, ContentBlock, ContextUse, Cost, EntryStatus, Field, Item, ItemKey, Location,
    MessageKind, Notice, PendingRequest, Plan, PlanEntry, Priority, PromptId, ReportedState,
    RequestKind, Session, SessionEvent, SessionId, SessionMessageUpdate, SessionUpdate, Severity,
    StateReport, StopReason, SubagentUpdate, TerminalExit, TerminalUpdate, ToolCallUpdate,
    ToolContent, ToolKind, ToolStatus, TurnEnd, TurnError,
};
use lott_core::{AgentEvent, Event, State};

const CLOCK: Duration = Duration::from_secs(1_800_000_000);

fn clock() -> SystemTime {
    UNIX_EPOCH + CLOCK
}

fn opened(id: &str) -> SessionEvent {
    SessionEvent::Opened {
        id: id.into(),
        cwd: PathBuf::from("/work/app"),
        additional_directories: vec![PathBuf::from("/work/lib")],
    }
}

fn update(session: &str, update: SessionUpdate) -> SessionEvent {
    SessionEvent::Update {
        session: session.into(),
        time: Some(clock()),
        update,
    }
}

fn replayed(session: &str, update: SessionUpdate) -> SessionEvent {
    SessionEvent::Update {
        session: session.into(),
        time: None,
        update,
    }
}

/// The state after the session `s1` opens and the events arrive.
fn after(events: impl IntoIterator<Item = SessionEvent>) -> State {
    let mut state = State::default();
    for event in std::iter::once(opened("s1")).chain(events) {
        state.update(Event::Agent(AgentEvent::Session(event)));
    }
    state
}

fn session<'a>(state: &'a State, id: &str) -> &'a Session {
    state
        .sessions()
        .get(&id.into())
        .unwrap_or_else(|| panic!("the session {id} exists"))
}

fn text(text: &str) -> ContentBlock {
    ContentBlock::Text(text.into())
}

fn chunk(kind: MessageKind, id: Option<&str>, block: &str) -> SessionUpdate {
    SessionUpdate::MessageChunk {
        kind,
        id: id.map(Into::into),
        block: text(block),
    }
}

fn agent(id: Option<&str>, block: &str) -> SessionUpdate {
    chunk(MessageKind::Agent, id, block)
}

fn tool(id: &str, change: impl FnOnce(&mut ToolCallUpdate)) -> SessionUpdate {
    let mut update = ToolCallUpdate {
        id: id.into(),
        ..ToolCallUpdate::default()
    };
    change(&mut update);
    SessionUpdate::ToolCall(Box::new(update))
}

fn prompt(id: u64, block: &str) -> SessionUpdate {
    SessionUpdate::PromptSent {
        prompt: PromptId(id),
        content: vec![text(block)],
    }
}

fn state_report(state: ReportedState, stop_reason: Option<StopReason>) -> SessionUpdate {
    SessionUpdate::State(StateReport {
        state,
        stop_reason,
        background: None,
    })
}

fn announce(child: &str, change: impl FnOnce(&mut SubagentUpdate)) -> SessionUpdate {
    let mut update = SubagentUpdate {
        session: child.into(),
        ..SubagentUpdate::default()
    };
    change(&mut update);
    SessionUpdate::Subagent(Box::new(update))
}

/// Each item as `<kind>:<text>`, so that a test can compare a timeline with a list.
fn items(session: &Session) -> Vec<String> {
    session
        .timeline
        .items()
        .iter()
        .map(|item| match item {
            Item::Message(message) => {
                let kind = match message.kind {
                    MessageKind::User => "user",
                    MessageKind::Agent => "agent",
                    MessageKind::Thought => "thought",
                };
                format!("{kind}:{}", joined(&message.content))
            }
            Item::ToolCall(call) => format!("tool:{}", call.id.0),
            Item::Subagent(child) => format!("subagent:{}", child.0),
            Item::SessionMessage(message) => format!("session message:{}", message.id.0),
            Item::Compaction(compaction) => format!("compaction:{}", compaction.id.0),
            Item::Notice(notice) => format!("notice:{}", notice.title),
            Item::ShellCommand(command) => format!("shell:{}", command.command),
            Item::Note(note) => format!("note:{}", note.text),
        })
        .collect()
}

fn joined(blocks: &[ContentBlock]) -> String {
    blocks
        .iter()
        .map(|block| match block {
            ContentBlock::Text(text) => text.as_str(),
            _ => "[block]",
        })
        .collect()
}

fn tool_call<'a>(session: &'a Session, id: &str) -> &'a lott_core::model::ToolCall {
    match session.timeline.get(&ItemKey::ToolCall(id.into())) {
        Some(Item::ToolCall(call)) => call,
        other => panic!("the tool call {id} exists: {other:?}"),
    }
}

fn compaction(session: &Session, id: &str) -> lott_core::model::Compaction {
    match session.timeline.get(&ItemKey::Compaction(id.into())) {
        Some(Item::Compaction(compaction)) => compaction.clone(),
        other => panic!("the compaction {id} exists: {other:?}"),
    }
}

fn session_message(session: &Session, id: &str) -> lott_core::model::SessionMessage {
    match session.timeline.get(&ItemKey::SessionMessage(id.into())) {
        Some(Item::SessionMessage(message)) => message.clone(),
        other => panic!("the session message {id} exists: {other:?}"),
    }
}

fn running() -> SessionUpdate {
    state_report(ReportedState::Running, None)
}

fn idle(stop_reason: Option<StopReason>) -> SessionUpdate {
    state_report(ReportedState::Idle, stop_reason)
}

fn child_state(state: ReportedState, stop_reason: Option<StopReason>) -> Field<ChildState> {
    Field::Value(ChildState { state, stop_reason })
}

fn stop(stop_reason: Option<StopReason>) -> Option<TurnEnd> {
    Some(TurnEnd {
        stop_reason,
        usage: None,
    })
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

// --- Entities and updates ---

// Scenario: acp-v2 > Tool call updates of version 2 > First update makes the tool call
#[test]
fn an_update_for_an_unknown_key_makes_the_entity() {
    let state = after([update(
        "s1",
        tool("call_1", |u| u.title = Field::Value("Run tests".into())),
    )]);

    let s1 = session(&state, "s1");
    assert_eq!(items(s1), ["tool:call_1"]);
    let call = tool_call(s1, "call_1");
    assert_eq!(call.label(), "Run tests");
    assert_eq!(call.kind, ToolKind::Other);
    assert_eq!(call.status, ToolStatus::Pending);
}

// Scenario: transcript > Order of items > Late update of an earlier tool call
#[test]
fn an_update_for_a_known_key_changes_the_entity_in_place() {
    let state = after([
        update("s1", tool("t1", |_| {})),
        update("s1", agent(None, "Done")),
        update(
            "s1",
            tool("t1", |u| u.status = Field::Value(ToolStatus::Completed)),
        ),
    ]);

    let s1 = session(&state, "s1");
    assert_eq!(items(s1), ["tool:t1", "agent:Done"]);
    assert_eq!(tool_call(s1, "t1").status, ToolStatus::Completed);
}

// Scenario: tool-calls > Tool call entity > Title that arrives later
#[test]
fn a_value_replaces_the_field() {
    let state = after([
        update(
            "s1",
            tool("t1", |u| {
                u.title = Field::Value("Terminal".into());
                u.status = Field::Value(ToolStatus::Pending);
            }),
        ),
        update(
            "s1",
            tool("t1", |u| u.title = Field::Value("ls -la".into())),
        ),
    ]);

    let s1 = session(&state, "s1");
    assert_eq!(items(s1), ["tool:t1"]);
    assert_eq!(tool_call(s1, "t1").title.as_deref(), Some("ls -la"));
}

// Scenario: acp-v2 > Tool call updates of version 2 > Null clears a field
#[test]
fn a_clear_removes_the_value_of_the_field() {
    let state = after([
        update(
            "s1",
            tool("call_1", |u| {
                u.title = Field::Value("Run tests".into());
                u.name = Field::Value("bash".into());
            }),
        ),
        update("s1", tool("call_1", |u| u.title = Field::Clear)),
    ]);

    let call = tool_call(session(&state, "s1"), "call_1");
    assert_eq!(call.title, None);
    assert_eq!(call.label(), "bash");
}

fn location(path: &str) -> Location {
    Location {
        path: PathBuf::from(path),
        line: None,
    }
}

// Scenario: acp-v2 > Tool call updates of version 2 > Absent field keeps the value
// Scenario: tool-calls > Tool call entity > Update with one field
#[test]
fn an_absent_field_keeps_its_value() {
    let state = after([
        update(
            "s1",
            tool("call_1", |u| {
                u.title = Field::Value("ls -la".into());
                u.locations = Field::Value(vec![location("/a"), location("/b")]);
            }),
        ),
        update(
            "s1",
            tool("call_1", |u| u.status = Field::Value(ToolStatus::Completed)),
        ),
    ]);

    let call = tool_call(session(&state, "s1"), "call_1");
    assert_eq!(call.title.as_deref(), Some("ls -la"));
    assert_eq!(call.locations, [location("/a"), location("/b")]);
    assert_eq!(call.status, ToolStatus::Completed);
}

#[test]
fn a_cleared_kind_and_status_take_their_defaults() {
    let state = after([
        update(
            "s1",
            tool("t1", |u| {
                u.kind = Field::Value(ToolKind::Unknown("browse".into()));
                u.status = Field::Value(ToolStatus::InProgress);
            }),
        ),
        update(
            "s1",
            tool("t1", |u| {
                u.kind = Field::Clear;
                u.status = Field::Clear;
            }),
        ),
    ]);

    let call = tool_call(session(&state, "s1"), "t1");
    assert_eq!(call.kind, ToolKind::Other);
    assert_eq!(call.status, ToolStatus::Pending);
}

// Scenario: acp-v2 > Tool call status and kind of version 2 > Unknown kind
// Scenario: acp-v2 > Tool call status and kind of version 2 > Paused tool call
#[test]
fn an_unknown_kind_stays_as_text_and_paused_is_not_final() {
    let state = after([update(
        "s1",
        tool("t1", |u| {
            u.kind = Field::Value(ToolKind::Unknown("browse".into()));
            u.status = Field::Value(ToolStatus::Paused);
        }),
    )]);

    let call = tool_call(session(&state, "s1"), "t1");
    assert_eq!(call.kind, ToolKind::Unknown("browse".into()));
    assert_eq!(call.status, ToolStatus::Paused);
    assert!(!call.status.is_final());
}

fn content(block: &str) -> ToolContent {
    ToolContent::Content(text(block))
}

// Scenario: acp-v1 > Tool call field merge > Content list replaces the list
// Scenario: tool-calls > Order of content > New content list
#[test]
fn a_list_field_is_replaced_as_a_whole() {
    let state = after([
        update(
            "s1",
            tool("call_1", |u| {
                u.content = Field::Value(vec![content("A"), content("B")])
            }),
        ),
        update(
            "s1",
            tool("call_1", |u| u.content = Field::Value(vec![content("C")])),
        ),
    ]);

    assert_eq!(
        tool_call(session(&state, "s1"), "call_1").content,
        [content("C")]
    );
}

// Scenario: acp-v1 > Tool call field merge > Empty list empties the list
#[test]
fn an_empty_list_empties_the_list() {
    let state = after([
        update(
            "s1",
            tool("call_1", |u| {
                u.locations = Field::Value(vec![location("/a"), location("/b")])
            }),
        ),
        update(
            "s1",
            tool("call_1", |u| u.locations = Field::Value(Vec::new())),
        ),
    ]);

    assert_eq!(tool_call(session(&state, "s1"), "call_1").locations, []);
}

#[test]
fn a_cleared_list_is_empty() {
    let state = after([
        update(
            "s1",
            tool("call_1", |u| u.content = Field::Value(vec![content("A")])),
        ),
        update("s1", tool("call_1", |u| u.content = Field::Clear)),
    ]);

    assert_eq!(tool_call(session(&state, "s1"), "call_1").content, []);
}

// Scenario: acp-v2 > Tool call content chunk > Chunk appends an item
#[test]
fn a_chunk_appends_to_a_list() {
    let state = after([
        update(
            "s1",
            tool("call_1", |u| {
                u.content = Field::Value(vec![content("line 1")])
            }),
        ),
        update(
            "s1",
            SessionUpdate::ToolCallContentChunk {
                id: "call_1".into(),
                content: content("line 2"),
            },
        ),
    ]);

    assert_eq!(
        tool_call(session(&state, "s1"), "call_1").content,
        [content("line 1"), content("line 2")]
    );
}

// Scenario: acp-v2 > Tool call content chunk > Chunk for an unknown tool call
#[test]
fn a_chunk_for_an_unknown_tool_call_makes_it() {
    let state = after([update(
        "s1",
        SessionUpdate::ToolCallContentChunk {
            id: "call_5".into(),
            content: content("new"),
        },
    )]);

    let call = tool_call(session(&state, "s1"), "call_5");
    assert_eq!(call.label(), "Tool call");
    assert_eq!(call.content.len(), 1);
}

#[test]
fn an_update_for_an_unknown_session_changes_nothing() {
    let state = after([update("ghost", agent(None, "boo"))]);

    assert!(state.sessions().get(&"ghost".into()).is_none());
    assert_eq!(items(session(&state, "s1")), Vec::<String>::new());
}

// --- Messages ---

// Scenario: transcript > Chunks with a message ID > Two messages that interleave
#[test]
fn chunks_with_an_id_join_the_item_with_that_id() {
    let state = after([
        update("s1", agent(Some("m1"), "A1")),
        update("s1", agent(Some("m2"), "B1")),
        update("s1", agent(Some("m1"), "A2")),
    ]);

    assert_eq!(items(session(&state, "s1")), ["agent:A1A2", "agent:B1"]);
}

// Scenario: transcript > Chunks with a message ID > One ID for a thought and a message
#[test]
fn items_of_different_kinds_with_the_same_id_stay_different() {
    let state = after([
        update("s1", chunk(MessageKind::Thought, Some("m1"), "think")),
        update("s1", agent(Some("m1"), "say")),
    ]);

    assert_eq!(items(session(&state, "s1")), ["thought:think", "agent:say"]);
}

// Scenario: transcript > Chunks without a message ID > Chunks of one message
#[test]
fn chunks_without_an_id_join_the_last_item_of_the_same_kind() {
    let state = after([
        update("s1", agent(None, "Hel")),
        update("s1", agent(None, "lo")),
    ]);

    assert_eq!(items(session(&state, "s1")), ["agent:Hello"]);
}

// Scenario: transcript > Chunks without a message ID > Tool call between two chunks
#[test]
fn a_tool_call_splits_chunks_without_an_id() {
    let state = after([
        update("s1", agent(None, "A")),
        update("s1", tool("t1", |_| {})),
        update("s1", agent(None, "B")),
    ]);

    assert_eq!(
        items(session(&state, "s1")),
        ["agent:A", "tool:t1", "agent:B"]
    );
}

// Scenario: transcript > Chunks without a message ID > Chunk after an item with an ID
#[test]
fn a_chunk_without_an_id_does_not_join_an_item_with_an_id() {
    let state = after([
        update("s1", agent(Some("m1"), "A")),
        update("s1", agent(None, "B")),
    ]);

    assert_eq!(items(session(&state, "s1")), ["agent:A", "agent:B"]);
}

fn whole(kind: MessageKind, id: &str, content: Field<Vec<ContentBlock>>) -> SessionUpdate {
    SessionUpdate::Message {
        kind,
        id: id.into(),
        content,
    }
}

// Scenario: acp-v2 > Whole messages > Message replaces the streamed content
#[test]
fn a_whole_message_replaces_the_streamed_content_in_place() {
    let state = after([
        update("s1", agent(Some("m1"), "Helo")),
        update("s1", tool("t1", |_| {})),
        update(
            "s1",
            whole(MessageKind::Agent, "m1", Field::Value(vec![text("Hello")])),
        ),
    ]);

    assert_eq!(items(session(&state, "s1")), ["agent:Hello", "tool:t1"]);
}

// Scenario: acp-v2 > Whole messages > Null clears the content
#[test]
fn a_whole_message_with_a_clear_has_no_content() {
    let state = after([
        update("s1", agent(Some("m1"), "old")),
        update("s1", whole(MessageKind::Agent, "m1", Field::Clear)),
    ]);

    assert_eq!(items(session(&state, "s1")), ["agent:"]);
}

#[test]
fn a_whole_message_without_content_keeps_the_content() {
    let state = after([
        update("s1", agent(Some("m1"), "old")),
        update("s1", whole(MessageKind::Agent, "m1", Field::Keep)),
    ]);

    assert_eq!(items(session(&state, "s1")), ["agent:old"]);
}

// Scenario: acp-v2 > Whole messages > Same ID for two kinds
#[test]
fn whole_messages_of_two_kinds_with_one_id_are_two_items() {
    let state = after([
        update(
            "s1",
            whole(MessageKind::Thought, "x1", Field::Value(vec![text("t")])),
        ),
        update(
            "s1",
            whole(MessageKind::Agent, "x1", Field::Value(vec![text("a")])),
        ),
    ]);

    assert_eq!(items(session(&state, "s1")), ["thought:t", "agent:a"]);
}

// Scenario: transcript > Prompt of the user in the timeline > Agent that sends no echo
#[test]
fn the_prompt_goes_to_the_end_of_the_timeline_when_lott_sends_it() {
    let state = after([
        update("s1", prompt(1, "fix the test")),
        update("s1", agent(None, "ok")),
    ]);

    assert_eq!(
        items(session(&state, "s1")),
        ["user:fix the test", "agent:ok"]
    );
}

fn user(block: &str) -> SessionUpdate {
    chunk(MessageKind::User, None, block)
}

// Scenario: transcript > Echo of the prompt in v1 > Echo with the same text
#[test]
fn an_echo_with_the_same_text_makes_no_new_item() {
    let state = after([
        update("s1", prompt(1, "fix the test")),
        update("s1", user("fix the test")),
    ]);

    assert_eq!(items(session(&state, "s1")), ["user:fix the test"]);
}

// Scenario: transcript > Echo of the prompt in v1 > Echo in two chunks with other text
#[test]
fn an_echo_replaces_the_prompt_and_then_appends() {
    let state = after([
        update("s1", prompt(1, "fix it")),
        update("s1", user("fix it ")),
        update("s1", user("[1 file]")),
    ]);

    assert_eq!(items(session(&state, "s1")), ["user:fix it [1 file]"]);
}

// Scenario: transcript > User chunks at other times > Replay of a stored session
#[test]
fn user_chunks_of_a_replay_are_messages() {
    let state = after([
        replayed("s1", user("hello")),
        replayed("s1", agent(None, "hi")),
        replayed("s1", user("more")),
    ]);

    assert_eq!(
        items(session(&state, "s1")),
        ["user:hello", "agent:hi", "user:more"]
    );
}

// Scenario: transcript > User chunks at other times > User chunk after the answer started
#[test]
fn a_user_chunk_after_the_answer_started_is_a_new_message() {
    let state = after([
        update("s1", prompt(1, "a")),
        update("s1", agent(None, "b")),
        update("s1", user("c")),
    ]);

    assert_eq!(
        items(session(&state, "s1")),
        ["user:a", "agent:b", "user:c"]
    );
}

fn accepted() -> SessionUpdate {
    SessionUpdate::PromptAccepted {
        prompt: PromptId(1),
        message_id: "u1".into(),
    }
}

// Scenario: transcript > Prompt with a message ID > Response before the user message
#[test]
fn the_user_message_of_the_agent_changes_the_accepted_prompt() {
    let state = after([
        update("s1", prompt(1, "fix")),
        update("s1", accepted()),
        update(
            "s1",
            whole(
                MessageKind::User,
                "u1",
                Field::Value(vec![text("fix (2 files)")]),
            ),
        ),
    ]);

    assert_eq!(items(session(&state, "s1")), ["user:fix (2 files)"]);
}

// Scenario: transcript > Prompt with a message ID > User message before the response
#[test]
fn an_earlier_user_message_joins_the_prompt_at_its_place() {
    let state = after([
        update("s1", prompt(1, "fix")),
        update(
            "s1",
            whole(MessageKind::User, "u1", Field::Value(vec![text("fix")])),
        ),
        update("s1", accepted()),
    ]);

    let s1 = session(&state, "s1");
    assert_eq!(items(s1), ["user:fix"]);
    let key = ItemKey::Message(MessageKind::User, "u1".into());
    assert!(matches!(
        s1.timeline.get(&key),
        Some(Item::Message(message)) if message.prompt.is_some()
    ));
}

#[test]
fn a_joined_prompt_keeps_its_place_before_later_items() {
    let state = after([
        update("s1", prompt(1, "fix")),
        update("s1", agent(Some("a1"), "working")),
        update(
            "s1",
            whole(
                MessageKind::User,
                "u1",
                Field::Value(vec![text("fix (2 files)")]),
            ),
        ),
        update("s1", accepted()),
        update("s1", agent(Some("a1"), " more")),
    ]);

    assert_eq!(
        items(session(&state, "s1")),
        ["user:fix (2 files)", "agent:working more"]
    );
}

// --- Activity and turns ---

// Scenario: acp-v2 > Activity from state updates > State table
#[test]
fn the_activity_follows_the_reported_state() {
    for (reported, activity) in [
        (ReportedState::Running, Activity::Running),
        (ReportedState::Idle, Activity::Idle),
        (ReportedState::RequiresAction, Activity::RequiresAction),
        (ReportedState::Unknown, Activity::Unknown),
        (ReportedState::Other("_compacting".into()), Activity::Busy),
    ] {
        let state = after([update("s1", state_report(reported.clone(), None))]);

        assert_eq!(session(&state, "s1").activity(), activity, "{reported:?}");
    }
}

#[test]
fn a_live_session_is_idle_until_a_report() {
    assert_eq!(session(&after([]), "s1").activity(), Activity::Idle);
}

// Scenario: acp-v2 > Activity from state updates > Request for background work
#[test]
fn a_request_in_an_idle_session_requires_action_until_the_answer() {
    let waiting = after([update("s1", permission("r1"))]);
    assert_eq!(session(&waiting, "s1").activity(), Activity::RequiresAction);

    let answered = after([
        update("s1", permission("r1")),
        update("s1", SessionUpdate::RequestEnded("r1".into())),
    ]);
    assert_eq!(session(&answered, "s1").activity(), Activity::Idle);
}

// Scenario: acp-v1 > Activity of a session > Permission request during a turn
#[test]
fn a_request_during_a_turn_requires_action_until_the_answer() {
    let waiting = after([update("s1", running()), update("s1", permission("r1"))]);
    assert_eq!(session(&waiting, "s1").activity(), Activity::RequiresAction);

    let answered = after([
        update("s1", running()),
        update("s1", permission("r1")),
        update("s1", SessionUpdate::RequestEnded("r1".into())),
    ]);
    assert_eq!(session(&answered, "s1").activity(), Activity::Running);
}

#[test]
fn a_turn_starts_at_a_state_other_than_idle() {
    let state = after([update("s1", running())]);

    let s1 = session(&state, "s1");
    assert_eq!(s1.turn_started, Some(clock()));
    assert_eq!(s1.last_turn, None);
}

// Scenario: acp-v2 > Turn of version 2 > Turn with a stop reason
#[test]
fn a_turn_ends_at_idle_with_its_stop_reason() {
    let state = after([
        update("s1", running()),
        update("s1", idle(Some(StopReason::EndTurn))),
    ]);

    let s1 = session(&state, "s1");
    assert_eq!(s1.last_turn, stop(Some(StopReason::EndTurn)));
    assert_eq!(s1.turn_started, None);
}

// Scenario: acp-v2 > Turn of version 2 > Turn that fails
#[test]
fn a_failed_turn_keeps_its_error() {
    let error = StopReason::Error(Some(TurnError {
        code: -32603,
        message: "model overloaded".into(),
    }));
    let state = after([
        update("s1", running()),
        update("s1", idle(Some(error.clone()))),
    ]);

    assert_eq!(session(&state, "s1").last_turn, stop(Some(error)));
}

// Scenario: acp-v2 > Turn of version 2 > Idle without a stop reason
#[test]
fn a_turn_can_end_without_a_stop_reason() {
    let state = after([update("s1", running()), update("s1", idle(None))]);

    assert_eq!(session(&state, "s1").last_turn, stop(None));
}

// Scenario: acp-v2 > Unknown data of version 2 > Unknown stop reason
#[test]
fn an_unknown_stop_reason_stays_as_text() {
    let budget = StopReason::Other("_budget".into());
    let state = after([
        update("s1", running()),
        update("s1", idle(Some(budget.clone()))),
    ]);

    assert_eq!(session(&state, "s1").last_turn, stop(Some(budget)));
}

// Scenario: acp-v2 > Repeated idle state > Two idle updates
#[test]
fn a_second_idle_state_ends_no_turn_and_applies_only_its_background() {
    let state = after([
        update("s1", running()),
        update("s1", idle(Some(StopReason::EndTurn))),
        update(
            "s1",
            SessionUpdate::State(StateReport {
                state: ReportedState::Idle,
                stop_reason: Some(StopReason::Refusal),
                background: Some(Vec::new()),
            }),
        ),
    ]);

    let s1 = session(&state, "s1");
    assert_eq!(s1.last_turn, stop(Some(StopReason::EndTurn)));
    assert_eq!(s1.background, Some(Vec::new()));
}

fn background(work: Option<Vec<BackgroundWork>>) -> SessionUpdate {
    SessionUpdate::State(StateReport {
        state: ReportedState::Idle,
        stop_reason: None,
        background: work,
    })
}

// Scenario: acp-v2 > Background work > Three states of the list
#[test]
fn each_state_report_replaces_the_background_work() {
    let terminal = vec![BackgroundWork::Terminal("t1".into())];
    for (work, expected) in [
        (None, None),
        (Some(Vec::new()), Some(Vec::new())),
        (Some(terminal.clone()), Some(terminal.clone())),
    ] {
        let state = after([
            update(
                "s1",
                background(Some(vec![BackgroundWork::Other("x".into())])),
            ),
            update("s1", background(work)),
        ]);

        assert_eq!(session(&state, "s1").background, expected);
    }
}

// Scenario: acp-v2 > Background work > Item of an unknown type
#[test]
fn background_work_of_an_unknown_type_stays() {
    let job = vec![BackgroundWork::Other("_job".into())];
    let state = after([update("s1", background(Some(job.clone())))]);

    assert_eq!(session(&state, "s1").background, Some(job));
}

// --- Session fields ---

#[test]
fn each_update_sets_the_time_of_the_last_activity() {
    let state = after([update("s1", agent(None, "done"))]);
    assert_eq!(session(&state, "s1").last_activity, Some(clock()));

    let replay = after([replayed("s1", agent(None, "old"))]);
    assert_eq!(session(&replay, "s1").last_activity, None);

    let earlier = clock() - Duration::from_secs(3 * 3600);
    let state = after([update(
        "s1",
        SessionUpdate::Info {
            title: Field::Keep,
            updated_at: Field::Value(earlier),
        },
    )]);
    assert_eq!(session(&state, "s1").last_activity, Some(earlier));
}

// Scenario: acp-v1 > Session information update > Three states of the title
#[test]
fn the_title_keeps_clears_or_replaces() {
    let info = |title| SessionUpdate::Info {
        title,
        updated_at: Field::Keep,
    };
    let title_after = |change| {
        let state = after([
            update("s1", info(Field::Value("Port race".into()))),
            update("s1", info(change)),
        ]);
        session(&state, "s1").title.clone()
    };

    assert_eq!(title_after(Field::Keep).as_deref(), Some("Port race"));
    assert_eq!(title_after(Field::Clear), None);
    assert_eq!(
        title_after(Field::Value("Fix the port race".into())).as_deref(),
        Some("Fix the port race")
    );
}

fn usd(amount: f64) -> Cost {
    Cost {
        amount,
        currency: "USD".into(),
    }
}

fn usage(context: Field<ContextUse>, cost: Field<Cost>) -> SessionUpdate {
    SessionUpdate::Usage { context, cost }
}

// Scenario: acp-v2 > Cost of version 2 > Three states of the cost
#[test]
fn the_cost_keeps_clears_or_replaces() {
    let cost_after = |cost| {
        let state = after([
            update("s1", usage(Field::Keep, Field::Value(usd(0.42)))),
            update("s1", usage(Field::Keep, cost)),
        ]);
        session(&state, "s1").cost.clone()
    };

    assert_eq!(cost_after(Field::Keep), Some(usd(0.42)));
    assert_eq!(cost_after(Field::Clear), None);
    assert_eq!(cost_after(Field::Value(usd(0.5))), Some(usd(0.5)));
}

// Scenario: acp-v1 > Usage update > Update without a cost
#[test]
fn a_usage_update_without_a_cost_sets_only_the_context_use() {
    let used = ContextUse {
        used: 5000,
        size: 200_000,
    };
    let state = after([
        update("s1", usage(Field::Keep, Field::Value(usd(0.42)))),
        update("s1", usage(Field::Value(used), Field::Keep)),
    ]);

    let s1 = session(&state, "s1");
    assert_eq!(s1.context, Some(used));
    assert_eq!(s1.cost, Some(usd(0.42)));
}

#[test]
fn the_context_use_keeps_clears_or_replaces() {
    let first = ContextUse { used: 1, size: 2 };
    let context_after = |context| {
        let state = after([
            update("s1", usage(Field::Value(first), Field::Keep)),
            update("s1", usage(context, Field::Keep)),
        ]);
        session(&state, "s1").context
    };

    assert_eq!(context_after(Field::Keep), Some(first));
    assert_eq!(context_after(Field::Clear), None);
    let next = ContextUse { used: 3, size: 4 };
    assert_eq!(context_after(Field::Value(next)), Some(next));
}

#[test]
fn a_list_of_config_options_replaces_the_whole_list() {
    let option = |id: &str| ConfigOption {
        id: id.into(),
        name: id.into(),
        description: None,
        category: None,
        value: ConfigValue::Boolean(true),
    };
    let state = after([
        update(
            "s1",
            SessionUpdate::ConfigOptions(vec![option("model"), option("effort")]),
        ),
        update("s1", SessionUpdate::ConfigOptions(vec![option("model")])),
    ]);

    assert_eq!(session(&state, "s1").config_options, [option("model")]);
}

// Scenario: acp-v1 > Prompt suggestions update > New list replaces the old list
#[test]
fn an_empty_list_of_suggestions_leaves_none() {
    let state = after([
        update(
            "s1",
            SessionUpdate::Suggestions(vec![vec![text("Run the tests")]]),
        ),
        update("s1", SessionUpdate::Suggestions(Vec::new())),
    ]);

    assert!(session(&state, "s1").suggestions.is_empty());
}

// --- Plans ---

fn entry(name: &str, priority: Priority, status: EntryStatus) -> PlanEntry {
    PlanEntry {
        content: name.into(),
        priority,
        status,
    }
}

fn entries(names: &[&str]) -> Plan {
    Plan::Items(
        names
            .iter()
            .map(|name| entry(name, Priority::Medium, EntryStatus::Pending))
            .collect(),
    )
}

fn plan(id: &str, plan: Plan) -> SessionUpdate {
    SessionUpdate::Plan {
        id: id.into(),
        plan,
    }
}

fn plan_ids(session: &Session) -> Vec<&str> {
    session.plans.iter().map(|(id, _)| id.0.as_str()).collect()
}

// Scenario: plans > Plans of a session > Legacy plan and a plan with an ID
#[test]
fn plans_with_different_ids_are_different_plans() {
    let state = after([
        update("s1", plan("default", entries(&["a", "b"]))),
        update("s1", plan("p2", entries(&["c"]))),
    ]);

    assert_eq!(plan_ids(session(&state, "s1")), ["default", "p2"]);
}

// Scenario: plans > Plans of a session > Legacy plan two times
// Scenario: acp-v1 > Plan without an ID > Plan replaces the plan
#[test]
fn a_plan_update_replaces_the_plan_with_its_id() {
    let state = after([
        update("s1", plan("default", entries(&["a", "b", "c"]))),
        update("s1", plan("default", entries(&["b", "d"]))),
    ]);

    let s1 = session(&state, "s1");
    assert_eq!(plan_ids(s1), ["default"]);
    assert_eq!(s1.plan(&"default".into()), Some(&entries(&["b", "d"])));
}

// Scenario: acp-v1 > Plan without an ID > Plan next to a named plan
#[test]
fn a_plan_update_does_not_change_a_plan_with_a_different_id() {
    let state = after([
        update("s1", plan("p1", entries(&["x"]))),
        update("s1", plan("default", entries(&["a"]))),
    ]);

    let s1 = session(&state, "s1");
    assert_eq!(plan_ids(s1), ["p1", "default"]);
    assert_eq!(s1.plan(&"p1".into()), Some(&entries(&["x"])));
}

// Scenario: acp-v1 > Plans with an ID > Markdown plan replaces an items plan
#[test]
fn a_plan_update_can_change_the_kind() {
    let markdown = Plan::Markdown {
        content: "# Steps".into(),
        path: None,
    };
    let state = after([
        update("s1", plan("p1", entries(&["a"]))),
        update("s1", plan("p1", markdown.clone())),
    ]);

    assert_eq!(session(&state, "s1").plan(&"p1".into()), Some(&markdown));
}

// Scenario: acp-v2 > Plans of version 2 > Plan of an unknown type
#[test]
fn a_plan_of_an_unknown_kind_keeps_the_kind_name() {
    let graph = Plan::Unknown {
        type_name: "_graph".into(),
    };
    let state = after([update("s1", plan("p1", graph.clone()))]);

    assert_eq!(session(&state, "s1").plan(&"p1".into()), Some(&graph));
}

// Scenario: acp-v2 > Plans of version 2 > Cancelled entry
// Scenario: acp-v2 > Plans of version 2 > Entry with an unknown priority
#[test]
fn plan_entries_keep_a_cancelled_status_and_an_unknown_priority() {
    let items = Plan::Items(vec![
        entry("a", Priority::High, EntryStatus::Cancelled),
        entry(
            "b",
            Priority::Unknown("urgent".into()),
            EntryStatus::Pending,
        ),
    ]);
    let state = after([update("s1", plan("p1", items.clone()))]);

    assert_eq!(session(&state, "s1").plan(&"p1".into()), Some(&items));
}

#[test]
fn a_plan_removal_removes_the_plan() {
    let state = after([
        update("s1", plan("p1", entries(&["a"]))),
        update("s1", plan("p2", entries(&["b"]))),
        update("s1", SessionUpdate::PlanRemoved { id: "p1".into() }),
    ]);

    assert_eq!(plan_ids(session(&state, "s1")), ["p2"]);
}

// Scenario: acp-v1 > Plans with an ID > Removal of an unknown plan
#[test]
fn a_removal_of_an_unknown_plan_changes_nothing() {
    let state = after([
        update("s1", plan("p1", entries(&["a"]))),
        update("s1", SessionUpdate::PlanRemoved { id: "p9".into() }),
    ]);

    let s1 = session(&state, "s1");
    assert_eq!(plan_ids(s1), ["p1"]);
    assert_eq!(s1.plan(&"p1".into()), Some(&entries(&["a"])));
}

// Scenario: plans > A plan is not a timeline item > Plan update during a turn
#[test]
fn a_plan_is_not_a_timeline_item() {
    let state = after([
        update("s1", agent(None, "a")),
        update("s1", tool("t1", |_| {})),
        update("s1", agent(None, "b")),
        update("s1", plan("default", entries(&["a", "b", "c", "d"]))),
    ]);

    assert_eq!(items(session(&state, "s1")).len(), 3);
}

// --- Display terminals ---

fn terminal(id: &str, change: impl FnOnce(&mut TerminalUpdate)) -> SessionUpdate {
    let mut update = TerminalUpdate {
        id: id.into(),
        ..TerminalUpdate::default()
    };
    change(&mut update);
    SessionUpdate::Terminal(update)
}

// Scenario: acp-v2 > Terminal updates > First update with a command
#[test]
fn a_terminal_update_for_an_unknown_id_makes_the_terminal() {
    let state = after([update(
        "s1",
        terminal("t2", |u| {
            u.command = Field::Value("npm test".into());
            u.cwd = Field::Value(PathBuf::from("/work"));
        }),
    )]);

    let t2 = &session(&state, "s1").terminals[&"t2".into()];
    assert_eq!(t2.command.as_deref(), Some("npm test"));
    assert_eq!(t2.cwd.as_deref(), Some(Path::new("/work")));
    assert_eq!(t2.exit, None);
}

// Scenario: acp-v2 > Terminal updates > Snapshot replaces the output
#[test]
fn a_snapshot_replaces_the_output() {
    let state = after([
        update(
            "s1",
            terminal("t1", |u| u.output = Field::Value(b"old".to_vec())),
        ),
        update(
            "s1",
            terminal("t1", |u| u.output = Field::Value(b"new".to_vec())),
        ),
    ]);

    assert_eq!(
        session(&state, "s1").terminals[&"t1".into()].output_text(),
        "new"
    );
}

// Scenario: acp-v2 > Terminal updates > Exit with a negative code
#[test]
fn an_exit_ends_the_terminal() {
    let state = after([update(
        "s1",
        terminal("t1", |u| {
            u.exit = Field::Value(TerminalExit {
                code: Some(-1),
                signal: None,
            })
        }),
    )]);

    let exit = session(&state, "s1").terminals[&"t1".into()].exit.clone();
    assert_eq!(
        exit,
        Some(TerminalExit {
            code: Some(-1),
            signal: None
        })
    );
}

fn output(id: &str, data: &[u8]) -> SessionUpdate {
    SessionUpdate::TerminalOutput {
        id: id.into(),
        data: data.to_vec(),
    }
}

// Scenario: acp-v2 > Terminal output chunks > Character in two chunks
#[test]
fn terminal_output_appends_bytes_that_can_split_a_character() {
    let state = after([
        update("s1", output("t1", &[0xC3])),
        update("s1", output("t1", &[0xA9])),
    ]);

    assert_eq!(
        session(&state, "s1").terminals[&"t1".into()].output_text(),
        "é"
    );
}

// Scenario: acp-v2 > Terminal output chunks > Chunk for an unknown terminal
#[test]
fn terminal_output_for_an_unknown_id_makes_the_terminal() {
    let state = after([update("s1", output("t3", b"hi"))]);

    assert_eq!(
        session(&state, "s1").terminals[&"t3".into()].output_text(),
        "hi"
    );
}

// --- Child sessions ---

// Scenario: subagents > Announcement of a child session > First announcement
#[test]
fn the_first_announcement_makes_the_child_and_its_item() {
    let state = after([
        update("s1", agent(None, "start")),
        update(
            "s1",
            announce("c1", |u| u.title = Field::Value("Explore".into())),
        ),
    ]);

    assert_eq!(items(session(&state, "s1")), ["agent:start", "subagent:c1"]);
    let c1 = session(&state, "c1");
    assert_eq!(c1.parent, Some(SessionId::from("s1")));
    assert_eq!(c1.title.as_deref(), Some("Explore"));
    let children: Vec<_> = state
        .sessions()
        .children(&"s1".into())
        .map(|c| &c.id)
        .collect();
    assert_eq!(children, [&SessionId::from("c1")]);
    let live: Vec<_> = state.sessions().live().map(|s| &s.id).collect();
    assert_eq!(live, [&SessionId::from("s1")]);
}

// Scenario: subagents > Announcement of a child session > Child of a child
#[test]
fn a_child_can_announce_its_own_child() {
    let state = after([
        update("s1", announce("c1", |_| {})),
        update("c1", announce("c2", |_| {})),
    ]);

    assert_eq!(session(&state, "c2").parent, Some(SessionId::from("c1")));
    assert_eq!(items(session(&state, "c1")), ["subagent:c2"]);
}

// Scenario: subagents > Subagent item > Later update does not move the item
#[test]
fn a_later_announcement_does_not_move_the_item() {
    let state = after([
        update(
            "s1",
            announce("c1", |u| u.title = Field::Value("Explore".into())),
        ),
        update("s1", agent(None, "later")),
        update(
            "s1",
            announce("c1", |u| u.state = child_state(ReportedState::Idle, None)),
        ),
    ]);

    assert_eq!(items(session(&state, "s1")), ["subagent:c1", "agent:later"]);
    assert_eq!(session(&state, "c1").activity(), Activity::Idle);
}

// Scenario: subagents > Fields of an announcement > Field that the update does not give
#[test]
fn an_announcement_keeps_each_field_that_it_does_not_give() {
    let state = after([
        update(
            "s1",
            announce("c1", |u| u.title = Field::Value("Explore".into())),
        ),
        update(
            "s1",
            announce("c1", |u| {
                u.description = Field::Value("Reads the parser".into())
            }),
        ),
    ]);

    let c1 = session(&state, "c1");
    assert_eq!(c1.title.as_deref(), Some("Explore"));
    assert_eq!(c1.description.as_deref(), Some("Reads the parser"));
}

// Scenario: subagents > Fields of an announcement > Field with null
#[test]
fn an_announcement_clears_a_field() {
    let state = after([
        update(
            "s1",
            announce("c1", |u| u.title = Field::Value("Explore".into())),
        ),
        update("s1", announce("c1", |u| u.title = Field::Clear)),
    ]);

    assert_eq!(session(&state, "c1").title, None);
}

// Scenario: subagents > Fields of an announcement > Cancel permission goes away
#[test]
fn the_cancel_permission_goes_away_when_it_is_cleared() {
    let state = after([
        update("s1", announce("c1", |u| u.can_cancel = Field::Value(true))),
        update("s1", announce("c1", |u| u.can_cancel = Field::Clear)),
    ]);

    assert!(!session(&state, "c1").can_cancel);
}

// Scenario: acp-v1 > Activity of a child session > Child state table
#[test]
fn the_state_of_an_announcement_gives_the_activity_of_the_child() {
    for (reported, activity) in [
        (ReportedState::Running, Activity::Running),
        (ReportedState::Idle, Activity::Idle),
        (ReportedState::RequiresAction, Activity::RequiresAction),
        (ReportedState::Unknown, Activity::Unknown),
        (ReportedState::Other("_paused".into()), Activity::Busy),
    ] {
        let state = after([update(
            "s1",
            announce("c1", |u| u.state = child_state(reported.clone(), None)),
        )]);

        assert_eq!(session(&state, "c1").activity(), activity, "{reported:?}");
    }
}

#[test]
fn a_child_without_a_state_or_with_a_cleared_state_is_unknown() {
    let state = after([update("s1", announce("c1", |_| {}))]);
    assert_eq!(session(&state, "c1").activity(), Activity::Unknown);

    let state = after([
        update(
            "s1",
            announce("c1", |u| {
                u.state = child_state(ReportedState::Running, None)
            }),
        ),
        update("s1", announce("c1", |u| u.state = Field::Clear)),
    ]);
    assert_eq!(session(&state, "c1").activity(), Activity::Unknown);
}

// Scenario: acp-v1 > Activity of a child session > Cancelled child
#[test]
fn an_idle_child_keeps_its_stop_reason() {
    let state = after([
        update(
            "s1",
            announce("c1", |u| {
                u.state = child_state(ReportedState::Running, None)
            }),
        ),
        update(
            "s1",
            announce("c1", |u| {
                u.state = child_state(ReportedState::Idle, Some(StopReason::Cancelled))
            }),
        ),
    ]);

    let c1 = session(&state, "c1");
    assert_eq!(c1.activity(), Activity::Idle);
    assert_eq!(c1.last_turn, stop(Some(StopReason::Cancelled)));
}

// Scenario: acp-v2 > State of a child session of version 2 > Child reports its own state
#[test]
fn the_last_state_report_of_a_child_gives_its_activity() {
    let state = after([
        update(
            "s1",
            announce("c1", |u| {
                u.state = child_state(ReportedState::Running, None)
            }),
        ),
        update("c1", idle(Some(StopReason::EndTurn))),
    ]);

    let c1 = session(&state, "c1");
    assert_eq!(c1.activity(), Activity::Idle);
    assert_eq!(c1.last_turn, stop(Some(StopReason::EndTurn)));
}

// Scenario: subagents > Timeline of a child session > Update of a child
#[test]
fn an_update_of_a_child_goes_only_to_the_child() {
    let state = after([
        update("s1", announce("c1", |_| {})),
        update(
            "c1",
            tool("t1", |u| u.title = Field::Value("Read parser.rs".into())),
        ),
    ]);

    assert_eq!(items(session(&state, "c1")), ["tool:t1"]);
    assert_eq!(items(session(&state, "s1")), ["subagent:c1"]);
}

// Scenario: subagents > Timeline of a child session > Same tool call ID in two sessions
#[test]
fn ids_of_a_child_are_separate_from_the_ids_of_its_parent() {
    let state = after([
        update("s1", announce("c1", |_| {})),
        update("s1", tool("call_1", |_| {})),
        update("c1", tool("call_1", |_| {})),
        update(
            "c1",
            tool("call_1", |u| u.status = Field::Value(ToolStatus::Completed)),
        ),
    ]);

    assert_eq!(
        tool_call(session(&state, "c1"), "call_1").status,
        ToolStatus::Completed
    );
    assert_eq!(
        tool_call(session(&state, "s1"), "call_1").status,
        ToolStatus::Pending
    );
}

// Scenario: subagents > Child session with an unknown state > Agent loses sight of a child
#[test]
fn an_unknown_state_does_not_change_the_tool_calls_of_the_child() {
    let state = after([
        update("s1", announce("c1", |_| {})),
        update(
            "c1",
            tool("t1", |u| u.status = Field::Value(ToolStatus::InProgress)),
        ),
        update(
            "s1",
            announce("c1", |u| {
                u.state = child_state(ReportedState::Unknown, None)
            }),
        ),
    ]);

    let c1 = session(&state, "c1");
    assert_eq!(c1.activity(), Activity::Unknown);
    assert_eq!(tool_call(c1, "t1").status, ToolStatus::InProgress);
}

// Scenario: subagents > Directories of a child session > Child takes the directory of the parent
#[test]
fn a_child_without_a_directory_takes_the_directory_of_its_parent() {
    let state = after([update("s1", announce("c1", |_| {}))]);

    assert_eq!(
        state.sessions().working_directory(&"c1".into()),
        Some(Path::new("/work/app"))
    );
}

// Scenario: subagents > Directories of a child session > Child with its own directory
#[test]
fn a_child_with_its_own_directory_keeps_the_additional_directories_of_its_parent() {
    let state = after([update(
        "s1",
        announce("c1", |u| u.cwd = Field::Value(PathBuf::from("/work/lib"))),
    )]);
    let sessions = state.sessions();

    assert_eq!(
        sessions.working_directory(&"c1".into()),
        Some(Path::new("/work/lib"))
    );
    assert_eq!(
        sessions.additional_directories(&"c1".into()),
        sessions.additional_directories(&"s1".into())
    );
    assert_eq!(
        sessions.additional_directories(&"c1".into()),
        [PathBuf::from("/work/lib")]
    );
}

// --- Other items ---

fn message_chunk(id: &str, block: &str) -> SessionUpdate {
    SessionUpdate::SessionMessageChunk {
        id: id.into(),
        block: text(block),
    }
}

fn message(id: &str, change: impl FnOnce(&mut SessionMessageUpdate)) -> SessionUpdate {
    let mut update = SessionMessageUpdate {
        id: id.into(),
        ..SessionMessageUpdate::default()
    };
    change(&mut update);
    SessionUpdate::SessionMessage(Box::new(update))
}

// Scenario: subagents > Session messages > Message to a child
#[test]
fn a_session_message_is_not_a_user_message() {
    let state = after([
        update("s1", announce("c1", |_| {})),
        update(
            "c1",
            message("m1", |u| {
                u.sender = Field::Value("s1".into());
                u.content = Field::Value(vec![text("Find the parser")]);
            }),
        ),
    ]);

    let c1 = session(&state, "c1");
    assert_eq!(items(c1), ["session message:m1"]);
    let sm = session_message(c1, "m1");
    assert_eq!(joined(&sm.content), "Find the parser");
    assert_eq!(sm.sender, Some(SessionId::from("s1")));
}

// Scenario: subagents > Session messages > Chunks and a replacement
#[test]
fn a_session_message_replaces_the_chunks() {
    let chunks = [
        update("s1", message_chunk("m1", "Find ")),
        update("s1", message_chunk("m1", "it")),
    ];
    let state = after(chunks.clone());
    assert_eq!(
        joined(&session_message(session(&state, "s1"), "m1").content),
        "Find it"
    );

    let state = after(chunks.into_iter().chain([update(
        "s1",
        message("m1", |u| u.content = Field::Value(vec![text("Stop")])),
    )]));
    let s1 = session(&state, "s1");
    assert_eq!(items(s1), ["session message:m1"]);
    assert_eq!(joined(&session_message(s1, "m1").content), "Stop");
}

// Scenario: subagents > Session messages > Chunk before the message
#[test]
fn a_session_message_chunk_for_an_unknown_id_makes_the_item() {
    let state = after([update("s1", message_chunk("m2", "hi"))]);

    let s1 = session(&state, "s1");
    assert_eq!(items(s1), ["session message:m2"]);
    assert_eq!(joined(&session_message(s1, "m2").content), "hi");
}

// Scenario: acp-v1 > Session messages > Chunk and then the message
#[test]
fn a_session_message_without_content_keeps_the_chunks() {
    let state = after([
        update("s1", message_chunk("sm1", "Run the tests")),
        update(
            "s1",
            message("sm1", |u| u.recipient = Field::Value("c1".into())),
        ),
    ]);

    let s1 = session(&state, "s1");
    assert_eq!(items(s1), ["session message:sm1"]);
    let sm = session_message(s1, "sm1");
    assert_eq!(joined(&sm.content), "Run the tests");
    assert_eq!(sm.recipient, Some(SessionId::from("c1")));
}

#[test]
fn a_session_message_with_a_cleared_content_is_empty() {
    let state = after([
        update("s1", message_chunk("m1", "x")),
        update("s1", message("m1", |u| u.content = Field::Clear)),
    ]);

    assert!(
        session_message(session(&state, "s1"), "m1")
            .content
            .is_empty()
    );
}

fn summary_chunk(block: &str) -> SessionUpdate {
    SessionUpdate::CompactionSummaryChunk {
        id: "c1".into(),
        block: text(block),
    }
}

fn compaction_update(change: impl FnOnce(&mut CompactionUpdate)) -> SessionUpdate {
    let mut update = CompactionUpdate {
        id: "c1".into(),
        ..CompactionUpdate::default()
    };
    change(&mut update);
    SessionUpdate::Compaction(update)
}

// Scenario: acp-v1 > Compaction updates > Chunk before the update
#[test]
fn a_summary_chunk_makes_the_compaction() {
    let state = after([update("s1", summary_chunk("Summary"))]);

    let c1 = compaction(session(&state, "s1"), "c1");
    assert_eq!(c1.status, CompactionStatus::InProgress);
    assert_eq!(joined(&c1.summary), "Summary");
}

// Scenario: acp-v1 > Compaction updates > Summary replaces the chunks
// Scenario: transcript > Compaction items > Summary in chunks and then replaced
#[test]
fn a_summary_replaces_the_chunks() {
    let state = after([
        update("s1", summary_chunk("one")),
        update("s1", summary_chunk("two")),
        update(
            "s1",
            compaction_update(|u| {
                u.status = Field::Value(CompactionStatus::Completed);
                u.summary = Field::Value(vec![text("final")]);
            }),
        ),
    ]);

    let c1 = compaction(session(&state, "s1"), "c1");
    assert_eq!(c1.status, CompactionStatus::Completed);
    assert_eq!(joined(&c1.summary), "final");
}

#[test]
fn a_cleared_compaction_status_is_in_progress() {
    let state = after([
        update(
            "s1",
            compaction_update(|u| {
                u.status = Field::Value(CompactionStatus::Failed);
                u.error = Field::Value("too large".into());
            }),
        ),
        update(
            "s1",
            compaction_update(|u| {
                u.status = Field::Clear;
                u.error = Field::Clear;
            }),
        ),
    ]);

    let c1 = compaction(session(&state, "s1"), "c1");
    assert_eq!(c1.status, CompactionStatus::InProgress);
    assert_eq!(c1.error, None);
}

// Scenario: transcript > Compaction items > Earlier items stay
#[test]
fn a_compaction_keeps_the_earlier_items() {
    let earlier: Vec<_> = (0..10)
        .map(|n| update("s1", tool(&format!("t{n}"), |_| {})))
        .collect();
    let state = after(earlier.into_iter().chain([update(
        "s1",
        compaction_update(|u| u.status = Field::Value(CompactionStatus::Completed)),
    )]));

    let timeline = items(session(&state, "s1"));
    assert_eq!(timeline.len(), 11);
    assert_eq!(
        timeline[..10],
        (0..10).map(|n| format!("tool:t{n}")).collect::<Vec<_>>()
    );
    assert_eq!(timeline[10], "compaction:c1");
}

// Scenario: transcript > Notices from the agent > Error notice during a turn
#[test]
fn a_notice_is_an_item_and_does_not_change_the_activity() {
    let state = after([
        update("s1", running()),
        update(
            "s1",
            SessionUpdate::Notice(Notice {
                severity: Severity::Error,
                title: "Rate limit near".into(),
                description: None,
            }),
        ),
    ]);

    let s1 = session(&state, "s1");
    assert_eq!(items(s1), ["notice:Rate limit near"]);
    assert_eq!(s1.activity(), Activity::Running);
}
