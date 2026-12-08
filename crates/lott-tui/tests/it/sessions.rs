//! The view rules of the `sessions` capability, on a backend in memory.

use std::path::PathBuf;

use lott_core::model::SessionEvent;
use lott_core::{AgentEvent, Event, State};
use ratatui::Terminal;
use ratatui::backend::TestBackend;

fn screen_text(state: &State) -> String {
    let mut terminal = Terminal::new(TestBackend::new(60, 12)).unwrap();
    terminal
        .draw(|frame| lott_tui::view(state, frame))
        .expect("the screen draws");
    let buffer = terminal.backend().buffer();
    let width = usize::from(buffer.area.width);
    buffer
        .content
        .chunks(width)
        .map(|row| row.iter().map(|cell| cell.symbol()).collect::<String>())
        .collect::<Vec<_>>()
        .join("\n")
}

fn session(event: SessionEvent) -> Event {
    Event::Agent(AgentEvent::Session(event))
}

fn connected_state() -> State {
    let mut state = State::default();
    state.update(Event::Agent(AgentEvent::Connected {
        name: "Fake Agent".into(),
    }));
    state
}

// Scenario: sessions > Session setup states > Agent has not answered
#[test]
fn the_start_view_shows_the_agent_and_the_starting_session() {
    let state = connected_state();

    let screen = screen_text(&state);

    assert!(screen.contains("Connected"), "{screen}");
    assert!(screen.contains("Fake Agent"), "{screen}");
    assert!(screen.contains("Starting session"), "{screen}");
}

// Scenario: sessions > First session > Session is ready
#[test]
fn a_ready_session_hides_the_starting_text() {
    let mut state = connected_state();

    state.update(session(SessionEvent::Opened {
        id: "s1".into(),
        cwd: PathBuf::from("/work/app"),
        additional_directories: Vec::new(),
    }));

    assert_eq!(state.visible().unwrap().id.0, "s1");
    let screen = screen_text(&state);
    assert!(!screen.contains("Starting session"), "{screen}");
}

// Scenario: sessions > Session start failure > First session fails
#[test]
fn a_failed_first_session_shows_the_failure_on_the_start_view() {
    let mut state = connected_state();

    state.update(session(SessionEvent::SetupFailed {
        local: None,
        text: "Error -32603: boom".into(),
        login: false,
    }));

    let screen = screen_text(&state);
    assert!(screen.contains("Session failed"), "{screen}");
    assert!(screen.contains("Error -32603: boom"), "{screen}");
    assert!(!screen.contains("Starting session"), "{screen}");
    assert_eq!(state.sessions().live().count(), 0);
}

// The login view of the capability `authentication` is not part of this test.
#[test]
fn a_login_error_shows_no_session_failed_text() {
    let mut state = connected_state();

    state.update(session(SessionEvent::SetupFailed {
        local: None,
        text: "Error -32000: authentication required".into(),
        login: true,
    }));

    let screen = screen_text(&state);
    assert!(!screen.contains("Session failed"), "{screen}");
}

// Scenario: sessions > Session start failure > Second session fails
#[test]
fn a_failed_second_session_shows_its_error_in_the_footer() {
    let mut state = connected_state();
    state.update(session(SessionEvent::Opened {
        id: "s1".into(),
        cwd: PathBuf::from("/work/app"),
        additional_directories: Vec::new(),
    }));
    state.update(Event::Run(
        lott_core::action::action("session.new").unwrap(),
    ));

    state.update(session(SessionEvent::SetupFailed {
        local: None,
        text: "Error -32603: boom".into(),
        login: false,
    }));

    assert_eq!(state.visible().unwrap().id.0, "s1");
    let screen = screen_text(&state);
    assert!(
        screen.contains("Session failed: Error -32603: boom"),
        "{screen}"
    );
}

// --- Session list view tests ---

fn screen_sized_at(state: &State, width: u16, height: u16, wall: std::time::SystemTime) -> String {
    let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
    terminal
        .draw(|frame| lott_tui::view_at_time(state, frame, std::time::Instant::now(), wall))
        .expect("the screen draws");
    let buffer = terminal.backend().buffer();
    let w = usize::from(buffer.area.width);
    buffer
        .content
        .chunks(w)
        .map(|row| row.iter().map(|cell| cell.symbol()).collect::<String>())
        .collect::<Vec<_>>()
        .join("\n")
}

fn utc(secs: u64) -> std::time::SystemTime {
    std::time::UNIX_EPOCH + std::time::Duration::from_secs(secs)
}

fn press(state: &mut State, name: &str) {
    state.update(Event::Key(lott_core::Key::parse(name).unwrap()));
}

