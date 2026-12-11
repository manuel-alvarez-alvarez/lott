//! The scenes of the group `dialogs`: each dialog band and the note of the
//! composer row under a band.
//!
//! Each scene opens its dialog with the events that the program sends: the
//! events of the agent for a request, and the keys and the actions of the user
//! for each other dialog.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::{Duration, SystemTime};

use lott_core::catalog::{
    Distribution, IndexLoad, InstallRequest, RegistryAvailability, RegistryEntry, RegistryStatus,
    StartPlan,
};
use lott_core::model::{
    Choice, ContentBlock, Diff, Field, FieldKind, FormField, FormSchema, FormValue, Location,
    MessageKind, OptionKind, PendingRequest, PermissionOption, Question, QuestionMode,
    ReportedState, RequestKind, SessionEvent, SessionUpdate, StateReport, ToolCallUpdate,
    ToolContent, ToolKind,
};
use lott_core::{
    Abilities, AgentCommand, AgentEvent, AuthKind, AuthMethod, Event, Key, State, StoredSession,
    action,
};

use super::Scene;
use super::fixture::{AGENT, DIRECTORY, SESSION, Setup};

pub(super) fn scenes() -> Vec<Scene> {
    vec![
        Scene::new(
            "dialogs-permission-edit",
            "Permission · Edit src/parser.rs",
            permission_edit,
        ),
        Scene::new(
            "dialogs-permission-execute",
            "cargo test",
            permission_execute,
        ),
        Scene::new("dialogs-permission-queue", "1 of 2", permission_queue),
        Scene::new(
            "dialogs-permission-no-option",
            "Permission",
            permission_no_option,
        ),
        Scene::new(
            "dialogs-permission-full",
            "Edit src/parser.rs",
            permission_full,
        ),
        Scene::new("dialogs-permission-aside", "Permission", permission_aside),
        Scene::new("dialogs-question-form", "Question", question_form),
        Scene::new("dialogs-question-errors", "required", question_errors),
        Scene::new("dialogs-question-url", "example.com", question_url),
        Scene::new(
            "dialogs-question-unsupported",
            "Question",
            question_unsupported,
        ),
        Scene::new("dialogs-quit", "Quit", quit),
        Scene::new("dialogs-restart", "Restart", restart),
        Scene::new("dialogs-consent", "Fake Agent", consent),
        Scene::new("dialogs-update-choice", "Update available", update_choice),
        Scene::new("dialogs-login-command", "login", login_command),
        Scene::new("dialogs-logout", "Log out", logout),
        Scene::new(
            "dialogs-close-session",
            "Close this session? It still works.",
            close_session,
        ),
        Scene::new("dialogs-delete-session", "Delete", delete_session),
        Scene::new("dialogs-archive-session", "Archive", archive_session),
        Scene::new("dialogs-rename", "Rename", rename),
    ]
}

/// The first key of a dialog counts after its guard time. A scene presses its
/// keys after it.
const AFTER_GUARD: Duration = Duration::from_millis(500);

fn update(setup: &Setup, state: &mut State, update: SessionUpdate) {
    setup.send(
        state,
        Event::Agent(AgentEvent::Session(SessionEvent::Update {
            session: SESSION.into(),
            time: Some(SystemTime::UNIX_EPOCH),
            update,
        })),
    );
}

/// Press the key `name` after the guard time of a dialog.
fn press(setup: &Setup, state: &mut State, name: &str) {
    state.update_at(
        Event::Key(Key::parse(name).expect("a key name")),
        setup.now() + AFTER_GUARD,
    );
}

/// Run the action `id`, as the key map or the palette does.
fn run(setup: &Setup, state: &mut State, id: &str) {
    setup.send(
        state,
        Event::Run(action::action(id).expect("a registered action")),
    );
}

fn option(id: &str, name: &str, kind: OptionKind) -> PermissionOption {
    PermissionOption {
        id: id.into(),
        name: name.into(),
        kind,
    }
}

fn options() -> Vec<PermissionOption> {
    vec![
        option("allow", "Allow once", OptionKind::AllowOnce),
        option("always", "Allow always", OptionKind::AllowAlways),
        option("reject", "Reject", OptionKind::RejectOnce),
    ]
}

/// The tool call `id`, with the fields that `edit` sets.
fn tool_call(setup: &Setup, state: &mut State, id: &str, edit: impl FnOnce(&mut ToolCallUpdate)) {
    let mut call = ToolCallUpdate {
        id: id.into(),
        ..ToolCallUpdate::default()
    };
    edit(&mut call);
    update(setup, state, SessionUpdate::ToolCall(Box::new(call)));
}

