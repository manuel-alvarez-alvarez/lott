//! State and layout tests of the `subagents` capability: the Subagent item,
//! the subagents row, the subagent list, the child view, the stop of a child,
//! the session messages and the end of a child with its parent.

use std::path::PathBuf;
use std::time::SystemTime;

use lott_core::model::{
    ChildState, ContentBlock, Field, MessageId, MessageKind, OptionKind, PendingRequest,
    PermissionOption, ReportedState, RequestKind, SessionEvent, SessionMark, SessionMessageUpdate,
    SessionUpdate, StateReport, StopReason, SubagentUpdate, ToolCallUpdate, ToolContent,
    ToolStatus, TurnError,
};
use lott_core::settings::Detail;
use lott_core::transcript::SpanRole;
use lott_core::{AgentEvent, Event, Key, ModelCommand, Settings, State, action};

fn session_event(event: SessionEvent) -> Event {
    Event::Agent(AgentEvent::Session(event))
}

fn opened(id: &str) -> Event {
    session_event(SessionEvent::Opened {
        id: id.into(),
        cwd: PathBuf::from("/work/app"),
        additional_directories: Vec::new(),
    })
}

fn update_of(session: &str, update: SessionUpdate) -> Event {
    session_event(SessionEvent::Update {
        session: session.into(),
        time: Some(SystemTime::UNIX_EPOCH),
        update,
    })
}

fn replay_of(session: &str, update: SessionUpdate) -> Event {
    session_event(SessionEvent::Update {
        session: session.into(),
        time: None,
        update,
    })
}

fn state_with(detail: Detail) -> State {
    let mut settings = Settings::default();
    settings.transcript.detail = detail;
    settings.ui.animations = false;
    let mut state = State::new(settings, Vec::new());
    state.update(opened("s1"));
    state
}

fn compact() -> State {
    state_with(Detail::Compact)
}

fn announcement(child: &str, edit: impl FnOnce(&mut SubagentUpdate)) -> SessionUpdate {
    let mut update = SubagentUpdate {
        session: child.into(),
        ..SubagentUpdate::default()
    };
    edit(&mut update);
    SessionUpdate::Subagent(Box::new(update))
}

fn child_state(state: ReportedState, stop_reason: Option<StopReason>) -> Field<ChildState> {
    Field::Value(ChildState { state, stop_reason })
}

fn announce(state: &mut State, parent: &str, child: &str, edit: impl FnOnce(&mut SubagentUpdate)) {
    state.update(update_of(parent, announcement(child, edit)));
}

/// Announce `child` on `s1` with a title and a state.
fn child(state: &mut State, id: &str, title: &str, reported: ReportedState) {
    announce(state, "s1", id, |u| {
        u.title = Field::Value(title.into());
        u.state = child_state(reported, None);
    });
}

fn agent_text(state: &mut State, session: &str, text: &str) {
    state.update(update_of(
        session,
        SessionUpdate::MessageChunk {
            kind: MessageKind::Agent,
            id: None,
            block: ContentBlock::Text(text.into()),
        },
    ));
}

fn press(state: &mut State, name: &str) {
    state.update(Event::Key(Key::parse(name).expect("valid key name")));
}

/// Press a key after the key guard of the permission dialog.
fn press_later(state: &mut State, name: &str) {
    state.update_at(
        Event::Key(Key::parse(name).expect("valid key name")),
        std::time::Instant::now() + std::time::Duration::from_millis(500),
    );
}

fn type_text(state: &mut State, text: &str) {
    for c in text.chars() {
        state.update(Event::Key(Key::plain(lott_core::KeyCode::Char(c))));
    }
}

fn run(state: &mut State, id: &str) {
    state.update(Event::Run(action::action(id).expect("the action exists")));
}

/// The rows of the transcript. The fact at the right edge of a row, such as
/// the state mark and the duration, follows its text in square brackets.
fn lines(state: &State) -> Vec<String> {
    state
        .transcript_frame(80, 100)
        .rows
        .into_iter()
        .map(|row| {
            let text = row.plain_text().trim_end().to_owned();
            let fact: String = row.fact.iter().map(|span| span.text.as_str()).collect();
            match fact.is_empty() {
                true => text,
                false => format!("{text}  [{fact}]"),
            }
        })
        .collect()
}

fn trimmed(state: &State) -> Vec<String> {
    lines(state)
        .into_iter()
        .map(|line| line.trim().to_owned())
        .filter(|line| !line.is_empty())
        .collect()
}

fn on_screen_id(state: &State) -> String {
    state
        .on_screen()
        .expect("a session is on screen")
        .id
        .0
        .clone()
}

fn cancels(commands: &[ModelCommand]) -> Vec<String> {
    commands
        .iter()
        .filter_map(|command| match command {
            ModelCommand::Interrupt(id) => Some(id.0.clone()),
            _ => None,
        })
        .collect()
}

fn cancellable(state: &mut State, id: &str, title: &str) {
    announce(state, "s1", id, |u| {
        u.title = Field::Value(title.into());
        u.can_cancel = Field::Value(true);
        u.state = child_state(ReportedState::Running, None);
    });
}

// Scenario: subagents > Subagent item > Item of a running child
#[test]
fn the_item_of_a_running_child_shows_the_mark_the_title_and_the_description() {
    let mut state = compact();
    announce(&mut state, "s1", "c1", |u| {
        u.title = Field::Value("Explore".into());
        u.description = Field::Value("Reads the parser".into());
        u.state = child_state(ReportedState::Running, None);
    });

    assert_eq!(lines(&state).last().map(String::as_str), Some("Working"));
    assert_eq!(
        lines(&state).iter().rev().nth(1).map(String::as_str),
        Some("Explore · Reads the parser  [●]")
    );
}

