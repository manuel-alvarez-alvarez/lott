//! The start of `lott` with `--continue`, `--resume` and `--prompt`, the
//! lines after the exit, and the sessions after an agent exit or restart.
//!
//! The machine and the state run in one loop: the keys go to the state, its
//! commands go to the machine, and the lines of the agent go to the machine.
//! Each test runs in both versions of ACP, or in v1 only with a reason.

use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime};

use crate::common::{Machine, Output, Version};
use lott_core::model::{ContentBlock, Item, MessageKind, Session, ToolStatus};
use lott_core::shell::{Focus, Overlay};
use lott_core::{
    AgentEvent, AgentFailure, EARLIER_HIDDEN, Event, FailureKind, Key, ProcessEnd, SelectedAgent,
    SessionEntry, SessionIndex, Settings, StartSession, State, action,
};
use lott_fake_agent::{
    agent_message_chunk, initialize_result_with, permission_request, session_capabilities,
    session_info_update, tool_call, user_message_chunk,
};
use serde_json::{Value, json};

const AGENT: &str = "fake";

struct Loop {
    machine: Machine,
    state: State,
    lines: Vec<Value>,
}

impl Loop {
    /// A connected agent with `capabilities` in `/work/app`. `setup` runs
    /// before the handshake.
    fn connect(version: Version, capabilities: Value, setup: impl FnOnce(&mut State)) -> Self {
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
        };
        run.absorb(start);
        run.respond(1, initialize_result_with(capabilities));
        run
    }

    fn absorb(&mut self, outputs: Vec<Output>) {
        for output in outputs {
            match output {
                Output::Line(line) => self.lines.push(serde_json::from_str(&line).unwrap()),
                Output::Event(event) => self.state.update(Event::Agent(event)),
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

    fn answer(&mut self, method: &str, result: Value) {
        let id = self.id_of(method);
        self.respond(id, result);
    }

    fn answer_error(&mut self, method: &str, code: i64, message: &str) {
        let id = self.id_of(method);
        let error = json!({ "code": code, "message": message });
        self.line(&json!({ "jsonrpc": "2.0", "id": id, "error": error }).to_string());
    }

    fn press(&mut self, name: &str) {
        let key = Key::parse(name).expect("a key name");
        self.state.update(Event::Key(key));
        self.absorb(Vec::new());
    }

    fn run(&mut self, id: &str) {
        let action = action::action(id).expect("the action exists");
        self.state.update(Event::Run(action));
        self.absorb(Vec::new());
    }

    /// Send `text` as a prompt of the visible session and end its turn.
    fn prompt(&mut self, text: &str) {
        for c in text.chars() {
            let name = if c == ' ' {
                "space".to_owned()
            } else {
                c.to_string()
            };
            self.press(&name);
        }
        self.press("enter");
        self.answer("session/prompt", json!({ "stopReason": "end_turn" }));
    }

    fn exit_agent(&mut self) {
        self.state
            .update(Event::Agent(AgentEvent::Failed(AgentFailure {
                kind: FailureKind::Exit(ProcessEnd::Status(1)),
                error_output: Vec::new(),
            })));
        self.absorb(Vec::new());
    }

    /// Run `agent.restart` and do the handshake of a new agent process.
    fn restart(&mut self, capabilities: Value) {
        self.run("agent.restart");
        assert!(self.state.take_restart(), "the loop starts the agent again");
        self.state.update(Event::AgentStarting);
        self.machine = Machine::new(self.machine.version(), "fake-agent");
        self.lines.clear();
        let start = self.machine.start();
        self.absorb(start);
        self.respond(1, initialize_result_with(capabilities));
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

    /// The method that opens a stored session with its history. In v2,
    /// `lott` sends `session/resume` with a replay.
    fn open(&self) -> &'static str {
        match self.machine.version() {
            Version::V1 => "session/load",
            Version::V2 => "session/resume",
        }
    }

    /// Answer the last `session/new` with `id`.
    fn ready(&mut self, id: &str) {
        self.answer("session/new", json!({ "sessionId": id }));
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
                            ContentBlock::Text(text) => Some(text.as_str()),
                            _ => None,
                        })
                        .collect(),
                ),
                _ => None,
            })
            .collect()
    }
}

