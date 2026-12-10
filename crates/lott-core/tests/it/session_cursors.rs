//! The `session-cursors` capability on the public state of `lott-core`:
//! the stored cursors, the patch of their capabilities, the fork at a cursor
//! from the viewer and the timeline of that fork.

use std::path::PathBuf;
use std::time::SystemTime;

use lott_core::model::{
    AnchorEntity, AnchorPosition, ContentBlock, Cursor, CursorAnchor, CursorUpdate, Field, Item,
    MessageKind, Session, SessionEvent, SessionUpdate,
};
use lott_core::{Abilities, AgentEvent, Event, Key, ModelCommand, Settings, State};

fn key(name: &str) -> Event {
    Event::Key(Key::parse(name).expect("a valid key name"))
}

fn press(state: &mut State, names: &[&str]) {
    for name in names {
        state.update(key(name));
    }
}

fn update_of(session: &str, update: SessionUpdate) -> Event {
    Event::Agent(AgentEvent::Session(SessionEvent::Update {
        session: session.into(),
        time: Some(SystemTime::UNIX_EPOCH),
        update,
    }))
}

/// A state with the live session `s1` of an agent that can fork.
fn state_with(fork: bool) -> State {
    state_in(fork, lott_core::settings::Detail::Compact)
}

/// A state with the live session `s1` and `detail`.
fn state_in(fork: bool, detail: lott_core::settings::Detail) -> State {
    let mut settings = Settings::default();
    settings.transcript.detail = detail;
    settings.ui.animations = false;
    let mut state = State::new(settings, Vec::new());
    state.update(Event::Resize {
        columns: 80,
        rows: 24,
    });
    state.update(Event::Agent(AgentEvent::Abilities {
        abilities: Abilities {
            fork_session: fork,
            ..Abilities::default()
        },
        auth_methods: Vec::new(),
    }));
    state.update(Event::Agent(AgentEvent::Connected {
        name: "Fake Agent".into(),
    }));
    state.update(Event::Agent(AgentEvent::Session(SessionEvent::Opened {
        id: "s1".into(),
        cwd: PathBuf::from("/work/app"),
        additional_directories: Vec::new(),
    })));
    state.take_commands();
    state
}

fn session() -> State {
    state_with(true)
}

fn agent_message(state: &mut State, id: &str, text: &str) {
    state.update(update_of(
        "s1",
        SessionUpdate::MessageChunk {
            kind: MessageKind::Agent,
            id: Some(id.into()),
            block: ContentBlock::Text(text.to_owned()),
        },
    ));
}

fn after(id: &str) -> CursorAnchor {
    CursorAnchor {
        entity: AnchorEntity::AgentMessage(id.into()),
        position: AnchorPosition::After,
    }
}

fn before(id: &str) -> CursorAnchor {
    CursorAnchor {
        entity: AnchorEntity::AgentMessage(id.into()),
        position: AnchorPosition::Before,
    }
}

fn cursor_update(state: &mut State, id: &str, anchor: Option<CursorAnchor>, forkable: Field<bool>) {
    state.update(update_of(
        "s1",
        SessionUpdate::Cursor(CursorUpdate {
            id: id.into(),
            anchor,
            forkable,
        }),
    ));
}

fn cursors(state: &State) -> Vec<Cursor> {
    state
        .sessions()
        .get(&"s1".into())
        .expect("the session s1")
        .cursors
        .clone()
}

// Scenario: session-cursors > Stored cursors > Cursor with a fork capability
#[test]
fn a_cursor_with_a_fork_capability_is_stored_and_forkable() {
    let mut state = session();
    cursor_update(&mut state, "c1", Some(after("m1")), Field::Value(true));
    assert_eq!(
        cursors(&state),
        [Cursor {
            id: "c1".into(),
            anchor: after("m1"),
            forkable: true,
        }]
    );
}

// Scenario: session-cursors > Stored cursors > Anchor does not change
#[test]
fn a_later_update_does_not_change_the_anchor() {
    let mut state = session();
    cursor_update(&mut state, "c1", Some(after("m1")), Field::Keep);
    cursor_update(&mut state, "c1", Some(after("m2")), Field::Keep);
    assert_eq!(cursors(&state)[0].anchor, after("m1"));
}

// Scenario: session-cursors > Stored cursors > First update with no anchor
#[test]
fn a_first_update_with_no_anchor_makes_no_cursor() {
    let mut state = session();
    cursor_update(&mut state, "c9", None, Field::Value(true));
    assert!(cursors(&state).is_empty());
}