// Scenario: subagents > Subagent item > Later update does not move the item
#[test]
fn a_later_update_changes_the_item_in_place_with_the_new_mark() {
    let mut state = compact();
    announce(&mut state, "s1", "c1", |u| {
        u.title = Field::Value("Explore".into());
        u.description = Field::Value("Reads the parser".into());
        u.state = child_state(ReportedState::Running, None);
    });
    agent_text(&mut state, "s1", "Working on it");
    announce(&mut state, "s1", "c1", |u| {
        u.state = child_state(ReportedState::Idle, None);
    });

    let rows = trimmed(&state);
    assert_eq!(
        rows,
        [
            "Explore · Reads the parser · 0 tool calls  [○]",
            "Working on it"
        ]
    );
}

// Scenario: subagents > Subagent item > Preview in full detail
#[test]
fn full_detail_shows_the_last_line_of_the_newest_agent_message_as_dim_text() {
    let mut state = state_with(Detail::Full);
    child(&mut state, "c1", "Explore", ReportedState::Running);
    agent_text(&mut state, "c1", "Reading\nFound 3 files");

    let frame = state.transcript_frame(80, 100);
    let row = frame
        .rows
        .iter()
        .find(|row| row.plain_text().contains("Found 3 files"))
        .expect("the preview shows");
    assert!(row.spans.iter().any(|span| {
        span.text.contains("Found 3 files") && span.style.role == SpanRole::TextDim
    }));
}

// Scenario: subagents > Subagent item > No preview in compact detail
#[test]
fn compact_detail_shows_no_preview() {
    let mut state = compact();
    child(&mut state, "c1", "Explore", ReportedState::Running);
    agent_text(&mut state, "c1", "Found 3 files");

    assert!(
        lines(&state)
            .iter()
            .all(|row| !row.contains("Found 3 files"))
    );
}

// Requirement "Subagent item": with no title, the item shows `Subagent`. The spec has no scenario for it.
#[test]
fn an_item_with_no_title_shows_subagent() {
    let mut state = compact();
    announce(&mut state, "s1", "c1", |u| {
        u.state = child_state(ReportedState::Running, None);
    });

    assert_eq!(trimmed(&state), ["Subagent  [●]", "Working"]);
}

// Scenario: subagents > State of a child session > Child state table
#[test]
fn the_item_and_the_row_show_the_mark_of_the_child_state_table() {
    let table: [(ReportedState, Option<StopReason>, &str, &str); 6] = [
        (ReportedState::Running, None, "●", "*"),
        (ReportedState::RequiresAction, None, "!", "!"),
        (ReportedState::Idle, Some(StopReason::Error(None)), "✗", "x"),
        (ReportedState::Idle, Some(StopReason::EndTurn), "○", "o"),
        (ReportedState::Unknown, None, "?", "?"),
        (ReportedState::Other("_paused".into()), None, "●", "*"),
    ];
    for ascii in [false, true] {
        for (reported, stop, symbol, ascii_symbol) in &table {
            let mut settings = Settings::default();
            settings.ui.ascii = ascii;
            settings.ui.animations = false;
            let mut state = State::new(settings, Vec::new());
            state.update(opened("s1"));
            announce(&mut state, "s1", "c1", |u| {
                u.title = Field::Value("Explore".into());
                u.state = child_state(reported.clone(), stop.clone());
            });
            let expected = if ascii { ascii_symbol } else { symbol };

            // After an `idle` state the item counts the tool calls of the child.
            let dot = if ascii { " - " } else { " · " };
            let count = if *reported == ReportedState::Idle {
                format!("{dot}0 tool calls")
            } else {
                String::new()
            };
            assert_eq!(
                trimmed(&state)[0],
                format!("Explore{count}  [{expected}]"),
                "item for {reported:?}"
            );
            run(&mut state, "subagent.view");
            let list = state.subagent_list().expect("the list is open");
            assert_eq!(list.rows[0].text(ascii), format!("{expected} Explore"));
        }
    }
    let mut state = compact();
    announce(&mut state, "s1", "c1", |_| {});
    assert_eq!(trimmed(&state), ["Subagent  [?]"], "no state given");
    announce(&mut state, "s1", "c1", |u| u.state = Field::Clear);
    assert_eq!(trimmed(&state), ["Subagent  [?]"], "a null state");
}

// Scenario: subagents > Stop reason of a child session > Child ends with an error
#[test]
fn a_child_that_ends_with_an_error_gets_the_error_note() {
    let mut state = compact();
    child(&mut state, "c1", "Explore", ReportedState::Running);
    announce(&mut state, "s1", "c1", |u| {
        u.state = child_state(
            ReportedState::Idle,
            Some(StopReason::Error(Some(TurnError {
                code: -32603,
                message: "boom".into(),
            }))),
        );
    });
    // A second idle state with no work between writes no second note.
    announce(&mut state, "s1", "c1", |u| {
        u.state = child_state(
            ReportedState::Idle,
            Some(StopReason::Error(Some(TurnError {
                code: -32603,
                message: "boom".into(),
            }))),
        );
    });

    press(&mut state, "ctrl+x");
    run(&mut state, "subagent.view");
    press(&mut state, "enter");
    assert_eq!(on_screen_id(&state), "c1");
    assert_eq!(
        lines(&state)
            .iter()
            .filter(|row| row.contains("Error -32603: boom"))
            .count(),
        1
    );
}

// Scenario: subagents > Stop reason of a child session > Child ends with no stop reason
#[test]
fn a_child_that_ends_with_no_stop_reason_gets_no_note() {
    let mut state = compact();
    child(&mut state, "c1", "Explore", ReportedState::Running);
    announce(&mut state, "s1", "c1", |u| {
        u.state = child_state(ReportedState::Idle, None);
    });

    let child = state.sessions().get(&"c1".into()).unwrap();
    assert!(child.timeline.items().is_empty());
}

// Scenario: subagents > Subagents row > Children that work and wait
#[test]
fn the_subagents_row_counts_the_children_that_work_and_wait() {
    let mut state = compact();
    child(&mut state, "c1", "A", ReportedState::Running);
    child(&mut state, "c2", "B", ReportedState::Running);
    child(&mut state, "c3", "C", ReportedState::RequiresAction);
    child(&mut state, "c4", "D", ReportedState::Idle);

    assert_eq!(
        state.subagents_row().as_deref(),
        Some("Subagents: 2 working, 1 waiting")
    );
}

