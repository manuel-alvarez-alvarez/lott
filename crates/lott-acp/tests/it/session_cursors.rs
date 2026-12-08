//! Wire tests of the `session-cursors` capability in ACP v1 and ACP v2:
//! the cursors of `cursor_update`, the viewer key and the `session/fork`
//! request with its `cursorId`. The keys go to the state, its commands go to
//! the machine, and the lines of the agent go to the machine.

use std::path::PathBuf;

use crate::common::{Machine, Output, Version};
use lott_core::model::{Item, NoteKind, Session};
use lott_core::{Event, Key, SelectedAgent, State};
use lott_fake_agent::{initialize_result_with, session_capabilities, session_update};
use serde_json::{Value, json};

struct Loop {
    machine: Machine,
    state: State,
    lines: Vec<Value>,
}

impl Loop {
    /// A connected agent in `/work/app` with the ready session `s1`.
    fn session(version: Version, keys: &[&str]) -> Self {
        let mut state = State::default();
        state.set_directory(PathBuf::from("/work/app"));
        state.set_selected_agent(SelectedAgent::Program {
            identity: "fake".into(),
        });
        let mut machine = Machine::new(version, "fake-agent");
        let start = machine.start();
        let mut run = Loop {
            machine,
            state,
            lines: Vec::new(),
        };
        run.absorb(start);
        run.respond(1, initialize_result_with(session_capabilities(false, keys)));
        run.respond(2, json!({ "sessionId": "s1" }));
        run
    }