fn can(load: bool, keys: &[&str]) -> Value {
    session_capabilities(load, keys)
}

fn start(mode: StartSession) -> impl FnOnce(&mut State) {
    move |state| state.set_start_session(mode, None)
}

fn page(first: usize, count: usize, time: &str) -> Value {
    let sessions: Vec<Value> = (first..first + count)
        .map(|n| json!({ "sessionId": format!("p{n}"), "cwd": "/work/app", "updatedAt": time }))
        .collect();
    json!(sessions)
}

fn entry(id: &str, cwd: &str, age: u64) -> SessionEntry {
    SessionEntry {
        agent: AGENT.into(),
        id: id.into(),
        cwd: cwd.into(),
        title: Some(format!("Title {id}")),
        updated_at: SystemTime::now() - Duration::from_secs(age),
        first_prompt: None,
        messages: None,
    }
}

// Scenario: sessions > Continue the last session > Newest session on the second page
fn continue_reads_all_pages_and_opens_the_newest_session(version: Version) {
    let mut run = Loop::connect(version, can(true, &["list"]), start(StartSession::Continue));
    let first = run.last("session/list").clone();
    assert_eq!(first["params"], json!({ "cwd": "/work/app" }));
    run.answer(
        "session/list",
        json!({
            "sessions": [{ "sessionId": "s1", "cwd": "/work/app", "updatedAt": "2026-12-01T00:00:00Z" }],
            "nextCursor": "c2",
        }),
    );
    assert_eq!(run.last("session/list")["params"]["cursor"], "c2");
    run.answer(
        "session/list",
        json!({
            "sessions": [{ "sessionId": "s2", "cwd": "/work/app", "updatedAt": "2026-12-05T00:00:00Z" }],
        }),
    );

    assert_eq!(run.sent("session/list").len(), 2);
    assert_eq!(run.last(run.open())["params"]["sessionId"], "s2");
    assert!(run.sent("session/new").is_empty());
}

// Scenario: sessions > Continue the last session > Agent without a list
// Only v1: a v2 agent with sessions can always list them (acp-v2, Capabilities of
// version 2).
#[test]
fn continue_without_a_list_uses_the_local_index() {
    let version = Version::V1;
    let entries = vec![entry("s3", "/work/app", 100), entry("s4", "/work/app", 10)];
    let mut run = Loop::connect(version, can(true, &[]), |state| {
        state.load_session_index(SessionIndex::new(entries));
        state.set_start_session(StartSession::Continue, None);
    });

    assert!(run.sent("session/list").is_empty());
    assert_eq!(run.last(run.open())["params"]["sessionId"], "s4");
    assert!(run.sent("session/new").is_empty());
    run.answer(run.open(), json!({}));
}

// Scenario: sessions > Continue the last session > Very long list
fn continue_stops_after_one_thousand_sessions(version: Version) {
    let mut run = Loop::connect(version, can(true, &["list"]), start(StartSession::Continue));
    for index in 0..10 {
        assert_eq!(run.sent("session/list").len(), index + 1);
        run.answer(
            "session/list",
            json!({
                "sessions": page(index * 100, 100, "2026-12-01T00:00:00Z"),
                "nextCursor": format!("c{index}"),
            }),
        );
    }

    assert_eq!(run.sent("session/list").len(), 10);
    assert_eq!(run.last(run.open())["params"]["sessionId"], "p0");
}

