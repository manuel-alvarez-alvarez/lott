//! The `acp-v2` capability: lines in, lines and model state out.
//!
//! Most tests drive the v2 machine and the state of `lott-core` together: the
//! state sends its commands to the machine, and the machine sends its events
//! to the state. The tests of the process run the adapter on a real agent
//! process. This test binary is also that agent: with the argument
//! `--fake-agent <script>`, `main` runs the script of the fake agent.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use libtest_mimic::Trial;
use lott_acp::Acp;
use lott_acp::v2::{CANCELLED, Machine, Output, SPEAKS_V1};
use lott_core::model::{
    Activity, BackgroundWork, CompactionStatus, ConfigValue, ContentBlock, Cost, EntryStatus, Item,
    ItemKey, LocalId, Message, MessageKind, Plan, Priority, PromptId, ReportedState, RequestKind,
    Session, SessionEvent, SessionUpdate, StopReason, ToolCall, ToolContent, ToolKind, ToolStatus,
};
use lott_core::settings::Protocol;
use lott_core::{
    AgentCommand, AgentEvent, AgentLink, AgentPort, AuthKind, Event, FailureKind, Key, KeyCode,
    ModelCommand, OptionValue, State, action,
};
use lott_fake_agent::{
    Record, Script, Step, initialize_result_v2, message_v2, request, session_update,
    state_update_v2, terminal_update_v2,
};
use serde_json::{Value, json};

use crate::FAKE_AGENT;
const TIMEOUT: Duration = Duration::from_secs(10);
const CWD: &str = "/work/app";

macro_rules! trials {
    ($($name:ident),* $(,)?) => {
        vec![$(test_trial!(stringify!($name), || {
            $name();
            Ok(())
        })),*]
    };
}

/// The trials of this module.
pub fn trials() -> Vec<Trial> {
    let tests = trials![
        initialize_has_the_v2_parameters,
        version_2_connects_with_its_capabilities,
        version_3_fails_the_handshake_and_stops_the_agent,
        version_1_starts_a_second_agent_for_v1,
        a_failed_second_agent_starts_no_third_agent,
        unsupported_version_lists_the_versions_of_the_agent,
        unsupported_version_without_data_names_only_the_request,
        the_title_is_the_name_of_the_agent,
        without_information_the_program_is_the_name,
        each_absent_capability_keeps_its_methods_and_content,
        an_empty_session_object_lists_sessions_and_has_no_delete,
        a_boolean_capability_is_absent,
        without_sessions_no_session_method_is_sent,
        a_file_request_gets_method_not_found,
        modes_give_no_config_option,
        a_request_with_a_null_id_gets_invalid_request,
        a_batch_gets_one_invalid_request,
        a_setup_result_sets_the_options_and_the_commands,
        a_setup_result_keeps_the_activity,
        the_replay_ends_at_its_marker,
        resume_asks_for_a_replay_from_the_start,
        an_error_in_the_replay_keeps_the_items_and_writes_a_note,
        an_error_before_the_replay_writes_no_note,
        each_prompt_has_a_new_key,
        send_now_sends_the_prompt_at_once_without_a_cancel,
        enter_in_a_running_session_queues_the_prompt,
        the_response_and_then_the_user_message_make_one_item,
        the_user_message_and_then_the_response_make_one_item,
        an_error_returns_a_busy_prompt_to_the_queue,
        a_cancel_marks_the_prompt_not_sent,
        each_state_has_its_activity,
        an_unknown_state_is_busy_without_an_error,
        a_request_in_an_idle_session_requires_action_until_the_answer,
        a_turn_ends_with_its_stop_reason,
        a_failed_turn_has_its_error,
        idle_without_a_stop_reason_ends_a_turn,
        a_second_idle_ends_no_turn_and_applies_its_background,
        each_background_value_has_its_effect,
        a_background_item_of_an_unknown_type_stays,
        a_whole_message_replaces_the_streamed_content,
        a_null_content_empties_the_message,
        one_id_for_two_kinds_makes_two_items,
        chunks_join_their_message,
        a_chunk_without_an_id_is_malformed,
        the_first_update_makes_the_tool_call,
        null_clears_a_tool_call_field,
        an_absent_field_keeps_its_value,
        a_content_chunk_appends_an_item,
        a_content_chunk_makes_the_tool_call,
        an_unknown_status_is_in_progress,
        an_unknown_kind_stays_as_text,
        paused_is_not_final,
        a_tool_call_with_the_capability_gets_a_stop_request,
        a_cleared_capability_sends_no_stop_request,
        a_refused_stop_of_a_tool_call_tells_the_user,
        an_output_snapshot_replaces_the_output,
        an_exit_can_have_a_negative_code,
        the_first_terminal_update_makes_the_terminal,
        a_character_can_cross_two_chunks,
        an_output_chunk_makes_the_terminal,
        data_that_is_not_base64_is_malformed,
        a_terminal_with_the_capability_gets_a_stop_request,
        a_refused_stop_of_a_terminal_tells_the_user,
        a_move_keeps_its_old_path,
        an_unknown_operation_stays_as_text,
        a_git_patch_keeps_its_text,
        a_patch_of_another_format_keeps_its_format,
        a_diff_without_a_patch_has_no_patch,
        a_tool_call_subject_makes_the_tool_call,
        a_command_subject_has_its_command,
        an_unknown_subject_is_no_subject,
        a_cancelled_idle_confirms_the_interrupt,
        another_stop_reason_ends_the_turn_after_an_interrupt,
        an_interrupt_of_running_work_cancels_the_request,
        an_interrupt_of_idle_work_keeps_the_request,
        the_agent_withdraws_the_request_of_background_work,
        a_close_ends_open_work,
        a_select_value_sends_its_id,
        a_boolean_value_sends_its_type,
        an_option_of_an_unknown_type_is_dropped,
        a_command_with_a_text_input_has_its_hint,
        an_entry_of_another_type_is_no_command,
        a_plan_of_an_unknown_type_keeps_its_kind,
        a_cancelled_entry_keeps_its_status,
        an_unknown_priority_stays_unknown,
        a_notice_makes_a_notice_item,
        a_compaction_update_without_a_status_keeps_it,
        a_null_compaction_status_is_in_progress,
        a_cursor_update_makes_the_cursor_with_no_capability,
        the_last_state_source_gives_the_child_activity,
        each_unknown_value_has_its_effect,
        an_unknown_stop_reason_ends_the_turn_as_text,
        a_state_update_without_a_state_is_malformed,
        a_terminal_update_without_an_id_is_malformed,
        a_meta_patch_changes_nothing,
        the_cost_keeps_clears_or_replaces,
        a_terminal_method_has_its_environment_list,
        an_agent_method_sends_auth_login,
        without_auth_methods_there_is_no_logout,
        shared_request_ids,
        shared_permission_answer,
        shared_question_from_the_agent,
        shared_question_answer,
        shared_malformed_request_from_the_agent,
        shared_request_for_an_unknown_session,
        shared_request_that_the_agent_withdraws,
        shared_methods_that_lott_does_not_serve,
        shared_unknown_notifications,
        shared_session_information_update,
        shared_notice_update,
        shared_subagent_update,
        shared_activity_of_a_child_session,
        shared_session_messages,
        shared_prompt_suggestions_update,
        shared_update_for_an_unknown_session,
        shared_child_session_routing,
        shared_malformed_list_item,
        shared_cancel_of_a_request_of_lott,
        shared_error_text,
        a_v2_error_marks_the_message_not_sent_and_writes_the_note,
        a_v2_prompt_into_a_busy_turn_joins_the_timeline_at_its_end_when_taken,
        a_turn_end_in_a_replay_raises_no_event,
        a_v2_state_that_needs_the_user_raises_needs_you_one_time,
        a_v2_state_after_a_waiting_request_raises_no_second_needs_you,
        the_background_row_counts_three_types,
        the_background_row_has_the_word_of_each_row,
        an_empty_background_list_shows_no_row,
        a_state_with_no_background_shows_no_row,
        a_tool_call_subject_with_a_diff_shows_the_diff_in_the_dialog,
        an_extension_request_gets_method_not_found,
    ];
    tests
}

// The harness: the machine and the state of `lott-core` in one loop.

struct Loop {
    machine: Machine,
    state: State,
    /// Each message that `lott` sent, in order.
    lines: Vec<Value>,
    events: Vec<AgentEvent>,
    ignored: Vec<String>,
    failed: Option<String>,
    downgraded: bool,
}

impl Loop {
    /// A machine that sent `initialize`, before the response.
    fn new(program: &str) -> Self {
        let mut machine = Machine::new(program);
        let start = machine.start();
        let mut this = Loop {
            machine,
            state: State::default(),
            lines: Vec::new(),
            events: Vec::new(),
            ignored: Vec::new(),
            failed: None,
            downgraded: false,
        };
        this.state.set_directory(CWD.into());
        this.absorb(start);
        this
    }

    /// A machine that got `result` for `initialize`.
    fn with_result(result: Value) -> Self {
        let mut this = Self::new("fake-agent");
        this.respond(1, result);
        this
    }

    /// A connected agent with these capabilities. The state asks for the
    /// first session at once.
    fn agent(capabilities: Value) -> Self {
        Self::with_result(initialize_result_v2(capabilities))
    }

    /// A connected agent with sessions and the live session `s1`.
    fn session() -> Self {
        Self::session_with(json!({ "session": {} }))
    }

    fn session_with(capabilities: Value) -> Self {
        let mut this = Self::agent(capabilities);
        let id = this.id_of("session/new");
        this.respond(id, json!({ "sessionId": "s1" }));
        this
    }

    fn absorb(&mut self, outputs: Vec<Output>) {
        for output in outputs {
            match output {
                Output::Line(line) => self.lines.push(serde_json::from_str(&line).unwrap()),
                Output::Event(event) => {
                    self.events.push(event.clone());
                    self.state.update(Event::Agent(event));
                }
                Output::Ignored(line) => self.ignored.push(line),
                Output::HandshakeFailed(cause) => self.failed = Some(cause),
                Output::Downgrade => self.downgraded = true,
            }
        }
        // The state sends its commands, as the terminal loop does.
        for command in self.state.take_commands() {
            let outputs = self.machine.command(command);
            self.absorb(outputs);
        }
    }

    fn line(&mut self, line: &str) {
        let outputs = self.machine.receive(line);
        self.absorb(outputs);
    }

    fn command(&mut self, command: ModelCommand) {
        let outputs = self.machine.command(command);
        self.absorb(outputs);
    }

    fn respond(&mut self, id: u64, result: Value) {
        self.line(&json!({ "jsonrpc": "2.0", "id": id, "result": result }).to_string());
    }

    fn respond_error(&mut self, id: u64, code: i64, message: &str) {
        let error = json!({ "code": code, "message": message });
        self.line(&json!({ "jsonrpc": "2.0", "id": id, "error": error }).to_string());
    }

    fn update(&mut self, session: &str, update: Value) {
        self.line(&session_update(session, update));
    }

    fn report(&mut self, fields: Value) {
        self.line(&state_update_v2("s1", fields));
    }

    fn key(&mut self, name: &str) {
        let key = Key::parse(name).expect("a key name");
        let outputs = Vec::new();
        self.state.update(Event::Key(key));
        self.absorb(outputs);
    }

    fn type_text(&mut self, text: &str) {
        for c in text.chars() {
            self.state.update(Event::Key(Key::plain(KeyCode::Char(c))));
        }
    }

    fn run(&mut self, id: &str) {
        self.state
            .update(Event::Run(action::action(id).expect("the action exists")));
        self.absorb(Vec::new());
    }

    /// The messages with this method that `lott` sent.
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
        self.last(method)["id"]
            .as_u64()
            .expect("a request has an ID")
    }

    /// The responses that `lott` sent for the agent request `id`.
    fn responses(&self, id: impl Into<Value>) -> Vec<&Value> {
        let id = id.into();
        self.lines
            .iter()
            .filter(|m| m["id"] == id && m.get("method").is_none())
            .collect()
    }

    fn get(&self, id: &str) -> &Session {
        self.state
            .sessions()
            .get(&id.into())
            .unwrap_or_else(|| panic!("the session {id} exists"))
    }

    fn s1(&self) -> &Session {
        self.get("s1")
    }

    fn tool(&self, id: &str) -> &ToolCall {
        match self.s1().timeline.get(&ItemKey::ToolCall(id.into())) {
            Some(Item::ToolCall(call)) => call,
            _ => panic!("the tool call {id} exists"),
        }
    }

    fn tool_update(&mut self, fields: Value) {
        let mut update = json!({ "sessionUpdate": "tool_call_update" });
        for (key, value) in fields.as_object().unwrap() {
            update[key] = value.clone();
        }
        self.update("s1", update);
    }

    /// The session updates since `mark`.
    fn updates_since(&self, mark: usize) -> Vec<&SessionUpdate> {
        self.events[mark..]
            .iter()
            .filter_map(|event| match event {
                AgentEvent::Session(SessionEvent::Update { update, .. }) => Some(update),
                _ => None,
            })
            .collect()
    }

    fn messages(&self, kind: MessageKind) -> Vec<&Message> {
        self.s1()
            .timeline
            .items()
            .iter()
            .filter_map(|item| match item {
                Item::Message(message) if message.kind == kind => Some(message),
                _ => None,
            })
            .collect()
    }

    fn footer(&self) -> Option<&str> {
        self.state.footer_message()
    }

    fn terminal_output(&self, id: &str) -> String {
        self.s1().terminals[&id.into()].output_text()
    }

    /// A tool call `call_1` of `s1` with these fields.
    fn with_call(fields: Value) -> Self {
        let mut this = Self::session();
        let mut update = json!({ "toolCallId": "call_1" });
        for (key, value) in fields.as_object().unwrap() {
            update[key] = value.clone();
        }
        this.tool_update(update);
        this
    }
}

fn text(text: &str) -> Value {
    json!({ "type": "text", "text": text })
}

fn blocks_text(blocks: &[ContentBlock]) -> String {
    blocks
        .iter()
        .map(|block| match block {
            ContentBlock::Text(text) => text.clone(),
            other => format!("{other:?}"),
        })
        .collect()
}

fn permission_params(session: &str, extra: Value) -> Value {
    let mut params = json!({
        "sessionId": session,
        "title": "Allow?",
        "options": [
            { "optionId": "yes", "name": "Yes", "kind": "allow_once" },
            { "optionId": "no", "name": "No", "kind": "reject_once" },
        ],
    });
    for (key, value) in extra.as_object().unwrap() {
        params[key] = value.clone();
    }
    params
}

