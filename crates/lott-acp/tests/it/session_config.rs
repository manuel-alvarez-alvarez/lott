//! Wire and state loop tests for the `session-config` capability in both
//! versions of ACP.

use std::collections::BTreeMap;
use std::path::PathBuf;

use crate::common::{Machine, Output, Version};
use lott_core::action;
use lott_core::catalog::SelectedAgent;
use lott_core::model::{Item, NoteKind, Session};
use lott_core::settings::AgentSettings;
use lott_core::shell::Overlay;
use lott_core::{Event, Key, KeyCode, ModelCommand, OptionValue, Settings, State, ValuePickerRow};
use lott_fake_agent::{
    config_option_update, current_mode_update, initialize_result, initialize_result_with,
    session_update,
};
use serde_json::{Value, json};

struct Loop {
    machine: Machine,
    state: State,
    lines: Vec<Value>,
}

impl Loop {
    fn new(version: Version, session_result: Value) -> Self {
        Self::with(
            version,
            Settings::default(),
            None,
            initialize_result(Some("fake"), None),
            session_result,
        )
    }

    fn with(
        version: Version,
        settings: Settings,
        selected: Option<SelectedAgent>,
        init: Value,
        session_result: Value,
    ) -> Self {
        let mut machine = Machine::new(version, "fake-agent");
        let start = machine.start();
        let mut state = State::new(settings, Vec::new());
        state.set_directory(PathBuf::from("/work/app"));
        if let Some(selected) = selected {
            state.set_selected_agent(selected);
        }
        let mut this = Loop {
            machine,
            state,
            lines: Vec::new(),
        };
        this.absorb(start);
        this.respond(1, init);
        let id = this.id_of("session/new");
        this.respond(id, session_result);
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

    fn command(&mut self, command: ModelCommand) {
        let outputs = self.machine.command(command);
        self.absorb(outputs);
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

    fn run(&mut self, id: &str) {
        self.state
            .update(Event::Run(action::action(id).expect("action exists")));
        self.pump();
    }

    fn send(&mut self, text: &str) {
        for c in text.chars() {
            let k = if c == ' ' {
                Key::plain(KeyCode::Space)
            } else {
                Key::plain(KeyCode::Char(c))
            };
            self.state.update(Event::Key(k));
        }
        self.key("enter");
    }

    fn sent(&self, method: &str) -> Vec<&Value> {
        self.lines
            .iter()
            .filter(|line| line["method"] == method)
            .collect()
    }

    fn last(&self, method: &str) -> &Value {
        self.sent(method)
            .pop()
            .unwrap_or_else(|| panic!("no {method} was sent"))
    }

    fn id_of(&self, method: &str) -> u64 {
        self.last(method)["id"]
            .as_u64()
            .expect("a request has an ID")
    }

    fn count(&self, method: &str) -> usize {
        self.sent(method).len()
    }

    fn session(&self, id: &str) -> &Session {
        self.state
            .sessions()
            .get(&id.into())
            .expect("session exists")
    }

    fn notes(&self, id: &str) -> Vec<(NoteKind, String)> {
        self.session(id)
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

fn two_modes(current: &str) -> Value {
    json!({
        "currentModeId": current,
        "availableModes": [
            { "id": "default", "name": "Default" },
            { "id": "plan", "name": "Plan" }
        ]
    })
}

fn model_option(current: &str) -> Value {
    json!({
        "id": "model",
        "name": "Model",
        "category": "model",
        "type": "select",
        "currentValue": current,
        "options": [
            { "value": "opus", "name": "Opus" },
            { "value": "haiku", "name": "Haiku" }
        ]
    })
}

fn mode_option(id: &str, current: &str) -> Value {
    json!({
        "id": id,
        "name": "Mode",
        "category": "mode",
        "type": "select",
        "currentValue": current,
        "options": [
            { "value": "default", "name": "Default" },
            { "value": "plan", "name": "Plan" }
        ]
    })
}

fn effort_option(current: &str, values: &[(&str, &str)]) -> Value {
    let options: Vec<Value> = values
        .iter()
        .map(|(v, n)| json!({ "value": v, "name": n }))
        .collect();
    json!({
        "id": "effort",
        "name": "Thought level",
        "category": "thought_level",
        "type": "select",
        "currentValue": current,
        "options": options
    })
}

// Scenario: session-config > Source of the options > Agent gives config options and modes
// Only v1: the scenario names `modes`, and a v2 setup result gives no mode option from
// `modes` (acp-v2, Methods that version 2 does not have).
#[test]
fn config_options_win_over_modes_in_config_list() {
    let version = Version::V1;
    let mut run = Loop::new(
        version,
        json!({
            "sessionId": "s1",
            "configOptions": [model_option("opus")],
            "modes": two_modes("default"),
        }),
    );

    run.run("session.config");
    let rows = run.state.config_list().unwrap().rows;
    let names: Vec<&str> = rows.iter().map(|r| r.name.as_str()).collect();
    let ids: Vec<&str> = rows.iter().map(|r| r.id.as_str()).collect();

    assert_eq!(ids, vec!["model"]);
    assert!(!names.contains(&"Mode"));
}

// Scenario: session-config > Source of the options > Agent gives only modes
// Only v1: a v2 setup result gives no mode option from `modes` (acp-v2, Methods
// that version 2 does not have).
#[test]
fn legacy_modes_become_one_synthetic_mode_option() {
    let version = Version::V1;
    let mut run = Loop::new(
        version,
        json!({
            "sessionId": "s1",
            "modes": two_modes("default"),
        }),
    );

    run.run("session.config");
    let rows = run.state.config_list().unwrap().rows;

    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].id, "mode");
    assert_eq!(rows[0].name, "Mode");
    assert_eq!(rows[0].value_name, "Default");
}

// Scenario: session-config > Config options that arrive later > Config options replace the synthetic option
// Only v1: the scenario names `session/set_mode`, and v2 has no synthetic option
// from `modes` (acp-v2, Methods that version 2 does not have).
#[test]
fn config_option_update_replaces_synthetic_option_and_uses_set_config_option() {
    let version = Version::V1;
    let mut run = Loop::new(
        version,
        json!({
            "sessionId": "s1",
            "modes": two_modes("default"),
        }),
    );
    run.line(&config_option_update(
        "s1",
        json!([mode_option("approval", "default")]),
    ));

    run.run("session.config");
    let ids: Vec<String> = run
        .state
        .config_list()
        .unwrap()
        .rows
        .into_iter()
        .map(|r| r.id)
        .collect();
    assert_eq!(ids, vec!["approval"]);

    run.key("shift+tab");
    assert_eq!(run.count("session/set_config_option"), 1);
    assert_eq!(run.count("session/set_mode"), 0);
    assert_eq!(
        run.last("session/set_config_option")["params"],
        json!({ "sessionId": "s1", "configId": "approval", "value": "plan" })
    );
}

// Scenario: session-config > Config options that arrive later > Mode update for the synthetic option
// Only v1: `current_mode_update` and `modes` do not exist in v2.
#[test]
fn current_mode_update_updates_the_synthetic_option_in_footer() {
    let version = Version::V1;
    let mut run = Loop::new(
        version,
        json!({
            "sessionId": "s1",
            "modes": two_modes("default"),
        }),
    );

    run.line(&current_mode_update("s1", "plan"));

    assert_eq!(
        run.state.footer_option("mode"),
        Some(("Plan".to_owned(), false))
    );
}

// Scenario: session-config > Config options that arrive later > Mode update with config options
// Only v1: `current_mode_update` and `modes` do not exist in v2.
#[test]
fn current_mode_update_is_ignored_when_session_has_config_options() {
    let version = Version::V1;
    let mut run = Loop::new(
        version,
        json!({
            "sessionId": "s1",
            "configOptions": [mode_option("mode", "default")],
            "modes": two_modes("default"),
        }),
    );

    run.line(&current_mode_update("s1", "plan"));

    assert_eq!(
        run.state.footer_option("mode"),
        Some(("Default".to_owned(), false))
    );
}

// Scenario: session-config > Each list replaces the full list > Option leaves the list
fn config_option_update_removes_dropped_option_from_config_list_and_footer(version: Version) {
    let mut run = Loop::new(
        version,
        json!({
            "sessionId": "s1",
            "configOptions": [
                model_option("opus"),
                effort_option("high", &[("low", "low"), ("high", "high")])
            ],
        }),
    );
    run.run("session.config");
    assert_eq!(run.state.config_list().unwrap().rows.len(), 2);

    run.line(&config_option_update("s1", json!([model_option("opus")])));

    let ids: Vec<String> = run
        .state
        .config_list()
        .unwrap()
        .rows
        .into_iter()
        .map(|r| r.id)
        .collect();
    assert_eq!(ids, vec!["model"]);
    assert_eq!(run.state.footer_option("thought_level"), None);
}

// Scenario: session-config > Each list replaces the full list > Change of the model changes the levels
fn model_set_response_replaces_thought_level_values(version: Version) {
    let mut run = Loop::new(
        version,
        json!({
            "sessionId": "s1",
            "configOptions": [
                model_option("haiku"),
                effort_option("medium", &[("low", "low"), ("medium", "medium"), ("high", "high")])
            ],
        }),
    );

    run.send("/model opus");
    let id = run.id_of("session/set_config_option");
    run.respond(
        id,
        json!({
            "configOptions": [
                model_option("opus"),
                effort_option("high", &[("low", "low"), ("high", "high")])
            ]
        }),
    );

    run.send("/thinking");
    let picker = run.state.value_picker().unwrap();
    let values: Vec<&str> = picker
        .rows
        .iter()
        .filter_map(|r| match r {
            ValuePickerRow::Value { id, .. } => Some(id.as_str()),
            ValuePickerRow::Heading(_) => None,
        })
        .collect();
    assert_eq!(values, vec!["low", "high"]);
}

// Scenario: session-config > Order of the values > Values in groups
fn grouped_values_keep_group_and_value_order(version: Version) {
    let grouped = json!({
        "id": "mode",
        "name": "Mode",
        "category": "mode",
        "type": "select",
        "currentValue": "read-only",
        "options": [
            {
                "group": "sandbox",
                "name": "Sandbox",
                "options": [
                    { "value": "read-only", "name": "Read only" },
                    { "value": "workspace-write", "name": "Workspace write" }
                ]
            },
            {
                "group": "profiles",
                "name": "Profiles",
                "options": [
                    { "value": "strict", "name": "Strict" }
                ]
            }
        ]
    });
    let mut run = Loop::new(
        version,
        json!({
            "sessionId": "s1",
            "configOptions": [grouped],
        }),
    );

    run.send("/mode");
    let picker = run.state.value_picker().unwrap();
    let ids: Vec<&str> = picker
        .rows
        .iter()
        .filter_map(|r| match r {
            ValuePickerRow::Value { id, .. } => Some(id.as_str()),
            ValuePickerRow::Heading(_) => None,
        })
        .collect();
    assert_eq!(ids, vec!["read-only", "workspace-write", "strict"]);
}

// Scenario: session-config > Set request > Set a model
fn selecting_a_model_sends_set_config_option(version: Version) {
    let mut run = Loop::new(
        version,
        json!({
            "sessionId": "s1",
            "configOptions": [model_option("haiku")],
        }),
    );

    run.key("alt+m");
    run.key("up");
    run.key("enter");

    assert_eq!(
        run.last("session/set_config_option")["params"],
        json!({ "sessionId": "s1", "configId": "model", "value": "opus" })
    );
}

// Scenario: transcript > Note of a request error > Error of a config option
fn a_refused_option_writes_the_error_note_and_the_footer_message(version: Version) {
    let mut run = Loop::new(
        version,
        json!({
            "sessionId": "s1",
            "configOptions": [model_option("haiku")],
        }),
    );
    run.key("alt+m");
    run.key("up");
    run.key("enter");
    let id = run.id_of("session/set_config_option");

    run.respond_error(id, -32602, "unknown value");

    assert_eq!(
        run.state.footer_message(),
        Some("Error -32602: unknown value")
    );
    let notes: Vec<String> = run
        .state
        .visible()
        .unwrap()
        .timeline
        .items()
        .iter()
        .filter_map(|item| match item {
            lott_core::model::Item::Note(note) => Some(note.text.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(notes, ["Error -32602: unknown value"]);
}

// Scenario: session-config > Set request > Set a legacy mode
// Only v1: v2 does not send `session/set_mode` (acp-v2, Methods that version 2
// does not have).
#[test]
fn selecting_a_legacy_mode_sends_set_mode_and_updates_footer_after_result() {
    let version = Version::V1;
    let mut run = Loop::new(
        version,
        json!({
            "sessionId": "s1",
            "modes": two_modes("default"),
        }),
    );

    run.key("shift+tab");
    assert_eq!(
        run.last("session/set_mode")["params"],
        json!({ "sessionId": "s1", "modeId": "plan" })
    );
    assert_eq!(run.count("session/set_config_option"), 0);

    let id = run.id_of("session/set_mode");
    run.respond(id, json!({}));

    assert_eq!(
        run.state.footer_option("mode"),
        Some(("Plan".to_owned(), false))
    );
}

// Scenario: session-config > Set request > Agent refuses the value
fn refused_set_request_keeps_value_and_shows_error_in_footer(version: Version) {
    let mut run = Loop::new(
        version,
        json!({
            "sessionId": "s1",
            "configOptions": [mode_option("mode", "default")],
        }),
    );

    run.key("shift+tab");
    let id = run.id_of("session/set_config_option");
    run.respond_error(id, -32602, "unknown value");

    assert_eq!(
        run.state.footer_message(),
        Some("Error -32602: unknown value")
    );
    assert_eq!(
        run.state.footer_option("mode"),
        Some(("Default".to_owned(), false))
    );
}

// Scenario: session-config > Boolean options > Boolean mode option
fn shift_tab_on_boolean_mode_option_sends_boolean_set_config_option(version: Version) {
    let mut run = Loop::new(
        version,
        json!({
            "sessionId": "s1",
            "configOptions": [{
                "id": "plan_mode",
                "name": "Plan mode",
                "category": "mode",
                "type": "boolean",
                "currentValue": false
            }],
        }),
    );

    run.key("shift+tab");

    assert_eq!(
        run.last("session/set_config_option")["params"],
        json!({
            "sessionId": "s1",
            "configId": "plan_mode",
            "type": "boolean",
            "value": true
        })
    );
}

// Scenario: session-config > Change a value in the config list > Boolean option
fn space_on_boolean_row_in_config_list_toggles_and_keeps_list_open(version: Version) {
    let mut run = Loop::new(
        version,
        json!({
            "sessionId": "s1",
            "configOptions": [{
                "id": "fast",
                "name": "Fast mode",
                "type": "boolean",
                "currentValue": false
            }],
        }),
    );

    run.run("session.config");
    run.key("space");

    assert_eq!(
        run.last("session/set_config_option")["params"],
        json!({
            "sessionId": "s1",
            "configId": "fast",
            "type": "boolean",
            "value": true
        })
    );
    assert_eq!(run.state.views().overlay(), Some(Overlay::ConfigList));
    assert_eq!(run.state.config_list().unwrap().filter, "");
}

// Scenario: session-config > Note for a change by the agent > Agent changes a legacy mode
// Only v1: `current_mode_update` and `modes` do not exist in v2.
#[test]
fn current_mode_update_on_synthetic_option_writes_mode_note() {
    let version = Version::V1;
    let mut run = Loop::new(
        version,
        json!({
            "sessionId": "s1",
            "modes": two_modes("plan"),
        }),
    );

    run.line(&current_mode_update("s1", "default"));

    assert_eq!(
        run.notes("s1"),
        vec![(NoteKind::Information, "Mode: Plan → Default".to_owned())]
    );
}

// Scenario: session-config > Change that the user asked for > User changes the mode
fn user_initiated_mode_change_writes_no_note(version: Version) {
    let mut run = Loop::new(
        version,
        json!({
            "sessionId": "s1",
            "configOptions": [mode_option("mode", "default")],
        }),
    );

    run.key("shift+tab");
    let id = run.id_of("session/set_config_option");
    run.respond(
        id,
        json!({ "configOptions": [mode_option("mode", "plan")] }),
    );

    assert!(run.notes("s1").is_empty());
}

// Scenario: session-config > Change that the user asked for > Update while a set request is pending
fn config_option_update_while_set_request_is_pending_writes_no_note(version: Version) {
    let mut run = Loop::new(
        version,
        json!({
            "sessionId": "s1",
            "configOptions": [mode_option("mode", "default"), model_option("opus")],
        }),
    );

    run.send("/model haiku");
    run.line(&config_option_update(
        "s1",
        json!([mode_option("mode", "plan"), model_option("haiku")]),
    ));

    assert!(run.notes("s1").is_empty());
}

// Scenario: session-config > Session defaults > Stored session
fn opening_a_stored_session_applies_no_session_defaults(version: Version) {
    let mut settings = Settings::default();
    let mut defaults = BTreeMap::new();
    defaults.insert("mode".into(), "plan".into());
    settings.agents.insert(
        "claude".into(),
        AgentSettings {
            command: Some("fake-agent".into()),
            session_defaults: defaults,
            ..AgentSettings::default()
        },
    );
    let mut run = Loop::with(
        version,
        settings,
        Some(SelectedAgent::Named {
            name: "claude".into(),
        }),
        initialize_result_with(json!({ "loadSession": true })),
        json!({ "sessionId": "s1", "configOptions": [mode_option("mode", "plan")] }),
    );
    assert_eq!(run.count("session/set_config_option"), 0);

    run.command(ModelCommand::OpenSession {
        id: "s2".into(),
        cwd: PathBuf::from("/work/app"),
        additional_directories: Vec::new(),
    });
    // In v2, `lott` opens a stored session with `session/resume`.
    let load = match version {
        Version::V1 => "session/load",
        Version::V2 => "session/resume",
    };
    let id = run.id_of(load);
    run.respond(
        id,
        json!({ "configOptions": [mode_option("mode", "default")] }),
    );

    assert_eq!(run.count("session/set_config_option"), 0);
    assert_eq!(run.count("session/set_mode"), 0);
}

fn set_option_for_a_child_session_sends_nothing(version: Version) {
    let mut run = Loop::new(version, json!({ "sessionId": "s1" }));
    run.line(&session_update(
        "s1",
        json!({ "sessionUpdate": "subagent_update", "sessionId": "c1" }),
    ));
    run.line(&config_option_update("c1", json!([model_option("haiku")])));

    run.command(ModelCommand::SetOption {
        session: "c1".into(),
        option: "model".into(),
        value: OptionValue::Select("opus".into()),
    });

    assert_eq!(run.count("session/set_config_option"), 0);
    assert_eq!(run.count("session/set_mode"), 0);
}

in_both_versions!(
    config_option_update_removes_dropped_option_from_config_list_and_footer,
    model_set_response_replaces_thought_level_values,
    grouped_values_keep_group_and_value_order,
    selecting_a_model_sends_set_config_option,
    a_refused_option_writes_the_error_note_and_the_footer_message,
    refused_set_request_keeps_value_and_shows_error_in_footer,
    shift_tab_on_boolean_mode_option_sends_boolean_set_config_option,
    space_on_boolean_row_in_config_list_toggles_and_keeps_list_open,
    user_initiated_mode_change_writes_no_note,
    config_option_update_while_set_request_is_pending_writes_no_note,
    opening_a_stored_session_applies_no_session_defaults,
    set_option_for_a_child_session_sends_nothing,
);