// Requirement "Stored cursors": a new cursor starts with no capability.
// The spec has no scenario for it.
#[test]
fn a_new_cursor_with_no_capabilities_is_not_forkable() {
    let mut state = session();
    cursor_update(&mut state, "c1", Some(after("m1")), Field::Keep);
    assert!(!cursors(&state)[0].forkable);
}

fn forkable_cursor() -> State {
    let mut state = session();
    cursor_update(&mut state, "c1", Some(after("m1")), Field::Value(true));
    state
}

// Scenario: session-cursors > Patch of cursor capabilities > Update with no capabilities key
#[test]
fn an_update_with_no_capabilities_key_keeps_the_cursor_forkable() {
    let mut state = forkable_cursor();
    cursor_update(&mut state, "c1", None, Field::Keep);
    assert!(cursors(&state)[0].forkable);
}

// Scenario: session-cursors > Patch of cursor capabilities > Capabilities cleared
#[test]
fn capabilities_of_null_make_the_cursor_not_forkable() {
    let mut state = forkable_cursor();
    cursor_update(&mut state, "c1", None, Field::Clear);
    assert!(!cursors(&state)[0].forkable);
}

// Scenario: session-cursors > Patch of cursor capabilities > Capabilities replaced
#[test]
fn an_object_without_fork_replaces_the_capabilities() {
    let mut state = forkable_cursor();
    cursor_update(&mut state, "c1", None, Field::Value(false));
    assert!(!cursors(&state)[0].forkable);
}

// Timeline of a fork at a cursor

/// The session `s1` with the messages `m1`, `m2` and `m3` and the title `Port race`.
fn three_messages() -> State {
    let mut state = session();
    state.update(update_of(
        "s1",
        SessionUpdate::Info {
            title: Field::Value("Port race".into()),
            updated_at: Field::Keep,
        },
    ));
    for (id, text) in [("m1", "one"), ("m2", "two"), ("m3", "three")] {
        agent_message(&mut state, id, text);
    }
    state
}

/// The text of each item of the fork, which is the visible session.
fn fork_texts(state: &State) -> Vec<String> {
    let fork: &Session = state.visible().expect("a visible session");
    fork.timeline
        .items()
        .iter()
        .map(|item| match item {
            Item::Note(note) => note.text.clone(),
            Item::Message(message) => message
                .content
                .iter()
                .filter_map(|block| match block {
                    ContentBlock::Text(text) => Some(text.as_str()),
                    _ => None,
                })
                .collect(),
            other => panic!("unexpected item {other:?}"),
        })
        .collect()
}

/// Open the viewer, move to the item `m2`, and fork there.
fn fork_at_the_second_message(state: &mut State) -> Vec<ModelCommand> {
    // The viewer opens on the last item.
    press(state, &["f3", "k", "f"]);
    state.take_commands()
}

// Scenario: session-cursors > Timeline of a fork at a cursor > Fork after a message
#[test]
fn a_fork_after_a_message_has_the_items_up_to_it_and_the_note() {
    let mut state = three_messages();
    cursor_update(&mut state, "c2", Some(after("m2")), Field::Value(true));
    let commands = fork_at_the_second_message(&mut state);
    assert!(
        commands.iter().any(|command| matches!(
            command,
            ModelCommand::ForkSession { id, cursor: Some(cursor), .. }
                if id.0 == "s1" && cursor.0 == "c2"
        )),
        "{commands:?}"
    );
    assert_eq!(
        fork_texts(&state),
        ["one", "two", "Forked from Port race at this point"]
    );
}

// Scenario: session-cursors > Timeline of a fork at a cursor > Fork before a message
#[test]
fn a_fork_before_a_message_has_the_items_before_it_and_the_note() {
    let mut state = three_messages();
    cursor_update(&mut state, "c1", Some(before("m2")), Field::Value(true));
    fork_at_the_second_message(&mut state);
    assert_eq!(
        fork_texts(&state),
        ["one", "Forked from Port race at this point"]
    );
}

// Requirement "Fork at a cursor": the viewer closes and the fork shows.
// The scenario "Fork at an item" is in `lott-acp`, on the wire.
#[test]
fn the_fork_closes_the_viewer() {
    let mut state = three_messages();
    cursor_update(&mut state, "c2", Some(after("m2")), Field::Value(true));
    fork_at_the_second_message(&mut state);
    assert_eq!(state.views().overlay(), None);
    assert!(state.visible().expect("the fork").is_starting());
}

