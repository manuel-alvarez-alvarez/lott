//! The `prompt-turn` capability on the whole path: the state of `lott-core`
//! sends the commands, the v1 machine answers with lines and events, and the
//! state applies them. This test plays the part of the terminal loop.

use lott_acp::v1::{Machine, Output};
use lott_core::model::{Activity, Item, MessageKind, NoteKind, Session};
use lott_core::{AgentEvent, Event, Key, KeyCode, State};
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
        let mut machine = Machine::new("fake-agent");
        let start = machine.start();
        let mut this = Loop {
            machine,
            state: State::default(),
            lines: Vec::new(),
        };
        this.absorb(start);
        this.respond(1, initialize_result(Some("fake"), None));
        this.state.set_directory("/work/app".into());
        this.state.update(Event::Agent(AgentEvent::Connected {
            name: "fake".into(),
        }));
        this.pump();
        let id = this.id_of("session/new");
        this.respond(id, json!({ "sessionId": "s1" }));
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
        for c in text.chars() {
            self.state.update(Event::Key(Key::plain(KeyCode::Char(c))));
        }
        self.key("enter");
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