    fn absorb(&mut self, outputs: Vec<Output>) {
        for output in outputs {
            match output {
                Output::Line(line) => self.lines.push(serde_json::from_str(&line).unwrap()),
                Output::Event(event) => {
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

    fn respond_error(&mut self, id: u64, message: &str) {
        let error = json!({ "code": -32603, "message": message });
        self.line(&json!({ "jsonrpc": "2.0", "id": id, "error": error }).to_string());
    }

    fn update(&mut self, update: Value) {
        self.line(&session_update("s1", update));
    }

    fn message(&mut self, id: &str, text: &str) {
        self.update(json!({
            "sessionUpdate": "agent_message_chunk",
            "messageId": id,
            "content": { "type": "text", "text": text },
        }));
    }

    fn cursor(&mut self, id: &str, message: &str, position: &str, capabilities: Value) {
        let anchor = json!({ "type": "agent_message", "messageId": message, "position": position });
        self.update(json!({
            "sessionUpdate": "cursor_update",
            "cursorId": id,
            "anchor": anchor,
            "capabilities": capabilities,
        }));
    }

    fn press(&mut self, names: &[&str]) {
        for name in names {
            let key = Key::parse(name).expect("a key name");
            self.state.update(Event::Key(key));
            self.absorb(Vec::new());
        }
    }

    fn sent(&self, method: &str) -> Vec<&Value> {
        self.lines
            .iter()
            .filter(|m| m["method"] == method)
            .collect()
    }

    fn get(&self, id: &str) -> &Session {
        self.state
            .sessions()
            .get(&id.into())
            .unwrap_or_else(|| panic!("the session {id} exists"))
    }

    fn visible(&self) -> String {
        self.state
            .visible()
            .expect("a visible session")
            .id
            .0
            .clone()
    }

    /// The viewer on `m2`, the second of three messages.
    fn on_the_second_message(version: Version, keys: &[&str]) -> Self {
        let mut run = Loop::session(version, keys);
        for (id, text) in [("m1", "one"), ("m2", "two"), ("m3", "three")] {
            run.message(id, text);
        }
        run
    }
}

fn fork_keys() -> [&'static str; 1] {
    ["fork"]
}

// Scenario: session-cursors > Fork at a cursor > Fork at an item
fn fork_at_an_item(version: Version) {
    let mut run = Loop::on_the_second_message(version, &fork_keys());
    run.cursor("c2", "m2", "after", json!({ "fork": {} }));
    run.press(&["f3", "k", "f"]);
    let params = &run.sent("session/fork")[0]["params"];
    assert_eq!(params["sessionId"], "s1");
    assert_eq!(params["cwd"], "/work/app");
    assert_eq!(params["cursorId"], "c2");
    let id = run.sent("session/fork")[0]["id"].as_u64().unwrap();
    run.respond(id, json!({ "sessionId": "s2" }));
    assert_eq!(run.visible(), "s2");
}

// Scenario: session-cursors > Availability of the fork at a cursor > Item with no cursor
fn item_with_no_cursor(version: Version) {
    let mut run = Loop::on_the_second_message(version, &fork_keys());
    run.cursor("c2", "m2", "after", json!({ "fork": {} }));
    // The viewer opens on `m3`.
    run.press(&["f3", "f"]);
    assert!(run.sent("session/fork").is_empty());
    assert_eq!(run.state.footer_message(), Some("No fork point here"));
}

// Scenario: session-cursors > Availability of the fork at a cursor > Cursor that lost the capability
fn cursor_that_lost_the_capability(version: Version) {
    let mut run = Loop::on_the_second_message(version, &fork_keys());
    run.cursor("c2", "m2", "after", json!({ "fork": {} }));
    run.update(json!({
        "sessionUpdate": "cursor_update",
        "cursorId": "c2",
        "capabilities": null,
    }));
    run.press(&["f3", "k", "f"]);
    assert!(run.sent("session/fork").is_empty());
}

// Scenario: session-cursors > Availability of the fork at a cursor > Agent cannot fork
fn agent_cannot_fork(version: Version) {
    let mut run = Loop::on_the_second_message(version, &[]);
    run.cursor("c2", "m2", "after", json!({ "fork": {} }));
    run.press(&["f3", "k", "f"]);
    assert!(run.sent("session/fork").is_empty());
    assert_eq!(
        run.state.footer_message(),
        Some("The agent cannot fork a session")
    );
}

// Scenario: session-cursors > Patch of cursor capabilities > Capabilities cleared
// Scenario: session-cursors > Patch of cursor capabilities > Capabilities replaced
// Scenario: session-cursors > Patch of cursor capabilities > Update with no capabilities key
fn capabilities_follow_the_patch_rules_on_the_wire(version: Version) {
    let mut run = Loop::on_the_second_message(version, &fork_keys());
    run.cursor("c1", "m2", "after", json!({ "fork": {} }));
    let forkable = |run: &Loop| run.get("s1").cursors[0].forkable;
    assert!(forkable(&run));
    run.update(json!({ "sessionUpdate": "cursor_update", "cursorId": "c1" }));
    assert!(forkable(&run), "no key keeps the value");
    run.update(json!({ "sessionUpdate": "cursor_update", "cursorId": "c1", "capabilities": {} }));
    assert!(!forkable(&run), "an object replaces the value");
    run.update(json!({ "sessionUpdate": "cursor_update", "cursorId": "c1", "capabilities": { "fork": {} } }));
    assert!(forkable(&run));
    run.update(json!({ "sessionUpdate": "cursor_update", "cursorId": "c1", "capabilities": null }));
    assert!(!forkable(&run), "null clears the value");
}

// Scenario: session-cursors > Items with no usable cursor > Unknown anchor type
fn an_anchor_of_an_unknown_type_is_stored_and_has_no_item(version: Version) {
    let mut run = Loop::on_the_second_message(version, &fork_keys());
    run.update(json!({
        "sessionUpdate": "cursor_update",
        "cursorId": "c1",
        "anchor": { "type": "_vendor_mark", "id": "x" },
        "capabilities": { "fork": {} },
    }));
    assert_eq!(run.get("s1").cursors.len(), 1);
    run.press(&["f3", "f"]);
    assert!(run.sent("session/fork").is_empty());
}

// Scenario: session-cursors > Fork at a cursor > Fork request fails
fn a_failed_fork_writes_an_error_note_in_the_source(version: Version) {
    let mut run = Loop::on_the_second_message(version, &fork_keys());
    run.cursor("c2", "m2", "after", json!({ "fork": {} }));
    run.press(&["f3", "k", "f"]);
    let id = run.sent("session/fork")[0]["id"].as_u64().unwrap();
    run.respond_error(id, "Unknown cursor");
    assert_eq!(run.visible(), "s1");
    let last = run.get("s1").timeline.items().last().cloned();
    match last {
        Some(Item::Note(note)) => {
            assert_eq!(note.kind, NoteKind::Error);
            assert!(note.text.starts_with("Fork failed:"), "{}", note.text);
            assert!(note.text.contains("Unknown cursor"), "{}", note.text);
        }
        other => panic!("an error note: {other:?}"),
    }
}

in_both_versions!(
    fork_at_an_item,
    item_with_no_cursor,
    cursor_that_lost_the_capability,
    agent_cannot_fork,
    capabilities_follow_the_patch_rules_on_the_wire,
    an_anchor_of_an_unknown_type_is_stored_and_has_no_item,
    a_failed_fork_writes_an_error_note_in_the_source,
);