fn diff_item(change: Value, patch: Option<Value>) -> Value {
    let mut item = json!({ "type": "diff", "changes": [change] });
    if let Some(patch) = patch {
        item["patch"] = patch;
    }
    item
}

fn the_diff(run: &Loop) -> lott_core::model::PatchDiff {
    match &run.tool("call_1").content[..] {
        [ToolContent::Patch(diff)] => diff.clone(),
        other => panic!("one v2 diff: {other:?}"),
    }
}

// Initialize parameters of version 2

// Scenario: acp-v2 > Initialize parameters of version 2 > Parameters of the request
fn initialize_has_the_v2_parameters() {
    let run = Loop::new("fake-agent");
    let initialize = run.last("initialize");
    assert_eq!(initialize["id"], 1);
    assert_eq!(
        initialize["params"],
        json!({
            "protocolVersion": 2,
            "info": { "name": "lott", "version": "0.1.0" },
            "capabilities": {
                "auth": { "terminal": {} },
                "elicitation": { "form": {}, "url": {} },
                "session": { "promptSuggestions": {} }
            }
        })
    );
}

// Version of the response

// Scenario: acp-v2 > Version of the response > Agent selects version 2
fn version_2_connects_with_its_capabilities() {
    let run = Loop::agent(json!({ "session": { "fork": {} } }));
    assert!(matches!(
        run.state.connection(),
        lott_core::Connection::Connected { .. }
    ));
    assert!(run.state.abilities().fork_session);
    assert!(run.state.abilities().list_sessions);
    assert!(!run.state.abilities().delete_session);
}

// Scenario: acp-v2 > Version of the response > Agent selects version 3
fn version_3_fails_the_handshake_and_stops_the_agent() {
    let script = Script::new()
        .then(Step::Record {
            path: "agents.jsonl".into(),
        })
        .handshake(json!({ "protocolVersion": 3 }));
    let agent = FakeAgent::start(&script);
    let failure = agent.wait_for_failure();
    assert_eq!(
        failure.to_string(),
        "Handshake failed: unsupported protocol version 3"
    );
    let pid = agent.records()[0].pid;
    assert!(!process_runs(pid), "the agent process stopped");
    agent.stop();
}

// Agent that selects version 1

// Scenario: acp-v2 > Agent that selects version 1 > Agent of version 1
// Scenario: agent-connection > Agent start thread > Agent of version 1 after a downgrade
fn version_1_starts_a_second_agent_for_v1() {
    let second = vec![
        Step::Record {
            path: "agents.jsonl".into(),
        },
        Step::Read {
            save: Some("second.jsonl".into()),
        },
        Step::Respond {
            result: json!({ "protocolVersion": 1, "agentCapabilities": {}, "authMethods": [] }),
        },
        Step::Read { save: None },
        Step::Respond {
            result: json!({ "sessionId": "s1" }),
        },
        Step::ReadAll { save: None },
    ];
    let agent = FakeAgent::start(&downgrade_script(second));
    agent.wait_for("the v1 handshake", |e| {
        matches!(e, AgentEvent::Connected { .. })
    });
    let records = agent.records();
    assert_eq!(records.len(), 2, "two agent processes");
    assert!(
        !process_runs(records[0].pid),
        "the first agent process stopped"
    );
    let initialize: Value = serde_json::from_str(&agent.lines("second.jsonl")[0]).unwrap();
    assert_eq!(initialize["params"]["protocolVersion"], 1);
    assert!(initialize["params"]["clientCapabilities"].is_object());
    // No failure while the first process stops: the screen shows `Connecting`.
    assert!(
        !agent
            .events()
            .iter()
            .any(|e| matches!(e, AgentEvent::Failed(_)))
    );
    agent.link.send(ModelCommand::NewSession {
        local: LocalId(1),
        cwd: CWD.into(),
        additional_directories: Vec::new(),
    });
    agent.wait_for("the note in the first session", |e| {
        matches!(
            e,
            AgentEvent::Session(SessionEvent::Update {
                session,
                update: SessionUpdate::Note(note),
                ..
            }) if session.0 == "s1" && note.text == SPEAKS_V1
        )
    });
    agent.stop();
}

// Scenario: acp-v2 > Agent that selects version 1 > Second process fails
fn a_failed_second_agent_starts_no_third_agent() {
    let second = vec![
        Step::Record {
            path: "agents.jsonl".into(),
        },
        Step::Read { save: None },
        Step::RespondError {
            code: -32603,
            message: "boom".into(),
        },
    ];
    let agent = FakeAgent::start(&downgrade_script(second));
    let failure = agent.wait_for_failure();
    let text = failure.to_string();
    assert!(text.starts_with("Handshake failed"), "{text}");
    assert!(text.contains("-32603"), "{text}");
    thread::sleep(Duration::from_millis(300));
    assert_eq!(agent.records().len(), 2, "no third agent process");
    agent.stop();
}

/// A script whose first process selects version 1, and whose second
/// process runs `second`.
fn downgrade_script(second: Vec<Step>) -> Script {
    Script::new()
        .then(Step::IfFileExists {
            path: "marker".into(),
            then: second,
        })
        .then(Step::Touch {
            path: "marker".into(),
        })
        .then(Step::Record {
            path: "agents.jsonl".into(),
        })
        .handshake(json!({ "protocolVersion": 1, "agentCapabilities": {} }))
        .then(Step::ReadAll { save: None })
}

// Unsupported version error

// Scenario: acp-v2 > Unsupported version error > Agent supports a later version only
fn unsupported_version_lists_the_versions_of_the_agent() {
    let mut run = Loop::new("fake-agent");
    let error = json!({ "code": -32022, "message": "unsupported", "data": { "requested": 2, "supported": [3, 4] } });
    run.line(&json!({ "jsonrpc": "2.0", "id": 1, "error": error }).to_string());
    let cause = run.failed.clone().expect("the handshake failed");
    let screen = FailureKind::Handshake { cause }.to_string();
    assert_eq!(
        screen,
        "Handshake failed: unsupported protocol version 2 (agent supports: 3, 4)"
    );
    assert!(!run.downgraded, "no second agent process");
}

// Scenario: acp-v2 > Unsupported version error > Error without data
fn unsupported_version_without_data_names_only_the_request() {
    let mut run = Loop::new("fake-agent");
    run.respond_error(1, -32022, "unsupported");
    assert_eq!(
        run.failed.as_deref(),
        Some("unsupported protocol version 2")
    );
}

// Agent information of version 2

// Scenario: acp-v2 > Agent information of version 2 > Agent with a title
fn the_title_is_the_name_of_the_agent() {
    let mut result = initialize_result_v2(json!({ "session": {} }));
    result["info"] = json!({ "name": "fake", "title": "Fake Agent", "version": "2.0.0" });
    let run = Loop::with_result(result);
    assert_eq!(
        run.state.connection(),
        &lott_core::Connection::Connected {
            name: "Fake Agent".into()
        }
    );
}

// Scenario: acp-v2 > Agent information of version 2 > Agent without information
fn without_information_the_program_is_the_name() {
    // The process gives the machine the file name of `/opt/bin/fake-agent`.
    let mut run = Loop::new("fake-agent");
    run.respond(
        1,
        json!({ "protocolVersion": 2, "capabilities": { "session": {} } }),
    );
    assert_eq!(
        run.state.connection(),
        &lott_core::Connection::Connected {
            name: "fake-agent".into()
        }
    );
}

// Capabilities of version 2

// Scenario: acp-v2 > Capabilities of version 2 > Capability table
fn each_absent_capability_keeps_its_methods_and_content() {
    let mut run = Loop::session();
    run.command(ModelCommand::DeleteSession("old".into()));
    run.command(ModelCommand::ForkSession {
        local: LocalId(9),
        id: "s1".into(),
        cwd: CWD.into(),
        additional_directories: Vec::new(),
        cursor: None,
    });
    run.command(ModelCommand::SetTitle {
        session: "s1".into(),
        title: "New".into(),
    });
    run.command(ModelCommand::Logout);
    run.command(ModelCommand::NewSession {
        local: LocalId(10),
        cwd: CWD.into(),
        additional_directories: vec!["/work/lib".into()],
    });
    for method in [
        "session/delete",
        "session/fork",
        "session/set_title",
        "auth/logout",
    ] {
        assert!(run.sent(method).is_empty(), "{method}");
    }
    assert!(
        run.last("session/new")["params"]
            .get("additionalDirectories")
            .is_none()
    );
    run.command(ModelCommand::Prompt {
        session: "s1".into(),
        prompt: PromptId(1),
        content: vec![
            ContentBlock::Text("look".into()),
            ContentBlock::Image {
                mime_type: "image/png".into(),
                size: 1,
                data: Some(vec![1u8].into()),
            },
            ContentBlock::Resource {
                uri: "file:///a".into(),
                mime_type: None,
                body: lott_core::model::ResourceBody::Text("a".into()),
            },
            ContentBlock::Audio {
                mime_type: "audio/wav".into(),
                size: 4,
                data: None,
            },
        ],
    });
    // No `image`, no `resource` and no `audio` block goes without its capability.
    assert!(!run.state.abilities().audio_prompt);
    assert_eq!(
        run.last("session/prompt")["params"]["prompt"],
        json!([text("look")])
    );
    // With each capability, each row applies.
    let mut full = Loop::session_with(json!({ "session": {
        "delete": {}, "fork": {}, "title": {}, "additionalDirectories": {},
        "prompt": { "image": {}, "embeddedContext": {} },
    } }));
    full.command(ModelCommand::DeleteSession("old".into()));
    full.command(ModelCommand::SetTitle {
        session: "s1".into(),
        title: "New".into(),
    });
    assert_eq!(full.sent("session/delete").len(), 1);
    assert_eq!(full.sent("session/set_title").len(), 1);
    assert!(full.state.abilities().fork_session);
    assert!(full.state.abilities().additional_directories);
    assert!(full.state.abilities().image_prompt);
    assert!(full.state.abilities().embedded_context);
}

// Scenario: acp-v2 > Capabilities of version 2 > Agent with sessions and no delete
fn an_empty_session_object_lists_sessions_and_has_no_delete() {
    let mut run = Loop::session();
    run.run("session.list");
    assert_eq!(run.sent("session/list").len(), 1);
    // The action `session.delete` needs the ability `delete`.
    assert!(!run.state.abilities().delete_session);
}

// Scenario: acp-v2 > Capabilities of version 2 > Boolean in place of an object
fn a_boolean_capability_is_absent() {
    let mut run = Loop::session_with(json!({ "session": { "prompt": { "image": true } } }));
    assert!(!run.state.abilities().image_prompt);
    run.command(ModelCommand::Prompt {
        session: "s1".into(),
        prompt: PromptId(1),
        content: vec![ContentBlock::Image {
            mime_type: "image/png".into(),
            size: 1,
            data: Some(vec![1u8].into()),
        }],
    });
    assert_eq!(run.last("session/prompt")["params"]["prompt"], json!([]));
}

// Agent without sessions

// Scenario: acp-v2 > Agent without sessions > Result without the session capability
fn without_sessions_no_session_method_is_sent() {
    let mut run = Loop::agent(json!({}));
    run.command(ModelCommand::NewSession {
        local: LocalId(1),
        cwd: CWD.into(),
        additional_directories: Vec::new(),
    });
    run.command(ModelCommand::ListSessions {
        cwd: None,
        cursor: None,
        archived: false,
    });
    run.command(ModelCommand::OpenSession {
        id: "old".into(),
        cwd: CWD.into(),
        additional_directories: Vec::new(),
    });
    assert!(
        run.lines
            .iter()
            .all(|m| !m["method"].as_str().unwrap_or("").starts_with("session/")),
        "{:?}",
        run.lines
    );
    assert!(run.state.abilities().no_sessions);
}

// Methods that version 2 does not have

// Scenario: acp-v2 > Methods that version 2 does not have > Agent asks for a file
fn a_file_request_gets_method_not_found() {
    let mut run = Loop::session();
    for (id, method) in [
        (4, "fs/read_text_file"),
        (5, "fs/write_text_file"),
        (6, "terminal/create"),
    ] {
        run.line(&request(
            id,
            method,
            json!({ "sessionId": "s1", "path": "/a" }),
        ));
        let responses = run.responses(id);
        assert_eq!(responses.len(), 1, "{method}");
        assert_eq!(responses[0]["error"]["code"], -32601, "{method}");
    }
    // `lott` sends none of the methods that v2 does not have.
    run.command(ModelCommand::SetOption {
        session: "s1".into(),
        option: "mode".into(),
        value: OptionValue::Select("plan".into()),
    });
    run.command(ModelCommand::Authenticate {
        method: "api-key".into(),
    });
    for method in [
        "session/load",
        "session/set_mode",
        "authenticate",
        "logout",
        "_session/steering",
    ] {
        assert!(run.sent(method).is_empty(), "{method}");
    }
}

// Scenario: acp-v2 > Methods that version 2 does not have > Modes in a setup result
fn modes_give_no_config_option() {
    let mut run = Loop::agent(json!({ "session": {} }));
    let id = run.id_of("session/new");
    let modes =
        json!({ "currentModeId": "code", "availableModes": [{ "id": "code", "name": "Code" }] });
    run.respond(
        id,
        json!({ "sessionId": "s1", "modes": modes, "configOptions": [] }),
    );
    assert!(run.s1().config_options.is_empty());
}

// JSON-RPC rules of version 2

// Scenario: acp-v2 > JSON-RPC rules of version 2 > Request with a null ID
fn a_request_with_a_null_id_gets_invalid_request() {
    let mut run = Loop::session();
    let before = run.lines.len();
    run.line(r#"{"jsonrpc":"2.0","id":null,"method":"session/request_permission","params":{}}"#);
    let sent = &run.lines[before..];
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0]["error"]["code"], -32600);
    assert_eq!(sent[0]["id"], Value::Null);
    assert!(run.s1().requests.is_empty(), "no dialog opens");
}

// Scenario: acp-v2 > JSON-RPC rules of version 2 > Batch
fn a_batch_gets_one_invalid_request() {
    let mut run = Loop::session();
    let before = run.lines.len();
    let batch = json!([
        { "jsonrpc": "2.0", "method": "session/update", "params": { "sessionId": "s1",
          "update": { "sessionUpdate": "agent_message_chunk", "messageId": "m1", "content": text("A") } } },
        { "jsonrpc": "2.0", "method": "session/update", "params": { "sessionId": "s1",
          "update": { "sessionUpdate": "agent_message_chunk", "messageId": "m1", "content": text("B") } } },
    ]);
    run.line(&batch.to_string());
    let sent = &run.lines[before..];
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0]["error"]["code"], -32600);
    assert_eq!(sent[0]["id"], Value::Null);
    assert!(
        run.messages(MessageKind::Agent).is_empty(),
        "no message applies"
    );
}

