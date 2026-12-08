//! Wire tests for the `authentication` capability, in each ACP version.

use std::path::PathBuf;
use std::time::Instant;

use crate::common::{Machine, Output, Version};
use lott_core::action;
use lott_core::model::{ContentBlock, Item, LocalId, Message, MessageKind, PromptId, SessionId};
use lott_core::shell::{Dialog, Focus, Overlay};
use lott_core::{Event, Key, KeyCode, ModelCommand, State};
use lott_fake_agent::initialize_result;
use serde_json::{Value, json};

const CWD: &str = "/work/app";

/// Wire-level harness connecting `Machine` and `State`.
struct Harness {
    machine: Machine,
    state: State,
    lines: Vec<Value>,
}

impl Harness {
    fn with_result(version: Version, result: Value) -> Self {
        let machine = Machine::new(version, "fake-agent");
        let mut state = State::default();
        state.set_directory(PathBuf::from(CWD));
        let mut harness = Harness {
            machine,
            state,
            lines: Vec::new(),
        };
        let out = harness.machine.start();
        harness.apply(out);
        harness.respond(1, result);
        harness
    }

    fn apply(&mut self, outputs: Vec<Output>) {
        for output in outputs {
            match output {
                Output::Line(line) => {
                    self.lines
                        .push(serde_json::from_str(&line).expect("wire line is JSON"));
                }
                Output::Event(event) => {
                    self.state.update(Event::Agent(event));
                    self.flush_commands();
                }
                Output::Ignored(_) | Output::HandshakeFailed(_) => {}
            }
        }
    }

    fn flush_commands(&mut self) {
        loop {
            let cmds = self.state.take_commands();
            if cmds.is_empty() {
                break;
            }
            for cmd in cmds {
                let out = self.machine.command(cmd);
                self.apply(out);
            }
        }
    }

    fn respond(&mut self, id: u64, result: Value) {
        let line = json!({ "jsonrpc": "2.0", "id": id, "result": result }).to_string();
        let out = self.machine.receive(&line);
        self.apply(out);
    }

    fn respond_error(&mut self, id: u64, code: i64, message: &str) {
        let line = json!({
            "jsonrpc": "2.0",
            "id": id,
            "error": { "code": code, "message": message },
        })
        .to_string();
        let out = self.machine.receive(&line);
        self.apply(out);
    }

    fn sent(&self, method: &str) -> Vec<&Value> {
        self.lines
            .iter()
            .filter(|m| m.get("method").and_then(Value::as_str) == Some(method))
            .collect()
    }

    fn last(&self, method: &str) -> &Value {
        self.sent(method)
            .into_iter()
            .last()
            .unwrap_or_else(|| panic!("no {method} sent"))
    }

    fn press(&mut self, code: KeyCode) {
        self.state.update(Event::Key(Key::plain(code)));
        self.flush_commands();
    }

    fn type_text(&mut self, text: &str) {
        for ch in text.chars() {
            self.state.update(Event::Key(Key::plain(KeyCode::Char(ch))));
        }
        self.flush_commands();
    }

    fn run_action(&mut self, id: &str) {
        let act = action::action(id).expect("action exists");
        self.state.update_at(Event::Run(act), Instant::now());
        self.flush_commands();
    }
}

fn init_with_methods(methods: Value, caps: Value) -> Value {
    let mut result = initialize_result(Some("fake"), Some("Fake Agent"));
    result["authMethods"] = methods;
    result["agentCapabilities"] = caps;
    result
}

// Scenario: authentication > Auth methods of the agent > Two methods
fn initialize_auth_methods_keep_order_in_login_view(version: Version) {
    let result = init_with_methods(
        json!([
            { "id": "api-key", "name": "API key" },
            { "id": "login", "name": "Log in", "type": "terminal" }
        ]),
        json!({}),
    );
    let mut h = Harness::with_result(version, result);
    let new_id = h.last("session/new")["id"].as_u64().unwrap();
    h.respond(new_id, json!({ "sessionId": "s1" }));

    h.run_action("agent.login");
    let view = h.state.login_view().expect("login view opens");
    let ids: Vec<&str> = view.rows.iter().map(|r| r.id.as_str()).collect();
    assert_eq!(ids, ["api-key", "login"]);
}

