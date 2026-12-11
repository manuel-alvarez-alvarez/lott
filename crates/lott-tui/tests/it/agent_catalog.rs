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

fn marked_state() -> State {
    marked_state_with(Settings::default())
}

fn marked_state_with(mut settings: Settings) -> State {
    settings.agents.insert(
        "fake".into(),
        AgentSettings {
            command: Some("fake-agent".into()),
            ..AgentSettings::default()
        },
    );
    let mut state = State::new(settings, Vec::new());
    state.open_agent_picker();
    let entry = |id: &str, name: &str, availability| RegistryEntry {
        id: id.into(),
        name: name.into(),
        version: "0.13.0".into(),
        availability,
        ..RegistryEntry::default()
    };
    state.set_registry_entries(vec![
        entry(
            "amp-acp",
            "Amp",
            RegistryAvailability::Binary {
                installed_version: Some("0.12.0".into()),
            },
        ),
        entry("plain", "Plain Agent", RegistryAvailability::Package),
        entry(
            "fresh",
            "Fresh",
            RegistryAvailability::Binary {
                installed_version: None,
            },
        ),
    ]);
    state
}

// Scenario: agent-catalog > Mark of an installed agent > Installed binary row
// Scenario: agent-catalog > Rows of the agent picker > Older installed version
#[test]
fn installed_binary_row_shows_the_icon_the_arrow_version_and_update() {
    let state = marked_state();
    let text = screen(&state, 100, 12);
    let row = text.lines().find(|l| l.contains("Amp")).expect("row");
    assert!(row.contains("0.12.0 → 0.13.0"), "{row}");
    assert!(row.contains("update"), "{row}");
    assert!(!row.contains("installed"), "{row}");
    let icon = lott_core::icons::Icon::Installed.glyph(state.icon_form());
    assert!(
        row.find(icon).expect("icon") < row.find("Amp").unwrap(),
        "{row}"
    );
    let fresh = text.lines().find(|l| l.contains("Plain Agent")).unwrap();
    assert!(fresh.contains("0.13.0") && !fresh.contains('→'), "{fresh}");
}

// Scenario: agent-catalog > Rows of the agent picker > Older installed version in the ascii icon form
#[test]
fn the_arrow_is_ascii_in_the_ascii_icon_form() {
    let mut settings = Settings::default();
    settings.ui.ascii = true;
    let state = marked_state_with(settings);
    let text = screen(&state, 100, 12);
    let row = text.lines().find(|l| l.contains("Amp")).expect("row");
    assert!(row.contains("0.12.0 -> 0.13.0"), "{row}");
    assert!(!row.contains('→'), "{row}");
}

// Scenario: agent-catalog > Mark of an installed agent > Rows with no mark
#[test]
fn rows_with_no_mark_show_no_icon_and_keep_the_name_column() {
    let state = marked_state();
    let text = screen(&state, 100, 12);
    let icon = lott_core::icons::Icon::Installed.glyph(state.icon_form());
    let column = |name: &str| {
        let row = text.lines().find(|l| l.contains(name)).expect(name);
        (
            row.to_owned(),
            row[..row.find(name).unwrap()].chars().count(),
        )
    };
    let (amp, amp_at) = column("Amp");
    assert_eq!(amp.matches(icon).count(), 1);
    for name in ["fake-agent", "Plain Agent", "Fresh"] {
        let (row, at) = column(name);
        assert!(
            !row.contains(icon) && !row.contains("installed 0."),
            "{row}"
        );
        if name != "fake-agent" {
            assert_eq!(at, amp_at, "{row}");
        }
    }
}

