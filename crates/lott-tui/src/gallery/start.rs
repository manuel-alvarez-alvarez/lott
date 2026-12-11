//! The scenes of the group `start`: the first screen in each state of the
//! connection and of the session setup.

use std::collections::BTreeMap;
use std::time::Duration;

use lott_core::catalog::{
    Distribution, IndexLoad, InstallEvent, InstallRequest, RegistryAvailability, RegistryEntry,
    RegistryStatus, StartPlan,
};
use lott_core::model::{
    ChildState, ContentBlock, Field, LocalId, MessageKind, ReportedState, SessionEvent,
    SessionUpdate, SubagentUpdate,
};
use lott_core::{
    Abilities, AgentCommand, AgentEvent, AgentFailure, Event, FailureKind, Key, KeyCode,
    ModelCommand, ProcessEnd, State,
};

use super::Scene;
use super::fixture::{AGENT, DIRECTORY, SESSION, Setup};

pub(super) fn scenes() -> Vec<Scene> {
    vec![
        Scene::new("start-first-screen", "Connected", |setup| setup.session()),
        Scene::new("start-connecting", "Connecting", |setup| setup.state()),
        Scene::new("start-package-start", "Downloading", package_start),
        Scene::new("start-install-failed", "Could not install", install_failed),
        Scene::new(
            "start-connect-failed",
            "Agent error output:",
            connect_failed,
        ),
        Scene::new("start-starting-session", "Starting session", |setup| {
            setup.connected()
        }),
        Scene::new("start-session-failed", "Session failed", session_failed),
        Scene::new(
            "start-no-sessions",
            "The agent offers no sessions",
            no_sessions,
        ),
        Scene::new("start-login-needed", "login", login_needed),
        Scene::new("start-loading-session", "Loading session", loading_session),
        Scene::new("start-empty-child", "Subagent", empty_child),
    ]
}

/// The registry entry of the agent of the scenes, which needs a download.
fn registry_entry() -> RegistryEntry {
    RegistryEntry {
        // The start view shows the id of a registry entry, so the id is the name.
        id: AGENT.into(),
        name: AGENT.into(),
        version: "0.13.0".into(),
        availability: RegistryAvailability::Binary {
            installed_version: None,
        },
        plan: Some(StartPlan {
            kind: Distribution::Binary,
            command: AgentCommand {
                program: "/cache/agents/fake-agent/0.13.0/fake-agent".into(),
                args: Vec::new(),
                env: BTreeMap::new(),
                protocol: Default::default(),
            },
            package: None,
            install: Some(InstallRequest {
                id: AGENT.into(),
                name: AGENT.into(),
                version: "0.13.0".into(),
                archive: "https://example.com/fake-agent.tar.gz".into(),
                sha256: None,
                cmd: "./fake-agent".into(),
            }),
            installed_command: None,
        }),
        ..RegistryEntry::default()
    }
}

/// A state of `lott fake-agent`, after the user accepted the consent.
fn registry_start(setup: &Setup) -> State {
    let mut state = setup.state();
    let entry = registry_entry();
    setup.send(
        &mut state,
        Event::RegistryIndex(IndexLoad {
            entries: vec![entry.clone()],
            status: RegistryStatus::Idle,
            quarantine_available: true,
        }),
    );
    state.start_named_registry_agent(&entry.id, setup.now());
    // The consent dialog ignores a key for its first 400 ms.
    state.update_at(
        Event::Key(Key::parse("enter").expect("a key name")),
        setup.now() + Duration::from_millis(500),
    );
    if state.take_consents().is_some() {
        state.consent_saved(true);
    }
    state
}

fn install(setup: &Setup, state: &mut State, event: InstallEvent) {
    setup.send(state, Event::Install { run: 1, event });
}

fn package_start(setup: &Setup) -> State {
    let mut state = registry_start(setup);
    install(
        setup,
        &mut state,
        InstallEvent::Downloading {
            received: 13_002_342,
            total: Some(50_331_648),
        },
    );
    state
}