// Scenario: authentication > Login with an agent method > User selects an agent method
fn selecting_agent_method_sends_authenticate_with_method_id(version: Version) {
    let result = init_with_methods(json!([{ "id": "api-key", "name": "API key" }]), json!({}));
    let mut h = Harness::with_result(version, result);
    let new_id = h.last("session/new")["id"].as_u64().unwrap();
    h.respond(new_id, json!({ "sessionId": "s1" }));

    h.run_action("agent.login");
    h.press(KeyCode::Enter);

    assert_eq!(
        h.last("authenticate")["params"],
        json!({ "methodId": "api-key" })
    );
    assert_eq!(
        h.state.login_view().unwrap().waiting.as_deref(),
        Some("API key")
    );
}

// Scenario: authentication > Cancel of a login request > User cancels the wait
// Scenario: authentication > Cancel of a login request > Agent confirms the cancel
fn cancelling_login_sends_cancel_request_and_ignores_32800(version: Version) {
    let result = init_with_methods(json!([{ "id": "api-key", "name": "API key" }]), json!({}));
    let mut h = Harness::with_result(version, result);
    let new_id = h.last("session/new")["id"].as_u64().unwrap();
    assert_eq!(new_id, 2);
    h.respond(new_id, json!({ "sessionId": "s1" }));

    h.run_action("agent.login");
    h.press(KeyCode::Enter);
    let auth_id = h.last("authenticate")["id"].as_u64().unwrap();
    assert_eq!(auth_id, 3);

    h.press(KeyCode::Esc);
    assert_eq!(
        h.last("$/cancel_request")["params"],
        json!({ "requestId": 3 })
    );
    let view = h.state.login_view().expect("method rows show again");
    assert_eq!(view.waiting, None);
    assert_eq!(view.rows.len(), 1);

    h.respond_error(3, -32800, "Request cancelled");
    assert_eq!(h.state.login_view().unwrap().error, None);
}

// Scenario: authentication > Login need > New session needs a login
// Scenario: authentication > Result of a login request > Login succeeds
fn authenticate_ok_closes_login_view_and_sends_session_new_again(version: Version) {
    let result = init_with_methods(json!([{ "id": "api-key", "name": "API key" }]), json!({}));
    let mut h = Harness::with_result(version, result);
    let first_new = h.last("session/new")["id"].as_u64().unwrap();
    h.respond_error(first_new, -32000, "auth required");
    assert_eq!(h.state.focus(), Focus::Overlay(Overlay::Login));

    h.press(KeyCode::Enter);
    let auth_id = h.last("authenticate")["id"].as_u64().unwrap();
    h.respond(auth_id, json!({}));

    assert!(h.state.login_view().is_none());
    assert_eq!(h.state.footer_message(), Some("Logged in"));
    assert_eq!(h.sent("session/new").len(), 2);
}

// Scenario: authentication > Result of a login request > Login fails
fn authenticate_error_keeps_view_open_and_shows_error_without_retrying(version: Version) {
    let result = init_with_methods(json!([{ "id": "api-key", "name": "API key" }]), json!({}));
    let mut h = Harness::with_result(version, result);
    let first_new = h.last("session/new")["id"].as_u64().unwrap();
    h.respond_error(first_new, -32000, "auth required");

    h.press(KeyCode::Enter);
    let auth_id = h.last("authenticate")["id"].as_u64().unwrap();
    h.respond_error(auth_id, -32603, "bad key");

    let view = h.state.login_view().expect("view stays open");
    assert_eq!(view.error.as_deref(), Some("Error -32603: bad key"));
    assert_eq!(h.sent("session/new").len(), 1);
}

// Scenario: authentication > Login need > Prompt needs a login
// Scenario: authentication > Failed action after a login > Prompt runs again
fn failed_prompt_runs_again_once_with_one_user_message(version: Version) {
    let result = init_with_methods(json!([{ "id": "api-key", "name": "API key" }]), json!({}));
    let mut h = Harness::with_result(version, result);
    let new_id = h.last("session/new")["id"].as_u64().unwrap();
    h.respond(new_id, json!({ "sessionId": "s1" }));

    h.type_text("fix the test");
    h.press(KeyCode::Enter);
    let prompt_id = h.last("session/prompt")["id"].as_u64().unwrap();
    h.respond_error(prompt_id, -32000, "login required");
    assert_eq!(h.state.focus(), Focus::Overlay(Overlay::Login));

    h.press(KeyCode::Enter);
    let auth_id = h.last("authenticate")["id"].as_u64().unwrap();
    h.respond(auth_id, json!({}));

    let prompts = h.sent("session/prompt");
    assert_eq!(prompts.len(), 2);
    assert_eq!(
        prompts[1]["params"]["prompt"],
        json!([{ "type": "text", "text": "fix the test" }])
    );
    let user_msgs: Vec<_> = h
        .state
        .visible()
        .unwrap()
        .timeline
        .items()
        .iter()
        .filter(|item| {
            matches!(
                item,
                Item::Message(Message {
                    kind: MessageKind::User,
                    ..
                })
            )
        })
        .collect();
    assert_eq!(user_msgs.len(), 1);
}

