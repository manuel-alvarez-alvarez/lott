//! The `prompt-turn` capability on the whole path: the state of `lott-core`
//! sends the commands, the machine of each version answers with lines and
//! events, and the state applies them. This test plays the part of the
//! terminal loop.

use crate::common::{Machine, Output, Version};
use lott_core::model::{Activity, ContentBlock, Item, MessageKind, NoteKind, Session};
use lott_core::{Event, Key, KeyCode, State, action};
use lott_fake_agent::{initialize_result, permission_request, session_update};
use serde_json::{Value, json};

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

struct Loop {
    machine: Machine,
    state: State,
    /// Each message that `lott` sent, in order.
    lines: Vec<Value>,
}

impl Loop {
    /// A connected agent with the idle session `s1`.
    fn new(version: Version) -> Self {
        Self::with_result(version, initialize_result(Some("fake"), None))
    }

    /// A connected agent with steering support and the idle session `s1`.
    fn with_steering() -> Self {
        let mut result = initialize_result(Some("fake"), None);
        result["_meta"] = json!({ "steering": { "supported": true } });
        Self::with_result(Version::V1, result)
    }

    fn with_result(version: Version, init: Value) -> Self {
        let mut machine = Machine::new(version, "fake-agent");
        let start = machine.start();
        let mut this = Loop {
            machine,
            state: State::default(),
            lines: Vec::new(),
        };
        this.absorb(start);
        this.state.set_directory("/work/app".into());
        this.respond(1, init);
        let id = this.id_of("session/new");
        this.respond(id, json!({ "sessionId": "s1" }));
        this
    }

    /// A connected agent whose `session/new` request has not been answered yet.
    fn starting(version: Version) -> Self {
        let mut machine = Machine::new(version, "fake-agent");
        let start = machine.start();
        let mut this = Loop {
            machine,
            state: State::default(),
            lines: Vec::new(),
        };
        this.absorb(start);
        this.state.set_directory("/work/app".into());
        this.respond(1, initialize_result(Some("fake"), None));
        this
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
        self.pump();
    }

    /// Send each command of the state to the machine.
    fn pump(&mut self) {
        for command in self.state.take_commands() {
            let outputs = self.machine.command(command);
            self.absorb(outputs);
        }
    }

    fn line(&mut self, line: &str) {
        let outputs = self.machine.receive(line);
        self.absorb(outputs);
        // The wire items of the line reach the state as log entries.
        for item in self.machine.take_wire() {
            if let Some(entry) = lott_core::diagnostics::LogEntry::from_wire_item(&item) {
                self.state
                    .update(Event::Agent(lott_core::AgentEvent::LogEntry(Box::new(
                        entry,
                    ))));
            }
        }
    }

    fn respond(&mut self, id: u64, result: Value) {
        self.line(&json!({ "jsonrpc": "2.0", "id": id, "result": result }).to_string());
    }

    fn respond_error(&mut self, id: u64, code: i64, message: &str) {
        let error = json!({ "code": code, "message": message });
        self.line(&json!({ "jsonrpc": "2.0", "id": id, "error": error }).to_string());
    }

    fn key(&mut self, name: &str) {
        self.state
            .update(Event::Key(Key::parse(name).expect("a key name")));
        self.pump();
    }

    fn send(&mut self, text: &str) {
        self.type_text(text);
        self.key("enter");
    }

    fn type_text(&mut self, text: &str) {
        for c in text.chars() {
            self.state.update(Event::Key(Key::plain(KeyCode::Char(c))));
        }
    }

    fn run_action(&mut self, id: &str) {
        self.state
            .update(Event::Run(action::action(id).expect("action exists")));
        self.pump();
    }

    fn last(&self, method: &str) -> &Value {
        self.lines
            .iter()
            .rev()
            .find(|line| line["method"] == method)
            .unwrap_or_else(|| panic!("no {method} was sent"))
    }

    fn id_of(&self, method: &str) -> u64 {
        self.last(method)["id"]
            .as_u64()
            .expect("a request has an ID")
    }

    fn count(&self, method: &str) -> usize {
        self.lines
            .iter()
            .filter(|line| line["method"] == method)
            .count()
    }

    fn session(&self) -> &Session {
        self.state.sessions().get(&"s1".into()).expect("s1 exists")
    }

    /// The text of each note of the timeline, with its kind.
    fn notes(&self) -> Vec<(NoteKind, String)> {
        self.session()
            .timeline
            .items()
            .iter()
            .filter_map(|item| match item {
                Item::Note(note) => Some((note.kind, note.text.clone())),
                _ => None,
            })
            .collect()
    }
}