// Scenario: agent-catalog > Mark of an installed agent > Installed binary row
#[test]
fn the_installed_icon_has_the_accent_colour() {
    let mut settings = Settings::default();
    settings.ui.colors = lott_core::settings::Colors::TrueColor;
    let state = marked_state_with(settings);
    let mut terminal = Terminal::new(TestBackend::new(100, 12)).unwrap();
    terminal
        .draw(|frame| lott_tui::view(&state, frame))
        .unwrap();
    let buffer = terminal.backend().buffer();
    let icon = lott_core::icons::Icon::Installed.glyph(state.icon_form());
    let cell = (0..12)
        .flat_map(|y| (0..100).map(move |x| (x, y)))
        .map(|(x, y)| &buffer[(x, y)])
        .find(|cell| cell.symbol() == icon)
        .expect("the installed icon");
    let bar = (0..12)
        .map(|y| &buffer[(0, y)])
        .find(|cell| cell.symbol() == "▌")
        .expect("the selection bar, which has the accent role");
    assert_ne!(cell.fg, ratatui::style::Color::Reset);
    assert_eq!(cell.fg, bar.fg);
}

fn described_state() -> State {
    described_state_with(Settings::default())
}

fn described_state_with(settings: Settings) -> State {
    let mut state = marked_state_with(settings);
    let long = "A description that is far too long for a narrow screen".to_owned();
    let mut entries = vec![
        RegistryEntry {
            id: "amp-acp".into(),
            name: "Amp Code Assistant".into(),
            version: "0.13.0".into(),
            description: Some(long.clone()),
            availability: RegistryAvailability::Binary {
                installed_version: Some("0.12.0".into()),
            },
            ..RegistryEntry::default()
        },
        RegistryEntry {
            id: "fresh".into(),
            name: "Fresh Agent Name".into(),
            version: "0.13.0".into(),
            description: Some(long),
            availability: RegistryAvailability::Binary {
                installed_version: None,
            },
            ..RegistryEntry::default()
        },
    ];
    entries.push(RegistryEntry {
        id: "plain".into(),
        name: "Plain".into(),
        version: "1.0.0".into(),
        availability: RegistryAvailability::Package,
        ..RegistryEntry::default()
    });
    state.set_registry_entries(entries);
    state
}

/// The column where the text `end` ends on the line with `name`.
fn end_column(text: &str, name: &str, end: &str) -> usize {
    let row = text.lines().find(|l| l.contains(name)).expect(name);
    let at = row.find(end).expect(end);
    row[..at].chars().count() + end.chars().count()
}

// Scenario: agent-catalog > Space of the agent picker rows > Name second
// Scenario: agent-catalog > Space of the agent picker rows > Readiness in line
#[test]
fn at_40_columns_the_version_cell_shows_whole_and_the_name_is_cut() {
    let state = described_state();
    let text = screen(&state, 40, 12);
    let row = text.lines().find(|l| l.contains("0.12.0")).expect("row");
    assert!(row.contains("0.12.0 → 0.13.0"), "{row}");
    assert!(row.contains("update"), "{row}");
    assert!(row.contains('…') && !row.contains("Amp Code"), "{row}");
    assert!(!row.contains("A de"), "the description goes first: {row}");
    assert_eq!(
        end_column(&text, "0.12.0", "update"),
        end_column(&text, "1.0.0", "ready"),
        "{text}"
    );
}

// Scenario: agent-catalog > Space of the agent picker rows > Description first
// Scenario: agent-catalog > Space of the agent picker rows > Readiness in line
#[test]
fn at_80_columns_the_description_is_cut_first() {
    let state = described_state();
    let text = screen(&state, 80, 12);
    let row = text.lines().find(|l| l.contains("0.12.0")).expect("row");
    assert!(row.contains("Amp Code Assistant"), "{row}");
    assert!(row.contains("0.12.0 → 0.13.0"), "{row}");
    assert!(row.contains("A description"), "{row}");
    let gap = row.split_once("0.13.0").unwrap().1;
    assert!(
        gap.starts_with("   A"),
        "one spare cell after the arrow: {row}"
    );
    assert!(!row.contains("narrow screen"), "{row}");
    assert!(row.contains('…'), "{row}");
    assert_eq!(
        end_column(&text, "0.12.0", "update"),
        end_column(&text, "1.0.0", "ready"),
        "{text}"
    );
    assert_eq!(
        end_column(&text, "0.12.0", "update"),
        end_column(&text, "Fresh Agent", "not installed"),
        "{text}"
    );
}

