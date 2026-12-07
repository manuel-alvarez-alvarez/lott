//! The `tool-calls` capability on the whole path of an agent: the machine
//! reads the lines of the agent, and the state of `lott-core` shows the rows.

use std::time::{Duration, Instant};

use lott_acp::v1::{Machine, Output};
use lott_core::model::SessionId;
use lott_core::{Event, ModelCommand, State};
use lott_fake_agent::{initialize_result_with, tool_call_message, tool_call_update_message};
use serde_json::{Value, json};

struct Loop {
    machine: Machine,
    state: State,
    lines: Vec<Value>,
    clock: Instant,
}

impl Loop {
    /// A connected agent that can load sessions.
    fn new() -> Self {
        let mut machine = Machine::new("fake-agent");
        let start = machine.start();
        // Full detail shows the tool row of each tool call under its run row.
        let mut settings = lott_core::Settings::default();
        settings.transcript.detail = lott_core::settings::Detail::Full;
        let mut this = Loop {
            machine,
            state: State::new(settings, Vec::new()),
            lines: Vec::new(),
            clock: Instant::now(),
        };
        this.absorb(start);
        this.respond(1, initialize_result_with(json!({ "loadSession": true })));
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
    }

    fn line(&mut self, line: &str) {
        let outputs = self.machine.receive(line);
        self.absorb(outputs);
    }

    fn respond(&mut self, id: u64, result: Value) {
        self.line(&json!({ "jsonrpc": "2.0", "id": id, "result": result }).to_string());
    }

    fn id_of(&self, method: &str) -> u64 {
        self.lines
            .iter()
            .rev()
            .find(|line| line["method"] == method)
            .and_then(|line| line["id"].as_u64())
            .unwrap_or_else(|| panic!("no {method} was sent"))
    }

    fn wait(&mut self, seconds: u64) {
        self.clock += Duration::from_secs(seconds);
    }

    fn rows(&self) -> Vec<String> {
        self.state
            .transcript_frame(80, 20)
            .rows
            .iter()
            .map(row_text)
            .collect()
    }
}

/// The text of a row. The fact at its right edge follows it in square brackets.
fn row_text(row: &lott_core::transcript::TranscriptRow) -> String {
    let fact: String = row.fact.iter().map(|span| span.text.as_str()).collect();
    match fact.is_empty() {
        true => row.plain_text(),
        false => format!("{}  [{fact}]", row.plain_text()),
    }
}

/// A loop with the session `s1` that the agent loads.
fn loading() -> Loop {
    let mut run = Loop::new();
    let outputs = run.machine.command(ModelCommand::OpenSession {
        id: SessionId::from("s1"),
        cwd: "/work".into(),
        additional_directories: Vec::new(),
    });
    run.absorb(outputs);
    run
}

// Scenario: tool-calls > Tool calls of a session that loads > Replay with an open tool call
// Only v1: the scenario names `session/load` and the v1 update `tool_call`. v2 opens a
// stored session with `session/resume` (acp-v2 > Open a stored session with a replay).
#[test]
fn a_replayed_open_tool_call_is_stopped_with_no_duration_when_the_load_ends() {
    let mut run = loading();
    run.line(&tool_call_message("s1", "t1", "Work", "in_progress"));
    assert_eq!(run.rows(), ["uses Work  [●]", "│ • Work  [●]"]);

    let id = run.id_of("session/load");
    run.wait(9);
    run.respond(id, json!({}));

    assert_eq!(run.rows(), ["used Work  [◌]", "│ • Work  [◌]"]);
}

// Scenario: tool-calls > Tool calls of a session that loads > Replay with a completed tool call
// Only v1: the scenario names the v1 update `tool_call` and a v1 load. v2 opens a stored
// session with `session/resume` (acp-v2 > Open a stored session with a replay).
#[test]
fn a_replayed_completed_tool_call_shows_a_check_and_no_duration() {
    let mut run = loading();
    run.line(&tool_call_message("s1", "t2", "Work", "pending"));
    run.wait(4);
    run.line(&tool_call_update_message(
        "s1",
        "t2",
        json!({ "status": "completed" }),
    ));

    let id = run.id_of("session/load");
    run.respond(id, json!({}));

    assert_eq!(run.rows(), ["used Work  [✓]", "│ • Work  [✓]"]);
}

/// The stop of one tool call or terminal, on the whole path of a v2 agent.
mod v2 {
    use lott_acp::v2::{Machine, Output};
    use lott_core::settings::Settings;
    use lott_core::{Event, ModelCommand, State};
    use lott_fake_agent::{initialize_result_v2, session_update, terminal_update_v2};
    use serde_json::{Value, json};