fn request(setup: &Setup, state: &mut State, id: &str, kind: RequestKind) {
    update(
        setup,
        state,
        SessionUpdate::RequestWaiting(PendingRequest {
            id: id.into(),
            kind,
        }),
    );
}

fn permission(call: &str, options: Vec<PermissionOption>) -> RequestKind {
    RequestKind::Permission {
        tool_call: Some(call.into()),
        options,
        details: None,
    }
}

/// The lines of the file that the diff of the edit shows.
fn parser_diff(lines: usize) -> ToolContent {
    let old: String = (1..=lines).map(|n| format!("let v{n} = {n};\n")).collect();
    let new: String = (1..=lines)
        .map(|n| {
            if n % 4 == 0 {
                format!("let v{n} = {n} + 1;\n")
            } else {
                format!("let v{n} = {n};\n")
            }
        })
        .collect();
    ToolContent::Diff(Diff {
        path: format!("{DIRECTORY}/src/parser.rs").into(),
        old_text: Some(old),
        new_text: new,
    })
}

/// A session with a permission request for an edit of `src/parser.rs`.
fn editing(setup: &Setup, lines: usize, options: Vec<PermissionOption>) -> State {
    let mut state = setup.session();
    tool_call(setup, &mut state, "t1", |call| {
        call.title = Field::Value("Edit src/parser.rs".into());
        call.kind = Field::Value(ToolKind::Edit);
        call.content = Field::Value(vec![parser_diff(lines)]);
    });
    request(setup, &mut state, "r1", permission("t1", options));
    state
}

pub(super) fn permission_edit(setup: &Setup) -> State {
    editing(setup, 6, options())
}

fn permission_execute(setup: &Setup) -> State {
    let mut state = setup.session();
    tool_call(setup, &mut state, "t1", |call| {
        call.title = Field::Value("cargo test".into());
        call.kind = Field::Value(ToolKind::Execute);
        call.locations = Field::Value(vec![
            Location {
                path: format!("{DIRECTORY}/src/parser.rs").into(),
                line: Some(42),
            },
            Location {
                path: format!("{DIRECTORY}/Cargo.toml").into(),
                line: None,
            },
        ]);
    });
    request(setup, &mut state, "r1", permission("t1", options()));
    state
}

fn permission_queue(setup: &Setup) -> State {
    let mut state = permission_edit(setup);
    tool_call(setup, &mut state, "t2", |call| {
        call.title = Field::Value("Edit src/lexer.rs".into());
        call.kind = Field::Value(ToolKind::Edit);
    });
    request(setup, &mut state, "r2", permission("t2", options()));
    state
}

fn permission_no_option(setup: &Setup) -> State {
    editing(setup, 6, Vec::new())
}

fn permission_full(setup: &Setup) -> State {
    let mut state = editing(setup, 40, options());
    press(setup, &mut state, "ctrl+f");
    state
}

fn permission_aside(setup: &Setup) -> State {
    let mut state = setup.session();
    // The viewer shows the last item of the transcript. It is the message of
    // the agent that asks, so the frame holds the word of the request.
    update(
        setup,
        &mut state,
        SessionUpdate::MessageChunk {
            kind: MessageKind::Agent,
            id: None,
            block: ContentBlock::Text("Permission is needed to edit src/parser.rs.".into()),
        },
    );
    tool_call(setup, &mut state, "t1", |call| {
        call.title = Field::Value("Edit src/parser.rs".into());
        call.kind = Field::Value(ToolKind::Edit);
    });
    request(setup, &mut state, "r1", permission("t1", options()));
    // The viewer sets the request aside, and the composer row says so.
    press(setup, &mut state, "f3");
    state
}

fn text_field(name: &str, required: bool) -> FormField {
    FormField {
        name: name.to_owned(),
        title: None,
        description: None,
        required,
        kind: FieldKind::Text {
            choices: None,
            min_length: None,
            max_length: None,
            format: None,
            pattern: None,
        },
        default: None,
    }
}

fn choice(value: &str) -> Choice {
    Choice {
        value: value.to_owned(),
        title: None,
    }
}