// Scenario: prompt-turn > Submit in an idle session > Send a prompt
fn enter_sends_session_prompt_and_adds_the_user_message(version: Version) {
    let mut run = Loop::new(version);

    run.send("fix the test");

    let request = run.last("session/prompt");
    assert_eq!(request["params"]["sessionId"], "s1");
    assert_eq!(
        request["params"]["prompt"],
        json!([{ "type": "text", "text": "fix the test" }])
    );
    match run.session().timeline.items().last() {
        Some(Item::Message(message)) => {
            assert_eq!(message.kind, MessageKind::User);
            assert_eq!(
                message.content,
                [lott_core::model::ContentBlock::Text("fix the test".into())]
            );
        }
        other => panic!("the last item is the user message: {other:?}"),
    }
    assert_eq!(run.state.draft(), "");
    assert_eq!(run.session().activity(), Activity::Running);
}

// Scenario: prompt-turn > Note at the turn end > Error on the prompt request in v1
// Only v1: the scenario is the v1 rule ("in v1"). In v2 an error on `session/prompt` means
// that the agent did not take the prompt (acp-v2 > Prompt that the agent does not take).
#[test]
fn an_error_response_writes_the_error_note_and_the_session_is_idle() {
    let mut run = Loop::new(Version::V1);
    run.send("fix it");
    let id = run.id_of("session/prompt");

    run.respond_error(id, -32603, "boom");

    assert_eq!(
        run.notes(),
        [(NoteKind::Error, "Error -32603: boom · 0s".to_owned())]
    );
    assert_eq!(run.session().activity(), Activity::Idle);
}

fn the_error_note_is_the_last_item_after_an_error_response(version: Version) {
    let mut run = Loop::new(version);
    run.send("fix it");
    let id = run.id_of("session/prompt");

    run.respond_error(id, -32603, "boom");

    match run.session().timeline.items().last() {
        Some(Item::Note(note)) => assert_eq!(note.text, "Error -32603: boom · 0s"),
        other => panic!("the last item is the error note: {other:?}"),
    }
}

// Scenario: prompt-turn > Prompt that the agent did not take > Error in v1
// Only v1: the scenario names a v1 agent. acp-v2 > Prompt that the agent does not take gives
// the v2 rule.
#[test]
fn a_v1_error_gives_one_note_and_no_mark_on_the_message() {
    let mut run = Loop::new(Version::V1);
    run.send("fix it");
    let id = run.id_of("session/prompt");

    run.respond_error(id, -32603, "boom");

    assert_eq!(run.notes().len(), 1);
    assert_eq!(run.notes()[0].1, "Error -32603: boom · 0s");
    // The user message holds the prompt and has no `not sent` mark.
    let messages: Vec<_> = run
        .session()
        .timeline
        .items()
        .iter()
        .filter_map(|item| match item {
            Item::Message(message) => Some(message),
            _ => None,
        })
        .collect();
    assert_eq!(messages.len(), 1);
    assert_eq!(
        messages[0].content,
        [lott_core::model::ContentBlock::Text("fix it".into())]
    );
}

// Scenario: prompt-turn > Time and tokens of the turn end row > Summary with token use
fn the_usage_of_the_response_is_in_the_summary(version: Version) {
    let mut run = Loop::new(version);
    run.send("go");
    let id = run.id_of("session/prompt");

    run.respond(
        id,
        json!({
            "stopReason": "end_turn",
            "usage": { "inputTokens": 12345, "outputTokens": 950, "totalTokens": 13295 }
        }),
    );

    let last = run.notes().pop().expect("a note");
    assert_eq!(last.0, NoteKind::Summary);
    assert!(
        last.1.ends_with(" · 12.3k in · 950 out"),
        "the summary has the token use: {}",
        last.1
    );
}

// Scenario: prompt-turn > Refusal in v1 > Refused prompt in v1
// Only v1: the scenario names the v1 response. In v2, `lott` does not change these items
// (prompt-turn > Refusal in v1, and the scenario Refused prompt in v2).
#[test]
fn a_refused_v1_turn_dims_its_user_message_and_the_items_after_it() {
    let mut run = Loop::new(Version::V1);
    run.send("do it");
    run.line(&session_update(
        "s1",
        json!({
            "sessionUpdate": "agent_message_chunk",
            "content": { "type": "text", "text": "I cannot" }
        }),
    ));
    let id = run.id_of("session/prompt");

    run.respond(id, json!({ "stopReason": "refusal" }));

    let session = run.session();
    let items = session.timeline.items();
    assert!(matches!(&items[0], Item::Message(m) if m.kind == MessageKind::User));
    assert!(matches!(&items[1], Item::Message(m) if m.kind == MessageKind::Agent));
    assert!(session.is_dimmed(0), "the user message is dim");
    assert!(session.is_dimmed(1), "the agent message is dim");
    assert!(
        run.notes()
            .contains(&(NoteKind::Warning, "The agent refused · 0s".to_owned()))
    );
}