// Scenario: authentication > Second login need for the same action > Agent refuses again
// Scenario: authentication > Second login need for the same action > New action of the user
fn second_32000_on_retried_prompt_writes_note_and_new_prompt_reopens_view(version: Version) {
    let result = init_with_methods(json!([{ "id": "api-key", "name": "API key" }]), json!({}));
    let mut h = Harness::with_result(version, result);
    let new_id = h.last("session/new")["id"].as_u64().unwrap();
    h.respond(new_id, json!({ "sessionId": "s1" }));

    // First prompt fails with -32000 -> login succeeds -> prompt retried.
    h.type_text("fix the test");
    h.press(KeyCode::Enter);
    let p1 = h.last("session/prompt")["id"].as_u64().unwrap();
    h.respond_error(p1, -32000, "login required");
    h.press(KeyCode::Enter);
    let auth_id = h.last("authenticate")["id"].as_u64().unwrap();
    h.respond(auth_id, json!({}));

    // Retried prompt also gets -32000 -> no login view, note written.
    let p2 = h.last("session/prompt")["id"].as_u64().unwrap();
    h.respond_error(p2, -32000, "still need login");
    assert!(h.state.login_view().is_none());
    let has_note = h.state.visible().unwrap().timeline.items().iter().any(
        |item| matches!(item, Item::Note(note) if note.text == "The agent still needs a login"),
    );
    assert!(has_note);

    // New prompt from the user fails with -32000 -> login view opens again!
    h.type_text("second prompt");
    h.press(KeyCode::Enter);
    let p3 = h.last("session/prompt")["id"].as_u64().unwrap();
    h.respond_error(p3, -32000, "login required");
    assert_eq!(h.state.focus(), Focus::Overlay(Overlay::Login));
}

// Scenario: authentication > Logout > User logs out
// Only v1: the scenario names `logout` and a v1 logout capability. In v2, `agent.logout` needs
// one or more `authMethods`, and `lott` sends `auth/logout` (acp-v2 > Auth of version 2).
#[test]
fn logout_sends_empty_params_and_shows_logged_out() {
    let result = init_with_methods(json!([]), json!({ "auth": { "logout": {} } }));
    let mut h = Harness::with_result(Version::V1, result);
    let new_id = h.last("session/new")["id"].as_u64().unwrap();
    h.respond(new_id, json!({ "sessionId": "s1" }));

    h.run_action("agent.logout");
    assert_eq!(h.state.focus(), Focus::Dialog(Dialog::Logout));
    h.press(KeyCode::Char('y'));

    assert_eq!(h.last("logout")["params"], json!({}));
    let logout_id = h.last("logout")["id"].as_u64().unwrap();
    h.respond(logout_id, json!({}));

    assert_eq!(h.state.footer_message(), Some("Logged out"));
    assert_eq!(h.state.sessions().live().count(), 1);
}

// Scenario: authentication > Logout > Logout fails
// Scenario: transcript > Note of a request error > Error with no session
// Only v1: the scenario names `logout`. In v2, `agent.logout` needs one or more `authMethods`,
// and `lott` sends `auth/logout` (acp-v2 > Auth of version 2).
#[test]
fn logout_error_shows_formatted_error_in_footer() {
    let result = init_with_methods(json!([]), json!({ "auth": { "logout": {} } }));
    let mut h = Harness::with_result(Version::V1, result);
    let new_id = h.last("session/new")["id"].as_u64().unwrap();
    h.respond(new_id, json!({ "sessionId": "s1" }));

    h.run_action("agent.logout");
    h.press(KeyCode::Enter);
    let logout_id = h.last("logout")["id"].as_u64().unwrap();
    h.respond_error(logout_id, -32603, "busy");

    assert_eq!(h.state.footer_message(), Some("Error -32603: busy"));
    // No timeline gets a note.
    assert!(
        h.state
            .visible()
            .unwrap()
            .timeline
            .items()
            .iter()
            .all(|item| !matches!(item, lott_core::model::Item::Note(_)))
    );
}

