//! Wire tests of the `sessions` capability in ACP v1 and ACP v2:
//! `session/list` parameters (`cwd`, `cursor`), responses, errors and
//! `session_info_update` timestamps.

use std::path::PathBuf;
use std::time::{Duration, UNIX_EPOCH};

use crate::common::{Machine, Output, Version};
use lott_core::model::{Field, SessionEvent, SessionUpdate};
use lott_core::{AgentEvent, ModelCommand};
use serde_json::{Value, json};

fn connected_machine(version: Version, list: bool) -> Machine {
    let capabilities = if list {
        json!({ "list": {} })
    } else {
        json!({})
    };
    connected_machine_with(version, capabilities)
}

fn connected_machine_with(version: Version, session_capabilities: Value) -> Machine {
    let mut machine = Machine::new(version, "fake");
    let _ = machine.start();
    let capabilities = json!({ "sessionCapabilities": session_capabilities });
    let response = json!({
        "jsonrpc": "2.0",
        "id": 1,
        "result": {
            "protocolVersion": 1,
            "agentCapabilities": capabilities,
            "authMethods": [],
            "agentInfo": { "name": "fake", "version": "0.0.0" }
        }
    });
    let _ = machine.receive(&response.to_string());
    machine
}

fn sent_json(outputs: Vec<Output>) -> Vec<Value> {
    outputs
        .into_iter()
        .filter_map(|out| match out {
            Output::Line(line) => Some(serde_json::from_str(&line).expect("valid json")),
            _ => None,
        })
        .collect()
}

fn events(outputs: Vec<Output>) -> Vec<AgentEvent> {
    outputs
        .into_iter()
        .filter_map(|out| match out {
            Output::Event(event) => Some(event),
            _ => None,
        })
        .collect()
}

fn list_sessions_sends_cwd_and_cursor_when_given(version: Version) {
    let mut machine = connected_machine(version, true);

    let first = sent_json(machine.command(ModelCommand::ListSessions {
        cwd: Some(PathBuf::from("/work/app")),
        cursor: None,
        archived: false,
    }));
    assert_eq!(first.len(), 1);
    assert_eq!(first[0]["method"], "session/list");
    assert_eq!(first[0]["params"], json!({ "cwd": "/work/app" }));

    let second = sent_json(machine.command(ModelCommand::ListSessions {
        cwd: None,
        cursor: Some("c2".into()),
        archived: false,
    }));
    assert_eq!(second.len(), 1);
    assert_eq!(second[0]["method"], "session/list");
    assert_eq!(second[0]["params"], json!({ "cursor": "c2" }));
}

// Scenario: sessions > Archived scope > Open the scope
fn the_archived_filter_goes_with_each_page_of_one_list(version: Version) {
    let mut machine = connected_machine_with(version, json!({ "list": {}, "archive": {} }));
    let first = sent_json(machine.command(ModelCommand::ListSessions {
        cwd: None,
        cursor: None,
        archived: true,
    }));
    assert_eq!(first[0]["params"], json!({ "archived": "only" }));
    let next = sent_json(machine.command(ModelCommand::ListSessions {
        cwd: None,
        cursor: Some("c2".into()),
        archived: true,
    }));
    assert_eq!(
        next[0]["params"],
        json!({ "archived": "only", "cursor": "c2" })
    );
}

// Scenario: sessions > Archive without the capability > Tab without the capability
fn the_archived_filter_needs_the_capability(version: Version) {
    let mut machine = connected_machine_with(version, json!({ "list": {} }));
    let sent = sent_json(machine.command(ModelCommand::ListSessions {
        cwd: None,
        cursor: None,
        archived: true,
    }));
    assert_eq!(sent[0]["params"], json!({}));
}

fn list_sessions_error_emits_session_list_failed(version: Version) {
    let mut machine = connected_machine(version, true);
    let sent = sent_json(machine.command(ModelCommand::ListSessions {
        cwd: Some(PathBuf::from("/work/app")),
        cursor: Some("c2".into()),
        archived: false,
    }));
    let id = sent[0]["id"].clone();

    let response = json!({
        "jsonrpc": "2.0",
        "id": id,
        "error": { "code": -32603, "message": "boom" }
    });
    let evts = events(machine.receive(&response.to_string()));

    assert_eq!(
        evts,
        [AgentEvent::SessionListFailed("Error -32603: boom".into())]
    );
}

fn stale_list_sessions_response_is_ignored_after_a_newer_request(version: Version) {
    let mut machine = connected_machine(version, true);
    let first = sent_json(machine.command(ModelCommand::ListSessions {
        cwd: Some(PathBuf::from("/work/app")),
        cursor: None,
        archived: false,
    }));
    let second = sent_json(machine.command(ModelCommand::ListSessions {
        cwd: None,
        cursor: None,
        archived: false,
    }));

    // Reply to the first (stale) request after the second was sent.
    let stale = json!({
        "jsonrpc": "2.0",
        "id": first[0]["id"],
        "result": { "sessions": [{ "sessionId": "old", "cwd": "/work/app" }] }
    });
    assert!(events(machine.receive(&stale.to_string())).is_empty());

    // Reply to the second (current) request arrives and is delivered.
    let current = json!({
        "jsonrpc": "2.0",
        "id": second[0]["id"],
        "result": { "sessions": [{ "sessionId": "new", "cwd": "/work/other" }] }
    });
    let evts = events(machine.receive(&current.to_string()));
    assert_eq!(evts.len(), 1);
    match &evts[0] {
        AgentEvent::SessionList { sessions, .. } => {
            assert_eq!(sessions.len(), 1);
            assert_eq!(sessions[0].id.0, "new");
        }
        other => panic!("unexpected event: {other:?}"),
    }
}

// Scenario: sessions > Time of the last activity > Time that is not valid
fn invalid_updated_at_in_session_info_update_keeps_the_field(version: Version) {
    let mut machine = connected_machine(version, false);
    let sent = sent_json(machine.command(ModelCommand::NewSession {
        local: lott_core::model::LocalId(1),
        cwd: PathBuf::from("/work/app"),
        additional_directories: Vec::new(),
    }));
    let _ = machine.receive(
        &json!({
            "jsonrpc": "2.0",
            "id": sent[0]["id"],
            "result": { "sessionId": "s1" }
        })
        .to_string(),
    );

    let update = json!({
        "jsonrpc": "2.0",
        "method": "session/update",
        "params": {
            "sessionId": "s1",
            "update": {
                "sessionUpdate": "session_info_update",
                "updatedAt": "yesterday"
            }
        }
    });
    let evts = events(machine.receive(&update.to_string()));
    assert_eq!(evts.len(), 1);
    match &evts[0] {
        AgentEvent::Session(SessionEvent::Update {
            update: SessionUpdate::Info { updated_at, .. },
            ..
        }) => {
            assert_eq!(*updated_at, Field::Keep);
        }
        other => panic!("unexpected event: {other:?}"),
    }

    // Valid RFC 3339 timestamp parses cleanly.
    let valid = json!({
        "jsonrpc": "2.0",
        "method": "session/update",
        "params": {
            "sessionId": "s1",
            "update": {
                "sessionUpdate": "session_info_update",
                "updatedAt": "2026-12-06T09:00:00Z"
            }
        }
    });
    let evts = events(machine.receive(&valid.to_string()));
    match &evts[0] {
        AgentEvent::Session(SessionEvent::Update {
            update: SessionUpdate::Info { updated_at, .. },
            ..
        }) => {
            // 2026-12-06T09:00:00Z = 1796547600 seconds since UNIX_EPOCH.
            assert_eq!(
                *updated_at,
                Field::Value(UNIX_EPOCH + Duration::from_secs(1_796_547_600))
            );
        }
        other => panic!("unexpected event: {other:?}"),
    }
}

in_both_versions!(
    list_sessions_sends_cwd_and_cursor_when_given,
    the_archived_filter_goes_with_each_page_of_one_list,
    the_archived_filter_needs_the_capability,
    list_sessions_error_emits_session_list_failed,
    stale_list_sessions_response_is_ignored_after_a_newer_request,
    invalid_updated_at_in_session_info_update_keeps_the_field,
);

// The session operations: the machine and the state in one loop. The keys
// go to the state, its commands go to the machine, and the lines of the
// agent go to the machine.

mod operations {
    use std::path::PathBuf;
    use std::time::{Duration, SystemTime};