// Scenario: prompt-turn > Interrupt layers > Busy session
fn esc_in_a_busy_session_writes_session_cancel(version: Version) {
    let mut run = Loop::new(version);
    run.send("go");
    assert_eq!(run.count("session/cancel"), 0);

    run.key("esc");

    let cancel = run.last("session/cancel");
    assert_eq!(cancel["params"]["sessionId"], "s1");
    assert!(
        cancel.get("id").is_none(),
        "session/cancel is a notification"
    );
}

// Scenario: prompt-turn > Interrupt layers > Idle session
fn esc_in_an_idle_session_writes_nothing(version: Version) {
    let mut run = Loop::new(version);
    let before = run.lines.len();

    run.key("esc");

    assert_eq!(run.lines.len(), before);
}

// Scenario: prompt-turn > Second interrupt > Two interrupts
fn two_escapes_write_one_cancel(version: Version) {
    let mut run = Loop::new(version);
    run.send("go");

    run.key("esc");
    run.key("esc");

    assert_eq!(run.count("session/cancel"), 1);
}

// Scenario: prompt-turn > Interrupt of a turn > Permission request at the interrupt
fn an_interrupt_gives_the_waiting_permission_request_the_cancelled_outcome(version: Version) {
    let mut run = Loop::new(version);
    run.send("go");
    let call = json!({ "toolCallId": "call_1", "title": "Edit main.rs" });
    let options = json!([{ "optionId": "yes", "name": "Yes", "kind": "allow_once" }]);
    run.line(&permission_request(5, "s1", call, options));
    assert!(!run.session().requests.is_empty());

    run.key("esc");

    assert!(run.session().requests.is_empty(), "the dialog closes");
    let response = run
        .lines
        .iter()
        .find(|line| line["id"] == 5 && line.get("method").is_none())
        .expect("the request got a response");
    assert_eq!(
        response["result"],
        json!({ "outcome": { "outcome": "cancelled" } })
    );
}

// Only v1: the test uses the v1 steering extension `_session/steering`.
#[test]
fn steering_method_not_found_updates_the_state_hint_and_falls_back() {
    let mut run = Loop::with_steering();
    run.send("first");
    assert_eq!(
        run.state
            .send_now_hint()
            .map(|hint| hint.to_string())
            .as_deref(),
        Some("Ctrl+X steer")
    );
    for c in "now".chars() {
        run.state.update(Event::Key(Key::plain(KeyCode::Char(c))));
    }
    run.key("ctrl+x");
    let steering = run.id_of("_session/steering");

    run.respond_error(steering, -32601, "Method not found");

    assert_eq!(
        run.state
            .send_now_hint()
            .map(|hint| hint.to_string())
            .as_deref(),
        Some("Ctrl+X interrupt and send")
    );
    assert_eq!(run.count("session/cancel"), 1);
    let first = run.id_of("session/prompt");
    run.respond(first, json!({ "stopReason": "cancelled" }));
    assert_eq!(run.count("session/prompt"), 2);
    assert_eq!(
        run.last("session/prompt")["params"]["prompt"],
        json!([{ "type": "text", "text": "now" }])
    );
}

// Scenario: prompt-turn > Prompt for a session that is not ready > Prompt while the session starts
// Scenario: prompt-turn > Prompt for a session that is not ready > Session becomes ready
fn a_prompt_queued_while_starting_sends_when_session_new_answers(version: Version) {
    let mut run = Loop::starting(version);
    let new_id = run.id_of("session/new");

    run.send("hello");

    assert_eq!(run.count("session/prompt"), 0);
    assert_eq!(queue_lines(&run.state), ["hello | queued · Alt+Up edit"]);

    run.respond(new_id, json!({ "sessionId": "s1" }));

    assert_eq!(run.count("session/prompt"), 1);
    let request = run.last("session/prompt");
    assert_eq!(request["params"]["sessionId"], "s1");
    assert_eq!(
        request["params"]["prompt"],
        json!([{ "type": "text", "text": "hello" }])
    );
    assert!(run.session().queue.is_empty());
}

// Scenario: prompt-turn > Queue after a normal end > Turn ends with a queue
fn a_normal_end_writes_done_in_before_the_next_queued_user_message(version: Version) {
    let mut run = Loop::new(version);
    run.send("first");
    let first_id = run.id_of("session/prompt");
    run.send("a");
    run.send("b");
    assert_eq!(run.count("session/prompt"), 1);

    run.respond(first_id, json!({ "stopReason": "end_turn" }));

    assert_eq!(run.count("session/prompt"), 2);
    assert_eq!(
        run.last("session/prompt")["params"]["prompt"],
        json!([{ "type": "text", "text": "a" }])
    );
    assert_eq!(queue_lines(&run.state), ["b | queued · Alt+Up edit"]);
    let items = run.session().timeline.items();
    let done_pos = items
        .iter()
        .position(|item| matches!(item, Item::Note(note) if note.text.starts_with("Done in")))
        .expect("Done in note");
    let next_user_pos = items
        .iter()
        .rposition(|item| {
            matches!(
                item,
                Item::Message(msg)
                    if msg.kind == MessageKind::User
                        && msg.content == [ContentBlock::Text("a".into())]
            )
        })
        .expect("queued user message");
    assert!(
        done_pos < next_user_pos,
        "Done in must come before user message `a`"
    );
}

