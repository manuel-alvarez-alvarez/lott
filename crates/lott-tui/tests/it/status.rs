//! View tests of the status view of the `diagnostics` capability on a backend
//! in memory.

use std::ffi::OsString;
use std::path::PathBuf;

use insta::assert_snapshot;
use lott_core::model::SessionEvent;
use lott_core::{
    Abilities, AgentCommand, AgentEvent, AuthKind, AuthMethod, Event, HandshakeInfo, Key,
    McpServer, McpTransport, Settings, State, StatusContext,
};
use ratatui::Terminal;
use ratatui::backend::TestBackend;

fn key(name: &str) -> Event {
    Event::Key(Key::parse(name).expect("valid key name"))
}

fn typed(state: &mut State, text: &str) {
    for c in text.chars() {
        state.update(key(&c.to_string()));
    }
}

fn info() -> HandshakeInfo {
    HandshakeInfo {
        protocol: 1,
        name: Some("fake".into()),
        title: Some("Fake Agent".into()),
        version: Some("1.2.0".into()),
    }
}

fn context() -> StatusContext {
    StatusContext {
        config: Some((PathBuf::from("/home/u/.config/lott/config.toml"), true)),
        command: Some(AgentCommand {
            program: OsString::from("fake-agent"),
            args: vec![OsString::from("--stdio")],
            ..AgentCommand::default()
        }),
        environment: vec!["API_KEY".into()],
        terminal: vec!["synchronized output".into()],
    }
}

/// A connected state with a visible session and the status view open.
fn connected(info: HandshakeInfo, abilities: Abilities) -> State {
    connected_with(Settings::default(), info, abilities)
}

/// Like [`connected`], with these settings.
fn connected_with(settings: Settings, info: HandshakeInfo, abilities: Abilities) -> State {
    let mut state = State::new(settings, Vec::new());
    state.set_directory(PathBuf::from("/start"));
    state.set_status_context(context());
    state.update(Event::Agent(AgentEvent::Handshake(info)));
    state.update(Event::Agent(AgentEvent::Abilities {
        abilities,
        auth_methods: vec![
            AuthMethod {
                id: "key".into(),
                name: "API key".into(),
                description: None,
                kind: AuthKind::Agent,
            },
            AuthMethod {
                id: "web".into(),
                name: "Browser".into(),
                description: None,
                kind: AuthKind::Agent,
            },
        ],
    }));
    state.update(Event::Agent(AgentEvent::Connected {
        name: "Fake Agent".into(),
    }));
    state.update(Event::Agent(AgentEvent::Session(SessionEvent::Opened {
        id: "s1".into(),
        cwd: PathBuf::from("/work"),
        additional_directories: vec![PathBuf::from("/extra")],
    })));
    // The commands of the session setup are not the subject of the tests.
    state.take_commands();
    state
}

fn open_status(state: &mut State) {
    typed(state, "/status");
    state.update(key("enter"));
}

fn backend(state: &State) -> Terminal<TestBackend> {
    let mut terminal = Terminal::new(TestBackend::new(60, 44)).unwrap();
    terminal.draw(|frame| lott_tui::view(state, frame)).unwrap();
    terminal
}

fn screen(state: &State) -> String {
    let terminal = backend(state);
    let buffer = terminal.backend().buffer();
    (0..44)
        .map(|y| (0..60).map(|x| buffer[(x, y)].symbol()).collect::<String>())
        .collect::<Vec<_>>()
        .join("\n")
}

fn all_abilities() -> Abilities {
    Abilities {
        list_sessions: true,
        load_session: true,
        resume_session: true,
        close_session: true,
        delete_session: true,
        fork_session: true,
        rename_session: true,
        additional_directories: true,
        logout: true,
        image_prompt: true,
        audio_prompt: true,
        embedded_context: true,
        steering: true,
        archive: true,
        providers: true,
        no_sessions: false,
        ..Abilities::default()
    }
}