// Scenario: sessions > Continue with no earlier session > No session in this directory
fn continue_with_an_empty_list_makes_a_session_with_a_note(version: Version) {
    let mut run = Loop::connect(version, can(true, &["list"]), start(StartSession::Continue));
    run.answer("session/list", json!({ "sessions": [] }));
    run.ready("s1");

    assert!(!run.sent("session/new").is_empty());
    assert_eq!(run.texts("s1"), ["No earlier session in this directory"]);
}

// Scenario: sessions > Resume option > Resume by ID
// Only v1: the scenario names a v1 agent and `session/load`.
#[test]
fn resume_by_id_opens_that_session_in_the_directory_of_the_run() {
    let version = Version::V1;
    let run = Loop::connect(
        version,
        can(true, &[]),
        start(StartSession::Resume(Some("s9".into()))),
    );

    let request = run.last(run.open());
    assert_eq!(request["params"]["sessionId"], "s9");
    assert_eq!(request["params"]["cwd"], "/work/app");
    assert!(run.sent("session/new").is_empty());
}

fn resume_by_id_uses_the_directory_of_the_index_entry(version: Version) {
    let entries = vec![entry("s9", "/work/other", 10)];
    let run = Loop::connect(version, can(true, &[]), |state| {
        state.load_session_index(SessionIndex::new(entries));
        state.set_start_session(StartSession::Resume(Some("s9".into())), None);
    });

    assert_eq!(run.last(run.open())["params"]["cwd"], "/work/other");
}

// Scenario: sessions > Resume option > Resume with no ID
// Scenario: command-line > Session ID of the resume option > No session ID before the separator
fn resume_with_no_id_opens_the_session_list(version: Version) {
    let run = Loop::connect(
        version,
        can(true, &["list"]),
        start(StartSession::Resume(None)),
    );

    assert_eq!(run.state.focus(), Focus::Overlay(Overlay::SessionList));
    assert!(run.sent("session/new").is_empty());
}

// Scenario: sessions > Resume option > Escape makes a new session
fn escape_in_the_resume_list_makes_a_new_session(version: Version) {
    let mut run = Loop::connect(
        version,
        can(true, &["list"]),
        start(StartSession::Resume(None)),
    );

    run.press("esc");

    assert_eq!(run.sent("session/new").len(), 1);
    assert_ne!(run.state.focus(), Focus::Overlay(Overlay::SessionList));
}

// Scenario: sessions > Open failure at the start > Unknown session ID
// Only v1: the scenario names a v1 agent and `session/load`.
#[test]
fn an_unknown_resume_id_makes_a_new_session_with_a_note() {
    let version = Version::V1;
    let mut run = Loop::connect(
        version,
        can(true, &[]),
        start(StartSession::Resume(Some("nope".into()))),
    );
    run.answer_error(run.open(), -32002, "not found");
    run.ready("s1");

    assert_eq!(run.texts("s1"), ["The agent does not know this session"]);
    assert_eq!(run.state.footer_message(), None);
    assert_ne!(run.state.focus(), Focus::Overlay(Overlay::SessionList));
}

// Scenario: sessions > Open failure at the start > Agent cannot open stored sessions
// Only v1: a v2 agent with sessions can always resume them (acp-v2, Capabilities
// of version 2).
#[test]
fn an_agent_that_cannot_open_makes_a_new_session_with_a_note() {
    let version = Version::V1;
    let mut run = Loop::connect(
        version,
        can(false, &[]),
        start(StartSession::Resume(Some("s9".into()))),
    );
    run.ready("s1");

    assert_eq!(run.texts("s1"), ["The agent cannot open stored sessions"]);
    assert_eq!(run.state.footer_message(), None);
}

// Scenario: sessions > Open failure at the start > List fails
fn a_failed_list_makes_a_new_session_with_the_error_text(version: Version) {
    let mut run = Loop::connect(version, can(true, &["list"]), start(StartSession::Continue));
    run.answer_error("session/list", -32603, "boom");
    run.ready("s1");

    assert_eq!(run.texts("s1"), ["Error -32603: boom"]);
}

