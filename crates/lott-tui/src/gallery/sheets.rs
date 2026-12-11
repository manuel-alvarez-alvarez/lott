//! The scenes of the group `sheets`: each overlay as a sheet, with the main
//! states of its rows.

use std::path::PathBuf;
use std::time::Duration;

use lott_core::action::action;
use lott_core::catalog::{RegistryAvailability, RegistryEntry, RegistryStatus, SelectedAgent};
use lott_core::diagnostics::{
    ClockTime, Direction, EntryKind, IgnoreReason, LogEntry, ResponseOutcome,
};
use lott_core::model::{
    AnchorEntity, AnchorPosition, ChildState, ConfigOption, ConfigValue, ContentBlock,
    CursorAnchor, CursorUpdate, Diff, EntryStatus, Field, MessageKind, PendingRequest, Plan,
    PlanEntry, Priority, ReportedState, RequestKind, SelectValue, SessionEvent, SessionUpdate,
    StateReport, SubagentUpdate, ToolCallId, ToolCallUpdate, ToolContent, ToolKind, ToolStatus,
};
use lott_core::settings::AgentSettings;
use lott_core::{
    Abilities, AgentCommand, AgentEvent, AuthKind, AuthMethod, Event, HandshakeInfo, Key, KeyCode,
    McpServer, McpTransport, ProviderInfo, SessionEntry, SessionIndex, State, StatusContext,
    StoredSession,
};

use super::Scene;
use super::fixture::{AGENT, DIRECTORY, SESSION, Setup};

pub(super) fn scenes() -> Vec<Scene> {
    vec![
        Scene::new("sheets-transcript-viewer", "cargo test", transcript_viewer),
        Scene::new("sheets-viewer-search", "parse", viewer_search),
        Scene::new("sheets-viewer-fork", "fork before", viewer_fork),
        Scene::new("sheets-viewer-no-match", "No match", viewer_no_match),
        Scene::new("sheets-session-list", "Sessions", session_list),
        Scene::new("sheets-session-list-filter", "parser", session_list_filter),
        Scene::new(
            "sheets-session-list-archived",
            "Archived",
            session_list_archived,
        ),
        Scene::new("sheets-session-list-local", "Sessions", session_list_local),
        Scene::new(
            "sheets-session-list-failed",
            "Sessions",
            session_list_failed,
        ),
        Scene::new("sheets-history-search", "cargo", history_search),
        Scene::new("sheets-palette", "Commands", palette),
        Scene::new("sheets-palette-filter", "ses", palette_filter),
        Scene::new("sheets-help", "Keys", help),
        Scene::new("sheets-agent-picker", "installed 0.12.0", agent_picker),
        Scene::new(
            "sheets-agent-picker-loading",
            "Agents",
            agent_picker_loading,
        ),
        Scene::new("sheets-config-list", "Options", config_list),
        Scene::new("sheets-value-picker", "Model", value_picker),
        Scene::new("sheets-theme-picker", "Theme", theme_picker),
        Scene::new("sheets-queue", "Queue", queue),
        Scene::new("sheets-plan-view", "Plan", plan_view),
        Scene::new("sheets-plan-view-markdown", "PLAN.md", plan_view_markdown),
        Scene::new("sheets-login", "Login", login),
        Scene::new("sheets-review", "src/parser.rs", review),
        Scene::new("sheets-review-comment", "Comment", review_comment),
        Scene::new("sheets-review-empty", "Review", review_empty),
        Scene::new("sheets-subagent-list", "Subagents", subagent_list),
        Scene::new("sheets-protocol-log", "session/prompt", protocol_log),
        Scene::new(
            "sheets-protocol-log-detail",
            "session/prompt",
            protocol_log_detail,
        ),
        Scene::new("sheets-error-output", "Agent error output", error_output),
        Scene::new("sheets-status", "Status", status),
        Scene::new("sheets-providers", "disabled", providers),
    ]
}

/// Give an update of `session` to `state`.
fn update_of(setup: &Setup, state: &mut State, session: &str, update: SessionUpdate) {
    setup.send(
        state,
        Event::Agent(AgentEvent::Session(SessionEvent::Update {
            session: session.into(),
            time: None,
            update,
        })),
    );
}

/// Give an update of the session of the scenes to `state`.
fn update(setup: &Setup, state: &mut State, update: SessionUpdate) {
    update_of(setup, state, SESSION, update);
}