    use crate::common::{Machine, Output, Version};
    use lott_core::model::{Item, MessageKind, NoteKind, Session, ToolStatus};
    use lott_core::shell::{Dialog, Focus, Overlay};
    use lott_core::{
        AgentEvent, AgentFailure, EARLIER_HIDDEN, Event, FailureKind, INDEX_LIMIT, Key, ProcessEnd,
        SelectedAgent, SessionEntry, SessionIndex, SessionListRow, Settings, State, action,
    };
    use lott_fake_agent::{
        agent_message_chunk, initialize_result_with, session_capabilities, session_info_update,
        tool_call, user_message_chunk,
    };
    use serde_json::{Value, json};

    const AGENT: &str = "fake";

    struct Loop {
        machine: Machine,
        state: State,
        lines: Vec<Value>,
        events: Vec<AgentEvent>,
    }

    impl Loop {
        /// A connected agent with `capabilities` in `/work/app`, and the
        /// unanswered `session/new` of the run.
        fn connect(version: Version, capabilities: Value) -> Self {
            Self::connect_with(version, capabilities, |_| {})
        }

        fn connect_with(
            version: Version,
            capabilities: Value,
            setup: impl FnOnce(&mut State),
        ) -> Self {
            Self::with_state(version, State::default(), capabilities, setup)
        }

        fn with_state(
            version: Version,
            mut state: State,
            capabilities: Value,
            setup: impl FnOnce(&mut State),
        ) -> Self {
            state.set_directory(PathBuf::from("/work/app"));
            state.set_selected_agent(SelectedAgent::Program {
                identity: AGENT.into(),
            });
            setup(&mut state);
            let mut machine = Machine::new(version, "fake-agent");
            let start = machine.start();
            let mut run = Loop {
                machine,
                state,
                lines: Vec::new(),
                events: Vec::new(),
            };
            run.absorb(start);
            run.respond(1, initialize_result_with(capabilities));
            run
        }

        /// A connected agent with the ready session `s1`.
        fn session(version: Version, capabilities: Value) -> Self {
            let mut run = Self::connect(version, capabilities);
            run.ready("s1");
            run
        }

        fn absorb(&mut self, outputs: Vec<Output>) {
            for output in outputs {
                match output {
                    Output::Line(line) => self.lines.push(serde_json::from_str(&line).unwrap()),
                    Output::Event(event) => {
                        self.events.push(event.clone());
                        self.state.update(Event::Agent(event));
                    }
                    Output::Ignored(_) => {}
                    Output::HandshakeFailed(cause) => panic!("the handshake failed: {cause}"),
                }
            }
            for command in self.state.take_commands() {
                let outputs = self.machine.command(command);
                self.absorb(outputs);
            }
        }

        fn line(&mut self, line: &str) {
            let outputs = self.machine.receive(line);
            self.absorb(outputs);
        }

        fn respond(&mut self, id: u64, result: Value) {
            self.line(&json!({ "jsonrpc": "2.0", "id": id, "result": result }).to_string());
        }

        fn respond_error(&mut self, id: u64, code: i64, message: &str) {
            let error = json!({ "code": code, "message": message });
            self.line(&json!({ "jsonrpc": "2.0", "id": id, "error": error }).to_string());
        }

        /// Answer the last request with `method`.
        fn answer(&mut self, method: &str, result: Value) {
            let id = self.id_of(method);
            self.respond(id, result);
        }

        fn answer_error(&mut self, method: &str, code: i64, message: &str) {
            let id = self.id_of(method);
            self.respond_error(id, code, message);
        }

        /// Answer the last `session/new` or `session/fork` with `id`.
        fn ready(&mut self, id: &str) {
            let method = ["session/new", "session/fork"]
                .into_iter()
                .filter_map(|m| self.sent(m).last().map(|v| (v["id"].as_u64(), m)))
                .max()
                .map(|(_, m)| m)
                .expect("a setup request");
            self.answer(method, json!({ "sessionId": id }));
        }

        /// The last request that opens a stored session: `session/load` or
        /// `session/resume`.
        fn open_request(&self) -> &'static str {
            ["session/load", "session/resume"]
                .into_iter()
                .filter_map(|m| self.sent(m).last().map(|v| (v["id"].as_u64(), m)))
                .max()
                .map(|(_, m)| m)
                .expect("an open request")
        }

        /// Run `session.close`. Give the result to the `session/close` that
        /// it sends, if it sends one.
        fn close(&mut self) {
            let count = self.sent("session/close").len();
            self.run("session.close");
            if self.sent("session/close").len() > count {
                self.answer("session/close", json!({}));
            }
        }

        fn press(&mut self, name: &str) {
            let key = Key::parse(name).expect("a key name");
            self.state.update(Event::Key(key));
            self.absorb(Vec::new());
        }

        fn type_text(&mut self, text: &str) {
            for c in text.chars() {
                let name = if c == ' ' {
                    "space".to_owned()
                } else {
                    c.to_string()
                };
                self.press(&name);
            }
        }

        fn run(&mut self, id: &str) {
            let action = action::action(id).expect("the action exists");
            self.state.update(Event::Run(action));
            self.absorb(Vec::new());
        }

        fn exit_agent(&mut self) {
            self.state
                .update(Event::Agent(AgentEvent::Failed(AgentFailure {
                    kind: FailureKind::Exit(ProcessEnd::Status(1)),
                    error_output: Vec::new(),
                })));
        }

        fn sent(&self, method: &str) -> Vec<&Value> {
            self.lines
                .iter()
                .filter(|m| m["method"] == method)
                .collect()
        }

        fn last(&self, method: &str) -> &Value {
            self.sent(method)
                .last()
                .copied()
                .unwrap_or_else(|| panic!("lott sent {method}"))
        }

        fn id_of(&self, method: &str) -> u64 {
            self.last(method)["id"].as_u64().expect("an ID")
        }

        fn get(&self, id: &str) -> &Session {
            self.state
                .sessions()
                .get(&id.into())
                .unwrap_or_else(|| panic!("the session {id} exists"))
        }

        fn live(&self) -> Vec<String> {
            self.state
                .sessions()
                .live()
                .map(|s| s.id.0.clone())
                .collect()
        }

        fn visible(&self) -> String {
            self.state
                .visible()
                .expect("a visible session")
                .id
                .0
                .clone()
        }

        fn footer(&self) -> Option<&str> {
            self.state.footer_message()
        }

        /// The rows of the open session list, as their session IDs or texts.
        fn rows(&self) -> Vec<String> {
            let view = self.state.session_list().expect("the session list is open");
            view.rows
                .iter()
                .map(|row| match row {
                    SessionListRow::Live { id, .. } | SessionListRow::Stored { id, .. } => {
                        id.0.clone()
                    }
                    SessionListRow::Loading => "Loading".into(),
                    SessionListRow::Error(text) => text.clone(),
                    SessionListRow::Disconnected => "Disconnected".into(),
                    SessionListRow::Empty => "No sessions".into(),
                })
                .collect()
        }

        /// The title of the row of `id` in the open session list.
        fn row_title(&self, id: &str) -> String {
            let view = self.state.session_list().expect("the session list is open");
            view.rows
                .iter()
                .find_map(|row| match row {
                    SessionListRow::Live { id: i, title, .. }
                    | SessionListRow::Stored { id: i, title, .. }
                        if i.0 == id =>
                    {
                        Some(title.clone())
                    }
                    _ => None,
                })
                .unwrap_or_else(|| panic!("a row for {id}"))
        }

        /// Open the session list, answer its `session/list` with `sessions`
        /// when the agent can list, and select the row of `id`.
        fn list_and_select(&mut self, sessions: Value, id: &str) {
            self.press("f2");
            if !self.sent("session/list").is_empty() {
                self.answer("session/list", json!({ "sessions": sessions }));
            }
            self.select(id);
        }

        fn select(&mut self, id: &str) {
            let index = self
                .rows()
                .iter()
                .position(|row| row == id)
                .unwrap_or_else(|| panic!("a row for {id}: {:?}", self.rows()));
            self.press("home");
            for _ in 0..index {
                self.press("down");
            }
        }

        fn notes(&self, id: &str) -> Vec<String> {
            self.get(id)
                .timeline
                .items()
                .iter()
                .filter_map(|item| match item {
                    Item::Note(note) => Some(note.text.clone()),
                    _ => None,
                })
                .collect()
        }

        /// The texts of the messages and the notes of `id`, in order.
        fn texts(&self, id: &str) -> Vec<String> {
            self.get(id)
                .timeline
                .items()
                .iter()
                .filter_map(|item| match item {
                    Item::Note(note) => Some(note.text.clone()),
                    Item::Message(message) => Some(
                        message
                            .content
                            .iter()
                            .filter_map(|block| match block {
                                lott_core::model::ContentBlock::Text(text) => Some(text.as_str()),
                                _ => None,
                            })
                            .collect(),
                    ),
                    _ => None,
                })
                .collect()
        }