fn install_failed(setup: &Setup) -> State {
    let mut state = registry_start(setup);
    install(
        setup,
        &mut state,
        InstallEvent::Failed {
            cause: "cmd not found: ./fake-agent".into(),
        },
    );
    state
}

fn connect_failed(setup: &Setup) -> State {
    let mut state = setup.state();
    setup.send(
        &mut state,
        Event::Agent(AgentEvent::Failed(AgentFailure {
            kind: FailureKind::Exit(ProcessEnd::Status(3)),
            error_output: vec![
                "error: cannot read the configuration".into(),
                "caused by: no such file or directory".into(),
            ],
        })),
    );
    state
}

fn session_failed(setup: &Setup) -> State {
    let mut state = setup.connected();
    setup.send(
        &mut state,
        Event::Agent(AgentEvent::Session(SessionEvent::SetupFailed {
            local: None,
            text: "The agent could not start a session in ~/work/parser".into(),
            login: false,
        })),
    );
    state
}

fn no_sessions(setup: &Setup) -> State {
    let mut state = setup.state();
    setup.send(
        &mut state,
        Event::Agent(AgentEvent::Abilities {
            abilities: Abilities {
                no_sessions: true,
                ..Abilities::default()
            },
            auth_methods: Vec::new(),
        }),
    );
    setup.connect(&mut state);
    state
}

fn login_needed(setup: &Setup) -> State {
    let mut state = setup.connected();
    setup.send(
        &mut state,
        Event::Agent(AgentEvent::ErrorLine("run fake-agent login".into())),
    );
    setup.send(
        &mut state,
        Event::Agent(AgentEvent::Session(SessionEvent::SetupFailed {
            local: Some(LocalId(1)),
            text: "Error -32000: authentication required".into(),
            login: true,
        })),
    );
    setup.send(
        &mut state,
        Event::Agent(AgentEvent::LoginNeeded {
            command: Some(Box::new(ModelCommand::NewSession {
                local: LocalId(1),
                cwd: DIRECTORY.into(),
                additional_directories: Vec::new(),
            })),
            retry: false,
        }),
    );
    // The user closes the login view. The first screen keeps the note.
    setup.send(&mut state, Event::Key(Key::plain(KeyCode::Esc)));
    state
}

fn loading_session(setup: &Setup) -> State {
    let mut state = setup.connected();
    setup.send(
        &mut state,
        Event::Agent(AgentEvent::Session(SessionEvent::Loading {
            id: SESSION.into(),
            cwd: DIRECTORY.into(),
            additional_directories: Vec::new(),
        })),
    );
    // The replay is pending, so the history does not show yet.
    setup.send(
        &mut state,
        Event::Agent(AgentEvent::Session(SessionEvent::Update {
            session: SESSION.into(),
            time: None,
            update: SessionUpdate::MessageChunk {
                kind: MessageKind::User,
                id: None,
                block: ContentBlock::Text("fix the failing parser test".into()),
            },
        })),
    );
    state
}

fn empty_child(setup: &Setup) -> State {
    let mut state = setup.session();
    setup.send(
        &mut state,
        Event::Agent(AgentEvent::Session(SessionEvent::Update {
            session: SESSION.into(),
            time: None,
            update: SessionUpdate::Subagent(Box::new(SubagentUpdate {
                session: "c1".into(),
                title: Field::Value("Explore".into()),
                state: Field::Value(ChildState {
                    state: ReportedState::Idle,
                    stop_reason: None,
                }),
                ..SubagentUpdate::default()
            })),
        })),
    );
    setup.send(
        &mut state,
        Event::Run(lott_core::action::action("subagent.view").expect("an action")),
    );
    setup.send(
        &mut state,
        Event::Key(Key::parse("enter").expect("a key name")),
    );
    state
}