// Scenario: prompt-turn > Queue after a normal end > Session that is not visible
fn a_hidden_session_sends_its_queued_prompt_on_end_turn(version: Version) {
    let mut run = Loop::new(version);
    run.send("first");
    let first_id = run.id_of("session/prompt");
    run.send("a");
    run.run_action("session.new");
    let second_session = run.id_of("session/new");
    run.respond(second_session, json!({ "sessionId": "s2" }));
    assert_eq!(run.state.visible().unwrap().id.0, "s2");

    run.respond(first_id, json!({ "stopReason": "end_turn" }));

    assert_eq!(run.count("session/prompt"), 2);
    let sent = run.last("session/prompt");
    assert_eq!(sent["params"]["sessionId"], "s1");
    assert_eq!(
        sent["params"]["prompt"],
        json!([{ "type": "text", "text": "a" }])
    );
}

// Scenario: prompt-turn > Paused queue > Turn ends with an interrupt
// Scenario: prompt-turn > Continue a paused queue > Send the first queued prompt
fn a_cancelled_turn_pauses_the_queue_and_ctrl_x_resumes_it(version: Version) {
    let mut run = Loop::new(version);
    run.send("first");
    let first_id = run.id_of("session/prompt");
    run.send("a");
    run.send("b");

    run.respond(first_id, json!({ "stopReason": "cancelled" }));

    assert_eq!(run.count("session/prompt"), 1);
    assert_eq!(
        queue_lines(&run.state),
        [
            "Queue paused | Ctrl+X send",
            "a | queued",
            "b | queued · Alt+Up edit"
        ]
    );

    run.key("ctrl+x");
    assert_eq!(run.count("session/prompt"), 2);
    assert_eq!(
        run.last("session/prompt")["params"]["prompt"],
        json!([{ "type": "text", "text": "a" }])
    );
    let second_id = run.id_of("session/prompt");
    run.respond(second_id, json!({ "stopReason": "end_turn" }));

    assert_eq!(run.count("session/prompt"), 3);
    assert_eq!(
        run.last("session/prompt")["params"]["prompt"],
        json!([{ "type": "text", "text": "b" }])
    );
}

// Scenario: prompt-turn > Paused queue > Turn ends with an error
// Scenario: prompt-turn > Continue a paused queue > New prompt goes first
fn an_error_pauses_the_queue_and_enter_with_a_new_draft_goes_first(version: Version) {
    let mut run = Loop::new(version);
    run.send("work");
    let first_id = run.id_of("session/prompt");
    run.send("a");

    run.respond_error(first_id, -32603, "boom");

    assert_eq!(run.count("session/prompt"), 1);
    assert_eq!(
        queue_lines(&run.state),
        ["Queue paused | Ctrl+X send", "a | queued · Alt+Up edit"]
    );

    run.send("first");
    assert_eq!(run.count("session/prompt"), 2);
    assert_eq!(
        run.last("session/prompt")["params"]["prompt"],
        json!([{ "type": "text", "text": "first" }])
    );
    let second_id = run.id_of("session/prompt");
    run.respond(second_id, json!({ "stopReason": "end_turn" }));

    assert_eq!(run.count("session/prompt"), 3);
    assert_eq!(
        run.last("session/prompt")["params"]["prompt"],
        json!([{ "type": "text", "text": "a" }])
    );
}

// Scenario: prompt-turn > Send now > Agent with steering
// Scenario: prompt-turn > Prompt that waits for the agent > Agent has not answered
// Scenario: prompt-turn > Prompt that waits for the agent > Agent takes a steered prompt
// Only v1: the test uses the v1 steering extension `_session/steering`.
#[test]
fn steering_shows_sending_until_injected_then_joins_the_timeline() {
    let mut run = Loop::with_steering();
    run.send("first");
    run.type_text("use the other file");

    run.key("ctrl+x");

    assert_eq!(run.count("session/cancel"), 0);
    let steering = run.last("_session/steering");
    assert_eq!(steering["params"]["sessionId"], "s1");
    assert_eq!(
        steering["params"]["prompt"],
        json!([{ "type": "text", "text": "use the other file" }])
    );
    assert_eq!(queue_lines(&run.state), ["use the other file | sending"]);
    assert!(!run.session().timeline.items().iter().any(|item| {
        matches!(
            item,
            Item::Message(msg)
                if msg.kind == MessageKind::User
                    && msg.content == [ContentBlock::Text("use the other file".into())]
        )
    }));

    let steering_id = run.id_of("_session/steering");
    run.respond(steering_id, json!({ "outcome": "injected" }));

    assert!(queue_lines(&run.state).is_empty());
    match run.session().timeline.items().last() {
        Some(Item::Message(msg)) => {
            assert_eq!(msg.kind, MessageKind::User);
            assert_eq!(
                msg.content,
                [ContentBlock::Text("use the other file".into())]
            );
        }
        other => panic!("last item is steered user message: {other:?}"),
    }
}