#[test]
fn a_child_at_each_depth_counts_in_the_subagents_row() {
    let mut state = compact();
    child(&mut state, "c1", "A", ReportedState::Idle);
    announce(&mut state, "c1", "c2", |u| {
        u.state = child_state(ReportedState::Running, None);
    });

    assert_eq!(
        state.subagents_row().as_deref(),
        Some("Subagents: 1 working")
    );
}

// Scenario: subagents > Subagents row > Child with an unknown state
#[test]
fn the_subagents_row_counts_a_child_with_an_unknown_state() {
    let mut state = compact();
    child(&mut state, "c1", "A", ReportedState::Unknown);

    assert_eq!(
        state.subagents_row().as_deref(),
        Some("Subagents: 1 unknown")
    );
}

// Scenario: subagents > Subagents row > All children are idle
#[test]
fn the_subagents_row_does_not_show_when_each_child_is_idle() {
    let mut state = compact();
    child(&mut state, "c1", "A", ReportedState::Idle);
    child(&mut state, "c2", "B", ReportedState::Idle);

    assert_eq!(state.subagents_row(), None);
}

fn list_rows(state: &State) -> Vec<String> {
    state
        .subagent_list()
        .expect("the list is open")
        .rows
        .iter()
        .map(|row| row.text(false))
        .collect()
}

// Scenario: subagents > Subagent list > List with a child of a child
#[test]
fn the_list_puts_a_child_of_a_child_after_its_parent_with_two_more_columns() {
    let mut state = compact();
    child(&mut state, "c1", "Explore", ReportedState::Idle);
    announce(&mut state, "c1", "c2", |u| {
        u.title = Field::Value("Grep".into())
    });
    child(&mut state, "c3", "Test", ReportedState::Idle);

    run(&mut state, "subagent.view");

    let rows = list_rows(&state);
    assert_eq!(rows.len(), 3);
    assert!(rows[0].contains("Explore"));
    assert!(rows[1].contains("Grep"));
    assert!(rows[2].contains("Test"));
    let column = |row: &str, name: &str| row[..row.find(name).unwrap()].chars().count();
    assert_eq!(column(&rows[1], "Grep"), column(&rows[0], "Explore") + 2);
}

// Scenario: subagents > Subagent list > Session with no child
#[test]
fn the_draft_subagents_without_a_child_opens_no_list_and_says_so() {
    let mut state = compact();
    type_text(&mut state, "/subagents");
    press(&mut state, "enter");

    assert!(state.subagent_list().is_none());
    assert_eq!(
        state.footer_message(),
        Some("This session has no subagents")
    );
}

// Scenario: subagents > Open a child view > Open from the list
#[test]
fn enter_in_the_list_opens_the_child_view_of_the_selected_child() {
    let mut state = compact();
    child(&mut state, "c1", "Explore", ReportedState::Idle);
    child(&mut state, "c2", "Test", ReportedState::Idle);
    announce(&mut state, "c1", "c3", |_| {});
    agent_text(&mut state, "c1", "Reading the code");

    run(&mut state, "subagent.view");
    press(&mut state, "enter");

    assert_eq!(on_screen_id(&state), "c1");
    assert!(state.subagent_list().is_none());
    assert!(trimmed(&state).contains(&"Reading the code".to_owned()));
}

fn tool_with_session(state: &mut State, session: &str) {
    state.update(update_of(
        "s1",
        SessionUpdate::ToolCall(Box::new(ToolCallUpdate {
            id: "call_1".into(),
            title: Field::Value("Run the agent".into()),
            status: Field::Value(ToolStatus::Completed),
            content: Field::Value(vec![ToolContent::Session(session.into())]),
            ..ToolCallUpdate::default()
        })),
    ));
}

// Scenario: subagents > Open a child view > Open from a tool call
#[test]
fn o_on_a_tool_call_with_session_content_opens_the_child_view() {
    let mut state = compact();
    child(&mut state, "c1", "Explore", ReportedState::Idle);
    tool_with_session(&mut state, "c1");

    press(&mut state, "f3");
    press(&mut state, "o");

    assert_eq!(on_screen_id(&state), "c1");
}

// Scenario: subagents > Open a child view > Unknown session in a tool call
#[test]
fn o_on_a_tool_call_with_an_unknown_session_opens_nothing() {
    let mut state = compact();
    tool_with_session(&mut state, "zz");

    press(&mut state, "f3");
    press(&mut state, "o");

    assert_eq!(on_screen_id(&state), "s1");
    assert_eq!(state.footer_message(), Some("Subagent not known"));
}

#[test]
fn o_on_a_subagent_item_opens_its_child_view_and_on_other_items_it_does_nothing() {
    let mut state = compact();
    agent_text(&mut state, "s1", "Hello");
    press(&mut state, "f3");
    press(&mut state, "o");
    assert_eq!(on_screen_id(&state), "s1");

    child(&mut state, "c1", "Explore", ReportedState::Idle);
    press(&mut state, "down");
    press(&mut state, "o");
    assert_eq!(on_screen_id(&state), "c1");
}

// Scenario: subagents > Child view > Row of the child view
#[test]
fn the_child_view_shows_a_read_only_row_in_place_of_the_composer() {
    let mut state = compact();
    child(&mut state, "c1", "Explore", ReportedState::Idle);
    run(&mut state, "subagent.view");
    press(&mut state, "enter");

    assert_eq!(
        state.child_view_row(),
        Some((
            "Subagent Explore · read only".to_owned(),
            Some("Esc back".to_owned())
        ))
    );
    assert!(state.child_view_open());
}

#[test]
fn the_row_of_a_child_with_no_title_has_no_title() {
    let mut state = compact();
    announce(&mut state, "s1", "c1", |_| {});
    run(&mut state, "subagent.view");
    press(&mut state, "enter");

    assert_eq!(
        state.child_view_row(),
        Some((
            "Subagent · read only".to_owned(),
            Some("Esc back".to_owned())
        ))
    );
}