/// The three fields of the form questions: text, choice and boolean.
fn form_fields() -> Vec<FormField> {
    vec![
        FormField {
            description: Some("The name of the crate. It is required.".to_owned()),
            ..text_field("project", true)
        },
        FormField {
            kind: FieldKind::Text {
                choices: Some(vec![choice("postgres"), choice("sqlite"), choice("mysql")]),
                min_length: None,
                max_length: None,
                format: None,
                pattern: None,
            },
            default: Some(FormValue::Text("sqlite".to_owned())),
            ..text_field("database", false)
        },
        FormField {
            kind: FieldKind::Boolean,
            default: Some(FormValue::Boolean(true)),
            ..text_field("migrate", false)
        },
    ]
}

fn question(setup: &Setup, message: &str, mode: QuestionMode) -> State {
    let mut state = setup.session();
    request(
        setup,
        &mut state,
        "q1",
        RequestKind::Question(Box::new(Question {
            message: message.to_owned(),
            mode,
            tool_call: None,
            complete: false,
        })),
    );
    state
}

fn form(setup: &Setup, fields: Vec<FormField>) -> State {
    question(
        setup,
        "Set up the new project",
        QuestionMode::Form(FormSchema {
            title: None,
            description: None,
            fields,
        }),
    )
}

fn question_form(setup: &Setup) -> State {
    let mut state = form(setup, form_fields());
    // The focus starts on the first field. One tab moves it to the choice.
    press(setup, &mut state, "tab");
    state
}

fn question_errors(setup: &Setup) -> State {
    let mut state = form(setup, form_fields());
    // One tab for each field reaches `Submit`. The text field is empty, so the
    // submit fails the checks.
    for _ in 0..form_fields().len() {
        press(setup, &mut state, "tab");
    }
    press(setup, &mut state, "enter");
    state
}

fn question_url(setup: &Setup) -> State {
    question(
        setup,
        "Sign in to continue",
        QuestionMode::Url {
            elicitation_id: "e1".to_owned(),
            url: "https://example.com/oauth/start?client=lott".to_owned(),
        },
    )
}

fn question_unsupported(setup: &Setup) -> State {
    let mut state = setup.session();
    // The core answers `cancel` and writes a note. The agent message above the
    // note names the question that the screen cannot show.
    update(
        setup,
        &mut state,
        SessionUpdate::MessageChunk {
            kind: MessageKind::Agent,
            id: None,
            block: ContentBlock::Text("Question: how does the parser read the settings?".into()),
        },
    );
    request(
        setup,
        &mut state,
        "q1",
        RequestKind::Question(Box::new(Question {
            message: "Set up the settings".to_owned(),
            mode: QuestionMode::Form(FormSchema {
                title: None,
                description: None,
                fields: vec![FormField {
                    kind: FieldKind::Unsupported {
                        type_name: "object".to_owned(),
                    },
                    ..text_field("settings", false)
                }],
            }),
            tool_call: None,
            complete: false,
        })),
    );
    state
}

/// A session that works: a busy turn.
fn busy(setup: &Setup, state: &mut State, session: &str) {
    setup.send(
        state,
        Event::Agent(AgentEvent::Session(SessionEvent::Update {
            session: session.into(),
            time: Some(SystemTime::UNIX_EPOCH),
            update: SessionUpdate::State(StateReport {
                state: ReportedState::Running,
                stop_reason: None,
                background: None,
            }),
        })),
    );
}

fn working(setup: &Setup) -> State {
    let mut state = setup.session();
    busy(setup, &mut state, SESSION);
    state
}

fn quit(setup: &Setup) -> State {
    let mut state = working(setup);
    setup.send(
        &mut state,
        Event::Agent(AgentEvent::Session(SessionEvent::Opened {
            id: "s2".into(),
            cwd: PathBuf::from(DIRECTORY),
            additional_directories: Vec::new(),
        })),
    );
    busy(setup, &mut state, "s2");
    run(setup, &mut state, "app.quit");
    state
}

fn restart(setup: &Setup) -> State {
    let mut state = working(setup);
    run(setup, &mut state, "agent.restart");
    state
}

/// The registry entry of the agent of the scenes, which needs a download.
fn registry_entry() -> RegistryEntry {
    RegistryEntry {
        id: AGENT.into(),
        name: AGENT.into(),
        version: "0.13.0".into(),
        license: Some("Apache-2.0".into()),
        availability: RegistryAvailability::Binary {
            installed_version: None,
        },
        plan: Some(StartPlan {
            kind: Distribution::Binary,
            command: AgentCommand {
                program: "/cache/agents/fake-agent/0.13.0/fake-agent".into(),
                args: vec!["--acp".into()],
                env: BTreeMap::new(),
                protocol: Default::default(),
            },
            package: None,
            install: Some(InstallRequest {
                id: AGENT.into(),
                name: AGENT.into(),
                version: "0.13.0".into(),
                archive: "https://example.com/fake-agent.tar.gz".into(),
                sha256: Some("9f2c".repeat(16)),
                cmd: "./fake-agent".into(),
            }),
            installed_command: None,
        }),
        ..RegistryEntry::default()
    }
}

