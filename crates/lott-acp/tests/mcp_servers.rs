//! The `mcp-servers` capability on the wire: the servers that the setup
//! requests carry, in ACP v1 and in ACP v2.
//!
//! Each test drives one machine with the lines of the agent and reads the
//! lines that the machine writes.

use lott_acp::{v1, v2};
use lott_core::diagnostics::WireItem;
use lott_core::model::{NoteKind, SessionEvent, SessionUpdate};
use lott_core::{AgentEvent, McpServer, McpTransport, ModelCommand};
use lott_fake_agent::{initialize_result_v2, initialize_result_with};
use serde_json::{Value, json};

const CWD: &str = "/work/app";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Version {
    V1,
    V2,
}

enum Inner {
    V1(Box<v1::Machine>),
    V2(Box<v2::Machine>),
}

/// A connected machine, the lines that it wrote and the events that it gave.
struct Run {
    machine: Inner,
    lines: Vec<Value>,
    events: Vec<AgentEvent>,
    wire: Vec<WireItem>,
}

/// `capabilities` is the `agentCapabilities` of v1 and the `capabilities` of v2.
fn agent(version: Version, capabilities: Value) -> Run {
    let (machine, result) = match version {
        Version::V1 => (
            Inner::V1(Box::new(v1::Machine::new("fake-agent"))),
            initialize_result_with(capabilities),
        ),
        Version::V2 => (
            Inner::V2(Box::new(v2::Machine::new("fake-agent"))),
            initialize_result_v2(capabilities),
        ),
    };
    let mut run = Run {
        machine,
        lines: Vec::new(),
        events: Vec::new(),
        wire: Vec::new(),
    };
    let outputs = match &mut run.machine {
        Inner::V1(machine) => machine.start().into_iter().map(Out::from).collect(),
        Inner::V2(machine) => machine.start().into_iter().map(Out::from).collect(),
    };
    run.absorb(outputs);
    run.respond(1, result);
    run
}

enum Out {
    Line(String),
    Event(AgentEvent),
    Other,
}

impl From<v1::Output> for Out {
    fn from(output: v1::Output) -> Self {
        match output {
            v1::Output::Line(line) => Out::Line(line),
            v1::Output::Event(event) => Out::Event(event),
            _ => Out::Other,
        }
    }
}

impl From<v2::Output> for Out {
    fn from(output: v2::Output) -> Self {
        match output {
            v2::Output::Line(line) => Out::Line(line),
            v2::Output::Event(event) => Out::Event(event),
            _ => Out::Other,
        }
    }
}

impl Run {
    fn absorb(&mut self, outputs: Vec<Out>) {
        for output in outputs {
            match output {
                Out::Line(line) => self.lines.push(serde_json::from_str(&line).unwrap()),
                Out::Event(event) => self.events.push(event),
                Out::Other => {}
            }
        }
        let wire = match &mut self.machine {
            Inner::V1(machine) => machine.take_wire(),
            Inner::V2(machine) => machine.take_wire(),
        };
        self.wire.extend(wire);
    }

    fn command(&mut self, command: ModelCommand) {
        let outputs = match &mut self.machine {
            Inner::V1(machine) => machine
                .command(command)
                .into_iter()
                .map(Out::from)
                .collect(),
            Inner::V2(machine) => machine
                .command(command)
                .into_iter()
                .map(Out::from)
                .collect(),
        };
        self.absorb(outputs);
    }

    fn receive(&mut self, line: &Value) {
        let line = line.to_string();
        let outputs = match &mut self.machine {
            Inner::V1(machine) => machine.receive(&line).into_iter().map(Out::from).collect(),
            Inner::V2(machine) => machine.receive(&line).into_iter().map(Out::from).collect(),
        };
        self.absorb(outputs);
    }

    fn respond(&mut self, id: u64, result: Value) {
        self.receive(&json!({ "jsonrpc": "2.0", "id": id, "result": result }));
    }