// Scenario: subagents > Child view > Text in a child view
#[test]
fn a_child_view_takes_no_text_and_opens_no_slash_list() {
    let mut state = compact();
    child(&mut state, "c1", "Explore", ReportedState::Idle);
    run(&mut state, "subagent.view");
    press(&mut state, "enter");

    type_text(&mut state, "/he");

    assert!(state.slash_list().is_none());
    assert_eq!(state.draft(), "");
    assert_eq!(state.visible().unwrap().draft.entry_text(), "");
}

fn open_child_view(state: &mut State) {
    run(state, "subagent.view");
    press(state, "enter");
}

// Scenario: subagents > Leave a child view > Back to the parent
#[test]
fn escape_in_a_child_view_shows_the_parent_and_sends_no_cancel() {
    let mut state = compact();
    state.update(update_of(
        "s1",
        SessionUpdate::State(StateReport {
            state: ReportedState::Running,
            stop_reason: None,
            background: None,
        }),
    ));
    agent_text(&mut state, "s1", "Parent text");
    child(&mut state, "c1", "Explore", ReportedState::Idle);
    state.take_commands();
    open_child_view(&mut state);

    press(&mut state, "esc");

    assert_eq!(on_screen_id(&state), "s1");
    assert!(trimmed(&state).contains(&"Parent text".to_owned()));
    assert!(cancels(&state.take_commands()).is_empty());
}

// Scenario: subagents > Leave a child view > Back from a child of a child
#[test]
fn escape_in_a_child_of_a_child_opens_the_view_of_its_parent() {
    let mut state = compact();
    child(&mut state, "c1", "Explore", ReportedState::Idle);
    announce(&mut state, "c1", "c2", |u| {
        u.title = Field::Value("Grep".into())
    });
    run(&mut state, "subagent.view");
    press(&mut state, "down");
    press(&mut state, "enter");
    assert_eq!(on_screen_id(&state), "c2");

    press(&mut state, "esc");

    assert_eq!(on_screen_id(&state), "c1");
    assert!(state.child_view_open());
}

// Scenario: subagents > Leave a child view > Next session from a child view
#[test]
fn alt_period_in_a_child_view_shows_the_next_session_and_closes_the_view() {
    let mut state = compact();
    state.update(opened("s2"));
    press(&mut state, "alt+,");
    state.update(Event::Run(action::action("session.previous").unwrap()));
    // `s1` is visible again.
    if on_screen_id(&state) != "s1" {
        press(&mut state, "alt+.");
    }
    child(&mut state, "c1", "Explore", ReportedState::Idle);
    open_child_view(&mut state);
    assert_eq!(on_screen_id(&state), "c1");

    press(&mut state, "alt+.");

    assert_eq!(state.visible().unwrap().id.0, "s2");
    assert!(!state.child_view_open());
    assert_eq!(on_screen_id(&state), "s2");
}

// Scenario: subagents > Transcript actions in a child view > Viewer in a child view
#[test]
fn f3_in_a_child_view_shows_the_items_of_the_child() {
    let mut state = compact();
    child(&mut state, "c1", "Explore", ReportedState::Idle);
    agent_text(&mut state, "s1", "Parent text");
    agent_text(&mut state, "c1", "Child text");
    open_child_view(&mut state);

    press(&mut state, "f3");

    assert_eq!(trimmed(&state), ["Child text"]);
    assert_eq!(state.viewer_cursor(), Some(0));
}

fn palette_reason(state: &State, id: &str) -> Option<&'static str> {
    state
        .palette()
        .expect("the palette is open")
        .rows
        .iter()
        .find(|row| row.action.id == id)
        .and_then(|row| row.unavailable)
}

// Scenario: subagents > Actions that are not possible for a child session > Close in a child view
#[test]
fn the_palette_row_of_session_close_in_a_child_view_shows_the_reason() {
    let mut state = compact();
    child(&mut state, "c1", "Explore", ReportedState::Idle);
    open_child_view(&mut state);
    state.take_commands();

    press(&mut state, "ctrl+p");
    assert_eq!(
        palette_reason(&state, "session.close"),
        Some("Not possible for a subagent")
    );
    type_text(&mut state, "session.close");
    press(&mut state, "enter");

    assert!(state.take_commands().is_empty());
    press(&mut state, "esc");
    for action in [
        "prompt.submit",
        "prompt.send_now",
        "session.close",
        "session.delete",
        "session.fork",
        "session.rename",
    ] {
        run(&mut state, action);
        assert_eq!(
            state.footer_message(),
            Some("Not possible for a subagent"),
            "{action}"
        );
        assert!(state.take_commands().is_empty(), "{action}");
    }
}

// Scenario: subagents > Actions that are not possible for a child session > Fork in a child view
#[test]
fn session_fork_in_a_child_view_sends_nothing_and_says_why() {
    let mut state = compact();
    child(&mut state, "c1", "Explore", ReportedState::Idle);
    open_child_view(&mut state);
    state.take_commands();

    run(&mut state, "session.fork");

    assert!(state.take_commands().is_empty());
    assert_eq!(state.footer_message(), Some("Not possible for a subagent"));
}