fn message(setup: &Setup, state: &mut State, kind: MessageKind, id: &str, text: &str) {
    update(
        setup,
        state,
        SessionUpdate::MessageChunk {
            kind,
            id: Some(id.into()),
            block: ContentBlock::Text(text.into()),
        },
    );
}

fn press(setup: &Setup, state: &mut State, name: &str) {
    setup.send(state, Event::Key(Key::parse(name).expect("a key name")));
}

fn typed(setup: &Setup, state: &mut State, text: &str) {
    for c in text.chars() {
        let code = if c == ' ' {
            KeyCode::Space
        } else {
            KeyCode::Char(c)
        };
        setup.send(state, Event::Key(Key::plain(code)));
    }
}

/// A session with the story: the user asks for the fix, the agent answers and
/// runs the tests.
fn story(setup: &Setup) -> State {
    let mut state = setup.session();
    message(
        setup,
        &mut state,
        MessageKind::User,
        "u1",
        "fix the failing parser test",
    );
    message(
        setup,
        &mut state,
        MessageKind::Agent,
        "a1",
        "The test fails in `parse_expr`. I run it to see the error.",
    );
    update(
        setup,
        &mut state,
        SessionUpdate::ToolCall(Box::new(ToolCallUpdate {
            id: ToolCallId::from("t1"),
            title: Field::Value("cargo test".into()),
            kind: Field::Value(ToolKind::Execute),
            status: Field::Value(ToolStatus::Completed),
            content: Field::Value(vec![ToolContent::Content(ContentBlock::Text(
                "running 12 tests\ntest parse_expr ... FAILED\ntest result: FAILED. 11 passed; 1 failed"
                    .into(),
            ))]),
            ..ToolCallUpdate::default()
        })),
    );
    message(
        setup,
        &mut state,
        MessageKind::Agent,
        "a2",
        "The parser drops the last token. I fix `parse_expr` next.",
    );
    state
}

/// The story in the transcript viewer, with the cursor on the tool row.
fn viewer(setup: &Setup) -> State {
    let mut state = story(setup);
    press(setup, &mut state, "f3");
    press(setup, &mut state, "k");
    state
}

fn transcript_viewer(setup: &Setup) -> State {
    viewer(setup)
}

fn viewer_search(setup: &Setup) -> State {
    let mut state = story(setup);
    press(setup, &mut state, "f3");
    press(setup, &mut state, "/");
    typed(setup, &mut state, "parse");
    press(setup, &mut state, "enter");
    state
}

fn viewer_fork(setup: &Setup) -> State {
    let mut state = story(setup);
    for (id, entity, position) in [
        (
            "c1",
            AnchorEntity::AgentMessage("a1".into()),
            AnchorPosition::After,
        ),
        (
            "c2",
            AnchorEntity::ToolCall(ToolCallId::from("t1")),
            AnchorPosition::Before,
        ),
    ] {
        update(
            setup,
            &mut state,
            SessionUpdate::Cursor(CursorUpdate {
                id: id.into(),
                anchor: Some(CursorAnchor { entity, position }),
                forkable: Field::Value(true),
            }),
        );
    }
    press(setup, &mut state, "f3");
    state
}

fn viewer_no_match(setup: &Setup) -> State {
    let mut state = story(setup);
    press(setup, &mut state, "f3");
    press(setup, &mut state, "/");
    typed(setup, &mut state, "zzzz");
    press(setup, &mut state, "enter");
    state
}

/// A stored session of the list, `minutes` old.
fn stored(setup: &Setup, id: &str, title: &str, directory: &str, minutes: u64) -> StoredSession {
    StoredSession {
        id: id.into(),
        cwd: PathBuf::from(directory),
        title: Some(title.to_owned()),
        updated_at: Some(setup.wall() - Duration::from_secs(minutes * 60)),
    }
}

/// Tell `state` what the agent can do with sessions.
fn abilities(setup: &Setup, state: &mut State, abilities: Abilities) {
    setup.send(
        state,
        Event::Agent(AgentEvent::Abilities {
            abilities,
            auth_methods: Vec::new(),
        }),
    );
}