// Requirement "Timeline of a fork at a cursor": a tool call that is not final is stopped.
#[test]
fn a_running_tool_call_of_the_copy_is_stopped() {
    use lott_core::model::{ToolCallId, ToolCallUpdate, ToolStatus};
    let mut state = session();
    state.update(update_of(
        "s1",
        SessionUpdate::ToolCall(Box::new(ToolCallUpdate {
            id: ToolCallId::from("call_1"),
            title: Field::Value("Run".into()),
            status: Field::Value(ToolStatus::InProgress),
            ..ToolCallUpdate::default()
        })),
    ));
    state.update(update_of(
        "s1",
        SessionUpdate::Cursor(CursorUpdate {
            id: "c1".into(),
            anchor: Some(CursorAnchor {
                entity: AnchorEntity::ToolCall("call_1".into()),
                position: AnchorPosition::After,
            }),
            forkable: Field::Value(true),
        }),
    ));
    press(&mut state, &["f3", "f"]);
    let fork = state.visible().expect("the fork");
    assert!(matches!(
        fork.timeline.items().first(),
        Some(Item::ToolCall(call)) if call.status == ToolStatus::Stopped
    ));
}

// Default keys of the viewer fork

// Scenario: keymap > Default keys of the viewer fork > Key of the fork
#[test]
fn the_key_f_runs_the_fork_at_the_cursor_of_the_item() {
    let mut state = three_messages();
    cursor_update(&mut state, "c2", Some(after("m2")), Field::Value(true));
    assert_eq!(
        lott_core::Keymap::default()
            .dispatch(lott_core::Context::Viewer, Key::parse("f").expect("a key")),
        lott_core::Dispatch::Action(
            lott_core::action::action("view.fork_here").expect("the action exists")
        )
    );
    let commands = fork_at_the_second_message(&mut state);
    assert!(
        commands.iter().any(|command| matches!(
            command,
            ModelCommand::ForkSession {
                cursor: Some(_),
                ..
            }
        )),
        "{commands:?}"
    );
}

// Scenario: keymap > Default keys of the viewer fork > Letter f in the viewer search
#[test]
fn the_letter_f_in_the_viewer_search_is_text() {
    let mut state = three_messages();
    cursor_update(&mut state, "c2", Some(after("m2")), Field::Value(true));
    press(&mut state, &["f3", "k", "/", "f"]);
    let frame = state.viewer_frame(80, 24).expect("a frame");
    assert_eq!(frame.input.as_deref(), Some("f"));
    assert!(state.take_commands().is_empty());
}

// Availability of the fork at a cursor

// Scenario: session-cursors > Availability of the fork at a cursor > Item with no cursor
#[test]
fn an_item_with_no_cursor_sends_nothing_and_says_why() {
    let mut state = three_messages();
    cursor_update(&mut state, "c2", Some(after("m2")), Field::Value(true));
    // The viewer opens on `m3`, which has no cursor.
    press(&mut state, &["f3", "f"]);
    assert!(state.take_commands().is_empty());
    assert_eq!(state.footer_message(), Some("No fork point here"));
}

// Scenario: session-cursors > Availability of the fork at a cursor > Cursor that lost the capability
#[test]
fn a_cursor_that_lost_the_capability_sends_nothing() {
    let mut state = three_messages();
    cursor_update(&mut state, "c2", Some(after("m2")), Field::Value(true));
    cursor_update(&mut state, "c2", None, Field::Clear);
    assert!(fork_at_the_second_message(&mut state).is_empty());
}

// Scenario: session-cursors > Availability of the fork at a cursor > Agent cannot fork
#[test]
fn an_agent_that_cannot_fork_sends_nothing_and_says_why() {
    let mut state = state_with(false);
    agent_message(&mut state, "m1", "one");
    cursor_update(&mut state, "c1", Some(after("m1")), Field::Value(true));
    press(&mut state, &["f3", "f"]);
    assert!(state.take_commands().is_empty());
    assert_eq!(
        state.footer_message(),
        Some("The agent cannot fork a session")
    );
}

// Requirement "Items with no usable cursor": the cursor is stored and has no item.
// Scenario: session-cursors > Items with no usable cursor > Message not in the timeline
#[test]
fn a_cursor_of_a_message_that_is_not_in_the_timeline_has_no_target() {
    let mut state = three_messages();
    cursor_update(&mut state, "c9", Some(after("m9")), Field::Value(true));
    assert_eq!(cursors(&state).len(), 1);
    press(&mut state, &["f3", "f"]);
    assert!(state.take_commands().is_empty());
    assert_eq!(state.footer_message(), Some("No fork point here"));
}