    fn fail(&mut self, id: u64, code: i64, message: &str) {
        self.receive(&json!({
            "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message }
        }));
    }

    fn servers(&mut self, servers: Vec<McpServer>) {
        self.command(ModelCommand::SetMcpServers(servers));
    }

    fn new_session(&mut self) {
        self.command(ModelCommand::NewSession {
            local: lott_core::model::LocalId(1),
            cwd: CWD.into(),
            additional_directories: Vec::new(),
        });
    }

    fn requests(&self, method: &str) -> Vec<&Value> {
        self.lines
            .iter()
            .filter(|line| line["method"] == method)
            .collect()
    }

    fn last(&self, method: &str) -> &Value {
        self.requests(method)
            .last()
            .unwrap_or_else(|| panic!("no {method} request in {:?}", self.lines))
    }

    fn id_of(&self, method: &str) -> u64 {
        self.last(method)["id"].as_u64().unwrap()
    }

    fn notes(&self) -> Vec<String> {
        self.events
            .iter()
            .filter_map(|event| match event {
                AgentEvent::Session(SessionEvent::Update {
                    update: SessionUpdate::Note(note),
                    ..
                }) if note.kind == NoteKind::Warning => Some(note.text.clone()),
                _ => None,
            })
            .collect()
    }
}

fn stdio(name: &str, command: &str) -> McpServer {
    McpServer {
        name: name.into(),
        unset_variable: None,
        transport: McpTransport::Stdio {
            command: command.into(),
            args: Vec::new(),
            env: Vec::new(),
        },
    }
}

fn http(name: &str, headers: &[(&str, &str)]) -> McpServer {
    McpServer {
        name: name.into(),
        unset_variable: None,
        transport: McpTransport::Http {
            url: format!("https://{name}.example/mcp"),
            headers: headers
                .iter()
                .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
                .collect(),
        },
    }
}

fn sse(name: &str) -> McpServer {
    McpServer {
        name: name.into(),
        unset_variable: None,
        transport: McpTransport::Sse {
            url: format!("https://{name}.example/sse"),
            headers: Vec::new(),
        },
    }
}

fn servers_of(request: &Value) -> &Value {
    &request["params"]["mcpServers"]
}

/// The capabilities of a version 2 agent with sessions and these MCP parts.
fn v2_with(mcp: Value) -> Value {
    json!({ "session": { "mcp": mcp } })
}

// Scenario: mcp-servers > Servers in a setup request > No server configured
#[test]
fn no_server_configured() {
    for version in [Version::V1, Version::V2] {
        let mut run = agent(version, json!({ "session": {} }));
        run.new_session();

        assert_eq!(
            servers_of(run.last("session/new")),
            &json!([]),
            "{version:?}"
        );
    }
}

// Scenario: mcp-servers > Wire form of a server > Stdio server in a new session
#[test]
fn stdio_server_in_a_new_session() {
    let mut run = agent(Version::V1, json!({}));
    run.servers(vec![McpServer {
        name: "fs".into(),
        unset_variable: None,
        transport: McpTransport::Stdio {
            command: "/usr/bin/mcp-fs".into(),
            args: vec!["--ro".into()],
            env: vec![("LOG".into(), "1".into())],
        },
    }]);
    run.new_session();

    assert_eq!(
        servers_of(run.last("session/new")),
        &json!([{"name":"fs","command":"/usr/bin/mcp-fs","args":["--ro"],"env":[{"name":"LOG","value":"1"}]}])
    );
}

// Scenario: mcp-servers > Wire form of a server > Stdio server in version 2
#[test]
fn stdio_server_in_version_2() {
    let mut run = agent(
        Version::V2,
        json!({ "session": { "mcp": { "stdio": {} } } }),
    );
    run.servers(vec![stdio("fs", "/usr/bin/mcp-fs")]);
    run.new_session();

    assert_eq!(
        servers_of(run.last("session/new")),
        &json!([{"type":"stdio","name":"fs","command":"/usr/bin/mcp-fs","args":[],"env":[]}])
    );
}