// Scenario: diagnostics > Status view > Status table
// Scenario: diagnostics > Capability lines of the status view > Capability line table
#[test]
fn the_status_view_shows_each_row_in_order() {
    let mut state = connected(info(), all_abilities());
    open_status(&mut state);

    assert_snapshot!(backend(&state).backend(), @r#"
        "── Status ──────────────────────────────────────────────────"
        "    lott                                                    "
        "    lott: 0.1.0                                             "
        "    Configuration: /home/u/.config/lott/config.toml         "
        "                                                            "
        "    Agent                                                   "
        "    Agent: fake                                             "
        "    Agent title: Fake Agent                                 "
        "    Agent version: 1.2.0                                    "
        "    Command: fake-agent --stdio                             "
        "    Environment: API_KEY=•••                                "
        "    Protocol: ACP 1                                         "
        "    Auth methods: API key, Browser                          "
        "                                                            "
        "    Session                                                 "
        "    Session: s1                                             "
        "    Directory: /work                                        "
        "    Additional directories: /extra                          "
        "    Live sessions: 1                                        "
        "                                                            "
        "    MCP servers                                             "
        "    none                                                    "
        "                                                            "
        "    Terminal                                                "
        "    Terminal: synchronized output                           "
        "                                                            "
        "    Capabilities                                            "
        "    session/load: yes                                       "
        "    session/resume: yes                                     "
        "    session/list: yes                                       "
        "    session/close: yes                                      "
        "    session/delete: yes                                     "
        "    session/fork: yes                                       "
        "    session/set_title: yes                                  "
        "    additional directories: yes                             "
        "    image: yes                                              "
        "    audio: yes                                              "
        "    embedded context: yes                                   "
        "    logout: yes                                             "
        "    steering: yes                                           "
        "    session/archive: yes                                    "
        "    providers: yes                                          "
        "                                                            "
        " Esc close                                                  "
    "#);
}

// Scenario: diagnostics > Status view > Open with the slash name
#[test]
fn the_slash_name_opens_the_status_without_a_prompt() {
    let mut state = connected(info(), Abilities::default());
    open_status(&mut state);

    let screen = screen(&state);
    for line in [
        "Agent: fake",
        "Agent title: Fake Agent",
        "Agent version: 1.2.0",
        "Protocol: ACP 1",
    ] {
        assert!(screen.contains(line), "{line}\n{screen}");
    }
    let commands = state.take_commands();
    assert!(commands.is_empty(), "{commands:?}");
}

#[test]
fn values_that_the_agent_did_not_report_show_not_reported() {
    let none = HandshakeInfo {
        name: None,
        title: None,
        version: None,
        ..info()
    };
    let mut state = State::new(Settings::default(), Vec::new());
    state.update(Event::Agent(AgentEvent::Handshake(none)));
    state.update(Event::Agent(AgentEvent::Connected { name: "x".into() }));
    open_status(&mut state);

    let screen = screen(&state);
    for line in [
        "Agent: not reported",
        "Agent version: not reported",
        "Auth methods: none",
    ] {
        assert!(screen.contains(line), "{line}\n{screen}");
    }
}

// Scenario: diagnostics > Status values that are not known > Before the handshake
#[test]
fn before_the_handshake_the_status_shows_not_connected() {
    let mut state = State::new(Settings::default(), Vec::new());
    state.set_directory(PathBuf::from("/start"));
    open_status(&mut state);

    let screen = screen(&state);
    for line in [
        "Protocol: not connected",
        "Session: none",
        "Directory: /start",
        "Configuration: ~/.config/lott/config.toml (no file)",
    ] {
        assert!(screen.contains(line), "{line}\n{screen}");
    }
    assert!(!screen.contains("Capabilities"), "{screen}");
}

#[test]
fn an_agent_without_capabilities_shows_no_everywhere() {
    let mut state = connected(info(), Abilities::default());
    open_status(&mut state);

    let lines = state.status_lines();
    let at = lines.iter().position(|l| l == "Capabilities").unwrap();
    // The 15 capability lines come before the heading `Messages`.
    let end = lines.iter().position(|l| l == "Messages").unwrap();
    assert_eq!(end - at - 1, 15);
    assert!(
        lines[at + 1..end].iter().all(|l| l.ends_with(": no")),
        "{lines:?}"
    );
}

#[test]
fn an_agent_that_loads_sessions_shows_yes_for_session_load_only() {
    let abilities = Abilities {
        load_session: true,
        ..Abilities::default()
    };
    let mut state = connected(info(), abilities);
    open_status(&mut state);

    let screen = screen(&state);
    assert!(screen.contains("session/load: yes"), "{screen}");
    assert!(screen.contains("session/resume: no"), "{screen}");
}

// Scenario: diagnostics > Copy of the status > Copy the status
#[test]
fn y_copies_all_lines_of_the_status() {
    let mut state = connected(info(), Abilities::default());
    open_status(&mut state);
    state.update(key("y"));

    let copy = state.take_copy().expect("a copy request");
    assert!(
        copy.text.lines().any(|l| l == "Protocol: ACP 1"),
        "{}",
        copy.text
    );
    assert_eq!(copy.label, "Copied the status");
}

#[test]
fn the_status_hides_the_values_of_the_environment() {
    let mut state = connected(info(), Abilities::default());
    open_status(&mut state);

    let screen = screen(&state);
    assert!(screen.contains("Environment: API_KEY=•••"), "{screen}");
}

#[test]
fn q_closes_the_status() {
    let mut state = connected(info(), Abilities::default());
    open_status(&mut state);
    state.update(key("q"));

    assert!(!screen(&state).contains("Capabilities"));
}

fn draw(state: &State, columns: u16, rows: u16) -> Vec<String> {
    let mut terminal = Terminal::new(TestBackend::new(columns, rows)).unwrap();
    terminal.draw(|frame| lott_tui::view(state, frame)).unwrap();
    let buffer = terminal.backend().buffer();
    (0..rows)
        .map(|y| {
            (0..columns)
                .map(|x| buffer[(x, y)].symbol())
                .collect::<String>()
                .trim_end()
                .to_owned()
        })
        .collect()
}

/// Draw, as the loop does before each key, then press `name`.
fn press_after_draw(state: &mut State, columns: u16, rows: u16, name: &str) {
    draw(state, columns, rows);
    state.update(key(name));
}

/// The state of a screen of `columns` x `rows` with the status view open.
fn small(columns: u16, rows: u16) -> State {
    let mut state = connected(info(), all_abilities());
    state.update(Event::Resize { columns, rows });
    open_status(&mut state);
    state
}

#[test]
fn a_short_screen_scrolls_the_status() {
    let mut state = small(60, 16);

    let top = draw(&state, 60, 16).join("\n");
    assert!(
        top.contains("lott: 0.1.0") && !top.contains("steering"),
        "{top}"
    );
    press_after_draw(&mut state, 60, 16, "shift+g");
    let bottom = draw(&state, 60, 16).join("\n");
    assert!(
        bottom.contains("steering: yes") && !bottom.contains("lott: 0.1.0"),
        "{bottom}"
    );
    press_after_draw(&mut state, 60, 16, "g");
    assert!(draw(&state, 60, 16).join("\n").contains("lott: 0.1.0"));
}

#[test]
fn wrapped_lines_scroll_to_the_last_row() {
    // At 24 columns the long lines wrap, so the rows outnumber the lines.
    let mut state = small(24, 14);
    for _ in 0..3 {
        press_after_draw(&mut state, 24, 14, "shift+g");
    }
    let rows = draw(&state, 24, 14);

    // The last row of the view is the last row of the last line.
    let last = rows
        .iter()
        .position(|row| row.starts_with("│steering: yes"));
    let border = rows.iter().position(|row| row.starts_with('└'));
    assert_eq!(last.map(|n| n + 1), border, "{rows:#?}");
    // One more key down does not scroll past the end.
    press_after_draw(&mut state, 24, 14, "j");
    assert_eq!(draw(&state, 24, 14), rows);
}

#[test]
fn a_tall_draft_does_not_hide_the_last_rows() {
    let mut state = connected(info(), all_abilities());
    state.update(Event::Resize {
        columns: 60,
        rows: 20,
    });
    state.update(Event::Paste("a\nb\nc\nd\ne".into()));
    let status = lott_core::action::action("app.status").expect("the action exists");
    state.update(Event::Run(status));
    press_after_draw(&mut state, 60, 20, "shift+g");
    let rows = draw(&state, 60, 20);

    assert!(
        rows.iter().any(|row| row.contains("steering: yes")),
        "{rows:#?}"
    );
}

fn servers(list: Vec<McpServer>) -> Settings {
    Settings {
        mcp_servers: list,
        ..Settings::default()
    }
}

fn stdio(name: &str) -> McpServer {
    McpServer {
        name: name.into(),
        unset_variable: None,
        transport: McpTransport::Stdio {
            command: "/usr/bin/mcp-fs".into(),
            args: Vec::new(),
            env: Vec::new(),
        },
    }
}

fn http(name: &str, headers: Vec<(String, String)>) -> McpServer {
    McpServer {
        name: name.into(),
        unset_variable: None,
        transport: McpTransport::Http {
            url: "https://docs.example/mcp".into(),
            headers,
        },
    }
}

/// The lines of the status view under the heading `MCP servers`.
fn server_lines(state: &State) -> Vec<String> {
    state
        .status_lines()
        .into_iter()
        .skip_while(|line| line != "MCP servers")
        .skip(1)
        .take_while(|line| line != "Terminal")
        .collect()
}

// Scenario: mcp-servers > Servers in the status view > Sent and skipped
#[test]
fn sent_and_skipped() {
    let settings = servers(vec![stdio("fs"), http("docs", Vec::new())]);
    let mut state = connected_with(settings, info(), Abilities::default());
    open_status(&mut state);

    assert_eq!(
        server_lines(&state),
        [
            "fs: stdio, sent",
            "docs: http, skipped: the agent does not accept http"
        ]
    );
    let screen = screen(&state);
    assert!(screen.contains("    docs: http, skipped: the agent does not accept http"));
}

// Scenario: mcp-servers > Servers in the status view > Sent and skipped
#[test]
fn a_server_before_the_handshake_shows_not_connected() {
    let state = State::new(servers(vec![stdio("fs")]), Vec::new());

    assert_eq!(server_lines(&state), ["fs: stdio, not connected"]);
}

// Scenario: mcp-servers > Servers in the status view > No server
#[test]
fn no_server() {
    let state = connected(info(), Abilities::default());

    assert_eq!(server_lines(&state), ["none"]);
}

// Scenario: mcp-servers > Servers in the status view > Secret in a header
#[test]
fn secret_in_a_header() {
    let headers = vec![("Authorization".to_owned(), "s3cret".to_owned())];
    let settings = servers(vec![http("docs", headers)]);
    let mut state = connected_with(settings, info(), all_abilities());
    open_status(&mut state);

    let lines = state.status_lines().join("\n");
    assert!(!lines.contains("s3cret"), "{lines}");
    assert!(!screen(&state).contains("s3cret"));
    state.update(key("y"));
    let copy = state.take_copy().expect("the status is copied");
    assert!(!copy.text.contains("s3cret"), "{}", copy.text);
}

// Scenario: diagnostics > Headings of the status view > Headings in order
#[test]
fn headings_in_order() {
    let mut state = connected(info(), all_abilities());
    state.set_footer_message("one message");
    let names = [
        "lott",
        "Agent",
        "Session",
        "MCP servers",
        "Terminal",
        "Capabilities",
        "Messages",
    ];

    let headings: Vec<String> = state
        .status_lines()
        .into_iter()
        .filter(|line| names.contains(&line.as_str()))
        .collect();

    assert_eq!(headings, names);
}

// Scenario: providers > Header values from the environment > Variable of a server
#[test]
fn a_server_with_an_unset_variable_shows_the_skip() {
    let mut docs = http("docs", Vec::new());
    docs.unset_variable = Some("DOCS_KEY".into());
    let abilities = Abilities {
        mcp_http: true,
        ..Abilities::default()
    };
    let state = connected_with(servers(vec![docs]), info(), abilities);

    assert_eq!(
        server_lines(&state),
        ["docs: http, skipped: unset variable DOCS_KEY"]
    );
}

// Scenario: diagnostics > Capability lines of the status view > Capability line table
#[test]
fn capability_line_table() {
    let mut state = connected(info(), all_abilities());
    open_status(&mut state);

    let lines = state.status_lines();
    let at = lines.iter().position(|l| l == "Capabilities").unwrap();
    let end = lines.iter().position(|l| l == "Messages").unwrap();
    let names: Vec<&str> = lines[at + 1..end]
        .iter()
        .map(|line| line.split(':').next().unwrap())
        .collect();
    assert_eq!(
        names,
        [
            "session/load",
            "session/resume",
            "session/list",
            "session/close",
            "session/delete",
            "session/fork",
            "session/set_title",
            "additional directories",
            "image",
            "audio",
            "embedded context",
            "logout",
            "steering",
            "session/archive",
            "providers",
        ]
    );
    assert!(lines[at + 1..end].iter().all(|l| l.ends_with(": yes")));
}
