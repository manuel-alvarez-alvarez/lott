//! The `acp-v1` capability: lines in, lines and model state out.
//!
//! Most tests drive the v1 machine directly. The tests that also prove a
//! scenario of another capability run in ACP v1 and in ACP v2, through the
//! machine of `common`. The tests of the process run the
//! adapter on a real agent process. This test binary is also that agent: with
//! the argument `--fake-agent <script>`, `main` runs the script of the fake agent.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use libtest_mimic::Trial;
use lott_acp::Acp;
use lott_core::model::{
    Activity, AnchorEntity, AnchorPosition, Choice, CompactionStatus, ConfigValue, ContentBlock,
    ContextUse, Cost, CursorAnchor, EntryStatus, FieldKind, FormSchema, Item, ItemKey, LocalId,
    Message, MessageKind, Note, NoteKind, OptionKind, PendingRequest, Plan, Priority, PromptId,
    QuestionMode, RequestId, RequestKind, ResourceBody, Session, SessionEvent, SessionUpdate,
    Severity, StopReason, ToolCall, ToolContent, ToolKind, ToolStatus, TurnError,
};
use lott_core::settings::Provider;
use lott_core::{
    AgentCommand, AgentEvent, AgentLink, AgentPort, AuthKind, Event, FormValue, ModelCommand,
    OptionValue, QuestionAnswer, State,
};
use lott_fake_agent::{
    Script, Step, initialize_result, initialize_result_with, notification, permission_request,
    request, session_update,
};
use serde_json::{Value, json};

// This file does not use the macro of `common`.

use crate::common::{Machine, Output, Version};

use crate::FAKE_AGENT;
const TIMEOUT: Duration = Duration::from_secs(10);

macro_rules! trials {
    ($($name:ident),* $(,)?) => {
        vec![$(test_trial!(stringify!($name), || {
            $name();
            Ok(())
        })),*]
    };
}

/// The trials `v1::<name>` and `v2::<name>` of functions that take the
/// [`Version`].
macro_rules! trials_in_both_versions {
    ($($name:ident),* $(,)?) => {{
        let mut trials = Vec::new();
        for (prefix, version) in [("v1", Version::V1), ("v2", Version::V2)] {
            $(trials.push(test_trial!(format!("{prefix}::{}", stringify!($name)), move || {
                $name(version);
                Ok(())
            }));)*
        }
        trials
    }};
}

/// The trials of this module.
pub fn trials() -> Vec<Trial> {
    let mut tests = trials![
        initialize_has_the_client_capabilities_of_the_spec,
        initialize_has_session_cursors,
        request_ids_start_at_1_and_increase,
        a_new_agent_process_starts_again_at_1,
        an_invalid_line_is_logged_and_the_next_update_applies,
        a_batch_applies_no_notification_and_keeps_the_connection,
        a_response_with_an_unknown_id_changes_nothing,
        a_request_with_null_params_gets_method_not_found,
        no_method_is_sent_without_its_gate,
        no_session_load_without_the_capability,
        session_fork_with_the_capability,
        providers_set_with_the_capability,
        a_capability_of_the_wrong_type_is_absent,
        the_status_has_not_reported_without_agent_information,
        the_status_has_no_capability_without_agent_capabilities,
        the_status_shows_session_load_from_the_initialize_result,
        an_empty_object_is_a_present_capability,
        no_resource_block_without_embedded_context,
        new_session_params_have_cwd_and_mcp_servers,
        additional_directories_go_with_the_capability,
        additional_directories_stay_without_the_capability,
        resume_sends_the_server_list,
        config_options_win_over_modes,
        a_null_load_result_makes_a_live_session,
        modes_make_one_mode_option,
        a_mode_update_sets_the_mode_option,
        a_mode_update_does_not_change_an_agent_option,
        a_config_option_update_replaces_the_list,
        grouped_values_keep_their_order_and_group,
        a_select_value_sends_set_config_option,
        a_boolean_value_sends_its_type,
        the_mode_option_sends_set_mode,
        a_permission_request_keeps_its_options_and_its_tool_call,
        a_permission_request_makes_a_missing_tool_call,
        a_selected_option_gets_its_response,
        an_interrupt_cancels_a_permission_request_once,
        form_fields_keep_the_order_of_the_json_text,
        a_form_question_keeps_the_requested_schema,
        a_question_without_a_session_belongs_to_the_connection,
        a_form_answer_sends_the_content,
        a_completion_for_an_unknown_id_changes_nothing,
        a_file_read_request_gets_method_not_found,
        an_extension_request_gets_method_not_found_and_the_turn_continues,
        malformed_requests_get_invalid_params,
        a_question_with_an_unknown_mode_gets_invalid_params,
        a_request_for_an_unknown_session_gets_not_found,
        the_agent_withdraws_a_permission_request,
        a_late_withdrawal_sends_nothing,
        a_choice_list_with_no_entry_takes_the_keys_without_a_crash,
        an_interrupt_cancels_a_waiting_question,
        the_completion_of_an_accepted_url_question_reaches_the_session,
        an_extension_notification_sends_nothing,
        each_session_update_has_its_model_effect,
        an_update_applies_after_the_turn,
        a_cursor_update_makes_the_cursor,
        a_chunk_keeps_its_message_id,
        a_null_message_id_is_absent,
        a_tool_call_with_an_id_and_a_title_has_the_defaults,
        a_second_tool_call_message_changes_the_given_fields,
        an_update_before_the_tool_call_makes_it,
        an_update_with_a_name_takes_the_name_as_title,
        null_keeps_a_tool_call_field,
        a_content_list_replaces_the_list,
        an_empty_location_list_empties_the_list,
        each_tool_content_type_has_its_model_item,
        a_diff_without_old_text_adds_a_file,
        a_location_with_line_zero_has_no_line,
        a_plan_replaces_the_default_plan,
        a_plan_stays_next_to_a_named_plan,
        a_markdown_plan_replaces_an_items_plan,
        the_removal_of_an_unknown_plan_changes_nothing,
        a_command_keeps_its_hint,
        a_malformed_command_input_has_no_hint,
        the_title_has_three_states,
        a_usage_update_without_a_cost_keeps_the_cost,
        a_usage_update_with_a_cost_sets_the_cost,
        a_notice_makes_a_notice_item,
        a_summary_chunk_makes_the_compaction,
        a_summary_replaces_the_chunks,
        the_first_subagent_update_announces_the_child,
        child_capabilities_are_replaced_as_a_whole,
        each_child_state_has_its_activity,
        a_cancelled_child_is_idle_with_its_stop_reason,
        a_session_message_chunk_and_message_make_one_item,
        an_empty_suggestion_list_removes_the_suggestions,
        a_suggestion_with_an_image_is_dropped,
        an_unknown_update_changes_nothing,
        a_tool_call_without_an_id_is_logged,
        an_update_for_an_unknown_session_is_logged,
        an_update_for_a_child_goes_to_the_child,
        a_permission_request_of_a_child_goes_to_the_child,
        a_block_of_an_unknown_type_is_unsupported,
        each_unknown_value_has_its_effect,
        an_unknown_stop_reason_keeps_its_text,
        an_unknown_tool_status_keeps_the_status,
        an_unknown_field_is_ignored,
        a_permission_option_without_an_id_is_dropped,
        a_plan_entry_without_content_is_dropped,
        a_turn_runs_from_the_prompt_to_the_response,
        a_second_prompt_waits_for_the_response,
        an_error_response_ends_the_turn_with_the_error,
        an_authentication_error_asks_for_a_login,
        a_failed_session_new_ends_the_starting_session,
        the_session_new_response_names_its_starting_session,
        an_authentication_error_on_session_new_asks_for_a_login,
        the_turn_keeps_its_token_use,
        a_result_without_usage_has_no_token_use,
        a_permission_request_requires_action,
        an_interrupt_cancels_after_session_cancel,
        an_update_after_the_interrupt_applies,
        a_cancelled_response_ends_the_turn,
        stopping_a_child_cancels_it_and_its_requests,
        the_turn_end_cancels_a_waiting_request,
        a_close_cancels_a_waiting_question_first,
        updates_before_the_load_response_are_history,
        a_child_in_the_history_has_no_activity,
        terminal_info_makes_a_display_terminal,
        terminal_content_makes_a_display_terminal,
        terminal_output_is_appended,
        output_and_exit_apply_in_order,
        an_exit_without_a_code_ends_the_terminal,
        the_output_delta_key_appends,
        output_before_the_terminal_is_held,
        steering_has_its_params,
        no_steering_without_the_gate,
        each_steering_outcome_has_its_effect,
        a_failed_steering_returns_the_prompt,
        steering_method_not_found_interrupts_and_turns_steering_off,
        a_required_prompt_after_the_turn_end_is_sent,
        a_terminal_auth_method_has_its_args_and_env,
        an_auth_method_without_a_type_is_an_agent_method,
        a_legacy_method_runs_its_command,
        a_terminal_method_ignores_legacy_data,
        legacy_data_without_a_command_is_an_agent_method,
        lott_sends_and_reads_only_the_meta_keys_of_the_table,
        a_private_meta_key_changes_nothing,
        a_malformed_terminal_output_is_absent,
        a_login_cancel_sends_cancel_request,
        a_cancelled_login_shows_no_error,
        an_error_without_a_message_takes_the_name_of_the_code,
        an_error_with_a_message_shows_the_message,
        an_unknown_code_without_a_message_is_an_unknown_error,
        a_prompt_response_after_a_close_changes_no_state,
        each_session_response_after_a_close_changes_no_state,
        null_keeps_the_raw_input_and_output,
        the_response_of_one_load_ends_only_its_history,
        updated_at_has_three_states,
        a_malformed_block_of_a_list_is_dropped_and_marked,
    ];
    tests.extend(trials_in_both_versions![
        an_unknown_mode_writes_a_warning_note,
        a_cancel_after_the_answer_of_a_question_sends_nothing,
        a_child_request_gets_the_choice_of_the_user,
        an_interrupt_of_the_parent_keeps_the_child_request,
        a_cancelled_child_gets_its_requests_cancelled,
    ]);
    tests
}

// The machine under test, with the model state that its events make.

struct Harness {
    machine: Machine,
    state: State,
    /// Each message that `lott` sent, in order.
    lines: Vec<Value>,
    events: Vec<AgentEvent>,
    ignored: Vec<String>,
}

const CWD: &str = "/work/app";

impl Harness {
    /// A machine that sent `initialize` and got `result`.
    fn with_result(result: Value) -> Self {
        Self::with_result_in(Version::V1, result)
    }

    /// A machine of `version` that sent `initialize` and got `result` in
    /// the v1 form.
    fn with_result_in(version: Version, result: Value) -> Self {
        let mut machine = Machine::new(version, "fake-agent");
        let start = machine.start();
        let mut harness = Harness {
            machine,
            state: State::default(),
            lines: Vec::new(),
            events: Vec::new(),
            ignored: Vec::new(),
        };
        harness.absorb(start);
        harness.respond(1, result);
        harness
    }

    /// A connected agent with these capabilities.
    fn agent(capabilities: Value) -> Self {
        Self::with_result(initialize_result_with(capabilities))
    }

    /// A connected agent with these capabilities and the live session `s1`.
    fn session(capabilities: Value) -> Self {
        Self::session_in(Version::V1, capabilities)
    }

    /// A connected agent of `version` with these capabilities and the live
    /// session `s1`.
    fn session_in(version: Version, capabilities: Value) -> Self {
        let mut harness = Self::with_result_in(version, initialize_result_with(capabilities));
        harness.new_session(json!({ "sessionId": "s1" }));
        harness
    }

    fn new_session(&mut self, result: Value) {
        self.command(ModelCommand::NewSession {
            local: LocalId(1),
            cwd: CWD.into(),
            additional_directories: Vec::new(),
        });
        let id = self.id_of("session/new");
        self.respond(id, result);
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
                Output::HandshakeFailed(cause) => panic!("the handshake failed: {cause}"),
            }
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

    fn response(&self, id: impl Into<Value>) -> &Value {
        let responses = self.responses(id);
        assert_eq!(responses.len(), 1, "one response");
        responses[0]
    }

    fn get(&self, id: &str) -> &Session {
        self.state
            .sessions()
            .get(&id.into())
            .unwrap_or_else(|| panic!("the session {id} exists"))
    }

    fn tool(&self, session: &str, id: &str) -> &ToolCall {
        match self
            .get(session)
            .timeline
            .get(&ItemKey::ToolCall(id.into()))
        {
            Some(Item::ToolCall(call)) => call,
            _ => panic!("the tool call {id} exists"),
        }
    }

    /// Send a prompt with the text `go` in `s1`.
    fn prompt(&mut self, prompt: u64) {
        self.command(ModelCommand::Prompt {
            session: "s1".into(),
            prompt: PromptId(prompt),
            content: vec![ContentBlock::Text("go".into())],
        });
    }

    fn end_turn(&mut self) {
        let id = self.id_of("session/prompt");
        self.respond(id, json!({ "stopReason": "end_turn" }));
    }

    /// The model events of the session updates since `mark`.
    fn updates_since(&self, mark: usize) -> Vec<&SessionUpdate> {
        self.events[mark..]
            .iter()
            .filter_map(|event| match event {
                AgentEvent::Session(SessionEvent::Update { update, .. }) => Some(update),
                _ => None,
            })
            .collect()
    }
}

fn text(text: &str) -> Value {
    json!({ "type": "text", "text": text })
}

fn chunk(kind: &str, words: &str) -> Value {
    json!({ "sessionUpdate": kind, "content": text(words) })
}

/// The text of each message of a kind, in the order of the timeline.
fn messages(session: &Session, kind: MessageKind) -> Vec<String> {
    session
        .timeline
        .items()
        .iter()
        .filter_map(|item| match item {
            Item::Message(message) if message.kind == kind => Some(message_text(message)),
            _ => None,
        })
        .collect()
}

