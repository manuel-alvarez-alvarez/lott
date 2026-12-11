//! The state rules of the registry start of `agent-catalog`: the consent, the
//! install, the quarantine and the return to the agent picker.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::time::{Duration, Instant};

use lott_core::catalog::{
    Approval, Distribution, IndexLoad, InstallEvent, InstallRequest, RegistryAvailability,
    RegistryEntry, RegistryStatus, StartPlan,
};
use lott_core::shell::{Dialog, Focus, Overlay};
use lott_core::{AgentCommand, AgentEvent, Connection, Event, Key, Settings, State};

const ARCHIVE: &str = "https://example.com/v1/amp.tar.gz";

fn key(name: &str) -> Event {
    Event::Key(Key::parse(name).expect("a valid key name"))
}

fn binary_entry(installed: Option<&str>) -> RegistryEntry {
    RegistryEntry {
        id: "amp-acp".into(),
        name: "Amp".into(),
        version: "0.13.0".into(),
        availability: RegistryAvailability::Binary {
            installed_version: installed.map(str::to_owned),
        },
        plan: Some(StartPlan {
            installed_command: None,
            kind: Distribution::Binary,
            command: AgentCommand {
                program: "/cache/agents/amp-acp/0.13.0/amp-acp".into(),
                args: vec![OsString::from("--stdio")],
                env: BTreeMap::new(),
                protocol: Default::default(),
            },
            package: None,
            install: Some(InstallRequest {
                id: "amp-acp".into(),
                name: "Amp".into(),
                version: "0.13.0".into(),
                archive: ARCHIVE.into(),
                sha256: None,
                cmd: "./amp-acp".into(),
            }),
        }),
        ..RegistryEntry::default()
    }
}

/// `amp-acp` with `0.12.0` on disk, while the index names `0.13.0`.
fn update_entry() -> RegistryEntry {
    let mut entry = binary_entry(Some("0.12.0"));
    if let Some(plan) = &mut entry.plan {
        plan.installed_command = Some(AgentCommand {
            program: "/cache/agents/amp-acp/0.12.0/amp-acp".into(),
            args: vec![OsString::from("--stdio")],
            env: BTreeMap::new(),
            protocol: Default::default(),
        });
    }
    entry
}

