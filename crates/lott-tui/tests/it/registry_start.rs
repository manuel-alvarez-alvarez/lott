//! View tests of the registry start of `agent-catalog`: the consent dialog
//! and the start view, on a backend in memory.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::time::{Duration, Instant};

use lott_core::catalog::{
    Distribution, IndexLoad, InstallEvent, InstallRequest, RegistryAvailability, RegistryEntry,
    RegistryStatus, StartPlan,
};
use lott_core::{AgentCommand, AgentEvent, Event, Key, Settings, State};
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

fn binary(archive: &str) -> RegistryEntry {
    RegistryEntry {
        id: "amp-acp".into(),
        name: "Amp".into(),
        version: "0.13.0".into(),
        availability: RegistryAvailability::Binary {
            installed_version: None,
        },
        plan: Some(StartPlan {
            installed_command: None,
            kind: Distribution::Binary,
            command: AgentCommand {
                program: "/cache/agents/amp-acp/0.13.0/amp-acp".into(),
                args: Vec::new(),
                env: BTreeMap::new(),
                protocol: Default::default(),
            },
            package: None,
            install: Some(InstallRequest {
                id: "amp-acp".into(),
                name: "Amp".into(),
                version: "0.13.0".into(),
                archive: archive.into(),
                sha256: None,
                cmd: "./amp-acp".into(),
            }),
        }),
        ..RegistryEntry::default()
    }
}

fn package() -> RegistryEntry {
    RegistryEntry {
        id: "auggie".into(),
        name: "Auggie CLI".into(),
        version: "0.37.0".into(),
        license: Some("proprietary".into()),
        plan: Some(StartPlan {
            installed_command: None,
            kind: Distribution::Npx,
            command: AgentCommand {
                program: "npx".into(),
                args: ["--yes", "@augmentcode/auggie@0.37.0", "--acp"]
                    .map(OsString::from)
                    .to_vec(),
                env: BTreeMap::new(),
                protocol: Default::default(),
            },
            package: Some("@augmentcode/auggie@0.37.0".into()),
            install: None,
        }),
        ..RegistryEntry::default()
    }
}

/// A state of `lott auggie`, or of the entry, before the user answers.
fn named(entry: RegistryEntry) -> (State, Instant) {
    let mut state = State::new(Settings::default(), Vec::new());
    state.update(Event::RegistryIndex(IndexLoad {
        entries: vec![entry.clone()],
        status: RegistryStatus::Idle,
        quarantine_available: true,
    }));
    let t0 = Instant::now();
    state.start_named_registry_agent(&entry.id, t0);
    (state, t0)
}

fn enter(state: &mut State, t0: Instant) {
    state.update_at(
        Event::Key(Key::parse("enter").unwrap()),
        t0 + Duration::from_millis(500),
    );
    if state.take_consents().is_some() {
        state.consent_saved(true);
    }
}

fn install_event(event: InstallEvent) -> Event {
    Event::Install { run: 1, event }
}

// Scenario: agent-catalog > Content of the consent dialog > Package agent
// Scenario: agent-catalog > Content of the consent dialog > Hints of the consent dialog
#[test]
fn consent_dialog_shows_the_lines_and_the_hints() {
    let (state, _) = named(package());
    let text = screen(&state, 80, 24);
    for line in [
        "Start Auggie CLI?",
        "ID: auggie",
        "Version: 0.37.0",
        "Command: npx --yes @augmentcode/auggie@0.37.0 --acp",
        "Package: @augmentcode/auggie@0.37.0",
        "no checksum",
        "Licence: proprietary",
        "Enter start",
        "Esc back",
    ] {
        assert!(text.contains(line), "missing {line:?}:\n{text}");
    }
    assert!(!text.contains("Enter: start"), "{text}");
}

// Scenario: agent-catalog > Content of the update choice dialog > Lines of the update choice dialog
// Scenario: agent-catalog > Content of the update choice dialog > Hints of the update choice dialog
#[test]
fn update_choice_dialog_shows_the_versions_the_rows_and_the_hints() {
    let mut entry = binary("https://example.com/a.tar.gz");
    entry.availability = RegistryAvailability::Binary {
        installed_version: Some("0.12.0".into()),
    };
    if let Some(plan) = &mut entry.plan {
        plan.installed_command = Some(AgentCommand {
            program: "/cache/agents/amp-acp/0.12.0/amp-acp".into(),
            ..plan.command.clone()
        });
    }
    let (state, _) = named(entry);
    let text = screen(&state, 80, 24);
    for line in [
        "Update available",
        "Amp has a new version.",
        "Installed: 0.12.0",
        "Index: 0.13.0",
        "Update to 0.13.0",
        "Keep 0.12.0",
        "Enter choose  Up Down select  Esc back",
    ] {
        assert!(text.contains(line), "missing {line:?}:\n{text}");
    }
    assert!(!text.contains("Start Amp?"), "{text}");
}