// Scenario: mcp-servers > Wire form of a server > Http server in a stored session
#[test]
fn http_server_in_a_stored_session() {
    for version in [Version::V1, Version::V2] {
        let capabilities = match version {
            Version::V1 => json!({
                "mcpCapabilities": { "http": true },
                "sessionCapabilities": { "resume": {} }
            }),
            Version::V2 => json!({ "session": { "mcp": { "http": {} } } }),
        };
        let mut run = agent(version, capabilities);
        run.servers(vec![http("docs", &[("X-Key", "k1")])]);
        run.command(ModelCommand::OpenSession {
            id: "s1".into(),
            cwd: CWD.into(),
            additional_directories: Vec::new(),
        });

        let request = run.last("session/resume");
        assert_eq!(request["params"]["sessionId"], "s1");
        assert_eq!(
            servers_of(request),
            &json!([{
                "type": "http", "name": "docs", "url": "https://docs.example/mcp",
                "headers": [{ "name": "X-Key", "value": "k1" }]
            }]),
            "{version:?}"
        );
    }
}

fn names(request: &Value) -> Vec<String> {
    servers_of(request)
        .as_array()
        .unwrap()
        .iter()
        .map(|server| server["name"].as_str().unwrap().to_owned())
        .collect()
}

// Scenario: mcp-servers > Transports that the agent accepts > Gate table
#[test]
fn gate_table() {
    // (version, capabilities, server, expected reason of the skip)
    let cases: Vec<(Version, Value, McpServer, Option<&str>)> = vec![
        (Version::V1, json!({}), stdio("a", "relative"), None),
        (
            Version::V1,
            json!({}),
            http("a", &[]),
            Some("the agent does not accept http"),
        ),
        (
            Version::V1,
            json!({ "mcpCapabilities": { "http": true } }),
            http("a", &[]),
            None,
        ),
        (
            Version::V1,
            json!({ "mcpCapabilities": { "http": "yes" } }),
            http("a", &[]),
            Some("the agent does not accept http"),
        ),
        (
            Version::V1,
            json!({}),
            sse("a"),
            Some("the agent does not accept sse"),
        ),
        (
            Version::V1,
            json!({ "mcpCapabilities": { "sse": true } }),
            sse("a"),
            None,
        ),
        (
            Version::V2,
            json!({ "session": {} }),
            stdio("a", "/bin/a"),
            Some("the agent does not accept stdio"),
        ),
        (
            Version::V2,
            v2_with(json!({ "stdio": {} })),
            stdio("a", "mcp-fs"),
            Some("the command is not an absolute path"),
        ),
        (
            Version::V2,
            v2_with(json!({ "stdio": {} })),
            stdio("a", "/bin/a"),
            None,
        ),
        (
            Version::V2,
            v2_with(json!({})),
            http("a", &[]),
            Some("the agent does not accept http"),
        ),
        (
            Version::V2,
            v2_with(json!({ "http": {} })),
            http("a", &[]),
            None,
        ),
        (
            Version::V2,
            v2_with(json!({ "stdio": {}, "http": {}, "sse": {} })),
            sse("a"),
            Some("sse does not exist in ACP 2"),
        ),
    ];
    for (version, capabilities, server, reason) in cases {
        let mut run = agent(version, capabilities.clone());
        run.servers(vec![server.clone()]);
        run.new_session();

        let sent = names(run.last("session/new")) == ["a"];
        assert_eq!(
            sent,
            reason.is_none(),
            "{version:?} {capabilities} {server:?}"
        );
        // The status view reads the same gate.
        let abilities = match &run.events[..] {
            [.., AgentEvent::Abilities { abilities, .. }, _] => abilities.clone(),
            events => panic!("no abilities in {events:?}"),
        };
        let protocol = if version == Version::V1 { 1 } else { 2 };
        assert_eq!(server.gate(protocol, &abilities).err().as_deref(), reason);
    }
}