fn list_ready_state(list_ability: bool, ascii: bool) -> State {
    let mut settings = lott_core::Settings::default();
    settings.ui.ascii = ascii;
    let mut state = State::new(settings, Vec::new());
    state.set_directory(PathBuf::from("/work/app"));
    state.set_home(Some(PathBuf::from("/home/ana")));
    state.update(Event::Agent(AgentEvent::Abilities {
        abilities: lott_core::Abilities {
            list_sessions: list_ability,
            ..lott_core::Abilities::default()
        },
        auth_methods: Vec::new(),
    }));
    state.update(Event::Agent(AgentEvent::Connected {
        name: "Fake Agent".into(),
    }));
    state.update(session(SessionEvent::Opened {
        id: "s1".into(),
        cwd: PathBuf::from("/work/app"),
        additional_directories: Vec::new(),
    }));
    state.take_commands();
    state
}

// Scenario: sessions > Header of the session list > Header with an agent list
// Scenario: sessions > Session marks > Request wins over work
// Scenario: sessions > Row of the session list > Directory in the scope all directories
#[test]
fn session_list_renders_header_marks_titles_directories_and_times() {
    let now = utc(1_796_558_400);
    let mut state = list_ready_state(true, false);
    let two_min_ago = now - std::time::Duration::from_secs(120);
    state.update(session(SessionEvent::Update {
        session: "s1".into(),
        time: Some(two_min_ago),
        update: lott_core::model::SessionUpdate::State(lott_core::model::StateReport {
            state: lott_core::model::ReportedState::Running,
            stop_reason: None,
            background: None,
        }),
    }));
    state.update(session(SessionEvent::Update {
        session: "s1".into(),
        time: Some(two_min_ago),
        update: lott_core::model::SessionUpdate::RequestWaiting(lott_core::model::PendingRequest {
            id: "r1".into(),
            kind: lott_core::model::RequestKind::Permission {
                details: None,
                tool_call: None,
                options: Vec::new(),
            },
        }),
    }));
    state.update(session(SessionEvent::Update {
        session: "s1".into(),
        time: Some(now),
        update: lott_core::model::SessionUpdate::Info {
            title: lott_core::model::Field::Value("Port race".into()),
            updated_at: lott_core::model::Field::Keep,
        },
    }));

    press(&mut state, "f2");
    state.take_commands();
    let screen = screen_sized_at(&state, 60, 12, now);
    assert!(screen.contains("── Sessions "), "{screen}");
    assert!(screen.contains(" this directory ──"), "{screen}");
    assert!(screen.contains("!  Port race"), "{screen}");
    assert!(screen.contains("2m"), "{screen}");
    assert!(screen.contains("Loading"), "{screen}");

    // Switch to all directories and load a stored session under /home/ana.
    press(&mut state, "tab");
    state.take_commands();
    state.update(Event::Agent(AgentEvent::SessionList {
        sessions: vec![lott_core::StoredSession {
            id: "s9".into(),
            cwd: PathBuf::from("/home/ana/src/lib"),
            title: Some("Lib fix".into()),
            updated_at: Some(now - std::time::Duration::from_secs(3 * 3600)),
        }],
        next_cursor: None,
    }));

    let screen = screen_sized_at(&state, 60, 12, now);
    assert!(screen.contains(" all directories ──"), "{screen}");
    assert!(screen.contains("Lib fix"), "{screen}");
    assert!(screen.contains("~/src/lib"), "{screen}");
    assert!(screen.contains("3h"), "{screen}");
}

// Scenario: sessions > Long rows of the session list > Row on a screen of 40 columns
#[test]
fn session_list_on_40_columns_truncates_title_and_keeps_mark_and_time() {
    let now = utc(1_796_558_400);
    let mut state = list_ready_state(false, false);
    state.update(session(SessionEvent::Update {
        session: "s1".into(),
        time: Some(now),
        update: lott_core::model::SessionUpdate::Info {
            title: lott_core::model::Field::Value("a".repeat(60)),
            updated_at: lott_core::model::Field::Value(now - std::time::Duration::from_secs(120)),
        },
    }));

    press(&mut state, "f2");
    let screen = screen_sized_at(&state, 40, 12, now);
    let lines: Vec<&str> = screen.lines().collect();

    assert!(lines[0].starts_with("── Sessions known to"), "{screen}");
    assert!(lines[0].ends_with(" this directory ──"), "{screen}");
    let row = lines[1];
    assert!(row.starts_with("▌○  a"), "{row:?}");
    assert!(row.contains("…"), "{row:?}");
    assert!(row.trim_end().ends_with("2m"), "{row:?}");
    assert_eq!(row.chars().count(), 40, "{row:?}");
}