    struct Loop {
        machine: Machine,
        state: State,
        lines: Vec<Value>,
    }

    impl Loop {
        /// A v2 agent with the session `s1` and the tool call `t1` in
        /// progress, which the agent lets `lott` stop.
        fn new() -> Self {
            let mut settings = Settings::default();
            settings.ui.animations = false;
            let mut machine = Machine::new("fake-agent");
            let start = machine.start();
            let mut this = Loop {
                machine,
                state: State::new(settings, Vec::new()),
                lines: Vec::new(),
            };
            this.absorb(start);
            this.respond(1, initialize_result_v2(json!({ "session": {} })));
            let id = this.id_of("session/new");
            this.respond(id, json!({ "sessionId": "s1" }));
            this.tool(json!({ "title": "Run", "status": "in_progress",
                "capabilities": { "cancel": {} }, "content": [{ "type": "terminal", "terminalId": "term1" }] }));
            this
        }

        fn absorb(&mut self, outputs: Vec<Output>) {
            for output in outputs {
                match output {
                    Output::Line(line) => self.lines.push(serde_json::from_str(&line).unwrap()),
                    Output::Event(event) => self.state.update(Event::Agent(event)),
                    other => panic!("an unexpected output: {other:?}"),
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

        fn respond_error(&mut self, id: u64, code: i64, message: &str) {
            let error = json!({ "code": code, "message": message });
            self.line(&json!({ "jsonrpc": "2.0", "id": id, "error": error }).to_string());
        }

        fn id_of(&self, method: &str) -> u64 {
            self.lines
                .iter()
                .rev()
                .find(|line| line["method"] == method)
                .and_then(|line| line["id"].as_u64())
                .unwrap_or_else(|| panic!("lott sent {method}"))
        }

        fn tool(&mut self, fields: Value) {
            let mut update = json!({ "sessionUpdate": "tool_call_update", "toolCallId": "t1" });
            for (key, value) in fields.as_object().unwrap() {
                update[key] = value.clone();
            }
            self.line(&session_update("s1", update));
        }

        fn command(&mut self, command: ModelCommand) {
            let outputs = self.machine.command(command);
            self.absorb(outputs);
        }

        fn first_row(&self) -> String {
            super::row_text(&self.state.transcript_frame(80, 20).rows[0])
        }
    }

    fn stop_call(run: &mut Loop) -> u64 {
        run.command(ModelCommand::CancelToolCall {
            session: "s1".into(),
            tool_call: "t1".into(),
        });
        run.id_of("tool_call/cancel")
    }

    // Scenario: tool-calls > Result of a stop request > Agent accepts the stop
    #[test]
    fn the_row_changes_only_with_the_update_of_the_agent() {
        let mut run = Loop::new();
        let id = stop_call(&mut run);
        run.respond(id, json!({}));
        assert!(run.first_row().ends_with("[●]"), "{}", run.first_row());
        run.tool(json!({ "status": "cancelled" }));
        assert!(run.first_row().ends_with("[⊘]"), "{}", run.first_row());
    }

    // Scenario: tool-calls > Result of a stop request > Agent refuses the stop
    #[test]
    fn a_refused_stop_of_a_tool_call_shows_its_message() {
        let mut run = Loop::new();
        let id = stop_call(&mut run);
        run.respond_error(id, -32602, "already final");
        assert_eq!(
            run.state.footer_message(),
            Some("The agent cannot stop this tool call")
        );
    }

    // Scenario: tool-calls > Result of a stop request > Agent refuses the stop of a terminal
    #[test]
    fn a_refused_stop_of_a_terminal_shows_its_message() {
        let mut run = Loop::new();
        run.line(&terminal_update_v2(
            "s1",
            "term1",
            json!({ "capabilities": { "cancel": {} } }),
        ));
        run.command(ModelCommand::CancelTerminal {
            session: "s1".into(),
            terminal: "term1".into(),
        });
        let id = run.id_of("terminal/cancel");
        run.respond_error(id, -32602, "already ended");
        assert_eq!(
            run.state.footer_message(),
            Some("The agent cannot stop this terminal")
        );
    }

    // Scenario: tool-calls > Result of a stop request > Other error of a stop
    #[test]
    fn another_error_of_a_stop_shows_the_error_text() {
        let mut run = Loop::new();
        let id = stop_call(&mut run);
        run.respond_error(id, -32603, "busy");
        assert_eq!(run.state.footer_message(), Some("Error -32603: busy"));
    }
}