/// A connected agent that lists sessions, with the story in the first session.
fn listing(setup: &Setup, archive: bool) -> State {
    let mut state = setup.state();
    abilities(
        setup,
        &mut state,
        Abilities {
            list_sessions: true,
            archive,
            ..Abilities::default()
        },
    );
    setup.connect(&mut state);
    setup.open(&mut state);
    message(
        setup,
        &mut state,
        MessageKind::User,
        "u1",
        "fix the failing parser test",
    );
    update(
        setup,
        &mut state,
        SessionUpdate::State(StateReport {
            state: ReportedState::Running,
            stop_reason: None,
            background: None,
        }),
    );
    state
}

fn open_list(setup: &Setup, state: &mut State) {
    press(setup, state, "f2");
    state.take_commands();
}

fn session_list(setup: &Setup) -> State {
    let mut state = listing(setup, false);
    // A second live session waits for an answer. The first stays in view.
    setup.send(
        &mut state,
        Event::Run(action("session.new").expect("an action")),
    );
    setup.send(
        &mut state,
        Event::Agent(AgentEvent::Session(SessionEvent::Opened {
            id: "s7".into(),
            cwd: PathBuf::from("/home/dev/work/lexer"),
            additional_directories: Vec::new(),
        })),
    );
    setup.send(
        &mut state,
        Event::Agent(AgentEvent::Session(SessionEvent::Update {
            session: "s7".into(),
            time: Some(setup.wall() - Duration::from_secs(120)),
            update: SessionUpdate::RequestWaiting(PendingRequest {
                id: "r1".into(),
                kind: RequestKind::Permission {
                    details: None,
                    tool_call: None,
                    options: Vec::new(),
                },
            }),
        })),
    );
    setup.send(
        &mut state,
        Event::Run(action("session.previous").expect("an action")),
    );
    open_list(setup, &mut state);
    setup.send(
        &mut state,
        Event::Agent(AgentEvent::SessionList {
            sessions: vec![
                stored(setup, "s2", "Lexer error messages", DIRECTORY, 95),
                stored(setup, "s3", "Parser benchmarks", DIRECTORY, 26 * 60),
                stored(setup, "s4", "Release notes", DIRECTORY, 4 * 24 * 60),
            ],
            next_cursor: None,
        }),
    );
    state
}

fn session_list_filter(setup: &Setup) -> State {
    let mut state = session_list(setup);
    // The filter reads the directory too, so show all directories.
    press(setup, &mut state, "tab");
    state.take_commands();
    setup.send(
        &mut state,
        Event::Agent(AgentEvent::SessionList {
            sessions: vec![
                stored(
                    setup,
                    "s2",
                    "Lexer error messages",
                    "/home/dev/work/lexer",
                    95,
                ),
                stored(setup, "s3", "Parser benchmarks", DIRECTORY, 26 * 60),
                stored(
                    setup,
                    "s4",
                    "Release notes",
                    "/home/dev/work/site",
                    4 * 24 * 60,
                ),
            ],
            next_cursor: None,
        }),
    );
    typed(setup, &mut state, "parser");
    state
}

fn session_list_archived(setup: &Setup) -> State {
    let mut state = listing(setup, true);
    open_list(setup, &mut state);
    press(setup, &mut state, "tab");
    press(setup, &mut state, "tab");
    state.take_commands();
    setup.send(
        &mut state,
        Event::Agent(AgentEvent::SessionList {
            sessions: vec![
                stored(setup, "s5", "Old parser spike", DIRECTORY, 9 * 24 * 60),
                stored(
                    setup,
                    "s6",
                    "Tokenizer rewrite",
                    "/home/dev/work/lexer",
                    12 * 24 * 60,
                ),
            ],
            next_cursor: None,
        }),
    );
    state
}

fn session_list_local(setup: &Setup) -> State {
    let mut state = setup.state();
    state.set_selected_agent(SelectedAgent::Named {
        name: "fake-agent".into(),
    });
    let agent = state.agent_identity().expect("an agent identity");
    let entry = |id: &str, title: &str, prompt: &str, messages: usize, minutes: u64| SessionEntry {
        agent: agent.clone(),
        id: id.into(),
        cwd: PathBuf::from(DIRECTORY),
        title: Some(title.to_owned()),
        updated_at: setup.wall() - Duration::from_secs(minutes * 60),
        first_prompt: Some(prompt.to_owned()),
        messages: Some(messages),
    };
    state.load_session_index(SessionIndex::new(vec![
        entry(
            "s2",
            "Lexer error messages",
            "improve the lexer errors",
            14,
            95,
        ),
        entry(
            "s3",
            "Parser benchmarks",
            "add a benchmark for parse_expr",
            6,
            26 * 60,
        ),
    ]));
    setup.connect(&mut state);
    setup.open(&mut state);
    open_list(setup, &mut state);
    state
}