// Scenario: mcp-servers > Transports that the agent accepts > Version 1 agent without http
#[test]
fn version_1_agent_without_http() {
    let mut run = agent(Version::V1, json!({ "mcpCapabilities": { "sse": true } }));
    run.servers(vec![http("docs", &[]), sse("old")]);
    run.new_session();

    assert_eq!(names(run.last("session/new")), ["old"]);
}

// Scenario: mcp-servers > Transports that the agent accepts > Version 1 agent with no capability
#[test]
fn version_1_agent_with_no_capability() {
    let mut run = agent(Version::V1, json!({}));
    run.servers(vec![stdio("fs", "/usr/bin/mcp-fs"), http("docs", &[])]);
    run.new_session();

    assert_eq!(names(run.last("session/new")), ["fs"]);
}

// Scenario: mcp-servers > Transports that the agent accepts > Version 2 agent
#[test]
fn version_2_agent() {
    let mut run = agent(Version::V2, v2_with(json!({ "http": {} })));
    run.servers(vec![
        stdio("fs", "/usr/bin/mcp-fs"),
        http("docs", &[]),
        sse("old"),
    ]);
    run.new_session();

    assert_eq!(names(run.last("session/new")), ["docs"]);
}

// Scenario: acp-v2 > Capabilities of version 2 > Agent with MCP
#[test]
fn agent_with_mcp() {
    let mut run = agent(Version::V2, v2_with(json!({ "stdio": {} })));
    run.servers(vec![stdio("fs", "/usr/bin/mcp-fs"), http("docs", &[])]);
    run.new_session();

    assert_eq!(names(run.last("session/new")), ["fs"]);
}

// Scenario: mcp-servers > Servers that the agent rejects > Agent rejects the servers
#[test]
fn agent_rejects_the_servers() {
    for version in [Version::V1, Version::V2] {
        let capabilities = match version {
            Version::V1 => json!({ "mcpCapabilities": { "http": true } }),
            Version::V2 => json!({ "session": { "mcp": { "stdio": {}, "http": {} } } }),
        };
        let mut run = agent(version, capabilities);
        run.servers(vec![stdio("fs", "/usr/bin/mcp-fs"), http("docs", &[])]);
        run.new_session();
        assert_eq!(names(run.last("session/new")), ["fs", "docs"]);

        run.fail(run.id_of("session/new"), -32602, "bad server");
        let second = run.last("session/new");
        assert_eq!(run.requests("session/new").len(), 2, "{version:?}");
        assert_eq!(servers_of(second), &json!([]));
        assert_eq!(second["params"]["cwd"], CWD);
        run.respond(run.id_of("session/new"), json!({ "sessionId": "s1" }));

        assert_eq!(
            run.notes(),
            ["The agent rejected the MCP servers: fs, docs. Error -32602: bad server"],
            "{version:?}"
        );
        assert!(
            run.events
                .iter()
                .any(|event| matches!(event, AgentEvent::Session(SessionEvent::Started { .. })))
        );
    }
}

// Scenario: mcp-servers > Servers that the agent rejects > Other error
#[test]
fn other_error() {
    for version in [Version::V1, Version::V2] {
        let capabilities = match version {
            Version::V1 => json!({}),
            Version::V2 => v2_with(json!({ "stdio": {} })),
        };
        let mut run = agent(version, capabilities);
        run.servers(vec![stdio("fs", "/usr/bin/mcp-fs")]);
        run.new_session();
        assert_eq!(names(run.last("session/new")), ["fs"], "{version:?}");
        run.fail(run.id_of("session/new"), -32603, "boom");

        assert_eq!(run.requests("session/new").len(), 1, "{version:?}");
    }
}

#[test]
fn a_request_with_no_server_is_not_sent_again() {
    for version in [Version::V1, Version::V2] {
        let mut run = agent(version, json!({ "session": {} }));
        run.new_session();
        run.fail(run.id_of("session/new"), -32602, "bad");

        assert_eq!(run.requests("session/new").len(), 1, "{version:?}");
        assert!(run.notes().is_empty());
    }
}

