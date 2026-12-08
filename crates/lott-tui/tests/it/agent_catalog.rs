//! View tests of the `agent-catalog` capability on a backend in memory.

use lott_core::catalog::{RegistryAvailability, RegistryEntry, RegistryStatus, SelectedAgent};
use lott_core::settings::AgentSettings;
use lott_core::{AgentEvent, AgentFailure, Event, FailureKind, Note, Settings, State};
use ratatui::Terminal;
use ratatui::backend::TestBackend;

fn screen(state: &State, width: u16, height: u16) -> String {
    let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
    terminal
        .draw(|frame| lott_tui::view(state, frame))
        .expect("the screen draws");
    let buffer = terminal.backend().buffer();
    (0..height)
        .map(|y| {
            (0..width)
                .map(|x| buffer[(x, y)].symbol())
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join("\n")
}

// Scenario: agent-catalog > Rows of the agent picker > Registry row
#[test]
fn registry_row_shows_name_version_readiness_and_description() {
    let mut settings = Settings::default();
    settings.agents.insert(
        "fake".into(),
        AgentSettings {
            command: Some("fake-agent".into()),
            ..AgentSettings::default()
        },
    );
    let mut state = State::new(settings, Vec::new());
    state.open_agent_picker();
    state.set_registry_entries(vec![
        RegistryEntry {
            id: "amp-acp".into(),
            name: "Amp".into(),
            version: "0.13.0".into(),
            description: Some(
                "ACP wrapper for Amp - the frontier coding agent\nSecond line".into(),
            ),
            quarantine: None,
            license: None,
            plan: None,
            availability: RegistryAvailability::Binary {
                installed_version: None,
            },
        },
        RegistryEntry {
            id: "plain".into(),
            name: "Plain Agent".into(),
            version: "1.0.0".into(),
            description: None,
            quarantine: None,
            license: None,
            plan: None,
            availability: RegistryAvailability::Package,
        },
    ]);

    let text = screen(&state, 100, 20);
    let fake_row = text
        .lines()
        .find(|line| line.contains("fake-agent"))
        .expect("named agent row");
    assert!(
        fake_row.contains("fake") && fake_row.contains("fake-agent") && fake_row.contains("ready"),
        "{fake_row}"
    );

    let amp_row = text
        .lines()
        .find(|line| line.contains("Amp"))
        .expect("registry row");
    assert!(amp_row.contains("0.13.0"), "{amp_row}");
    assert!(amp_row.contains("not installed"), "{amp_row}");
    assert!(
        amp_row.contains("ACP wrapper for Amp - the frontier coding agent"),
        "{amp_row}"
    );
    assert!(!text.contains("Second line"), "{text}");

    let plain_row = text
        .lines()
        .find(|line| line.contains("Plain Agent"))
        .expect("plain row");
    assert!(
        plain_row.contains("1.0.0") && plain_row.contains("ready"),
        "{plain_row}"
    );
}

// Scenario: agent-catalog > Rows of the agent picker > Narrow screen
#[test]
fn narrow_screen_keeps_each_picker_row_to_one_line_with_ellipsis() {
    let description = "A".repeat(90);
    let mut state = State::new(Settings::default(), Vec::new());
    state.open_agent_picker();
    state.set_registry_entries(vec![RegistryEntry {
        id: "amp-acp".into(),
        name: "Amp".into(),
        version: "0.13.0".into(),
        description: Some(description.clone()),
        quarantine: None,
        license: None,
        plan: None,
        availability: RegistryAvailability::Binary {
            installed_version: None,
        },
    }]);

    let text = screen(&state, 40, 12);
    let rows_with_amp: Vec<&str> = text
        .lines()
        .filter(|line| line.contains("Amp") || line.contains("AAA"))
        .collect();
    assert_eq!(rows_with_amp.len(), 1, "expected 1 screen row:\n{text}");
    // The readiness is the fact at the right edge. The description ends with `…`.
    let row = rows_with_amp[0].trim_end_matches([' ', '│']);
    assert!(row.ends_with("not installed"), "{row:?}");
    assert!(
        row.contains("…  not installed"),
        "expected ellipsis in {row:?}"
    );

    // ASCII mode uses `...`.
    let mut ascii_settings = Settings::default();
    ascii_settings.ui.ascii = true;
    let mut ascii_state = State::new(ascii_settings, Vec::new());
    ascii_state.open_agent_picker();
    ascii_state.set_registry_entries(vec![RegistryEntry {
        id: "amp-acp".into(),
        name: "Amp".into(),
        version: "0.13.0".into(),
        description: Some(description),
        quarantine: None,
        license: None,
        plan: None,
        availability: RegistryAvailability::Binary {
            installed_version: None,
        },
    }]);
    let ascii_text = screen(&ascii_state, 40, 12);
    let ascii_row = ascii_text
        .lines()
        .find(|line| line.contains("Amp"))
        .expect("ascii row")
        .trim_end_matches([' ', '|']);
    assert!(
        ascii_row.contains("...  not installed"),
        "expected ASCII ellipsis before the fact in {ascii_row:?}"
    );
}

#[test]
fn picker_shows_empty_message_status_line_and_config_notes() {
    let mut state = State::new(
        Settings::default(),
        vec![Note::warning("agents.My_Agent: name is not valid")],
    );
    state.open_agent_picker();
    state.set_registry_status(RegistryStatus::Unreachable);

    let text = screen(&state, 70, 14);
    assert!(text.contains("Registry not reachable"), "{text}");
    assert!(
        text.contains("No agents. Add [agents.<name>] to the configuration."),
        "{text}"
    );
    assert!(
        text.contains("agents.My_Agent: name is not valid"),
        "{text}"
    );
}

#[test]
fn start_view_shows_failure_hint_for_missing_named_agent() {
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

    let text = screen(&state, 70, 12);
    assert!(text.contains("Agent failed to start"), "{text}");
    assert!(
        text.contains("Looked for no-such-program in PATH"),
        "{text}"
    );
}