// Scenario: authentication > Login need > Second error while the view is open
fn second_32000_from_session_list_keeps_session_new_as_failed_action(version: Version) {
    let result = init_with_methods(
        json!([{ "id": "api-key", "name": "API key" }]),
        json!({ "sessionCapabilities": { "list": {} } }),
    );
    let mut h = Harness::with_result(version, result);
    let new_id = h.last("session/new")["id"].as_u64().unwrap();
    h.respond_error(new_id, -32000, "auth required");
    assert_eq!(h.state.focus(), Focus::Overlay(Overlay::Login));

    // Send a session/list request and fail it with -32000 while login view is open.
    let out = h.machine.command(ModelCommand::ListSessions {
        cwd: None,
        cursor: None,
        archived: false,
    });
    h.apply(out);
    let list_id = h.last("session/list")["id"].as_u64().unwrap();
    h.respond_error(list_id, -32000, "auth required");

    h.press(KeyCode::Enter);
    let auth_id = h.last("authenticate")["id"].as_u64().unwrap();
    h.respond(auth_id, json!({}));

    assert_eq!(h.sent("session/new").len(), 2);
    assert_eq!(h.sent("session/list").len(), 1);
    let _ = LocalId(1);
}

// Only v1: v2 sends `session/prompt` in each activity, so the machine does not hold the
// second prompt (acp-v2 > Prompt request of version 2).
#[test]
fn held_prompt_stays_unsent_when_active_prompt_gets_32000_and_runs_after_login() {
    let result = init_with_methods(json!([{ "id": "api-key", "name": "API key" }]), json!({}));
    let mut h = Harness::with_result(Version::V1, result);
    let new_id = h.last("session/new")["id"].as_u64().unwrap();
    h.respond(new_id, json!({ "sessionId": "s1" }));

    // Prompt 1 starts running; Prompt 2 is queued/held behind it.
    let out = h.machine.command(ModelCommand::Prompt {
        session: SessionId::from("s1"),
        prompt: PromptId(1),
        content: vec![ContentBlock::Text("first prompt".into())],
    });
    h.apply(out);
    let out = h.machine.command(ModelCommand::Prompt {
        session: SessionId::from("s1"),
        prompt: PromptId(2),
        content: vec![ContentBlock::Text("held prompt".into())],
    });
    h.apply(out);
    assert_eq!(h.sent("session/prompt").len(), 1);

    // Prompt 1 fails with -32000: login view opens, and Prompt 2 MUST NOT be sent.
    let p1_id = h.last("session/prompt")["id"].as_u64().unwrap();
    h.respond_error(p1_id, -32000, "login required");
    assert_eq!(h.state.focus(), Focus::Overlay(Overlay::Login));
    assert_eq!(h.sent("session/prompt").len(), 1);

    // Authenticate succeeds: Prompt 1 retries FIRST, then Prompt 2 sends after Prompt 1 ends.
    h.press(KeyCode::Enter);
    let auth_id = h.last("authenticate")["id"].as_u64().unwrap();
    h.respond(auth_id, json!({}));

    let prompts = h.sent("session/prompt");
    assert_eq!(prompts.len(), 2);
    assert_eq!(
        prompts[1]["params"]["prompt"],
        json!([{ "type": "text", "text": "first prompt" }])
    );

    let retry_id = prompts[1]["id"].as_u64().unwrap();
    h.respond(retry_id, json!({ "stopReason": "end_turn" }));

    let prompts = h.sent("session/prompt");
    assert_eq!(prompts.len(), 3);
    assert_eq!(
        prompts[2]["params"]["prompt"],
        json!([{ "type": "text", "text": "held prompt" }])
    );
}

