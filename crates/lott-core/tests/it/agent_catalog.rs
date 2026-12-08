//! The state rules of the `agent-catalog` capability: the agent picker,
//! row ordering, readiness, filtering, selection, failure hints and one-agent
//! lifecycle, through the public interface of `lott-core`.

use std::collections::BTreeMap;

use lott_core::catalog::{
    AgentRowKind, RegistryAvailability, RegistryEntry, RegistryStatus, SelectedAgent,
    is_valid_agent_name, named_agent_command,
};
use lott_core::settings::{AgentSettings, Protocol};
use lott_core::shell::{Focus, Overlay};
use lott_core::{
    AgentCommand, AgentEvent, AgentFailure, Connection, Event, Exit, FailureKind, Key, Settings,
    State,
};

fn key(name: &str) -> Event {
    Event::Key(Key::parse(name).expect("a valid key name"))
}

fn press(state: &mut State, names: &[&str]) {
    for name in names {
        state.update(key(name));
    }
}

fn typed(state: &mut State, text: &str) {
    for c in text.chars() {
        let name = if c == ' ' {
            "space".to_owned()
        } else {
            c.to_string()
        };
        state.update(key(&name));
    }
}

fn agent(command: &str) -> AgentSettings {
    AgentSettings {
        command: Some(command.to_owned()),
        ..AgentSettings::default()
    }
}

fn settings_with_agents(entries: &[(&str, AgentSettings)]) -> Settings {
    Settings {
        agents: entries
            .iter()
            .map(|(name, agent)| ((*name).to_owned(), agent.clone()))
            .collect(),
        ..Settings::default()
    }
}

fn registry_entry(
    id: &str,
    name: &str,
    version: &str,
    availability: RegistryAvailability,
) -> RegistryEntry {
    RegistryEntry {
        id: id.to_owned(),
        name: name.to_owned(),
        version: version.to_owned(),
        description: None,
        quarantine: None,
        license: None,
        plan: None,
        availability,
    }
}

// Scenario: agent-catalog > Agent picker > Order of the rows
#[test]
fn picker_lists_named_agents_alphabetically_then_registry_agents_by_name_case_insensitively() {
    let settings =
        settings_with_agents(&[("zed", agent("zed-agent")), ("fake", agent("fake-agent"))]);
    let mut state = State::new(settings, Vec::new());
    state.open_agent_picker();
    state.set_registry_entries(vec![
        registry_entry(
            "auggie",
            "Auggie CLI",
            "0.37.0",
            RegistryAvailability::Package,
        ),
        registry_entry(
            "amp-acp",
            "Amp",
            "0.13.0",
            RegistryAvailability::Binary {
                installed_version: None,
            },
        ),
        // Hidden by the configured named agent `fake`.
        registry_entry("fake", "AAA Hidden", "1.0.0", RegistryAvailability::Package),
    ]);

    assert_eq!(state.focus(), Focus::Overlay(Overlay::AgentPicker));
    let view = state.agent_picker().expect("the agent picker is open");
    let names: Vec<&str> = view.rows.iter().map(|row| row.name.as_str()).collect();
    assert_eq!(names, ["fake", "zed", "Amp", "Auggie CLI"]);
}

// Scenario: agent-catalog > Agent picker > No agent at all
#[test]
fn empty_picker_shows_guidance_and_escape_quits_with_status_0() {
    let mut settings = Settings::default();
    settings.registry.enabled = false;
    let mut state = State::new(settings, Vec::new());
    state.open_agent_picker();

    let view = state.agent_picker().expect("the agent picker is open");
    assert!(view.rows.is_empty());
    assert_eq!(
        view.empty_message(),
        Some("No agents. Add [agents.<name>] to the configuration.")
    );

    press(&mut state, &["esc"]);
    assert_eq!(state.exit(), Some(Exit::Quit));
    assert_eq!(state.exit().unwrap().status(), 0);
}