fn session_list_failed(setup: &Setup) -> State {
    let mut state = listing(setup, false);
    open_list(setup, &mut state);
    setup.send(
        &mut state,
        Event::Agent(AgentEvent::SessionListFailed(
            "Error -32603: the session store is locked".into(),
        )),
    );
    state
}

fn run(setup: &Setup, state: &mut State, id: &str) {
    setup.send(state, Event::Run(action(id).expect("an action")));
}

fn history_search(setup: &Setup) -> State {
    let mut state = setup.session();
    for prompt in [
        "fix the failing parser test",
        "cargo test -p parser",
        "run cargo clippy and fix the warnings",
        "explain the lexer state machine",
    ] {
        state.add_history(prompt);
    }
    press(setup, &mut state, "ctrl+r");
    typed(setup, &mut state, "cargo");
    state
}

pub(super) fn palette(setup: &Setup) -> State {
    let mut state = setup.session();
    run(setup, &mut state, "app.palette");
    state
}

fn palette_filter(setup: &Setup) -> State {
    let mut state = palette(setup);
    typed(setup, &mut state, "ses");
    state
}

fn help(setup: &Setup) -> State {
    let mut state = setup.session();
    run(setup, &mut state, "app.help");
    state
}

fn agent_picker(setup: &Setup) -> State {
    let mut state = setup.state_with(|settings| {
        settings.agents.insert(
            "fake-agent".into(),
            AgentSettings {
                command: Some("fake-agent".into()),
                ..AgentSettings::default()
            },
        );
    });
    state.open_agent_picker();
    state.set_registry_entries(vec![
        RegistryEntry {
            id: "amp-acp".into(),
            name: "Amp".into(),
            version: "0.13.0".into(),
            description: Some("ACP wrapper for Amp, the frontier coding agent".into()),
            availability: RegistryAvailability::Binary {
                installed_version: None,
            },
            ..RegistryEntry::default()
        },
        RegistryEntry {
            id: "installed".into(),
            name: "Installed Agent".into(),
            version: "0.13.0".into(),
            description: Some("An agent with a download on disk".into()),
            availability: RegistryAvailability::Binary {
                installed_version: Some("0.12.0".into()),
            },
            ..RegistryEntry::default()
        },
        RegistryEntry {
            id: "plain".into(),
            name: "Plain Agent".into(),
            version: "1.0.0".into(),
            description: Some("An agent that needs no install".into()),
            availability: RegistryAvailability::Package,
            ..RegistryEntry::default()
        },
        RegistryEntry {
            id: "windows-only".into(),
            name: "Windows Only".into(),
            version: "2.1.0".into(),
            description: Some("An agent for another system".into()),
            availability: RegistryAvailability::Unavailable(vec![
                "no binary for this system".into(),
            ]),
            ..RegistryEntry::default()
        },
    ]);
    state.set_registry_status(RegistryStatus::Idle);
    state
}

fn agent_picker_loading(setup: &Setup) -> State {
    let mut state = setup.state();
    state.open_agent_picker();
    state.set_registry_status(RegistryStatus::Loading);
    state
}

fn select(id: &str, name: &str) -> SelectValue {
    SelectValue {
        id: id.into(),
        name: name.into(),
        description: None,
        group: None,
    }
}

fn option(
    id: &str,
    name: &str,
    category: &str,
    current: &str,
    values: &[(&str, &str)],
) -> ConfigOption {
    ConfigOption {
        id: id.into(),
        name: name.into(),
        description: None,
        category: Some(category.to_owned()),
        value: ConfigValue::Select {
            current: current.into(),
            values: values.iter().map(|(id, name)| select(id, name)).collect(),
        },
    }
}

/// A session with the options of the agent.
fn configured(setup: &Setup) -> State {
    let mut state = setup.session();
    update(
        setup,
        &mut state,
        SessionUpdate::ConfigOptions(vec![
            option(
                "model",
                "Model",
                "model",
                "sonnet",
                &[("opus", "Opus"), ("sonnet", "Sonnet"), ("haiku", "Haiku")],
            ),
            option(
                "effort",
                "Thought level",
                "thought_level",
                "medium",
                &[("low", "low"), ("medium", "medium"), ("high", "high")],
            ),
            option(
                "mode",
                "Mode",
                "mode",
                "default",
                &[("default", "Default"), ("plan", "Plan")],
            ),
            ConfigOption {
                id: "web".into(),
                name: "Web search".into(),
                description: None,
                category: None,
                value: ConfigValue::Boolean(true),
            },
        ]),
    );
    state
}

