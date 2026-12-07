//! The wire rules of the `composer` capability, on the whole path: the state
//! of `lott-core` shows the dialog and sends the commands, the machine of each
//! version answers with lines and events. This test plays the part of the
//! terminal loop.

use std::time::{Duration, Instant};

#[macro_use]
mod common;

use common::{Machine, Output, Version};

use lott_core::{Event, Key, KeyCode, State};
use lott_fake_agent::{initialize_result, permission_request};
use serde_json::{Value, json};

struct Loop {
    machine: Machine,
    state: State,
    clock: Instant,
    /// Each message that `lott` sent, in order.
    lines: Vec<Value>,
}

impl Loop {
    /// A connected agent with the idle session `s1`.
    fn new(version: Version) -> Self {
        let mut machine = Machine::new(version, "fake-agent");
        let start = machine.start();
        let mut this = Loop {
            machine,
            state: State::default(),
            clock: Instant::now(),
            lines: Vec::new(),
        };
        this.absorb(start);
        this.state.set_directory("/work".into());
        this.respond(1, initialize_result(Some("fake"), None));
        let id = this.id_of("session/new");
        this.respond(id, json!({ "sessionId": "s1" }));
        this
    }

    fn absorb(&mut self, outputs: Vec<Output>) {
        for output in outputs {
            match output {
                Output::Line(line) => self.lines.push(serde_json::from_str(&line).unwrap()),
                Output::Event(event) => self.state.update_at(Event::Agent(event), self.clock),
                Output::Ignored(_) => {}
                Output::HandshakeFailed(cause) => panic!("the handshake failed: {cause}"),
            }
        }
        self.pump();
    }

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

    /// Let `ms` milliseconds pass.
    fn wait(&mut self, ms: u64) {
        self.clock += Duration::from_millis(ms);
    }

    fn key(&mut self, name: &str) {
        let key = Key::parse(name).expect("a key name");
        self.state.update_at(Event::Key(key), self.clock);
        self.pump();
    }

    fn type_text(&mut self, text: &str) {
        for c in text.chars() {
            let key = Key::plain(KeyCode::Char(c));
            self.state.update_at(Event::Key(key), self.clock);
            self.pump();
        }
    }

    fn id_of(&self, method: &str) -> u64 {
        self.lines
            .iter()
            .rev()
            .find(|line| line["method"] == method)
            .and_then(|line| line["id"].as_u64())
            .expect("a request with an ID")
    }

    /// The responses to the request `id` of the agent.
    fn responses(&self, id: u64) -> Vec<&Value> {
        self.lines
            .iter()
            .filter(|line| line["id"] == id && line.get("method").is_none())
            .collect()
    }
}

// Scenario: composer > Composer under a dialog > Draft across a permission dialog
fn the_draft_stays_across_a_permission_dialog(version: Version) {
    let mut run = Loop::new(version);
    run.type_text("go");
    run.key("enter");
    run.type_text("next step");
    assert_eq!(run.state.draft(), "next step");
    let options = json!([
        { "optionId": "allow-once", "name": "Yes", "kind": "allow_once" },
        { "optionId": "reject", "name": "No", "kind": "reject_once" },
    ]);
    run.line(&permission_request(
        3,
        "s1",
        json!({ "toolCallId": "t1", "title": "Write a.txt" }),
        options,
    ));
    assert!(run.state.permission_layout().is_some(), "the dialog opens");
    run.wait(500);

    run.type_text("x");
    run.key("1");

    assert_eq!(run.responses(3).len(), 1, "the user answers the request");
    assert!(run.state.permission_layout().is_none(), "the dialog closes");
    assert_eq!(run.state.draft(), "next step");
}

in_both_versions!(the_draft_stays_across_a_permission_dialog);
