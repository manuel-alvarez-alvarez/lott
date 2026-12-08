//! The view rules of the `providers` capability, on a backend in memory: the
//! rows and the states of the provider sheet.

use std::path::PathBuf;

use lott_core::model::SessionEvent;
use lott_core::settings::{AgentSettings, Provider};
use lott_core::{Abilities, AgentEvent, Event, Key, ProviderInfo, SelectedAgent, Settings, State};
use ratatui::Terminal;
use ratatui::backend::TestBackend;

fn rows(state: &State) -> Vec<String> {
    let mut terminal = Terminal::new(TestBackend::new(80, 24)).unwrap();
    terminal
        .draw(|frame| lott_tui::view(state, frame))
        .expect("the screen draws");
    let buffer = terminal.backend().buffer();
    buffer
        .content
        .chunks(80)
        .map(|row| {
            row.iter()
                .map(|cell| cell.symbol())
                .collect::<String>()
                .trim_end()
                .to_owned()
        })
        .collect()
}

fn press(state: &mut State, name: &str) {
    state.update(Event::Key(Key::parse(name).expect("a valid key name")));
}

fn send(state: &mut State, text: &str) {
    for c in text.chars() {
        state.update(Event::Key(Key::plain(lott_core::KeyCode::Char(c))));
    }
    press(state, "enter");
}

/// A connected agent with the capability `providers` and the sheet open. The
/// file gives the provider `main` the header `Authorization` of `s3cret`.
fn open_sheet() -> State {
    let provider = Provider {
        api_type: "anthropic".into(),
        base_url: "https://llm.example".into(),
        headers: [("Authorization".to_owned(), "s3cret".to_owned())].into(),
    };
    let agent = AgentSettings {
        command: Some("fake-agent".into()),
        providers: [("main".to_owned(), provider)].into(),
        ..AgentSettings::default()
    };
    let settings = Settings {
        agents: [("fake".to_owned(), agent)].into(),
        ..Settings::default()
    };
    let mut state = State::new(settings, Vec::new());
    state.set_selected_agent(SelectedAgent::Named {
        name: "fake".into(),
    });
    state.update(Event::Agent(AgentEvent::Abilities {
        abilities: Abilities {
            providers: true,
            ..Abilities::default()
        },
        auth_methods: Vec::new(),
    }));
    state.update(Event::Agent(AgentEvent::Connected {
        name: "Fake Agent".into(),
    }));
    state.update(Event::Agent(AgentEvent::Session(SessionEvent::Opened {
        id: "s1".into(),
        cwd: PathBuf::from("/work/app"),
        additional_directories: Vec::new(),
    })));
    state.take_commands();
    send(&mut state, "/providers");
    state
}

fn info(id: &str, required: bool, current: Option<(&str, &str)>) -> ProviderInfo {
    ProviderInfo {
        id: id.to_owned(),
        required,
        current: current.map(|(api, url)| (api.to_owned(), url.to_owned())),
    }
}

/// The text of a row without the selection bar and the spaces around.
fn text(row: &str) -> String {
    row.trim_start_matches(['▌', ' '])
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn row_with<'a>(rows: &'a [String], text: &str) -> &'a str {
    rows.iter()
        .find(|row| row.contains(text))
        .unwrap_or_else(|| panic!("a row with {text}: {rows:#?}"))
}

// Scenario: providers > Provider sheet > Sheet with two providers
#[test]
fn sheet_with_two_providers() {
    let mut state = open_sheet();
    state.update(Event::Agent(AgentEvent::ProviderList(vec![
        info("main", false, Some(("anthropic", "https://llm.example"))),
        info("alt", false, None),
    ])));

    let rows = rows(&state);

    assert!(rows[0].starts_with("── Providers "), "{}", rows[0]);
    assert!(rows[0].ends_with(" 2 ──"), "{}", rows[0]);
    assert_eq!(
        text(row_with(&rows, "https://llm.example")),
        "main anthropic https://llm.example"
    );
    assert_eq!(text(row_with(&rows, "disabled")), "alt disabled");
    // No prompt goes to the agent.
    assert!(
        state
            .take_commands()
            .iter()
            .all(|command| !matches!(command, lott_core::ModelCommand::Prompt { .. }))
    );
}

// Scenario: providers > Provider sheet > Required provider
#[test]
fn required_provider() {
    let mut state = open_sheet();
    state.update(Event::Agent(AgentEvent::ProviderList(vec![info(
        "main",
        true,
        Some(("anthropic", "https://llm.example")),
    )])));

    let rows = rows(&state);

    let row = row_with(&rows, "main");
    assert!(row.trim_end().ends_with(" required"), "{row:?}");
}

// Scenario: providers > Provider sheet > Header value in the sheet
#[test]
fn header_value_in_the_sheet() {
    let mut state = open_sheet();
    state.update(Event::Agent(AgentEvent::ProviderList(vec![info(
        "main",
        false,
        Some(("anthropic", "https://llm.example")),
    )])));

    let rows = rows(&state);

    assert!(rows.iter().all(|row| !row.contains("s3cret")), "{rows:#?}");
}

// Scenario: providers > States of the provider sheet > Loading
#[test]
fn loading() {
    let state = open_sheet();

    let rows = rows(&state);

    assert_eq!(text(row_with(&rows, "Loading")), "Loading");
    assert!(!rows[0].contains(" 1 "), "{}", rows[0]);
}

// Scenario: providers > States of the provider sheet > Empty list
#[test]
fn empty_list() {
    let mut state = open_sheet();
    state.update(Event::Agent(AgentEvent::ProviderList(Vec::new())));

    let rows = rows(&state);

    assert_eq!(text(row_with(&rows, "No providers")), "No providers");
}

// Scenario: providers > States of the provider sheet > List fails
#[test]
fn list_fails() {
    let mut state = open_sheet();
    state.update(Event::Agent(AgentEvent::ProviderList(vec![info(
        "main", false, None,
    )])));
    state.update(Event::Agent(AgentEvent::ProviderListFailed(
        "Error -32603: boom".into(),
    )));

    let rows = rows(&state);

    assert_eq!(
        text(row_with(&rows, "Error -32603: boom")),
        "Error -32603: boom"
    );
    assert!(rows.iter().all(|row| !row.contains("main")), "{rows:#?}");
}