        fn entries(&self) -> Vec<(String, PathBuf)> {
            self.state
                .session_index()
                .entries()
                .iter()
                .map(|e| (e.id.0.clone(), e.cwd.clone()))
                .collect()
        }
    }

    fn stored(id: &str, cwd: &str) -> Value {
        json!({ "sessionId": id, "cwd": cwd, "title": format!("Title {id}") })
    }

    fn entry(agent: &str, id: &str, cwd: &str, age: u64) -> SessionEntry {
        SessionEntry {
            agent: agent.into(),
            id: id.into(),
            cwd: cwd.into(),
            title: Some(format!("Title {id}")),
            updated_at: SystemTime::now() - Duration::from_secs(age),
            first_prompt: None,
            messages: None,
        }
    }

    fn with_index(entries: Vec<SessionEntry>) -> impl FnOnce(&mut State) {
        move |state| state.load_session_index(SessionIndex::new(entries))
    }

    fn with_dirs(state: &mut State) {
        state.set_additional_directories(vec![PathBuf::from("/work/lib")]);
    }

    fn max_live(limit: u32) -> State {
        let mut settings = Settings::default();
        settings.sessions.max_live = limit;
        State::new(settings, Vec::new())
    }

    /// A ready `s1`, and a list with the stored session `s9` of `/work/other` selected.
    fn stored_selected(version: Version, capabilities: Value) -> Loop {
        let mut run = Loop::session(version, capabilities);
        run.list_and_select(json!([stored("s9", "/work/other")]), "s9");
        run
    }

    fn can(keys: &[&str]) -> Value {
        session_capabilities(false, keys)
    }

    // Additional directories

    // Scenario: sessions > Additional directories > Agent takes more directories
    fn the_session_request_has_the_additional_directories(version: Version) {
        let run = Loop::connect_with(version, can(&["additionalDirectories"]), with_dirs);
        assert_eq!(
            run.last("session/new")["params"]["additionalDirectories"],
            json!(["/work/lib"])
        );
    }

    // Scenario: sessions > Additional directories > Agent takes no more directories
    fn an_agent_without_more_directories_gets_no_field_and_a_note(version: Version) {
        let mut run = Loop::connect_with(version, json!({}), with_dirs);
        let params = &run.last("session/new")["params"];
        assert!(params.get("additionalDirectories").is_none(), "{params}");
        run.ready("s1");
        assert_eq!(
            run.notes("s1"),
            ["The agent does not take more directories"]
        );
        // A second session gets no second note.
        run.press("ctrl+n");
        run.ready("s2");
        assert!(run.notes("s2").is_empty());
    }

    // Scenario: sessions > Additional directories > Stored session gets the same directories
    // Only v1: the scenario names `session/load` (acp-v2 > Methods that version 2 does not have).
    #[test]
    fn a_stored_session_opens_with_the_additional_directories() {
        let mut run = Loop::connect_with(
            Version::V1,
            session_capabilities(true, &["list", "additionalDirectories"]),
            with_dirs,
        );
        run.ready("s1");
        run.list_and_select(json!([stored("s9", "/work/other")]), "s9");
        run.press("enter");
        assert_eq!(
            run.last("session/load")["params"]["additionalDirectories"],
            json!(["/work/lib"])
        );
    }

    // Live session limit

    // Scenario: sessions > Live session limit > Open a stored session at the limit
    // Only v1: the scenario names `session/load` (acp-v2 > Methods that version 2 does not have).
    #[test]
    fn a_stored_session_does_not_open_at_the_limit() {
        let mut run = Loop::with_state(
            Version::V1,
            max_live(1),
            session_capabilities(true, &["list"]),
            |_| {},
        );
        run.ready("s1");
        run.list_and_select(json!([stored("s9", "/work/other")]), "s9");
        run.press("enter");
        assert!(run.sent("session/load").is_empty());
        assert_eq!(run.footer(), Some("Close a session first (1 live session)"));
        assert_eq!(run.state.focus(), Focus::Overlay(Overlay::SessionList));
    }

    // Local session index

    // Scenario: sessions > Local session index > New session is in the index
    fn a_new_session_is_in_the_index(version: Version) {
        let run = Loop::session(version, json!({}));
        assert_eq!(run.entries(), [("s1".into(), PathBuf::from("/work/app"))]);
        assert_eq!(run.state.session_index().entries()[0].agent, AGENT);
    }

    // Scenario: sessions > Local session index > Index is full
    fn a_full_index_drops_the_oldest_entry(version: Version) {
        let entries = (0..INDEX_LIMIT as u64)
            .map(|n| entry(AGENT, &format!("old{n}"), "/work/app", 1000 + n))
            .collect();
        let mut run = Loop::connect_with(version, json!({}), with_index(entries));
        let oldest = format!("old{}", INDEX_LIMIT - 1);
        assert!(run.entries().iter().any(|(id, _)| *id == oldest));

        run.ready("s1");

        let ids: Vec<String> = run.entries().into_iter().map(|(id, _)| id).collect();
        assert_eq!(ids.len(), INDEX_LIMIT);
        assert!(!ids.contains(&oldest));
        assert!(ids.contains(&"s1".to_owned()));
    }

    // A cleared title is `null` in the index: an entry keeps no old title.
    fn a_cleared_title_is_null_in_the_index(version: Version) {
        let mut run = Loop::session(version, json!({}));
        run.line(&session_info_update("s1", Some(Some("Port race")), None));
        assert_eq!(
            run.state.session_index().entries()[0].title.as_deref(),
            Some("Port race")
        );
        run.line(&session_info_update("s1", Some(None), None));
        assert_eq!(run.state.session_index().entries()[0].title, None);
    }

    // An opened stored session keeps the title of its row until the agent
    // changes it.
    fn an_opened_session_has_the_title_of_its_row(version: Version) {
        let mut run = stored_selected(version, session_capabilities(true, &["list"]));
        run.press("enter");
        run.answer(run.open_request(), json!({}));
        assert_eq!(run.get("s9").title.as_deref(), Some("Title s9"));
        let entry = run
            .state
            .session_index()
            .entries()
            .iter()
            .find(|e| e.id.0 == "s9")
            .expect("an entry for s9");
        assert_eq!(entry.title.as_deref(), Some("Title s9"));
    }

    // Stored sessions from the local index

    // Scenario: sessions > Stored sessions from the local index > Agent without a list
    // Only v1: a v2 agent with sessions can always list them
    // (acp-v2 > Capabilities of version 2).
    #[test]
    fn an_agent_without_a_list_shows_the_index() {
        let entries = vec![entry(AGENT, "s5", "/work/app", 60)];
        let mut run = Loop::connect_with(Version::V1, json!({}), with_index(entries));
        run.ready("s1");
        run.press("f2");
        assert!(run.rows().contains(&"s5".to_owned()), "{:?}", run.rows());
        assert!(run.sent("session/list").is_empty());
    }

    // Scenario: sessions > Stored sessions from the local index > Entry of a different agent
    // Only v1: a v2 agent with sessions can always list them, so the
    // index gives no rows (acp-v2 > Capabilities of version 2).
    #[test]
    fn an_entry_of_a_different_agent_does_not_show() {
        let entries = vec![
            entry("other-agent", "s6", "/work/app", 60),
            entry(AGENT, "s5", "/work/app", 60),
        ];
        let mut run = Loop::connect_with(Version::V1, json!({}), with_index(entries));
        run.ready("s1");
        run.press("f2");
        run.press("tab");
        assert!(run.rows().contains(&"s5".to_owned()));
        assert!(!run.rows().contains(&"s6".to_owned()));
    }

    // Scenario: sessions > Stored sessions from the local index > Agent with a list
    fn an_agent_with_a_list_hides_the_index(version: Version) {
        let entries = vec![entry(AGENT, "s5", "/work/app", 60)];
        let mut run = Loop::connect_with(version, can(&["list"]), with_index(entries));
        run.ready("s1");
        run.press("f2");
        run.answer("session/list", json!({ "sessions": [] }));
        assert_eq!(run.rows(), ["s1"]);
    }

    // Open a stored session

    // Scenario: sessions > Open a stored session > Agent can load
    // Only v1: the scenario names `session/load` and a v1 agent.
    #[test]
    fn a_stored_session_opens_with_load_in_its_directory() {
        let mut run = stored_selected(Version::V1, session_capabilities(true, &["list", "resume"]));
        run.press("enter");
        let params = &run.last("session/load")["params"];
        assert_eq!(params["sessionId"], "s9");
        assert_eq!(params["cwd"], "/work/other");
        assert!(run.sent("session/resume").is_empty());
    }

    // Scenario: sessions > Open a stored session > Agent can only resume
    // Only v1: the scenario is for a v1 agent. A v2 resume has a replay
    // (acp-v2 > Open a stored session with a replay).
    #[test]
    fn a_stored_session_opens_with_resume_without_load() {
        let mut run = stored_selected(Version::V1, can(&["list", "resume"]));
        run.press("enter");
        assert_eq!(run.last("session/resume")["params"]["sessionId"], "s9");
    }

    // Scenario: sessions > Open a stored session > Agent can do neither
    // Only v1: a v2 agent with sessions can always resume them
    // (acp-v2 > Capabilities of version 2).
    #[test]
    fn a_stored_session_does_not_open_without_load_or_resume() {
        let mut run = stored_selected(Version::V1, can(&["list"]));
        let count = run.lines.len();
        run.press("enter");
        assert_eq!(run.lines.len(), count, "lott sends no request");
        assert_eq!(run.footer(), Some("The agent cannot open stored sessions"));
    }

    // Loading session

    // Scenario: sessions > Loading session > Replay ends
    // Only v1: the scenario names `session/load` (acp-v2 > Methods that version 2 does not have).
    #[test]
    fn the_replay_is_the_timeline_at_the_response() {
        let mut run = stored_selected(Version::V1, session_capabilities(true, &["list"]));
        run.press("enter");
        assert_eq!(run.state.focus(), Focus::Composer, "the list closed");
        assert_eq!(run.visible(), "s9");
        assert!(run.state.visible().unwrap().is_loading());
        run.line(&user_message_chunk("s9", "hi"));
        run.line(&agent_message_chunk("s9", "hello"));
        run.answer("session/load", json!({}));

        assert_eq!(run.texts("s9"), ["hi", "hello"]);
        let session = run.get("s9");
        assert!(!session.is_loading());
        assert!(session.is_following(), "the end shows");
        // The replay raises no unread flag and no notification.
        assert!(!session.unread);
        assert!(session.last_activity.is_none());
    }

    // Resume without history

    // Scenario: sessions > Resume without history > Stored session opened with resume
    // Only v1: the scenario is for a v1 agent. A v2 resume has a replay
    // (acp-v2 > Open a stored session with a replay).
    #[test]
    fn a_resumed_session_starts_with_a_note() {
        let mut run = stored_selected(Version::V1, can(&["list", "resume"]));
        run.press("enter");
        run.answer("session/resume", json!({}));
        let items = run.get("s9").timeline.items();
        match &items[0] {
            Item::Note(note) => assert_eq!(note.text, EARLIER_HIDDEN),
            other => panic!("a note first: {other:?}"),
        }
    }

    // Open failure

    // Scenario: sessions > Open failure > Agent does not know the session
    fn an_unknown_session_leaves_the_index_and_the_list(version: Version) {
        let entries = vec![entry(AGENT, "s9", "/work/app", 60)];
        let mut run =
            Loop::connect_with(version, json!({ "loadSession": true }), with_index(entries));
        run.ready("s1");
        run.list_and_select(json!([stored("s9", "/work/app")]), "s9");
        run.press("enter");
        run.answer_error(run.open_request(), -32002, "not found");

        assert_eq!(run.footer(), Some("The agent does not know this session"));
        assert!(!run.entries().iter().any(|(id, _)| id == "s9"));
        run.press("f2");
        assert!(!run.rows().contains(&"s9".to_owned()));
        assert_eq!(run.live(), ["s1"]);
    }

    // Scenario: sessions > Open failure > Other error
    fn an_open_error_shows_the_session_of_before(version: Version) {
        let mut run = stored_selected(version, session_capabilities(true, &["list"]));
        run.press("enter");
        assert_eq!(run.visible(), "s9");
        run.answer_error(run.open_request(), -32603, "boom");

        assert_eq!(run.footer(), Some("Error -32603: boom"));
        assert_eq!(run.visible(), "s1");
        assert_eq!(run.live(), ["s1"]);
    }

    // Open failure with a cut history

    // Scenario: sessions > Open failure with a cut history > Error in the middle of a replay
    fn an_error_in_the_replay_keeps_a_cut_history(version: Version) {
        let mut run = stored_selected(version, session_capabilities(true, &["list"]));
        run.press("enter");
        run.line(&agent_message_chunk("s9", "hello"));
        run.answer_error(run.open_request(), -32603, "boom");

        assert_eq!(run.texts("s9"), ["hello", "The history is not complete"]);
        assert_eq!(run.footer(), Some("Error -32603: boom"));
        assert!(run.live().contains(&"s9".to_owned()));
        run.type_text("next");
        run.press("enter");
        assert_eq!(run.footer(), Some("The session is disconnected"));
        assert!(run.sent("session/prompt").is_empty());
    }

    // Scenario: sessions > Open failure with a cut history > Agent exits in a replay
    fn an_exit_in_the_replay_keeps_a_cut_history(version: Version) {
        let mut run = stored_selected(version, session_capabilities(true, &["list"]));
        run.press("enter");
        run.line(&agent_message_chunk("s9", "hello"));
        run.exit_agent();

        assert!(run.live().contains(&"s9".to_owned()));
        assert_eq!(
            run.state.sessions().mark(&"s9".into()),
            Some(lott_core::SessionMark::Failed)
        );
        assert!(
            run.notes("s9")
                .contains(&"The history is not complete".to_owned())
        );
    }

    // Close a session

    // Scenario: sessions > Close a session > Close with the capability
    fn a_close_sends_session_close_and_the_result_ends_the_session(version: Version) {
        let mut run = Loop::session(version, can(&["close"]));
        run.press("ctrl+n");
        run.ready("s2");
        run.run("session.previous");
        assert_eq!(run.visible(), "s1");

        run.type_text("/close");
        run.press("enter");

        assert_eq!(
            run.last("session/close")["params"],
            json!({ "sessionId": "s1" })
        );
        assert!(
            run.live().contains(&"s1".to_owned()),
            "live until the result"
        );
        run.answer("session/close", json!({}));
        assert_eq!(run.live(), ["s2"]);
    }

    // Scenario: sessions > Close a session > Agent no longer has the session
    // Scenario: transcript > Note of a request error > Error with no footer message
    fn a_close_answered_with_not_found_ends_the_session(version: Version) {
        let mut run = Loop::session(version, can(&["close"]));
        run.run("session.close");
        run.answer_error("session/close", -32002, "gone");
        assert!(run.live().is_empty());
        assert_eq!(run.footer(), None);
    }

    // Scenario: sessions > Close a session > Close fails
    fn a_failed_close_keeps_the_session(version: Version) {
        let mut run = Loop::session(version, can(&["close"]));
        run.run("session.close");
        run.answer_error("session/close", -32603, "boom");
        assert_eq!(run.live(), ["s1"]);
        assert_eq!(run.footer(), Some("Error -32603: boom"));
        // The session names the failed request: its timeline gets the note.
        assert_eq!(run.texts("s1"), ["Error -32603: boom"]);
    }

    // Scenario: sessions > Close a session > Disconnected session
    fn a_disconnected_session_closes_with_no_request(version: Version) {
        let mut run = Loop::session(version, can(&["close"]));
        run.exit_agent();
        let count = run.lines.len();
        run.run("session.close");
        assert!(run.live().is_empty());
        assert_eq!(run.lines.len(), count, "lott sends nothing");
    }

    // Close without the capability

    fn busy(version: Version) -> Loop {
        let mut run = Loop::session(version, json!({}));
        run.type_text("work");
        run.press("enter");
        assert_eq!(run.sent("session/prompt").len(), 1);
        run
    }

    // Scenario: sessions > Close without the capability > Busy session
    // Only v1: a v2 agent with sessions can always close them
    // (acp-v2 > Capabilities of version 2).
    #[test]
    fn a_busy_session_gets_a_cancel_and_leaves_at_once() {
        let mut run = busy(Version::V1);
        run.run("session.close");
        run.press("y");
        assert_eq!(
            run.last("session/cancel")["params"],
            json!({ "sessionId": "s1" })
        );
        assert!(run.live().is_empty(), "before the answer");
    }

    // Scenario: sessions > Close without the capability > Idle session
    // Only v1: a v2 agent with sessions can always close them
    // (acp-v2 > Capabilities of version 2).
    #[test]
    fn an_idle_session_leaves_with_no_request() {
        let mut run = Loop::session(Version::V1, json!({}));
        let count = run.lines.len();
        run.run("session.close");
        assert_eq!(run.lines.len(), count);
        assert!(run.live().is_empty());
    }

    // Scenario: sessions > Close without the capability > Late update
    // Only v1: a v2 agent with sessions can always close them, so lott
    // drops no session (acp-v2 > Capabilities of version 2).
    #[test]
    fn an_update_after_the_drop_changes_no_timeline() {
        let mut run = Loop::session(Version::V1, json!({}));
        run.press("ctrl+n");
        run.ready("s2");
        run.run("session.close");
        assert_eq!(run.live(), ["s1"]);
        let before = run.get("s1").timeline.items().len();
        run.line(&agent_message_chunk("s2", "late"));
        assert_eq!(run.get("s1").timeline.items().len(), before);
        assert!(run.state.sessions().get(&"s2".into()).is_none());
        assert!(run.state.exit().is_none());
    }

    // Close confirmation

    // Scenario: sessions > Close confirmation > Busy session
    fn a_busy_session_asks_first(version: Version) {
        let mut run = busy(version);
        let count = run.lines.len();
        run.run("session.close");
        assert_eq!(run.state.focus(), Focus::Dialog(Dialog::Confirm));
        assert_eq!(
            run.state.confirmation_text(),
            Some("Close this session? It still works.")
        );
        assert_eq!(run.lines.len(), count, "nothing before the answer");
    }

    // Scenario: sessions > Close confirmation > Idle session with a queue
    fn a_queue_is_in_the_question(version: Version) {
        let mut run = busy(version);
        run.type_text("one");
        run.press("enter");
        run.type_text("two");
        run.press("enter");
        // A cancelled turn pauses the queue.
        run.answer("session/prompt", json!({ "stopReason": "cancelled" }));
        let session = run.get("s1");
        assert_eq!(session.activity(), lott_core::model::Activity::Idle);
        assert_eq!(session.queue.len(), 2, "two queued prompts");
        run.run("session.close");
        assert_eq!(
            run.state.confirmation_text(),
            Some("Close this session? 2 queued prompts are lost.")
        );
    }

    // Scenario: sessions > Close confirmation > Idle session with no queue
    fn an_idle_session_with_no_queue_closes_at_once(version: Version) {
        let mut run = Loop::session(version, can(&["close"]));
        run.run("session.close");
        assert_eq!(run.state.confirmation_text(), None);
        assert_eq!(run.state.focus(), Focus::Composer);
        assert_eq!(run.sent("session/close").len(), 1);
    }

    // Scenario: sessions > Close confirmation > User answers no
    fn no_keeps_the_session(version: Version) {
        let mut run = busy(version);
        run.run("session.close");
        run.press("n");
        assert_eq!(run.live(), ["s1"]);
        assert!(run.sent("session/close").is_empty());
        assert!(run.sent("session/cancel").is_empty());
        assert_eq!(run.state.focus(), Focus::Composer);
    }

    // Confirmation dialog

    // Scenario: sessions > Confirmation dialog > Yes with a letter
    fn y_continues_the_close(version: Version) {
        let mut run = busy(version);
        run.run("session.close");
        run.press("y");
        // The close continues: lott sends `session/close` when the agent can
        // close sessions, and `session/cancel` when it cannot.
        if !run.sent("session/close").is_empty() {
            run.answer("session/close", json!({}));
        }
        assert!(run.live().is_empty());
        assert_eq!(
            run.sent("session/cancel").len() + run.sent("session/close").len(),
            1
        );
    }

    // Scenario: sessions > Confirmation dialog > Enter
    fn enter_answers_yes_to_a_delete(version: Version) {
        let mut run = stored_selected(version, can(&["list", "delete"]));
        run.press("delete");
        assert_eq!(
            run.state.confirmation_text(),
            Some("Delete this session for ever?")
        );
        run.press("enter");
        assert_eq!(
            run.last("session/delete")["params"],
            json!({ "sessionId": "s9" })
        );
    }

    // Scenario: sessions > Confirmation dialog > Escape
    fn escape_closes_the_confirmation(version: Version) {
        let mut run = busy(version);
        run.run("session.close");
        run.press("esc");
        assert_eq!(run.state.confirmation_text(), None);
        assert_eq!(run.state.focus(), Focus::Composer);
        assert!(run.sent("session/cancel").is_empty());
        assert!(run.sent("session/close").is_empty());
        assert_eq!(run.live(), ["s1"]);
    }

    // View after a session leaves

    fn three(version: Version) -> Loop {
        let mut run = Loop::session(version, json!({}));
        run.press("ctrl+n");
        run.ready("s2");
        run.press("ctrl+n");
        run.ready("s3");
        run
    }

    // Scenario: sessions > View after a session leaves > Close the second of three sessions
    fn the_session_before_shows_after_a_close(version: Version) {
        let mut run = three(version);
        run.run("session.previous");
        assert_eq!(run.visible(), "s2");
        run.close();
        assert_eq!(run.visible(), "s1");
    }

    // Scenario: sessions > View after a session leaves > Close the first session
    fn the_next_session_shows_after_the_first_closes(version: Version) {
        let mut run = Loop::session(version, json!({}));
        run.press("ctrl+n");
        run.ready("s2");
        run.run("session.previous");
        assert_eq!(run.visible(), "s1");
        run.close();
        assert_eq!(run.visible(), "s2");
    }

    // Scenario: sessions > View after a session leaves > Close the last live session
    fn the_list_opens_after_the_last_session(version: Version) {
        let mut run = Loop::session(version, json!({}));
        run.close();
        assert_eq!(run.state.focus(), Focus::Overlay(Overlay::SessionList));
    }

    // Scenario: sessions > View after a session leaves > Escape from the list with no live session
    fn escape_from_an_empty_list_makes_a_session(version: Version) {
        let mut run = Loop::session(version, json!({}));
        run.close();
        let count = run.sent("session/new").len();
        run.press("esc");
        assert_eq!(run.sent("session/new").len(), count + 1);
    }

    // Delete a stored session

    // Scenario: sessions > Delete a stored session > Delete a stored session
    fn a_deleted_session_leaves_the_list_and_the_index(version: Version) {
        let entries = vec![entry(AGENT, "s9", "/work/other", 60)];
        let mut run = Loop::connect_with(version, can(&["list", "delete"]), with_index(entries));
        run.ready("s1");
        run.list_and_select(json!([stored("s9", "/work/other")]), "s9");
        run.press("delete");
        run.press("y");
        assert_eq!(
            run.last("session/delete")["params"],
            json!({ "sessionId": "s9" })
        );
        run.answer("session/delete", json!({}));
        assert!(!run.rows().contains(&"s9".to_owned()));
        assert!(!run.entries().iter().any(|(id, _)| id == "s9"));
        assert_eq!(run.state.focus(), Focus::Overlay(Overlay::SessionList));
    }

    // Scenario: sessions > Delete a stored session > User answers no
    fn escape_keeps_the_stored_row(version: Version) {
        let mut run = stored_selected(version, can(&["list", "delete"]));
        run.press("delete");
        run.press("esc");
        assert!(run.sent("session/delete").is_empty());
        assert!(run.rows().contains(&"s9".to_owned()));
        assert_eq!(run.state.focus(), Focus::Overlay(Overlay::SessionList));
    }

    // Scenario: sessions > Delete a stored session > Agent cannot delete
    fn no_delete_without_the_capability(version: Version) {
        let mut run = stored_selected(version, can(&["list"]));
        let count = run.lines.len();
        run.press("delete");
        assert_eq!(run.lines.len(), count);
        assert_eq!(run.footer(), Some("The agent cannot delete a session"));
    }

    // Scenario: sessions > Delete a stored session > Agent no longer has the session
    fn a_delete_answered_with_not_found_removes_the_row(version: Version) {
        let mut run = stored_selected(version, can(&["list", "delete"]));
        run.press("delete");
        run.press("y");
        run.answer_error("session/delete", -32002, "gone");
        assert!(!run.rows().contains(&"s9".to_owned()));
    }

    // Delete on a live row

    // Scenario: sessions > Delete on a live row > Delete key on a live session
    fn delete_on_a_live_row_asks_for_a_close(version: Version) {
        let mut run = Loop::session(version, can(&["list", "delete"]));
        run.list_and_select(json!([]), "s1");
        let count = run.lines.len();
        run.press("delete");
        assert_eq!(run.lines.len(), count);
        assert_eq!(run.state.confirmation_text(), None);
        assert_eq!(run.footer(), Some("Close the session before you delete it"));
    }

    // Archive

    fn archivable(version: Version) -> Loop {
        stored_selected(version, can(&["list", "archive"]))
    }

    /// The `params` of the last `session/list`.
    fn list_params(run: &Loop) -> Value {
        run.last("session/list")["params"].clone()
    }

    fn header(run: &Loop) -> String {
        run.state.session_list().expect("the list is open").header
    }

    // Scenario: sessions > Cycle of the scopes > Full cycle
    fn full_cycle(version: Version) {
        let mut run = Loop::session(version, can(&["list", "archive"]));
        run.press("f2");
        let mut seen = Vec::new();
        for _ in 0..3 {
            run.press("tab");
            seen.push(header(&run));
        }
        assert_eq!(
            seen,
            [
                "Sessions · all directories",
                "Archived sessions · archived",
                "Sessions · this directory"
            ]
        );
    }

    // Scenario: sessions > Archive a session > Archive a stored row
    // Scenario: acp-v1 > Method gates > Agent with archive
    // Scenario: acp-v2 > Capabilities of version 2 > Agent with archive
    fn archive_a_stored_row(version: Version) {
        let mut run = archivable(version);
        run.press("ctrl+a");
        assert_eq!(
            run.last("session/archive")["params"],
            json!({ "sessionId": "s9" })
        );
        assert!(run.rows().contains(&"s9".to_owned()));
        run.answer("session/archive", json!({}));
        assert!(!run.rows().contains(&"s9".to_owned()));
    }

    // Scenario: sessions > Archive a session > Archive fails
    fn archive_fails(version: Version) {
        let mut run = archivable(version);
        run.press("ctrl+a");
        run.answer_error("session/archive", -32603, "boom");
        assert!(run.rows().contains(&"s9".to_owned()));
        assert_eq!(run.footer(), Some("Error -32603: boom"));
    }

    // Scenario: sessions > Archive a session > Archive fails
    fn a_failed_archive_of_a_live_session_writes_an_error_note(version: Version) {
        let mut run = Loop::session(version, can(&["list", "archive"]));
        run.list_and_select(json!([]), "s1");
        run.press("ctrl+a");
        run.press("y");
        run.answer_error("session/archive", -32603, "boom");
        assert_eq!(run.notes("s1"), ["Error -32603: boom"]);
        assert_eq!(run.live(), ["s1"]);
    }

    // Scenario: sessions > Archive of a live session > Archive a live row
    fn archive_a_live_row(version: Version) {
        let mut run = Loop::session(version, can(&["list", "archive"]));
        run.list_and_select(json!([]), "s1");
        run.press("ctrl+a");
        assert_eq!(
            run.state.confirmation_text(),
            Some("Archive this session? It is closed first.")
        );
        assert_eq!(run.state.confirmation_title(), Some("Archive session"));
        assert!(run.sent("session/archive").is_empty());
    }

    // Scenario: sessions > Archive of a live session > Live row confirmed
    fn live_row_confirmed(version: Version) {
        let mut run = Loop::session(version, can(&["list", "archive"]));
        run.list_and_select(json!([]), "s1");
        run.press("ctrl+a");
        run.press("y");
        assert_eq!(
            run.last("session/archive")["params"],
            json!({ "sessionId": "s1" })
        );
        run.answer("session/archive", json!({}));
        assert!(run.live().is_empty());
        assert!(run.sent("session/close").is_empty());
    }

    // Scenario: sessions > Archive of a live session > User answers no
    fn user_answers_no(version: Version) {
        let mut run = Loop::session(version, can(&["list", "archive"]));
        run.list_and_select(json!([]), "s1");
        run.press("ctrl+a");
        run.press("esc");
        assert!(run.sent("session/archive").is_empty());
        assert_eq!(run.live(), ["s1"]);
    }

    /// The list in the scope `Archived`, answered with `sessions`.
    fn archived_scope(version: Version, capabilities: Value, sessions: Value) -> Loop {
        let mut run = Loop::session(version, capabilities);
        run.press("f2");
        run.answer("session/list", json!({ "sessions": [] }));
        run.press("tab");
        run.answer("session/list", json!({ "sessions": [] }));
        run.press("tab");
        run.answer("session/list", json!({ "sessions": sessions }));
        run
    }

    // Scenario: sessions > Archived scope > Open the scope
    fn open_the_scope(version: Version) {
        let mut run = Loop::session(version, can(&["list", "archive"]));
        run.press("f2");
        run.press("tab");
        run.press("tab");
        assert_eq!(list_params(&run), json!({ "archived": "only" }));
        assert_eq!(header(&run), "Archived sessions · archived");
    }

    // Scenario: sessions > Archived scope > Live session in the scope
    fn live_session_in_the_scope(version: Version) {
        let run = archived_scope(
            version,
            can(&["list", "archive"]),
            json!([stored("s9", "/work/other")]),
        );
        assert_eq!(run.rows(), ["s9"]);
        let view = run.state.session_list().unwrap();
        assert!(matches!(
            &view.rows[0],
            SessionListRow::Stored { directory: Some(dir), .. } if dir == "/work/other"
        ));
    }

    // Scenario: sessions > Archived scope > Other scopes
    fn other_scopes(version: Version) {
        let mut run = Loop::session(version, can(&["list", "archive"]));
        run.press("f2");
        assert_eq!(list_params(&run), json!({ "cwd": "/work/app" }));
        run.press("tab");
        assert_eq!(list_params(&run), json!({}));
    }

    // Scenario: sessions > Archived scope > Cycle back
    fn cycle_back(version: Version) {
        let mut run = archived_scope(version, can(&["list", "archive"]), json!([]));
        run.press("tab");
        assert_eq!(list_params(&run), json!({ "cwd": "/work/app" }));
    }

    // Scenario: sessions > Put a session back > Put a session back
    fn put_a_session_back(version: Version) {
        let mut run = archived_scope(
            version,
            can(&["list", "archive"]),
            json!([stored("s9", "/work/other")]),
        );
        run.press("ctrl+a");
        assert_eq!(
            run.last("session/unarchive")["params"],
            json!({ "sessionId": "s9" })
        );
        assert_eq!(run.state.confirmation_text(), None);
        run.answer("session/unarchive", json!({}));
        assert!(!run.rows().contains(&"s9".to_owned()));
        assert!(run.sent("session/archive").is_empty());
    }

    // Scenario: sessions > Open an archived session > Enter on an archived row
    fn enter_on_an_archived_row(version: Version) {
        let mut run = archived_scope(
            version,
            session_capabilities(true, &["list", "archive"]),
            json!([stored("s9", "/work/other")]),
        );
        run.press("enter");
        assert_eq!(
            run.last("session/unarchive")["params"],
            json!({ "sessionId": "s9" })
        );
        assert!(run.sent("session/load").is_empty());
        assert!(run.sent("session/resume").is_empty());
        run.answer("session/unarchive", json!({}));
        // The agent opens with the history: `session/load` in v1, and
        // `session/resume` with a replay in v2.
        let open = run.last(run.open_request());
        assert_eq!(open["params"]["sessionId"], "s9");
        assert_eq!(open["params"]["cwd"], "/work/other");
    }

    // Scenario: sessions > Open an archived session > Put back fails
    fn put_back_fails(version: Version) {
        let mut run = archived_scope(
            version,
            session_capabilities(true, &["list", "archive"]),
            json!([stored("s9", "/work/other")]),
        );
        run.press("enter");
        run.answer_error("session/unarchive", -32603, "boom");
        assert!(run.sent("session/load").is_empty());
        assert!(run.sent("session/resume").is_empty());
        assert!(run.rows().contains(&"s9".to_owned()));
        assert_eq!(run.footer(), Some("Error -32603: boom"));
    }

    // Scenario: sessions > Open an archived session > Put back fails
    fn an_unknown_archived_session_opens_nothing(version: Version) {
        let mut run = archived_scope(
            version,
            session_capabilities(true, &["list", "archive"]),
            json!([stored("s9", "/work/other")]),
        );
        run.press("enter");
        run.answer_error("session/unarchive", -32002, "gone");
        assert!(run.sent("session/load").is_empty());
        assert!(run.sent("session/resume").is_empty());
        assert!(!run.rows().contains(&"s9".to_owned()));
    }

    // Scenario: sessions > Put a session back > Put a session back
    fn a_restart_forgets_the_open_after_the_put_back(version: Version) {
        let mut run = archived_scope(
            version,
            session_capabilities(true, &["list", "archive"]),
            json!([stored("s9", "/work/other")]),
        );
        run.press("enter");
        run.exit_agent();
        run.press("ctrl+a");
        run.answer("session/unarchive", json!({}));
        assert!(run.sent("session/load").is_empty());
        assert!(run.sent("session/resume").is_empty());
    }

    // Scenario: sessions > Archived scope > Open the scope
    // Only v1: a v2 agent that archives always lists.
    #[test]
    fn the_local_index_does_not_show_in_the_archived_scope() {
        let version = Version::V1;
        let entries = vec![entry(AGENT, "s5", "/work/app", 60)];
        let mut run = Loop::connect_with(version, can(&["archive"]), with_index(entries));
        run.ready("s1");
        run.press("f2");
        run.press("tab");
        assert!(run.rows().contains(&"s5".to_owned()));
        run.press("tab");
        assert!(!run.rows().contains(&"s5".to_owned()));
    }

    // Scenario: sessions > Archive of a live session > Live row confirmed
    fn archiving_a_session_answers_its_waiting_request(version: Version) {
        let mut run = Loop::session(version, can(&["list", "archive"]));
        run.line(
            &json!({
                "jsonrpc": "2.0", "id": 77, "method": "session/request_permission",
                "params": {
                    "sessionId": "s1",
                    "toolCall": { "toolCallId": "t1" },
                    "options": [{ "optionId": "a", "name": "Allow", "kind": "allow_once" }]
                }
            })
            .to_string(),
        );
        run.list_and_select(json!([]), "s1");
        run.press("ctrl+a");
        run.press("y");
        run.answer("session/archive", json!({}));
        assert!(
            run.lines
                .iter()
                .any(|line| line["id"] == 77 && line.get("result").is_some()),
            "{:?}",
            run.lines
        );
    }

    // Scenario: sessions > Archive without the capability > Tab without the capability
    fn tab_without_the_capability(version: Version) {
        let mut run = Loop::session(version, can(&["list"]));
        run.press("f2");
        run.press("tab");
        run.press("tab");
        assert_eq!(list_params(&run), json!({ "cwd": "/work/app" }));
        assert_eq!(header(&run), "Sessions · this directory");
        assert!(
            run.sent("session/list")
                .iter()
                .all(|request| request["params"].get("archived").is_none())
        );
    }

    // Scenario: sessions > Archive without the capability > Archive key without the capability
    fn archive_key_without_the_capability(version: Version) {
        let mut run = stored_selected(version, can(&["list"]));
        let count = run.lines.len();
        run.press("ctrl+a");
        assert_eq!(run.lines.len(), count);
        assert_eq!(run.footer(), Some("The agent cannot archive a session"));
    }

    // Fork a session

    // Scenario: sessions > Fork a session > Fork the visible session
    fn the_fork_of_the_visible_session_shows_at_once(version: Version) {
        let mut run = Loop::session(version, can(&["fork"]));
        run.type_text("/fork");
        run.press("enter");
        let params = &run.last("session/fork")["params"];
        assert_eq!(params["sessionId"], "s1");
        assert_eq!(params["cwd"], "/work/app");
        assert!(run.state.visible().unwrap().is_starting());
        run.ready("s2");
        assert_eq!(run.visible(), "s2");
        assert_eq!(run.live(), ["s1", "s2"]);
        assert_eq!(run.state.draft(), "");
    }

    // Scenario: sessions > Fork a session > Fork a stored session from the list
    fn ctrl_f_forks_a_stored_row(version: Version) {
        let mut run = stored_selected(version, can(&["list", "fork"]));
        run.press("ctrl+f");
        let params = &run.last("session/fork")["params"];
        assert_eq!(params["sessionId"], "s9");
        assert_eq!(params["cwd"], "/work/other");
    }

    // Scenario: sessions > Fork a session > Agent cannot fork
    fn no_fork_without_the_capability(version: Version) {
        let mut run = Loop::session(version, json!({}));
        let count = run.lines.len();
        run.run("session.fork");
        assert_eq!(run.lines.len(), count);
        assert_eq!(run.footer(), Some("The agent cannot fork a session"));
    }

    // Timeline of a fork

    // Scenario: sessions > Timeline of a fork > Fork of a live session
    fn the_fork_copies_the_timeline(version: Version) {
        let mut run = Loop::session(version, can(&["fork"]));
        run.line(&session_info_update("s1", Some(Some("Port race")), None));
        run.line(&user_message_chunk("s1", "hi"));
        run.line(&agent_message_chunk("s1", "hello"));
        run.run("session.fork");
        run.ready("s2");
        assert_eq!(run.texts("s2"), ["hi", "hello", "Forked from Port race"]);
    }

    // Scenario: sessions > Timeline of a fork > Tool call that still runs
    fn a_running_tool_call_stops_in_the_fork(version: Version) {
        let mut run = Loop::session(version, can(&["fork"]));
        run.line(&tool_call("s1", "call_1", "Run", "in_progress"));
        run.run("session.fork");
        run.ready("s2");
        let status = |run: &Loop, id: &str| {
            run.get(id)
                .timeline
                .items()
                .iter()
                .find_map(|item| match item {
                    Item::ToolCall(call) => Some(call.status),
                    _ => None,
                })
                .expect("a tool call")
        };
        assert_eq!(status(&run, "s2"), ToolStatus::Stopped);
        assert_eq!(status(&run, "s1"), ToolStatus::InProgress);
    }

    // Scenario: sessions > Timeline of a fork > Fork of a stored session
    fn the_fork_of_a_stored_session_starts_with_a_note(version: Version) {
        let mut run = Loop::session(version, can(&["list", "fork"]));
        let old = json!([{ "sessionId": "s9", "cwd": "/work/app", "title": "Old work" }]);
        run.list_and_select(old, "s9");
        run.run("session.fork");
        run.ready("s2");
        let first = run.get("s2").timeline.items().first().cloned();
        match first {
            Some(Item::Note(note)) => {
                assert_eq!(
                    note.text,
                    "Forked from Old work. Earlier messages are not shown."
                );
                assert_eq!(note.kind, NoteKind::Information);
            }
            other => panic!("a note first: {other:?}"),
        }
    }

    // Rename a session

    fn row_of_s1(run: &mut Loop) -> String {
        run.press("f2");
        let title = run.row_title("s1");
        run.press("esc");
        title
    }

    // Scenario: sessions > Rename a session > Title of the response
    fn the_session_gets_the_title_of_the_response(version: Version) {
        let mut run = Loop::session(version, can(&["title"]));
        run.type_text("/rename  port race ");
        run.press("enter");
        assert_eq!(
            run.last("session/set_title")["params"]["title"],
            "port race"
        );
        run.answer("session/set_title", json!({ "title": "Port race" }));
        assert_eq!(row_of_s1(&mut run), "Port race");
        let entry = &run.state.session_index().entries()[0];
        assert_eq!(entry.title.as_deref(), Some("Port race"));
    }

    // Scenario: sessions > Rename a session > Agent refuses the title
    fn a_refused_title_keeps_the_old_title(version: Version) {
        let mut run = Loop::session(version, can(&["title"]));
        run.line(&session_info_update("s1", Some(Some("Port race")), None));
        run.type_text("/rename Too long");
        run.press("enter");
        run.answer_error("session/set_title", -32602, "title too long");
        assert_eq!(run.footer(), Some("Error -32602: title too long"));
        assert_eq!(row_of_s1(&mut run), "Port race");
    }

    // Scenario: sessions > Rename a session > Agent cannot rename
    fn no_rename_without_the_capability(version: Version) {
        let mut run = Loop::session(version, json!({}));
        let count = run.lines.len();
        run.type_text("/rename New name");
        run.press("enter");
        assert_eq!(run.lines.len(), count);
        assert_eq!(run.footer(), Some("The agent cannot rename a session"));
    }

    // Rename input

    fn renaming(version: Version) -> Loop {
        let mut run = Loop::session(version, can(&["title"]));
        run.line(&session_info_update("s1", Some(Some("Port race")), None));
        run.run("session.rename");
        assert_eq!(run.state.focus(), Focus::Dialog(Dialog::Rename));
        assert_eq!(run.state.rename_input().unwrap().text(), "Port race");
        run
    }

    // Scenario: sessions > Rename input > Change the title in the input
    fn enter_sends_the_text_of_the_input(version: Version) {
        let mut run = renaming(version);
        run.press("end");
        run.type_text(" fix");
        run.press("enter");
        assert_eq!(
            run.last("session/set_title")["params"]["title"],
            "Port race fix"
        );
        assert_eq!(run.state.focus(), Focus::Composer);
    }

    // The input has the kill ring of the composer: a kill and a yank.
    fn a_killed_title_comes_back_with_a_yank(version: Version) {
        let mut run = renaming(version);
        run.press("end");
        run.press("ctrl+w");
        assert_eq!(run.state.rename_input().unwrap().text(), "Port ");
        run.press("ctrl+u");
        assert_eq!(run.state.rename_input().unwrap().text(), "");
        run.press("ctrl+y");
        assert_eq!(run.state.rename_input().unwrap().text(), "Port ");
        run.press("alt+y");
        assert_eq!(run.state.rename_input().unwrap().text(), "race");
        run.press("enter");
        assert_eq!(run.last("session/set_title")["params"]["title"], "race");
    }

    // Scenario: sessions > Rename input > Empty text
    fn an_empty_title_sends_nothing(version: Version) {
        let mut run = renaming(version);
        run.press("end");
        run.press("ctrl+u");
        assert_eq!(run.state.rename_input().unwrap().text(), "");
        run.press("enter");
        assert!(run.sent("session/set_title").is_empty());
        assert_eq!(run.state.rename_input(), None);
    }

    // Scenario: sessions > Rename input > Escape
    fn escape_closes_the_input(version: Version) {
        let mut run = renaming(version);
        run.type_text("x");
        run.press("esc");
        assert!(run.sent("session/set_title").is_empty());
        assert_eq!(run.state.rename_input(), None);
        assert_eq!(run.state.draft(), "", "the composer did not take the text");
    }

    // Session actions without a connection

    // Scenario: sessions > Session actions without a connection > Open a stored session after the agent exited
    // Only v1: a v2 agent with sessions can always list them, so the local
    // index gives no stored row (acp-v2 > Capabilities of version 2).
    #[test]
    fn a_stored_row_does_not_open_after_the_exit() {
        let entries = vec![entry(AGENT, "s5", "/work/app", 60)];
        let mut run = Loop::connect_with(
            Version::V1,
            json!({ "loadSession": true }),
            with_index(entries),
        );
        run.ready("s1");
        run.exit_agent();
        run.press("f2");
        run.select("s5");
        let count = run.lines.len();
        run.press("enter");
        assert_eq!(run.footer(), Some("The agent is not connected"));
        assert_eq!(run.lines.len(), count);
    }

    // Session actions on a session that is not ready

    // Scenario: sessions > Session actions on a session that is not ready > Reason table
    // Only v1: a row of the table names `session/load` (acp-v2 > Methods
    // that version 2 does not have).
    #[test]
    fn each_action_in_each_state_gives_its_reason() {
        // `session.close` while the `session/new` of the visible session is pending.
        let mut run = Loop::connect(Version::V1, can(&["close", "title", "fork", "list"]));
        let count = run.lines.len();
        run.run("session.close");
        assert_eq!(run.lines.len(), count);
        assert_eq!(run.footer(), Some("The session is not ready"));

        // `session.rename` while the `session/load` of the visible session is pending.
        let mut run = stored_selected(Version::V1, session_capabilities(true, &["list", "title"]));
        run.press("enter");
        let count = run.lines.len();
        run.run("session.rename");
        assert_eq!(run.lines.len(), count);
        assert_eq!(run.footer(), Some("The session is not ready"));

        // `session.fork` after the agent answered a request of the visible session with -32002.
        let mut run = Loop::session(Version::V1, can(&["fork", "title"]));
        run.type_text("/rename x");
        run.press("enter");
        run.answer_error("session/set_title", -32002, "gone");
        let count = run.lines.len();
        run.run("session.fork");
        assert_eq!(run.lines.len(), count);
        assert_eq!(run.footer(), Some("The session is disconnected"));

        // `session.close` on a selected stored row of the session list.
        let mut run = stored_selected(Version::V1, can(&["list", "close"]));
        let count = run.lines.len();
        run.press("ctrl+w");
        assert_eq!(run.lines.len(), count);
        assert_eq!(run.footer(), Some("This session is not live"));
    }

    // Session that the agent lost

    // Scenario: sessions > Session that the agent lost > Prompt for a lost session
    fn a_lost_session_is_disconnected_and_the_others_work(version: Version) {
        let mut run = Loop::session(version, json!({}));
        run.press("ctrl+n");
        run.ready("s2");
        run.run("session.previous");
        run.type_text("go");
        run.press("enter");
        run.answer_error("session/prompt", -32002, "gone");

        assert!(
            run.notes("s1")
                .contains(&"The agent no longer has this session".to_owned())
        );
        assert_eq!(
            run.state.sessions().mark(&"s1".into()),
            Some(lott_core::SessionMark::Failed)
        );
        assert_eq!(
            run.state.placeholder().as_deref(),
            Some("The agent lost this session · /new")
        );
        run.run("session.next");
        assert_eq!(run.visible(), "s2");
        run.type_text("more");
        run.press("enter");
        assert_eq!(run.last("session/prompt")["params"]["sessionId"], "s2");
    }

    fn a_user_message_of_the_replay_is_a_user_message(version: Version) {
        let mut run = stored_selected(version, session_capabilities(true, &["list"]));
        run.press("enter");
        run.line(&user_message_chunk("s9", "hi"));
        run.answer(run.open_request(), json!({}));
        let kinds: Vec<MessageKind> = run
            .get("s9")
            .timeline
            .items()
            .iter()
            .filter_map(|item| match item {
                Item::Message(message) => Some(message.kind),
                _ => None,
            })
            .collect();
        assert_eq!(kinds, [MessageKind::User]);
    }

    in_both_versions!(
        a_lost_session_is_disconnected_and_the_others_work,
        the_session_request_has_the_additional_directories,
        an_agent_without_more_directories_gets_no_field_and_a_note,
        a_new_session_is_in_the_index,
        a_full_index_drops_the_oldest_entry,
        a_cleared_title_is_null_in_the_index,
        an_opened_session_has_the_title_of_its_row,
        an_agent_with_a_list_hides_the_index,
        an_unknown_session_leaves_the_index_and_the_list,
        an_open_error_shows_the_session_of_before,
        an_error_in_the_replay_keeps_a_cut_history,
        an_exit_in_the_replay_keeps_a_cut_history,
        a_close_sends_session_close_and_the_result_ends_the_session,
        a_close_answered_with_not_found_ends_the_session,
        a_failed_close_keeps_the_session,
        a_disconnected_session_closes_with_no_request,
        a_busy_session_asks_first,
        a_queue_is_in_the_question,
        an_idle_session_with_no_queue_closes_at_once,
        no_keeps_the_session,
        y_continues_the_close,
        enter_answers_yes_to_a_delete,
        escape_closes_the_confirmation,
        the_session_before_shows_after_a_close,
        the_next_session_shows_after_the_first_closes,
        the_list_opens_after_the_last_session,
        escape_from_an_empty_list_makes_a_session,
        a_deleted_session_leaves_the_list_and_the_index,
        escape_keeps_the_stored_row,
        no_delete_without_the_capability,
        a_delete_answered_with_not_found_removes_the_row,
        delete_on_a_live_row_asks_for_a_close,
        full_cycle,
        an_unknown_archived_session_opens_nothing,
        a_restart_forgets_the_open_after_the_put_back,
        archiving_a_session_answers_its_waiting_request,
        archive_a_stored_row,
        archive_fails,
        a_failed_archive_of_a_live_session_writes_an_error_note,
        archive_a_live_row,
        live_row_confirmed,
        user_answers_no,
        open_the_scope,
        live_session_in_the_scope,
        other_scopes,
        cycle_back,
        put_a_session_back,
        enter_on_an_archived_row,
        put_back_fails,
        tab_without_the_capability,
        archive_key_without_the_capability,
        the_fork_of_the_visible_session_shows_at_once,
        ctrl_f_forks_a_stored_row,
        no_fork_without_the_capability,
        the_fork_copies_the_timeline,
        a_running_tool_call_stops_in_the_fork,
        the_fork_of_a_stored_session_starts_with_a_note,
        the_session_gets_the_title_of_the_response,
        a_refused_title_keeps_the_old_title,
        no_rename_without_the_capability,
        enter_sends_the_text_of_the_input,
        a_killed_title_comes_back_with_a_yank,
        an_empty_title_sends_nothing,
        escape_closes_the_input,
        a_user_message_of_the_replay_is_a_user_message,
    );
}