// Scenario: prompt-turn > Prompt that waits for the agent > Agent refuses the prompt
// Only v1: the test uses the v1 steering extension `_session/steering`.
#[test]
fn a_refused_steering_request_returns_to_the_front_of_the_queue_with_a_footer_message() {
    let mut run = Loop::with_steering();
    run.send("first");
    run.send("later");
    run.type_text("use the other file");
    run.key("ctrl+x");
    let steering_id = run.id_of("_session/steering");

    run.respond_error(steering_id, -32603, "boom");

    assert_eq!(
        queue_lines(&run.state),
        [
            "use the other file | queued",
            "later | queued · Alt+Up edit"
        ]
    );
    assert_eq!(
        run.state.footer_message(),
        Some("The agent did not take the message")
    );
}

// Scenario: prompt-turn > Send now with an interrupt > Interrupt and send
// Scenario: prompt-turn > Send now with an interrupt > Turn ends after the interrupt
// Only v1: the scenario names a v1 agent. In v2, send now sends `session/prompt` at once
// (acp-v2 > Prompt request of version 2 > Send now in a running session).
#[test]
fn send_now_without_steering_interrupts_and_sends_after_cancel() {
    let mut run = Loop::new(Version::V1);
    run.send("first");
    let first_id = run.id_of("session/prompt");
    run.send("later");
    run.type_text("stop that");

    run.key("ctrl+x");

    assert_eq!(run.count("session/cancel"), 1);
    assert_eq!(
        queue_lines(&run.state),
        ["stop that | queued", "later | queued · Alt+Up edit"]
    );

    run.respond(first_id, json!({ "stopReason": "cancelled" }));

    assert_eq!(run.count("session/prompt"), 2);
    assert_eq!(
        run.last("session/prompt")["params"]["prompt"],
        json!([{ "type": "text", "text": "stop that" }])
    );
    assert_eq!(queue_lines(&run.state), ["later | queued · Alt+Up edit"]);
}

// Scenario: prompt-turn > No prompt without the user > Prompt suggestion arrives
// Scenario: prompt-turn > No prompt without the user > Session message arrives
fn agent_suggestions_and_session_messages_send_no_prompt(version: Version) {
    let mut run = Loop::new(version);

    run.line(&session_update(
        "s1",
        json!({
            "sessionUpdate": "prompt_suggestions_update",
            "suggestions": [{ "prompt": [{ "type": "text", "text": "Run the tests" }] }]
        }),
    ));
    run.line(&session_update(
        "s1",
        json!({
            "sessionUpdate": "session_message",
            "messageId": "sm1",
            "content": [{ "type": "text", "text": "hi" }]
        }),
    ));

    assert_eq!(run.count("session/prompt"), 0);
}

// Scenario: prompt-turn > Agent command as a prompt > Agent command in a busy session
fn an_advertised_agent_command_is_queued_in_a_busy_session(version: Version) {
    let mut run = Loop::new(version);
    run.line(&session_update(
        "s1",
        json!({
            "sessionUpdate": "available_commands_update",
            "availableCommands": [{ "name": "compact", "description": "Compact context" }]
        }),
    ));
    run.send("first");

    run.send("/compact");

    assert_eq!(run.count("session/prompt"), 1);
    assert_eq!(queue_lines(&run.state), ["/compact | queued · Alt+Up edit"]);
}

/// The suffix of the notification of each event: `turn_end` and `error`.
const TURN_END: &str = ": done";
const ERROR: &str = ": error";

/// End one turn of `s1` as `end` does, and give the notifications of that end.
/// The terminal has no focus, so each event of the settings makes a notification.
fn notifications_at_the_end(version: Version, end: impl FnOnce(&mut Loop, u64)) -> Vec<String> {
    let mut run = Loop::new(version);
    run.state.update(Event::Focus(false));
    run.send("go");
    let id = run.id_of("session/prompt");
    assert!(run.state.take_terminal_notifications().is_empty());
    end(&mut run, id);
    run.state.take_terminal_notifications()
}