// Scenario: agent-catalog > Space of the agent picker rows > Name second
#[test]
fn the_version_cell_survives_each_width_from_40_columns() {
    let state = described_state();
    for width in [40, 44, 60] {
        let text = screen(&state, width, 12);
        let row = text.lines().find(|l| l.contains("0.12.0")).expect("row");
        assert!(row.contains("0.12.0 → 0.13.0"), "{width}: {row}");
    }
}

// Scenario: agent-catalog > Space of the agent picker rows > Name second
#[test]
fn the_name_keeps_one_cell_and_the_ascii_ellipsis() {
    let mut settings = Settings::default();
    settings.ui.ascii = true;
    let state = described_state_with(settings);
    let text = screen(&state, 40, 12);
    let row = text.lines().find(|l| l.contains("0.12.0")).expect("row");
    assert!(row.contains("0.12.0 -> 0.13.0"), "{row}");
    assert!(row.contains("A..."), "{row}");
}

// Scenario: agent-catalog > Space of the agent picker rows > Name second
#[test]
fn a_long_version_cell_keeps_its_room_before_name_and_readiness() {
    let mut state = marked_state();
    state.set_registry_entries(vec![RegistryEntry {
        id: "amp-acp".into(),
        name: "Amp".into(),
        version: "0.13.0-rc".into(),
        availability: RegistryAvailability::Binary {
            installed_version: Some("0.12.0-rc".into()),
        },
        ..RegistryEntry::default()
    }]);
    let text = screen(&state, 40, 12);
    let row = text.lines().find(|l| l.contains("0.12.0")).expect("row");
    assert!(row.contains("0.12.0-rc → 0.13.0-rc"), "{row}");
    assert!(
        row.trim_end().ends_with('…') || row.trim_end().ends_with("update"),
        "{row}"
    );
}

// Scenario: agent-catalog > Space of the agent picker rows > Version cell wider than the row
#[test]
fn a_version_cell_wider_than_the_row_ends_with_an_ellipsis_and_keeps_name_and_readiness() {
    let mut state = marked_state();
    state.set_registry_entries(vec![
        RegistryEntry {
            id: "amp-acp".into(),
            name: "Amp".into(),
            version: "0.13.0-release-candidate-with-a-long-tag".into(),
            availability: RegistryAvailability::Binary {
                installed_version: Some("0.12.0".into()),
            },
            ..RegistryEntry::default()
        },
        RegistryEntry {
            id: "other".into(),
            name: "Other".into(),
            version: "0.13.0".into(),
            availability: RegistryAvailability::Binary {
                installed_version: Some("0.12.0-release-candidate".into()),
            },
            ..RegistryEntry::default()
        },
    ]);
    let text = screen(&state, 40, 12);
    let row = text
        .lines()
        .find(|l| l.contains("0.13.0-rel"))
        .expect("row");
    assert!(!row.contains('→'), "the index version alone: {row}");
    assert!(
        row.contains("A…") && row.contains(" 0.13.0-release-candida… "),
        "{row}"
    );
    assert!(row.trim_end().ends_with("update"), "{row}");
    assert_eq!(row.trim_end().chars().count(), 39, "{row}");
    let other = text.lines().find(|l| l.contains("O…")).expect("other");
    assert!(other.trim_end().ends_with("update"), "{other}");
}

// Scenario: agent-catalog > Space of the agent picker rows > Index version when the cell is wider than the row
#[test]
fn a_cell_wider_than_the_row_falls_back_to_the_index_version_and_keeps_update() {
    let mut state = marked_state();
    state.set_registry_entries(vec![RegistryEntry {
        id: "amp-acp".into(),
        name: "Amp".into(),
        version: "0.13.0".into(),
        availability: RegistryAvailability::Binary {
            installed_version: Some("0.12.0-release-candidate".into()),
        },
        ..RegistryEntry::default()
    }]);
    let text = screen(&state, 40, 12);
    let row = text.lines().find(|l| l.contains("0.13.0")).expect("row");
    assert!(!row.contains('→') && !row.contains("0.12.0"), "{row}");
    assert!(row.contains("update") && row.contains("Amp"), "{row}");
}
