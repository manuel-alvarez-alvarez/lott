//! The `prompt-turn` capability on the whole path: the state of `lott-core`
//! sends the commands, the v1 machine answers with lines and events, and the
//! state applies them. This test plays the part of the terminal loop.

use lott_acp::v1::{Machine, Output};
use lott_core::model::{Activity, ContentBlock, Item, MessageKind, NoteKind, Session};
use lott_core::{Event, Key, KeyCode, State, action};
use lott_fake_agent::{initialize_result, permission_request, session_update};
use serde_json::{Value, json};

struct Loop {
    machine: Machine,
    state: State,
    /// Each message that `lott` sent, in order.
    lines: Vec<Value>,
}

impl Loop {
    /// A connected agent with the idle session `s1`.
    fn new() -> Self {
        Self::with_result(initialize_result(Some("fake"), None))
    }

    /// A connected agent with steering support and the idle session `s1`.
    fn with_steering() -> Self {
        let mut result = initialize_result(Some("fake"), None);
        result["_meta"] = json!({ "steering": { "supported": true } });
        Self::with_result(result)
    }

    fn with_result(init: Value) -> Self {
        let mut machine = Machine::new("fake-agent");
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
    fn starting() -> Self {
        let mut machine = Machine::new("fake-agent");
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
#[test]
fn enter_sends_session_prompt_and_adds_the_user_message() {
    let mut run = Loop::new();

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
#[test]
fn an_error_response_writes_the_error_note_and_the_session_is_idle() {
    let mut run = Loop::new();
    run.send("fix it");
    let id = run.id_of("session/prompt");

    run.respond_error(id, -32603, "boom");

    assert_eq!(
        run.notes(),
        [(NoteKind::Error, "Error -32603: boom".to_owned())]
    );
    assert_eq!(run.session().activity(), Activity::Idle);
}

// Scenario: prompt-turn > Turn summary > No summary after an error
#[test]
fn the_error_note_is_the_last_item_after_an_error_response() {
    let mut run = Loop::new();
    run.send("fix it");
    let id = run.id_of("session/prompt");

    run.respond_error(id, -32603, "boom");

    match run.session().timeline.items().last() {
        Some(Item::Note(note)) => assert_eq!(note.text, "Error -32603: boom"),
        other => panic!("the last item is the error note: {other:?}"),
    }
}

// Scenario: prompt-turn > Prompt that the agent did not take > Error in v1
#[test]
fn a_v1_error_gives_one_note_and_no_mark_on_the_message() {
    let mut run = Loop::new();
    run.send("fix it");
    let id = run.id_of("session/prompt");

    run.respond_error(id, -32603, "boom");

    assert_eq!(run.notes().len(), 1);
    assert_eq!(run.notes()[0].1, "Error -32603: boom");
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

// Scenario: prompt-turn > Turn summary > Summary with token use
#[test]
fn the_usage_of_the_response_is_in_the_summary() {
    let mut run = Loop::new();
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
#[test]
fn a_refused_v1_turn_dims_its_user_message_and_the_items_after_it() {
    let mut run = Loop::new();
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
            .contains(&(NoteKind::Warning, "The agent refused".to_owned()))
    );
}

// Scenario: prompt-turn > Interrupt layers > Busy session
#[test]
fn esc_in_a_busy_session_writes_session_cancel() {
    let mut run = Loop::new();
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
#[test]
fn esc_in_an_idle_session_writes_nothing() {
    let mut run = Loop::new();
    let before = run.lines.len();

    run.key("esc");

    assert_eq!(run.lines.len(), before);
}

// Scenario: prompt-turn > Second interrupt > Two interrupts
#[test]
fn two_escapes_write_one_cancel() {
    let mut run = Loop::new();
    run.send("go");

    run.key("esc");
    run.key("esc");

    assert_eq!(run.count("session/cancel"), 1);
}

// Scenario: prompt-turn > Interrupt of a turn > Permission request at the interrupt
#[test]
fn an_interrupt_gives_the_waiting_permission_request_the_cancelled_outcome() {
    let mut run = Loop::new();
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

#[test]
fn steering_method_not_found_updates_the_state_hint_and_falls_back() {
    let mut run = Loop::with_steering();
    run.send("first");
    assert_eq!(run.state.send_now_hint().as_deref(), Some("Ctrl+X: steer"));
    for c in "now".chars() {
        run.state.update(Event::Key(Key::plain(KeyCode::Char(c))));
    }
    run.key("ctrl+x");
    let steering = run.id_of("_session/steering");

    run.respond_error(steering, -32601, "Method not found");

    assert_eq!(
        run.state.send_now_hint().as_deref(),
        Some("Ctrl+X: interrupt and send")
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
#[test]
fn a_prompt_queued_while_starting_sends_when_session_new_answers() {
    let mut run = Loop::starting();
    let new_id = run.id_of("session/new");

    run.send("hello");

    assert_eq!(run.count("session/prompt"), 0);
    assert_eq!(run.state.queue_rows(), ["Queued 1: hello"]);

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
#[test]
fn a_normal_end_writes_done_in_before_the_next_queued_user_message() {
    let mut run = Loop::new();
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
    assert_eq!(run.state.queue_rows(), ["Queued 1: b"]);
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
#[test]
fn a_hidden_session_sends_its_queued_prompt_on_end_turn() {
    let mut run = Loop::new();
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
#[test]
fn a_cancelled_turn_pauses_the_queue_and_ctrl_x_resumes_it() {
    let mut run = Loop::new();
    run.send("first");
    let first_id = run.id_of("session/prompt");
    run.send("a");
    run.send("b");

    run.respond(first_id, json!({ "stopReason": "cancelled" }));

    assert_eq!(run.count("session/prompt"), 1);
    assert_eq!(
        run.state.queue_rows(),
        [
            "Queue paused · Ctrl+X to send",
            "Queued 1: a",
            "Queued 2: b"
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
#[test]
fn an_error_pauses_the_queue_and_enter_with_a_new_draft_goes_first() {
    let mut run = Loop::new();
    run.send("work");
    let first_id = run.id_of("session/prompt");
    run.send("a");

    run.respond_error(first_id, -32603, "boom");

    assert_eq!(run.count("session/prompt"), 1);
    assert_eq!(
        run.state.queue_rows(),
        ["Queue paused · Ctrl+X to send", "Queued 1: a"]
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
    assert_eq!(run.state.queue_rows(), ["Sending: use the other file"]);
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

    assert!(run.state.queue_rows().is_empty());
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
        run.state.queue_rows(),
        ["Queued 1: use the other file", "Queued 2: later"]
    );
    assert_eq!(
        run.state.footer_message(),
        Some("The agent did not take the message")
    );
}

// Scenario: prompt-turn > Send now with an interrupt > Interrupt and send
// Scenario: prompt-turn > Send now with an interrupt > Turn ends after the interrupt
#[test]
fn send_now_without_steering_interrupts_and_sends_after_cancel() {
    let mut run = Loop::new();
    run.send("first");
    let first_id = run.id_of("session/prompt");
    run.send("later");
    run.type_text("stop that");

    run.key("ctrl+x");

    assert_eq!(run.count("session/cancel"), 1);
    assert_eq!(
        run.state.queue_rows(),
        ["Queued 1: stop that", "Queued 2: later"]
    );

    run.respond(first_id, json!({ "stopReason": "cancelled" }));

    assert_eq!(run.count("session/prompt"), 2);
    assert_eq!(
        run.last("session/prompt")["params"]["prompt"],
        json!([{ "type": "text", "text": "stop that" }])
    );
    assert_eq!(run.state.queue_rows(), ["Queued 1: later"]);
}

// Scenario: prompt-turn > No prompt without the user > Prompt suggestion arrives
// Scenario: prompt-turn > No prompt without the user > Session message arrives
#[test]
fn agent_suggestions_and_session_messages_send_no_prompt() {
    let mut run = Loop::new();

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
#[test]
fn an_advertised_agent_command_is_queued_in_a_busy_session() {
    let mut run = Loop::new();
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
    assert_eq!(run.state.queue_rows(), ["Queued 1: /compact"]);
}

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
        run.state.queue_rows(),
        ["Sending: steer", "Queued 1: later"]
    );
    assert_eq!(run.count("session/prompt"), 1);

    run.respond(first_id, json!({ "stopReason": "end_turn" }));

    assert_eq!(run.count("session/prompt"), 2);
    assert_eq!(
        run.last("session/prompt")["params"]["prompt"],
        json!([{ "type": "text", "text": "steer" }])
    );
    assert_eq!(run.state.queue_rows(), ["Queued 1: later"]);
}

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
    assert!(run.state.queue_rows().is_empty());
}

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
    assert_eq!(run.state.queue_rows(), ["Queued 1: later"]);
}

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
        run.state.queue_rows(),
        ["Queue paused · Ctrl+X to send", "Queued 1: later"]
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
        run.state.queue_rows(),
        [
            "Queue paused · Ctrl+X to send",
            "Queued 1: steer",
            "Queued 2: later"
        ]
    );
}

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
    assert_eq!(run.state.queue_rows(), ["Queued 1: later"]);
}
