//! Wire and state loop tests of the `providers` capability in both versions
//! of ACP: `providers/set` after the handshake, and the list and the disable
//! of the provider sheet.
//!
//! The machine and the state run in one loop, as in `session_start.rs`.

use std::collections::BTreeMap;
use std::path::PathBuf;

#[macro_use]
mod common;

use common::{Machine, Output, Version};
use lott_core::model::{Item, NoteKind};
use lott_core::settings::{AgentSettings, Provider};
use lott_core::{Event, Key, ProviderRow, SelectedAgent, Settings, State, action};
use lott_fake_agent::initialize_result_with;
use serde_json::{Value, json};

const AGENT: &str = "fake";

fn main_provider() -> Provider {
    Provider {
        api_type: "anthropic".into(),
        base_url: "https://llm.example".into(),
        headers: BTreeMap::from([("X-Org".to_owned(), "acme".to_owned())]),
    }
}

fn settings(providers: &[(&str, Provider)]) -> Settings {
    let agent = AgentSettings {
        command: Some("fake-agent".into()),
        providers: providers
            .iter()
            .map(|(id, provider)| ((*id).to_owned(), provider.clone()))
            .collect(),
        ..AgentSettings::default()
    };
    Settings {
        agents: BTreeMap::from([(AGENT.to_owned(), agent)]),
        ..Settings::default()
    }
}

struct Loop {
    machine: Machine,
    state: State,
    lines: Vec<Value>,
}