#[test]
fn session_list_uses_ascii_marks_when_ui_ascii_is_on() {
    let now = utc(1_796_558_400);
    let mut state = list_ready_state(false, true);
    state.update(session(SessionEvent::Update {
        session: "s1".into(),
        time: Some(now),
        update: lott_core::model::SessionUpdate::State(lott_core::model::StateReport {
            state: lott_core::model::ReportedState::Running,
            stop_reason: None,
            background: None,
        }),
    }));

    press(&mut state, "f2");
    let screen = screen_sized_at(&state, 60, 12, now);
    assert!(screen.contains("*  New session"), "{screen}");
}

mod operations {
    use std::path::PathBuf;

    use lott_core::model::{ContentBlock, MessageKind, SessionEvent, SessionUpdate};
    use lott_core::{
        Abilities, AgentEvent, Event, Key, ModelCommand, State, StoredSession, action,
    };

    use super::{screen_text, session};

    fn press(state: &mut State, name: &str) {
        state.update(Event::Key(Key::parse(name).expect("a key name")));
    }

    /// A connected agent that can load and list, with the ready session `s1`.
    fn ready() -> State {
        let mut state = State::default();
        state.set_directory(PathBuf::from("/work/app"));
        state.update(Event::Agent(AgentEvent::Abilities {
            abilities: Abilities {
                list_sessions: true,
                load_session: true,
                delete_session: true,
                rename_session: true,
                ..Abilities::default()
            },
            auth_methods: Vec::new(),
        }));
        state.update(Event::Agent(AgentEvent::Connected {
            name: "Fake Agent".into(),
        }));
        state.update(session(SessionEvent::Opened {
            id: "s1".into(),
            cwd: PathBuf::from("/work/app"),
            additional_directories: Vec::new(),
        }));
        state.take_commands();
        state
    }

    /// The session list with the stored session `s9` selected.
    fn stored_selected() -> State {
        let mut state = ready();
        press(&mut state, "f2");
        state.update(Event::Agent(AgentEvent::SessionList {
            sessions: vec![StoredSession {
                id: "s9".into(),
                cwd: PathBuf::from("/work/other"),
                title: Some("Old work".into()),
                updated_at: None,
            }],
            next_cursor: None,
        }));
        press(&mut state, "down");
        state.take_commands();
        state
    }

    // Scenario: sessions > Loading session > Replay is pending
    #[test]
    fn a_pending_replay_shows_loading_session() {
        let mut state = stored_selected();
        press(&mut state, "enter");
        let commands = state.take_commands();
        assert!(
            matches!(&commands[..], [ModelCommand::OpenSession { id, .. }] if id.0 == "s9"),
            "{commands:?}"
        );
        // The adapter tells that the open request is out, then the replay comes.
        state.update(session(SessionEvent::Loading {
            id: "s9".into(),
            cwd: PathBuf::from("/work/other"),
            additional_directories: Vec::new(),
        }));
        state.update(session(SessionEvent::Update {
            session: "s9".into(),
            time: None,
            update: SessionUpdate::MessageChunk {
                kind: MessageKind::User,
                id: None,
                block: ContentBlock::Text("hi".into()),
            },
        }));

        let screen = screen_text(&state);

        assert!(screen.contains("Loading session"), "{screen}");
        assert!(!screen.contains("hi"), "{screen}");

        state.update(session(SessionEvent::Loaded { id: "s9".into() }));
        let screen = screen_text(&state);
        assert!(!screen.contains("Loading session"), "{screen}");
        assert!(screen.contains("hi"), "{screen}");
    }

    // Scenario: sessions > Confirmation dialog > Title table
    #[test]
    fn the_delete_confirmation_shows_over_the_session_list() {
        let mut state = stored_selected();
        press(&mut state, "delete");

        let screen = screen_text(&state);

        assert!(screen.contains("Delete this session for ever?"), "{screen}");
        assert!(screen.contains("Delete session"), "{screen}");
        assert!(screen.contains("Enter yes  Esc no"), "{screen}");
    }

    #[test]
    fn the_rename_input_shows_its_label_and_text() {
        let mut state = ready();
        state.update(Event::Run(action::action("session.rename").unwrap()));
        for c in "Port".chars() {
            press(&mut state, &c.to_string().to_lowercase());
        }

        let screen = screen_text(&state);

        assert!(screen.contains("Rename session"), "{screen}");
        assert!(screen.contains("port"), "{screen}");
    }
}