// Scenario: subagents > Child sessions and the live sessions > Session list with a child
#[test]
fn the_session_list_has_no_row_for_a_child() {
    let mut state = compact();
    child(&mut state, "c1", "Explore", ReportedState::Running);

    run(&mut state, "session.list");

    let list = state.session_list().expect("the list is open");
    let live: Vec<String> = list
        .rows
        .iter()
        .filter_map(|row| match row {
            lott_core::SessionListRow::Live { id, .. } => Some(id.0.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(live, ["s1"]);
    assert_eq!(state.sessions().live().count(), 1);
}

// Scenario: subagents > Child sessions and the live sessions > Limit with children
#[test]
fn children_do_not_count_for_the_live_session_limit() {
    let mut settings = Settings::default();
    settings.sessions.max_live = 2;
    let mut state = State::new(settings, Vec::new());
    state.update(Event::Agent(AgentEvent::Connected {
        name: "Fake Agent".into(),
    }));
    state.update(opened("s1"));
    state.take_commands();
    for n in 0..5 {
        child(&mut state, &format!("c{n}"), "Child", ReportedState::Idle);
    }

    press(&mut state, "ctrl+n");

    assert!(
        state
            .take_commands()
            .iter()
            .any(|command| matches!(command, ModelCommand::NewSession { .. }))
    );
}

// Scenario: subagents > Requests of a child session > Root session that is not visible
#[test]
fn a_request_of_a_child_gives_its_root_session_the_mark_that_needs_the_user() {
    let mut state = compact();
    state.update(opened("s2"));
    child(&mut state, "c1", "Explore", ReportedState::Running);
    state.update(update_of(
        "c1",
        SessionUpdate::RequestWaiting(PendingRequest {
            id: "r1".into(),
            kind: RequestKind::Permission {
                tool_call: None,
                options: vec![PermissionOption {
                    id: "allow".into(),
                    name: "Allow".into(),
                    kind: OptionKind::AllowOnce,
                }],
                details: None,
            },
        }),
    ));

    assert_eq!(state.visible().unwrap().id.0, "s1");
    state.update(Event::Run(action::action("session.next").unwrap()));
    assert_eq!(state.visible().unwrap().id.0, "s2");
    assert_eq!(
        state.sessions().mark(&"s1".into()),
        Some(SessionMark::NeedsUser)
    );
}

// Scenario: subagents > Stop a child session > Stop a child from the list
#[test]
fn ctrl_x_in_the_list_sends_cancel_for_the_child_and_not_for_the_parent() {
    let mut state = compact();
    cancellable(&mut state, "c1", "Explore");
    state.take_commands();
    run(&mut state, "subagent.view");

    press(&mut state, "ctrl+x");

    assert_eq!(cancels(&state.take_commands()), ["c1"]);
}

// Scenario: subagents > Stop a child session > Stop a child from the viewer
#[test]
fn x_on_a_subagent_item_in_the_viewer_sends_cancel_for_the_child() {
    let mut state = compact();
    cancellable(&mut state, "c1", "Explore");
    state.take_commands();
    press(&mut state, "f3");

    press(&mut state, "x");

    assert_eq!(cancels(&state.take_commands()), ["c1"]);
}

// Scenario: subagents > Stop a child session > Child that the user cannot stop
#[test]
fn ctrl_x_on_a_child_without_the_cancel_permission_sends_nothing_and_says_so() {
    let mut state = compact();
    child(&mut state, "c1", "Explore", ReportedState::Running);
    state.take_commands();
    run(&mut state, "subagent.view");

    press(&mut state, "ctrl+x");

    assert!(state.take_commands().is_empty());
    assert_eq!(
        state.footer_message(),
        Some("The agent does not let you stop this subagent")
    );
}

// Scenario: subagents > Child session that stops > Wait for the agent
#[test]
fn the_item_shows_stopping_until_the_agent_reports_a_state() {
    let mut state = compact();
    cancellable(&mut state, "c1", "Explore");
    run(&mut state, "subagent.view");
    press(&mut state, "ctrl+x");

    assert_eq!(trimmed(&state), ["Explore stopping  [●]", "Working"]);
    assert_eq!(
        state.sessions().get(&"c1".into()).unwrap().activity(),
        lott_core::model::Activity::Running
    );
}

// Scenario: subagents > Child session that stops > Agent confirms the stop
#[test]
fn the_agent_confirms_the_stop_with_idle_and_cancelled() {
    let mut state = compact();
    cancellable(&mut state, "c1", "Explore");
    run(&mut state, "subagent.view");
    press(&mut state, "ctrl+x");

    announce(&mut state, "s1", "c1", |u| {
        u.state = child_state(ReportedState::Idle, Some(StopReason::Cancelled));
    });

    assert_eq!(trimmed(&state), ["Explore · 0 tool calls  [○]"]);
    press(&mut state, "enter");
    assert_eq!(trimmed(&state), ["Interrupted"]);
}

// Scenario: subagents > Child session that stops > Second stop
#[test]
fn a_second_stop_while_stopping_sends_nothing() {
    let mut state = compact();
    cancellable(&mut state, "c1", "Explore");
    state.take_commands();
    press(&mut state, "f3");
    press(&mut state, "x");
    press(&mut state, "x");

    assert_eq!(cancels(&state.take_commands()), ["c1"]);
}

// Scenario: subagents > Interrupt of a parent > Request of a child at the interrupt of the parent
#[test]
fn an_interrupt_of_the_parent_leaves_the_request_of_its_child_waiting() {
    let mut state = compact();
    state.update(update_of(
        "s1",
        SessionUpdate::State(StateReport {
            state: ReportedState::Running,
            stop_reason: None,
            background: None,
        }),
    ));
    child(&mut state, "c1", "Explore", ReportedState::Running);
    state.update(update_of(
        "c1",
        SessionUpdate::RequestWaiting(PendingRequest {
            id: "r1".into(),
            kind: RequestKind::Permission {
                tool_call: None,
                options: Vec::new(),
                details: None,
            },
        }),
    ));
    state.take_commands();

    press(&mut state, "esc");

    assert_eq!(cancels(&state.take_commands()), ["s1"]);
    assert_eq!(
        state.sessions().get(&"c1".into()).unwrap().requests.len(),
        1
    );
}

fn message(session: &str, id: &str, edit: impl FnOnce(&mut SessionMessageUpdate)) -> Event {
    let mut update = SessionMessageUpdate {
        id: MessageId::from(id),
        ..SessionMessageUpdate::default()
    };
    edit(&mut update);
    update_of(session, SessionUpdate::SessionMessage(Box::new(update)))
}

fn chunk(session: &str, id: &str, text: &str) -> Event {
    update_of(
        session,
        SessionUpdate::SessionMessageChunk {
            id: MessageId::from(id),
            block: ContentBlock::Text(text.into()),
        },
    )
}

fn open_in(state: &mut State, child_id: &str) {
    state.set_child_view(Some(child_id.into()));
}

// Scenario: subagents > Session messages > Message to a child
#[test]
fn a_session_message_shows_as_its_own_item_and_not_as_a_user_message() {
    let mut state = compact();
    child(&mut state, "c1", "Explore", ReportedState::Idle);
    state.update(message("c1", "m1", |m| {
        m.sender = Field::Value("s1".into());
        m.content = Field::Value(vec![ContentBlock::Text("Find the parser".into())]);
    }));
    open_in(&mut state, "c1");

    assert!(trimmed(&state).contains(&"Find the parser".to_owned()));
    let c1 = state.sessions().get(&"c1".into()).unwrap();
    assert!(c1.timeline.items().iter().all(|item| !matches!(
        item,
        lott_core::model::Item::Message(m) if m.kind == MessageKind::User
    )));
}

// Scenario: subagents > Session messages > Chunks and a replacement
#[test]
fn chunks_and_a_replacement_change_the_content_of_one_item() {
    let mut state = compact();
    child(&mut state, "c1", "Explore", ReportedState::Idle);
    state.update(chunk("c1", "m1", "Find "));
    state.update(chunk("c1", "m1", "it"));
    open_in(&mut state, "c1");
    assert!(trimmed(&state).contains(&"Find it".to_owned()));

    state.update(message("c1", "m1", |m| {
        m.content = Field::Value(vec![ContentBlock::Text("Stop".into())]);
    }));

    let rows = trimmed(&state);
    assert!(rows.contains(&"Stop".to_owned()));
    assert!(!rows.contains(&"Find it".to_owned()));
}

// Scenario: subagents > Session messages > Chunk before the message
#[test]
fn a_chunk_for_an_unknown_message_makes_a_new_item() {
    let mut state = compact();
    child(&mut state, "c1", "Explore", ReportedState::Idle);
    state.update(chunk("c1", "m2", "Hello"));
    open_in(&mut state, "c1");

    assert!(trimmed(&state).contains(&"Hello".to_owned()));
}

// Scenario: subagents > Label of a session message > Label table
#[test]
fn a_session_message_has_the_label_of_its_sender_and_recipient() {
    let table: [(Option<&str>, Option<&str>, &str); 5] = [
        (Some("s1"), Some("c1"), "From Port race"),
        (Some("c1"), Some("s1"), "To Port race"),
        (
            Some("s1"),
            Some("0123456789abcdef"),
            "From Port race · To 01234567",
        ),
        (None, None, "Session message"),
        (Some("c1"), None, "Session message"),
    ];
    for (sender, recipient, label) in table {
        let mut state = compact();
        state.update(update_of(
            "s1",
            SessionUpdate::Info {
                title: Field::Value("Port race".into()),
                updated_at: Field::Keep,
            },
        ));
        child(&mut state, "c1", "Explore", ReportedState::Idle);
        state.update(message("c1", "m1", |m| {
            m.sender = sender.map_or(Field::Keep, |id| Field::Value(id.into()));
            m.recipient = recipient.map_or(Field::Keep, |id| Field::Value(id.into()));
            m.content = Field::Value(vec![ContentBlock::Text("Body".into())]);
        }));
        open_in(&mut state, "c1");

        assert_eq!(trimmed(&state), [label, "Body"], "{sender:?} {recipient:?}");
    }
}

// Scenario: subagents > Parent that opens again > Resume after a restart of the agent
#[test]
fn a_parent_that_resumes_leaves_its_children_without_state_or_cancel_permission() {
    let mut state = compact();
    cancellable(&mut state, "c1", "Explore");
    state.take_commands();

    state.update(session_event(SessionEvent::LoadStarted { id: "s1".into() }));
    state.update(session_event(SessionEvent::Loaded { id: "s1".into() }));

    assert_eq!(trimmed(&state), ["Explore  [?]"]);
    run(&mut state, "subagent.view");
    press(&mut state, "ctrl+x");
    assert!(state.take_commands().is_empty());
}

// Scenario: subagents > Parent that opens again > Parent that loads again
#[test]
fn a_parent_that_loads_again_drops_its_children_before_the_replay() {
    let mut state = compact();
    child(&mut state, "c1", "Explore", ReportedState::Idle);
    agent_text(&mut state, "c1", "Found 3 files");

    state.update(opened("s1"));
    state.update(session_event(SessionEvent::LoadStarted { id: "s1".into() }));
    state.update(replay_of(
        "s1",
        announcement("c1", |u| {
            u.title = Field::Value("Explore".into());
        }),
    ));
    state.update(replay_of(
        "c1",
        SessionUpdate::MessageChunk {
            kind: MessageKind::Agent,
            id: None,
            block: ContentBlock::Text("Replayed".into()),
        },
    ));
    state.update(session_event(SessionEvent::Loaded { id: "s1".into() }));

    open_in(&mut state, "c1");
    assert_eq!(trimmed(&state), ["Replayed"]);
}

// Scenario: subagents > Parent that opens again > New announcement after the resume
#[test]
fn a_new_announcement_after_the_resume_gives_the_state_and_the_cancel_permission() {
    let mut state = compact();
    cancellable(&mut state, "c1", "Explore");
    state.update(session_event(SessionEvent::LoadStarted { id: "s1".into() }));
    state.update(session_event(SessionEvent::Loaded { id: "s1".into() }));
    state.take_commands();

    announce(&mut state, "s1", "c1", |u| {
        u.state = child_state(ReportedState::Running, None);
        u.can_cancel = Field::Value(true);
    });
    assert_eq!(trimmed(&state), ["Explore  [●]", "Working"]);
    run(&mut state, "subagent.view");
    press(&mut state, "ctrl+x");

    assert_eq!(cancels(&state.take_commands()), ["c1"]);
}

// Scenario: subagents > Announcements in a replay > Replay of a running child
#[test]
fn a_replayed_announcement_gives_no_state_and_no_cancel_permission() {
    let mut state = compact();
    state.update(session_event(SessionEvent::LoadStarted { id: "s1".into() }));
    state.update(replay_of(
        "s1",
        announcement("c1", |u| {
            u.title = Field::Value("Explore".into());
            u.state = child_state(ReportedState::Running, None);
            u.can_cancel = Field::Value(true);
        }),
    ));

    assert_eq!(trimmed(&state), ["Explore  [?]"]);
    assert!(!state.sessions().get(&"c1".into()).unwrap().can_cancel);
}

// Scenario: subagents > Announcements in a replay > Announcement after the replay
#[test]
fn an_announcement_after_the_replay_gives_the_state() {
    let mut state = compact();
    state.update(session_event(SessionEvent::LoadStarted { id: "s1".into() }));
    state.update(replay_of(
        "s1",
        announcement("c1", |u| {
            u.title = Field::Value("Explore".into());
        }),
    ));
    state.update(session_event(SessionEvent::Loaded { id: "s1".into() }));

    announce(&mut state, "s1", "c1", |u| {
        u.state = child_state(ReportedState::Idle, None);
    });

    assert_eq!(trimmed(&state), ["Explore · 0 tool calls  [○]"]);
}

// Scenario: subagents > End of a child session with its parent > Parent closes
#[test]
fn a_parent_that_closes_takes_its_children_and_their_open_view_with_it() {
    let mut state = compact();
    state.update(opened("s2"));
    child(&mut state, "c1", "Explore", ReportedState::Idle);
    open_child_view(&mut state);
    assert_eq!(on_screen_id(&state), "c1");

    state.update(session_event(SessionEvent::Closed { id: "s1".into() }));

    assert!(!state.child_view_open());
    assert!(state.sessions().get(&"c1".into()).is_none());
}

// Scenario: subagents > End of a child session with its parent > Agent exits
#[test]
fn an_agent_exit_makes_a_running_child_unknown_and_stops_its_tool_calls() {
    let mut state = compact();
    cancellable(&mut state, "c1", "Explore");
    state.update(update_of(
        "c1",
        SessionUpdate::ToolCall(Box::new(ToolCallUpdate {
            id: "t1".into(),
            title: Field::Value("Read parser.rs".into()),
            status: Field::Value(ToolStatus::InProgress),
            ..ToolCallUpdate::default()
        })),
    ));
    open_child_view(&mut state);

    state.update(Event::Agent(AgentEvent::Failed(lott_core::AgentFailure {
        kind: lott_core::FailureKind::Exit(lott_core::ProcessEnd::Status(1)),
        error_output: Vec::new(),
    })));

    let c1 = state.sessions().get(&"c1".into()).unwrap();
    assert_eq!(
        state.sessions().mark(&"c1".into()),
        Some(SessionMark::Unknown)
    );
    assert!(!c1.can_cancel);
    let status = c1.timeline.items().iter().find_map(|item| match item {
        lott_core::model::Item::ToolCall(call) => Some(call.status),
        _ => None,
    });
    assert_eq!(status, Some(ToolStatus::Stopped));
    assert!(state.child_view_open());
    assert!(
        trimmed(&state)
            .iter()
            .any(|row| row.contains("Read parser.rs"))
    );
}

fn child_permission(state: &mut State, child: &str) {
    state.update(update_of(
        child,
        SessionUpdate::RequestWaiting(PendingRequest {
            id: "r1".into(),
            kind: RequestKind::Permission {
                tool_call: None,
                options: vec![
                    PermissionOption {
                        id: "allow".into(),
                        name: "Allow".into(),
                        kind: OptionKind::AllowOnce,
                    },
                    PermissionOption {
                        id: "deny".into(),
                        name: "Deny".into(),
                        kind: OptionKind::RejectOnce,
                    },
                ],
                details: None,
            },
        }),
    ));
}

fn answers(commands: &[ModelCommand]) -> Vec<Option<String>> {
    commands
        .iter()
        .filter_map(|command| match command {
            ModelCommand::AnswerPermission { option, .. } => Some(option.clone()),
            _ => None,
        })
        .collect()
}

// Scenario: subagents > Requests of a child session > Permission request of a child
#[test]
fn a_permission_request_of_a_child_opens_the_dialog_of_the_root_session() {
    let mut state = compact();
    child(&mut state, "c1", "Explore", ReportedState::Running);

    child_permission(&mut state, "c1");

    let lines = state.permission_layout().expect("the dialog shows").lines();
    assert_eq!(lines[0], "Subagent Explore");
    assert!(lines.iter().any(|line| line.contains("y  Allow")));
    assert!(lines.iter().any(|line| line.contains("n  Deny")));
    assert_eq!(
        state.focus(),
        lott_core::shell::Focus::Dialog(lott_core::shell::Dialog::Permission)
    );
}

// Scenario: subagents > Requests of a child session > Answer for a child
#[test]
fn the_choice_of_the_user_answers_the_request_of_the_child() {
    let mut state = compact();
    child(&mut state, "c1", "Explore", ReportedState::Running);
    child_permission(&mut state, "c1");
    state.take_commands();

    press_later(&mut state, "enter");

    assert_eq!(answers(&state.take_commands()), [Some("allow".to_owned())]);
}

#[test]
fn the_dialog_of_a_child_request_also_shows_in_a_child_view() {
    let mut state = compact();
    child(&mut state, "c1", "Explore", ReportedState::Running);
    open_child_view(&mut state);

    child_permission(&mut state, "c1");

    assert!(state.permission_layout().is_some());
    press_later(&mut state, "down");
    state.take_commands();
    press_later(&mut state, "enter");
    assert_eq!(answers(&state.take_commands()), [Some("deny".to_owned())]);
}

// Scenario: subagents > Requests of a child session > Root session that is not visible
#[test]
fn no_dialog_shows_for_the_request_of_a_session_that_is_not_visible() {
    let mut state = compact();
    state.update(opened("s2"));
    child(&mut state, "c1", "Explore", ReportedState::Running);
    child_permission(&mut state, "c1");
    state.update(Event::Run(action::action("session.next").unwrap()));

    assert_eq!(state.visible().unwrap().id.0, "s2");
    assert!(state.permission_layout().is_none());
    assert_eq!(state.focus(), lott_core::shell::Focus::Composer);
    assert_eq!(
        state.sessions().mark(&"s1".into()),
        Some(SessionMark::NeedsUser)
    );
}

// Scenario: subagents > Interrupt of a parent > Child reports the cancel
#[test]
fn the_cancel_of_a_child_closes_the_request_and_the_dialog() {
    let mut state = compact();
    child(&mut state, "c1", "Explore", ReportedState::Running);
    child_permission(&mut state, "c1");
    assert!(state.permission_layout().is_some());

    // The adapter answers with `cancelled` and ends the request.
    state.update(update_of("c1", SessionUpdate::RequestEnded("r1".into())));

    assert!(state.permission_layout().is_none());
    assert_eq!(state.focus(), lott_core::shell::Focus::Composer);
}

// Scenario: subagents > Transcript actions in a child view > Copy in a child view
#[test]
fn alt_c_in_a_child_view_copies_the_last_agent_message_of_the_child() {
    let mut state = compact();
    child(&mut state, "c1", "Explore", ReportedState::Idle);
    agent_text(&mut state, "s1", "Parent text");
    agent_text(&mut state, "c1", "Found 3 files");
    open_child_view(&mut state);

    press(&mut state, "alt+c");

    let copy = state.take_copy().expect("a copy request");
    assert_eq!(copy.text, "Found 3 files");
}

fn viewer_status(state: &State) -> String {
    state.viewer_frame(80, 20).expect("a viewer frame").status
}

// Requirement "Transcript actions in a child view": the search action. The spec has no scenario for it.
#[test]
fn the_search_of_the_viewer_in_a_child_view_runs_on_the_items_of_the_child() {
    let mut state = compact();
    child(&mut state, "c1", "Explore", ReportedState::Idle);
    agent_text(&mut state, "s1", "needle in the parent");
    agent_text(&mut state, "c1", "A needle in the child");
    open_child_view(&mut state);

    press(&mut state, "f3");
    press(&mut state, "/");
    type_text(&mut state, "needle");
    press(&mut state, "enter");

    assert_eq!(state.viewer_cursor(), Some(0));
    assert_eq!(viewer_status(&state), "/needle 1/1");
}

// Requirement "Transcript actions in a child view": the detail action. The spec has no scenario for it.
#[test]
fn the_detail_toggle_in_a_child_view_changes_the_detail_of_the_child_only() {
    let mut settings = Settings::default();
    settings.transcript.detail = Detail::Compact;
    settings.transcript.thoughts = lott_core::settings::Thoughts::Folded;
    settings.ui.animations = false;
    let mut state = State::new(settings, Vec::new());
    state.update(opened("s1"));
    child(&mut state, "c1", "Explore", ReportedState::Idle);
    for session in ["s1", "c1"] {
        state.update(update_of(
            session,
            SessionUpdate::MessageChunk {
                kind: MessageKind::Thought,
                id: None,
                block: ContentBlock::Text("first line\nhidden second line".into()),
            },
        ));
    }
    open_child_view(&mut state);
    assert!(!lines(&state).join("\n").contains("hidden second line"));

    run(&mut state, "transcript.detail_toggle");

    assert_eq!(state.footer_message(), Some("Full detail"));
    assert!(lines(&state).join("\n").contains("hidden second line"));
    press(&mut state, "esc");
    assert!(!lines(&state).join("\n").contains("hidden second line"));
}

// Requirement "Transcript actions in a child view": the scroll action. The spec has no scenario for it.
#[test]
fn the_scroll_actions_in_a_child_view_scroll_the_child_only() {
    let mut state = compact();
    child(&mut state, "c1", "Explore", ReportedState::Idle);
    let long: Vec<String> = (0..200).map(|n| format!("line {n}")).collect();
    agent_text(&mut state, "c1", &long.join("\n\n"));
    agent_text(&mut state, "s1", &long.join("\n\n"));
    open_child_view(&mut state);
    let before = trimmed(&state);

    run(&mut state, "transcript.top");

    assert_ne!(trimmed(&state), before);
    assert_eq!(trimmed(&state)[0], "line 0");
    run(&mut state, "transcript.bottom");
    assert_eq!(trimmed(&state), before);
    // The parent did not scroll: after the child view closes it still follows its end.
    press(&mut state, "esc");
    assert_eq!(trimmed(&state), before);
}

// Requirement "Transcript actions in a child view": the export action. The spec has no scenario for it.
#[test]
fn the_export_in_a_child_view_writes_the_timeline_of_the_child() {
    let mut state = compact();
    child(&mut state, "c1", "Explore", ReportedState::Idle);
    agent_text(&mut state, "s1", "Parent text");
    agent_text(&mut state, "c1", "Child text");
    open_child_view(&mut state);

    run(&mut state, "transcript.export");

    let request = state.take_export_request().expect("an export request");
    assert_eq!(request.session_id, "c1");
    assert!(request.text.contains("Child text"), "{}", request.text);
    assert!(!request.text.contains("Parent text"), "{}", request.text);
}

// Scenario: subagents > Duration of a subagent > Running child
#[test]
fn a_working_child_of_an_idle_parent_ticks_each_second() {
    let mut settings = Settings::default();
    settings.ui.animations = false;
    let mut state = State::new(settings, Vec::new());
    let base = std::time::Instant::now();
    state.update_at(opened("s1"), base);
    state.update_at(
        update_of(
            "s1",
            announcement("c1", |u| {
                u.state = child_state(ReportedState::Running, None)
            }),
        ),
        base,
    );
    let deadline = state
        .deadline()
        .expect("a tick for the duration of the child");
    assert!(
        deadline <= base + std::time::Duration::from_secs(1),
        "{deadline:?}"
    );
}