fn message_text(message: &Message) -> String {
    blocks_text(&message.content)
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

fn option_names(request: &PendingRequest) -> Vec<&str> {
    match &request.kind {
        RequestKind::Permission { options, .. } => {
            options.iter().map(|o| o.name.as_str()).collect()
        }
        RequestKind::Question(_) => panic!("the request is a permission request"),
    }
}

fn request_id(id: u64) -> RequestId {
    RequestId(id.to_string())
}

fn options() -> Value {
    json!([
        { "optionId": "yes", "name": "Yes", "kind": "allow_once" },
        { "optionId": "no", "name": "No", "kind": "reject_once" },
    ])
}

/// The agent sends the permission request `id` for the tool call `call_1` of `session`.
fn ask_permission(harness: &mut Harness, id: u64, session: &str) {
    let call = json!({ "toolCallId": "call_1", "title": "Edit main.rs" });
    harness.line(&permission_request(id, session, call, options()));
}

fn form_question(harness: &mut Harness, id: u64, session: &str) {
    let params = json!({
        "sessionId": session,
        "mode": "form",
        "message": "Who?",
        "requestedSchema": { "type": "object", "properties": { "name": { "type": "string" } } },
    });
    harness.line(&request(id, "elicitation/create", params));
}

fn announce_child(harness: &mut Harness, child: &str, extra: Value) {
    let mut update = json!({ "sessionUpdate": "subagent_update", "sessionId": child });
    for (key, value) in extra.as_object().unwrap() {
        update[key] = value.clone();
    }
    harness.update("s1", update);
}

// Initialize parameters

// Scenario: acp-v1 > Initialize parameters > Parameters of the request
fn initialize_has_the_client_capabilities_of_the_spec() {
    let agent = FakeAgent::start(&Script::new().then(Step::Read {
        save: Some(PathBuf::from("first.jsonl")),
    }));
    let first = agent.wait_for_lines("first.jsonl", 1);
    let message: Value = serde_json::from_str(&first[0]).unwrap();
    let expected = json!({
        "protocolVersion": 1,
        "clientInfo": { "name": "lott", "version": env!("CARGO_PKG_VERSION") },
        "clientCapabilities": {
            "fs": { "readTextFile": false, "writeTextFile": false },
            "terminal": false,
            "auth": { "terminal": true },
            "elicitation": { "form": {}, "url": {} },
            "plan": {},
            "subagents": {},
            "session": {
                "configOptions": { "boolean": {} },
                "notices": {},
                "compaction": {},
                "promptSuggestions": {},
                "cursors": {}
            },
            "_meta": { "terminal_output": true, "terminal-auth": true }
        }
    });
    assert_eq!(message["method"], "initialize");
    assert_eq!(message["params"], expected);
    agent.stop();
}

// Scenario: acp-v1 > Initialize parameters > No session cursors
fn initialize_has_session_cursors() {
    let harness = Harness::agent(json!({}));
    let session = &harness.last("initialize")["params"]["clientCapabilities"]["session"];
    assert_eq!(session["cursors"], json!({}));
}

// Request IDs

// Scenario: acp-v1 > Request IDs > IDs increase
fn request_ids_start_at_1_and_increase() {
    let harness = Harness::session(json!({}));
    assert_eq!(harness.last("initialize")["id"], 1);
    assert_eq!(harness.last("session/new")["id"], 2);
}

// Scenario: acp-v1 > Request IDs > New agent process
fn a_new_agent_process_starts_again_at_1() {
    for _ in 0..2 {
        let agent = FakeAgent::start(&Script::new().then(Step::Read {
            save: Some(PathBuf::from("first.jsonl")),
        }));
        let first = agent.wait_for_lines("first.jsonl", 1);
        let message: Value = serde_json::from_str(&first[0]).unwrap();
        assert_eq!(message["id"], 1);
        agent.stop();
    }
}

// Lines that lott ignores

// Scenario: acp-v1 > Lines that lott ignores > Invalid line between two updates
fn an_invalid_line_is_logged_and_the_next_update_applies() {
    let mut harness = Harness::session(json!({}));
    harness.line("hello");
    harness.update("s1", chunk("agent_message_chunk", "Hi"));
    assert_eq!(messages(harness.get("s1"), MessageKind::Agent), ["Hi"]);
    assert_eq!(harness.ignored, ["hello"]);
}

// Scenario: acp-v1 > Lines that lott ignores > Batch from the agent
fn a_batch_applies_no_notification_and_keeps_the_connection() {
    let batch = Value::Array(vec![
        serde_json::from_str(&session_update("s1", chunk("agent_message_chunk", "A"))).unwrap(),
        serde_json::from_str(&session_update("s1", chunk("agent_message_chunk", "B"))).unwrap(),
    ]);
    let agent = FakeAgent::start(
        &Script::new()
            .handshake(initialize_result(Some("fake"), None))
            .then(Step::Read { save: None })
            .then(Step::Respond {
                result: json!({ "sessionId": "s1" }),
            })
            .then(Step::Write {
                line: batch.to_string(),
            })
            .then(Step::Write {
                line: session_update("s1", chunk("agent_message_chunk", "C")),
            }),
    );
    agent.wait_for("the connection", |e| {
        matches!(e, AgentEvent::Connected { .. })
    });
    agent.link.send(ModelCommand::NewSession {
        local: LocalId(1),
        cwd: CWD.into(),
        additional_directories: Vec::new(),
    });
    let chunks = || {
        agent
            .events()
            .iter()
            .filter_map(|event| match event {
                AgentEvent::Session(SessionEvent::Update {
                    update: SessionUpdate::MessageChunk { block, .. },
                    ..
                }) => Some(blocks_text(std::slice::from_ref(block))),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    agent.wait_for("the chunk after the batch", |_| {
        chunks().contains(&"C".into())
    });
    assert_eq!(chunks(), ["C"]);
    agent.stop();
}

// Scenario: acp-v1 > Lines that lott ignores > Response with an unknown ID
fn a_response_with_an_unknown_id_changes_nothing() {
    let mut harness = Harness::session(json!({}));
    let (lines, events) = (harness.lines.len(), harness.events.len());
    let response = json!({ "jsonrpc": "2.0", "id": 99, "result": {} }).to_string();
    harness.line(&response);
    assert_eq!(harness.lines.len(), lines);
    assert_eq!(harness.events.len(), events);
    assert_eq!(harness.ignored, [response]);
}

// Scenario: acp-v1 > Lines that lott ignores > Null parameters
fn a_request_with_null_params_gets_method_not_found() {
    let mut harness = Harness::session(json!({}));
    harness.line(r#"{"jsonrpc":"2.0","id":4,"method":"terminal/create","params":null}"#);
    assert_eq!(harness.response(4)["error"]["code"], -32601);
}

// Method gates

// Scenario: acp-v1 > Method gates > Method table
fn no_method_is_sent_without_its_gate() {
    let mut result = initialize_result(Some("fake"), None);
    result["authMethods"] = json!([{ "id": "login", "name": "Log in", "type": "terminal" }]);
    let mut harness = Harness::with_result(result);
    harness.new_session(json!({ "sessionId": "s1" }));
    announce_child(&mut harness, "c1", json!({ "capabilities": {} }));
    let mark = harness.lines.len();
    let s1 = || "s1".into();
    let place = || (PathBuf::from(CWD), Vec::new());
    let commands = [
        ModelCommand::Authenticate {
            method: "login".into(),
        },
        ModelCommand::Authenticate {
            method: "other".into(),
        },
        ModelCommand::Logout,
        ModelCommand::OpenSession {
            id: "s9".into(),
            cwd: place().0,
            additional_directories: place().1,
        },
        ModelCommand::ListSessions {
            cwd: None,
            cursor: None,
            archived: false,
        },
        ModelCommand::DeleteSession(s1()),
        ModelCommand::ForkSession {
            local: LocalId(1),
            id: s1(),
            cwd: place().0,
            additional_directories: place().1,
            cursor: None,
        },
        ModelCommand::SetTitle {
            session: s1(),
            title: "T".into(),
        },
        ModelCommand::SetOption {
            session: s1(),
            option: "mode".into(),
            value: OptionValue::Select("plan".into()),
        },
        ModelCommand::SetOption {
            session: s1(),
            option: "model".into(),
            value: OptionValue::Select("opus".into()),
        },
        ModelCommand::Interrupt("c1".into()),
        ModelCommand::CancelAuthenticate,
        ModelCommand::SetProvider {
            id: "main".into(),
            provider: Provider::default(),
        },
        ModelCommand::ListProviders,
        ModelCommand::DisableProvider("main".into()),
    ];
    for command in commands {
        harness.command(command);
    }
    assert!(
        harness.lines[mark..].is_empty(),
        "{:?}",
        &harness.lines[mark..]
    );
    // Close and steering: `session/close` and `_session/steering` stay unsent.
    harness.prompt(1);
    harness.command(ModelCommand::SendNow {
        session: "s1".into(),
        prompt: PromptId(2),
        content: vec![ContentBlock::Text("now".into())],
    });
    harness.command(ModelCommand::CloseSession("s1".into()));
    assert!(harness.sent("_session/steering").is_empty());
    assert!(harness.sent("session/close").is_empty());
}

// Scenario: acp-v1 > Method gates > Agent without session load
fn no_session_load_without_the_capability() {
    let mut harness = Harness::agent(json!({}));
    harness.command(ModelCommand::OpenSession {
        id: "s1".into(),
        cwd: CWD.into(),
        additional_directories: Vec::new(),
    });
    assert!(harness.sent("session/load").is_empty());
}

// Scenario: acp-v1 > Method gates > Agent with session fork
fn session_fork_with_the_capability() {
    let mut harness = Harness::session(json!({ "sessionCapabilities": { "fork": {} } }));
    harness.command(ModelCommand::ForkSession {
        local: LocalId(1),
        id: "s1".into(),
        cwd: CWD.into(),
        additional_directories: Vec::new(),
        cursor: None,
    });
    assert_eq!(
        harness.last("session/fork")["params"],
        json!({ "sessionId": "s1", "cwd": CWD, "mcpServers": [] })
    );
}

// Scenario: acp-v1 > Method gates > Agent with providers
fn providers_set_with_the_capability() {
    let mut harness = Harness::session(json!({ "providers": {} }));
    harness.command(ModelCommand::SetProvider {
        id: "main".into(),
        provider: Provider {
            api_type: "anthropic".into(),
            base_url: "https://llm.example".into(),
            headers: Default::default(),
        },
    });
    harness.command(ModelCommand::ListProviders);
    harness.command(ModelCommand::DisableProvider("alt".into()));
    assert_eq!(
        harness.last("providers/set")["params"],
        json!({ "providerId": "main", "apiType": "anthropic", "baseUrl": "https://llm.example" })
    );
    assert_eq!(harness.last("providers/list")["params"], json!({}));
    assert_eq!(
        harness.last("providers/disable")["params"],
        json!({ "providerId": "alt" })
    );
}

// Status view of the `initialize` result

// Scenario: diagnostics > Status values that are not known > Agent without agent information
// Only v1: the scenario names `agentInfo`. v2 has `info` (acp-v2 > Agent information of version 2).
fn the_status_has_not_reported_without_agent_information() {
    let harness = Harness::with_result(json!({ "protocolVersion": 1 }));
    let lines = harness.state.status_lines();
    for line in [
        "Agent: not reported",
        "Agent version: not reported",
        "Auth methods: none",
    ] {
        assert!(lines.iter().any(|l| l == line), "{line}: {lines:?}");
    }
}

// Scenario: diagnostics > Capability lines of the status view > Agent with the base of the protocol
// Only v1: the scenario names a version 1 result and `agentCapabilities`.
fn the_status_has_no_capability_without_agent_capabilities() {
    let harness = Harness::with_result(json!({ "protocolVersion": 1 }));
    let lines = harness.state.status_lines();
    let at = lines.iter().position(|l| l == "Capabilities").unwrap();
    // The messages end the view, after the capabilities.
    let end = lines.iter().position(|l| l == "Messages").unwrap();
    assert_eq!(end - at - 1, 15, "{lines:?}");
    assert!(
        lines[at + 1..end].iter().all(|l| l.ends_with(": no")),
        "{lines:?}"
    );
}

// Scenario: diagnostics > Capability lines of the status view > Agent that can load sessions
// Only v1: the scenario names a version 1 result and `loadSession`.
fn the_status_shows_session_load_from_the_initialize_result() {
    let harness = Harness::agent(json!({ "loadSession": true }));
    let lines = harness.state.status_lines();
    assert!(lines.iter().any(|l| l == "session/load: yes"), "{lines:?}");
    assert!(lines.iter().any(|l| l == "session/resume: no"), "{lines:?}");
}

// Tolerant capability values

// Scenario: acp-v1 > Tolerant capability values > Value of the wrong type
fn a_capability_of_the_wrong_type_is_absent() {
    let capabilities = json!({ "loadSession": "yes", "sessionCapabilities": { "list": true } });
    let agent = FakeAgent::start(
        &Script::new()
            .handshake(initialize_result_with(capabilities))
            .then(Step::ReadAll {
                save: Some(PathBuf::from("sent.jsonl")),
            }),
    );
    agent.wait_for("the connection", |e| {
        matches!(e, AgentEvent::Connected { .. })
    });
    agent.link.send(ModelCommand::OpenSession {
        id: "s1".into(),
        cwd: CWD.into(),
        additional_directories: Vec::new(),
    });
    agent.link.send(ModelCommand::ListSessions {
        cwd: None,
        cursor: None,
        archived: false,
    });
    // The next request shows that `lott` handled the commands before it.
    agent.link.send(ModelCommand::NewSession {
        local: LocalId(1),
        cwd: CWD.into(),
        additional_directories: Vec::new(),
    });
    let sent = agent.wait_for_lines("sent.jsonl", 1);
    let methods: Vec<Value> = sent
        .iter()
        .map(|line| serde_json::from_str::<Value>(line).unwrap()["method"].clone())
        .collect();
    assert_eq!(methods, ["session/new"]);
    agent.stop();
}

// Scenario: acp-v1 > Tolerant capability values > Empty object is present
fn an_empty_object_is_a_present_capability() {
    let mut harness = Harness::session(json!({ "sessionCapabilities": { "close": {} } }));
    harness.command(ModelCommand::CloseSession("s1".into()));
    assert_eq!(
        harness.last("session/close")["params"],
        json!({ "sessionId": "s1" })
    );
}

// Prompt content gates

// Scenario: acp-v1 > Prompt content gates > Agent without embedded context
fn no_resource_block_without_embedded_context() {
    let mut harness = Harness::session(json!({}));
    harness.command(ModelCommand::Prompt {
        session: "s1".into(),
        prompt: PromptId(1),
        content: vec![
            ContentBlock::Text("Read @a.rs".into()),
            ContentBlock::Resource {
                uri: "file:///work/app/a.rs".into(),
                mime_type: None,
                body: ResourceBody::Text("fn main() {}".into()),
            },
        ],
    });
    let prompt = harness.last("session/prompt")["params"]["prompt"].clone();
    assert_eq!(prompt, json!([text("Read @a.rs")]));
}

// Session setup parameters

// Scenario: acp-v1 > Session setup parameters > New session
fn new_session_params_have_cwd_and_mcp_servers() {
    let harness = Harness::session(json!({}));
    assert_eq!(
        harness.last("session/new")["params"],
        json!({ "cwd": "/work/app", "mcpServers": [] })
    );
}

fn new_session_with_lib(capabilities: Value) -> Harness {
    let mut harness = Harness::agent(capabilities);
    harness.command(ModelCommand::NewSession {
        local: LocalId(1),
        cwd: CWD.into(),
        additional_directories: vec!["/work/lib".into()],
    });
    harness
}

// Scenario: acp-v1 > Session setup parameters > Additional directory with the capability
fn additional_directories_go_with_the_capability() {
    let harness =
        new_session_with_lib(json!({ "sessionCapabilities": { "additionalDirectories": {} } }));
    assert_eq!(
        harness.last("session/new")["params"]["additionalDirectories"],
        json!(["/work/lib"])
    );
}

// Scenario: acp-v1 > Session setup parameters > Additional directory without the capability
fn additional_directories_stay_without_the_capability() {
    let harness = new_session_with_lib(json!({}));
    let params = &harness.last("session/new")["params"];
    assert!(params.get("additionalDirectories").is_none());
}

// Scenario: acp-v1 > Session setup parameters > Resume sends the server list
fn resume_sends_the_server_list() {
    let mut harness = Harness::agent(json!({ "sessionCapabilities": { "resume": {} } }));
    harness.command(ModelCommand::OpenSession {
        id: "s1".into(),
        cwd: CWD.into(),
        additional_directories: Vec::new(),
    });
    let params = &harness.last("session/resume")["params"];
    assert_eq!(params["sessionId"], "s1");
    assert_eq!(params["mcpServers"], json!([]));
}

// Session setup result

fn model_option() -> Value {
    json!({
        "id": "model", "name": "Model", "type": "select", "currentValue": "sonnet",
        "options": [{ "value": "sonnet", "name": "Sonnet" }, { "value": "opus", "name": "Opus" }],
    })
}

fn two_modes() -> Value {
    json!({
        "currentModeId": "default",
        "availableModes": [
            { "id": "default", "name": "Default", "description": "Ask first" },
            { "id": "plan", "name": "Plan" },
        ],
    })
}

fn option_ids(session: &Session) -> Vec<&str> {
    session
        .config_options
        .iter()
        .map(|o| o.id.as_str())
        .collect()
}

/// The current value and the value IDs of the option `id`.
fn select(session: &Session, id: &str) -> (String, Vec<String>) {
    let option = session
        .config_options
        .iter()
        .find(|o| o.id == id)
        .unwrap_or_else(|| panic!("the option {id} exists"));
    match &option.value {
        ConfigValue::Select { current, values } => (
            current.clone(),
            values.iter().map(|v| v.id.clone()).collect(),
        ),
        other => panic!("the option {id} is a select option: {other:?}"),
    }
}

// Scenario: acp-v1 > Session setup result > Result with config options and modes
fn config_options_win_over_modes() {
    let mut harness = Harness::agent(json!({}));
    harness.new_session(json!({
        "sessionId": "s1", "configOptions": [model_option()], "modes": two_modes(),
    }));
    assert_eq!(option_ids(harness.get("s1")), ["model"]);
}

// Scenario: acp-v1 > Session setup result > Result with no field
fn a_null_load_result_makes_a_live_session() {
    let mut harness = Harness::agent(json!({ "loadSession": true }));
    harness.command(ModelCommand::OpenSession {
        id: "s1".into(),
        cwd: CWD.into(),
        additional_directories: Vec::new(),
    });
    let id = harness.id_of("session/load");
    harness.respond(id, Value::Null);
    // The first `session/new` of the run is still unanswered.
    let live: Vec<_> = harness
        .state
        .sessions()
        .live()
        .filter(|s| !s.is_starting())
        .map(|s| s.id.0.clone())
        .collect();
    assert_eq!(live, ["s1"]);
    assert!(harness.get("s1").config_options.is_empty());
}

// Mode option from modes

fn session_with_modes() -> Harness {
    let mut harness = Harness::agent(json!({}));
    harness.new_session(json!({ "sessionId": "s1", "modes": two_modes() }));
    harness
}

// Scenario: acp-v1 > Mode option from modes > Result with modes only
fn modes_make_one_mode_option() {
    let harness = session_with_modes();
    let session = harness.get("s1");
    assert_eq!(option_ids(session), ["mode"]);
    let option = &session.config_options[0];
    assert_eq!(
        (option.name.as_str(), option.category.as_deref()),
        ("Mode", Some("mode"))
    );
    assert_eq!(
        select(session, "mode"),
        ("default".into(), vec!["default".into(), "plan".into()])
    );
    let ConfigValue::Select { values, .. } = &option.value else {
        unreachable!()
    };
    assert_eq!(values[0].name, "Default");
    assert_eq!(values[0].description.as_deref(), Some("Ask first"));
}

// Scenario: acp-v1 > Mode option from modes > Agent changes the mode
fn a_mode_update_sets_the_mode_option() {
    let mut harness = session_with_modes();
    harness.update(
        "s1",
        json!({ "sessionUpdate": "current_mode_update", "currentModeId": "plan" }),
    );
    assert_eq!(select(harness.get("s1"), "mode").0, "plan");
}

// Scenario: acp-v1 > Mode option from modes > Mode update with config options
fn a_mode_update_does_not_change_an_agent_option() {
    let mut harness = Harness::agent(json!({}));
    let mode = json!({
        "id": "mode", "name": "Mode", "type": "select", "currentValue": "default",
        "options": [{ "value": "default", "name": "Default" }, { "value": "plan", "name": "Plan" }],
    });
    harness
        .new_session(json!({ "sessionId": "s1", "configOptions": [mode], "modes": two_modes() }));
    harness.update(
        "s1",
        json!({ "sessionUpdate": "current_mode_update", "currentModeId": "plan" }),
    );
    assert_eq!(select(harness.get("s1"), "mode").0, "default");
}

// Config option list

// Scenario: acp-v1 > Config option list > Update replaces the list
fn a_config_option_update_replaces_the_list() {
    let mut harness = Harness::agent(json!({}));
    let effort =
        json!({ "id": "effort", "name": "Effort", "type": "boolean", "currentValue": true });
    harness.new_session(json!({ "sessionId": "s1", "configOptions": [model_option(), effort] }));
    assert_eq!(option_ids(harness.get("s1")), ["model", "effort"]);
    harness.update(
        "s1",
        json!({ "sessionUpdate": "config_option_update", "configOptions": [model_option()] }),
    );
    assert_eq!(option_ids(harness.get("s1")), ["model"]);
}

// Scenario: acp-v1 > Config option list > Grouped values
fn grouped_values_keep_their_order_and_group() {
    let mut harness = Harness::session(json!({}));
    let mode = json!({
        "id": "mode", "name": "Mode", "type": "select", "currentValue": "read-only",
        "options": [{
            "group": "sandbox", "name": "Sandbox",
            "options": [
                { "value": "read-only", "name": "Read only" },
                { "value": "workspace-write", "name": "Workspace write" },
            ],
        }],
    });
    harness.update(
        "s1",
        json!({ "sessionUpdate": "config_option_update", "configOptions": [mode] }),
    );
    let session = harness.get("s1");
    assert_eq!(select(session, "mode").1, ["read-only", "workspace-write"]);
    let ConfigValue::Select { values, .. } = &session.config_options[0].value else {
        unreachable!()
    };
    for value in values {
        assert_eq!(value.group.as_ref().map(|g| g.id.as_str()), Some("sandbox"));
    }
}

// Set a config option

fn session_with_options() -> Harness {
    let mut harness = Harness::agent(json!({}));
    let fast = json!({ "id": "fast", "name": "Fast", "type": "boolean", "currentValue": false });
    harness.new_session(json!({ "sessionId": "s1", "configOptions": [model_option(), fast] }));
    harness
}

// Scenario: acp-v1 > Set a config option > Select value
fn a_select_value_sends_set_config_option() {
    let mut harness = session_with_options();
    harness.command(ModelCommand::SetOption {
        session: "s1".into(),
        option: "model".into(),
        value: OptionValue::Select("opus".into()),
    });
    assert_eq!(
        harness.last("session/set_config_option")["params"],
        json!({ "sessionId": "s1", "configId": "model", "value": "opus" })
    );
}

// Scenario: acp-v1 > Set a config option > Boolean value
fn a_boolean_value_sends_its_type() {
    let mut harness = session_with_options();
    harness.command(ModelCommand::SetOption {
        session: "s1".into(),
        option: "fast".into(),
        value: OptionValue::Boolean(true),
    });
    assert_eq!(
        harness.last("session/set_config_option")["params"],
        json!({ "sessionId": "s1", "configId": "fast", "type": "boolean", "value": true })
    );
}

// Scenario: acp-v1 > Set a config option > Mode from modes
fn the_mode_option_sends_set_mode() {
    let mut harness = session_with_modes();
    harness.command(ModelCommand::SetOption {
        session: "s1".into(),
        option: "mode".into(),
        value: OptionValue::Select("plan".into()),
    });
    assert_eq!(
        harness.last("session/set_mode")["params"],
        json!({ "sessionId": "s1", "modeId": "plan" })
    );
    assert!(harness.sent("session/set_config_option").is_empty());
    let id = harness.id_of("session/set_mode");
    harness.respond(id, json!({}));
    assert_eq!(select(harness.get("s1"), "mode").0, "plan");
}

// Permission request from the agent

// Scenario: acp-v1 > Permission request from the agent > Request with two options
fn a_permission_request_keeps_its_options_and_its_tool_call() {
    let mut harness = Harness::session(json!({}));
    ask_permission(&mut harness, 5, "s1");
    let session = harness.get("s1");
    assert_eq!(session.requests.len(), 1);
    assert_eq!(option_names(&session.requests[0]), ["Yes", "No"]);
    assert_eq!(
        harness.tool("s1", "call_1").title.as_deref(),
        Some("Edit main.rs")
    );
}

// Scenario: acp-v1 > Permission request from the agent > Request for a tool call that the session does not have
fn a_permission_request_makes_a_missing_tool_call() {
    let mut harness = Harness::session(json!({}));
    let call = json!({ "toolCallId": "call_9", "title": "Run ls" });
    harness.line(&permission_request(5, "s1", call, options()));
    let call = harness.tool("s1", "call_9");
    assert_eq!(call.label(), "Run ls");
    assert_eq!(call.status, ToolStatus::Pending);
}

// Permission answer

// Scenario: acp-v1 > Permission answer > User selects an option
fn a_selected_option_gets_its_response() {
    let mut harness = Harness::session(json!({}));
    let options = json!([{ "optionId": "allow-once", "name": "Allow", "kind": "allow_once" }]);
    let call = json!({ "toolCallId": "call_1" });
    harness.line(&permission_request(5, "s1", call, options));
    harness.command(ModelCommand::AnswerPermission {
        request: request_id(5),
        option: Some("allow-once".into()),
    });
    assert_eq!(
        *harness.response(5),
        json!({"jsonrpc":"2.0","id":5,"result":{"outcome":{"outcome":"selected","optionId":"allow-once"}}})
    );
}

// Scenario: acp-v1 > Permission answer > Cancelled request
fn an_interrupt_cancels_a_permission_request_once() {
    let mut harness = Harness::session(json!({}));
    harness.prompt(1);
    ask_permission(&mut harness, 5, "s1");
    harness.command(ModelCommand::Interrupt("s1".into()));
    harness.command(ModelCommand::AnswerPermission {
        request: request_id(5),
        option: Some("yes".into()),
    });
    harness.command(ModelCommand::AnswerPermission {
        request: request_id(5),
        option: None,
    });
    assert_eq!(
        *harness.response(5),
        json!({"jsonrpc":"2.0","id":5,"result":{"outcome":{"outcome":"cancelled"}}})
    );
}

// Question from the agent

// Scenario: acp-v1 > Question from the agent > Form question keeps the field order
fn form_fields_keep_the_order_of_the_json_text() {
    let mut harness = Harness::session(json!({}));
    let line = r#"{"jsonrpc":"2.0","id":8,"method":"elicitation/create","params":{"sessionId":"s1","mode":"form","message":"Set","requestedSchema":{"type":"object","properties":{"zeta":{"type":"string"},"alpha":{"type":"number"}}}}}"#;
    harness.line(line);
    let names: Vec<_> = form(&harness)
        .fields
        .iter()
        .map(|f| f.name.clone())
        .collect();
    assert_eq!(names, ["zeta", "alpha"]);
}

/// The schema of the one form question of `s1`.
fn form(harness: &Harness) -> FormSchema {
    let session = harness.get("s1");
    assert_eq!(session.requests.len(), 1);
    let RequestKind::Question(question) = &session.requests[0].kind else {
        panic!("the request is a question");
    };
    let QuestionMode::Form(schema) = &question.mode else {
        panic!("the question is a form");
    };
    schema.clone()
}

fn choice(value: &str, title: Option<&str>) -> Choice {
    Choice {
        value: value.into(),
        title: title.map(Into::into),
    }
}

// Scenario: acp-v1 > Question from the agent > Form question keeps the field order
fn a_form_question_keeps_the_requested_schema() {
    let mut harness = Harness::session(json!({}));
    let schema = json!({
        "type": "object",
        "title": "Database",
        "description": "Used for the tests",
        "required": ["name"],
        "properties": {
            "name": {
                "type": "string", "title": "Name", "description": "Lower case",
                "minLength": 3, "maxLength": 20, "pattern": "^[a-z]+$", "default": "main",
            },
            "mail": { "type": "string", "format": "email" },
            "size": { "type": "string", "enum": ["s", "m"], "default": "m" },
            "region": { "type": "string", "oneOf": [{ "const": "eu", "title": "Europe" }] },
            "port": { "type": "integer", "minimum": 1, "maximum": 65535, "default": 5432 },
            "ratio": { "type": "number", "minimum": 0.5 },
            "seed": { "type": "boolean", "default": true },
            "tags": {
                "type": "array", "minItems": 1, "maxItems": 2, "default": ["a"],
                "items": { "type": "string", "enum": ["a", "b"] },
            },
            "zones": {
                "type": "array",
                "items": { "anyOf": [{ "const": "eu", "title": "Europe" }] },
            },
            "counts": { "type": "array", "items": { "type": "number" } },
            "extra": { "type": "object" },
        },
    });
    let params =
        json!({ "sessionId": "s1", "mode": "form", "message": "Set", "requestedSchema": schema });
    harness.line(&request(8, "elicitation/create", params));
    let schema = form(&harness);
    assert_eq!(schema.title.as_deref(), Some("Database"));
    assert_eq!(schema.description.as_deref(), Some("Used for the tests"));
    let text = |choices, min_length, max_length, format: Option<&str>, pattern: Option<&str>| {
        FieldKind::Text {
            choices,
            min_length,
            max_length,
            format: format.map(Into::into),
            pattern: pattern.map(Into::into),
        }
    };
    let fields: Vec<_> = schema
        .fields
        .iter()
        .map(|f| (f.name.as_str(), f.kind.clone(), f.default.clone()))
        .collect();
    let unsupported = |name: &str| FieldKind::Unsupported {
        type_name: name.into(),
    };
    assert_eq!(
        fields,
        [
            (
                "name",
                text(None, Some(3), Some(20), None, Some("^[a-z]+$")),
                Some(FormValue::Text("main".into()))
            ),
            ("mail", text(None, None, None, Some("email"), None), None),
            (
                "size",
                text(
                    Some(vec![choice("s", None), choice("m", None)]),
                    None,
                    None,
                    None,
                    None
                ),
                Some(FormValue::Text("m".into()))
            ),
            (
                "region",
                text(
                    Some(vec![choice("eu", Some("Europe"))]),
                    None,
                    None,
                    None,
                    None
                ),
                None
            ),
            (
                "port",
                FieldKind::Number {
                    integer: true,
                    minimum: Some(1.0),
                    maximum: Some(65535.0)
                },
                Some(FormValue::Number(5432.0))
            ),
            (
                "ratio",
                FieldKind::Number {
                    integer: false,
                    minimum: Some(0.5),
                    maximum: None
                },
                None
            ),
            ("seed", FieldKind::Boolean, Some(FormValue::Boolean(true))),
            (
                "tags",
                FieldKind::MultiChoice {
                    choices: vec![choice("a", None), choice("b", None)],
                    min_items: Some(1),
                    max_items: Some(2)
                },
                Some(FormValue::List(vec!["a".into()]))
            ),
            (
                "zones",
                FieldKind::MultiChoice {
                    choices: vec![choice("eu", Some("Europe"))],
                    min_items: None,
                    max_items: None
                },
                None
            ),
            ("counts", unsupported("array"), None),
            ("extra", unsupported("object"), None),
        ]
    );
    let name = &schema.fields[0];
    assert_eq!(
        (
            name.title.as_deref(),
            name.description.as_deref(),
            name.required
        ),
        (Some("Name"), Some("Lower case"), true)
    );
    assert!(!schema.fields[1].required);
}

// Scenario: acp-v1 > Question from the agent > Question of the connection
fn a_question_without_a_session_belongs_to_the_connection() {
    let mut harness = Harness::session(json!({}));
    let params = json!({
        "mode": "url", "message": "Log in", "requestId": 3,
        "elicitationId": "e1", "url": "https://example.com/login",
    });
    harness.line(&request(6, "elicitation/create", params));
    assert_eq!(harness.state.requests().len(), 1);
    assert!(harness.get("s1").requests.is_empty());
}

// Question answer

// Scenario: acp-v1 > Question answer > Form answer
fn a_form_answer_sends_the_content() {
    let mut harness = Harness::session(json!({}));
    form_question(&mut harness, 8, "s1");
    harness.command(ModelCommand::AnswerQuestion {
        request: request_id(8),
        answer: QuestionAnswer::Form(vec![
            ("name".into(), FormValue::Text("Ada".into())),
            ("port".into(), FormValue::Number(5432.0)),
            ("ratio".into(), FormValue::Number(0.5)),
            ("seed".into(), FormValue::Boolean(true)),
            ("tags".into(), FormValue::List(vec!["a".into(), "b".into()])),
        ]),
    });
    assert_eq!(
        harness.response(8)["result"],
        json!({ "action": "accept", "content": {
            "name": "Ada", "port": 5432, "ratio": 0.5, "seed": true, "tags": ["a", "b"],
        } })
    );
}

// Scenario: acp-v1 > Question answer > Completion for an unknown ID
fn a_completion_for_an_unknown_id_changes_nothing() {
    let mut harness = Harness::session(json!({}));
    let (lines, events) = (harness.lines.len(), harness.events.len());
    harness.line(&notification(
        "elicitation/complete",
        json!({ "elicitationId": "none" }),
    ));
    assert_eq!(harness.lines.len(), lines);
    assert_eq!(harness.events.len(), events);
}

// Methods that lott does not serve

// Scenario: acp-v1 > Methods that lott does not serve > File read request
fn a_file_read_request_gets_method_not_found() {
    let mut harness = Harness::session(json!({}));
    let params = json!({ "sessionId": "s1", "path": "/etc/hostname" });
    harness.line(&request(7, "fs/read_text_file", params));
    assert_eq!(harness.response(7)["error"]["code"], -32601);
}

// Scenario: acp-v1 > Methods that lott does not serve > Extension request
fn an_extension_request_gets_method_not_found_and_the_turn_continues() {
    let mut harness = Harness::session(json!({}));
    harness.prompt(1);
    harness.line(&request(
        12,
        "_cursor/ask_question",
        json!({ "sessionId": "s1" }),
    ));
    assert_eq!(harness.response(12)["error"]["code"], -32601);
    assert_eq!(harness.get("s1").activity(), Activity::Running);
    assert!(harness.sent("session/cancel").is_empty());
}

// Malformed request from the agent

// Scenario: acp-v1 > Malformed request from the agent > Malformed request table
fn malformed_requests_get_invalid_params() {
    // The row "Version 2: `title` is missing" belongs to the adapter `v2`.
    let call = json!({ "toolCallId": "call_1" });
    let cases = [
        (
            "session/request_permission",
            json!({ "toolCall": call, "options": [] }),
        ),
        (
            "session/request_permission",
            json!({ "sessionId": 5, "toolCall": call, "options": [] }),
        ),
        (
            "session/request_permission",
            json!({ "sessionId": "s1", "options": [] }),
        ),
        (
            "session/request_permission",
            json!({ "sessionId": "s1", "toolCall": {}, "options": [] }),
        ),
        (
            "session/request_permission",
            json!({ "sessionId": "s1", "toolCall": call }),
        ),
        (
            "session/request_permission",
            json!({ "sessionId": "s1", "toolCall": call, "options": {} }),
        ),
        (
            "elicitation/create",
            json!({ "sessionId": "s1", "message": "Hi", "requestedSchema": {} }),
        ),
        (
            "elicitation/create",
            json!({ "sessionId": "s1", "mode": "form", "requestedSchema": {} }),
        ),
        (
            "elicitation/create",
            json!({ "sessionId": "s1", "mode": "voice", "message": "Hi" }),
        ),
        (
            "elicitation/create",
            json!({ "sessionId": "s1", "mode": "form", "message": "Hi" }),
        ),
        (
            "elicitation/create",
            json!({ "sessionId": "s1", "mode": "url", "message": "Hi", "url": "https://a" }),
        ),
        (
            "elicitation/create",
            json!({ "sessionId": "s1", "mode": "url", "message": "Hi", "elicitationId": "e" }),
        ),
        (
            "elicitation/create",
            json!({ "mode": "form", "message": "Hi", "requestedSchema": {} }),
        ),
    ];
    for (id, (method, params)) in (100u64..).zip(cases) {
        let mut harness = Harness::session(json!({}));
        harness.line(&request(id, method, params.clone()));
        assert_eq!(
            harness.response(id)["error"]["code"],
            -32602,
            "{method} {params}"
        );
        assert!(harness.get("s1").requests.is_empty());
        assert!(harness.state.requests().is_empty());
    }
}

// Scenario: acp-v1 > Malformed request from the agent > Question with an unknown mode
fn a_question_with_an_unknown_mode_gets_invalid_params() {
    let mut harness = Harness::session(json!({}));
    let params = json!({ "sessionId": "s1", "mode": "voice", "message": "Speak" });
    harness.line(&request(9, "elicitation/create", params));
    assert_eq!(harness.response(9)["error"]["code"], -32602);
    assert!(harness.get("s1").requests.is_empty());
}

// Request for an unknown session

// Scenario: acp-v1 > Request for an unknown session > Permission request for an unknown session
fn a_request_for_an_unknown_session_gets_not_found() {
    let mut harness = Harness::session(json!({}));
    ask_permission(&mut harness, 6, "ghost");
    let error = &harness.response(6)["error"];
    assert_eq!(error["code"], -32002);
    assert_eq!(error["data"], json!({ "sessionId": "ghost" }));
    assert!(harness.get("s1").requests.is_empty());
}

// Request that the agent withdraws

// Scenario: acp-v1 > Request that the agent withdraws > Agent withdraws a permission request
fn the_agent_withdraws_a_permission_request() {
    let mut harness = Harness::session(json!({}));
    ask_permission(&mut harness, 5, "s1");
    harness.line(&notification("$/cancel_request", json!({ "requestId": 5 })));
    assert!(harness.get("s1").requests.is_empty());
    assert_eq!(
        harness.response(5)["result"],
        json!({ "outcome": { "outcome": "cancelled" } })
    );
}

// Scenario: acp-v1 > Request that the agent withdraws > Late withdrawal
fn a_late_withdrawal_sends_nothing() {
    let mut harness = Harness::session(json!({}));
    ask_permission(&mut harness, 5, "s1");
    harness.command(ModelCommand::AnswerPermission {
        request: request_id(5),
        option: Some("yes".into()),
    });
    let lines = harness.lines.len();
    let withdrawal = notification("$/cancel_request", json!({ "requestId": 5 }));
    harness.line(&withdrawal);
    assert_eq!(harness.lines.len(), lines);
    assert_eq!(harness.ignored, [withdrawal]);
}

// Scenario: elicitation > Unknown mode > Mode that lott does not know
fn an_unknown_mode_writes_a_warning_note(version: Version) {
    let mut harness = Harness::session_in(version, json!({}));
    let params = json!({ "sessionId": "s1", "mode": "voice", "message": "Speak" });
    harness.line(&request(9, "elicitation/create", params));
    assert_eq!(harness.response(9)["error"]["code"], -32602);
    assert!(harness.get("s1").requests.is_empty());
    let notes: Vec<&Note> = harness
        .get("s1")
        .timeline
        .items()
        .iter()
        .filter_map(|item| match item {
            Item::Note(note) => Some(note),
            _ => None,
        })
        .collect();
    assert_eq!(notes.len(), 1);
    assert_eq!(notes[0].kind, NoteKind::Warning);
    assert_eq!(
        notes[0].text,
        "The agent asked a question in the unknown mode voice"
    );
}

// Scenario: elicitation > Question that ends without the user > Interrupt with a question that waits
// Only v1: the scenario names v1. acp-v2 > Waiting requests after an interrupt of version 2 gives the v2 rule.
fn an_interrupt_cancels_a_waiting_question() {
    let mut harness = Harness::session(json!({}));
    harness.prompt(1);
    ask_permission(&mut harness, 5, "s1");
    form_question(&mut harness, 6, "s1");
    harness.command(ModelCommand::Interrupt("s1".into()));
    assert_eq!(harness.response(6)["result"], json!({ "action": "cancel" }));
    assert!(harness.get("s1").requests.is_empty());
}

// Scenario: elicitation > No answer without the user > Cancel after the answer
fn a_cancel_after_the_answer_of_a_question_sends_nothing(version: Version) {
    let mut harness = Harness::session_in(version, json!({}));
    form_question(&mut harness, 9, "s1");
    harness.command(ModelCommand::AnswerQuestion {
        request: request_id(9),
        answer: QuestionAnswer::Form(vec![("name".into(), FormValue::Text("Ada".into()))]),
    });
    let (lines, events) = (harness.lines.len(), harness.events.len());
    harness.line(&notification("$/cancel_request", json!({ "requestId": 9 })));
    assert_eq!(harness.lines.len(), lines);
    assert_eq!(harness.events.len(), events);
    assert_eq!(harness.responses(9).len(), 1);
}

// Scenario: elicitation > Browser step > Browser step ends
fn the_completion_of_an_accepted_url_question_reaches_the_session() {
    let mut harness = Harness::session(json!({}));
    let params = json!({
        "sessionId": "s1", "mode": "url", "message": "Log in",
        "elicitationId": "e1", "url": "https://example.com/login",
    });
    harness.line(&request(6, "elicitation/create", params));
    harness.command(ModelCommand::AnswerQuestion {
        request: request_id(6),
        answer: QuestionAnswer::AcceptUrl,
    });
    assert_eq!(harness.response(6)["result"], json!({ "action": "accept" }));
    let mark = harness.events.len();
    harness.line(&notification(
        "elicitation/complete",
        json!({ "elicitationId": "e1" }),
    ));
    assert!(matches!(
        harness.updates_since(mark)[..],
        [SessionUpdate::QuestionComplete(_)]
    ));
    // A second completion changes nothing.
    let events = harness.events.len();
    harness.line(&notification(
        "elicitation/complete",
        json!({ "elicitationId": "e1" }),
    ));
    assert_eq!(harness.events.len(), events);
}

fn a_choice_list_with_no_entry_takes_the_keys_without_a_crash() {
    let mut harness = Harness::session(json!({}));
    let params = json!({
        "sessionId": "s1", "mode": "form", "message": "Pick",
        "requestedSchema": { "type": "object", "properties": {
            "pick": { "type": "string", "enum": [] },
            "many": { "type": "array", "items": { "type": "string", "enum": [] } },
        } },
    });
    harness.line(&request(9, "elicitation/create", params));
    assert!(harness.state.permission_layout().is_some());
    for key in ["space", "down", "space", "up", "space", "tab"] {
        harness
            .state
            .update(Event::Key(lott_core::Key::parse(key).unwrap()));
    }
    assert!(harness.state.permission_layout().is_some());
}

// Unknown notifications

// Scenario: acp-v1 > Unknown notifications > Extension notification
fn an_extension_notification_sends_nothing() {
    let mut harness = Harness::session(json!({}));
    let lines = harness.lines.len();
    let extension = notification("_kiro.dev/compaction/status", json!({ "sessionId": "s1" }));
    harness.line(&extension);
    assert_eq!(harness.lines.len(), lines);
    assert_eq!(harness.ignored, [extension]);
}

// Session updates

// Scenario: acp-v1 > Session updates > Session update table
fn each_session_update_has_its_model_effect() {
    let mut h = Harness::session(json!({}));
    h.update("s1", chunk("user_message_chunk", "Hello"));
    h.update("s1", chunk("agent_message_chunk", "Hi"));
    h.update("s1", chunk("agent_thought_chunk", "Hm"));
    let session = h.get("s1");
    assert_eq!(messages(session, MessageKind::User), ["Hello"]);
    assert_eq!(messages(session, MessageKind::Agent), ["Hi"]);
    assert_eq!(messages(session, MessageKind::Thought), ["Hm"]);

    h.update(
        "s1",
        json!({ "sessionUpdate": "tool_call", "toolCallId": "t1", "title": "Read" }),
    );
    h.update(
        "s1",
        json!({ "sessionUpdate": "tool_call_update", "toolCallId": "t1", "status": "completed" }),
    );
    assert_eq!(h.tool("s1", "t1").status, ToolStatus::Completed);

    let entry = json!({ "content": "Step", "priority": "high", "status": "pending" });
    h.update("s1", json!({ "sessionUpdate": "plan", "entries": [entry] }));
    assert!(matches!(h.get("s1").plan(&"default".into()), Some(Plan::Items(e)) if e.len() == 1));
    let plan = json!({ "planId": "p1", "type": "markdown", "content": "# A" });
    h.update(
        "s1",
        json!({ "sessionUpdate": "plan_update", "plan": plan }),
    );
    assert!(h.get("s1").plan(&"p1".into()).is_some());
    h.update(
        "s1",
        json!({ "sessionUpdate": "plan_removed", "planId": "p1" }),
    );
    assert!(h.get("s1").plan(&"p1".into()).is_none());

    let web = json!({ "name": "web", "description": "Search" });
    h.update(
        "s1",
        json!({ "sessionUpdate": "available_commands_update", "availableCommands": [web] }),
    );
    assert_eq!(h.get("s1").commands.len(), 1);
    h.update(
        "s1",
        json!({ "sessionUpdate": "config_option_update", "configOptions": [model_option()] }),
    );
    assert_eq!(option_ids(h.get("s1")), ["model"]);
    h.update("s1", json!({ "sessionUpdate": "session_info_update", "title": "Port race", "updatedAt": "2026-05-01T12:00:00Z" }));
    assert_eq!(h.get("s1").title.as_deref(), Some("Port race"));
    let updated = std::time::UNIX_EPOCH + Duration::from_secs(1_777_636_800);
    assert_eq!(h.get("s1").last_activity, Some(updated));
    h.update(
        "s1",
        json!({ "sessionUpdate": "usage_update", "used": 10, "size": 100 }),
    );
    assert_eq!(
        h.get("s1").context,
        Some(ContextUse {
            used: 10,
            size: 100
        })
    );
    h.update(
        "s1",
        json!({ "sessionUpdate": "notice", "severity": "info", "title": "Note" }),
    );
    h.update("s1", json!({ "sessionUpdate": "compaction_update", "compactionId": "c1", "status": "in_progress" }));
    h.update("s1", json!({ "sessionUpdate": "compaction_summary_chunk", "compactionId": "c1", "content": text("S") }));
    h.update(
        "s1",
        json!({ "sessionUpdate": "subagent_update", "sessionId": "k1", "title": "Tests" }),
    );
    h.update(
        "s1",
        json!({ "sessionUpdate": "session_message", "messageId": "m1", "content": [text("Go")] }),
    );
    h.update("s1", json!({ "sessionUpdate": "session_message_chunk", "messageId": "m1", "content": text("!") }));
    h.update("s1", json!({ "sessionUpdate": "prompt_suggestions_update", "suggestions": [{ "prompt": [text("Run")] }] }));
    let anchor = json!({ "type": "agent_message", "messageId": "m1", "position": "after" });
    h.update(
        "s1",
        json!({ "sessionUpdate": "cursor_update", "cursorId": "c1", "anchor": anchor, "capabilities": { "fork": {} } }),
    );
    assert!(
        h.get("s1")
            .cursors
            .iter()
            .any(|c| c.id.0 == "c1" && c.forkable)
    );
    h.update("s1", json!({ "sessionUpdate": "mystery_update" }));
    let session = h.get("s1");
    let kinds: Vec<&str> = session
        .timeline
        .items()
        .iter()
        .map(|item| match item {
            Item::Message(_) => "message",
            Item::ToolCall(_) => "tool call",
            Item::Notice(_) => "notice",
            Item::Compaction(c) if c.summary.len() == 1 => "compaction",
            Item::Subagent(_) => "subagent",
            Item::SessionMessage(m) if blocks_text(&m.content) == "Go!" => "session message",
            _ => "other",
        })
        .collect();
    assert_eq!(
        kinds,
        [
            "message",
            "message",
            "message",
            "tool call",
            "notice",
            "compaction",
            "subagent",
            "session message"
        ]
    );
    assert_eq!(session.suggestions.len(), 1);
    assert!(h.state.sessions().get(&"k1".into()).is_some());
    assert_eq!(h.ignored.len(), 1);
}

// Scenario: acp-v1 > Session updates > Update after the turn
fn an_update_applies_after_the_turn() {
    let mut harness = Harness::session(json!({}));
    let web = json!({ "name": "web", "description": "Search" });
    harness.update(
        "s1",
        json!({ "sessionUpdate": "available_commands_update", "availableCommands": [web] }),
    );
    let names: Vec<_> = harness
        .get("s1")
        .commands
        .iter()
        .map(|c| c.name.as_str())
        .collect();
    assert_eq!(names, ["web"]);
}

// Scenario: acp-v1 > Session updates > Cursor update
fn a_cursor_update_makes_the_cursor() {
    let mut harness = Harness::session(json!({}));
    let anchor = json!({ "type": "tool_call", "toolCallId": "call_1", "position": "before" });
    harness.update(
        "s1",
        json!({ "sessionUpdate": "cursor_update", "cursorId": "c1", "anchor": anchor }),
    );
    harness.update(
        "s1",
        json!({ "sessionUpdate": "cursor_update", "cursorId": "c1", "capabilities": { "fork": {} } }),
    );
    let cursors = &harness.get("s1").cursors;
    assert_eq!(cursors.len(), 1);
    assert_eq!(cursors[0].id.0, "c1");
    assert!(cursors[0].forkable);
    assert_eq!(
        cursors[0].anchor,
        CursorAnchor {
            entity: AnchorEntity::ToolCall("call_1".into()),
            position: AnchorPosition::Before,
        }
    );
    assert!(harness.ignored.is_empty());
}

// Message chunks

// Scenario: acp-v1 > Message chunks > Chunk with a message ID
fn a_chunk_keeps_its_message_id() {
    let mut harness = Harness::session(json!({}));
    let mark = harness.events.len();
    harness.update(
        "s1",
        json!({ "sessionUpdate": "agent_message_chunk", "messageId": "m1", "content": text("Hello") }),
    );
    assert_eq!(
        harness.updates_since(mark),
        [&SessionUpdate::MessageChunk {
            kind: MessageKind::Agent,
            id: Some("m1".into()),
            block: ContentBlock::Text("Hello".into()),
        }]
    );
}

// Scenario: acp-v1 > Message chunks > Chunk without a message ID
fn a_null_message_id_is_absent() {
    let mut harness = Harness::session(json!({}));
    let mark = harness.events.len();
    harness.update(
        "s1",
        json!({ "sessionUpdate": "agent_thought_chunk", "messageId": null, "content": text("Hm") }),
    );
    assert_eq!(
        harness.updates_since(mark),
        [&SessionUpdate::MessageChunk {
            kind: MessageKind::Thought,
            id: None,
            block: ContentBlock::Text("Hm".into()),
        }]
    );
}

// Tool call creation

// Scenario: acp-v1 > Tool call creation > Tool call with only an ID and a title
fn a_tool_call_with_an_id_and_a_title_has_the_defaults() {
    let mut harness = Harness::session(json!({}));
    harness.update(
        "s1",
        json!({ "sessionUpdate": "tool_call", "toolCallId": "call_1", "title": "Terminal" }),
    );
    let call = harness.tool("s1", "call_1");
    assert_eq!(call.label(), "Terminal");
    assert_eq!(call.kind, ToolKind::Other);
    assert_eq!(call.status, ToolStatus::Pending);
    assert!(call.content.is_empty() && call.locations.is_empty());
}

// Scenario: acp-v1 > Tool call creation > Second tool call message for the same ID
fn a_second_tool_call_message_changes_the_given_fields() {
    let mut harness = Harness::session(json!({}));
    harness.update(
        "s1",
        json!({ "sessionUpdate": "tool_call", "toolCallId": "call_1", "title": "Terminal", "status": "in_progress" }),
    );
    harness.update(
        "s1",
        json!({ "sessionUpdate": "tool_call", "toolCallId": "call_1", "title": "ls -la" }),
    );
    let calls = harness
        .get("s1")
        .timeline
        .items()
        .iter()
        .filter(|item| matches!(item, Item::ToolCall(_)))
        .count();
    assert_eq!(calls, 1);
    let call = harness.tool("s1", "call_1");
    assert_eq!(call.label(), "ls -la");
    assert_eq!(call.status, ToolStatus::InProgress);
}

// Tool call update for an unknown ID

// Scenario: acp-v1 > Tool call update for an unknown ID > Update before the tool call
fn an_update_before_the_tool_call_makes_it() {
    let mut harness = Harness::session(json!({}));
    harness.update(
        "s1",
        json!({ "sessionUpdate": "tool_call_update", "toolCallId": "call_7", "status": "completed" }),
    );
    let call = harness.tool("s1", "call_7");
    assert_eq!(call.label(), "Tool call");
    assert_eq!(call.kind, ToolKind::Other);
    assert_eq!(call.status, ToolStatus::Completed);
}

// Scenario: acp-v1 > Tool call update for an unknown ID > Update with a name and no title
fn an_update_with_a_name_takes_the_name_as_title() {
    let mut harness = Harness::session(json!({}));
    harness.update(
        "s1",
        json!({ "sessionUpdate": "tool_call_update", "toolCallId": "call_8", "name": "read_file" }),
    );
    let call = harness.tool("s1", "call_8");
    assert_eq!(call.label(), "read_file");
    assert_eq!(call.status, ToolStatus::Pending);
}

// Tool call field merge

fn with_tool_call(fields: Value) -> Harness {
    let mut harness = Harness::session(json!({}));
    let mut update = json!({ "sessionUpdate": "tool_call", "toolCallId": "call_1" });
    for (key, value) in fields.as_object().unwrap() {
        update[key] = value.clone();
    }
    harness.update("s1", update);
    harness
}

fn tool_update(harness: &mut Harness, fields: Value) {
    let mut update = json!({ "sessionUpdate": "tool_call_update", "toolCallId": "call_1" });
    for (key, value) in fields.as_object().unwrap() {
        update[key] = value.clone();
    }
    harness.update("s1", update);
}

// Scenario: acp-v1 > Tool call field merge > Null keeps the value
fn null_keeps_a_tool_call_field() {
    let mut harness = with_tool_call(json!({ "title": "Edit" }));
    tool_update(
        &mut harness,
        json!({ "title": null, "status": "in_progress" }),
    );
    let call = harness.tool("s1", "call_1");
    assert_eq!(call.title.as_deref(), Some("Edit"));
    assert_eq!(call.status, ToolStatus::InProgress);
}

// Scenario: acp-v1 > Tool call field merge > Content list replaces the list
fn a_content_list_replaces_the_list() {
    let item = |words| json!({ "type": "content", "content": text(words) });
    let mut harness = with_tool_call(json!({ "content": [item("a"), item("b")] }));
    assert_eq!(harness.tool("s1", "call_1").content.len(), 2);
    tool_update(&mut harness, json!({ "content": [item("c")] }));
    assert_eq!(
        harness.tool("s1", "call_1").content,
        [ToolContent::Content(ContentBlock::Text("c".into()))]
    );
}

// Scenario: acp-v1 > Tool call field merge > Empty list empties the list
fn an_empty_location_list_empties_the_list() {
    let locations = json!([{ "path": "/work/a.rs" }, { "path": "/work/b.rs", "line": 3 }]);
    let mut harness = with_tool_call(json!({ "locations": locations }));
    assert_eq!(harness.tool("s1", "call_1").locations.len(), 2);
    tool_update(&mut harness, json!({ "locations": [] }));
    assert!(harness.tool("s1", "call_1").locations.is_empty());
}

// Tool call content items

// Scenario: acp-v1 > Tool call content items > Tool content table
fn each_tool_content_type_has_its_model_item() {
    let content = json!([
        { "type": "content", "content": text("out") },
        { "type": "diff", "path": "/work/a.txt", "oldText": "a", "newText": "b" },
        { "type": "terminal", "terminalId": "t1" },
        { "type": "session", "sessionId": "c1" },
        { "type": "chart", "data": [] },
    ]);
    let harness = with_tool_call(json!({ "content": content }));
    let call = harness.tool("s1", "call_1");
    assert_eq!(
        call.content,
        [
            ToolContent::Content(ContentBlock::Text("out".into())),
            ToolContent::Diff(lott_core::model::Diff {
                path: "/work/a.txt".into(),
                old_text: Some("a".into()),
                new_text: "b".into(),
            }),
            ToolContent::Terminal("t1".into()),
            ToolContent::Session("c1".into()),
            ToolContent::Unsupported {
                type_name: "chart".into()
            },
        ]
    );
}

// Scenario: acp-v1 > Tool call content items > Diff for a new file
fn a_diff_without_old_text_adds_a_file() {
    let diff = json!({"type":"diff","path":"/work/a.txt","oldText":null,"newText":"hi\n"});
    let harness = with_tool_call(json!({ "content": [diff] }));
    let ToolContent::Diff(diff) = &harness.tool("s1", "call_1").content[0] else {
        panic!("the item is a diff");
    };
    assert_eq!(diff.path, Path::new("/work/a.txt"));
    // No old text: the change adds the file.
    assert_eq!(diff.old_text, None);
}

// Tool call locations

// Scenario: acp-v1 > Tool call locations > Location with line zero
fn a_location_with_line_zero_has_no_line() {
    let harness = with_tool_call(json!({ "locations": [{ "path": "/work/a.rs", "line": 0 }] }));
    let locations = &harness.tool("s1", "call_1").locations;
    assert_eq!(locations.len(), 1);
    assert_eq!(locations[0].path, Path::new("/work/a.rs"));
    assert_eq!(locations[0].line, None);
}

// Plans

fn entry(content: &str) -> Value {
    json!({ "content": content, "priority": "medium", "status": "pending" })
}

fn entries(plan: Option<&Plan>) -> Vec<String> {
    match plan {
        Some(Plan::Items(entries)) => entries.iter().map(|e| e.content.clone()).collect(),
        other => panic!("the plan is an items plan: {other:?}"),
    }
}

// Scenario: acp-v1 > Plan without an ID > Plan replaces the plan
fn a_plan_replaces_the_default_plan() {
    let mut harness = Harness::session(json!({}));
    harness.update(
        "s1",
        json!({ "sessionUpdate": "plan", "entries": [entry("a"), entry("b"), entry("c")] }),
    );
    harness.update(
        "s1",
        json!({ "sessionUpdate": "plan", "entries": [entry("d"), entry("e")] }),
    );
    assert_eq!(
        entries(harness.get("s1").plan(&"default".into())),
        ["d", "e"]
    );
}

// Scenario: acp-v1 > Plan without an ID > Plan next to a named plan
fn a_plan_stays_next_to_a_named_plan() {
    let mut harness = Harness::session(json!({}));
    let plan = json!({ "planId": "p1", "type": "items", "entries": [entry("a")] });
    harness.update(
        "s1",
        json!({ "sessionUpdate": "plan_update", "plan": plan }),
    );
    harness.update(
        "s1",
        json!({ "sessionUpdate": "plan", "entries": [entry("b")] }),
    );
    let ids: Vec<_> = harness
        .get("s1")
        .plans
        .iter()
        .map(|(id, _)| id.0.as_str())
        .collect();
    assert_eq!(ids, ["p1", "default"]);
}

// Scenario: acp-v1 > Plans with an ID > Markdown plan replaces an items plan
fn a_markdown_plan_replaces_an_items_plan() {
    let mut harness = Harness::session(json!({}));
    let items = json!({ "planId": "p1", "type": "items", "entries": [entry("a")] });
    harness.update(
        "s1",
        json!({ "sessionUpdate": "plan_update", "plan": items }),
    );
    let markdown = json!({ "planId": "p1", "type": "markdown", "content": "# Steps" });
    harness.update(
        "s1",
        json!({ "sessionUpdate": "plan_update", "plan": markdown }),
    );
    assert_eq!(
        harness.get("s1").plan(&"p1".into()),
        Some(&Plan::Markdown {
            content: "# Steps".into(),
            path: None
        })
    );
}

// Scenario: acp-v1 > Plans with an ID > Removal of an unknown plan
fn the_removal_of_an_unknown_plan_changes_nothing() {
    let mut harness = Harness::session(json!({}));
    harness.update(
        "s1",
        json!({ "sessionUpdate": "plan", "entries": [entry("a")] }),
    );
    let before = harness.get("s1").plans.clone();
    harness.update(
        "s1",
        json!({ "sessionUpdate": "plan_removed", "planId": "p9" }),
    );
    assert_eq!(harness.get("s1").plans, before);
}

// Agent command update

fn command_hint(input: Value) -> Option<String> {
    let mut harness = Harness::session(json!({}));
    let web = json!({ "name": "web", "description": "Search", "input": input });
    harness.update(
        "s1",
        json!({ "sessionUpdate": "available_commands_update", "availableCommands": [web] }),
    );
    let command = &harness.get("s1").commands[0];
    assert_eq!(command.name, "web");
    command.hint.clone()
}

// Scenario: acp-v1 > Agent command update > Command with a hint
fn a_command_keeps_its_hint() {
    assert_eq!(
        command_hint(json!({ "hint": "query" })).as_deref(),
        Some("query")
    );
}

// Scenario: acp-v1 > Agent command update > Command with a malformed input
fn a_malformed_command_input_has_no_hint() {
    assert_eq!(command_hint(json!(5)), None);
}

// Session information update

// Scenario: acp-v1 > Session information update > Three states of the title
fn the_title_has_three_states() {
    let rows = [
        (json!({}), Some("Port race")),
        (json!({ "title": null }), None),
        (
            json!({ "title": "Fix the port race" }),
            Some("Fix the port race"),
        ),
    ];
    for (fields, title) in rows {
        let mut harness = Harness::session(json!({}));
        harness.update(
            "s1",
            json!({ "sessionUpdate": "session_info_update", "title": "Port race" }),
        );
        let mut update = json!({ "sessionUpdate": "session_info_update" });
        for (key, value) in fields.as_object().unwrap() {
            update[key] = value.clone();
        }
        harness.update("s1", update);
        assert_eq!(harness.get("s1").title.as_deref(), title, "{fields}");
    }
}

// Usage update

fn usage(fields: Value) -> Value {
    let mut update = json!({ "sessionUpdate": "usage_update", "used": 5000, "size": 200_000 });
    for (key, value) in fields.as_object().unwrap() {
        update[key] = value.clone();
    }
    update
}

// Scenario: acp-v1 > Usage update > Update without a cost
fn a_usage_update_without_a_cost_keeps_the_cost() {
    let mut harness = Harness::session(json!({}));
    harness.update(
        "s1",
        usage(json!({ "cost": { "amount": 0.42, "currency": "USD" } })),
    );
    harness.update("s1", usage(json!({})));
    let session = harness.get("s1");
    assert_eq!(
        session.context,
        Some(ContextUse {
            used: 5000,
            size: 200_000
        })
    );
    assert_eq!(
        session.cost,
        Some(Cost {
            amount: 0.42,
            currency: "USD".into()
        })
    );
}

// Scenario: acp-v1 > Usage update > Update with a cost
fn a_usage_update_with_a_cost_sets_the_cost() {
    let mut harness = Harness::session(json!({}));
    harness.update(
        "s1",
        usage(json!({ "cost": { "amount": 0.5, "currency": "USD" } })),
    );
    assert_eq!(
        harness.get("s1").cost,
        Some(Cost {
            amount: 0.5,
            currency: "USD".into()
        })
    );
}

// Notice update

// Scenario: acp-v1 > Notice update > Warning notice
fn a_notice_makes_a_notice_item() {
    let mut harness = Harness::session(json!({}));
    harness.update(
        "s1",
        json!({ "sessionUpdate": "notice", "severity": "warning", "title": "Rate limit", "description": "Slow down" }),
    );
    let notices: Vec<_> = harness
        .get("s1")
        .timeline
        .items()
        .iter()
        .filter_map(|item| match item {
            Item::Notice(notice) => Some(notice),
            _ => None,
        })
        .collect();
    assert_eq!(notices.len(), 1);
    assert_eq!(notices[0].severity, Severity::Warning);
    assert_eq!(notices[0].title, "Rate limit");
    assert_eq!(notices[0].description.as_deref(), Some("Slow down"));
}

// Compaction updates

fn compaction(harness: &Harness) -> &lott_core::model::Compaction {
    match harness
        .get("s1")
        .timeline
        .get(&ItemKey::Compaction("c1".into()))
    {
        Some(Item::Compaction(compaction)) => compaction,
        _ => panic!("the compaction c1 exists"),
    }
}

// Scenario: acp-v1 > Compaction updates > Chunk before the update
fn a_summary_chunk_makes_the_compaction() {
    let mut harness = Harness::session(json!({}));
    harness.update(
        "s1",
        json!({ "sessionUpdate": "compaction_summary_chunk", "compactionId": "c1", "content": text("Summary") }),
    );
    let compaction = compaction(&harness);
    assert_eq!(compaction.status, CompactionStatus::InProgress);
    assert_eq!(blocks_text(&compaction.summary), "Summary");
}

// Scenario: acp-v1 > Compaction updates > Summary replaces the chunks
fn a_summary_replaces_the_chunks() {
    let mut harness = Harness::session(json!({}));
    harness.update(
        "s1",
        json!({ "sessionUpdate": "compaction_summary_chunk", "compactionId": "c1", "content": text("Summary") }),
    );
    harness.update(
        "s1",
        json!({ "sessionUpdate": "compaction_update", "compactionId": "c1", "status": "completed", "summary": [text("Done")] }),
    );
    let compaction = compaction(&harness);
    assert_eq!(compaction.status, CompactionStatus::Completed);
    assert_eq!(blocks_text(&compaction.summary), "Done");
}

// Subagent update

// Scenario: acp-v1 > Subagent update > First announcement
fn the_first_subagent_update_announces_the_child() {
    let mut harness = Harness::session(json!({}));
    announce_child(&mut harness, "c1", json!({ "title": "Tests" }));
    let child = harness.get("c1");
    assert_eq!(child.parent, Some("s1".into()));
    assert_eq!(child.title.as_deref(), Some("Tests"));
    let items: Vec<_> = harness
        .get("s1")
        .timeline
        .items()
        .iter()
        .filter(|item| matches!(item, Item::Subagent(_)))
        .collect();
    assert_eq!(items, [&Item::Subagent("c1".into())]);
}

// Scenario: acp-v1 > Subagent update > Capabilities are replaced as a whole
fn child_capabilities_are_replaced_as_a_whole() {
    let mut harness = Harness::session(json!({}));
    announce_child(
        &mut harness,
        "c1",
        json!({ "capabilities": { "cancel": {} } }),
    );
    assert!(harness.get("c1").can_cancel);
    announce_child(&mut harness, "c1", json!({ "capabilities": {} }));
    assert!(!harness.get("c1").can_cancel);
    harness.command(ModelCommand::Interrupt("c1".into()));
    assert!(harness.sent("session/cancel").is_empty());
}

// Activity of a child session

// Scenario: acp-v1 > Activity of a child session > Child state table
fn each_child_state_has_its_activity() {
    let rows = [
        ("running", Activity::Running),
        ("idle", Activity::Idle),
        ("requires_action", Activity::RequiresAction),
        ("unknown", Activity::Unknown),
        ("thinking_hard", Activity::Busy),
    ];
    for (state, activity) in rows {
        let mut harness = Harness::session(json!({}));
        announce_child(&mut harness, "c1", json!({ "state": { "state": state } }));
        assert_eq!(harness.get("c1").activity(), activity, "{state}");
    }
}

// Scenario: acp-v1 > Activity of a child session > Cancelled child
fn a_cancelled_child_is_idle_with_its_stop_reason() {
    let mut harness = Harness::session(json!({}));
    announce_child(
        &mut harness,
        "c1",
        json!({ "state": { "state": "running" } }),
    );
    announce_child(
        &mut harness,
        "c1",
        json!({ "state": { "state": "idle", "stopReason": "cancelled" } }),
    );
    let child = harness.get("c1");
    assert_eq!(child.activity(), Activity::Idle);
    assert_eq!(
        child.last_turn.as_ref().and_then(|t| t.stop_reason.clone()),
        Some(StopReason::Cancelled)
    );
}

// Session messages

// Scenario: acp-v1 > Session messages > Chunk and then the message
fn a_session_message_chunk_and_message_make_one_item() {
    let mut harness = Harness::session(json!({}));
    harness.update(
        "s1",
        json!({ "sessionUpdate": "session_message_chunk", "messageId": "sm1", "content": text("Run the tests") }),
    );
    harness.update(
        "s1",
        json!({ "sessionUpdate": "session_message", "messageId": "sm1", "recipientSessionId": "c1" }),
    );
    let items: Vec<_> = harness
        .get("s1")
        .timeline
        .items()
        .iter()
        .filter_map(|item| match item {
            Item::SessionMessage(message) => Some(message),
            _ => None,
        })
        .collect();
    assert_eq!(items.len(), 1);
    assert_eq!(blocks_text(&items[0].content), "Run the tests");
    assert_eq!(items[0].recipient, Some("c1".into()));
    assert!(harness.sent("session/prompt").is_empty());
}

// Prompt suggestions update

// Scenario: acp-v1 > Prompt suggestions update > New list replaces the old list
fn an_empty_suggestion_list_removes_the_suggestions() {
    let mut harness = Harness::session(json!({}));
    harness.update(
        "s1",
        json!({ "sessionUpdate": "prompt_suggestions_update", "suggestions": [{ "prompt": [text("Run the tests")] }] }),
    );
    assert_eq!(harness.get("s1").suggestions.len(), 1);
    harness.update(
        "s1",
        json!({ "sessionUpdate": "prompt_suggestions_update", "suggestions": [] }),
    );
    assert!(harness.get("s1").suggestions.is_empty());
}

// Scenario: acp-v1 > Prompt suggestions update > Suggestion with an image block
fn a_suggestion_with_an_image_is_dropped() {
    let mut harness = Harness::session(json!({}));
    let image = json!({ "type": "image", "mimeType": "image/png", "data": "AAAA" });
    harness.update(
        "s1",
        json!({ "sessionUpdate": "prompt_suggestions_update", "suggestions": [
            { "prompt": [text("Look"), image] },
            { "prompt": [text("Run the tests")] },
        ] }),
    );
    assert_eq!(
        harness.get("s1").suggestions,
        [vec![ContentBlock::Text("Run the tests".into())]]
    );
}

// Unknown and malformed updates

// Scenario: acp-v1 > Unknown and malformed updates > Unknown update
fn an_unknown_update_changes_nothing() {
    let mut harness = Harness::session(json!({}));
    harness.update(
        "s1",
        json!({ "sessionUpdate": "_vendor_update", "cursor": 3 }),
    );
    assert!(harness.get("s1").timeline.items().is_empty());
    harness.update("s1", chunk("agent_message_chunk", "Hi"));
    let items = harness.get("s1").timeline.items();
    assert_eq!(items.len(), 1);
    assert_eq!(messages(harness.get("s1"), MessageKind::Agent), ["Hi"]);
    assert_eq!(harness.state.error(), None);
}

// Scenario: acp-v1 > Unknown and malformed updates > Tool call without an ID
fn a_tool_call_without_an_id_is_logged() {
    let mut harness = Harness::session(json!({}));
    let line = session_update(
        "s1",
        json!({ "sessionUpdate": "tool_call", "title": "Run" }),
    );
    harness.line(&line);
    assert!(harness.get("s1").timeline.items().is_empty());
    assert_eq!(harness.ignored, [line]);
}

// Update for an unknown session

// Scenario: acp-v1 > Update for an unknown session > Update for a session that lott does not have
fn an_update_for_an_unknown_session_is_logged() {
    let mut harness = Harness::session(json!({}));
    let events = harness.events.len();
    let line = session_update("ghost", chunk("agent_message_chunk", "Boo"));
    harness.line(&line);
    assert_eq!(harness.events.len(), events);
    assert!(harness.get("s1").timeline.items().is_empty());
    assert_eq!(harness.ignored, [line]);
}

// Child session routing

// Scenario: acp-v1 > Child session routing > Update for a child
fn an_update_for_a_child_goes_to_the_child() {
    let mut harness = Harness::session(json!({}));
    announce_child(&mut harness, "c1", json!({}));
    harness.update(
        "c1",
        json!({ "sessionUpdate": "tool_call", "toolCallId": "call_1", "title": "Test" }),
    );
    assert_eq!(harness.tool("c1", "call_1").label(), "Test");
    let parent = harness
        .get("s1")
        .timeline
        .get(&ItemKey::ToolCall("call_1".into()));
    assert!(parent.is_none());
}

// Scenario: acp-v1 > Child session routing > Permission request of a child
fn a_permission_request_of_a_child_goes_to_the_child() {
    let mut harness = Harness::session(json!({}));
    announce_child(&mut harness, "c1", json!({}));
    ask_permission(&mut harness, 9, "c1");
    assert_eq!(harness.get("c1").requests.len(), 1);
    assert!(harness.get("s1").requests.is_empty());
}

// Unknown content block

// Scenario: acp-v1 > Unknown content block > Block of an unknown type
fn a_block_of_an_unknown_type_is_unsupported() {
    let mut harness = Harness::session(json!({}));
    let mark = harness.events.len();
    harness.update(
        "s1",
        json!({ "sessionUpdate": "agent_message_chunk", "content": { "type": "video", "data": "AAAA" } }),
    );
    assert_eq!(
        harness.updates_since(mark),
        [&SessionUpdate::MessageChunk {
            kind: MessageKind::Agent,
            id: None,
            block: ContentBlock::Unsupported {
                type_name: "video".into()
            },
        }]
    );
    // The connection stays open: the next update applies.
    harness.update("s1", chunk("agent_thought_chunk", "Hm"));
    assert_eq!(messages(harness.get("s1"), MessageKind::Thought), ["Hm"]);
}

// Unknown values

// Scenario: acp-v1 > Unknown values > Unknown value table
fn each_unknown_value_has_its_effect() {
    // `stopReason` of a `session/prompt` result.
    let mut h = Harness::session(json!({}));
    h.prompt(1);
    let id = h.id_of("session/prompt");
    h.respond(id, json!({ "stopReason": "paused" }));
    let stop = h
        .get("s1")
        .last_turn
        .as_ref()
        .and_then(|t| t.stop_reason.clone());
    assert_eq!(stop, Some(StopReason::Other("paused".into())));

    // `kind` of a permission option.
    let options = json!([{ "optionId": "x", "name": "Maybe", "kind": "allow_sometimes" }]);
    h.line(&permission_request(
        5,
        "s1",
        json!({ "toolCallId": "call_1" }),
        options,
    ));
    let RequestKind::Permission { options, .. } = &h.get("s1").requests[0].kind else {
        panic!("the request is a permission request");
    };
    assert_eq!(
        options[0].kind,
        OptionKind::Unknown("allow_sometimes".into())
    );

    // `kind` of a tool call, and `status` of a new tool call.
    h.update(
        "s1",
        json!({ "sessionUpdate": "tool_call", "toolCallId": "t2", "kind": "teleport", "status": "waiting" }),
    );
    assert_eq!(h.tool("s1", "t2").kind, ToolKind::Other);
    assert_eq!(h.tool("s1", "t2").status, ToolStatus::Pending);

    // `status` in a later tool call message.
    h.update(
        "s1",
        json!({ "sessionUpdate": "tool_call_update", "toolCallId": "t2", "status": "in_progress" }),
    );
    h.update(
        "s1",
        json!({ "sessionUpdate": "tool_call", "toolCallId": "t2", "status": "waiting" }),
    );
    assert_eq!(h.tool("s1", "t2").status, ToolStatus::InProgress);

    // `type` and `category` of a config option.
    let mut options = vec![
        json!({ "id": "x", "name": "X", "type": "slider", "currentValue": 3 }),
        model_option(),
    ];
    options[1]["category"] = json!("model_family");
    h.update(
        "s1",
        json!({ "sessionUpdate": "config_option_update", "configOptions": options }),
    );
    let session = h.get("s1");
    assert_eq!(option_ids(session), ["model"]);
    assert_eq!(
        session.config_options[0].category.as_deref(),
        Some("model_family")
    );

    // `priority` and `status` of a plan entry.
    let odd = json!({ "content": "Odd", "priority": "urgent", "status": "blocked" });
    h.update("s1", json!({ "sessionUpdate": "plan", "entries": [odd] }));
    let Some(Plan::Items(entries)) = h.get("s1").plan(&"default".into()) else {
        panic!("the plan is an items plan");
    };
    assert_eq!(entries[0].priority, Priority::Unknown("urgent".into()));
    assert_eq!(entries[0].status, EntryStatus::Unknown("blocked".into()));

    // `type` of an auth method.
    let mut result = initialize_result(Some("fake"), None);
    result["authMethods"] = json!([{ "id": "key", "name": "Key", "type": "env_var" }]);
    let h = Harness::with_result(result);
    assert_eq!(h.state.auth_methods()[0].kind, AuthKind::Agent);
}

// Scenario: acp-v1 > Unknown values > Unknown stop reason
fn an_unknown_stop_reason_keeps_its_text() {
    let mut harness = Harness::session(json!({}));
    harness.prompt(1);
    let id = harness.id_of("session/prompt");
    harness.respond(id, json!({ "stopReason": "paused_for_review" }));
    let session = harness.get("s1");
    assert_eq!(session.activity(), Activity::Idle);
    assert_eq!(
        session
            .last_turn
            .as_ref()
            .and_then(|t| t.stop_reason.clone()),
        Some(StopReason::Other("paused_for_review".into()))
    );
}

// Scenario: acp-v1 > Unknown values > Unknown tool status
fn an_unknown_tool_status_keeps_the_status() {
    let mut harness = with_tool_call(json!({ "status": "in_progress" }));
    tool_update(&mut harness, json!({ "status": "waiting" }));
    assert_eq!(harness.tool("s1", "call_1").status, ToolStatus::InProgress);
}

// Scenario: acp-v1 > Unknown values > Unknown field
fn an_unknown_field_is_ignored() {
    let harness = with_tool_call(json!({ "title": "Run", "futureField": 1 }));
    assert_eq!(harness.tool("s1", "call_1").label(), "Run");
    assert!(harness.ignored.is_empty());
}

// Malformed list item

// Scenario: acp-v1 > Malformed list item > Permission option without an ID
fn a_permission_option_without_an_id_is_dropped() {
    let mut harness = Harness::session(json!({}));
    let options = json!([
        { "name": "Bad", "kind": "allow_once" },
        { "optionId": "no", "name": "No", "kind": "reject_once" },
    ]);
    let line = permission_request(5, "s1", json!({ "toolCallId": "call_1" }), options);
    harness.line(&line);
    assert_eq!(option_names(&harness.get("s1").requests[0]), ["No"]);
    assert_eq!(harness.ignored, [line]);
}

// Scenario: acp-v1 > Malformed list item > Plan entry without content
fn a_plan_entry_without_content_is_dropped() {
    let mut harness = Harness::session(json!({}));
    let bad = json!({ "priority": "low", "status": "pending" });
    harness.update(
        "s1",
        json!({ "sessionUpdate": "plan", "entries": [entry("a"), bad, entry("c")] }),
    );
    assert_eq!(
        entries(harness.get("s1").plan(&"default".into())),
        ["a", "c"]
    );
    assert_eq!(harness.ignored.len(), 1);
}

// Turn start and end

// Scenario: acp-v1 > Turn start and end > Turn that ends
fn a_turn_runs_from_the_prompt_to_the_response() {
    let mut harness = Harness::session(json!({}));
    harness.prompt(1);
    assert_eq!(harness.get("s1").activity(), Activity::Running);
    harness.end_turn();
    let session = harness.get("s1");
    assert_eq!(session.activity(), Activity::Idle);
    assert_eq!(
        session
            .last_turn
            .as_ref()
            .and_then(|t| t.stop_reason.clone()),
        Some(StopReason::EndTurn)
    );
}

// Scenario: acp-v1 > Turn start and end > Second prompt in a busy session
fn a_second_prompt_waits_for_the_response() {
    let mut harness = Harness::session(json!({}));
    harness.prompt(1);
    harness.prompt(2);
    assert_eq!(harness.sent("session/prompt").len(), 1);
    harness.end_turn();
    assert_eq!(harness.sent("session/prompt").len(), 2);
}

// Turn error

fn failed_turn(code: i64, message: &str) -> Harness {
    let mut harness = Harness::session(json!({}));
    harness.prompt(1);
    let id = harness.id_of("session/prompt");
    harness.respond_error(id, code, message);
    harness
}

// Scenario: acp-v1 > Turn error > Error response
fn an_error_response_ends_the_turn_with_the_error() {
    let harness = failed_turn(-32603, "model overloaded");
    let session = harness.get("s1");
    assert_eq!(
        session
            .last_turn
            .as_ref()
            .and_then(|t| t.stop_reason.clone()),
        Some(StopReason::Error(Some(TurnError {
            code: -32603,
            message: "model overloaded".into()
        })))
    );
    assert_eq!(session.activity(), Activity::Idle);
}

// Scenario: acp-v1 > Turn error > Authentication error
fn an_authentication_error_asks_for_a_login() {
    let harness = failed_turn(-32000, "Authentication required");
    let stop = harness
        .get("s1")
        .last_turn
        .as_ref()
        .and_then(|t| t.stop_reason.clone());
    assert!(matches!(stop, Some(StopReason::Error(_))));
    assert!(harness.state.login_needed());
}

// Scenario: sessions > Session start failure > First session fails
fn a_failed_session_new_ends_the_starting_session() {
    let mut harness = Harness::agent(json!({}));
    harness.command(ModelCommand::NewSession {
        local: LocalId(1),
        cwd: CWD.into(),
        additional_directories: Vec::new(),
    });
    let id = harness.id_of("session/new");

    harness.respond_error(id, -32603, "boom");

    assert!(
        harness
            .events
            .contains(&AgentEvent::Session(SessionEvent::SetupFailed {
                local: Some(LocalId(1)),
                text: "Error -32603: boom".into(),
                login: false,
            }))
    );
}

fn an_authentication_error_on_session_new_asks_for_a_login() {
    let mut harness = Harness::agent(json!({}));
    harness.command(ModelCommand::NewSession {
        local: LocalId(1),
        cwd: CWD.into(),
        additional_directories: Vec::new(),
    });
    let id = harness.id_of("session/new");

    harness.respond_error(id, -32000, "Authentication required");

    assert!(harness.state.login_needed());
    assert!(harness.events.iter().any(|event| matches!(
        event,
        AgentEvent::Session(SessionEvent::SetupFailed { login: true, .. })
    )));
}

fn the_session_new_response_names_its_starting_session() {
    let mut harness = Harness::agent(json!({}));
    harness.command(ModelCommand::NewSession {
        local: LocalId(7),
        cwd: CWD.into(),
        additional_directories: Vec::new(),
    });
    let id = harness.id_of("session/new");

    harness.respond(id, json!({ "sessionId": "s9" }));

    assert!(harness.events.iter().any(|event| matches!(
        event,
        AgentEvent::Session(SessionEvent::Started { local, id, .. })
            if local.0 == 7 && id.0 == "s9"
    )));
}

// End-turn token use

// Scenario: acp-v1 > End-turn token use > Result with usage
fn the_turn_keeps_its_token_use() {
    let mut harness = Harness::session(json!({}));
    harness.prompt(1);
    let id = harness.id_of("session/prompt");
    harness.respond(
        id,
        json!({ "stopReason": "end_turn", "usage": { "inputTokens": 1200, "outputTokens": 300, "totalTokens": 1500 } }),
    );
    let usage = harness.get("s1").last_turn.as_ref().and_then(|t| t.usage);
    let usage = usage.expect("the turn has a token use");
    assert_eq!(
        (usage.input, usage.output, usage.total),
        (Some(1200), Some(300), 1500)
    );
    assert_eq!(usage.thought, None);
}

// Scenario: acp-v1 > End-turn token use > Result without usage
fn a_result_without_usage_has_no_token_use() {
    let mut harness = Harness::session(json!({}));
    harness.prompt(1);
    harness.end_turn();
    let turn = harness.get("s1").last_turn.clone().expect("the turn ended");
    assert_eq!(turn.usage, None);
}

// Activity of a session

// Scenario: acp-v1 > Activity of a session > Permission request during a turn
fn a_permission_request_requires_action() {
    let mut harness = Harness::session(json!({}));
    harness.prompt(1);
    ask_permission(&mut harness, 5, "s1");
    assert_eq!(harness.get("s1").activity(), Activity::RequiresAction);
    harness.command(ModelCommand::AnswerPermission {
        request: request_id(5),
        option: Some("yes".into()),
    });
    assert_eq!(harness.get("s1").activity(), Activity::Running);
}

// Interrupt of a turn

// Scenario: acp-v1 > Interrupt of a turn > Interrupt with a waiting request
fn an_interrupt_cancels_after_session_cancel() {
    let mut harness = Harness::session(json!({}));
    harness.prompt(1);
    ask_permission(&mut harness, 5, "s1");
    let mark = harness.lines.len();
    harness.command(ModelCommand::Interrupt("s1".into()));
    assert_eq!(
        harness.lines[mark..],
        [
            json!({ "jsonrpc": "2.0", "method": "session/cancel", "params": { "sessionId": "s1" } }),
            json!({ "jsonrpc": "2.0", "id": 5, "result": { "outcome": { "outcome": "cancelled" } } }),
        ]
    );
}

// Scenario: acp-v1 > Interrupt of a turn > Update after the interrupt
fn an_update_after_the_interrupt_applies() {
    let mut harness = Harness::session(json!({}));
    harness.prompt(1);
    harness.update(
        "s1",
        json!({ "sessionUpdate": "tool_call", "toolCallId": "call_1", "status": "in_progress" }),
    );
    harness.command(ModelCommand::Interrupt("s1".into()));
    harness.update(
        "s1",
        json!({ "sessionUpdate": "tool_call_update", "toolCallId": "call_1", "status": "failed" }),
    );
    assert_eq!(harness.tool("s1", "call_1").status, ToolStatus::Failed);
}

// Scenario: acp-v1 > Interrupt of a turn > Response to an interrupted turn
fn a_cancelled_response_ends_the_turn() {
    let mut harness = Harness::session(json!({}));
    harness.prompt(1);
    harness.command(ModelCommand::Interrupt("s1".into()));
    let id = harness.id_of("session/prompt");
    harness.respond(id, json!({ "stopReason": "cancelled" }));
    assert_eq!(
        harness
            .get("s1")
            .last_turn
            .as_ref()
            .and_then(|t| t.stop_reason.clone()),
        Some(StopReason::Cancelled)
    );
}

// Requests of a child session after an interrupt

fn child_with_request(version: Version) -> Harness {
    let mut harness = Harness::session_in(version, json!({}));
    harness.prompt(1);
    announce_child(
        &mut harness,
        "c1",
        json!({ "state": { "state": "running" } }),
    );
    ask_permission(&mut harness, 9, "c1");
    harness.command(ModelCommand::Interrupt("s1".into()));
    harness
}

// Scenario: acp-v1 > Requests of a child session after an interrupt > Child request stays after the interrupt of the parent
// Scenario: subagents > Interrupt of a parent > Request of a child at the interrupt of the parent
fn an_interrupt_of_the_parent_keeps_the_child_request(version: Version) {
    let harness = child_with_request(version);
    assert!(harness.responses(9).is_empty());
    assert_eq!(harness.get("c1").requests.len(), 1);
    let cancels = harness.sent("session/cancel");
    assert_eq!(cancels.len(), 1);
    assert_eq!(cancels[0]["params"]["sessionId"], "s1");
}

// Scenario: subagents > Requests of a child session > Answer for a child
fn a_child_request_gets_the_choice_of_the_user(version: Version) {
    let mut harness = Harness::session_in(version, json!({}));
    announce_child(&mut harness, "c1", json!({}));
    ask_permission(&mut harness, 9, "c1");
    harness.command(ModelCommand::AnswerPermission {
        request: request_id(9),
        option: Some("yes".into()),
    });
    assert_eq!(
        harness.response(9)["result"],
        json!({ "outcome": { "outcome": "selected", "optionId": "yes" } })
    );
    assert!(harness.get("c1").requests.is_empty());
}

// Scenario: subagents > Stop a child session > Stop a child from the list
fn stopping_a_child_cancels_it_and_its_requests() {
    let mut harness = Harness::session(json!({}));
    harness.prompt(1);
    announce_child(
        &mut harness,
        "c1",
        json!({ "state": { "state": "running" }, "capabilities": { "cancel": {} } }),
    );
    ask_permission(&mut harness, 9, "c1");
    harness.command(ModelCommand::Interrupt("c1".into()));
    let cancels = harness.sent("session/cancel");
    assert_eq!(cancels.len(), 1);
    assert_eq!(cancels[0]["params"]["sessionId"], "c1");
    assert_eq!(
        harness.response(9)["result"],
        json!({ "outcome": { "outcome": "cancelled" } })
    );
}

// Scenario: acp-v1 > Requests of a child session after an interrupt > Child reports the cancel
// Scenario: subagents > Interrupt of a parent > Child reports the cancel
fn a_cancelled_child_gets_its_requests_cancelled(version: Version) {
    let mut harness = child_with_request(version);
    announce_child(
        &mut harness,
        "c1",
        json!({ "state": { "state": "idle", "stopReason": "cancelled" } }),
    );
    assert_eq!(
        harness.response(9)["result"],
        json!({ "outcome": { "outcome": "cancelled" } })
    );
}

// Waiting requests at the end

// Scenario: acp-v1 > Waiting requests at the end > Turn ends with a waiting request
fn the_turn_end_cancels_a_waiting_request() {
    let mut harness = Harness::session(json!({}));
    harness.prompt(1);
    ask_permission(&mut harness, 5, "s1");
    harness.end_turn();
    assert_eq!(
        harness.response(5)["result"],
        json!({ "outcome": { "outcome": "cancelled" } })
    );
    assert!(harness.get("s1").requests.is_empty());
}

// Scenario: acp-v1 > Waiting requests at the end > Session closes with a waiting question
fn a_close_cancels_a_waiting_question_first() {
    let mut harness = Harness::session(json!({ "sessionCapabilities": { "close": {} } }));
    form_question(&mut harness, 8, "s1");
    let mark = harness.lines.len();
    harness.command(ModelCommand::CloseSession("s1".into()));
    let sent = &harness.lines[mark..];
    assert_eq!(sent.len(), 2);
    assert_eq!(sent[0]["id"], 8);
    assert_eq!(sent[0]["result"], json!({ "action": "cancel" }));
    assert_eq!(sent[1]["method"], "session/close");
}

// History of a loaded session

fn loading() -> Harness {
    let mut harness = Harness::agent(json!({ "loadSession": true }));
    harness.command(ModelCommand::OpenSession {
        id: "s1".into(),
        cwd: CWD.into(),
        additional_directories: Vec::new(),
    });
    harness
}

/// The times of the session updates since `mark`.
fn update_times(harness: &Harness, mark: usize) -> Vec<bool> {
    harness.events[mark..]
        .iter()
        .filter_map(|event| match event {
            // The end of a load also marks the open tool calls of the history.
            AgentEvent::Session(SessionEvent::Update {
                update: SessionUpdate::StaleToolCalls,
                ..
            }) => None,
            AgentEvent::Session(SessionEvent::Update { time, .. }) => Some(time.is_some()),
            _ => None,
        })
        .collect()
}

// Scenario: acp-v1 > History of a loaded session > Updates before the load response
fn updates_before_the_load_response_are_history() {
    let mut harness = loading();
    let mark = harness.events.len();
    harness.update("s1", chunk("user_message_chunk", "Fix it"));
    harness.update("s1", chunk("agent_message_chunk", "Done"));
    let id = harness.id_of("session/load");
    harness.respond(id, json!({}));
    harness.update("s1", chunk("agent_thought_chunk", "Later"));
    let session = harness.get("s1");
    assert_eq!(messages(session, MessageKind::User), ["Fix it"]);
    assert_eq!(messages(session, MessageKind::Agent), ["Done"]);
    // An update of the history has no time.
    assert_eq!(update_times(&harness, mark), [false, false, true]);
}

// Scenario: acp-v1 > History of a loaded session > Child in the history
fn a_child_in_the_history_has_no_activity() {
    let mut harness = loading();
    announce_child(
        &mut harness,
        "c1",
        json!({ "capabilities": { "cancel": {} }, "state": { "state": "running" } }),
    );
    let child = harness.get("c1");
    assert_eq!(child.activity(), Activity::Unknown);
    assert!(!child.can_cancel);
    harness.command(ModelCommand::Interrupt("c1".into()));
    assert!(harness.sent("session/cancel").is_empty());
}

// Display terminals

fn terminal<'a>(harness: &'a Harness, id: &str) -> &'a lott_core::model::Terminal {
    harness
        .get("s1")
        .terminals
        .get(&id.into())
        .unwrap_or_else(|| panic!("the terminal {id} exists"))
}

fn with_terminal() -> Harness {
    let info = json!({ "terminal_info": { "terminal_id": "t1", "cwd": "/work" } });
    with_tool_call(json!({ "_meta": info }))
}

fn terminal_meta(harness: &mut Harness, meta: Value) {
    tool_update(harness, json!({ "_meta": meta }));
}

// Scenario: acp-v1 > Display terminal creation > Terminal from the tool call
fn terminal_info_makes_a_display_terminal() {
    let harness = with_terminal();
    let terminal = terminal(&harness, "t1");
    assert_eq!(terminal.cwd.as_deref(), Some(Path::new("/work")));
    assert!(terminal.output.is_empty());
    assert_eq!(terminal.exit, None);
}

// Scenario: acp-v1 > Display terminal creation > Terminal content with an unknown ID
fn terminal_content_makes_a_display_terminal() {
    let harness =
        with_tool_call(json!({ "content": [{ "type": "terminal", "terminalId": "t9" }] }));
    assert!(terminal(&harness, "t9").output.is_empty());
}

// Scenario: acp-v1 > Display terminal output and exit > Output is appended
fn terminal_output_is_appended() {
    let mut harness = with_terminal();
    terminal_meta(
        &mut harness,
        json!({ "terminal_output": { "terminal_id": "t1", "data": "a\n" } }),
    );
    terminal_meta(
        &mut harness,
        json!({ "terminal_output": { "terminal_id": "t1", "data": "b\n" } }),
    );
    assert_eq!(terminal(&harness, "t1").output_text(), "a\nb\n");
}

// Scenario: acp-v1 > Display terminal output and exit > Output and exit in one update
fn output_and_exit_apply_in_order() {
    let mut harness = with_terminal();
    terminal_meta(
        &mut harness,
        json!({
            "terminal_exit": { "terminal_id": "t1", "exit_code": 0, "signal": null },
            "terminal_output": { "terminal_id": "t1", "data": "done\n" },
        }),
    );
    let terminal = terminal(&harness, "t1");
    assert!(terminal.output_text().ends_with("done\n"));
    assert_eq!(terminal.exit.as_ref().and_then(|e| e.code), Some(0));
}

// Scenario: acp-v1 > Display terminal output and exit > Exit without a code
fn an_exit_without_a_code_ends_the_terminal() {
    let mut harness = with_terminal();
    terminal_meta(
        &mut harness,
        json!({ "terminal_exit": { "terminal_id": "t1", "exit_code": null, "signal": null } }),
    );
    let exit = terminal(&harness, "t1")
        .exit
        .clone()
        .expect("the terminal ended");
    assert_eq!((exit.code, exit.signal), (None, None));
}

// Scenario: acp-v1 > Display terminal output and exit > Output delta key
fn the_output_delta_key_appends() {
    let mut harness = with_terminal();
    terminal_meta(
        &mut harness,
        json!({ "terminal_output_delta": { "terminal_id": "t1", "data": "x" } }),
    );
    assert!(terminal(&harness, "t1").output_text().ends_with('x'));
}

// Scenario: acp-v1 > Terminal data before the terminal > Output before the terminal
fn output_before_the_terminal_is_held() {
    let mut harness = with_tool_call(json!({}));
    terminal_meta(
        &mut harness,
        json!({ "terminal_output": { "terminal_id": "t2", "data": "early\n" } }),
    );
    assert!(harness.get("s1").terminals.is_empty());
    harness.update(
        "s1",
        json!({ "sessionUpdate": "tool_call", "toolCallId": "call_2", "_meta": { "terminal_info": { "terminal_id": "t2" } } }),
    );
    assert_eq!(terminal(&harness, "t2").output_text(), "early\n");
}

// Steering

fn steering_session() -> Harness {
    let mut result = initialize_result(Some("fake"), None);
    result["_meta"] = json!({ "steering": { "supported": true } });
    let mut harness = Harness::with_result(result);
    harness.new_session(json!({ "sessionId": "s1" }));
    harness.prompt(1);
    harness
}

fn send_now(harness: &mut Harness, words: &str) {
    harness.command(ModelCommand::SendNow {
        session: "s1".into(),
        prompt: PromptId(2),
        content: vec![ContentBlock::Text(words.into())],
    });
}

// Scenario: acp-v1 > Steering request > Steering parameters
fn steering_has_its_params() {
    let mut harness = steering_session();
    send_now(&mut harness, "Use port 8080");
    assert_eq!(
        harness.last("_session/steering")["params"],
        json!({
            "sessionId": "s1",
            "prompt": [{ "type": "text", "text": "Use port 8080" }],
            "_meta": { "steering": { "idleBehavior": "promptRequired" } }
        })
    );
    send_now(&mut harness, "Again");
    assert_eq!(harness.sent("_session/steering").len(), 1);
}

// Scenario: acp-v1 > Steering request > Agent without the steering gate
fn no_steering_without_the_gate() {
    let mut harness = Harness::session(json!({}));
    harness.prompt(1);
    send_now(&mut harness, "Use port 8080");
    assert!(harness.sent("_session/steering").is_empty());
}

/// The steering session after the agent answers the steering request.
fn steered(answer: impl FnOnce(&mut Harness, u64)) -> Harness {
    let mut harness = steering_session();
    send_now(&mut harness, "Use port 8080");
    let id = harness.id_of("_session/steering");
    answer(&mut harness, id);
    harness
}

fn steered_with(result: Value) -> Harness {
    steered(|harness, id| harness.respond(id, result))
}

/// Whether the timeline has the user message `Use port 8080`.
fn steered_prompt_in_timeline(harness: &Harness) -> bool {
    messages(harness.get("s1"), MessageKind::User).contains(&"Use port 8080".into())
}

fn queue_front(harness: &Harness) -> Option<String> {
    harness
        .get("s1")
        .queue
        .first()
        .map(|content| blocks_text(content))
}

// Scenario: acp-v1 > Steering outcomes > Steering outcome table
fn each_steering_outcome_has_its_effect() {
    for outcome in ["injected", "startedNewTurn"] {
        let harness = steered_with(json!({ "outcome": outcome }));
        assert!(steered_prompt_in_timeline(&harness), "{outcome}");
        assert_eq!(harness.sent("session/prompt").len(), 1);
    }

    let mut harness = steered_with(json!({ "outcome": "promptRequired" }));
    harness.end_turn();
    let prompts = harness.sent("session/prompt");
    assert_eq!(prompts.len(), 2);
    assert_eq!(
        prompts[1]["params"]["prompt"],
        json!([text("Use port 8080")])
    );

    for result in [
        json!({ "outcome": "failed" }),
        json!({ "outcome": "later" }),
        json!({}),
    ] {
        let harness = steered_with(result.clone());
        assert_eq!(
            queue_front(&harness).as_deref(),
            Some("Use port 8080"),
            "{result}"
        );
    }

    let harness = steered(|harness, id| harness.respond_error(id, -32601, "Method not found"));
    assert_eq!(harness.sent("session/cancel").len(), 1);

    let harness = steered(|harness, id| harness.respond_error(id, -32603, "Busy"));
    assert_eq!(queue_front(&harness).as_deref(), Some("Use port 8080"));
    assert!(harness.sent("session/cancel").is_empty());
}

// Scenario: acp-v1 > Steering outcomes > Agent does not take the prompt
fn a_failed_steering_returns_the_prompt() {
    let harness = steered_with(json!({ "outcome": "failed" }));
    assert_eq!(queue_front(&harness).as_deref(), Some("Use port 8080"));
    assert_eq!(
        harness.state.message(),
        Some("The agent did not take the message")
    );
}

// Scenario: acp-v1 > Steering outcomes > Method not found
fn steering_method_not_found_interrupts_and_turns_steering_off() {
    let mut harness = steered(|harness, id| harness.respond_error(id, -32601, "Method not found"));
    assert_eq!(
        harness.last("session/cancel")["params"],
        json!({ "sessionId": "s1" })
    );
    assert_eq!(harness.sent("session/prompt").len(), 1);
    let id = harness.id_of("session/prompt");
    harness.respond(id, json!({ "stopReason": "cancelled" }));
    let prompts = harness.sent("session/prompt");
    assert_eq!(prompts.len(), 2);
    assert_eq!(
        prompts[1]["params"]["prompt"],
        json!([text("Use port 8080")])
    );
    send_now(&mut harness, "Again");
    assert_eq!(harness.sent("_session/steering").len(), 1);
}

// Scenario: acp-v1 > Prompt that steering does not take > Turn ended before the steering request
fn a_required_prompt_after_the_turn_end_is_sent() {
    let mut harness = steering_session();
    send_now(&mut harness, "Use port 8080");
    let steering = harness.id_of("_session/steering");
    harness.end_turn();
    assert_eq!(harness.sent("session/prompt").len(), 1);
    harness.respond(
        steering,
        json!({ "outcome": "promptRequired", "reason": "noRunningTurn" }),
    );
    let prompts = harness.sent("session/prompt");
    assert_eq!(prompts.len(), 2);
    assert_eq!(
        prompts[1]["params"]["prompt"],
        json!([text("Use port 8080")])
    );
}

// Auth methods

fn auth_method(method: Value) -> AuthKind {
    let mut result = initialize_result(Some("fake"), None);
    result["authMethods"] = json!([method]);
    let harness = Harness::with_result(result);
    let methods = harness.state.auth_methods();
    assert_eq!(methods.len(), 1);
    methods[0].kind.clone()
}

// Scenario: acp-v1 > Auth methods > Terminal method
fn a_terminal_auth_method_has_its_args_and_env() {
    let kind = auth_method(
        json!({"id":"login","name":"Log in","type":"terminal","args":["--login"],"env":{"NO_BROWSER":"1"}}),
    );
    assert_eq!(
        kind,
        AuthKind::Terminal {
            args: vec!["--login".into()],
            env: vec![("NO_BROWSER".into(), "1".into())],
        }
    );
}

// Scenario: acp-v1 > Auth methods > Method with no type
fn an_auth_method_without_a_type_is_an_agent_method() {
    assert_eq!(
        auth_method(json!({"id":"api-key","name":"API key"})),
        AuthKind::Agent
    );
}

// Scenario: acp-v1 > Legacy terminal auth > Legacy method
fn a_legacy_method_runs_its_command() {
    let kind = auth_method(
        json!({"id":"oc","name":"Login","_meta":{"terminal-auth":{"label":"Login","command":"opencode","args":["auth","login"]}}}),
    );
    assert_eq!(
        kind,
        AuthKind::LegacyTerminal {
            command: "opencode".into(),
            args: vec!["auth".into(), "login".into()],
            env: Vec::new(),
        }
    );
}

// Scenario: acp-v1 > Legacy terminal auth > Standard method with legacy data
fn a_terminal_method_ignores_legacy_data() {
    let kind = auth_method(
        json!({"id":"login","name":"Log in","type":"terminal","args":["--login"],"_meta":{"terminal-auth":{"command":"other"}}}),
    );
    assert_eq!(
        kind,
        AuthKind::Terminal {
            args: vec!["--login".into()],
            env: Vec::new(),
        }
    );
}

// Scenario: acp-v1 > Legacy terminal auth > Legacy data without a command
fn legacy_data_without_a_command_is_an_agent_method() {
    let kind =
        auth_method(json!({"id":"oc","name":"Login","_meta":{"terminal-auth":{"label":"Login"}}}));
    assert_eq!(kind, AuthKind::Agent);
}

// Meta keys

/// The paths of the `_meta` keys in a value, such as `clientCapabilities._meta.terminal_output`.
fn meta_keys(value: &Value, path: &str, keys: &mut Vec<String>) {
    match value {
        Value::Object(fields) => {
            for (key, value) in fields {
                let here = if path.is_empty() {
                    key.clone()
                } else {
                    format!("{path}.{key}")
                };
                if path.ends_with("_meta") || path.contains("_meta.") {
                    keys.push(here.clone());
                }
                meta_keys(value, &here, keys);
            }
        }
        Value::Array(items) => items.iter().for_each(|item| meta_keys(item, path, keys)),
        _ => {}
    }
}

// Scenario: acp-v1 > Meta keys > Meta key table
fn lott_sends_and_reads_only_the_meta_keys_of_the_table() {
    let mut harness = steering_session();
    send_now(&mut harness, "Use port 8080");
    let mut sent = Vec::new();
    for line in &harness.lines {
        let method = line["method"].as_str().unwrap_or("response");
        let mut keys = Vec::new();
        meta_keys(line, "", &mut keys);
        for key in keys {
            sent.push(format!("{method}: {key}"));
        }
    }
    assert_eq!(
        sent,
        [
            "initialize: params.clientCapabilities._meta.terminal_output",
            "initialize: params.clientCapabilities._meta.terminal-auth",
            "_session/steering: params._meta.steering",
            "_session/steering: params._meta.steering.idleBehavior",
        ]
    );

    // A `_meta` key of another message has no effect.
    let mut harness = Harness::session(json!({}));
    let events = harness.events.len();
    harness.update(
        "s1",
        json!({ "sessionUpdate": "plan_removed", "planId": "p9", "_meta": { "terminal_info": { "terminal_id": "t1" } } }),
    );
    assert!(harness.get("s1").terminals.is_empty());
    assert_eq!(harness.events.len(), events + 1);
}

// Scenario: acp-v1 > Meta keys > Private key of an agent
fn a_private_meta_key_changes_nothing() {
    let mut harness = with_tool_call(json!({}));
    let mut expected = harness.get("s1").clone();
    let mut call = harness.tool("s1", "call_1").clone();
    tool_update(
        &mut harness,
        json!({ "status": "completed", "_meta": { "claudeCode": { "toolName": "Bash" } } }),
    );
    call.status = ToolStatus::Completed;
    let after_call = harness.tool("s1", "call_1");
    assert_eq!(after_call.status, call.status);
    assert_eq!(after_call.title, call.title);
    assert_eq!(after_call.name, call.name);
    assert_eq!(after_call.kind, call.kind);
    assert_eq!(after_call.content, call.content);
    assert_eq!(after_call.locations, call.locations);
    assert_eq!(after_call.raw_input, call.raw_input);
    assert_eq!(after_call.raw_output, call.raw_output);
    assert_eq!(after_call.can_cancel, call.can_cancel);
    // Besides the tool call, only the time of the last activity changed.
    let after = harness.get("s1");
    expected.last_activity = after.last_activity;
    expected.timeline = after.timeline.clone();
    assert_eq!(*after, expected);
    assert_eq!(harness.state.error(), None);
}

// Scenario: acp-v1 > Meta keys > Malformed terminal output
fn a_malformed_terminal_output_is_absent() {
    let mut harness = with_terminal();
    tool_update(
        &mut harness,
        json!({ "status": "completed", "_meta": { "terminal_output": "text" } }),
    );
    assert_eq!(harness.tool("s1", "call_1").status, ToolStatus::Completed);
    assert!(terminal(&harness, "t1").output.is_empty());
}

// Cancel of a request of lott

fn login_pending() -> Harness {
    let mut result = initialize_result(Some("fake"), None);
    result["authMethods"] = json!([{ "id": "api-key", "name": "API key" }]);
    let mut harness = Harness::with_result(result);
    harness.new_session(json!({ "sessionId": "s1" }));
    harness.command(ModelCommand::Authenticate {
        method: "api-key".into(),
    });
    harness
}

// Scenario: acp-v1 > Cancel of a request of lott > User cancels a login request
fn a_login_cancel_sends_cancel_request() {
    let mut harness = login_pending();
    assert_eq!(harness.id_of("authenticate"), 3);
    harness.command(ModelCommand::CancelAuthenticate);
    assert_eq!(
        harness.last("$/cancel_request")["params"],
        json!({ "requestId": 3 })
    );
}

// Scenario: acp-v1 > Cancel of a request of lott > Agent confirms the cancel
fn a_cancelled_login_shows_no_error() {
    let mut harness = login_pending();
    harness.command(ModelCommand::CancelAuthenticate);
    harness.respond_error(3, -32800, "Request cancelled");
    assert_eq!(harness.state.error(), None);
    assert!(harness.ignored.is_empty());
}

// Error text

/// The display text of an error response to a request of `lott`.
fn error_text(error: Value) -> Option<String> {
    let mut harness = Harness::session(json!({ "sessionCapabilities": { "title": {} } }));
    harness.command(ModelCommand::SetTitle {
        session: "s9".into(),
        title: "T".into(),
    });
    let id = harness.id_of("session/set_title");
    harness.line(&json!({ "jsonrpc": "2.0", "id": id, "error": error }).to_string());
    harness.state.error().map(str::to_owned)
}

// Scenario: acp-v1 > Error text > Error name table
fn an_error_without_a_message_takes_the_name_of_the_code() {
    let rows = [
        (-32700, "parse error"),
        (-32600, "invalid request"),
        (-32601, "method not found"),
        (-32602, "invalid params"),
        (-32603, "internal error"),
        (-32800, "request cancelled"),
        (-32000, "authentication required"),
        (-32002, "not found"),
    ];
    for (code, name) in rows {
        let text = error_text(json!({ "code": code, "message": "", "data": { "x": 1 } }));
        assert_eq!(text, Some(format!("Error {code}: {name}")));
    }
}

// Scenario: acp-v1 > Error text > Error with a message
fn an_error_with_a_message_shows_the_message() {
    let text = error_text(json!({ "code": -32603, "message": "model\noverloaded" }));
    assert_eq!(text.as_deref(), Some("Error -32603: model overloaded"));
}

// Scenario: acp-v1 > Error text > Unknown code without a message
fn an_unknown_code_without_a_message_is_an_unknown_error() {
    let text = error_text(json!({ "code": -31000 }));
    assert_eq!(text.as_deref(), Some("Error -31000: unknown error"));
}

// Response for a session that is not live

// Scenario: acp-v1 > Response for a session that is not live > Prompt response after a close
fn a_prompt_response_after_a_close_changes_no_state() {
    let mut harness = Harness::session(json!({}));
    harness.prompt(1);
    let id = harness.id_of("session/prompt");
    harness.command(ModelCommand::CloseSession("s1".into()));
    let events = harness.events.len();
    let response = json!({ "jsonrpc": "2.0", "id": id, "result": { "stopReason": "cancelled" } });
    harness.line(&response.to_string());
    assert_eq!(harness.state.sessions().live().count(), 0);
    assert_eq!(harness.events.len(), events);
    assert_eq!(harness.ignored, [response.to_string()]);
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
        // The saved files are relative to the directory of the script.
        let script = Script(
            script
                .0
                .iter()
                .cloned()
                .map(|step| match step {
                    Step::Read { save } => Step::Read {
                        save: save.map(|path| dir.path().join(path)),
                    },
                    Step::ReadAll { save } => Step::ReadAll {
                        save: save.map(|path| dir.path().join(path)),
                    },
                    other => other,
                })
                .collect(),
        );
        let path = dir.path().join("script.json");
        script.write_to(&path);
        let events = Arc::new(Mutex::new(Vec::new()));
        let sink = Arc::clone(&events);
        let command = AgentCommand {
            program: std::env::current_exe().unwrap().into_os_string(),
            args: vec![FAKE_AGENT.into(), path.into_os_string()],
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

    fn wait_for_lines(&self, name: &str, count: usize) -> Vec<String> {
        let path = self.dir.path().join(name);
        let start = Instant::now();
        loop {
            let text = std::fs::read_to_string(&path).unwrap_or_default();
            let lines: Vec<String> = text.lines().map(str::to_owned).collect();
            if lines.len() >= count {
                return lines;
            }
            assert!(
                start.elapsed() < TIMEOUT,
                "timeout: {count} lines in {name}"
            );
            thread::sleep(Duration::from_millis(10));
        }
    }

    fn stop(self) {
        self.link.stop();
    }
}

/// The command of a session request with `method`, for the session `s1`.
fn session_request(method: &str) -> Option<ModelCommand> {
    let session = || "s1".into();
    match method {
        "session/set_config_option" => Some(ModelCommand::SetOption {
            session: session(),
            option: "fast".into(),
            value: OptionValue::Boolean(true),
        }),
        "session/set_mode" => Some(ModelCommand::SetOption {
            session: session(),
            option: "mode".into(),
            value: OptionValue::Select("plan".into()),
        }),
        "session/set_title" => Some(ModelCommand::SetTitle {
            session: session(),
            title: "New".into(),
        }),
        // The close itself sends `session/close`.
        _ => None,
    }
}

// Scenario: acp-v1 > Response for a session that is not live > Prompt response after a close
fn each_session_response_after_a_close_changes_no_state() {
    let capabilities = json!({ "sessionCapabilities": { "close": {}, "title": {} } });
    let fast = json!({ "id": "fast", "name": "Fast", "type": "boolean", "currentValue": false });
    let setups = [
        (
            "session/set_config_option",
            json!({ "sessionId": "s1", "configOptions": [fast] }),
        ),
        (
            "session/set_mode",
            json!({ "sessionId": "s1", "modes": two_modes() }),
        ),
        ("session/set_title", json!({ "sessionId": "s1" })),
    ];
    for (method, setup) in setups {
        for success in [true, false] {
            let mut harness = Harness::agent(capabilities.clone());
            harness.new_session(setup.clone());
            if let Some(command) = session_request(method) {
                harness.command(command);
            }
            harness.command(ModelCommand::CloseSession("s1".into()));
            // The session leaves at the result of `session/close`.
            let close = harness.id_of("session/close");
            harness.respond(close, json!({}));
            let id = harness.id_of(method);
            let events = harness.events.len();
            let response = if success {
                json!({ "jsonrpc": "2.0", "id": id, "result": { "configOptions": [] } })
            } else {
                let error = json!({ "code": -32603, "message": "late" });
                json!({ "jsonrpc": "2.0", "id": id, "error": error })
            };
            harness.line(&response.to_string());
            let case = format!("{method}, success {success}");
            assert_eq!(harness.events.len(), events, "{case}");
            assert_eq!(harness.state.error(), None, "{case}");
            assert_eq!(harness.state.sessions().live().count(), 0, "{case}");
            assert_eq!(harness.ignored, [response.to_string()], "{case}");
        }
    }
}

// Scenario: acp-v1 > Tool call field merge > Null keeps the value
fn null_keeps_the_raw_input_and_output() {
    let mut harness = with_tool_call(json!({ "rawInput": { "cmd": "ls" }, "rawOutput": "ok" }));
    tool_update(&mut harness, json!({ "rawInput": null, "rawOutput": null }));
    let call = harness.tool("s1", "call_1");
    assert_eq!(call.raw_input.as_deref(), Some(r#"{"cmd":"ls"}"#));
    assert_eq!(call.raw_output.as_deref(), Some(r#""ok""#));
}

// Scenario: acp-v1 > History of a loaded session > Updates before the load response
fn the_response_of_one_load_ends_only_its_history() {
    let mut harness = loading();
    harness.command(ModelCommand::OpenSession {
        id: "s2".into(),
        cwd: CWD.into(),
        additional_directories: Vec::new(),
    });
    let first = harness.sent("session/load")[0]["id"].as_u64().unwrap();
    harness.respond(first, json!({}));
    let mark = harness.events.len();
    harness.update("s2", chunk("agent_message_chunk", "Old"));
    harness.update("s1", chunk("agent_message_chunk", "New"));
    // The update of `s2` is history. The update of `s1` is current.
    assert_eq!(update_times(&harness, mark), [false, true]);
    assert_eq!(harness.get("s2").last_activity, None);
}

// Scenario: acp-v1 > Session information update > Three states of the title
fn updated_at_has_three_states() {
    let stored = std::time::UNIX_EPOCH + Duration::from_secs(1_777_636_800);
    let later = std::time::UNIX_EPOCH + Duration::from_secs(1_777_640_400);
    let rows = [
        (json!({ "title": "T" }), Some(stored)),
        (json!({ "updatedAt": null }), None),
        (json!({ "updatedAt": "2026-05-01T13:00:00Z" }), Some(later)),
        (json!({ "updatedAt": "yesterday" }), Some(stored)),
    ];
    for (fields, time) in rows {
        let mut harness = Harness::session(json!({}));
        harness.update(
            "s1",
            json!({ "sessionUpdate": "session_info_update", "updatedAt": "2026-05-01T12:00:00Z" }),
        );
        let mut update = json!({ "sessionUpdate": "session_info_update" });
        for (key, value) in fields.as_object().unwrap() {
            update[key] = value.clone();
        }
        harness.update("s1", update);
        assert_eq!(harness.get("s1").last_activity, time, "{fields}");
    }
}

// Scenario: acp-v1 > Malformed list item > Plan entry without content
fn a_malformed_block_of_a_list_is_dropped_and_marked() {
    let bad = json!({ "type": "text" });
    let updates = [
        json!({ "sessionUpdate": "compaction_update", "compactionId": "c1", "summary": [text("A"), bad, text("B")] }),
        json!({ "sessionUpdate": "session_message", "messageId": "sm1", "content": [text("A"), bad, text("B")] }),
    ];
    for update in updates {
        let mut harness = Harness::session(json!({}));
        let line = session_update("s1", update.clone());
        harness.line(&line);
        let content = match &harness.get("s1").timeline.items()[0] {
            Item::Compaction(compaction) => compaction.summary.clone(),
            Item::SessionMessage(message) => message.content.clone(),
            other => panic!("an unexpected item: {other:?}"),
        };
        assert_eq!(blocks_text(&content), "AB", "{update}");
        assert_eq!(harness.ignored, [line], "{update}");
    }
}