// ---- The second row of the session list ----

use std::time::{Duration, SystemTime};

use lott_core::catalog::SelectedAgent;
use lott_core::{Abilities, SessionEntry, SessionIndex, StoredSession};
use ratatui::style::Modifier;

fn stored(id: &str, title: &str) -> StoredSession {
    StoredSession {
        id: id.into(),
        cwd: PathBuf::from("/work"),
        title: Some(title.to_owned()),
        updated_at: Some(SystemTime::now() - Duration::from_secs(120)),
    }
}

/// A state with the session list open and the stored sessions `sessions`. The
/// local index has `entries`, as `(id, first prompt, messages)`.
fn listed(sessions: Vec<StoredSession>, entries: &[(&str, &str, usize)]) -> State {
    let mut settings = lott_core::Settings::default();
    settings.ui.theme = Some("dark".into());
    settings.ui.colors = lott_core::settings::Colors::TrueColor;
    let mut state = State::new(settings, Vec::new());
    state.update(Event::Agent(AgentEvent::Connected {
        name: "Fake Agent".into(),
    }));
    state.set_selected_agent(SelectedAgent::Named {
        name: "fake".into(),
    });
    let agent = state.agent_identity().expect("an agent identity");
    state.load_session_index(SessionIndex::new(
        entries
            .iter()
            .map(|(id, prompt, messages)| SessionEntry {
                agent: agent.clone(),
                id: (*id).into(),
                cwd: PathBuf::from("/work"),
                title: None,
                updated_at: SystemTime::now(),
                first_prompt: Some((*prompt).to_owned()),
                messages: Some(*messages),
            })
            .collect(),
    ));
    state.update(Event::Agent(AgentEvent::Abilities {
        abilities: Abilities {
            list_sessions: true,
            ..Abilities::default()
        },
        auth_methods: Vec::new(),
    }));
    state.update(Event::Run(
        lott_core::action::action("session.list").unwrap(),
    ));
    state.update(Event::Agent(AgentEvent::SessionList {
        sessions,
        next_cursor: None,
    }));
    state
}

fn rows_at(state: &State, columns: u16) -> (Vec<String>, ratatui::buffer::Buffer) {
    let mut terminal = Terminal::new(TestBackend::new(columns, 14)).unwrap();
    terminal
        .draw(|frame| lott_tui::view(state, frame))
        .expect("the screen draws");
    let buffer = terminal.backend().buffer().clone();
    let rows = (0..buffer.area.height)
        .map(|y| {
            (0..columns)
                .map(|x| buffer[(x, y)].symbol())
                .collect::<String>()
        })
        .collect();
    (rows, buffer)
}

// Scenario: sessions > Second row of the session list > Session that lott opened before
#[test]
fn session_that_lott_opened_before() {
    let state = listed(
        vec![stored("s1", "Parser")],
        &[("s1", "fix the parser", 14)],
    );

    let (rows, buffer) = rows_at(&state, 60);

    let at = rows
        .iter()
        .position(|row| row.contains("Parser"))
        .expect("the row of s1");
    let second: String = rows[at + 1].chars().skip(4).collect();
    assert_eq!(second.trim_end(), "fix the parser · 14 messages");
    let cell = &buffer[(4, u16::try_from(at + 1).unwrap())];
    assert_ne!(cell.fg, buffer[(4, u16::try_from(at).unwrap())].fg, "dim");
    assert!(!cell.modifier.contains(Modifier::BOLD));
}

// Scenario: sessions > Second row of the session list > Session that lott did not open
#[test]
fn session_that_lott_did_not_open() {
    let state = listed(vec![stored("s9", "Nine"), stored("s8", "Eight")], &[]);

    let (rows, _) = rows_at(&state, 60);

    let place = |name: &str| rows.iter().position(|row| row.contains(name)).unwrap();
    assert_eq!(place("Eight").abs_diff(place("Nine")), 1, "{rows:#?}");
}

// Scenario: sessions > Second row of the session list > Long first prompt
#[test]
fn long_first_prompt() {
    let prompt = "x".repeat(100);
    let state = listed(vec![stored("s1", "Parser")], &[("s1", &prompt, 3)]);

    let (rows, _) = rows_at(&state, 40);

    let at = rows
        .iter()
        .position(|row| row.contains("Parser"))
        .expect("the row of s1");
    let second = rows[at + 1].trim_end();
    assert!(second.ends_with('…'), "{second:?}");
    assert!(
        rows[at + 2].trim().is_empty() || !rows[at + 2].contains('x'),
        "the second row does not wrap: {rows:#?}"
    );
}