// Scenario: prompt-turn > Notification events > Event table
fn each_turn_end_raises_the_event_of_its_row(version: Version) {
    let end_turn = notifications_at_the_end(version, |run, id| {
        run.respond(id, json!({ "stopReason": "end_turn" }));
    });
    assert_eq!(end_turn.len(), 1, "{end_turn:?}");
    assert!(end_turn[0].ends_with(TURN_END), "{end_turn:?}");

    let max_tokens = notifications_at_the_end(version, |run, id| {
        run.respond(id, json!({ "stopReason": "max_tokens" }));
    });
    assert_eq!(max_tokens.len(), 1, "{max_tokens:?}");
    assert!(max_tokens[0].ends_with(TURN_END), "{max_tokens:?}");

    let cancelled = notifications_at_the_end(version, |run, id| {
        run.respond(id, json!({ "stopReason": "cancelled" }));
    });
    assert_eq!(cancelled, Vec::<String>::new());

    let error = notifications_at_the_end(version, |run, id| {
        run.respond_error(id, -32603, "boom");
    });
    assert_eq!(error.len(), 1, "{error:?}");
    assert!(error[0].ends_with(ERROR), "{error:?}");
}

// Scenario: prompt-turn > Notification events > Event table
// This test has the row `end_turn` with a queued prompt.
fn an_end_that_sends_a_queued_prompt_raises_no_event(version: Version) {
    let queued = notifications_at_the_end(version, |run, id| {
        run.send("next");
        run.respond(id, json!({ "stopReason": "end_turn" }));
        assert_eq!(
            run.count("session/prompt"),
            2,
            "lott sends the queued prompt"
        );
    });
    assert_eq!(queued, Vec::<String>::new());
}

// Only v1: the test uses the v1 steering extension `_session/steering`.
#[test]
fn steering_prompt_required_keeps_sending_until_the_turn_ends_and_goes_before_the_queue() {
    let mut run = Loop::with_steering();
    run.send("first");
    let first_id = run.id_of("session/prompt");
    run.send("later");
    run.type_text("steer");
    run.key("ctrl+x");
    let steering_id = run.id_of("_session/steering");

    run.respond(steering_id, json!({ "outcome": "promptRequired" }));

    // Still waiting for the running turn to finish.
    assert_eq!(
        queue_lines(&run.state),
        ["steer | sending", "later | queued · Alt+Up edit"]
    );
    assert_eq!(run.count("session/prompt"), 1);

    run.respond(first_id, json!({ "stopReason": "end_turn" }));

    assert_eq!(run.count("session/prompt"), 2);
    assert_eq!(
        run.last("session/prompt")["params"]["prompt"],
        json!([{ "type": "text", "text": "steer" }])
    );
    assert_eq!(queue_lines(&run.state), ["later | queued · Alt+Up edit"]);
}

// Only v1: the test uses the v1 steering extension `_session/steering`.
#[test]
fn a_normal_end_before_injected_steering_drains_the_queue_after_the_reply() {
    let mut run = Loop::with_steering();
    run.send("first");
    let first_id = run.id_of("session/prompt");
    run.send("later");
    run.type_text("steer");
    run.key("ctrl+x");
    let steering_id = run.id_of("_session/steering");

    // Turn 1 ends normally before the steering request is answered.
    run.respond(first_id, json!({ "stopReason": "end_turn" }));
    assert_eq!(run.count("session/prompt"), 1);

    // Steering is injected: now the deferred normal turn end drains `later`.
    run.respond(steering_id, json!({ "outcome": "injected" }));
    assert_eq!(run.count("session/prompt"), 2);
    assert_eq!(
        run.last("session/prompt")["params"]["prompt"],
        json!([{ "type": "text", "text": "later" }])
    );
    assert!(queue_lines(&run.state).is_empty());
}

// Only v1: the test uses the v1 steering extension `_session/steering`.
#[test]
fn a_normal_end_before_refused_steering_drains_the_returned_prompt_first() {
    let mut run = Loop::with_steering();
    run.send("first");
    let first_id = run.id_of("session/prompt");
    run.send("later");
    run.type_text("steer");
    run.key("ctrl+x");
    let steering_id = run.id_of("_session/steering");

    run.respond(first_id, json!({ "stopReason": "end_turn" }));
    assert_eq!(run.count("session/prompt"), 1);

    run.respond_error(steering_id, -32603, "boom");
    assert_eq!(run.count("session/prompt"), 2);
    assert_eq!(
        run.last("session/prompt")["params"]["prompt"],
        json!([{ "type": "text", "text": "steer" }])
    );
    assert_eq!(queue_lines(&run.state), ["later | queued · Alt+Up edit"]);
}