// Scenario: agent-catalog > Readiness > Readiness table
#[test]
fn each_row_shows_the_first_matching_readiness_of_the_table() {
    let settings = settings_with_agents(&[("fake", agent("fake-agent"))]);
    let mut state = State::new(settings, Vec::new());
    state.open_agent_picker();
    state.set_registry_entries(vec![
        // 1. Quarantined wins even when also unavailable.
        RegistryEntry {
            id: "q-agent".into(),
            name: "A Quarantined".into(),
            version: "1.0.0".into(),
            description: None,
            quarantine: Some("Broken wheel".into()),
            license: None,
            plan: None,
            availability: RegistryAvailability::Unavailable(vec!["needs npx".into()]),
        },
        // 3. First reason is `needs npx`.
        registry_entry(
            "npx-missing",
            "B Needs Npx",
            "1.0.0",
            RegistryAvailability::Unavailable(vec![
                "needs npx".into(),
                "no build for linux-x86_64".into(),
            ]),
        ),
        // 4. First reason is `needs uvx`.
        registry_entry(
            "uvx-missing",
            "C Needs Uvx",
            "1.0.0",
            RegistryAvailability::Unavailable(vec!["needs uvx".into()]),
        ),
        // 5. Different first reason -> `not available here`.
        registry_entry(
            "no-build",
            "D No Build",
            "1.0.0",
            RegistryAvailability::Unavailable(vec![
                "no build for linux-aarch64-musl".into(),
                "needs npx".into(),
            ]),
        ),
        // 6. Kind is `npx` or `uvx` -> `ready`.
        registry_entry(
            "pkg-ready",
            "E Package Ready",
            "1.0.0",
            RegistryAvailability::Package,
        ),
        // 7. Kind is `binary` and index version is installed -> `ready`.
        registry_entry(
            "bin-ready",
            "F Binary Ready",
            "0.13.0",
            RegistryAvailability::Binary {
                installed_version: Some("0.13.0".into()),
            },
        ),
        // 8. Kind is `binary` and older version is installed -> `update <version>`.
        registry_entry(
            "bin-update",
            "G Binary Update",
            "0.13.0",
            RegistryAvailability::Binary {
                installed_version: Some("0.12.0".into()),
            },
        ),
        // 9. Kind is `binary` and no version is installed -> `not installed`.
        registry_entry(
            "bin-none",
            "H Binary Not Installed",
            "0.13.0",
            RegistryAvailability::Binary {
                installed_version: None,
            },
        ),
    ]);

    let view = state.agent_picker().expect("the agent picker is open");
    let readiness: Vec<(&str, &str)> = view
        .rows
        .iter()
        .map(|row| (row.id.as_str(), row.readiness.as_str()))
        .collect();
    assert_eq!(
        readiness,
        [
            ("fake", "ready"),
            ("q-agent", "quarantined: Broken wheel"),
            ("npx-missing", "needs npx"),
            ("uvx-missing", "needs uvx"),
            ("no-build", "not available here"),
            ("pkg-ready", "ready"),
            ("bin-ready", "ready"),
            ("bin-update", "update 0.13.0"),
            ("bin-none", "not installed"),
        ]
    );
}

// Scenario: agent-catalog > Readiness > Newer version in the index
#[test]
fn an_installed_older_version_shows_update_with_the_index_version() {
    let mut state = State::new(Settings::default(), Vec::new());
    state.open_agent_picker();
    state.set_registry_entries(vec![registry_entry(
        "amp-acp",
        "Amp",
        "0.13.0",
        RegistryAvailability::Binary {
            installed_version: Some("0.12.0".into()),
        },
    )]);

    let view = state.agent_picker().expect("the agent picker is open");
    assert_eq!(view.rows.len(), 1);
    assert_eq!(view.rows[0].readiness, "update 0.13.0");
}

// Scenario: agent-catalog > Use of the agent picker > Filter by ID
#[test]
fn typing_filters_rows_by_name_and_id_case_insensitively() {
    let mut state = State::new(Settings::default(), Vec::new());
    state.open_agent_picker();
    state.set_registry_entries(vec![
        registry_entry(
            "amp-acp",
            "Amp",
            "0.13.0",
            RegistryAvailability::Binary {
                installed_version: None,
            },
        ),
        registry_entry(
            "auggie",
            "Auggie CLI",
            "0.37.0",
            RegistryAvailability::Package,
        ),
    ]);

    typed(&mut state, "ACP");

    let view = state.agent_picker().expect("the agent picker is open");
    let names: Vec<&str> = view.rows.iter().map(|row| row.name.as_str()).collect();
    assert_eq!(names, ["Amp"]);

    typed(&mut state, "zzz");
    let view = state.agent_picker().expect("the agent picker is open");
    assert!(view.rows.is_empty());
    assert_eq!(view.empty_message(), Some("No agent matches"));

    press(&mut state, &["backspace", "backspace", "backspace"]);
    let view = state.agent_picker().expect("the agent picker is open");
    assert_eq!(view.rows.len(), 1);
    assert_eq!(view.rows[0].name, "Amp");
}

#[test]
fn accepting_a_named_agent_in_the_picker_starts_it_and_sets_its_identity() {
    let mut fake = agent("fake-agent");
    fake.args = vec!["--flag".into(), "two words".into()];
    fake.env = BTreeMap::from([("FAKE_MODE".into(), "b".into())]);
    let settings = settings_with_agents(&[("fake", fake), ("zed", agent("zed-agent"))]);
    let mut state = State::new(settings, Vec::new());
    state.open_agent_picker();
    assert_eq!(state.connection(), &Connection::Unselected);

    press(&mut state, &["enter"]);

    assert_eq!(state.agent_picker(), None);
    assert_eq!(state.focus(), Focus::Composer);
    assert_eq!(state.connection(), &Connection::Connecting);
    assert_eq!(state.agent_identity(), Some("fake".to_owned()));
    assert_eq!(
        state.take_start_agent(),
        Some(AgentCommand {
            program: "fake-agent".into(),
            args: vec!["--flag".into(), "two words".into()],
            env: BTreeMap::from([("FAKE_MODE".into(), "b".into())]),
            protocol: Default::default(),
        })
    );
    // Once started, the picker must not open again.
    state.open_agent_picker();
    assert_eq!(state.agent_picker(), None);
}