// Scenario: command-line > First prompt option > First prompt of a new session
fn the_first_prompt_goes_to_the_first_new_session_only(version: Version) {
    let mut run = Loop::connect(version, can(false, &[]), |state| {
        state.set_start_session(StartSession::New, Some("fix the test".into()));
    });
    assert!(run.sent("session/prompt").is_empty());
    run.ready("s1");

    let prompt = run.last("session/prompt");
    assert_eq!(
        prompt["params"]["prompt"],
        json!([{ "type": "text", "text": "fix the test" }])
    );
    run.answer("session/prompt", json!({ "stopReason": "end_turn" }));
    run.run("session.new");
    run.ready("s2");
    assert_eq!(run.sent("session/prompt").len(), 1);
}

// Scenario: command-line > First prompt option > First prompt after a resume
fn the_first_prompt_waits_for_the_stored_session_to_open(version: Version) {
    let mut run = Loop::connect(version, can(true, &[]), |state| {
        state.set_start_session(
            StartSession::Resume(Some("s9".into())),
            Some("go on".into()),
        );
    });
    assert!(run.sent("session/prompt").is_empty());

    run.answer(run.open(), json!({}));

    let prompt = run.last("session/prompt");
    assert_eq!(prompt["params"]["sessionId"], "s9");
    assert_eq!(
        prompt["params"]["prompt"],
        json!([{ "type": "text", "text": "go on" }])
    );
}

fn the_first_prompt_is_lost_when_the_stored_session_does_not_open(version: Version) {
    let mut run = Loop::connect(version, can(true, &[]), |state| {
        state.set_start_session(
            StartSession::Resume(Some("s9".into())),
            Some("go on".into()),
        );
    });
    run.answer_error(run.open(), -32002, "not found");
    run.ready("s1");

    assert!(run.sent("session/prompt").is_empty());
}

// Scenario: transcript > Note of a request error > Error that already has a note
fn an_open_error_at_the_start_has_one_note(version: Version) {
    let mut run = Loop::connect(version, can(true, &[]), |state| {
        state.set_start_session(StartSession::Resume(Some("s9".into())), None);
    });
    run.answer_error(run.open(), -32603, "boom");
    run.ready("s1");

    assert_eq!(run.texts("s1"), ["Error -32603: boom"]);
}

// Scenario: command-line > First prompt option > Session does not open
fn no_prompt_goes_out_when_initialize_answers_with_an_error(version: Version) {
    let mut state = State::default();
    state.set_start_session(StartSession::New, Some("fix the test".into()));
    let mut machine = Machine::new(version, "fake-agent");
    let _ = machine.start();
    let error = json!({ "code": -32603, "message": "boom" });
    let outputs =
        machine.receive(&json!({ "jsonrpc": "2.0", "id": 1, "error": error }).to_string());
    let mut lines = Vec::new();
    for output in outputs {
        match output {
            Output::Line(line) => lines.push(line),
            Output::Event(event) => state.update(Event::Agent(event)),
            Output::HandshakeFailed(cause) => {
                state.update(Event::Agent(AgentEvent::Failed(AgentFailure {
                    kind: FailureKind::Handshake { cause },
                    error_output: Vec::new(),
                })));
            }
            Output::Ignored(_) => {}
        }
    }

    assert!(state.take_commands().is_empty());
    assert!(lines.iter().all(|line| !line.contains("session/")));
}

fn a_page_that_crosses_one_thousand_sessions_is_cut_at_one_thousand(version: Version) {
    let mut run = Loop::connect(version, can(true, &["list"]), start(StartSession::Continue));
    let mut sessions = page(0, 1500, "2026-12-01T00:00:00Z")
        .as_array()
        .unwrap()
        .clone();
    sessions[1200]["updatedAt"] = json!("2026-12-09T00:00:00Z");
    run.answer(
        "session/list",
        json!({ "sessions": sessions, "nextCursor": "more" }),
    );

    assert_eq!(run.sent("session/list").len(), 1);
    assert_eq!(run.last(run.open())["params"]["sessionId"], "p0");
}