// Only v1: the test uses the v1 steering extension `_session/steering`.
#[test]
fn an_abnormal_end_before_steering_reply_pauses_the_queue_after_the_reply() {
    // Injected after cancelled turn -> queue pauses.
    let mut run = Loop::with_steering();
    run.send("first");
    let first_id = run.id_of("session/prompt");
    run.send("later");
    run.type_text("steer");
    run.key("ctrl+x");
    let steering_id = run.id_of("_session/steering");

    run.respond(first_id, json!({ "stopReason": "cancelled" }));
    run.respond(steering_id, json!({ "outcome": "injected" }));

    assert_eq!(run.count("session/prompt"), 1);
    assert_eq!(
        queue_lines(&run.state),
        ["Queue paused | Ctrl+X send", "later | queued · Alt+Up edit"]
    );

    // Refused after cancelled turn -> returned prompt is first and queue pauses.
    let mut run = Loop::with_steering();
    run.send("first");
    let first_id = run.id_of("session/prompt");
    run.send("later");
    run.type_text("steer");
    run.key("ctrl+x");
    let steering_id = run.id_of("_session/steering");

    run.respond(first_id, json!({ "stopReason": "cancelled" }));
    run.respond_error(steering_id, -32603, "boom");

    assert_eq!(run.count("session/prompt"), 1);
    assert_eq!(
        queue_lines(&run.state),
        [
            "Queue paused | Ctrl+X send",
            "steer | queued",
            "later | queued · Alt+Up edit"
        ]
    );
}

// Only v1: the test uses the v1 steering extension `_session/steering`.
#[test]
fn a_normal_end_before_prompt_required_sends_only_the_steered_prompt() {
    let mut run = Loop::with_steering();
    run.send("first");
    let first_id = run.id_of("session/prompt");
    run.send("later");
    run.type_text("steer");
    run.key("ctrl+x");
    let steering_id = run.id_of("_session/steering");

    run.respond(first_id, json!({ "stopReason": "end_turn" }));
    assert_eq!(run.count("session/prompt"), 1);

    run.respond(
        steering_id,
        json!({ "outcome": "promptRequired", "reason": "noRunningTurn" }),
    );
    assert_eq!(run.count("session/prompt"), 2);
    assert_eq!(
        run.last("session/prompt")["params"]["prompt"],
        json!([{ "type": "text", "text": "steer" }])
    );
    assert_eq!(queue_lines(&run.state), ["later | queued · Alt+Up edit"]);
}

in_both_versions!(
    enter_sends_session_prompt_and_adds_the_user_message,
    the_error_note_is_the_last_item_after_an_error_response,
    the_usage_of_the_response_is_in_the_summary,
    esc_in_a_busy_session_writes_session_cancel,
    esc_in_an_idle_session_writes_nothing,
    two_escapes_write_one_cancel,
    an_interrupt_gives_the_waiting_permission_request_the_cancelled_outcome,
    a_prompt_queued_while_starting_sends_when_session_new_answers,
    a_normal_end_writes_done_in_before_the_next_queued_user_message,
    a_hidden_session_sends_its_queued_prompt_on_end_turn,
    a_cancelled_turn_pauses_the_queue_and_ctrl_x_resumes_it,
    an_error_pauses_the_queue_and_enter_with_a_new_draft_goes_first,
    agent_suggestions_and_session_messages_send_no_prompt,
    an_advertised_agent_command_is_queued_in_a_busy_session,
    each_turn_end_raises_the_event_of_its_row,
    an_end_that_sends_a_queued_prompt_raises_no_event,
);

/// The agent message chunk `text` with the annotation `audience`, if any.
fn annotated(text: &str, audience: Option<Value>) -> Value {
    let mut content = json!({ "type": "text", "text": text });
    if let Some(audience) = audience {
        content["annotations"] = json!({ "audience": audience });
    }
    json!({ "sessionUpdate": "agent_message_chunk", "messageId": "m1", "content": content })
}

// Scenario: transcript > Audience of content > Audience table
#[test]
fn audience_table() {
    let rows = [
        (Some(json!(["user"])), true),
        (Some(json!(["user", "assistant"])), true),
        (Some(json!(["assistant"])), false),
        (Some(json!([])), false),
        (None, true),
    ];
    for version in [Version::V1, Version::V2] {
        for (audience, shows) in &rows {
            let mut run = Loop::new(version);
            run.line(&session_update("s1", annotated("ok", None)));
            run.line(&session_update("s1", annotated("secret", audience.clone())));

            let text = run.state.export_text().expect("an export");
            assert!(text.contains("ok"), "{audience:?}: {text}");
            assert_eq!(text.contains("secret"), *shows, "{audience:?}: {text}");
        }
    }
}

// Scenario: transcript > Audience of content > Hidden tool content
#[test]
fn hidden_tool_content() {
    for version in [Version::V1, Version::V2] {
        let mut run = Loop::new(version);
        let content = |text: &str, audience: Value| {
            json!({ "type": "content", "content": {
                "type": "text", "text": text, "annotations": { "audience": audience } } })
        };
        let kind = match version {
            Version::V1 => "tool_call",
            Version::V2 => "tool_call_update",
        };
        run.line(&session_update(
            "s1",
            json!({
                "sessionUpdate": kind,
                "toolCallId": "t1",
                "title": "Work",
                "kind": "other",
                "status": "completed",
                "content": [content("debug", json!(["assistant"])), content("shown", json!(["user"]))],
            }),
        ));

        let text = run.state.export_text().expect("an export");
        assert!(text.contains("shown"), "{text}");
        assert!(!text.contains("debug"), "{text}");
    }
}