#[test]
fn registry_entries_arriving_keep_filter_and_selection() {
    let settings = settings_with_agents(&[
        ("alpha", agent("alpha-agent")),
        ("beta", agent("beta-agent")),
    ]);
    let mut state = State::new(settings, Vec::new());
    state.open_agent_picker();
    state.set_registry_status(RegistryStatus::Loading);
    press(&mut state, &["down"]);
    assert_eq!(state.agent_picker().unwrap().selected, 1);

    state.set_registry_status(RegistryStatus::Idle);
    state.set_registry_entries(vec![registry_entry(
        "amp-acp",
        "Amp",
        "0.13.0",
        RegistryAvailability::Package,
    )]);

    let view = state.agent_picker().unwrap();
    assert_eq!(view.selected, 1);
    assert_eq!(view.rows[view.selected].id, "beta");
}

// Scenario: agent-catalog > One agent for each run > No agent change in the palette
#[test]
fn the_command_palette_has_no_action_that_opens_the_agent_picker() {
    let settings = settings_with_agents(&[("fake", agent("fake-agent"))]);
    let mut state = State::new(settings, Vec::new());
    state.set_selected_agent(SelectedAgent::Named {
        name: "fake".into(),
    });
    state.update(Event::Agent(AgentEvent::Connected {
        name: "Fake Agent".into(),
    }));

    press(&mut state, &["ctrl+p"]);
    let palette = state.palette().expect("the palette is open");
    for row in &palette.rows {
        let id = row.action.id;
        let desc = row.action.description.to_lowercase();
        assert!(
            !id.contains("pick") || id == "theme.pick",
            "unexpected picker action in palette: {id}"
        );
        assert!(
            !desc.contains("agent picker") && !desc.contains("change agent"),
            "unexpected agent switch action: {id}: {desc}"
        );
    }

    // Even attempting to open the picker after an agent started does nothing.
    state.open_agent_picker();
    assert_eq!(state.agent_picker(), None);
}

#[test]
fn failure_hints_for_missing_named_agent_distinguish_path_and_slash() {
    let mut state = State::new(Settings::default(), Vec::new());
    state.set_selected_agent(SelectedAgent::Named {
        name: "fake".into(),
    });
    state.update(Event::Agent(AgentEvent::Failed(AgentFailure {
        kind: FailureKind::Start {
            program: "no-such-program".into(),
            error: "No such file or directory".into(),
            not_found: true,
        },
        error_output: Vec::new(),
    })));
    assert_eq!(
        state.failure_hints(),
        vec!["Looked for no-such-program in PATH"]
    );

    let mut state_with_slash = State::new(Settings::default(), Vec::new());
    state_with_slash.set_selected_agent(SelectedAgent::Named {
        name: "fake".into(),
    });
    state_with_slash.update(Event::Agent(AgentEvent::Failed(AgentFailure {
        kind: FailureKind::Start {
            program: "/opt/missing/agent".into(),
            error: "No such file or directory".into(),
            not_found: true,
        },
        error_output: Vec::new(),
    })));
    assert_eq!(
        state_with_slash.failure_hints(),
        vec!["Looked for /opt/missing/agent"]
    );

    // Non-NotFound errors (e.g. Permission denied) do not add `Looked for`.
    let mut state_perm = State::new(Settings::default(), Vec::new());
    state_perm.set_selected_agent(SelectedAgent::Named {
        name: "fake".into(),
    });
    state_perm.update(Event::Agent(AgentEvent::Failed(AgentFailure {
        kind: FailureKind::Start {
            program: "no-exec".into(),
            error: "Permission denied".into(),
            not_found: false,
        },
        error_output: Vec::new(),
    })));
    assert!(state_perm.failure_hints().is_empty());
}

#[test]
fn named_agent_validation_and_command_building_obey_the_spec() {
    assert!(is_valid_agent_name("fake"));
    assert!(is_valid_agent_name("claude-acp"));
    assert!(is_valid_agent_name("a1-2b"));
    assert!(!is_valid_agent_name(""));
    assert!(!is_valid_agent_name("My_Agent"));
    assert!(!is_valid_agent_name("1agent"));
    assert!(!is_valid_agent_name("-agent"));
    assert!(!is_valid_agent_name("a_b"));

    let mut entry = agent("fake-agent --flag");
    entry.args = vec!["~/dir".into(), "$HOME".into()];
    let cmd = named_agent_command(&entry, Protocol::V1).expect("command");
    assert_eq!(cmd.program, "fake-agent --flag");
    assert_eq!(cmd.args, ["~/dir", "$HOME"]);

    let empty = AgentSettings::default();
    assert_eq!(named_agent_command(&empty, Protocol::V1), None);

    let view_row_check = AgentRowKind::Named {
        command: "fake-agent".into(),
    };
    assert_eq!(
        view_row_check,
        AgentRowKind::Named {
            command: "fake-agent".into()
        }
    );
}