impl Loop {
    fn connect(version: Version, capabilities: Value, settings: Settings) -> Self {
        let mut state = State::new(settings, Vec::new());
        state.set_directory(PathBuf::from("/work/app"));
        state.set_selected_agent(SelectedAgent::Named { name: AGENT.into() });
        let mut machine = Machine::new(version, "fake-agent");
        let start = machine.start();
        let mut run = Loop {
            machine,
            state,
            lines: Vec::new(),
        };
        run.absorb(start);
        run.respond(1, initialize_result_with(capabilities));
        run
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

    /// Answer the last request of `method`.
    fn answer(&mut self, method: &str, result: Value) {
        let id = self.id_of(method);
        self.respond(id, result);
    }

    fn answer_error(&mut self, method: &str, code: i64, message: &str) {
        let id = self.id_of(method);
        let error = json!({ "code": code, "message": message });
        self.line(&json!({ "jsonrpc": "2.0", "id": id, "error": error }).to_string());
    }

    fn press(&mut self, name: &str) {
        let key = Key::parse(name).expect("a key name");
        self.state.update(Event::Key(key));
        self.absorb(Vec::new());
    }

    fn run(&mut self, id: &str) {
        let action = action::action(id).expect("the action exists");
        self.state.update(Event::Run(action));
        self.absorb(Vec::new());
    }

    /// Run `agent.restart` and do the handshake of a new agent process.
    fn restart(&mut self, capabilities: Value) {
        self.run("agent.restart");
        assert!(self.state.take_restart(), "the loop starts the agent again");
        self.state.update(Event::AgentStarting);
        self.machine = Machine::new(self.machine.version(), "fake-agent");
        self.lines.clear();
        let start = self.machine.start();
        self.absorb(start);
        self.respond(1, initialize_result_with(capabilities));
    }

    fn sent(&self, method: &str) -> Vec<&Value> {
        self.lines
            .iter()
            .filter(|line| line["method"] == method)
            .collect()
    }

    fn last(&self, method: &str) -> &Value {
        self.sent(method)
            .last()
            .copied()
            .unwrap_or_else(|| panic!("lott sent {method}"))
    }

    fn id_of(&self, method: &str) -> u64 {
        self.last(method)["id"].as_u64().expect("an ID")
    }

    fn position(&self, method: &str) -> usize {
        self.lines
            .iter()
            .position(|line| line["method"] == method)
            .unwrap_or_else(|| panic!("lott sent {method}"))
    }

    fn any_provider_method(&self) -> bool {
        self.lines.iter().any(|line| {
            line["method"]
                .as_str()
                .is_some_and(|method| method.starts_with("providers/"))
        })
    }

    /// The notes of the visible session, or of the first session when none shows.
    fn notes(&self) -> Vec<(NoteKind, String)> {
        let timeline = self
            .state
            .visible()
            .map(|session| session.timeline.items().to_vec())
            .unwrap_or_default();
        timeline
            .iter()
            .filter_map(|item| match item {
                Item::Note(note) => Some((note.kind, note.text.clone())),
                _ => None,
            })
            .chain(
                self.state
                    .pending_session_notes()
                    .iter()
                    .map(|note| (note.kind, note.text.clone())),
            )
            .collect()
    }

    /// The text of each row of the sheet.
    fn rows(&self) -> Vec<String> {
        let sheet = self.state.provider_sheet().expect("the sheet is open");
        sheet
            .rows
            .iter()
            .map(|row| match row {
                ProviderRow::Provider {
                    id,
                    current: Some((api_type, base_url)),
                    ..
                } => format!("{id}  {api_type}  {base_url}"),
                ProviderRow::Provider { id, .. } => format!("{id}  disabled"),
                ProviderRow::Message(text) => text.clone(),
            })
            .collect()
    }

    fn open_sheet(&mut self, providers: Value) {
        self.run("providers.view");
        self.answer("providers/list", json!({ "providers": providers }));
    }
}

fn listed() -> Value {
    json!([
        { "providerId": "main", "supported": ["anthropic"], "required": false,
          "current": { "apiType": "anthropic", "baseUrl": "https://llm.example" } },
        { "providerId": "alt", "supported": ["openai"], "required": false, "current": null },
    ])
}

// Scenario: providers > Provider settings at the start > Provider set after the handshake
fn provider_set_after_the_handshake(version: Version) {
    let mut run = Loop::connect(
        version,
        json!({ "providers": {} }),
        settings(&[("main", main_provider())]),
    );

    assert_eq!(
        run.last("providers/set")["params"],
        json!({
            "providerId": "main",
            "apiType": "anthropic",
            "baseUrl": "https://llm.example",
            "headers": { "X-Org": "acme" }
        })
    );
    assert!(run.position("providers/set") < run.position("session/new"));
    run.answer("providers/set", json!({}));
    assert!(run.notes().is_empty());
}

// Scenario: providers > Provider settings at the start > Agent without the capability
fn agent_without_the_capability(version: Version) {
    let mut run = Loop::connect(version, json!({}), settings(&[("main", main_provider())]));
    run.run("providers.view");

    assert!(!run.any_provider_method(), "{:?}", run.lines);
}

// Scenario: providers > Provider settings after a restart > Restart of the agent
fn restart_of_the_agent(version: Version) {
    let mut run = Loop::connect(
        version,
        json!({ "providers": {} }),
        settings(&[("main", main_provider())]),
    );
    assert_eq!(run.sent("providers/set").len(), 1);

    run.restart(json!({ "providers": {} }));

    assert_eq!(run.sent("providers/set").len(), 1);
    assert_eq!(run.last("providers/set")["params"]["providerId"], "main");
}

// Scenario: providers > Provider settings after a restart > Agent refuses
fn agent_refuses(version: Version) {
    let mut run = Loop::connect(
        version,
        json!({ "providers": {} }),
        settings(&[("main", main_provider())]),
    );
    run.answer_error("providers/set", -32602, "unknown provider");

    let notes = run.notes();
    assert_eq!(notes.len(), 1, "{notes:?}");
    assert_eq!(notes[0].0, NoteKind::Warning);
    assert!(notes[0].1.contains("main"), "{notes:?}");
    assert!(notes[0].1.contains("unknown provider"), "{notes:?}");
}

// Scenario: providers > Disable a provider > Disable a provider
fn disable_a_provider(version: Version) {
    let mut run = Loop::connect(version, json!({ "providers": {} }), Settings::default());
    run.open_sheet(listed());
    run.press("down");

    run.press("x");

    assert_eq!(
        run.last("providers/disable")["params"],
        json!({ "providerId": "alt" })
    );
    run.answer("providers/disable", json!({}));
    assert_eq!(run.sent("providers/list").len(), 2);
    run.answer(
        "providers/list",
        json!({ "providers": [
            { "providerId": "main", "supported": [], "required": false,
              "current": { "apiType": "anthropic", "baseUrl": "https://llm.example" } },
            { "providerId": "alt", "supported": [], "required": false },
        ] }),
    );
    assert_eq!(
        run.rows(),
        ["main  anthropic  https://llm.example", "alt  disabled"]
    );
}

// Scenario: providers > Disable a provider > Required provider
fn required_provider(version: Version) {
    let mut run = Loop::connect(version, json!({ "providers": {} }), Settings::default());
    run.open_sheet(json!([
        { "providerId": "main", "supported": [], "required": true,
          "current": { "apiType": "anthropic", "baseUrl": "https://llm.example" } },
    ]));

    run.press("x");

    assert!(run.sent("providers/disable").is_empty());
    assert_eq!(
        run.state.footer_message(),
        Some("A required provider cannot be disabled")
    );
}

// Scenario: providers > Disable a provider > Disable lasts until the restart
fn disable_lasts_until_the_restart(version: Version) {
    let mut run = Loop::connect(
        version,
        json!({ "providers": {} }),
        settings(&[("alt", main_provider())]),
    );
    run.open_sheet(listed());
    run.press("down");
    run.press("x");
    run.answer("providers/disable", json!({}));
    run.press("esc");

    run.restart(json!({ "providers": {} }));

    assert_eq!(run.last("providers/set")["params"]["providerId"], "alt");
}

// Scenario: providers > Disable a provider > Disable a provider
// An error of the agent keeps the row and shows the error text in the footer.
fn a_refused_disable_keeps_the_row(version: Version) {
    let mut run = Loop::connect(version, json!({ "providers": {} }), Settings::default());
    run.open_sheet(listed());
    run.press("down");
    run.press("x");

    run.answer_error("providers/disable", -32603, "boom");

    assert_eq!(run.state.footer_message(), Some("Error -32603: boom"));
    assert_eq!(run.rows().len(), 2);
}

// Scenario: providers > Provider settings at the start > Agent without the capability
// A provider of a different agent gives no request.
fn a_provider_of_a_different_agent_gives_no_request(version: Version) {
    let mut settings = settings(&[("main", main_provider())]);
    let agent = settings.agents.remove(AGENT).unwrap();
    settings.agents.insert("other".into(), agent);

    let run = Loop::connect(version, json!({ "providers": {} }), settings);

    assert!(run.sent("providers/set").is_empty());
}

in_both_versions!(
    provider_set_after_the_handshake,
    agent_without_the_capability,
    restart_of_the_agent,
    agent_refuses,
    disable_a_provider,
    required_provider,
    disable_lasts_until_the_restart,
    a_refused_disable_keeps_the_row,
    a_provider_of_a_different_agent_gives_no_request,
);