fn consent(setup: &Setup) -> State {
    start_registry_agent(setup, registry_entry())
}

fn update_choice(setup: &Setup) -> State {
    let mut entry = registry_entry();
    entry.availability = RegistryAvailability::Binary {
        installed_version: Some("0.12.0".into()),
    };
    if let Some(plan) = &mut entry.plan {
        plan.installed_command = Some(AgentCommand {
            program: "/cache/agents/fake-agent/0.12.0/fake-agent".into(),
            ..plan.command.clone()
        });
    }
    start_registry_agent(setup, entry)
}

/// A state that starts `entry` as `lott <id>` does.
fn start_registry_agent(setup: &Setup, entry: RegistryEntry) -> State {
    let mut state = setup.state();
    setup.send(
        &mut state,
        Event::RegistryIndex(IndexLoad {
            entries: vec![entry.clone()],
            status: RegistryStatus::Idle,
            quarantine_available: true,
        }),
    );
    state.start_named_registry_agent(&entry.id, setup.now());
    state
}

fn login_command(setup: &Setup) -> State {
    let mut state = setup.state();
    state.set_agent_command(AgentCommand {
        program: "fake-agent".into(),
        args: Vec::new(),
        env: BTreeMap::new(),
        protocol: Default::default(),
    });
    setup.send(
        &mut state,
        Event::Agent(AgentEvent::Abilities {
            abilities: Abilities::default(),
            auth_methods: vec![AuthMethod {
                id: "login".into(),
                name: "Log in".into(),
                description: None,
                kind: AuthKind::Terminal {
                    args: vec!["login".into()],
                    env: vec![
                        ("FAKE_REGION".into(), "eu".into()),
                        ("HTTPS_PROXY".into(), "http://proxy.example.com".into()),
                    ],
                },
            }],
        }),
    );
    setup.connect(&mut state);
    setup.open(&mut state);
    run(setup, &mut state, "agent.login");
    // `Enter` takes the only method and opens the confirmation.
    press(setup, &mut state, "enter");
    state
}

/// A session with an agent that has the abilities `abilities`.
fn able(setup: &Setup, abilities: Abilities) -> State {
    let mut state = setup.state();
    setup.send(
        &mut state,
        Event::Agent(AgentEvent::Abilities {
            abilities,
            auth_methods: Vec::new(),
        }),
    );
    setup.connect(&mut state);
    setup.open(&mut state);
    state
}

fn logout(setup: &Setup) -> State {
    let mut state = able(
        setup,
        Abilities {
            logout: true,
            ..Abilities::default()
        },
    );
    run(setup, &mut state, "agent.logout");
    state
}

fn close_session(setup: &Setup) -> State {
    let mut state = working(setup);
    run(setup, &mut state, "session.close");
    state
}

fn delete_session(setup: &Setup) -> State {
    let mut state = able(
        setup,
        Abilities {
            list_sessions: true,
            delete_session: true,
            ..Abilities::default()
        },
    );
    press(setup, &mut state, "f2");
    setup.send(
        &mut state,
        Event::Agent(AgentEvent::SessionList {
            sessions: vec![StoredSession {
                id: "old".into(),
                cwd: PathBuf::from(DIRECTORY),
                title: Some("Old one".to_owned()),
                updated_at: Some(SystemTime::UNIX_EPOCH + Duration::from_secs(1_796_464_800)),
            }],
            next_cursor: None,
        }),
    );
    // The first row is the live session. The next row is the stored one.
    press(setup, &mut state, "down");
    run(setup, &mut state, "session.delete");
    state
}

fn archive_session(setup: &Setup) -> State {
    let mut state = able(
        setup,
        Abilities {
            list_sessions: true,
            archive: true,
            ..Abilities::default()
        },
    );
    busy(setup, &mut state, SESSION);
    press(setup, &mut state, "f2");
    run(setup, &mut state, "session.archive");
    state
}

fn rename(setup: &Setup) -> State {
    let mut state = able(
        setup,
        Abilities {
            rename_session: true,
            ..Abilities::default()
        },
    );
    update(
        setup,
        &mut state,
        SessionUpdate::Info {
            title: Field::Value("Fix the parser".into()),
            updated_at: Field::Keep,
        },
    );
    run(setup, &mut state, "session.rename");
    state
}