fn config_list(setup: &Setup) -> State {
    let mut state = configured(setup);
    run(setup, &mut state, "session.config");
    state
}

fn value_picker(setup: &Setup) -> State {
    let mut state = configured(setup);
    run(setup, &mut state, "session.model");
    state
}

fn theme_picker(setup: &Setup) -> State {
    let mut state = setup.session();
    run(setup, &mut state, "theme.pick");
    state
}

fn queue(setup: &Setup) -> State {
    let mut state = story(setup);
    update(
        setup,
        &mut state,
        SessionUpdate::State(StateReport {
            state: ReportedState::Running,
            stop_reason: None,
            background: None,
        }),
    );
    for prompt in [
        "also run the lexer tests",
        "then update the changelog",
        "and open a pull request",
    ] {
        typed(setup, &mut state, prompt);
        press(setup, &mut state, "enter");
    }
    run(setup, &mut state, "queue.open");
    state
}

fn plan_entry(content: &str, status: EntryStatus) -> PlanEntry {
    PlanEntry {
        content: content.to_owned(),
        priority: Priority::Medium,
        status,
    }
}

fn plan_view(setup: &Setup) -> State {
    let mut state = story(setup);
    update(
        setup,
        &mut state,
        SessionUpdate::Plan {
            id: "default".into(),
            plan: Plan::Items(vec![
                plan_entry("Read the failing test", EntryStatus::Completed),
                plan_entry(
                    "Find why `parse_expr` drops a token",
                    EntryStatus::Completed,
                ),
                plan_entry("Fix the loop bound", EntryStatus::InProgress),
                plan_entry("Run the parser tests again", EntryStatus::Pending),
                plan_entry("Add a test for the last token", EntryStatus::Pending),
            ]),
        },
    );
    run(setup, &mut state, "plan.view");
    state
}

fn plan_view_markdown(setup: &Setup) -> State {
    let mut state = story(setup);
    update(
        setup,
        &mut state,
        SessionUpdate::Plan {
            id: "default".into(),
            plan: Plan::Markdown {
                content: "# Fix the parser test\n\n1. Find the **cause** in `parse_expr`\n2. Fix the loop bound\n3. Run `cargo test`\n\n- [ ] Add a test for the last token\n".into(),
                path: Some(PathBuf::from(format!("{DIRECTORY}/PLAN.md"))),
            },
        },
    );
    run(setup, &mut state, "plan.view");
    state
}

fn login(setup: &Setup) -> State {
    let mut state = setup.state();
    state.set_agent_command(AgentCommand {
        program: "fake-agent".into(),
        ..AgentCommand::default()
    });
    setup.send(
        &mut state,
        Event::Agent(AgentEvent::Abilities {
            abilities: Abilities::default(),
            auth_methods: vec![
                AuthMethod {
                    id: "api-key".into(),
                    name: "API key".into(),
                    description: Some("Use a key from your account page".into()),
                    kind: AuthKind::Agent,
                },
                AuthMethod {
                    id: "browser".into(),
                    name: "Login with the browser".into(),
                    description: None,
                    kind: AuthKind::Terminal {
                        args: vec!["login".into()],
                        env: Vec::new(),
                    },
                },
            ],
        }),
    );
    setup.connect(&mut state);
    run(setup, &mut state, "agent.login");
    state
}

/// A tool call that completed with the diff of `path`.
fn diff(setup: &Setup, state: &mut State, id: &str, path: &str, old: Option<&str>, new: &str) {
    update(
        setup,
        state,
        SessionUpdate::ToolCall(Box::new(ToolCallUpdate {
            id: ToolCallId::from(id),
            status: Field::Value(ToolStatus::Completed),
            content: Field::Value(vec![ToolContent::Diff(Diff {
                path: PathBuf::from(path),
                old_text: old.map(str::to_owned),
                new_text: new.to_owned(),
            })]),
            ..ToolCallUpdate::default()
        })),
    );
}