// Only v1: the test uses the v1 steering extension `_session/steering`.
#[test]
fn held_prompt_stays_unsent_when_steering_gets_32000_until_login_ends() {
    let mut result = init_with_methods(json!([{ "id": "api-key", "name": "API key" }]), json!({}));
    result["_meta"] = json!({ "steering": { "supported": true } });
    let mut h = Harness::with_result(Version::V1, result);
    let new_id = h.last("session/new")["id"].as_u64().unwrap();
    h.respond(new_id, json!({ "sessionId": "s1" }));

    // Prompt 1 is running, Prompt 2 is held, Prompt 3 steers via _session/steering.
    let out = h.machine.command(ModelCommand::Prompt {
        session: SessionId::from("s1"),
        prompt: PromptId(1),
        content: vec![ContentBlock::Text("running".into())],
    });
    h.apply(out);
    let out = h.machine.command(ModelCommand::Prompt {
        session: SessionId::from("s1"),
        prompt: PromptId(2),
        content: vec![ContentBlock::Text("held prompt".into())],
    });
    h.apply(out);
    let out = h.machine.command(ModelCommand::SendNow {
        session: SessionId::from("s1"),
        prompt: PromptId(3),
        content: vec![ContentBlock::Text("steer now".into())],
    });
    h.apply(out);
    assert_eq!(h.sent("session/prompt").len(), 1);
    let steer_id = h.last("_session/steering")["id"].as_u64().unwrap();

    // Steering fails with -32000: login opens, held prompt stays unsent even if
    // the active turn also completes while the login view is open.
    h.respond_error(steer_id, -32000, "login required");
    assert_eq!(h.state.focus(), Focus::Overlay(Overlay::Login));
    assert_eq!(h.sent("session/prompt").len(), 1);

    let p1_id = h.last("session/prompt")["id"].as_u64().unwrap();
    h.respond(p1_id, json!({ "stopReason": "end_turn" }));
    assert_eq!(h.sent("session/prompt").len(), 1);

    // After login succeeds, the retried steer prompt runs first, then the held prompt.
    h.press(KeyCode::Enter);
    let auth_id = h.last("authenticate")["id"].as_u64().unwrap();
    h.respond(auth_id, json!({}));

    let prompts = h.sent("session/prompt");
    assert_eq!(prompts.len(), 2);
    assert_eq!(
        prompts[1]["params"]["prompt"],
        json!([{ "type": "text", "text": "steer now" }])
    );

    let steer_retry_id = prompts[1]["id"].as_u64().unwrap();
    h.respond(steer_retry_id, json!({ "stopReason": "end_turn" }));

    let prompts = h.sent("session/prompt");
    assert_eq!(prompts.len(), 3);
    assert_eq!(
        prompts[2]["params"]["prompt"],
        json!([{ "type": "text", "text": "held prompt" }])
    );
}

// Only v1: v2 sends `session/prompt` in each activity, so the machine does not hold the
// second prompt (acp-v2 > Prompt request of version 2).
#[test]
fn held_prompt_stays_unsent_when_manual_login_opens_before_turn_completes() {
    let result = init_with_methods(json!([{ "id": "api-key", "name": "API key" }]), json!({}));
    let mut h = Harness::with_result(Version::V1, result);
    let new_id = h.last("session/new")["id"].as_u64().unwrap();
    h.respond(new_id, json!({ "sessionId": "s1" }));

    // Prompt 1 is running; Prompt 2 is held behind it.
    let out = h.machine.command(ModelCommand::Prompt {
        session: SessionId::from("s1"),
        prompt: PromptId(1),
        content: vec![ContentBlock::Text("running".into())],
    });
    h.apply(out);
    let out = h.machine.command(ModelCommand::Prompt {
        session: SessionId::from("s1"),
        prompt: PromptId(2),
        content: vec![ContentBlock::Text("held during login".into())],
    });
    h.apply(out);
    assert_eq!(h.sent("session/prompt").len(), 1);

    // User opens /login before Prompt 1 finishes.
    h.run_action("agent.login");
    assert_eq!(h.state.focus(), Focus::Overlay(Overlay::Login));

    // Prompt 1 completes before method selection: Prompt 2 MUST stay unsent.
    let p1_id = h.last("session/prompt")["id"].as_u64().unwrap();
    h.respond(p1_id, json!({ "stopReason": "end_turn" }));
    assert_eq!(h.sent("session/prompt").len(), 1);

    // Closing /login with Esc ends the login lifecycle and releases Prompt 2.
    h.press(KeyCode::Esc);
    assert!(h.state.login_view().is_none());
    let prompts = h.sent("session/prompt");
    assert_eq!(prompts.len(), 2);
    assert_eq!(
        prompts[1]["params"]["prompt"],
        json!([{ "type": "text", "text": "held during login" }])
    );
}

