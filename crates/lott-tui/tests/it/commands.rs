//! View tests of the `commands` capability on a backend in memory. The
//! scenarios are cited in the tests of `lott-core`, which hold the rules.

use std::path::PathBuf;

use lott_core::model::{AdvertisedCommand, SessionEvent, SessionUpdate};
use lott_core::{AgentEvent, Event, Key, Settings, State};
use ratatui::Terminal;
use ratatui::backend::TestBackend;

fn key(name: &str) -> Event {
    Event::Key(Key::parse(name).expect("valid key name"))
}

fn typed(state: &mut State, text: &str) {
    for c in text.chars() {
        state.update(key(&if c == ' ' {
            "space".into()
        } else {
            c.to_string()
        }));
    }
}

fn state() -> State {
    let mut state = State::new(Settings::default(), Vec::new());
    state.update(Event::Agent(AgentEvent::Connected {
        name: "Fake Agent".into(),
    }));
    state.update(Event::Agent(AgentEvent::Session(SessionEvent::Opened {
        id: "s1".into(),
        cwd: PathBuf::from("/work"),
        additional_directories: Vec::new(),
    })));
    state.update(Event::Agent(AgentEvent::Session(SessionEvent::Update {
        session: "s1".into(),
        time: None,
        update: SessionUpdate::Commands(vec![AdvertisedCommand {
            name: "web".into(),
            description: "Search the web".into(),
            hint: Some("query to search for".into()),
            skill: false,
        }]),
    })));
    state
}

fn screen(state: &State) -> String {
    let mut terminal = Terminal::new(TestBackend::new(80, 24)).unwrap();
    terminal.draw(|frame| lott_tui::view(state, frame)).unwrap();
    let buffer = terminal.backend().buffer();
    (0..24)
        .map(|y| (0..80).map(|x| buffer[(x, y)].symbol()).collect::<String>())
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn the_slash_list_shows_the_name_and_the_source() {
    let mut state = state();
    typed(&mut state, "/we");
    let text = screen(&state);
    let row = text.lines().find(|l| l.contains("/web")).expect("a row");
    assert!(
        row.contains("Search the web") && row.contains("Fake Agent"),
        "{row}"
    );
}

#[test]
fn the_input_hint_shows_after_the_draft() {
    let mut state = state();
    typed(&mut state, "/web ");
    assert!(screen(&state).contains("/web query to search for"));
}

#[test]
fn the_palette_shows_the_key_and_the_reason() {
    let mut state = state();
    state.update(key("ctrl+p"));
    typed(&mut state, "fork");
    let text = screen(&state);
    assert!(text.contains("/fork"), "{text}");
    assert!(!text.contains("session.fork"), "{text}");
    assert!(text.contains("The agent cannot fork a session"), "{text}");
    state.update(key("backspace"));
    state.update(key("backspace"));
    state.update(key("backspace"));
    state.update(key("backspace"));
    typed(&mut state, "palette");
    assert!(screen(&state).contains("Ctrl+P"));
}

#[test]
fn the_help_shows_keys_and_descriptions() {
    let mut state = state();
    state.update(key("f1"));
    let text = screen(&state);
    let row = text
        .lines()
        .find(|line| line.contains("Ctrl+G"))
        .expect("the row of the editor");
    assert!(row.contains("Edit the draft in"), "{row}");
}