// Session setup of version 2

// Scenario: acp-v2 > Session setup of version 2 > New session with commands
fn a_setup_result_sets_the_options_and_the_commands() {
    let mut run = Loop::agent(json!({ "session": {} }));
    let id = run.id_of("session/new");
    let model = json!({ "type": "select", "configId": "model", "name": "Model", "currentValue": "opus",
        "options": [{ "value": "opus", "name": "Opus" }] });
    let web = json!({ "type": "command", "name": "web", "description": "Search" });
    run.respond(
        id,
        json!({ "sessionId": "s1", "configOptions": [model], "availableCommands": [web] }),
    );
    let ids: Vec<&str> = run
        .s1()
        .config_options
        .iter()
        .map(|o| o.id.as_str())
        .collect();
    assert_eq!(ids, ["model"]);
    let names: Vec<&str> = run.s1().commands.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names, ["web"]);
}

// Scenario: acp-v2 > Session setup of version 2 > State before the setup result
fn a_setup_result_keeps_the_activity() {
    let mut run = Loop::session();
    run.command(ModelCommand::OpenSession {
        id: "s2".into(),
        cwd: CWD.into(),
        additional_directories: Vec::new(),
    });
    let id = run.id_of("session/resume");
    run.line(&state_update_v2("s2", json!({ "state": "running" })));
    run.respond(id, json!({ "configOptions": [] }));
    assert_eq!(run.get("s2").activity(), Activity::Running);
}

// Open a stored session with a replay

// Scenario: acp-v2 > Open a stored session with a replay > Replay with a marker
fn the_replay_ends_at_its_marker() {
    let mut run = Loop::session();
    run.command(ModelCommand::OpenSession {
        id: "s2".into(),
        cwd: CWD.into(),
        additional_directories: Vec::new(),
    });
    let mark = run.events.len();
    run.line(&message_v2("s2", "user_message", "u1", "fix it"));
    run.line(&message_v2("s2", "agent_message", "m1", "done"));
    run.update("s2", json!({ "sessionUpdate": "replay_complete" }));
    run.line(&state_update_v2("s2", json!({ "state": "running" })));
    let times: Vec<bool> = run.events[mark..]
        .iter()
        .filter_map(|event| match event {
            AgentEvent::Session(SessionEvent::Update { time, .. }) => Some(time.is_some()),
            _ => None,
        })
        .collect();
    // The two messages are history. The state after the marker is current.
    assert_eq!(times, [false, false, true]);
    let items = run.get("s2").timeline.items().len();
    assert_eq!(items, 2);
    assert_eq!(run.get("s2").activity(), Activity::Running);
}

// Scenario: acp-v2 > Open a stored session with a replay > Parameters of the request
fn resume_asks_for_a_replay_from_the_start() {
    let mut run = Loop::session();
    run.command(ModelCommand::OpenSession {
        id: "s2".into(),
        cwd: "/work/app".into(),
        additional_directories: Vec::new(),
    });
    assert_eq!(
        run.last("session/resume")["params"],
        json!({ "sessionId": "s2", "cwd": "/work/app", "mcpServers": [], "replayFrom": { "type": "start" } })
    );
}

// History that is cut

fn opening() -> Loop {
    let mut run = Loop::session();
    run.command(ModelCommand::OpenSession {
        id: "s2".into(),
        cwd: CWD.into(),
        additional_directories: Vec::new(),
    });
    run
}

fn timeline_notes(session: &Session) -> Vec<String> {
    session
        .timeline
        .items()
        .iter()
        .filter_map(|item| match item {
            Item::Note(note) => Some(note.text.clone()),
            _ => None,
        })
        .collect()
}

// Scenario: acp-v2 > History that is cut > Error in the middle of a replay
fn an_error_in_the_replay_keeps_the_items_and_writes_a_note() {
    let mut run = opening();
    let id = run.id_of("session/resume");
    run.line(&message_v2("s2", "agent_message", "m1", "one"));
    run.line(&message_v2("s2", "agent_message", "m2", "two"));
    run.respond_error(id, -32603, "boom");
    let session = run.get("s2");
    let items = session.timeline.items();
    assert!(matches!(&items[0], Item::Message(m) if blocks_text(&m.content) == "one"));
    assert!(matches!(&items[1], Item::Message(m) if blocks_text(&m.content) == "two"));
    assert!(
        matches!(items.last(), Some(Item::Note(note)) if note.text == "The history is not complete")
    );
}

// Scenario: acp-v2 > History that is cut > Error before the first update
fn an_error_before_the_replay_writes_no_note() {
    let mut run = opening();
    let id = run.id_of("session/resume");
    run.respond_error(id, -32002, "not found");
    if let Some(session) = run.state.sessions().get(&"s2".into()) {
        assert!(
            !timeline_notes(session)
                .iter()
                .any(|n| n == "The history is not complete")
        );
    }
    assert!(
        !run.events
            .iter()
            .any(|e| matches!(e, AgentEvent::Session(SessionEvent::HistoryCut { .. })))
    );
}

// Prompt request of version 2

fn send(run: &mut Loop, text: &str) {
    run.type_text(text);
    run.key("enter");
}

