//! The state side of the `mcp-servers` capability: the servers of the
//! configuration reach the adapter before the next setup request.

use std::path::PathBuf;

use lott_core::{
    AgentEvent, Event, McpServer, McpTransport, ModelCommand, Note, Settings, State, action,
};

fn server(name: &str) -> McpServer {
    McpServer {
        name: name.into(),
        unset_variable: None,
        transport: McpTransport::Http {
            url: format!("https://{name}.example/mcp"),
            headers: Vec::new(),
        },
    }
}

fn settings(servers: Vec<McpServer>) -> Settings {
    Settings {
        mcp_servers: servers,
        ..Settings::default()
    }
}

fn connect(state: &mut State) {
    state.set_directory(PathBuf::from("/work/app"));
    state.update(Event::Agent(AgentEvent::Connected {
        name: "Fake".into(),
    }));
}

fn new_session(state: &mut State) {
    state.update(Event::Run(action::action("session.new").unwrap()));
}

fn kinds(commands: &[ModelCommand]) -> Vec<&'static str> {
    commands
        .iter()
        .map(|command| match command {
            ModelCommand::SetMcpServers(_) => "servers",
            ModelCommand::NewSession { .. } => "new",
            _ => "other",
        })
        .collect()
}

#[test]
fn the_servers_come_before_the_first_setup_request() {
    let mut state = State::new(settings(vec![server("docs")]), Vec::new());
    connect(&mut state);

    let commands = state.take_commands();

    assert_eq!(kinds(&commands), ["servers", "new"]);
    assert_eq!(
        commands[0],
        ModelCommand::SetMcpServers(vec![server("docs")])
    );
}

#[test]
fn no_server_sends_no_command() {
    let mut state = State::default();
    connect(&mut state);

    assert_eq!(kinds(&state.take_commands()), ["new"]);
}

// Scenario: configuration > Tables of servers and providers > Reload of a server
#[test]
fn a_reload_reaches_the_next_setup_request() {
    let mut state = State::new(settings(Vec::new()), Vec::new());
    connect(&mut state);
    state.take_commands();

    let notes = vec![Note::warning(
        "mcp_servers changed: it applies to the next session",
    )];
    state.apply_reload(settings(vec![server("docs")]), notes, None);
    assert!(state.take_commands().is_empty(), "no request, no command");
    new_session(&mut state);
    let commands = state.take_commands();

    assert_eq!(kinds(&commands), ["servers", "new"]);
    assert_eq!(
        commands[0],
        ModelCommand::SetMcpServers(vec![server("docs")])
    );
    new_session(&mut state);
    assert_eq!(kinds(&state.take_commands()), ["new"], "sent one time");
}

#[test]
fn a_new_agent_process_gets_the_servers_again() {
    let mut state = State::new(settings(vec![server("docs")]), Vec::new());
    connect(&mut state);
    state.take_commands();

    state.update(Event::AgentStarting);
    new_session(&mut state);

    assert_eq!(kinds(&state.take_commands()), ["servers", "new"]);
}