fn package_entry() -> RegistryEntry {
    RegistryEntry {
        id: "auggie".into(),
        name: "Auggie CLI".into(),
        version: "0.37.0".into(),
        license: Some("proprietary".into()),
        availability: RegistryAvailability::Package,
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

fn load(entries: Vec<RegistryEntry>, quarantine_available: bool) -> Event {
    Event::RegistryIndex(IndexLoad {
        entries,
        status: RegistryStatus::Idle,
        quarantine_available,
    })
}

/// A state with the picker open and the entries loaded.
fn picker_with(entries: Vec<RegistryEntry>) -> State {
    let mut state = State::new(Settings::default(), Vec::new());
    state.open_agent_picker();
    state.update(load(entries, true));
    state
}

fn approval(id: &str, version: &str, kind: Distribution) -> Approval {
    Approval {
        id: id.into(),
        version: version.into(),
        kind,
    }
}

/// Press `Enter` on the selected row at `t0`, and return `t0`.
fn accept(state: &mut State) -> Instant {
    let t0 = Instant::now();
    state.update_at(key("enter"), t0);
    t0
}

fn consent_showing(state: &State) -> bool {
    state.focus() == Focus::Dialog(Dialog::Consent)
}

/// Approve after the key guard, and store the approval. Return what the
/// host would write.
fn approve(state: &mut State, t0: Instant) -> Option<Vec<Approval>> {
    state.update_at(key("enter"), t0 + Duration::from_millis(500));
    let written = state.take_consents();
    if written.is_some() {
        state.consent_saved(true);
    }
    written
}

fn choice_showing(state: &State) -> bool {
    state.focus() == Focus::Dialog(Dialog::UpdateChoice)
}

/// A state of `lott amp-acp` with the update choice dialog, at `t0`.
fn named_update(consents: Vec<Approval>) -> (State, Instant) {
    let mut state = State::new(Settings::default(), Vec::new());
    state.load_consents(consents);
    state.update(load(vec![update_entry()], true));
    let t0 = Instant::now();
    state.start_named_registry_agent("amp-acp", t0);
    (state, t0)
}

/// Select `Keep` and press `Enter` after the key guard.
fn keep(state: &mut State, t0: Instant) {
    state.update_at(key("down"), t0 + Duration::from_millis(500));
    state.update_at(key("enter"), t0 + Duration::from_millis(500));
}

fn install_event(event: InstallEvent) -> Event {
    Event::Install { run: 1, event }
}

// Scenario: agent-catalog > Quarantined agent > Quarantined agent in the picker
#[test]
fn quarantined_row_keeps_the_picker_open_with_a_footer_and_starts_nothing() {
    let mut entry = binary_entry(None);
    entry.quarantine = Some("Broken wheel".into());
    let mut state = picker_with(vec![entry]);
    accept(&mut state);
    assert_eq!(
        state.footer_message(),
        Some("This agent is quarantined: Broken wheel")
    );
    assert_eq!(state.focus(), Focus::Overlay(Overlay::AgentPicker));
    assert!(!consent_showing(&state));
    assert!(state.take_start_agent().is_none());
    assert!(state.take_install_request().is_none());
}

// Scenario: agent-catalog > Selection of an entry that cannot run > Missing program and missing build
#[test]
fn entry_that_cannot_run_keeps_the_picker_open_with_the_reasons() {
    let mut entry = package_entry();
    entry.plan = None;
    entry.availability = RegistryAvailability::Unavailable(vec![
        "no build for linux-aarch64-musl".into(),
        "needs npx".into(),
    ]);
    let mut state = picker_with(vec![entry]);
    accept(&mut state);
    assert_eq!(
        state.footer_message(),
        Some("Not available here: no build for linux-aarch64-musl; needs npx")
    );
    assert_eq!(state.focus(), Focus::Overlay(Overlay::AgentPicker));
    assert!(!consent_showing(&state));
}

// Scenario: agent-catalog > Consent dialog > First start asks
#[test]
fn first_start_shows_the_consent_and_downloads_and_starts_nothing() {
    let mut state = picker_with(vec![binary_entry(None)]);
    accept(&mut state);
    assert!(consent_showing(&state));
    assert!(state.take_install_request().is_none());
    assert!(state.take_start_agent().is_none());
}

// Scenario: agent-catalog > Consent dialog > Approve
// Scenario: keymap > Views with a key guard > Guard of the consent dialog
#[test]
fn enter_approves_only_after_the_key_guard() {
    let mut state = picker_with(vec![binary_entry(None)]);
    let t0 = accept(&mut state);
    state.update_at(key("enter"), t0 + Duration::from_millis(100));
    assert!(consent_showing(&state));
    assert!(state.take_install_request().is_none());
    approve(&mut state, t0);
    let (_, request) = state.take_install_request().expect("the download starts");
    assert_eq!(request.archive, ARCHIVE);
    assert!(!consent_showing(&state));
}

// Scenario: agent-catalog > Consent dialog > Go back
// Scenario: agent-catalog > Back from a consent or a download > Back to the picker
#[test]
fn esc_in_the_consent_goes_back_to_the_picker_with_no_approval() {
    let mut state = picker_with(vec![binary_entry(None)]);
    accept(&mut state);
    state.update(key("esc"));
    assert_eq!(state.focus(), Focus::Overlay(Overlay::AgentPicker));
    assert!(state.take_consents().is_none());
    assert!(state.take_install_request().is_none());
    assert!(state.take_start_agent().is_none());
}

// Scenario: agent-catalog > Back from a consent or a download > Back with a named agent
#[test]
fn esc_in_the_consent_of_a_named_agent_quits_with_status_0() {
    let mut state = State::new(Settings::default(), Vec::new());
    state.update(load(vec![binary_entry(None)], true));
    state.start_named_registry_agent("amp-acp", Instant::now());
    assert!(consent_showing(&state));
    state.update(key("esc"));
    assert_eq!(state.exit().map(|exit| exit.status()), Some(0));
    assert!(state.take_start_agent().is_none());
}

// Scenario: agent-catalog > Resolution order > Name only in the registry
#[test]
fn a_name_only_in_the_registry_shows_the_consent() {
    let mut state = State::new(Settings::default(), Vec::new());
    state.update(load(vec![binary_entry(None)], true));
    state.start_named_registry_agent("amp-acp", Instant::now());
    assert!(consent_showing(&state));
    assert!(state.consent_lines().expect("lines")[0].contains("Amp"));
}

// Scenario: agent-catalog > Consent record > Second start of the same version
#[test]
fn an_approval_of_the_same_id_version_and_kind_shows_no_consent() {
    let mut state = picker_with(vec![binary_entry(Some("0.13.0"))]);
    state.load_consents(vec![approval("amp-acp", "0.13.0", Distribution::Binary)]);
    accept(&mut state);
    assert!(!consent_showing(&state));
    let command = state.take_start_agent().expect("the agent starts");
    assert_eq!(
        command.program,
        OsString::from("/cache/agents/amp-acp/0.13.0/amp-acp")
    );
}

// Scenario: agent-catalog > Consent record > New version asks again
// Scenario: agent-catalog > Update an installed agent > Update asks for consent
#[test]
fn a_new_version_asks_again() {
    let mut state = picker_with(vec![update_entry()]);
    state.load_consents(vec![approval("amp-acp", "0.12.0", Distribution::Binary)]);
    let t0 = accept(&mut state);
    state.update_at(key("enter"), t0 + Duration::from_millis(500));
    assert!(consent_showing(&state));
    let lines = state.consent_lines().expect("lines");
    assert!(lines.contains(&"Version: 0.13.0".to_owned()));
}

// Scenario: agent-catalog > Consent record > Different kind asks again
#[test]
fn a_different_kind_asks_again() {
    let mut state = picker_with(vec![package_entry()]);
    state.load_consents(vec![approval("auggie", "0.37.0", Distribution::Binary)]);
    accept(&mut state);
    assert!(consent_showing(&state));
}

#[test]
fn approval_is_stored_for_the_consent_file() {
    let mut state = picker_with(vec![package_entry()]);
    let t0 = accept(&mut state);
    assert_eq!(
        approve(&mut state, t0),
        Some(vec![approval("auggie", "0.37.0", Distribution::Npx)])
    );
}

// Scenario: agent-catalog > Content of the consent dialog > Package agent
#[test]
fn consent_lines_of_a_package_agent_follow_the_table() {
    let entry = package_entry();
    let mut state = picker_with(vec![entry]);
    accept(&mut state);
    assert_eq!(
        state.consent_lines().expect("lines"),
        [
            "Start Auggie CLI?",
            "ID: auggie",
            "Version: 0.37.0",
            "Command: npx --yes @augmentcode/auggie@0.37.0 --acp",
            "Package: @augmentcode/auggie@0.37.0",
            "no checksum",
            "Licence: proprietary",
            "Quarantine: not listed",
        ]
    );
}

// Scenario: agent-catalog > Content of the consent dialog > Consent line table
#[test]
fn consent_lines_of_a_binary_agent_quote_arguments_and_show_the_checksum() {
    let mut entry = binary_entry(None);
    let plan = entry.plan.as_mut().expect("plan");
    plan.command.args = vec![OsString::from("two words"), OsString::new()];
    plan.command.env.insert("FAKE".into(), "1".into());
    plan.install.as_mut().expect("install").sha256 = Some("ab".into());
    let mut state = picker_with(vec![entry]);
    accept(&mut state);
    let lines = state.consent_lines().expect("lines");
    assert_eq!(
        lines[3],
        "Command: /cache/agents/amp-acp/0.13.0/amp-acp 'two words' ''"
    );
    assert_eq!(
        &lines[4..],
        [
            "Environment: FAKE=1",
            &format!("Download: {ARCHIVE}"),
            "sha256: yes",
            "Licence: not given",
            "Quarantine: not listed",
        ]
    );
}

// Scenario: agent-catalog > Quarantine list that is not available > No quarantine list
#[test]
fn consent_says_when_the_quarantine_list_is_not_available_and_enter_starts() {
    let mut state = State::new(Settings::default(), Vec::new());
    state.open_agent_picker();
    state.update(load(vec![package_entry()], false));
    let t0 = accept(&mut state);
    let lines = state.consent_lines().expect("lines");
    assert_eq!(
        lines.last().map(String::as_str),
        Some("The quarantine list is not available")
    );
    approve(&mut state, t0);
    assert!(state.take_start_agent().is_some());
}

fn downloading_state() -> State {
    let mut state = picker_with(vec![binary_entry(None)]);
    let t0 = accept(&mut state);
    approve(&mut state, t0);
    assert!(state.take_install_request().is_some());
    state
}

// Scenario: agent-catalog > Download progress > Server gives a length
#[test]
fn progress_shows_the_received_bytes_of_the_total() {
    let mut state = downloading_state();
    state.update(install_event(InstallEvent::Downloading {
        received: 13_002_342,
        total: Some(50_331_648),
    }));
    assert_eq!(
        state.registry_start_lines(),
        ["Downloading Amp 0.13.0", "12.4 MiB of 48.0 MiB"]
    );
}

// Scenario: agent-catalog > Download progress > Server gives no length
#[test]
fn progress_without_a_length_shows_only_the_received_bytes() {
    let mut state = downloading_state();
    state.update(install_event(InstallEvent::Downloading {
        received: 13_002_342,
        total: None,
    }));
    assert_eq!(
        state.registry_start_lines(),
        ["Downloading Amp 0.13.0", "12.4 MiB"]
    );
}

#[test]
fn after_the_download_the_start_view_says_installing() {
    let mut state = downloading_state();
    state.update(install_event(InstallEvent::Installing));
    assert_eq!(state.registry_start_lines(), ["Installing Amp 0.13.0"]);
}

// Scenario: agent-catalog > Download progress > Cancel a download
// Scenario: agent-catalog > Back from a consent or a download > Cancelled download with a named agent
#[test]
fn esc_during_the_download_cancels_it_and_a_named_run_quits_with_status_0() {
    let mut state = State::new(Settings::default(), Vec::new());
    state.update(load(vec![binary_entry(None)], true));
    let t0 = Instant::now();
    state.start_named_registry_agent("amp-acp", t0);
    approve(&mut state, t0);
    assert!(state.take_install_request().is_some());
    state.update(key("esc"));
    assert!(state.take_install_cancel());
    assert_eq!(state.exit().map(|exit| exit.status()), Some(0));
    assert!(state.take_start_agent().is_none());
}

#[test]
fn esc_during_the_download_of_a_picker_run_shows_the_picker() {
    let mut state = downloading_state();
    state.update(key("esc"));
    assert!(state.take_install_cancel());
    assert_eq!(state.focus(), Focus::Overlay(Overlay::AgentPicker));
}

// Scenario: agent-catalog > Install failure > Install failure from the picker
#[test]
fn install_failure_from_the_picker_shows_the_picker_with_the_cause() {
    let mut state = downloading_state();
    state.update(install_event(InstallEvent::Failed {
        cause: "unsafe archive".into(),
    }));
    assert_eq!(state.focus(), Focus::Overlay(Overlay::AgentPicker));
    assert_eq!(
        state.footer_message(),
        Some("Could not install Amp: unsafe archive")
    );
    assert!(state.take_start_agent().is_none());
}

// Scenario: agent-catalog > Install failure > Install failure of a named agent
#[test]
fn install_failure_of_a_named_agent_stays_on_the_start_view() {
    let mut state = State::new(Settings::default(), Vec::new());
    state.update(load(vec![binary_entry(None)], true));
    let t0 = Instant::now();
    state.start_named_registry_agent("amp-acp", t0);
    approve(&mut state, t0);
    state.update(install_event(InstallEvent::Failed {
        cause: "cmd not found: ./agent".into(),
    }));
    assert_eq!(
        state.registry_start_lines(),
        ["Could not install Amp", "cmd not found: ./agent"]
    );
    assert!(state.take_start_agent().is_none());
    assert!(state.exit().is_none());
}

#[test]
fn a_finished_install_starts_the_installed_program() {
    let mut state = downloading_state();
    state.update(install_event(InstallEvent::Done));
    let command = state.take_start_agent().expect("the agent starts");
    assert_eq!(command.args, vec![OsString::from("--stdio")]);
}

// Scenario: agent-catalog > New version of an installed agent > Old version goes after the handshake
#[test]
fn the_other_versions_go_only_after_the_handshake() {
    let mut state = picker_with(vec![update_entry()]);
    let t0 = accept(&mut state);
    // Choose `Update`, then approve.
    state.update_at(key("enter"), t0 + Duration::from_millis(500));
    approve(&mut state, t0 + Duration::from_millis(500));
    state.update(install_event(InstallEvent::Done));
    assert!(state.take_start_agent().is_some());
    assert_eq!(state.take_prune(), None);
    state.update(Event::Agent(AgentEvent::Connected { name: "Amp".into() }));
    assert_eq!(
        state.take_prune(),
        Some(("amp-acp".to_owned(), "0.13.0".to_owned()))
    );
}

// Scenario: agent-catalog > New version of an installed agent > Handshake of the new version fails
#[test]
fn a_failed_handshake_removes_no_version() {
    let mut state = picker_with(vec![binary_entry(Some("0.12.0"))]);
    let t0 = accept(&mut state);
    approve(&mut state, t0);
    state.update(install_event(InstallEvent::Done));
    assert!(state.take_start_agent().is_some());
    state.update(Event::Agent(AgentEvent::Failed(lott_core::AgentFailure {
        kind: lott_core::FailureKind::Handshake { cause: "no".into() },
        error_output: Vec::new(),
    })));
    assert_eq!(state.take_prune(), None);
}

// Scenario: agent-catalog > No change without the user > Picker installs nothing
#[test]
fn opening_and_leaving_the_picker_installs_nothing() {
    let mut state = picker_with(vec![binary_entry(Some("0.12.0"))]);
    state.update(key("esc"));
    assert!(state.take_install_request().is_none());
    assert!(state.take_start_agent().is_none());
    assert!(state.take_prune().is_none());
}

// Scenario: agent-catalog > Agent picker during the index request > Slow registry
#[test]
fn the_picker_shows_loading_and_then_adds_the_registry_rows_keeping_the_filter() {
    let mut settings = Settings::default();
    settings.agents.insert(
        "fake".into(),
        lott_core::settings::AgentSettings {
            command: Some("fake-agent".into()),
            ..Default::default()
        },
    );
    let mut state = State::new(settings, Vec::new());
    state.open_agent_picker();
    assert!(state.take_index_request().is_some());
    let view = state.agent_picker().expect("the picker");
    assert_eq!(view.status.line().as_deref(), Some("Loading the registry"));
    assert_eq!(view.rows.len(), 1);
    state.update(key("a"));
    state.update(load(vec![binary_entry(None)], true));
    let view = state.agent_picker().expect("the picker");
    assert_eq!(view.filter, "a");
    assert!(view.rows.iter().any(|row| row.id == "amp-acp"));
    assert!(view.status.line().is_none());
}

// Scenario: agent-catalog > Registry switch > Registry off
#[test]
fn registry_off_asks_for_no_index() {
    let mut settings = Settings::default();
    settings.registry.enabled = false;
    let mut state = State::new(settings, Vec::new());
    state.open_agent_picker();
    assert!(state.take_index_request().is_none());
}

// Scenario: agent-catalog > Failure hints > Registry agent without npx
#[test]
fn a_named_registry_agent_without_npx_fails_with_the_reason_and_the_hint() {
    let mut entry = package_entry();
    entry.plan = None;
    entry.availability = RegistryAvailability::Unavailable(vec!["needs npx".into()]);
    let mut state = State::new(Settings::default(), Vec::new());
    state.update(load(vec![entry], true));
    state.start_named_registry_agent("auggie", Instant::now());
    let Connection::Failed(failure) = state.connection() else {
        panic!("the start fails");
    };
    assert_eq!(failure.kind.to_string(), "Agent failed to start");
    assert_eq!(
        state.failure_hints(),
        ["Not available here: needs npx", "Install Node.js"]
    );
    assert!(state.exit().is_none());
}

// Scenario: agent-catalog > Start text of a package agent > Package agent before the handshake
#[test]
fn a_package_agent_says_the_first_run_downloads_the_package() {
    let mut state = picker_with(vec![package_entry()]);
    let t0 = accept(&mut state);
    approve(&mut state, t0);
    assert!(state.take_start_agent().is_some());
    assert_eq!(
        state.package_start_text().as_deref(),
        Some("Starting Auggie CLI (first run downloads the package)")
    );
    state.update(Event::Agent(AgentEvent::Connected { name: "A".into() }));
    assert_eq!(state.package_start_text(), None);
}

// Scenario: agent-catalog > Registry text is agent text > Escape sequence in a description
#[test]
fn registry_strings_lose_their_control_characters_in_the_picker_and_the_consent() {
    let mut entry = package_entry();
    entry.description = Some("bad \u{1b}[31mred".into());
    entry.name = "Au\u{1b}[2Jggie".into();
    entry.license = Some("MIT\u{7}".into());
    let mut state = picker_with(vec![entry]);
    let view = state.agent_picker().expect("the picker");
    let row = &view.rows[0];
    assert_eq!(row.name, "Au\u{fffd}[2Jggie");
    let lott_core::catalog::AgentRowKind::Registry { description, .. } = &row.kind else {
        panic!("a registry row");
    };
    assert_eq!(description.as_deref(), Some("bad \u{fffd}[31mred"));
    accept(&mut state);
    for line in state.consent_lines().expect("lines") {
        assert!(!line.chars().any(char::is_control), "{line:?}");
    }
}

#[test]
fn a_late_event_of_a_cancelled_install_does_not_touch_the_next_install() {
    let mut state = downloading_state();
    state.update(key("esc"));
    assert!(state.take_install_cancel());
    // The picker shows again, and the user starts the same agent again.
    let t0 = accept(&mut state);
    approve(&mut state, t0);
    let (run, _) = state.take_install_request().expect("a new install");
    assert_eq!(run, 2);
    // The cancelled install of run 1 reports a late `Done`.
    state.update(install_event(InstallEvent::Done));
    assert!(state.take_start_agent().is_none());
    assert_eq!(state.registry_start_lines()[0], "Downloading Amp 0.13.0");
    state.update(Event::Install {
        run: 2,
        event: InstallEvent::Done,
    });
    assert!(state.take_start_agent().is_some());
}

#[test]
fn an_approval_that_cannot_be_stored_starts_and_downloads_nothing() {
    let mut state = picker_with(vec![binary_entry(None)]);
    let t0 = accept(&mut state);
    state.update_at(key("enter"), t0 + Duration::from_millis(500));
    assert!(state.take_consents().is_some());
    state.consent_saved(false);
    assert!(state.take_install_request().is_none());
    assert!(state.take_start_agent().is_none());
    assert_eq!(state.focus(), Focus::Overlay(Overlay::AgentPicker));
    assert_eq!(state.footer_message(), Some("Could not store the approval"));
    // The next start asks again.
    accept(&mut state);
    assert!(consent_showing(&state));
}

#[test]
fn a_new_consent_dialog_starts_at_the_first_line() {
    let mut state = picker_with(vec![binary_entry(None)]);
    state.update(Event::Resize {
        columns: 40,
        rows: 10,
    });
    accept(&mut state);
    for _ in 0..5 {
        state.update(key("down"));
    }
    assert!(state.consent_scroll() > 0);
    state.update(key("esc"));
    accept(&mut state);
    assert!(consent_showing(&state));
    assert_eq!(state.consent_scroll(), 0);
}

// Scenario: agent-catalog > Update choice dialog > Older version on disk
#[test]
fn an_older_version_on_disk_shows_the_update_choice_before_the_consent() {
    let (mut state, _) = named_update(Vec::new());
    assert!(choice_showing(&state));
    assert!(!consent_showing(&state));
    assert!(state.take_install_request().is_none());
    assert!(state.take_start_agent().is_none());
}

// Scenario: agent-catalog > Update choice dialog > Update choice from the picker
#[test]
fn an_older_version_on_disk_shows_the_update_choice_from_the_picker() {
    let mut state = picker_with(vec![update_entry()]);
    accept(&mut state);
    assert!(choice_showing(&state));
}

// Scenario: agent-catalog > Update choice dialog > Index version on disk
#[test]
fn the_index_version_on_disk_shows_no_update_choice() {
    let mut state = picker_with(vec![binary_entry(Some("0.13.0"))]);
    accept(&mut state);
    assert!(!choice_showing(&state));
    assert!(consent_showing(&state));
}

// Scenario: agent-catalog > Content of the update choice dialog > Lines of the update choice dialog
#[test]
fn the_update_choice_names_both_versions_and_selects_update() {
    let (mut state, t0) = named_update(Vec::new());
    let choice = state.update_choice().expect("the dialog shows");
    assert_eq!(
        choice.lines(),
        [
            "Amp has a new version.",
            "Installed: 0.12.0",
            "Index: 0.13.0"
        ]
    );
    assert_eq!(choice.rows(), ["Update to 0.13.0", "Keep 0.12.0"]);
    assert!(!choice.keep_selected);
    state.update_at(key("down"), t0);
    assert!(
        state
            .update_choice()
            .expect("the dialog shows")
            .keep_selected
    );
    state.update_at(key("up"), t0);
    assert!(
        !state
            .update_choice()
            .expect("the dialog shows")
            .keep_selected
    );
}

// Scenario: keymap > Views with a key guard > Guard of the update choice dialog
#[test]
fn enter_chooses_only_after_the_key_guard() {
    let (mut state, t0) = named_update(Vec::new());
    state.update_at(key("enter"), t0 + Duration::from_millis(100));
    assert!(choice_showing(&state));
    assert!(!consent_showing(&state));
}

// Scenario: agent-catalog > Keep the installed version > Keep with an approval
// Scenario: agent-catalog > Installed version > Start of a kept version
// Scenario: agent-catalog > Program of a kept version > Command of a kept version
#[test]
fn keep_with_an_approval_starts_the_installed_program_at_once() {
    let (mut state, t0) = named_update(vec![approval("amp-acp", "0.12.0", Distribution::Binary)]);
    keep(&mut state, t0);
    assert!(!choice_showing(&state));
    assert!(!consent_showing(&state));
    assert!(state.take_install_request().is_none());
    let command = state.take_start_agent().expect("the agent starts");
    assert_eq!(
        command.program,
        OsString::from("/cache/agents/amp-acp/0.12.0/amp-acp")
    );
    assert_eq!(command.args, vec![OsString::from("--stdio")]);
}

// Scenario: agent-catalog > Keep the installed version > Kept version stays after the handshake
#[test]
fn a_kept_version_removes_no_version_after_the_handshake() {
    let (mut state, t0) = named_update(vec![approval("amp-acp", "0.12.0", Distribution::Binary)]);
    keep(&mut state, t0);
    assert!(state.take_start_agent().is_some());
    state.update(Event::Agent(AgentEvent::Connected { name: "Amp".into() }));
    assert_eq!(state.take_prune(), None);
}

// Scenario: agent-catalog > Keep the installed version > Keep without an approval
#[test]
fn keep_without_an_approval_asks_for_the_installed_version() {
    let (mut state, t0) = named_update(vec![approval("amp-acp", "0.13.0", Distribution::Binary)]);
    keep(&mut state, t0);
    assert!(consent_showing(&state));
    let lines = state.consent_lines().expect("lines");
    assert!(lines.contains(&"Version: 0.12.0".to_owned()), "{lines:?}");
    assert!(
        lines.contains(&"Download: none, installed".to_owned()),
        "{lines:?}"
    );
    assert!(
        !lines.iter().any(|line| line.contains(ARCHIVE)),
        "{lines:?}"
    );
    assert!(!lines.contains(&"no checksum".to_owned()), "{lines:?}");
    let written = approve(&mut state, t0 + Duration::from_millis(500));
    assert!(written.expect("the approval is stored").contains(&approval(
        "amp-acp",
        "0.12.0",
        Distribution::Binary
    )));
    assert!(state.take_install_request().is_none());
    let command = state.take_start_agent().expect("the agent starts");
    assert_eq!(
        command.program,
        OsString::from("/cache/agents/amp-acp/0.12.0/amp-acp")
    );
}

// Scenario: agent-catalog > Back from a consent or a download > Back from the update choice to the picker
// Scenario: agent-catalog > Update choice dialog > Dialog shows at each start
#[test]
fn esc_in_the_update_choice_goes_back_to_the_picker_and_the_next_start_asks_again() {
    let mut state = picker_with(vec![update_entry()]);
    accept(&mut state);
    state.update(key("esc"));
    assert_eq!(state.focus(), Focus::Overlay(Overlay::AgentPicker));
    assert!(state.take_start_agent().is_none());
    assert!(state.take_install_request().is_none());
    accept(&mut state);
    assert!(choice_showing(&state));
}

// Scenario: agent-catalog > Back from a consent or a download > Back from the update choice with a named agent
#[test]
fn esc_in_the_update_choice_of_a_named_agent_quits_with_status_0() {
    let (mut state, _) = named_update(Vec::new());
    state.update(key("esc"));
    assert_eq!(state.exit().map(|exit| exit.status()), Some(0));
    assert!(state.take_start_agent().is_none());
    assert_eq!(state.take_prune(), None);
}

#[test]
fn the_screen_reader_menu_of_the_update_choice_keeps_with_its_second_choice() {
    let mut settings = Settings::default();
    settings.ui.screen_reader = true;
    let mut state = State::new(settings, Vec::new());
    state.load_consents(vec![approval("amp-acp", "0.12.0", Distribution::Binary)]);
    state.update(load(vec![update_entry()], true));
    let t0 = Instant::now();
    state.start_named_registry_agent("amp-acp", t0);
    let menu = state.reader_menu().expect("a menu");
    assert_eq!(menu.choices, ["Update to 0.13.0", "Keep 0.12.0"]);
    let later = t0 + Duration::from_millis(500);
    state.update_at(key("2"), later);
    state.update_at(key("enter"), later);
    let command = state.take_start_agent().expect("the agent starts");
    assert_eq!(
        command.program,
        OsString::from("/cache/agents/amp-acp/0.12.0/amp-acp")
    );
}