// Scenario: mcp-servers > Second request that fails > Second request fails
#[test]
fn second_request_fails() {
    for version in [Version::V1, Version::V2] {
        let capabilities = match version {
            Version::V1 => json!({ "sessionCapabilities": { "resume": {} } }),
            Version::V2 => json!({ "session": { "mcp": { "stdio": {} } } }),
        };
        let mut run = agent(version, capabilities);
        run.servers(vec![stdio("fs", "/usr/bin/mcp-fs")]);
        run.command(ModelCommand::OpenSession {
            id: "s9".into(),
            cwd: CWD.into(),
            additional_directories: Vec::new(),
        });
        run.fail(run.id_of("session/resume"), -32602, "bad server");
        assert_eq!(servers_of(run.last("session/resume")), &json!([]));
        run.fail(run.id_of("session/resume"), -32603, "boom");

        let failure = run.events.iter().find_map(|event| match event {
            AgentEvent::Session(SessionEvent::OpenFailed { id, text, .. }) => Some((id, text)),
            _ => None,
        });
        let (id, text) = failure.expect("the open failed");
        assert_eq!(id.0, "s9");
        assert_eq!(text, "Error -32603: boom", "{version:?}");
        assert!(run.notes().is_empty());
    }
}

// Scenario: diagnostics > Secrets of servers and providers > Servers in the log
#[test]
fn the_log_has_no_header_value_and_no_environment_value() {
    for version in [Version::V1, Version::V2] {
        let capabilities = match version {
            Version::V1 => json!({ "mcpCapabilities": { "http": true } }),
            Version::V2 => json!({ "session": { "mcp": { "stdio": {}, "http": {} } } }),
        };
        let mut run = agent(version, capabilities);
        run.servers(vec![
            http("docs", &[("X-Key", "s3cret")]),
            McpServer {
                name: "fs".into(),
                unset_variable: None,
                transport: McpTransport::Stdio {
                    command: "/usr/bin/mcp-fs".into(),
                    args: Vec::new(),
                    env: vec![("TOKEN".into(), "s3cret".into())],
                },
            },
        ]);
        run.new_session();

        // The agent still gets the values.
        assert!(run.last("session/new").to_string().contains("s3cret"));
        let sent: Vec<&String> = run
            .wire
            .iter()
            .filter_map(|item| match item {
                WireItem::Message { text, method, .. }
                    if method.as_deref() == Some("session/new") =>
                {
                    Some(text)
                }
                _ => None,
            })
            .collect();
        assert_eq!(sent.len(), 1, "{version:?}");
        assert!(!sent[0].contains("s3cret"), "{}", sent[0]);
        let logged: Value = serde_json::from_str(sent[0]).unwrap();
        let servers = servers_of(&logged).as_array().unwrap();
        assert_eq!(servers.len(), 2);
        assert_eq!(
            servers[0]["headers"],
            json!([{ "name": "X-Key", "value": "***" }])
        );
        assert_eq!(
            servers[1]["env"],
            json!([{ "name": "TOKEN", "value": "***" }])
        );
    }
}

// Scenario: providers > Header values from the environment > Variable of a server
#[test]
fn a_server_with_an_unset_variable_is_not_sent() {
    for version in [Version::V1, Version::V2] {
        let capabilities = match version {
            Version::V1 => json!({ "mcpCapabilities": { "http": true } }),
            Version::V2 => json!({ "session": { "mcp": { "stdio": {}, "http": {} } } }),
        };
        let mut run = agent(version, capabilities);
        let mut docs = http("docs", &[]);
        docs.unset_variable = Some("DOCS_KEY".into());
        run.servers(vec![docs, stdio("fs", "/usr/bin/mcp-fs")]);
        run.new_session();

        assert_eq!(names(run.last("session/new")), ["fs"], "{version:?}");
    }
}