/// The ignored-message notes of the timeline of `s1`.
fn ignored_notes(run: &Loop) -> Vec<String> {
    run.notes()
        .into_iter()
        .filter(|(_, text)| text.starts_with("lott ignored"))
        .map(|(kind, text)| {
            assert_eq!(kind, NoteKind::Information, "{text}");
            text
        })
        .collect()
}

fn unknown_update() -> String {
    session_update("s1", json!({ "sessionUpdate": "_vendor_update" }))
}

// Scenario: diagnostics > Note of ignored messages > Three ignored messages in a turn
#[test]
fn three_ignored_messages_in_a_turn() {
    for version in [Version::V1, Version::V2] {
        let mut run = Loop::new(version);
        run.send("go");
        for _ in 0..3 {
            run.line(&unknown_update());
        }

        assert_eq!(
            ignored_notes(&run),
            ["lott ignored 3 messages · F12 log"],
            "{version:?}"
        );
    }
}

// Scenario: diagnostics > Note of ignored messages > One ignored message
#[test]
fn one_ignored_message() {
    for version in [Version::V1, Version::V2] {
        let mut run = Loop::new(version);
        run.send("go");
        run.line("this is not a JSON-RPC message");

        assert_eq!(
            ignored_notes(&run),
            ["lott ignored 1 message · F12 log"],
            "{version:?}"
        );
    }
}

// Scenario: diagnostics > Note of ignored messages > Log action with no key
#[test]
fn log_action_with_no_key() {
    use lott_core::Settings;
    use lott_core::settings::KeyEntries;
    let mut settings = Settings::default();
    let entries: KeyEntries = [("app.protocol_log".to_owned(), Vec::new())]
        .into_iter()
        .collect();
    settings.keys = std::collections::BTreeMap::from([("global".to_owned(), entries)]);
    let mut run = Loop::new(Version::V1);
    run.state = State::new(settings, Vec::new());
    run.state.set_directory("/work/app".into());
    run.state
        .update(Event::Agent(lott_core::AgentEvent::Connected {
            name: "Fake Agent".into(),
        }));
    run.state
        .update(Event::Agent(lott_core::AgentEvent::Session(
            lott_core::model::SessionEvent::Opened {
                id: "s1".into(),
                cwd: "/work/app".into(),
                additional_directories: Vec::new(),
            },
        )));
    run.send("go");
    run.line("this is not a JSON-RPC message");

    assert_eq!(ignored_notes(&run), ["lott ignored 1 message · /log"]);
}

// Scenario: diagnostics > Note of ignored messages > Two turns
#[test]
fn two_turns() {
    for version in [Version::V1, Version::V2] {
        let mut run = Loop::new(version);
        run.send("one");
        run.line(&unknown_update());
        let id = run.id_of("session/prompt");
        run.respond(id, json!({ "stopReason": "end_turn" }));
        run.send("two");
        run.line(&unknown_update());
        run.line(&unknown_update());

        assert_eq!(
            ignored_notes(&run),
            [
                "lott ignored 1 message · F12 log",
                "lott ignored 2 messages · F12 log"
            ],
            "{version:?}"
        );
    }
}

// Scenario: diagnostics > Note of ignored messages > Messages outside a turn
#[test]
fn messages_outside_a_turn() {
    for version in [Version::V1, Version::V2] {
        let mut run = Loop::new(version);
        run.line(&unknown_update());
        run.line(&unknown_update());

        assert_eq!(
            ignored_notes(&run),
            ["lott ignored 2 messages · F12 log"],
            "{version:?}"
        );
    }
}

// Scenario: transcript > Audience of content > Hidden tool content
#[test]
fn hidden_tool_content_in_a_permission_request() {
    for version in [Version::V1, Version::V2] {
        let mut run = Loop::new(version);
        let content = |text: &str, audience: Value| {
            json!({ "type": "content", "content": {
                "type": "text", "text": text, "annotations": { "audience": audience } } })
        };
        let call = json!({
            "toolCallId": "t1", "title": "Work", "kind": "other", "status": "pending",
            "content": [content("debug", json!(["assistant"])), content("shown", json!(["user"]))],
        });
        let options = json!([{ "optionId": "y", "name": "Yes", "kind": "allow_once" }]);
        run.line(&permission_request(5, "s1", call, options));

        let text = run.state.export_text().expect("an export");
        assert!(text.contains("shown"), "{version:?}: {text}");
        assert!(!text.contains("debug"), "{version:?}: {text}");
    }
}