/// A run with the ready session `s1` titled `Port race` and one prompt.
fn run_with_prompt(version: Version, capabilities: Value, words: &[&str]) -> Loop {
    let words: Vec<String> = words.iter().map(|w| (*w).to_owned()).collect();
    let mut run = Loop::connect(version, capabilities, move |state| {
        state.set_agent_words(words)
    });
    run.ready("s1");
    run.line(&session_info_update("s1", Some(Some("Port race")), None));
    run.prompt("hi");
    run
}

// Scenario: sessions > Resume hint at the exit > One session with a prompt
fn a_session_with_a_prompt_has_a_resume_line(version: Version) {
    let run = run_with_prompt(version, can(true, &[]), &["--", "fake-agent"]);

    assert_eq!(
        run.state.exit_lines(),
        ["lott --resume s1 -- fake-agent  # Port race"]
    );
}

// Scenario: sessions > Resume hint at the exit > Two sessions
fn the_lines_follow_the_order_of_creation(version: Version) {
    let mut run = run_with_prompt(version, can(true, &[]), &["--", "fake-agent"]);
    run.run("session.new");
    run.ready("s2");
    run.line(&session_info_update("s2", Some(Some("Second")), None));
    run.prompt("again");

    assert_eq!(
        run.state.exit_lines(),
        [
            "lott --resume s1 -- fake-agent  # Port race",
            "lott --resume s2 -- fake-agent  # Second",
        ]
    );
}

// Scenario: sessions > Resume hint at the exit > Disconnected session
fn a_disconnected_session_has_a_resume_line(version: Version) {
    let mut run = run_with_prompt(version, can(true, &[]), &["--", "fake-agent"]);

    run.exit_agent();

    assert!(run.state.exit_lines()[0].contains("--resume s1"));
}

// Scenario: sessions > Agent part of the resume hint > Argument with a space
fn each_word_of_the_agent_part_is_quoted_for_a_shell(version: Version) {
    let run = run_with_prompt(
        version,
        can(true, &[]),
        &["--", "fake-agent", "--flag", "two words"],
    );

    assert_eq!(
        run.state.exit_lines(),
        ["lott --resume s1 -- fake-agent --flag 'two words'  # Port race"]
    );
}

// Scenario: sessions > Agent part of the resume hint > Named agent
fn a_named_agent_is_its_name_in_the_line(version: Version) {
    let run = run_with_prompt(version, can(true, &[]), &["claude"]);

    assert_eq!(
        run.state.exit_lines(),
        ["lott --resume s1 claude  # Port race"]
    );
}

// Scenario: sessions > No resume hint > Session with no prompt
fn a_session_with_no_prompt_has_no_line(version: Version) {
    let mut run = Loop::connect(version, can(true, &[]), |state| {
        state.set_agent_words(vec!["fake-agent".into()]);
    });
    run.ready("s1");

    assert!(run.state.exit_lines().is_empty());
}

// Scenario: sessions > No resume hint > Setting is off
fn the_setting_turns_the_lines_off(version: Version) {
    let mut settings = Settings::default();
    settings.exit.print_resume_hint = false;
    let mut run = Loop::with_state(
        version,
        State::new(settings, Vec::new()),
        can(true, &[]),
        |_| {},
    );
    run.ready("s1");
    run.prompt("hi");

    assert!(run.state.exit_lines().is_empty());
}

// Scenario: sessions > No resume hint > Agent cannot open stored sessions
// Only v1: a v2 agent with sessions can always resume them (acp-v2, Capabilities
// of version 2).
#[test]
fn an_agent_that_cannot_open_has_no_line() {
    let version = Version::V1;
    let run = run_with_prompt(version, can(false, &[]), &["fake-agent"]);

    assert!(run.state.exit_lines().is_empty());
}