const PARSER_OLD: &str = "fn parse_expr(tokens: &[Token]) -> Expr {\n    let mut i = 0;\n    while i < tokens.len() - 1 {\n        i += 1;\n    }\n    build(tokens, i)\n}";
const PARSER_NEW: &str = "fn parse_expr(tokens: &[Token]) -> Expr {\n    let mut i = 0;\n    while i < tokens.len() {\n        i += 1;\n    }\n    build(tokens, i)\n}";

/// A session with the changes of the story, and the review open.
fn reviewing(setup: &Setup) -> State {
    let mut state = story(setup);
    diff(
        setup,
        &mut state,
        "d1",
        &format!("{DIRECTORY}/src/parser.rs"),
        Some(PARSER_OLD),
        PARSER_NEW,
    );
    diff(
        setup,
        &mut state,
        "d2",
        &format!("{DIRECTORY}/tests/last_token.rs"),
        None,
        "#[test]\nfn the_last_token_parses() {\n    assert!(parse(\"1 + 2\").is_ok());\n}",
    );
    press(setup, &mut state, "f4");
    state
}

fn review(setup: &Setup) -> State {
    let mut state = reviewing(setup);
    for key in ["j", "c"] {
        press(setup, &mut state, key);
    }
    typed(setup, &mut state, "Keep the old bound for an empty list");
    press(setup, &mut state, "enter");
    state
}

fn review_comment(setup: &Setup) -> State {
    let mut state = reviewing(setup);
    for key in ["j", "c"] {
        press(setup, &mut state, key);
    }
    typed(setup, &mut state, "Comment: keep the old bound");
    state
}

fn review_empty(setup: &Setup) -> State {
    let mut state = setup.session();
    press(setup, &mut state, "f4");
    // The agent sends a short message. The hint row shows it and names the view.
    setup.send(
        &mut state,
        Event::Agent(AgentEvent::Message("Review: no file change to send".into())),
    );
    state
}

fn child(setup: &Setup, state: &mut State, id: &str, title: &str, reported: ReportedState) {
    update(
        setup,
        state,
        SessionUpdate::Subagent(Box::new(SubagentUpdate {
            session: id.into(),
            title: Field::Value(title.into()),
            state: Field::Value(ChildState {
                state: reported.clone(),
                stop_reason: None,
            }),
            ..SubagentUpdate::default()
        })),
    );
    update_of(
        setup,
        state,
        id,
        SessionUpdate::State(StateReport {
            state: reported,
            stop_reason: None,
            background: None,
        }),
    );
}

fn subagent_list(setup: &Setup) -> State {
    let mut state = story(setup);
    child(
        setup,
        &mut state,
        "c1",
        "Explore the lexer",
        ReportedState::Running,
    );
    child(
        setup,
        &mut state,
        "c2",
        "Search the tests",
        ReportedState::Idle,
    );
    run(setup, &mut state, "subagent.view");
    state
}

#[allow(clippy::too_many_arguments)]
fn wire(
    setup: &Setup,
    state: &mut State,
    clock: (u8, u8, u8),
    direction: Direction,
    kind: EntryKind,
    method: Option<&str>,
    id: Option<&str>,
    text: &str,
    ignored: Option<IgnoreReason>,
) {
    let entry = LogEntry::from_wire(
        setup.wall(),
        ClockTime::new(clock.0, clock.1, clock.2),
        direction,
        kind,
        method.map(str::to_owned),
        None,
        id.map(str::to_owned),
        text.len(),
        text.to_owned(),
        ignored,
    );
    setup.send(state, Event::Agent(AgentEvent::LogEntry(Box::new(entry))));
}

fn logged(setup: &Setup) -> State {
    let mut state = setup.session();
    let lines = [
        (
            (10, 23, 41),
            Direction::Send,
            EntryKind::Request,
            Some("initialize"),
            Some("1"),
            r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":1}}"#,
            None,
        ),
        (
            (10, 23, 41),
            Direction::Receive,
            EntryKind::Response(ResponseOutcome::Ok),
            None,
            Some("1"),
            r#"{"jsonrpc":"2.0","id":1,"result":{"protocolVersion":1}}"#,
            None,
        ),
        (
            (10, 23, 52),
            Direction::Send,
            EntryKind::Request,
            Some("session/prompt"),
            Some("2"),
            r#"{"jsonrpc":"2.0","id":2,"method":"session/prompt","params":{"sessionId":"s1","prompt":[{"type":"text","text":"fix the failing parser test"}]}}"#,
            None,
        ),
        (
            (10, 23, 53),
            Direction::Receive,
            EntryKind::Notification,
            Some("session/update"),
            None,
            r#"{"jsonrpc":"2.0","method":"session/update","params":{"sessionId":"s1"}}"#,
            None,
        ),
        (
            (10, 23, 55),
            Direction::Receive,
            EntryKind::Response(ResponseOutcome::Error(-32603)),
            None,
            Some("9"),
            r#"{"jsonrpc":"2.0","id":9,"error":{"code":-32603,"message":"boom"}}"#,
            Some(IgnoreReason::UnknownResponse),
        ),
        (
            (10, 23, 58),
            Direction::Receive,
            EntryKind::InvalidLine,
            None,
            None,
            "agent started on port 4100",
            Some(IgnoreReason::InvalidLine),
        ),
    ];
    for (clock, direction, kind, method, id, text, ignored) in lines {
        wire(
            setup, &mut state, clock, direction, kind, method, id, text, ignored,
        );
    }
    press(setup, &mut state, "f12");
    state
}