// Scenario: session-cursors > Fork at a cursor > Fork request fails
#[test]
fn a_failed_fork_writes_an_error_note_in_the_source() {
    use lott_core::model::NoteKind;
    let mut state = three_messages();
    cursor_update(&mut state, "c2", Some(after("m2")), Field::Value(true));
    let commands = fork_at_the_second_message(&mut state);
    let local = commands
        .iter()
        .find_map(|command| match command {
            ModelCommand::ForkSession { local, .. } => Some(*local),
            _ => None,
        })
        .expect("a fork command");
    state.update(Event::Agent(AgentEvent::Session(
        SessionEvent::SetupFailed {
            local: Some(local),
            text: "Unknown cursor".into(),
            login: false,
        },
    )));
    let source = state.sessions().get(&"s1".into()).expect("the source");
    assert!(matches!(
        source.timeline.items().last(),
        Some(Item::Note(note))
            if note.kind == NoteKind::Error && note.text == "Fork failed: Unknown cursor"
    ));
}

// Requirement "Fork at a cursor": the fork uses the cursor that the fact shows.
// A run row shows no fact, so `f` on it sends nothing.
#[test]
fn a_run_row_has_no_fork_point_and_its_child_row_has_one() {
    use lott_core::model::{ToolCallId, ToolCallUpdate, ToolKind, ToolStatus};
    let mut state = state_in(true, lott_core::settings::Detail::Quiet);
    for id in ["r1", "r2"] {
        state.update(update_of(
            "s1",
            SessionUpdate::ToolCall(Box::new(ToolCallUpdate {
                id: ToolCallId::from(id),
                title: Field::Value(format!("Read {id}")),
                kind: Field::Value(ToolKind::Read),
                status: Field::Value(ToolStatus::Completed),
                ..ToolCallUpdate::default()
            })),
        ));
    }
    state.update(update_of(
        "s1",
        SessionUpdate::Cursor(CursorUpdate {
            id: "c1".into(),
            anchor: Some(CursorAnchor {
                entity: AnchorEntity::ToolCall("r1".into()),
                position: AnchorPosition::After,
            }),
            forkable: Field::Value(true),
        }),
    ));
    // The viewer opens on the run row.
    press(&mut state, &["f3", "f"]);
    assert!(state.take_commands().is_empty());
    assert_eq!(state.footer_message(), Some("No fork point here"));
    // Open the row and move to its first child row.
    press(&mut state, &["enter", "down", "f"]);
    assert!(state.take_commands().iter().any(|c| matches!(
        c,
        ModelCommand::ForkSession {
            cursor: Some(_),
            ..
        }
    )));
}

/// A state in quiet detail with the completed tool call `call_1` of kind
/// `edit` and a forkable cursor at `position` of it.
fn run_with_cursor(position: AnchorPosition) -> State {
    use lott_core::model::{ToolCallId, ToolCallUpdate, ToolKind, ToolStatus};
    let mut state = state_in(true, lott_core::settings::Detail::Quiet);
    state.update(update_of(
        "s1",
        SessionUpdate::ToolCall(Box::new(ToolCallUpdate {
            id: ToolCallId::from("call_1"),
            title: Field::Value("Edit a.rs".into()),
            kind: Field::Value(ToolKind::Edit),
            status: Field::Value(ToolStatus::Completed),
            ..ToolCallUpdate::default()
        })),
    ));
    state.update(update_of(
        "s1",
        SessionUpdate::Cursor(CursorUpdate {
            id: "c1".into(),
            anchor: Some(CursorAnchor {
                entity: AnchorEntity::ToolCall("call_1".into()),
                position,
            }),
            forkable: Field::Value(true),
        }),
    ));
    state
}

fn viewer_texts(state: &State) -> Vec<String> {
    state
        .viewer_frame(80, 20)
        .expect("the viewer")
        .rows
        .iter()
        .map(|row| row.row.plain_text())
        .filter(|text| !text.is_empty())
        .collect()
}

// Scenario: session-cursors > Fork fact of a run row > Folded run row with a cursor
#[test]
fn a_folded_run_row_shows_no_fork_fact() {
    let mut state = run_with_cursor(AnchorPosition::After);
    press(&mut state, &["f3"]);
    assert_eq!(viewer_texts(&state), ["Edited 1 file"]);
}

// Scenario: session-cursors > Fork fact of a run row > Child row with a cursor
#[test]
fn the_child_row_of_a_tool_call_with_a_cursor_shows_its_fork_fact() {
    let mut state = run_with_cursor(AnchorPosition::Before);
    press(&mut state, &["f3", "enter"]);
    assert_eq!(
        viewer_texts(&state),
        ["Edited 1 file", "✎ Edit a.rs", "⑂ fork before"]
    );
    // `view.fork_here` on the child row forks at its cursor.
    state.take_commands();
    press(&mut state, &["down", "f"]);
    assert!(state.take_commands().iter().any(|c| matches!(
        c,
        ModelCommand::ForkSession {
            cursor: Some(_),
            ..
        }
    )));
}