// Scenario: sessions > Sessions after the agent exits > Agent exits in a turn
fn an_exit_in_a_turn_keeps_the_timeline_and_stops_the_tool_calls(version: Version) {
    let mut run = Loop::connect(version, can(true, &[]), |_| {});
    run.ready("s1");
    run.line(&agent_message_chunk("s1", "working"));
    run.line(&tool_call("s1", "t1", "Run tests", "in_progress"));
    run.press("x");
    run.press("enter");
    assert!(!run.sent("session/prompt").is_empty());

    run.exit_agent();

    let session = run.get("s1");
    assert!(session.disconnected);
    assert_eq!(run.texts("s1")[0], "working");
    let status = session.timeline.items().iter().find_map(|item| match item {
        Item::ToolCall(call) => Some(call.status),
        _ => None,
    });
    assert_eq!(status, Some(ToolStatus::Stopped));
    assert!(run.state.status_row(Instant::now()).is_none());
    assert_eq!(
        run.state.placeholder().as_deref(),
        Some("The agent exited · /restart")
    );
}

// Scenario: sessions > Sessions after the agent exits > Permission dialog is open
fn an_exit_closes_the_permission_dialog_and_answers_nothing(version: Version) {
    let mut run = Loop::connect(version, can(true, &[]), |_| {});
    run.ready("s1");
    run.line(&permission_request(
        77,
        "s1",
        json!({ "toolCallId": "t1", "title": "rm", "status": "pending" }),
        json!([{ "optionId": "a", "name": "Allow", "kind": "allow_once" }]),
    ));
    assert_eq!(run.get("s1").requests.len(), 1);
    let lines = run.lines.len();

    run.exit_agent();

    assert!(run.get("s1").requests.is_empty());
    assert_eq!(run.lines.len(), lines, "lott sent no answer");
}

fn say_hello(run: &mut Loop) {
    run.line(&agent_message_chunk("s1", "hello"));
}

// Scenario: sessions > Sessions after a restart > Agent can resume
fn a_restart_resumes_the_session_and_keeps_the_timeline(version: Version) {
    let mut run = Loop::connect(version, can(false, &["resume"]), |_| {});
    run.ready("s1");
    say_hello(&mut run);
    run.exit_agent();

    run.restart(can(false, &["resume"]));
    run.answer("session/resume", json!({}));

    assert_eq!(run.last("session/resume")["params"]["sessionId"], "s1");
    assert!(run.texts("s1").contains(&"hello".to_owned()));
    assert!(!run.texts("s1").contains(&EARLIER_HIDDEN.to_owned()));
}