fn protocol_log(setup: &Setup) -> State {
    let mut state = logged(setup);
    // The selection is on the request of the prompt.
    for _ in 0..3 {
        press(setup, &mut state, "up");
    }
    state
}

fn protocol_log_detail(setup: &Setup) -> State {
    let mut state = protocol_log(setup);
    press(setup, &mut state, "enter");
    state
}

fn error_output(setup: &Setup) -> State {
    let mut state = setup.session();
    for line in [
        "warn: the cache at ~/.cache/fake-agent is 2 days old",
        "warn: slow response from the model server (3.2 s)",
        "error: the tool `grep` is not on the PATH",
    ] {
        setup.send(&mut state, Event::Agent(AgentEvent::ErrorLine(line.into())));
    }
    press(setup, &mut state, "f12");
    press(setup, &mut state, "tab");
    state
}

fn status(setup: &Setup) -> State {
    let mut state = setup.state_with(|settings| {
        settings.mcp_servers = vec![
            McpServer {
                name: "files".into(),
                unset_variable: None,
                transport: McpTransport::Stdio {
                    command: "/usr/bin/mcp-files".into(),
                    args: Vec::new(),
                    env: Vec::new(),
                },
            },
            McpServer {
                name: "docs".into(),
                unset_variable: None,
                transport: McpTransport::Http {
                    url: "https://docs.example/mcp".into(),
                    headers: Vec::new(),
                },
            },
        ];
    });
    state.set_status_context(StatusContext {
        config: Some((PathBuf::from("/home/dev/.config/lott/config.toml"), true)),
        command: Some(AgentCommand {
            program: "fake-agent".into(),
            args: vec!["--stdio".into()],
            ..AgentCommand::default()
        }),
        environment: vec!["API_KEY".into()],
        terminal: vec!["synchronized output".into(), "kitty keyboard".into()],
    });
    setup.send(
        &mut state,
        Event::Agent(AgentEvent::Handshake(HandshakeInfo {
            protocol: 1,
            name: Some("fake".into()),
            title: Some(AGENT.into()),
            version: Some("1.2.0".into()),
        })),
    );
    abilities(
        setup,
        &mut state,
        Abilities {
            list_sessions: true,
            load_session: true,
            image_prompt: true,
            mcp_stdio: true,
            mcp_http: true,
            ..Abilities::default()
        },
    );
    setup.connect(&mut state);
    setup.open(&mut state);
    run(setup, &mut state, "app.status");
    state
}

fn providers(setup: &Setup) -> State {
    let mut state = setup.state();
    state.set_selected_agent(SelectedAgent::Named {
        name: "fake-agent".into(),
    });
    abilities(
        setup,
        &mut state,
        Abilities {
            providers: true,
            ..Abilities::default()
        },
    );
    setup.connect(&mut state);
    setup.open(&mut state);
    run(setup, &mut state, "providers.view");
    setup.send(
        &mut state,
        Event::Agent(AgentEvent::ProviderList(vec![
            provider("main", false, Some(("anthropic", "https://llm.example/v1"))),
            provider("backup", false, None),
            provider("gateway", true, Some(("openai", "https://gateway.example"))),
        ])),
    );
    state
}

fn provider(id: &str, required: bool, current: Option<(&str, &str)>) -> ProviderInfo {
    ProviderInfo {
        id: id.to_owned(),
        required,
        current: current.map(|(api, url)| (api.to_owned(), url.to_owned())),
    }
}