// Scenario: agent-catalog > Content of the consent dialog > Long address on a narrow screen
#[test]
fn a_long_address_wraps_on_a_narrow_screen_and_is_not_cut() {
    let address = format!("https://example.com/{}", "a".repeat(100));
    assert_eq!(address.len(), 120);
    let (state, _) = named(binary(&address));
    let text = screen(&state, 40, 30);
    // Join the rows of the dialog: the address must appear whole.
    let joined: String = text
        .lines()
        .map(|line| line.trim_matches(|c: char| c == '▌' || c == ' '))
        .collect();
    assert!(joined.contains(&address), "the address is cut:\n{text}");
    let rows = text.lines().filter(|l| l.contains("aaaa")).count();
    assert!(rows > 1, "the address uses one row:\n{text}");
}

// Scenario: agent-catalog > Download progress > Server gives a length
#[test]
fn the_start_view_shows_the_download_and_the_install() {
    let (mut state, t0) = named(binary("https://example.com/a.tar.gz"));
    enter(&mut state, t0);
    state.update(install_event(InstallEvent::Downloading {
        received: 13_002_342,
        total: Some(50_331_648),
    }));
    let text = screen(&state, 80, 24);
    assert!(text.contains("Downloading Amp 0.13.0"), "{text}");
    assert!(text.contains("12.4 MiB of 48.0 MiB"), "{text}");
    state.update(install_event(InstallEvent::Installing));
    assert!(screen(&state, 80, 24).contains("Installing Amp 0.13.0"));
}

// Scenario: agent-catalog > Install failure > Install failure of a named agent
#[test]
fn the_start_view_shows_the_install_failure() {
    let (mut state, t0) = named(binary("https://example.com/a.tar.gz"));
    enter(&mut state, t0);
    state.update(install_event(InstallEvent::Failed {
        cause: "cmd not found: ./agent".into(),
    }));
    let text = screen(&state, 80, 24);
    assert!(text.contains("Could not install Amp"), "{text}");
    assert!(text.contains("cmd not found: ./agent"), "{text}");
}

// Scenario: agent-catalog > Start text of a package agent > Package agent before the handshake
#[test]
fn a_package_agent_shows_its_start_text_instead_of_connecting() {
    let (mut state, t0) = named(package());
    enter(&mut state, t0);
    assert!(state.take_start_agent().is_some());
    let text = screen(&state, 80, 24);
    assert!(
        text.contains("Starting Auggie CLI (first run downloads the package)"),
        "{text}"
    );
    assert!(!text.contains("Connecting"), "{text}");
    state.update(Event::Agent(AgentEvent::Connected {
        name: "Auggie".into(),
    }));
    assert!(!screen(&state, 80, 24).contains("first run downloads"));
}

// Scenario: agent-catalog > Failure hints > Registry agent without npx
#[test]
fn the_start_view_of_an_agent_without_npx_shows_the_reason_and_the_hint() {
    let mut entry = package();
    entry.plan = None;
    entry.availability = RegistryAvailability::Unavailable(vec!["needs npx".into()]);
    let (state, _) = named(entry);
    let text = screen(&state, 80, 24);
    assert!(text.contains("Agent failed to start"), "{text}");
    assert!(text.contains("Not available here: needs npx"), "{text}");
    assert!(text.contains("Install Node.js"), "{text}");
}

// Scenario: agent-catalog > Content of the consent dialog > Consent line table
#[test]
fn a_consent_that_is_taller_than_the_screen_scrolls_to_each_line() {
    let mut entry = binary("https://example.com/v1/amp.tar.gz");
    let plan = entry.plan.as_mut().expect("plan");
    for n in 0..6 {
        plan.command.env.insert(format!("KEY{n}"), "value".into());
    }
    plan.install.as_mut().expect("install").sha256 = Some("ab".into());
    let (mut state, _) = named(entry);
    state.update(Event::Resize {
        columns: 60,
        rows: 12,
    });

    let top = screen(&state, 60, 12);
    assert!(top.contains("Start Amp?"), "{top}");
    assert!(!top.contains("Quarantine: not listed"), "{top}");

    // Step down one row at a time. Each line shows in some view.
    let mut seen = top;
    for _ in 0..20 {
        state.update(Event::Key(Key::parse("down").unwrap()));
        seen.push_str(&screen(&state, 60, 12));
    }
    assert!(seen.contains("Quarantine: not listed"), "{seen}");
    for line in [
        "Command: /cache/agents/amp-acp/0.13.0/amp-acp",
        "Environment: KEY5=value",
        "Download: https://example.com/v1/amp.tar.gz",
        "sha256: yes",
        "Licence: not given",
    ] {
        assert!(seen.contains(line), "{line} never shows");
    }
}
