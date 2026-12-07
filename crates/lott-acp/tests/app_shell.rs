//! The wire rules of the `app-shell` capability, on the whole path: the state
//! of `lott-core` sends the commands, the machine of each version answers with
//! lines and events. This test plays the part of the terminal loop.

#[macro_use]
mod common;

use common::{Machine, Output, Version};

use lott_core::{Event, Key, KeyCode, State};
use lott_fake_agent::initialize_result;
use serde_json::{Value, json};

struct Loop {
    machine: Machine,
    state: State,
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
                Output::Event(event) => self.state.update(Event::Agent(event)),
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

    fn respond(&mut self, id: u64, result: Value) {
        let line = json!({ "jsonrpc": "2.0", "id": id, "result": result }).to_string();
        let outputs = self.machine.receive(&line);
        self.absorb(outputs);
    }

    fn key(&mut self, name: &str) {
        let key = Key::parse(name).expect("a key name");
        self.state.update(Event::Key(key));
        self.pump();
    }

    fn send(&mut self, text: &str) {
        for c in text.chars() {
            self.state.update(Event::Key(Key::plain(KeyCode::Char(c))));
        }
        self.key("enter");
    }

    fn sent(&self, method: &str) -> Vec<&Value> {
        self.lines
            .iter()
            .filter(|line| line["method"] == method)
            .collect()
    }

    fn id_of(&self, method: &str) -> u64 {
        self.sent(method)
            .last()
            .and_then(|line| line["id"].as_u64())
            .expect("a request with an ID")
    }
}

// Scenario: app-shell > Quit key > Ctrl+C interrupts the turn
fn ctrl_c_in_a_busy_session_sends_session_cancel_and_lott_runs(version: Version) {
    let mut run = Loop::new(version);
    run.send("go");
    assert_eq!(run.state.draft(), "");
    assert!(run.sent("session/cancel").is_empty());

    run.key("ctrl+c");

    let cancels = run.sent("session/cancel");
    assert_eq!(cancels.len(), 1);
    assert_eq!(cancels[0]["params"]["sessionId"], "s1");
    assert_eq!(run.state.exit(), None);
}

in_both_versions!(ctrl_c_in_a_busy_session_sends_session_cancel_and_lott_runs);