fn queued_prompt_of_the_state_stays_unsent_when_turn_ends_during_login(version: Version) {
    let result = init_with_methods(json!([{ "id": "api-key", "name": "API key" }]), json!({}));
    let mut h = Harness::with_result(version, result);
    let new_id = h.last("session/new")["id"].as_u64().unwrap();
    h.respond(new_id, json!({ "sessionId": "s1" }));

    // The user sends one prompt, then queues a second one behind it.
    h.type_text("running");
    h.press(KeyCode::Enter);
    assert_eq!(h.sent("session/prompt").len(), 1);
    h.type_text("queued");
    h.press(KeyCode::Enter);
    assert_eq!(h.state.visible().unwrap().queue.len(), 1);

    // The user opens /login, and the turn then ends normally.
    h.run_action("agent.login");
    let p1_id = h.last("session/prompt")["id"].as_u64().unwrap();
    h.respond(p1_id, json!({ "stopReason": "end_turn" }));
    h.flush_commands();
    assert_eq!(h.sent("session/prompt").len(), 1);
    assert_eq!(h.state.visible().unwrap().queue.len(), 1);

    // The login ends: the queued prompt goes out.
    h.press(KeyCode::Esc);
    let prompts = h.sent("session/prompt");
    assert_eq!(prompts.len(), 2);
    assert_eq!(
        prompts[1]["params"]["prompt"],
        json!([{ "type": "text", "text": "queued" }])
    );
    assert_eq!(h.state.visible().unwrap().queue.len(), 0);
}

// Only v1: v2 sends `session/prompt` in each activity, so the machine does not hold the
// second prompt (acp-v2 > Prompt request of version 2).
#[test]
fn held_prompt_stays_unsent_across_manual_login_method_selection_and_auth() {
    let result = init_with_methods(
        json!([
            { "id": "api-key", "name": "API key" },
            { "id": "term", "name": "Terminal", "type": "terminal", "args": ["--login"] }
        ]),
        json!({}),
    );
    let mut h = Harness::with_result(Version::V1, result);
    let new_id = h.last("session/new")["id"].as_u64().unwrap();
    h.respond(new_id, json!({ "sessionId": "s1" }));

    let out = h.machine.command(ModelCommand::Prompt {
        session: SessionId::from("s1"),
        prompt: PromptId(1),
        content: vec![ContentBlock::Text("running".into())],
    });
    h.apply(out);
    let out = h.machine.command(ModelCommand::Prompt {
        session: SessionId::from("s1"),
        prompt: PromptId(2),
        content: vec![ContentBlock::Text("queued after auth".into())],
    });
    h.apply(out);
    assert_eq!(h.sent("session/prompt").len(), 1);

    // Open /login, move to terminal method to open confirm dialog, then go back.
    h.run_action("agent.login");
    h.press(KeyCode::Down);
    h.press(KeyCode::Enter);
    assert!(h.state.login_confirm().is_some());

    // Prompt 1 completes while confirmation dialog is open: Prompt 2 MUST stay unsent.
    let p1_id = h.last("session/prompt")["id"].as_u64().unwrap();
    h.respond(p1_id, json!({ "stopReason": "end_turn" }));
    assert_eq!(h.sent("session/prompt").len(), 1);

    // Go back to login view, select API key, fail once, then succeed:
    // Prompt 2 MUST stay unsent until login succeeds.
    h.press(KeyCode::Esc);
    h.press(KeyCode::Up);
    h.press(KeyCode::Enter);
    let auth_id = h.last("authenticate")["id"].as_u64().unwrap();
    h.respond_error(auth_id, -32603, "try again");
    assert_eq!(h.sent("session/prompt").len(), 1);

    h.press(KeyCode::Enter);
    let auth_id = h.last("authenticate")["id"].as_u64().unwrap();
    h.respond(auth_id, json!({}));

    let prompts = h.sent("session/prompt");
    assert_eq!(prompts.len(), 2);
    assert_eq!(
        prompts[1]["params"]["prompt"],
        json!([{ "type": "text", "text": "queued after auth" }])
    );
}

in_both_versions!(
    initialize_auth_methods_keep_order_in_login_view,
    selecting_agent_method_sends_authenticate_with_method_id,
    cancelling_login_sends_cancel_request_and_ignores_32800,
    authenticate_ok_closes_login_view_and_sends_session_new_again,
    authenticate_error_keeps_view_open_and_shows_error_without_retrying,
    failed_prompt_runs_again_once_with_one_user_message,
    second_32000_on_retried_prompt_writes_note_and_new_prompt_reopens_view,
    second_32000_from_session_list_keeps_session_new_as_failed_action,
    queued_prompt_of_the_state_stays_unsent_when_turn_ends_during_login,
);