// Scenario: sessions > Sessions after a restart > Agent can only load
// Only v1: the scenario names a v1 agent and `session/load`.
#[test]
fn a_restart_loads_the_session_and_builds_the_timeline_from_the_replay() {
    let version = Version::V1;
    let mut run = Loop::connect(version, can(true, &[]), |_| {});
    run.ready("s1");
    say_hello(&mut run);
    run.exit_agent();

    run.restart(can(true, &[]));
    run.line(&user_message_chunk("s1", "replayed"));
    run.answer(run.open(), json!({}));

    assert_eq!(run.last(run.open())["params"]["sessionId"], "s1");
    assert_eq!(run.texts("s1"), ["replayed"]);
    let kinds: Vec<MessageKind> = run
        .get("s1")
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

// Scenario: sessions > Sessions after a restart > Agent can do neither
// Only v1: a v2 agent with sessions can always resume them (acp-v2,
// Capabilities of version 2).
#[test]
fn a_restart_makes_a_new_session_with_the_draft_when_the_agent_cannot_open() {
    let version = Version::V1;
    let mut run = Loop::connect(version, can(false, &[]), |_| {});
    run.ready("s1");
    for c in "next".chars() {
        run.press(&c.to_string());
    }
    run.press("space");
    run.press("s");
    run.exit_agent();

    run.restart(can(false, &[]));
    run.ready("s2");

    assert_eq!(run.live(), ["s2"]);
    assert_eq!(run.state.visible().unwrap().draft.text(), "next s");
    assert!(run.sent("session/resume").is_empty() && run.sent("session/load").is_empty());
}

// Scenario: sessions > Other sessions after a restart > Three sessions before the restart
fn a_restart_keeps_only_the_visible_session_live(version: Version) {
    let mut run = Loop::connect(version, can(false, &["resume", "list"]), |_| {});
    run.ready("s1");
    run.run("session.new");
    run.ready("s2");
    run.run("session.new");
    run.ready("s3");
    run.run("session.previous");
    assert_eq!(run.state.visible().unwrap().id.0, "s2");
    run.exit_agent();

    run.restart(can(false, &["resume", "list"]));
    run.answer("session/resume", json!({}));

    assert_eq!(run.live(), ["s2"]);
    run.press("f2");
    run.answer(
        "session/list",
        json!({ "sessions": [
            { "sessionId": "s1", "cwd": "/work/app" },
            { "sessionId": "s2", "cwd": "/work/app" },
            { "sessionId": "s3", "cwd": "/work/app" },
        ] }),
    );
    let view = run.state.session_list().expect("the list is open");
    let stored: Vec<String> = view
        .rows
        .iter()
        .filter_map(|row| match row {
            lott_core::SessionListRow::Stored { id, .. } => Some(id.0.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(stored, ["s1", "s3"]);
}

// Scenario: sessions > Other sessions after a restart > Open fails after the restart
fn a_failed_reopen_makes_a_new_session_with_a_note(version: Version) {
    let mut run = Loop::connect(version, can(false, &["resume", "list"]), |_| {});
    run.ready("s1");
    run.exit_agent();

    run.restart(can(false, &["resume", "list"]));
    run.answer_error("session/resume", -32002, "not found");
    run.ready("s2");

    assert_eq!(run.texts("s2"), ["The agent does not know this session"]);
    assert_ne!(run.state.focus(), Focus::Overlay(Overlay::SessionList));
}

in_both_versions!(
    continue_reads_all_pages_and_opens_the_newest_session,
    continue_stops_after_one_thousand_sessions,
    continue_with_an_empty_list_makes_a_session_with_a_note,
    resume_by_id_uses_the_directory_of_the_index_entry,
    resume_with_no_id_opens_the_session_list,
    escape_in_the_resume_list_makes_a_new_session,
    a_failed_list_makes_a_new_session_with_the_error_text,
    the_first_prompt_goes_to_the_first_new_session_only,
    the_first_prompt_waits_for_the_stored_session_to_open,
    the_first_prompt_is_lost_when_the_stored_session_does_not_open,
    an_open_error_at_the_start_has_one_note,
    no_prompt_goes_out_when_initialize_answers_with_an_error,
    a_page_that_crosses_one_thousand_sessions_is_cut_at_one_thousand,
    a_session_with_a_prompt_has_a_resume_line,
    the_lines_follow_the_order_of_creation,
    a_disconnected_session_has_a_resume_line,
    each_word_of_the_agent_part_is_quoted_for_a_shell,
    a_named_agent_is_its_name_in_the_line,
    a_session_with_no_prompt_has_no_line,
    the_setting_turns_the_lines_off,
    an_exit_in_a_turn_keeps_the_timeline_and_stops_the_tool_calls,
    an_exit_closes_the_permission_dialog_and_answers_nothing,
    a_restart_resumes_the_session_and_keeps_the_timeline,
    a_restart_keeps_only_the_visible_session_live,
    a_failed_reopen_makes_a_new_session_with_a_note,
);