// Scenario: acp-v2 > Prompt request of version 2 > Key of a prompt
fn each_prompt_has_a_new_key() {
    let mut run = Loop::session();
    send(&mut run, "one");
    let id = run.id_of("session/prompt");
    run.respond(id, json!({}));
    run.report(json!({ "state": "running" }));
    run.report(json!({ "state": "idle", "stopReason": "end_turn" }));
    send(&mut run, "two");
    let keys: Vec<String> = run
        .sent("session/prompt")
        .iter()
        .map(|m| m["params"]["idempotencyKey"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(keys.len(), 2);
    for key in &keys {
        assert_eq!(key.len(), 36, "{key}");
        assert_eq!(key, &key.to_ascii_lowercase(), "{key}");
    }
    assert_ne!(keys[0], keys[1]);
}

// Scenario: acp-v2 > Prompt request of version 2 > Send now in a running session
// Scenario: prompt-turn > Send now > Agent of v2
fn send_now_sends_the_prompt_at_once_without_a_cancel() {
    let mut run = Loop::session();
    run.report(json!({ "state": "running" }));
    run.type_text("Use port 8080");
    run.run("prompt.send_now");
    let prompt = run.last("session/prompt");
    assert_eq!(prompt["params"]["prompt"], json!([text("Use port 8080")]));
    assert!(run.sent("session/cancel").is_empty());
}

// Scenario: acp-v2 > Prompt request of version 2 > Enter in a running session
fn enter_in_a_running_session_queues_the_prompt() {
    let mut run = Loop::session();
    run.report(json!({ "state": "running" }));
    send(&mut run, "Next step");
    assert!(run.sent("session/prompt").is_empty());
    assert_eq!(
        run.s1().queue,
        [vec![ContentBlock::Text("Next step".into())]]
    );
}

// Prompt that the agent takes

// Scenario: acp-v2 > Prompt that the agent takes > Response and then the user message
fn the_response_and_then_the_user_message_make_one_item() {
    let mut run = Loop::session();
    send(&mut run, "fix it");
    let id = run.id_of("session/prompt");
    run.respond(id, json!({ "messageId": "u1" }));
    run.line(&message_v2("s1", "user_message", "u1", "fix the test"));
    let users = run.messages(MessageKind::User);
    assert_eq!(users.len(), 1);
    assert_eq!(blocks_text(&users[0].content), "fix the test");
    // The result ends no turn.
    assert_eq!(run.s1().last_turn, None);
}

// Scenario: acp-v2 > Prompt that the agent takes > User message and then the response
fn the_user_message_and_then_the_response_make_one_item() {
    let mut run = Loop::session();
    send(&mut run, "fix it");
    let id = run.id_of("session/prompt");
    run.line(&message_v2("s1", "agent_message", "m0", "working"));
    run.line(&message_v2("s1", "user_message", "u1", "fix it"));
    run.respond(id, json!({ "messageId": "u1" }));
    let items = run.s1().timeline.items();
    let users = run.messages(MessageKind::User);
    assert_eq!(users.len(), 1);
    // The user message keeps the place of the prompt, before the agent message.
    assert!(matches!(&items[0], Item::Message(m) if m.kind == MessageKind::User));
}

// Prompt that the agent does not take

// Scenario: acp-v2 > Prompt that the agent does not take > Error on a prompt in a running session
fn an_error_returns_a_busy_prompt_to_the_queue() {
    let mut run = Loop::session();
    run.report(json!({ "state": "running" }));
    run.type_text("fix it");
    run.run("prompt.send_now");
    let id = run.id_of("session/prompt");
    run.respond_error(id, -32602, "bad");
    assert_eq!(
        run.s1().queue.first(),
        Some(&vec![ContentBlock::Text("fix it".into())])
    );
    assert_eq!(run.s1().activity(), Activity::Running);
}

// Scenario: acp-v2 > Prompt that the agent does not take > Prompt that a cancel drops
fn a_cancel_marks_the_prompt_not_sent() {
    let mut run = Loop::session();
    send(&mut run, "fix it");
    let id = run.id_of("session/prompt");
    run.report(json!({ "state": "running" }));
    run.command(ModelCommand::Interrupt("s1".into()));
    run.respond_error(id, -32800, "cancelled");
    let users = run.messages(MessageKind::User);
    assert_eq!(users[0].not_sent.as_deref(), Some(CANCELLED));
    // The error changes no activity.
    assert_eq!(run.s1().activity(), Activity::Running);
}

// Activity from state updates

// Scenario: acp-v2 > Activity from state updates > State table
fn each_state_has_its_activity() {
    let rows = [
        ("running", Activity::Running),
        ("idle", Activity::Idle),
        ("requires_action", Activity::RequiresAction),
        ("unknown", Activity::Unknown),
        ("_compacting", Activity::Busy),
    ];
    for (state, activity) in rows {
        let mut run = Loop::session();
        run.report(json!({ "state": state }));
        assert_eq!(run.s1().activity(), activity, "{state}");
    }
}

// Scenario: acp-v2 > Activity from state updates > Unknown state text
fn an_unknown_state_is_busy_without_an_error() {
    let mut run = Loop::session();
    run.report(json!({ "state": "_compacting" }));
    assert_eq!(run.s1().activity(), Activity::Busy);
    assert_eq!(run.state.error(), None);
    assert!(run.ignored.is_empty());
}

// Scenario: acp-v2 > Activity from state updates > Request for background work
fn a_request_in_an_idle_session_requires_action_until_the_answer() {
    let mut run = Loop::session();
    run.report(json!({ "state": "idle" }));
    run.line(&request(
        5,
        "session/request_permission",
        permission_params("s1", json!({})),
    ));
    assert_eq!(run.s1().activity(), Activity::RequiresAction);
    let id = run.s1().requests[0].id.clone();
    run.command(ModelCommand::AnswerPermission {
        request: id,
        option: Some("yes".into()),
    });
    assert_eq!(run.s1().activity(), Activity::Idle);
}

// Turn of version 2

// Scenario: acp-v2 > Turn of version 2 > Turn with a stop reason
fn a_turn_ends_with_its_stop_reason() {
    let mut run = Loop::session();
    run.report(json!({ "state": "running" }));
    run.report(json!({ "state": "idle", "stopReason": "end_turn" }));
    let turn = run.s1().last_turn.clone().expect("a turn ended");
    assert_eq!(turn.stop_reason, Some(StopReason::EndTurn));
}

// Scenario: acp-v2 > Turn of version 2 > Turn that fails
fn a_failed_turn_has_its_error() {
    let mut run = Loop::session();
    run.report(json!({ "state": "running" }));
    run.report(json!({ "state": "idle", "stopReason": "error",
        "error": { "code": -32603, "message": "model overloaded" } }));
    let turn = run.s1().last_turn.clone().expect("a turn ended");
    assert_eq!(
        turn.stop_reason,
        Some(StopReason::Error(Some(lott_core::model::TurnError {
            code: -32603,
            message: "model overloaded".into()
        })))
    );
}

// Scenario: acp-v2 > Turn of version 2 > Idle without a stop reason
fn idle_without_a_stop_reason_ends_a_turn() {
    let mut run = Loop::session();
    run.report(json!({ "state": "running" }));
    run.report(json!({ "state": "idle", "usage": { "inputTokens": 1, "outputTokens": 2, "totalTokens": 3 } }));
    let turn = run.s1().last_turn.clone().expect("a turn ended");
    assert_eq!(turn.stop_reason, None);
    assert_eq!(turn.usage.map(|u| u.total), Some(3));
}

// Repeated idle state

// Scenario: acp-v2 > Repeated idle state > Two idle updates
fn a_second_idle_ends_no_turn_and_applies_its_background() {
    let mut run = Loop::session();
    run.report(json!({ "state": "running" }));
    run.report(json!({ "state": "idle", "stopReason": "end_turn" }));
    let mark = run.events.len();
    run.report(
        json!({ "state": "idle", "stopReason": "end_turn", "background": [],
        "usage": { "inputTokens": 1, "outputTokens": 2, "totalTokens": 3 } }),
    );
    let updates = run.updates_since(mark);
    // The second update gives no stop reason and no token use.
    assert!(matches!(
        updates[..],
        [SessionUpdate::State(lott_core::model::StateReport {
            stop_reason: None,
            ..
        })]
    ));
    assert_eq!(run.s1().background, Some(Vec::new()));
}

// Background work

// Scenario: acp-v2 > Background work > Three states of the list
fn each_background_value_has_its_effect() {
    let rows = [
        (None, None),
        (Some(Value::Null), None),
        (Some(json!([])), Some(Vec::new())),
        (
            Some(json!([{ "type": "terminal", "terminalId": "t1" }])),
            Some(vec![BackgroundWork::Terminal("t1".into())]),
        ),
    ];
    for (background, work) in rows {
        let mut run = Loop::session();
        run.report(
            json!({ "state": "idle", "background": [{ "type": "tool_call", "toolCallId": "x" }] }),
        );
        let mut fields = json!({ "state": "idle" });
        if let Some(background) = &background {
            fields["background"] = background.clone();
        }
        run.report(fields);
        assert_eq!(run.s1().background, work, "{background:?}");
    }
}

// Scenario: acp-v2 > Background work > Item of an unknown type
fn a_background_item_of_an_unknown_type_stays() {
    let mut run = Loop::session();
    run.report(json!({ "state": "idle", "background": [{ "type": "_job", "id": "j1" }] }));
    assert_eq!(
        run.s1().background,
        Some(vec![BackgroundWork::Other("_job".into())])
    );
}

// Whole messages

// Scenario: acp-v2 > Whole messages > Message replaces the streamed content
fn a_whole_message_replaces_the_streamed_content() {
    let mut run = Loop::session();
    run.update(
        "s1",
        json!({ "sessionUpdate": "agent_message_chunk", "messageId": "m1", "content": text("Helo") }),
    );
    run.line(&message_v2("s1", "agent_message", "m2", "later"));
    run.line(&message_v2("s1", "agent_message", "m1", "Hello"));
    let agents = run.messages(MessageKind::Agent);
    assert_eq!(agents.len(), 2);
    assert_eq!(blocks_text(&agents[0].content), "Hello");
    assert_eq!(agents[0].id.as_ref().map(|id| id.0.as_str()), Some("m1"));
}

// Scenario: acp-v2 > Whole messages > Null clears the content
fn a_null_content_empties_the_message() {
    let mut run = Loop::session();
    run.line(&message_v2("s1", "agent_message", "m1", "Hello"));
    run.update(
        "s1",
        json!({ "sessionUpdate": "agent_message", "messageId": "m1", "content": null }),
    );
    let agents = run.messages(MessageKind::Agent);
    assert!(agents[0].content.is_empty());
}

// Scenario: acp-v2 > Whole messages > Same ID for two kinds
fn one_id_for_two_kinds_makes_two_items() {
    let mut run = Loop::session();
    run.line(&message_v2("s1", "agent_thought", "x1", "think"));
    run.line(&message_v2("s1", "agent_message", "x1", "say"));
    assert_eq!(run.messages(MessageKind::Thought).len(), 1);
    assert_eq!(run.messages(MessageKind::Agent).len(), 1);
}

// Message chunks of version 2

fn agent_chunk(id: &str, words: &str) -> Value {
    json!({ "sessionUpdate": "agent_message_chunk", "messageId": id, "content": text(words) })
}

// Scenario: acp-v2 > Message chunks of version 2 > Two messages in turns
fn chunks_join_their_message() {
    let mut run = Loop::session();
    run.update("s1", agent_chunk("m1", "A"));
    run.update("s1", agent_chunk("m2", "B"));
    run.update("s1", agent_chunk("m1", "C"));
    let texts: Vec<String> = run
        .messages(MessageKind::Agent)
        .iter()
        .map(|m| blocks_text(&m.content))
        .collect();
    assert_eq!(texts, ["AC", "B"]);
}

// Scenario: acp-v2 > Message chunks of version 2 > Chunk without an ID
fn a_chunk_without_an_id_is_malformed() {
    let mut run = Loop::session();
    let line = session_update(
        "s1",
        json!({ "sessionUpdate": "agent_message_chunk", "content": text("A") }),
    );
    run.line(&line);
    assert!(run.s1().timeline.items().is_empty());
    assert_eq!(run.ignored, [line]);
}

// Tool call updates of version 2

// Scenario: acp-v2 > Tool call updates of version 2 > First update makes the tool call
fn the_first_update_makes_the_tool_call() {
    let run = Loop::with_call(json!({ "title": "Run tests" }));
    let call = run.tool("call_1");
    assert_eq!(call.title.as_deref(), Some("Run tests"));
    assert_eq!(call.kind, ToolKind::Other);
    assert_eq!(call.status, ToolStatus::Pending);
}

// Scenario: acp-v2 > Tool call updates of version 2 > Null clears a field
fn null_clears_a_tool_call_field() {
    let mut run = Loop::with_call(json!({ "title": "Run tests", "name": "bash" }));
    run.tool_update(json!({ "toolCallId": "call_1", "title": null }));
    assert_eq!(run.tool("call_1").label(), "bash");
    assert_eq!(run.tool("call_1").title, None);
}

// Scenario: acp-v2 > Tool call updates of version 2 > Absent field keeps the value
fn an_absent_field_keeps_its_value() {
    let mut run = Loop::with_call(json!({ "locations": [{ "path": "/a" }, { "path": "/b" }] }));
    run.tool_update(json!({ "toolCallId": "call_1", "status": "completed" }));
    assert_eq!(run.tool("call_1").locations.len(), 2);
    assert_eq!(run.tool("call_1").status, ToolStatus::Completed);
}

// Tool call content chunk

fn content_chunk(id: &str, words: &str) -> Value {
    json!({ "sessionUpdate": "tool_call_content_chunk", "toolCallId": id,
        "content": { "type": "content", "content": text(words) } })
}

// Scenario: acp-v2 > Tool call content chunk > Chunk appends an item
fn a_content_chunk_appends_an_item() {
    let mut run =
        Loop::with_call(json!({ "content": [{ "type": "content", "content": text("line 1") }] }));
    run.update("s1", content_chunk("call_1", "line 2"));
    let content = &run.tool("call_1").content;
    assert_eq!(content.len(), 2);
    assert_eq!(
        content[1],
        ToolContent::Content(ContentBlock::Text("line 2".into()))
    );
    // A later list replaces the whole list.
    run.tool_update(json!({ "toolCallId": "call_1", "content": [] }));
    assert!(run.tool("call_1").content.is_empty());
}

// Scenario: acp-v2 > Tool call content chunk > Chunk for an unknown tool call
fn a_content_chunk_makes_the_tool_call() {
    let mut run = Loop::session();
    run.update("s1", content_chunk("call_5", "out"));
    let call = run.tool("call_5");
    assert_eq!(call.label(), "Tool call");
    assert_eq!(call.content.len(), 1);
}

// Tool call status and kind of version 2

// Scenario: acp-v2 > Tool call status and kind of version 2 > Unknown status
fn an_unknown_status_is_in_progress() {
    let run = Loop::with_call(json!({ "status": "waiting_for_slot" }));
    assert_eq!(run.tool("call_1").status, ToolStatus::InProgress);
}

// Scenario: acp-v2 > Tool call status and kind of version 2 > Unknown kind
fn an_unknown_kind_stays_as_text() {
    let run = Loop::with_call(json!({ "kind": "browse" }));
    assert_eq!(run.tool("call_1").kind, ToolKind::Unknown("browse".into()));
}

// Scenario: acp-v2 > Tool call status and kind of version 2 > Paused tool call
fn paused_is_not_final() {
    let run = Loop::with_call(json!({ "status": "paused" }));
    assert_eq!(run.tool("call_1").status, ToolStatus::Paused);
    assert!(!run.tool("call_1").status.is_final());
}

// Stop of one tool call

fn stop_call(run: &mut Loop) {
    run.command(ModelCommand::CancelToolCall {
        session: "s1".into(),
        tool_call: "call_1".into(),
    });
}

// Scenario: acp-v2 > Stop of one tool call > Tool call that the user stops
fn a_tool_call_with_the_capability_gets_a_stop_request() {
    let mut run =
        Loop::with_call(json!({ "status": "in_progress", "capabilities": { "cancel": {} } }));
    stop_call(&mut run);
    let id = run.id_of("tool_call/cancel");
    assert_eq!(
        run.last("tool_call/cancel")["params"],
        json!({ "sessionId": "s1", "toolCallId": "call_1" })
    );
    run.respond(id, json!({}));
    assert_eq!(run.tool("call_1").status, ToolStatus::InProgress);
}

// Scenario: acp-v2 > Stop of one tool call > Capability is cleared
fn a_cleared_capability_sends_no_stop_request() {
    let mut run = Loop::with_call(json!({ "capabilities": { "cancel": {} } }));
    run.tool_update(json!({ "toolCallId": "call_1", "capabilities": null }));
    assert!(!run.tool("call_1").can_cancel);
    stop_call(&mut run);
    assert!(run.sent("tool_call/cancel").is_empty());
}

// Scenario: acp-v2 > Stop of one tool call > Agent refuses the stop
// Scenario: transcript > Note of a request error > Error of a stop request
fn a_refused_stop_of_a_tool_call_tells_the_user() {
    let mut run = Loop::with_call(json!({ "capabilities": { "cancel": {} } }));
    stop_call(&mut run);
    let id = run.id_of("tool_call/cancel");
    run.respond_error(id, -32602, "already final");
    assert_eq!(run.footer(), Some("The agent cannot stop this tool call"));
    assert_eq!(
        timeline_notes(run.s1()),
        ["The agent cannot stop this tool call"]
    );
}

// Terminal updates

// Scenario: acp-v2 > Terminal updates > Snapshot replaces the output
fn an_output_snapshot_replaces_the_output() {
    let mut run = Loop::session();
    run.line(&terminal_update_v2(
        "s1",
        "t1",
        json!({ "output": { "data": "b2xk" } }),
    ));
    assert_eq!(run.terminal_output("t1"), "old");
    run.line(&terminal_update_v2(
        "s1",
        "t1",
        json!({ "output": { "data": "bmV3" } }),
    ));
    assert_eq!(run.terminal_output("t1"), "new");
}

// Scenario: acp-v2 > Terminal updates > Exit with a negative code
fn an_exit_can_have_a_negative_code() {
    let mut run = Loop::session();
    run.line(&terminal_update_v2(
        "s1",
        "t1",
        json!({ "exitStatus": { "exitCode": -1, "signal": null } }),
    ));
    let exit = run.s1().terminals[&"t1".into()].exit.clone();
    assert_eq!(exit.and_then(|e| e.code), Some(-1));
}

// Scenario: acp-v2 > Terminal updates > First update with a command
fn the_first_terminal_update_makes_the_terminal() {
    let mut run = Loop::session();
    run.line(&terminal_update_v2(
        "s1",
        "t2",
        json!({ "command": "npm test", "cwd": "/work" }),
    ));
    let terminal = &run.s1().terminals[&"t2".into()];
    assert_eq!(terminal.command.as_deref(), Some("npm test"));
    assert_eq!(terminal.cwd, Some(PathBuf::from("/work")));
    assert_eq!(terminal.exit, None);
}

// Terminal output chunks

fn output_chunk(terminal: &str, data: &str) -> Value {
    json!({ "sessionUpdate": "terminal_output_chunk", "terminalId": terminal, "data": data })
}

// Scenario: acp-v2 > Terminal output chunks > Character in two chunks
fn a_character_can_cross_two_chunks() {
    let mut run = Loop::session();
    run.update("s1", output_chunk("t1", "ww=="));
    run.update("s1", output_chunk("t1", "qQ=="));
    assert_eq!(run.terminal_output("t1"), "é");
}

// Scenario: acp-v2 > Terminal output chunks > Chunk for an unknown terminal
fn an_output_chunk_makes_the_terminal() {
    let mut run = Loop::session();
    run.update("s1", output_chunk("t3", "aGk="));
    assert_eq!(run.terminal_output("t3"), "hi");
}

// Scenario: acp-v2 > Terminal output chunks > Data that is not base64
fn data_that_is_not_base64_is_malformed() {
    let mut run = Loop::session();
    let line = session_update("s1", output_chunk("t1", "%%%"));
    run.line(&line);
    assert!(run.s1().terminals.is_empty());
    assert_eq!(run.ignored, [line]);
}

// Stop of one terminal

// Scenario: acp-v2 > Stop of one terminal > Terminal that the user stops
fn a_terminal_with_the_capability_gets_a_stop_request() {
    let mut run = Loop::session();
    run.line(&terminal_update_v2(
        "s1",
        "t1",
        json!({ "capabilities": { "cancel": {} } }),
    ));
    run.command(ModelCommand::CancelTerminal {
        session: "s1".into(),
        terminal: "t1".into(),
    });
    assert_eq!(
        run.last("terminal/cancel")["params"],
        json!({ "sessionId": "s1", "terminalId": "t1" })
    );
    // A terminal with an exit gets no stop request.
    run.line(&terminal_update_v2(
        "s1",
        "t1",
        json!({ "exitStatus": { "exitCode": 0 } }),
    ));
    run.command(ModelCommand::CancelTerminal {
        session: "s1".into(),
        terminal: "t1".into(),
    });
    assert_eq!(run.sent("terminal/cancel").len(), 1);
}

// Scenario: acp-v2 > Stop of one terminal > Agent refuses the stop
fn a_refused_stop_of_a_terminal_tells_the_user() {
    let mut run = Loop::session();
    run.line(&terminal_update_v2(
        "s1",
        "t1",
        json!({ "capabilities": { "cancel": {} } }),
    ));
    run.command(ModelCommand::CancelTerminal {
        session: "s1".into(),
        terminal: "t1".into(),
    });
    let id = run.id_of("terminal/cancel");
    run.respond_error(id, -32602, "already ended");
    assert_eq!(run.footer(), Some("The agent cannot stop this terminal"));
}

// Diff content of version 2

// Scenario: acp-v2 > Diff content of version 2 > Move with a patch
fn a_move_keeps_its_old_path() {
    let change = json!({ "operation": "move", "oldPath": "/work/a.rs", "path": "/work/b.rs",
        "fileType": "symlink", "mimeType": "text/x-rust" });
    let run = Loop::with_call(json!({ "content": [diff_item(change, None)] }));
    let diff = the_diff(&run);
    assert_eq!(diff.changes.len(), 1);
    assert_eq!(diff.changes[0].operation, "move");
    assert_eq!(diff.changes[0].old_path, Some(PathBuf::from("/work/a.rs")));
    assert_eq!(diff.changes[0].path, PathBuf::from("/work/b.rs"));
    assert_eq!(diff.changes[0].file_type.as_deref(), Some("symlink"));
    assert_eq!(diff.changes[0].mime_type.as_deref(), Some("text/x-rust"));
    // A move with no `oldPath` stays, with no mark.
    let change = json!({ "operation": "copy", "path": "/work/c.rs" });
    let run = Loop::with_call(json!({ "content": [diff_item(change, None)] }));
    let diff = the_diff(&run);
    assert_eq!(diff.changes[0].operation, "copy");
    assert_eq!(diff.changes[0].old_path, None);
    assert_eq!(diff.changes[0].mime_type, None);
    assert!(run.ignored.is_empty());
}

// Scenario: acp-v2 > Diff content of version 2 > Unknown operation
fn an_unknown_operation_stays_as_text() {
    let changes = json!([
        { "operation": "chmod", "path": "/work/run.sh" },
        { "operation": "add" },
    ]);
    let item = json!({ "type": "diff", "changes": changes });
    let run = Loop::with_call(json!({ "content": [item] }));
    let diff = the_diff(&run);
    // The change with no path is dropped, and the protocol log marks the message.
    assert_eq!(diff.changes.len(), 1);
    assert_eq!(run.ignored.len(), 1);
    assert_eq!(diff.changes[0].operation, "chmod");
    assert_eq!(diff.changes[0].path, PathBuf::from("/work/run.sh"));
}

// Patch formats

// Scenario: acp-v2 > Patch formats > Git patch
fn a_git_patch_keeps_its_text() {
    let patch_text = "--- /work/a.rs\n+++ /work/a.rs\n@@ -1 +1 @@\n-a\n+b\n";
    let item = diff_item(
        json!({ "operation": "modify", "path": "/work/a.rs" }),
        Some(json!({ "format": "git_patch", "text": patch_text })),
    );
    let run = Loop::with_call(json!({ "content": [item] }));
    let patch = the_diff(&run).patch.expect("a patch");
    assert_eq!(patch.format, "git_patch");
    assert_eq!(patch.text, patch_text);
}

// Scenario: acp-v2 > Patch formats > Other patch format
fn a_patch_of_another_format_keeps_its_format() {
    let item = diff_item(
        json!({ "operation": "modify", "path": "/work/a.rs" }),
        Some(json!({ "format": "_xdelta", "text": "…" })),
    );
    let run = Loop::with_call(json!({ "content": [item] }));
    let diff = the_diff(&run);
    assert_eq!(diff.changes[0].operation, "modify");
    assert_eq!(diff.patch.map(|p| p.format).as_deref(), Some("_xdelta"));
}

// Scenario: acp-v2 > Patch formats > Diff without a patch
fn a_diff_without_a_patch_has_no_patch() {
    let item = diff_item(
        json!({ "operation": "delete", "path": "/work/old.rs" }),
        None,
    );
    let run = Loop::with_call(json!({ "content": [item] }));
    let diff = the_diff(&run);
    assert_eq!(diff.changes[0].operation, "delete");
    assert_eq!(diff.changes[0].path, PathBuf::from("/work/old.rs"));
    assert_eq!(diff.patch, None);
}

// Permission request of version 2

fn the_request(run: &Loop) -> (Option<String>, lott_core::model::RequestDetails) {
    match &run.s1().requests[0].kind {
        RequestKind::Permission {
            tool_call, details, ..
        } => (
            tool_call.as_ref().map(|id| id.0.clone()),
            *details.clone().expect("v2 details"),
        ),
        other => panic!("a permission request: {other:?}"),
    }
}

// Scenario: acp-v2 > Permission request of version 2 > Tool call subject makes the tool call
fn a_tool_call_subject_makes_the_tool_call() {
    let mut run = Loop::session();
    let subject = json!({ "type": "tool_call", "toolCall": { "toolCallId": "call_3", "title": "Edit a.rs" } });
    let params = permission_params("s1", json!({ "title": "Allow edit?", "subject": subject }));
    run.line(&request(7, "session/request_permission", params));
    assert_eq!(run.tool("call_3").title.as_deref(), Some("Edit a.rs"));
    let (tool_call, details) = the_request(&run);
    assert_eq!(details.title, "Allow edit?");
    assert_eq!(tool_call.as_deref(), Some("call_3"));
}

// Scenario: acp-v2 > Permission request of version 2 > Command subject
fn a_command_subject_has_its_command() {
    let mut run = Loop::session();
    let subject = json!({ "type": "command", "command": "rm -rf build", "cwd": "/work" });
    let params = permission_params("s1", json!({ "subject": subject }));
    run.line(&request(7, "session/request_permission", params));
    let (_, details) = the_request(&run);
    assert_eq!(
        details.command,
        Some(("rm -rf build".into(), Some(PathBuf::from("/work"))))
    );
}

// Scenario: acp-v2 > Permission request of version 2 > Unknown subject
fn an_unknown_subject_is_no_subject() {
    let mut run = Loop::session();
    let subject = json!({ "type": "_network", "host": "example.com" });
    let params = permission_params("s1", json!({ "subject": subject }));
    run.line(&request(7, "session/request_permission", params));
    let (tool_call, details) = the_request(&run);
    assert_eq!(details.title, "Allow?");
    assert_eq!(tool_call, None);
    assert_eq!(details.command, None);
}

// Interrupt of version 2

// Scenario: acp-v2 > Interrupt of version 2 > Agent confirms the interrupt
fn a_cancelled_idle_confirms_the_interrupt() {
    let mut run = Loop::session();
    run.report(json!({ "state": "running" }));
    run.command(ModelCommand::Interrupt("s1".into()));
    assert_eq!(
        run.last("session/cancel")["params"],
        json!({ "sessionId": "s1" })
    );
    run.report(json!({ "state": "idle", "stopReason": "cancelled" }));
    let turn = run.s1().last_turn.clone().expect("a turn ended");
    assert_eq!(turn.stop_reason, Some(StopReason::Cancelled));
}

// Scenario: acp-v2 > Interrupt of version 2 > Work ends before the interrupt
fn another_stop_reason_ends_the_turn_after_an_interrupt() {
    let mut run = Loop::session();
    run.report(json!({ "state": "running" }));
    run.command(ModelCommand::Interrupt("s1".into()));
    // The updates of the session still apply.
    run.update("s1", agent_chunk("m1", "late"));
    run.report(json!({ "state": "idle", "stopReason": "end_turn" }));
    let turn = run.s1().last_turn.clone().expect("a turn ended");
    assert_eq!(turn.stop_reason, Some(StopReason::EndTurn));
    assert_eq!(run.messages(MessageKind::Agent).len(), 1);
}

// Waiting requests after an interrupt of version 2

// Scenario: acp-v2 > Waiting requests after an interrupt of version 2 > Interrupt of running work
fn an_interrupt_of_running_work_cancels_the_request() {
    let mut run = Loop::session();
    run.report(json!({ "state": "requires_action" }));
    run.line(&request(
        5,
        "session/request_permission",
        permission_params("s1", json!({})),
    ));
    let before = run.lines.len();
    run.command(ModelCommand::Interrupt("s1".into()));
    let sent = &run.lines[before..];
    assert_eq!(sent[0]["method"], "session/cancel");
    assert_eq!(sent[1]["id"], 5);
    assert_eq!(sent[1]["result"]["outcome"]["outcome"], "cancelled");
}

// Scenario: acp-v2 > Waiting requests after an interrupt of version 2 > Request for background work
fn an_interrupt_of_idle_work_keeps_the_request() {
    let mut run = Loop::session();
    run.report(json!({ "state": "idle" }));
    run.line(&request(
        6,
        "session/request_permission",
        permission_params("s1", json!({})),
    ));
    run.command(ModelCommand::Interrupt("s1".into()));
    assert!(run.responses(6).is_empty());
    assert_eq!(run.s1().requests.len(), 1, "the dialog stays open");
}

// Scenario: acp-v2 > Waiting requests after an interrupt of version 2 > Agent withdraws the request
fn the_agent_withdraws_the_request_of_background_work() {
    let mut run = Loop::session();
    run.report(json!({ "state": "idle" }));
    run.line(&request(
        6,
        "session/request_permission",
        permission_params("s1", json!({})),
    ));
    run.command(ModelCommand::Interrupt("s1".into()));
    run.line(&lott_fake_agent::cancel_request(6));
    assert!(run.s1().requests.is_empty(), "the dialog closes");
    let responses = run.responses(6);
    assert_eq!(responses.len(), 1);
    assert_eq!(responses[0]["result"]["outcome"]["outcome"], "cancelled");
}

// Close of a session of version 2

// Scenario: acp-v2 > Close of a session of version 2 > Close with open work
fn a_close_ends_open_work() {
    let mut run = Loop::with_call(json!({ "status": "in_progress" }));
    run.line(&terminal_update_v2(
        "s1",
        "t1",
        json!({ "command": "sleep 9" }),
    ));
    run.line(&request(
        5,
        "session/request_permission",
        permission_params("s1", json!({})),
    ));
    run.command(ModelCommand::CloseSession("s1".into()));
    let id = run.id_of("session/close");
    let mark = run.events.len();
    run.respond(id, json!({}));
    let updates = run.updates_since(mark);
    assert!(updates.iter().any(|u| matches!(u,
        SessionUpdate::ToolCall(call) if call.id.0 == "call_1"
            && call.status == lott_core::model::Field::Value(ToolStatus::Cancelled))));
    assert!(updates.iter().any(|u| matches!(u,
        SessionUpdate::Terminal(terminal) if terminal.id.0 == "t1"
            && terminal.exit == lott_core::model::Field::Value(lott_core::model::TerminalExit::default()))));
    assert_eq!(
        run.responses(5).len(),
        1,
        "the waiting request got a cancel"
    );
}

// Config options of version 2

fn with_options() -> Loop {
    let mut run = Loop::agent(json!({ "session": {} }));
    let id = run.id_of("session/new");
    let model = json!({ "type": "select", "configId": "model", "name": "Model", "currentValue": "sonnet",
        "options": [{ "value": "sonnet", "name": "Sonnet" }, { "value": "opus", "name": "Opus" }] });
    let fast =
        json!({ "type": "boolean", "configId": "fast", "name": "Fast", "currentValue": true });
    run.respond(
        id,
        json!({ "sessionId": "s1", "configOptions": [model, fast] }),
    );
    run
}

// Scenario: acp-v2 > Config options of version 2 > Select value
fn a_select_value_sends_its_id() {
    let mut run = with_options();
    run.command(ModelCommand::SetOption {
        session: "s1".into(),
        option: "model".into(),
        value: OptionValue::Select("opus".into()),
    });
    assert_eq!(
        run.last("session/set_config_option")["params"],
        json!({ "sessionId": "s1", "configId": "model", "type": "id", "value": "opus" })
    );
}

// Scenario: acp-v2 > Config options of version 2 > Boolean value
fn a_boolean_value_sends_its_type() {
    let mut run = with_options();
    run.command(ModelCommand::SetOption {
        session: "s1".into(),
        option: "fast".into(),
        value: OptionValue::Boolean(false),
    });
    assert_eq!(
        run.last("session/set_config_option")["params"],
        json!({ "sessionId": "s1", "configId": "fast", "type": "boolean", "value": false })
    );
}

// Scenario: acp-v2 > Config options of version 2 > Option of an unknown type
fn an_option_of_an_unknown_type_is_dropped() {
    let mut run = Loop::session();
    let model = json!({ "type": "select", "configId": "model", "name": "Model", "currentValue": "opus",
        "options": [{ "value": "opus", "name": "Opus" }] });
    let budget = json!({ "type": "slider", "configId": "budget", "name": "Budget" });
    run.update(
        "s1",
        json!({ "sessionUpdate": "config_option_update", "configOptions": [model, budget] }),
    );
    let ids: Vec<&str> = run
        .s1()
        .config_options
        .iter()
        .map(|o| o.id.as_str())
        .collect();
    assert_eq!(ids, ["model"]);
    assert!(matches!(
        run.s1().config_options[0].value,
        ConfigValue::Select { .. }
    ));
}

// Agent commands of version 2

fn commands_update(entries: Value) -> Value {
    json!({ "sessionUpdate": "available_commands_update", "availableCommands": entries })
}

// Scenario: acp-v2 > Agent commands of version 2 > Command with a text input
fn a_command_with_a_text_input_has_its_hint() {
    let mut run = Loop::session();
    run.update(
        "s1",
        commands_update(
            json!([{ "type": "command", "name": "web", "description": "Search",
            "input": { "type": "text", "hint": "query" } }]),
        ),
    );
    let command = &run.s1().commands[0];
    assert_eq!(command.name, "web");
    assert_eq!(command.hint.as_deref(), Some("query"));
}

// Scenario: acp-v2 > Agent commands of version 2 > Entry of a different type
fn an_entry_of_another_type_is_no_command() {
    let mut run = Loop::session();
    run.update(
        "s1",
        commands_update(json!([
            { "type": "skill", "name": "review", "description": "Review" },
            { "type": "_macro", "name": "m1" },
            { "type": "command", "name": "web", "description": "Search" },
        ])),
    );
    // The slash list shows the commands and the skills of the session.
    let names: Vec<&str> = run.s1().commands.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names, ["review", "web"]);
    let skills: Vec<bool> = run.s1().commands.iter().map(|c| c.skill).collect();
    assert_eq!(skills, [true, false]);
}

// Plans of version 2

fn plan_update(plan: Value) -> Value {
    json!({ "sessionUpdate": "plan_update", "plan": plan })
}

// Scenario: acp-v2 > Plans of version 2 > Plan of an unknown type
fn a_plan_of_an_unknown_type_keeps_its_kind() {
    let mut run = Loop::session();
    run.update(
        "s1",
        plan_update(json!({ "type": "_graph", "planId": "p1" })),
    );
    assert_eq!(
        run.s1().plans,
        [(
            "p1".into(),
            Plan::Unknown {
                type_name: "_graph".into()
            }
        )]
    );
    // The update `plan` does not exist in version 2.
    let line = session_update("s1", json!({ "sessionUpdate": "plan", "entries": [] }));
    run.line(&line);
    assert_eq!(run.s1().plans.len(), 1);
}

fn one_entry(run: &Loop) -> lott_core::model::PlanEntry {
    match &run.s1().plans[..] {
        [(_, Plan::Items(entries))] => entries[0].clone(),
        other => panic!("one items plan: {other:?}"),
    }
}

// Scenario: acp-v2 > Plans of version 2 > Cancelled entry
fn a_cancelled_entry_keeps_its_status() {
    let mut run = Loop::session();
    run.update(
        "s1",
        plan_update(json!({ "type": "items", "planId": "p1",
            "entries": [{ "content": "Step", "priority": "high", "status": "cancelled" }] })),
    );
    assert_eq!(one_entry(&run).status, EntryStatus::Cancelled);
}

// Scenario: acp-v2 > Plans of version 2 > Entry with an unknown priority
fn an_unknown_priority_stays_unknown() {
    let mut run = Loop::session();
    run.update(
        "s1",
        plan_update(json!({ "type": "items", "planId": "p1",
            "entries": [{ "content": "Step", "priority": "urgent", "status": "pending" }] })),
    );
    let entry = one_entry(&run);
    assert_eq!(entry.status, EntryStatus::Pending);
    assert_eq!(entry.priority, Priority::Unknown("urgent".into()));
}

// Updates without a capability

// Scenario: acp-v2 > Updates without a capability > Notice on a version 2 connection
fn a_notice_makes_a_notice_item() {
    let mut run = Loop::session();
    run.update(
        "s1",
        json!({ "sessionUpdate": "notice", "severity": "info", "title": "Synced" }),
    );
    assert!(matches!(
        run.s1().timeline.items(),
        [Item::Notice(notice)] if notice.title == "Synced"
    ));
}

fn compaction(run: &Loop) -> lott_core::model::Compaction {
    match run.s1().timeline.items() {
        [Item::Compaction(compaction)] => compaction.clone(),
        other => panic!("one compaction: {other:?}"),
    }
}

// Scenario: acp-v2 > Updates without a capability > Compaction update without a status
fn a_compaction_update_without_a_status_keeps_it() {
    let mut run = Loop::session();
    run.update(
        "s1",
        json!({ "sessionUpdate": "compaction_update", "compactionId": "c1", "status": "completed" }),
    );
    run.update(
        "s1",
        json!({ "sessionUpdate": "compaction_update", "compactionId": "c1", "error": "late fault" }),
    );
    let item = compaction(&run);
    assert_eq!(item.status, CompactionStatus::Completed);
    assert_eq!(item.error.as_deref(), Some("late fault"));
}

// Scenario: acp-v2 > Updates without a capability > Compaction status of null
fn a_null_compaction_status_is_in_progress() {
    let mut run = Loop::session();
    run.update(
        "s1",
        json!({ "sessionUpdate": "compaction_update", "compactionId": "c1", "status": "failed" }),
    );
    run.update(
        "s1",
        json!({ "sessionUpdate": "compaction_update", "compactionId": "c1", "status": null }),
    );
    assert_eq!(compaction(&run).status, CompactionStatus::InProgress);
}

// Scenario: acp-v2 > Updates without a capability > Cursor update on a version 2 connection
fn a_cursor_update_makes_the_cursor_with_no_capability() {
    let mut run = Loop::session();
    let anchor = json!({ "type": "user_message", "messageId": "m1", "position": "after" });
    run.update(
        "s1",
        json!({ "sessionUpdate": "cursor_update", "cursorId": "c1", "anchor": anchor }),
    );
    let cursors = &run.s1().cursors;
    assert_eq!(cursors.len(), 1);
    assert_eq!(cursors[0].id.0, "c1");
    let initialize = &run.sent("initialize")[0]["params"];
    assert!(initialize["capabilities"]["session"].is_object());
    assert!(
        initialize["capabilities"]["session"]
            .get("cursors")
            .is_none()
    );
    assert!(run.ignored.is_empty());
}

// State of a child session of version 2

// Scenario: acp-v2 > State of a child session of version 2 > Child reports its own state
fn the_last_state_source_gives_the_child_activity() {
    let mut run = Loop::session();
    run.update(
        "s1",
        json!({ "sessionUpdate": "subagent_update", "sessionId": "c1", "state": { "state": "running" } }),
    );
    assert_eq!(run.get("c1").activity(), Activity::Running);
    run.line(&state_update_v2(
        "c1",
        json!({ "state": "idle", "stopReason": "end_turn" }),
    ));
    let child = run.get("c1");
    assert_eq!(child.activity(), Activity::Idle);
    assert_eq!(child.reported, ReportedState::Idle);
    assert_eq!(
        child.last_turn.as_ref().and_then(|t| t.stop_reason.clone()),
        Some(StopReason::EndTurn)
    );
}

// Unknown data of version 2

// Scenario: acp-v2 > Unknown data of version 2 > Unknown data table
fn each_unknown_value_has_its_effect() {
    // `sessionUpdate` of an update: no effect, and a mark.
    let mut run = Loop::session();
    let line = session_update("s1", json!({ "sessionUpdate": "_vendor_update" }));
    run.line(&line);
    assert!(run.s1().timeline.items().is_empty());
    assert_eq!(run.ignored, [line]);
    // `type` of a content block and of a tool call content item.
    run.update(
        "s1",
        json!({ "sessionUpdate": "agent_message_chunk", "messageId": "m1", "content": { "type": "_svg" } }),
    );
    assert_eq!(
        run.messages(MessageKind::Agent)[0].content,
        [ContentBlock::Unsupported {
            type_name: "_svg".into()
        }]
    );
    run.tool_update(json!({ "toolCallId": "call_1", "content": [{ "type": "_chart" }] }));
    assert_eq!(
        run.tool("call_1").content,
        [ToolContent::Unsupported {
            type_name: "_chart".into()
        }]
    );
    // `state` of a state update: busy. `type` of a background item: kept.
    run.report(json!({ "state": "_compacting", "background": [{ "type": "_job" }] }));
    assert_eq!(run.s1().activity(), Activity::Busy);
    assert_eq!(
        run.s1().background,
        Some(vec![BackgroundWork::Other("_job".into())])
    );
    // `severity`, `category` and `fileType` stay as text.
    run.update(
        "s1",
        json!({ "sessionUpdate": "notice", "severity": "_loud", "title": "T" }),
    );
    let severities: Vec<_> = run
        .s1()
        .timeline
        .items()
        .iter()
        .filter_map(|item| match item {
            Item::Notice(notice) => Some(notice.severity.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(
        severities,
        [lott_core::model::Severity::Unknown("_loud".into())]
    );
    let option = json!({ "type": "boolean", "configId": "turbo", "name": "Turbo",
        "category": "_speed", "currentValue": false });
    run.update(
        "s1",
        json!({ "sessionUpdate": "config_option_update", "configOptions": [option] }),
    );
    assert_eq!(
        run.s1().config_options[0].category.as_deref(),
        Some("_speed")
    );
    // No v2 agent message has an `outcome`. The agent value nearest to it is
    // the `kind` of a permission option, which stays as text.
    let params = json!({ "sessionId": "s1", "title": "Allow?",
        "options": [{ "optionId": "later", "name": "Later", "kind": "_defer" }] });
    run.line(&request(40, "session/request_permission", params));
    match &run.s1().requests[0].kind {
        RequestKind::Permission { options, .. } => assert_eq!(
            options[0].kind,
            lott_core::model::OptionKind::Unknown("_defer".into())
        ),
        other => panic!("a permission request: {other:?}"),
    }
    let change = json!({ "operation": "modify", "path": "/work/x", "fileType": "_socket" });
    run.tool_update(json!({ "toolCallId": "call_2", "content": [diff_item(change, None)] }));
    match &run.tool("call_2").content[..] {
        [ToolContent::Patch(diff)] => {
            assert_eq!(diff.changes[0].file_type.as_deref(), Some("_socket"));
        }
        other => panic!("a diff: {other:?}"),
    }
    // `type` of an auth method: not offered, and a mark.
    let mut result = initialize_result_v2(json!({ "session": {} }));
    result["authMethods"] = json!([
        { "type": "_oauth", "methodId": "web", "name": "Web" },
        { "methodId": "api-key", "name": "API key" },
    ]);
    let mut auth = Loop::new("fake-agent");
    auth.respond(1, result);
    let ids: Vec<&str> = auth
        .state
        .auth_methods()
        .iter()
        .map(|m| m.id.as_str())
        .collect();
    assert_eq!(ids, ["api-key"]);
    assert_eq!(auth.ignored.len(), 1);
    // No unknown value ends the connection or shows an error.
    assert_eq!(run.state.error(), None);
}

// Scenario: acp-v2 > Unknown data of version 2 > Unknown stop reason
fn an_unknown_stop_reason_ends_the_turn_as_text() {
    let mut run = Loop::session();
    run.report(json!({ "state": "running" }));
    run.report(json!({ "state": "idle", "stopReason": "_budget" }));
    let turn = run.s1().last_turn.clone().expect("a turn ended");
    assert_eq!(turn.stop_reason, Some(StopReason::Other("_budget".into())));
}

// Malformed message of a known kind

// Scenario: acp-v2 > Malformed message of a known kind > State update without a state
fn a_state_update_without_a_state_is_malformed() {
    let mut run = Loop::session();
    run.report(json!({ "state": "running" }));
    let line = state_update_v2("s1", json!({ "stopReason": "end_turn" }));
    run.line(&line);
    assert_eq!(run.s1().activity(), Activity::Running);
    assert_eq!(run.ignored, [line]);
    // A malformed request gets `-32602`.
    run.line(&request(
        9,
        "session/request_permission",
        json!({ "sessionId": "s1" }),
    ));
    assert_eq!(run.responses(9)[0]["error"]["code"], -32602);
}

// Scenario: acp-v2 > Malformed message of a known kind > Terminal update without an ID
fn a_terminal_update_without_an_id_is_malformed() {
    let mut run = Loop::session();
    let line = session_update(
        "s1",
        json!({ "sessionUpdate": "terminal_update", "command": "ls" }),
    );
    run.line(&line);
    assert!(run.s1().terminals.is_empty());
    assert_eq!(run.ignored, [line]);
}

// Meta of version 2

// Scenario: acp-v2 > Meta of version 2 > Meta patch on a tool call
fn a_meta_patch_changes_nothing() {
    let mut run = Loop::with_call(json!({}));
    run.tool_update(json!({ "toolCallId": "call_1", "status": "completed",
        "_meta": { "terminal_output": { "terminal_id": "t1", "data": "x" } } }));
    assert_eq!(run.tool("call_1").status, ToolStatus::Completed);
    assert!(run.s1().terminals.is_empty());
    // `lott` sends no `_meta`.
    assert!(run.lines.iter().all(|m| !m.to_string().contains("_meta")));
}

// Cost of version 2

// Scenario: acp-v2 > Cost of version 2 > Three states of the cost
fn the_cost_keeps_clears_or_replaces() {
    let usd = |amount: f64| Cost {
        amount,
        currency: "USD".into(),
    };
    let rows = [
        (None, Some(usd(0.42))),
        (Some(Value::Null), None),
        (
            Some(json!({ "amount": 0.5, "currency": "USD" })),
            Some(usd(0.5)),
        ),
    ];
    for (cost, expected) in rows {
        let mut run = Loop::session();
        run.update(
            "s1",
            json!({ "sessionUpdate": "usage_update", "used": 1, "size": 10,
                "cost": { "amount": 0.42, "currency": "USD" } }),
        );
        let mut update = json!({ "sessionUpdate": "usage_update", "used": 2, "size": 10 });
        if let Some(cost) = &cost {
            update["cost"] = cost.clone();
        }
        run.update("s1", update);
        assert_eq!(run.s1().cost, expected, "{cost:?}");
        assert_eq!(run.s1().context.map(|c| c.used), Some(2));
    }
}

// Auth of version 2

fn with_methods(methods: Value) -> Loop {
    let mut result = initialize_result_v2(json!({ "session": {} }));
    result["authMethods"] = methods;
    let mut run = Loop::new("fake-agent");
    run.respond(1, result);
    run
}

// Scenario: acp-v2 > Auth of version 2 > Terminal method with an environment list
fn a_terminal_method_has_its_environment_list() {
    let run = with_methods(
        json!([{ "type": "terminal", "methodId": "login", "name": "Log in",
        "args": ["--login"], "env": [{ "name": "NO_BROWSER", "value": "1" }] }]),
    );
    let method = &run.state.auth_methods()[0];
    assert_eq!(method.id, "login");
    assert_eq!(
        method.kind,
        AuthKind::Terminal {
            args: vec!["--login".into()],
            env: vec![("NO_BROWSER".into(), "1".into())],
        }
    );
    assert!(run.ignored.is_empty());
    // A malformed argument or entry is dropped, and the message has a mark.
    let run = with_methods(
        json!([{ "type": "terminal", "methodId": "login", "name": "Log in",
        "args": ["--login", 3], "env": [{ "name": "NO_BROWSER", "value": "1" }, { "name": "X" }] }]),
    );
    assert_eq!(
        run.state.auth_methods()[0].kind,
        AuthKind::Terminal {
            args: vec!["--login".into()],
            env: vec![("NO_BROWSER".into(), "1".into())],
        }
    );
    assert_eq!(run.ignored.len(), 1);
}

// Scenario: acp-v2 > Auth of version 2 > Login request
fn an_agent_method_sends_auth_login() {
    let mut run =
        with_methods(json!([{ "type": "agent", "methodId": "api-key", "name": "API key" }]));
    run.command(ModelCommand::Authenticate {
        method: "api-key".into(),
    });
    assert_eq!(
        run.last("auth/login")["params"],
        json!({ "methodId": "api-key" })
    );
    assert!(run.sent("authenticate").is_empty());
    assert!(run.state.abilities().logout);
    run.command(ModelCommand::Logout);
    assert_eq!(run.sent("auth/logout").len(), 1);
}

// Scenario: acp-v2 > Auth of version 2 > Agent with no auth method
fn without_auth_methods_there_is_no_logout() {
    let mut run = Loop::session();
    // The action `agent.logout` needs the ability `logout`.
    assert!(!run.state.abilities().logout);
    run.command(ModelCommand::Logout);
    assert!(run.sent("auth/logout").is_empty());
}

// Rules shared with version 1

// Scenario: acp-v2 > Rules shared with version 1 > Shared rule table
// Row: `Request IDs`.
fn shared_request_ids() {
    // IDs increase.
    let run = Loop::session();
    assert_eq!(run.last("initialize")["id"], 1);
    assert_eq!(run.last("session/new")["id"], 2);
    // New agent process: a new process gets a new machine, which starts at 1.
    let again = Loop::new("fake-agent");
    assert_eq!(again.last("initialize")["id"], 1);
}

// Scenario: acp-v2 > Rules shared with version 1 > Shared rule table
// Row: `Permission answer`.
fn shared_permission_answer() {
    // User selects an option.
    let mut run = Loop::session();
    run.line(&request(5, "session/request_permission", allow_once("s1")));
    run.command(ModelCommand::AnswerPermission {
        request: run.s1().requests[0].id.clone(),
        option: Some("allow-once".into()),
    });
    assert_eq!(
        run.responses(5),
        [&json!({ "jsonrpc": "2.0", "id": 5,
            "result": { "outcome": { "outcome": "selected", "optionId": "allow-once" } } })]
    );
    // Cancelled request: one response, at the interrupt of the turn.
    let mut run = Loop::session();
    run.report(json!({ "state": "running" }));
    run.line(&request(5, "session/request_permission", allow_once("s1")));
    run.command(ModelCommand::Interrupt("s1".into()));
    run.command(ModelCommand::Interrupt("s1".into()));
    assert_eq!(
        run.responses(5),
        [
            &json!({ "jsonrpc": "2.0", "id": 5, "result": { "outcome": { "outcome": "cancelled" } } })
        ]
    );
}

fn allow_once(session: &str) -> Value {
    json!({ "sessionId": session, "title": "Allow?",
        "options": [{ "optionId": "allow-once", "name": "Allow", "kind": "allow_once" }] })
}

fn form_request(id: u64, session: &str) -> String {
    request(
        id,
        "elicitation/create",
        json!({ "sessionId": session, "mode": "form", "message": "Set",
            "requestedSchema": { "type": "object", "properties": { "zeta": { "type": "string" }, "alpha": { "type": "number" } } } }),
    )
}

// Scenario: acp-v2 > Rules shared with version 1 > Shared rule table
// Row: `Question from the agent`.
fn shared_question_from_the_agent() {
    // Form question keeps the field order.
    let mut run = Loop::session();
    run.line(&form_request(8, "s1"));
    assert_eq!(run.s1().requests.len(), 1);
    let RequestKind::Question(question) = &run.s1().requests[0].kind else {
        panic!("a question");
    };
    let lott_core::model::QuestionMode::Form(schema) = &question.mode else {
        panic!("a form");
    };
    let names: Vec<&str> = schema.fields.iter().map(|f| f.name.as_str()).collect();
    assert_eq!(names, ["zeta", "alpha"]);
    // Question of the connection.
    run.line(&request(
        9,
        "elicitation/create",
        json!({ "mode": "url", "requestId": 3, "elicitationId": "e1", "message": "Open", "url": "https://example.com" }),
    ));
    assert_eq!(run.state.requests().len(), 1);
    assert_eq!(run.s1().requests.len(), 1);
}

// Scenario: acp-v2 > Rules shared with version 1 > Shared rule table
// Row: `Question answer`.
fn shared_question_answer() {
    // Form answer.
    let mut run = Loop::session();
    run.line(&request(
        8,
        "elicitation/create",
        json!({ "sessionId": "s1", "mode": "form", "message": "Name?",
            "requestedSchema": { "type": "object", "properties": { "name": { "type": "string" } } } }),
    ));
    run.command(ModelCommand::AnswerQuestion {
        request: run.s1().requests[0].id.clone(),
        answer: lott_core::QuestionAnswer::Form(vec![(
            "name".into(),
            lott_core::FormValue::Text("Ada".into()),
        )]),
    });
    assert_eq!(
        run.responses(8)[0]["result"],
        json!({ "action": "accept", "content": { "name": "Ada" } })
    );
    // Completion for an unknown ID.
    let (lines, events) = (run.lines.len(), run.events.len());
    run.line(&lott_fake_agent::notification(
        "elicitation/complete",
        json!({ "elicitationId": "none" }),
    ));
    assert_eq!((run.lines.len(), run.events.len()), (lines, events));
}

// Scenario: acp-v2 > Rules shared with version 1 > Shared rule table
// Row: `Malformed request from the agent`.
fn shared_malformed_request_from_the_agent() {
    let options = json!([{ "optionId": "a", "name": "A", "kind": "allow_once" }]);
    let schema = json!({ "type": "object", "properties": {} });
    let table = [
        (
            "session/request_permission",
            json!({ "title": "T", "options": options }),
        ),
        (
            "session/request_permission",
            json!({ "sessionId": 3, "title": "T", "options": options }),
        ),
        (
            "session/request_permission",
            json!({ "sessionId": "s1", "options": options }),
        ),
        (
            "session/request_permission",
            json!({ "sessionId": "s1", "title": "T" }),
        ),
        (
            "session/request_permission",
            json!({ "sessionId": "s1", "title": "T", "options": {} }),
        ),
        (
            "elicitation/create",
            json!({ "sessionId": "s1", "message": "M", "requestedSchema": schema }),
        ),
        (
            "elicitation/create",
            json!({ "sessionId": "s1", "mode": "form", "requestedSchema": schema }),
        ),
        (
            "elicitation/create",
            json!({ "sessionId": "s1", "mode": "voice", "message": "M" }),
        ),
        (
            "elicitation/create",
            json!({ "sessionId": "s1", "mode": "form", "message": "M" }),
        ),
        (
            "elicitation/create",
            json!({ "sessionId": "s1", "mode": "url", "message": "M", "url": "https://x" }),
        ),
        (
            "elicitation/create",
            json!({ "sessionId": "s1", "mode": "url", "message": "M", "elicitationId": "e" }),
        ),
        (
            "elicitation/create",
            json!({ "mode": "form", "message": "M", "requestedSchema": schema }),
        ),
    ];
    for (id, (method, params)) in (20..).zip(table) {
        let mut run = Loop::session();
        run.line(&request(id, method, params.clone()));
        let responses = run.responses(id);
        assert_eq!(responses.len(), 1, "{method} {params}");
        assert_eq!(responses[0]["error"]["code"], -32602, "{method} {params}");
        // No dialog and no form opens.
        assert!(run.s1().requests.is_empty(), "{method} {params}");
        assert!(run.state.requests().is_empty(), "{method} {params}");
    }
}

// Scenario: acp-v2 > Rules shared with version 1 > Shared rule table
// Row: `Request for an unknown session`.
fn shared_request_for_an_unknown_session() {
    let mut run = Loop::session();
    run.line(&request(
        6,
        "session/request_permission",
        allow_once("ghost"),
    ));
    let responses = run.responses(6);
    assert_eq!(responses.len(), 1);
    assert_eq!(responses[0]["error"]["code"], -32002);
    assert_eq!(
        responses[0]["error"]["data"],
        json!({ "sessionId": "ghost" })
    );
    assert!(run.s1().requests.is_empty());
}

// Scenario: acp-v2 > Rules shared with version 1 > Shared rule table
// Row: `Request that the agent withdraws`.
fn shared_request_that_the_agent_withdraws() {
    // Agent withdraws a permission request.
    let mut run = Loop::session();
    run.line(&request(5, "session/request_permission", allow_once("s1")));
    run.line(&lott_fake_agent::cancel_request(5));
    assert!(run.s1().requests.is_empty());
    assert_eq!(
        run.responses(5)[0]["result"],
        json!({ "outcome": { "outcome": "cancelled" } })
    );
    // Late withdrawal: no message, and a mark.
    let lines = run.lines.len();
    let late = lott_fake_agent::cancel_request(5);
    run.line(&late);
    assert_eq!(run.lines.len(), lines);
    assert_eq!(run.ignored, [late]);
}

// Scenario: acp-v2 > Rules shared with version 1 > Shared rule table
// Row: `Methods that lott does not serve`.
fn shared_methods_that_lott_does_not_serve() {
    // File read request.
    let mut run = Loop::session();
    run.line(&request(
        7,
        "fs/read_text_file",
        json!({ "sessionId": "s1", "path": "/a" }),
    ));
    assert_eq!(run.responses(7)[0]["error"]["code"], -32601);
    // Extension request during a turn: the turn continues.
    run.report(json!({ "state": "running" }));
    run.line(&request(12, "_cursor/ask_question", json!({})));
    assert_eq!(run.responses(12).len(), 1);
    assert_eq!(run.responses(12)[0]["error"]["code"], -32601);
    assert_eq!(run.s1().activity(), Activity::Running);
}

// Scenario: acp-v2 > Rules shared with version 1 > Shared rule table
// Row: `Unknown notifications`.
fn shared_unknown_notifications() {
    let mut run = Loop::session();
    let lines = run.lines.len();
    let line = lott_fake_agent::notification("_kiro.dev/compaction/status", json!({}));
    run.line(&line);
    assert_eq!(run.lines.len(), lines);
    assert_eq!(run.ignored, [line]);
}

// Scenario: acp-v2 > Rules shared with version 1 > Shared rule table
// Row: `Session information update`.
fn shared_session_information_update() {
    let rows = [
        (json!({}), Some("Port race")),
        (json!({ "title": null }), None),
        (
            json!({ "title": "Fix the port race" }),
            Some("Fix the port race"),
        ),
    ];
    for (fields, title) in rows {
        let mut run = Loop::session();
        run.update(
            "s1",
            json!({ "sessionUpdate": "session_info_update", "title": "Port race" }),
        );
        let mut update = json!({ "sessionUpdate": "session_info_update" });
        for (key, value) in fields.as_object().unwrap() {
            update[key] = value.clone();
        }
        run.update("s1", update);
        assert_eq!(run.s1().title.as_deref(), title, "{fields}");
    }
}

// Scenario: acp-v2 > Rules shared with version 1 > Shared rule table
// Row: `Notice update`.
fn shared_notice_update() {
    let mut run = Loop::session();
    run.update(
        "s1",
        json!({ "sessionUpdate": "notice", "severity": "warning", "title": "Rate limit", "description": "Slow down" }),
    );
    match run.s1().timeline.items() {
        [Item::Notice(notice)] => {
            assert_eq!(notice.severity, lott_core::model::Severity::Warning);
            assert_eq!(notice.title, "Rate limit");
            assert_eq!(notice.description.as_deref(), Some("Slow down"));
        }
        other => panic!("one notice: {other:?}"),
    }
}

fn announce(run: &mut Loop, child: &str, fields: Value) {
    let mut update = json!({ "sessionUpdate": "subagent_update", "sessionId": child });
    for (key, value) in fields.as_object().unwrap() {
        update[key] = value.clone();
    }
    run.update("s1", update);
}

// Scenario: acp-v2 > Rules shared with version 1 > Shared rule table
// Row: `Subagent update`.
fn shared_subagent_update() {
    // First announcement.
    let mut run = Loop::session();
    announce(&mut run, "c1", json!({ "title": "Tests" }));
    let child = run.get("c1");
    assert_eq!(child.parent, Some("s1".into()));
    assert_eq!(child.title.as_deref(), Some("Tests"));
    assert!(matches!(run.s1().timeline.items(), [Item::Subagent(id)] if id.0 == "c1"));
    // Capabilities are replaced as a whole.
    announce(&mut run, "c1", json!({ "capabilities": { "cancel": {} } }));
    assert!(run.get("c1").can_cancel);
    announce(&mut run, "c1", json!({ "capabilities": {} }));
    assert!(!run.get("c1").can_cancel);
    run.command(ModelCommand::Interrupt("c1".into()));
    assert!(run.sent("session/cancel").is_empty());
}

// Scenario: acp-v2 > Rules shared with version 1 > Shared rule table
// Row: `Activity of a child session`.
fn shared_activity_of_a_child_session() {
    // Child state table.
    let rows = [
        ("running", Activity::Running),
        ("idle", Activity::Idle),
        ("requires_action", Activity::RequiresAction),
        ("unknown", Activity::Unknown),
        ("thinking_hard", Activity::Busy),
    ];
    for (state, activity) in rows {
        let mut run = Loop::session();
        announce(&mut run, "c1", json!({ "state": { "state": state } }));
        assert_eq!(run.get("c1").activity(), activity, "{state}");
    }
    // Cancelled child.
    let mut run = Loop::session();
    announce(&mut run, "c1", json!({ "state": { "state": "running" } }));
    announce(
        &mut run,
        "c1",
        json!({ "state": { "state": "idle", "stopReason": "cancelled" } }),
    );
    let child = run.get("c1");
    assert_eq!(child.activity(), Activity::Idle);
    assert_eq!(
        child.last_turn.as_ref().and_then(|t| t.stop_reason.clone()),
        Some(StopReason::Cancelled)
    );
}

// Scenario: acp-v2 > Rules shared with version 1 > Shared rule table
// Row: `Session messages`.
fn shared_session_messages() {
    let mut run = Loop::session();
    run.update(
        "s1",
        json!({ "sessionUpdate": "session_message_chunk", "messageId": "sm1", "content": text("Run the tests") }),
    );
    run.update(
        "s1",
        json!({ "sessionUpdate": "session_message", "messageId": "sm1", "recipientSessionId": "c1" }),
    );
    match run.s1().timeline.items() {
        [Item::SessionMessage(message)] => {
            assert_eq!(blocks_text(&message.content), "Run the tests");
            assert_eq!(message.recipient, Some("c1".into()));
        }
        other => panic!("one session message: {other:?}"),
    }
    assert!(run.sent("session/prompt").is_empty());
}

// Scenario: acp-v2 > Rules shared with version 1 > Shared rule table
// Row: `Prompt suggestions update`.
fn shared_prompt_suggestions_update() {
    // New list replaces the old list.
    let mut run = Loop::session();
    run.update(
        "s1",
        json!({ "sessionUpdate": "prompt_suggestions_update", "suggestions": [{ "prompt": [text("Run the tests")] }] }),
    );
    assert_eq!(run.s1().suggestions.len(), 1);
    run.update(
        "s1",
        json!({ "sessionUpdate": "prompt_suggestions_update", "suggestions": [] }),
    );
    assert!(run.s1().suggestions.is_empty());
    // Suggestion with an image block.
    let image = json!({ "type": "image", "mimeType": "image/png", "data": "AAAA" });
    run.update(
        "s1",
        json!({ "sessionUpdate": "prompt_suggestions_update", "suggestions": [
            { "prompt": [text("Look"), image] },
            { "prompt": [text("Run the tests")] },
        ] }),
    );
    assert_eq!(
        run.s1().suggestions,
        [vec![ContentBlock::Text("Run the tests".into())]]
    );
}

// Scenario: acp-v2 > Rules shared with version 1 > Shared rule table
// Row: `Update for an unknown session`.
fn shared_update_for_an_unknown_session() {
    let mut run = Loop::session();
    let line = session_update("ghost", agent_chunk("m1", "A"));
    run.line(&line);
    assert!(run.s1().timeline.items().is_empty());
    assert!(run.state.sessions().get(&"ghost".into()).is_none());
    assert_eq!(run.ignored, [line]);
}

// Scenario: acp-v2 > Rules shared with version 1 > Shared rule table
// Row: `Child session routing`.
fn shared_child_session_routing() {
    // Update for a child.
    let mut run = Loop::session();
    announce(&mut run, "c1", json!({ "title": "Tests" }));
    run.update(
        "c1",
        json!({ "sessionUpdate": "tool_call_update", "toolCallId": "call_1", "title": "Run" }),
    );
    let in_child = run
        .get("c1")
        .timeline
        .get(&ItemKey::ToolCall("call_1".into()))
        .is_some();
    assert!(in_child);
    assert!(
        run.s1()
            .timeline
            .get(&ItemKey::ToolCall("call_1".into()))
            .is_none()
    );
    // Permission request of a child.
    run.line(&request(5, "session/request_permission", allow_once("c1")));
    assert_eq!(run.get("c1").requests.len(), 1);
    assert!(
        run.responses(5).is_empty(),
        "the request waits for the user"
    );
}

// Scenario: acp-v2 > Rules shared with version 1 > Shared rule table
// Row: `Malformed list item`.
fn shared_malformed_list_item() {
    // Permission option without an ID.
    let mut run = Loop::session();
    let params = json!({ "sessionId": "s1", "title": "Allow?", "options": [
        { "name": "Bad", "kind": "allow_once" },
        { "optionId": "no", "name": "No", "kind": "reject_once" },
    ] });
    let line = request(5, "session/request_permission", params);
    run.line(&line);
    match &run.s1().requests[0].kind {
        RequestKind::Permission { options, .. } => {
            let names: Vec<&str> = options.iter().map(|o| o.name.as_str()).collect();
            assert_eq!(names, ["No"]);
        }
        other => panic!("a permission request: {other:?}"),
    }
    assert_eq!(run.ignored, [line]);
    // Plan entry without content: v2 sends the entries in `plan_update`.
    let mut run = Loop::session();
    let line = session_update(
        "s1",
        plan_update(json!({ "type": "items", "planId": "default", "entries": [
            { "content": "One", "priority": "high", "status": "pending" },
            { "priority": "high", "status": "pending" },
            { "content": "Three", "priority": "high", "status": "pending" },
        ] })),
    );
    run.line(&line);
    match &run.s1().plans[..] {
        [(id, Plan::Items(entries))] => {
            assert_eq!(id.0, "default");
            let contents: Vec<&str> = entries.iter().map(|e| e.content.as_str()).collect();
            assert_eq!(contents, ["One", "Three"]);
        }
        other => panic!("one items plan: {other:?}"),
    }
    assert_eq!(run.ignored, [line]);
}

// Scenario: acp-v2 > Rules shared with version 1 > Shared rule table
// Row: `Cancel of a request of lott`.
fn shared_cancel_of_a_request_of_lott() {
    // User cancels a login request: v2 sends `auth/login` in place of `authenticate`.
    let mut run = with_methods(json!([{ "methodId": "api-key", "name": "API key" }]));
    run.command(ModelCommand::Authenticate {
        method: "api-key".into(),
    });
    let id = run.id_of("auth/login");
    run.command(ModelCommand::CancelAuthenticate);
    assert_eq!(
        run.last("$/cancel_request")["params"],
        json!({ "requestId": id })
    );
    // Agent confirms the cancel: no error.
    let mark = run.events.len();
    run.respond_error(id, -32800, "cancelled");
    assert_eq!(run.state.error(), None);
    assert!(
        run.events[mark..]
            .iter()
            .all(|e| !matches!(e, AgentEvent::Error(_) | AgentEvent::AuthFailed(_)))
    );
}

/// The error text of a failed `session/set_title` for a stored session.
fn error_text_of(code: i64, message: Option<&str>) -> Option<String> {
    let mut run = Loop::session_with(json!({ "session": { "title": {} } }));
    run.command(ModelCommand::SetTitle {
        session: "old".into(),
        title: "T".into(),
    });
    let id = run.id_of("session/set_title");
    let mut error = json!({ "code": code });
    if let Some(message) = message {
        error["message"] = json!(message);
    }
    run.line(&json!({ "jsonrpc": "2.0", "id": id, "error": error }).to_string());
    run.state.error().map(str::to_owned)
}

// Scenario: acp-v2 > Rules shared with version 1 > Shared rule table
// Row: `Error text`.
fn shared_error_text() {
    // Error name table.
    let table = [
        (-32700, "parse error"),
        (-32600, "invalid request"),
        (-32601, "method not found"),
        (-32602, "invalid params"),
        (-32603, "internal error"),
        (-32800, "request cancelled"),
        (-32000, "authentication required"),
        (-32002, "not found"),
    ];
    for (code, name) in table {
        assert_eq!(
            error_text_of(code, Some("")).as_deref(),
            Some(format!("Error {code}: {name}").as_str())
        );
    }
    // Error with a message.
    assert_eq!(
        error_text_of(-32603, Some("model overloaded")).as_deref(),
        Some("Error -32603: model overloaded")
    );
    // Unknown code without a message.
    assert_eq!(
        error_text_of(-31000, None).as_deref(),
        Some("Error -31000: unknown error")
    );
}

// Scenario: acp-v2 > Rules shared with version 1 > Unknown extension request on version 2
fn an_extension_request_gets_method_not_found() {
    let mut run = Loop::session();
    run.line(&request(12, "_vendor/ask", json!({})));
    let responses = run.responses(12);
    assert_eq!(responses.len(), 1);
    assert_eq!(responses[0]["error"]["code"], -32601);
}

// The adapter on a real agent process: this test binary with a script.

struct FakeAgent {
    dir: tempfile::TempDir,
    link: Box<dyn AgentLink>,
    events: Arc<Mutex<Vec<AgentEvent>>>,
}

impl FakeAgent {
    fn start(script: &Script) -> Self {
        let dir = tempfile::tempdir().expect("a temporary directory");
        let script = Script(
            script
                .0
                .iter()
                .cloned()
                .map(|step| in_dir(step, dir.path()))
                .collect(),
        );
        let path = dir.path().join("script.json");
        script.write_to(&path);
        let events = Arc::new(Mutex::new(Vec::new()));
        let sink = Arc::clone(&events);
        let command = AgentCommand {
            program: std::env::current_exe().unwrap().into_os_string(),
            args: vec![FAKE_AGENT.into(), path.into_os_string()],
            protocol: Protocol::V2,
            ..AgentCommand::default()
        };
        let link = Acp::new().connect(
            command,
            Box::new(move |event| sink.lock().unwrap().push(event)),
        );
        FakeAgent { dir, link, events }
    }

    fn events(&self) -> Vec<AgentEvent> {
        self.events.lock().unwrap().clone()
    }

    fn wait_for(&self, claim: &str, holds: impl Fn(&AgentEvent) -> bool) {
        let start = Instant::now();
        while !self.events().iter().any(&holds) {
            assert!(
                start.elapsed() < TIMEOUT,
                "timeout: {claim}\nevents: {:?}",
                self.events()
            );
            thread::sleep(Duration::from_millis(10));
        }
    }

    fn wait_for_failure(&self) -> FailureKind {
        self.wait_for("a failure", |e| matches!(e, AgentEvent::Failed(_)));
        self.events()
            .into_iter()
            .find_map(|e| match e {
                AgentEvent::Failed(failure) => Some(failure.kind),
                _ => None,
            })
            .expect("a failure")
    }

    fn lines(&self, name: &str) -> Vec<String> {
        std::fs::read_to_string(self.dir.path().join(name))
            .unwrap_or_default()
            .lines()
            .map(str::to_owned)
            .collect()
    }

    fn records(&self) -> Vec<Record> {
        self.lines("agents.jsonl")
            .iter()
            .map(|line| serde_json::from_str(line).expect("a record"))
            .collect()
    }

    fn stop(self) {
        self.link.stop();
    }
}

/// The step with its files in the directory `dir`.
fn in_dir(step: Step, dir: &Path) -> Step {
    let at = |path: PathBuf| dir.join(path);
    match step {
        Step::Read { save } => Step::Read { save: save.map(at) },
        Step::ReadAll { save } => Step::ReadAll { save: save.map(at) },
        Step::Record { path } => Step::Record { path: at(path) },
        Step::Touch { path } => Step::Touch { path: at(path) },
        Step::IfFileExists { path, then } => Step::IfFileExists {
            path: at(path),
            then: then.into_iter().map(|step| in_dir(step, dir)).collect(),
        },
        other => other,
    }
}

/// Whether the process `pid` still runs.
fn process_runs(pid: u32) -> bool {
    Path::new(&format!("/proc/{pid}")).exists()
}

// The rules of `prompt-turn` that only v2 has.

/// The text of each row of the transcript of the visible session.
fn transcript_text(run: &Loop) -> Vec<String> {
    run.state
        .transcript_frame(80, 30)
        .rows
        .into_iter()
        .map(|row| row.plain_text())
        .collect()
}

// Scenario: prompt-turn > Prompt that the agent did not take > Error in v2
fn a_v2_error_marks_the_message_not_sent_and_writes_the_note() {
    let mut run = Loop::session();
    send(&mut run, "fix it");
    let id = run.id_of("session/prompt");

    run.respond_error(id, -32603, "boom");

    assert_eq!(timeline_notes(run.s1()), ["Error -32603: boom"]);
    let rows = transcript_text(&run);
    let message = rows
        .iter()
        .position(|row| row.trim() == "fix it")
        .unwrap_or_else(|| panic!("the transcript shows the user message: {rows:#?}"));
    assert!(
        rows[message + 1].contains("not sent"),
        "the row after the user message shows `not sent`: {rows:#?}"
    );
}

// Scenario: prompt-turn > Prompt that waits for the agent > Agent of v2 takes the prompt
fn a_v2_prompt_into_a_busy_turn_joins_the_timeline_at_its_end_when_taken() {
    let mut run = Loop::session();
    run.report(json!({ "state": "running" }));
    run.line(&message_v2("s1", "agent_message", "m1", "working"));
    run.type_text("use the other file");
    run.run("prompt.send_now");
    let id = run.id_of("session/prompt");

    run.respond(id, json!({ "messageId": "m7" }));

    match run.s1().timeline.items().last() {
        Some(Item::Message(message)) => {
            assert_eq!(message.kind, MessageKind::User);
            assert_eq!(blocks_text(&message.content), "use the other file");
        }
        other => panic!("the last item is the user message: {other:?}"),
    }
}

/// The notifications after `act`. The terminal has no focus, so each event
/// of the settings makes a notification.
fn notifications_after(run: &mut Loop, act: impl FnOnce(&mut Loop)) -> Vec<String> {
    run.state.update(Event::Focus(false));
    run.state.take_terminal_notifications();
    act(run);
    run.state.take_terminal_notifications()
}

/// The suffix of the notification of the event `needs_you`.
const NEEDS_YOU: &str = ": needs you";

// Scenario: prompt-turn > Notification events > Turn end in a replay
fn a_turn_end_in_a_replay_raises_no_event() {
    let mut run = opening();
    let id = run.id_of("session/resume");
    let notifications = notifications_after(&mut run, |run| {
        run.line(&message_v2("s2", "user_message", "u1", "fix it"));
        run.line(&state_update_v2("s2", json!({ "state": "running" })));
        run.line(&state_update_v2(
            "s2",
            json!({ "state": "idle", "stopReason": "end_turn" }),
        ));
        run.update("s2", json!({ "sessionUpdate": "replay_complete" }));
        run.respond(id, json!({ "configOptions": [] }));
    });
    assert_eq!(run.get("s2").timeline.items().len(), 1);
    assert_eq!(notifications, Vec::<String>::new());
}

// Scenario: prompt-turn > Event for a state that needs the user > State that needs the user in v2
fn a_v2_state_that_needs_the_user_raises_needs_you_one_time() {
    let mut run = Loop::session();
    let notifications = notifications_after(&mut run, |run| {
        run.report(json!({ "state": "running" }));
        run.report(json!({ "state": "requires_action" }));
        run.report(json!({ "state": "requires_action" }));
    });
    assert_eq!(notifications.len(), 1, "{notifications:?}");
    assert!(notifications[0].ends_with(NEEDS_YOU), "{notifications:?}");
}

// Scenario: prompt-turn > Event for a state that needs the user > State after a request
fn a_v2_state_after_a_waiting_request_raises_no_second_needs_you() {
    let mut run = Loop::session();
    run.report(json!({ "state": "running" }));
    let notifications = notifications_after(&mut run, |run| {
        run.line(&request(
            7,
            "session/request_permission",
            permission_params("s1", json!({})),
        ));
        run.report(json!({ "state": "requires_action" }));
    });
    assert!(!run.s1().requests.is_empty(), "the request waits");
    assert_eq!(notifications.len(), 1, "{notifications:?}");
    assert!(notifications[0].ends_with(NEEDS_YOU), "{notifications:?}");
}

/// The background row after a report of `s1` with this background list.
fn background_row_of(background: Value) -> Option<String> {
    let mut run = Loop::session();
    run.report(json!({ "state": "idle", "background": background }));
    run.state.background_row()
}

// Scenario: prompt-turn > Background work row > Three types of background work
fn the_background_row_counts_three_types() {
    let row = background_row_of(json!([
        { "type": "terminal", "terminalId": "t1" },
        { "type": "terminal", "terminalId": "t2" },
        { "type": "tool_call", "toolCallId": "c1" },
        { "type": "subagent", "sessionId": "c2" },
    ]));
    assert_eq!(
        row.as_deref(),
        Some("Background: 2 terminals, 1 tool call, 1 subagent")
    );
}

// Scenario: prompt-turn > Background work row > Word table
fn the_background_row_has_the_word_of_each_row() {
    let rows = [
        (
            json!([{ "type": "terminal", "terminalId": "t1" }]),
            "Background: 1 terminal",
        ),
        (
            json!([
                { "type": "tool_call", "toolCallId": "c1" },
                { "type": "tool_call", "toolCallId": "c2" },
            ]),
            "Background: 2 tool calls",
        ),
        (
            json!([
                { "type": "subagent", "sessionId": "a1" },
                { "type": "subagent", "sessionId": "a2" },
            ]),
            "Background: 2 subagents",
        ),
        (
            json!([{ "type": "_job", "id": "j1" }]),
            "Background: 1 other",
        ),
    ];
    for (background, text) in rows {
        assert_eq!(background_row_of(background).as_deref(), Some(text));
    }
}

// Scenario: prompt-turn > Background work row > Empty list
fn an_empty_background_list_shows_no_row() {
    let mut run = Loop::session();
    run.report(
        json!({ "state": "idle", "background": [{ "type": "terminal", "terminalId": "t1" }] }),
    );
    assert!(run.state.background_row().is_some());
    run.report(json!({ "state": "idle", "background": [] }));
    assert_eq!(run.state.background_row(), None);
}

// Scenario: prompt-turn > Background work row > No report
fn a_state_with_no_background_shows_no_row() {
    let mut run = Loop::session();
    run.report(json!({ "state": "running" }));
    assert_eq!(run.state.background_row(), None);
}

// Scenario: permissions > Subjects of a v2 request > Tool call subject
fn a_tool_call_subject_with_a_diff_shows_the_diff_in_the_dialog() {
    let mut run = Loop::session();
    let patch_text = "--- /work/a.rs\n+++ /work/a.rs\n@@ -1 +1 @@\n-old line\n+new line\n";
    let diff = diff_item(
        json!({ "operation": "modify", "path": "/work/a.rs" }),
        Some(json!({ "format": "git_patch", "text": patch_text })),
    );
    let subject = json!({ "type": "tool_call", "toolCall": {
        "toolCallId": "t3", "title": "Edit a.rs", "content": [diff],
    } });
    let params = permission_params("s1", json!({ "title": "Allow edit?", "subject": subject }));
    run.line(&request(7, "session/request_permission", params));

    assert!(
        matches!(
            run.s1().timeline.get(&ItemKey::ToolCall("t3".into())),
            Some(Item::ToolCall(_))
        ),
        "the timeline has the tool call t3"
    );
    let lines = run
        .state
        .permission_layout()
        .expect("the dialog shows")
        .lines();
    assert!(
        lines.iter().any(|line| line.contains("-old line"))
            && lines.iter().any(|line| line.contains("+new line")),
        "the dialog shows the diff: {lines:#?}"
    );
}
