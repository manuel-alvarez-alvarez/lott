//! The wire rules of the `permissions` capability, on the whole path: the
//! state of `lott-core` shows the dialog and sends the commands, the v1 machine
//! answers with lines and events. This test plays the part of the terminal loop.

use std::time::{Duration, Instant};

#[macro_use]
mod common;

use common::{Machine, Output, Version};

use lott_core::model::Item;
use lott_core::{Event, Key, State};
use lott_fake_agent::{cancel_request, initialize_result, permission_request, tool_call_message};
use serde_json::{Value, json};

struct Loop {
    machine: Machine,
    state: State,
    clock: Instant,
    /// Each message that `lott` sent, in order.
    lines: Vec<Value>,
}

impl Loop {
    /// A connected agent with the idle session `s1` and the turn of a prompt.
    fn new(version: Version) -> Self {
        let mut machine = Machine::new(version, "fake-agent");
        let start = machine.start();
        // Full detail shows the tool row of each tool call under its run row.
        let mut settings = lott_core::Settings::default();
        settings.transcript.detail = lott_core::settings::Detail::Full;
        let mut this = Loop {
            machine,
            state: State::new(settings, Vec::new()),
            clock: Instant::now(),
            lines: Vec::new(),
        };
        this.state.update_at(
            Event::Resize {
                columns: 80,
                rows: 24,
            },
            this.clock,
        );
        this.absorb(start);
        this.state.set_directory("/work".into());
        this.respond(1, initialize_result(Some("fake"), None));
        let id = this.id_of("session/new");
        this.respond(id, json!({ "sessionId": "s1" }));
        this.type_text("go");
        this.key("enter");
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
            let key = Key::plain(lott_core::KeyCode::Char(c));
            self.state.update_at(Event::Key(key), self.clock);
        }
    }

    fn ask(&mut self, id: u64, tool_call: Value) {
        let options = json!([
            { "optionId": "allow-once", "name": "Yes", "kind": "allow_once" },
            { "optionId": "reject", "name": "No", "kind": "reject_once" },
        ]);
        self.line(&permission_request(id, "s1", tool_call, options));
    }

    fn count(&self, method: &str) -> usize {
        self.lines
            .iter()
            .filter(|line| line["method"] == method)
            .count()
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

    fn rows(&self) -> Vec<String> {
        self.state
            .transcript_frame(80, 100)
            .rows
            .iter()
            .map(|row| {
                let fact: String = row.fact.iter().map(|span| span.text.as_str()).collect();
                match fact.is_empty() {
                    true => row.plain_text().trim().to_owned(),
                    false => format!("{}  [{fact}]", row.plain_text().trim()),
                }
            })
            .collect()
    }

    fn dialog(&self) -> Vec<String> {
        self.state
            .permission_layout()
            .map(|layout| {
                let mut lines = vec![layout.title.clone()];
                lines.extend(layout.lines());
                lines
            })
            .unwrap_or_default()
    }

    fn tool_calls(&self) -> usize {
        self.state
            .visible()
            .unwrap()
            .timeline
            .items()
            .iter()
            .filter(|item| matches!(item, Item::ToolCall(_)))
            .count()
    }
}

// Scenario: permissions > Permission request > Request for an unknown tool call
fn a_request_for_an_unknown_tool_call_makes_the_tool_call(version: Version) {
    let mut run = Loop::new(version);
    run.ask(
        3,
        json!({ "toolCallId": "t9", "title": "Write a.txt", "kind": "edit" }),
    );
    assert_eq!(run.tool_calls(), 1);
    assert!(
        run.rows()
            .contains(&"Write a.txt  [○ waits for you]".to_owned()),
        "{:?}",
        run.rows()
    );
    assert!(run.dialog().iter().any(|line| line.contains("Write a.txt")));
}

// Scenario: permissions > Permission request > Request changes the title
fn a_request_changes_the_title_of_the_tool_call(version: Version) {
    let mut run = Loop::new(version);
    run.line(&tool_call_message("s1", "t1", "Terminal", "pending"));
    assert!(run.rows().contains(&"Terminal  [○]".to_owned()));
    run.ask(3, json!({ "toolCallId": "t1", "title": "rm -rf build" }));
    assert!(
        run.rows()
            .contains(&"rm -rf build  [○ waits for you]".to_owned()),
        "{:?}",
        run.rows()
    );
    assert_eq!(run.dialog()[0], "Permission · rm -rf build");
}

// Scenario: permissions > A reject option is an answer > Reject and continue
fn a_reject_option_answers_and_does_not_interrupt(version: Version) {
    let mut run = Loop::new(version);
    run.ask(3, json!({ "toolCallId": "t1", "title": "Write a.txt" }));
    run.wait(500);
    run.key("n");
    let responses = run.responses(3);
    assert_eq!(responses.len(), 1);
    assert_eq!(
        responses[0]["result"],
        json!({ "outcome": { "outcome": "selected", "optionId": "reject" } })
    );
    assert_eq!(run.count("session/cancel"), 0);
}

// Scenario: permissions > Withdrawn request > Turn ends with an open request
// Only v1: in v2 an `idle` state does not answer a waiting request
// (acp-v2 > Waiting requests after an interrupt of version 2).
#[test]
fn the_end_of_the_turn_closes_the_open_dialog_with_a_message() {
    let mut run = Loop::new(Version::V1);
    run.ask(3, json!({ "toolCallId": "t1", "title": "Write a.txt" }));
    assert!(!run.dialog().is_empty());
    let prompt = run.id_of("session/prompt");
    run.respond(prompt, json!({ "stopReason": "end_turn" }));
    assert!(run.dialog().is_empty());
    assert_eq!(
        run.state.footer_message(),
        Some("The agent withdrew the request")
    );
}

// Scenario: permissions > One response for each request > Cancel after the answer
fn a_late_cancel_after_the_answer_sends_nothing(version: Version) {
    let mut run = Loop::new(version);
    run.ask(7, json!({ "toolCallId": "t1", "title": "Write a.txt" }));
    run.wait(500);
    run.key("1");
    let sent = run.lines.len();
    run.line(&cancel_request(7));
    assert_eq!(run.lines.len(), sent);
    assert_eq!(run.responses(7).len(), 1);
    assert_eq!(run.state.footer_message(), None);
}

/// The request makes its tool call and its diff. Only v1: a v2 diff has no
/// `oldText` and `newText` (acp-v2 > Diff content of version 2).
#[test]
fn a_request_with_a_diff_makes_the_tool_call_and_shows_the_diff() {
    let mut run = Loop::new(Version::V1);
    run.ask(
        3,
        json!({
            "toolCallId": "t3",
            "title": "Edit a.rs",
            "content": [{ "type": "diff", "path": "/work/a.rs", "oldText": "old", "newText": "new" }],
        }),
    );
    assert_eq!(run.tool_calls(), 1);
    assert!(run.dialog().join("\n").contains("+ new"));
}

in_both_versions!(
    a_request_for_an_unknown_tool_call_makes_the_tool_call,
    a_request_changes_the_title_of_the_tool_call,
    a_reject_option_answers_and_does_not_interrupt,
    a_late_cancel_after_the_answer_sends_nothing,
);
