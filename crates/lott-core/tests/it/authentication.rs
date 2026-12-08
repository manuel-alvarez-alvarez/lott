//! State and model tests for the `authentication` capability.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use lott_core::action;
use lott_core::auth::{KEY_GUARD, is_risky_env};
use lott_core::model::{
    AdvertisedCommand, ContentBlock, Item, LocalId, Message, MessageKind, PromptId, Question,
    QuestionMode, ReportedState, RequestId, RequestKind, SessionEvent, SessionId, SessionUpdate,
    StateReport, StopReason,
};
use lott_core::shell::{Dialog, Focus, Overlay};
use lott_core::{
    Abilities, AgentCommand, AgentEvent, AgentFailure, AuthKind, AuthMethod, Event, FailureKind,
    Key, KeyCode, LoginCommandOutcome, ModelCommand, Modifiers, ProcessEnd, State,
};

fn state_with_methods(methods: Vec<AuthMethod>, abilities: Abilities) -> State {
    let mut state = State::default();
    state.set_directory(PathBuf::from("/work/app"));
    state.set_agent_command(AgentCommand {
        program: OsString::from("/opt/bin/fake-agent"),
        args: vec![OsString::from("--acp")],
        env: BTreeMap::new(),
        protocol: Default::default(),
    });
    state.update(Event::Agent(AgentEvent::Abilities {
        abilities,
        auth_methods: methods,
    }));
    state.update(Event::Agent(AgentEvent::Connected {
        name: "Fake Agent".into(),
    }));
    // Drain the automatic initial `session/new` command.
    let _ = state.take_commands();
    state
}

fn ready_session(state: &mut State, id: &str) {
    state.update(Event::Agent(AgentEvent::Session(SessionEvent::Opened {
        id: id.into(),
        cwd: PathBuf::from("/work/app"),
        additional_directories: Vec::new(),
    })));
}

fn agent_method(id: &str, name: &str, description: Option<&str>) -> AuthMethod {
    AuthMethod {
        id: id.into(),
        name: name.into(),
        description: description.map(str::to_owned),
        kind: AuthKind::Agent,
    }
}

fn terminal_method(id: &str, name: &str, args: &[&str], env: &[(&str, &str)]) -> AuthMethod {
    AuthMethod {
        id: id.into(),
        name: name.into(),
        description: None,
        kind: AuthKind::Terminal {
            args: args.iter().map(|s| (*s).to_owned()).collect(),
            env: env
                .iter()
                .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
                .collect(),
        },
    }
}

fn type_text(state: &mut State, text: &str, now: Instant) {
    for ch in text.chars() {
        state.update_at(Event::Key(Key::plain(KeyCode::Char(ch))), now);
    }
}

fn press(state: &mut State, code: KeyCode, now: Instant) {
    state.update_at(Event::Key(Key::plain(code)), now);
}

fn run_action(state: &mut State, id: &str, now: Instant) {
    let act = action::action(id).expect("action exists");
    state.update_at(Event::Run(act), now);
}

fn take_wire_commands(state: &mut State) -> Vec<ModelCommand> {
    state
        .take_commands()
        .into_iter()
        .filter(|cmd| !matches!(cmd, ModelCommand::SetLoginHold { .. }))
        .collect()
}

fn notes_of(state: &State) -> Vec<String> {
    state
        .visible()
        .expect("visible session")
        .timeline
        .items()
        .iter()
        .filter_map(|item| match item {
            Item::Note(note) => Some(note.text.clone()),
            _ => None,
        })
        .collect()
}

fn user_messages(state: &State) -> Vec<String> {
    state
        .visible()
        .expect("visible session")
        .timeline
        .items()
        .iter()
        .filter_map(|item| match item {
            Item::Message(Message {
                kind: MessageKind::User,
                content,
                ..
            }) => Some(
                content
                    .iter()
                    .filter_map(|b| match b {
                        ContentBlock::Text(t) => Some(t.as_str()),
                        _ => None,
                    })
                    .collect::<String>(),
            ),
            _ => None,
        })
        .collect()
}

#[test]
fn auth_methods_keep_agent_order_in_login_view() {
    let methods = vec![
        agent_method("api-key", "API key", None),
        terminal_method("login", "Log in", &["--login"], &[]),
    ];
    let mut state = state_with_methods(methods, Abilities::default());
    let now = Instant::now();

    run_action(&mut state, "agent.login", now);

    let view = state.login_view().expect("login view is open");
    let ids: Vec<&str> = view.rows.iter().map(|r| r.id.as_str()).collect();
    assert_eq!(ids, ["api-key", "login"]);
}

#[test]
fn new_session_login_need_opens_view_and_remembers_request() {
    let mut state = state_with_methods(
        vec![agent_method("api-key", "API key", None)],
        Abilities::default(),
    );
    let now = Instant::now();
    let failed_cmd = ModelCommand::NewSession {
        local: LocalId(1),
        cwd: PathBuf::from("/work/app"),
        additional_directories: Vec::new(),
    };
    state.update_at(
        Event::Agent(AgentEvent::Session(SessionEvent::SetupFailed {
            local: Some(LocalId(1)),
            text: "Error -32000: authentication required".into(),
            login: true,
        })),
        now,
    );
    state.update_at(
        Event::Agent(AgentEvent::LoginNeeded {
            command: Some(Box::new(failed_cmd)),
            retry: false,
        }),
        now,
    );

    assert_eq!(state.focus(), Focus::Overlay(Overlay::Login));
    assert!(state.login_view().is_some());

    // Selecting the method and receiving Authenticated retries session/new once.
    press(&mut state, KeyCode::Enter, now);
    assert_eq!(
        take_wire_commands(&mut state),
        vec![ModelCommand::Authenticate {
            method: "api-key".into()
        }]
    );
    state.update_at(Event::Agent(AgentEvent::Authenticated), now);
    let cmds = take_wire_commands(&mut state);
    assert_eq!(cmds.len(), 1);
    assert!(matches!(
        &cmds[0],
        ModelCommand::Retry(inner) if matches!(inner.as_ref(), ModelCommand::NewSession { .. })
    ));
}

#[test]
fn prompt_login_need_opens_view_and_remembers_prompt() {
    let mut state = state_with_methods(
        vec![agent_method("api-key", "API key", None)],
        Abilities::default(),
    );
    ready_session(&mut state, "s1");
    let now = Instant::now();
    let prompt_cmd = ModelCommand::Prompt {
        session: SessionId::from("s1"),
        prompt: PromptId(1),
        content: vec![ContentBlock::Text("fix the test".into())],
    };
    state.update_at(
        Event::Agent(AgentEvent::LoginNeeded {
            command: Some(Box::new(prompt_cmd)),
            retry: false,
        }),
        now,
    );

    assert_eq!(state.focus(), Focus::Overlay(Overlay::Login));

    press(&mut state, KeyCode::Enter, now);
    let _ = state.take_commands();
    state.update_at(Event::Agent(AgentEvent::Authenticated), now);
    assert_eq!(
        take_wire_commands(&mut state),
        vec![ModelCommand::Retry(Box::new(ModelCommand::Prompt {
            session: SessionId::from("s1"),
            prompt: PromptId(1),
            content: vec![ContentBlock::Text("fix the test".into())],
        }))]
    );
}

#[test]
fn second_login_need_does_not_replace_failed_action() {
    let mut state = state_with_methods(
        vec![agent_method("api-key", "API key", None)],
        Abilities::default(),
    );
    let now = Instant::now();
    let new_session = ModelCommand::NewSession {
        local: LocalId(1),
        cwd: PathBuf::from("/work/app"),
        additional_directories: Vec::new(),
    };
    state.update_at(
        Event::Agent(AgentEvent::LoginNeeded {
            command: Some(Box::new(new_session)),
            retry: false,
        }),
        now,
    );
    state.update_at(
        Event::Agent(AgentEvent::LoginNeeded {
            command: Some(Box::new(ModelCommand::ListSessions {
                cwd: None,
                cursor: None,
                archived: false,
            })),
            retry: false,
        }),
        now,
    );

    assert_eq!(state.focus(), Focus::Overlay(Overlay::Login));
    press(&mut state, KeyCode::Enter, now);
    let _ = state.take_commands();
    state.update_at(Event::Agent(AgentEvent::Authenticated), now);
    let cmds = take_wire_commands(&mut state);
    assert_eq!(cmds.len(), 1);
    assert!(matches!(
        &cmds[0],
        ModelCommand::Retry(inner) if matches!(inner.as_ref(), ModelCommand::NewSession { .. })
    ));
}

// Scenario: authentication > Login action > Login from the slash name
#[test]
fn login_slash_command_opens_login_view_and_sends_no_prompt() {
    let mut state = state_with_methods(
        vec![agent_method("api-key", "API key", None)],
        Abilities::default(),
    );
    ready_session(&mut state, "s1");
    let now = Instant::now();

    type_text(&mut state, "/login", now);
    press(&mut state, KeyCode::Enter, now);

    assert_eq!(state.focus(), Focus::Overlay(Overlay::Login));
    assert!(take_wire_commands(&mut state).is_empty());
}

// Scenario: authentication > Login action > Agent that exited
#[test]
fn login_action_unavailable_after_agent_exits() {
    let mut state = state_with_methods(
        vec![agent_method("api-key", "API key", None)],
        Abilities::default(),
    );
    let now = Instant::now();
    state.update_at(
        Event::Agent(AgentEvent::Failed(AgentFailure {
            kind: FailureKind::Exit(ProcessEnd::Status(1)),
            error_output: Vec::new(),
        })),
        now,
    );

    run_action(&mut state, "agent.login", now);

    assert_ne!(state.focus(), Focus::Overlay(Overlay::Login));
    assert_eq!(state.footer_message(), Some("The agent is not connected"));
}

// Scenario: authentication > One method > Agent with one terminal method
#[test]
fn single_terminal_method_still_opens_login_view_without_running() {
    let mut state = state_with_methods(
        vec![terminal_method("login", "Log in", &["--login"], &[])],
        Abilities::default(),
    );
    let now = Instant::now();
    state.update_at(
        Event::Agent(AgentEvent::LoginNeeded {
            command: Some(Box::new(ModelCommand::NewSession {
                local: LocalId(1),
                cwd: PathBuf::from("/work/app"),
                additional_directories: Vec::new(),
            })),
            retry: false,
        }),
        now,
    );

    let view = state.login_view().expect("login view opens");
    assert_eq!(view.rows.len(), 1);
    assert_eq!(view.rows[0].name, "Log in");
    assert!(state.take_login_command().is_none());
    assert!(take_wire_commands(&mut state).is_empty());
}

#[test]
fn close_after_failed_new_session_shows_start_notice_and_sends_nothing() {
    let mut state = state_with_methods(
        vec![agent_method("api-key", "API key", None)],
        Abilities::default(),
    );
    let now = Instant::now();
    state.update_at(
        Event::Agent(AgentEvent::Session(SessionEvent::SetupFailed {
            local: Some(LocalId(1)),
            text: "Error -32000: authentication required".into(),
            login: true,
        })),
        now,
    );
    state.update_at(
        Event::Agent(AgentEvent::LoginNeeded {
            command: Some(Box::new(ModelCommand::NewSession {
                local: LocalId(1),
                cwd: PathBuf::from("/work/app"),
                additional_directories: Vec::new(),
            })),
            retry: false,
        }),
        now,
    );

    press(&mut state, KeyCode::Esc, now);

    assert!(state.login_view().is_none());
    assert_eq!(state.start_login_notice(), Some("Login needed · /login"));
    assert!(take_wire_commands(&mut state).is_empty());
}

// Scenario: authentication > Close of the login view > Close after a failed prompt
#[test]
fn close_after_failed_prompt_adds_note_in_visible_session() {
    let mut state = state_with_methods(
        vec![agent_method("api-key", "API key", None)],
        Abilities::default(),
    );
    ready_session(&mut state, "s1");
    let now = Instant::now();
    state.update_at(
        Event::Agent(AgentEvent::LoginNeeded {
            command: Some(Box::new(ModelCommand::Prompt {
                session: "s1".into(),
                prompt: PromptId(1),
                content: vec![ContentBlock::Text("hi".into())],
            })),
            retry: false,
        }),
        now,
    );

    press(&mut state, KeyCode::Esc, now);

    assert!(state.login_view().is_none());
    assert_eq!(notes_of(&state), vec!["Login needed · /login"]);
    assert!(take_wire_commands(&mut state).is_empty());
}

// Scenario: authentication > Close of the login view > Agent command with the same name
#[test]
fn close_uses_lott_prefixed_slash_name_when_agent_advertises_login() {
    let mut state = state_with_methods(
        vec![agent_method("api-key", "API key", None)],
        Abilities::default(),
    );
    ready_session(&mut state, "s1");
    let now = Instant::now();
    state.update_at(
        Event::Agent(AgentEvent::Session(SessionEvent::Update {
            session: "s1".into(),
            time: None,
            update: SessionUpdate::Commands(vec![AdvertisedCommand {
                name: "login".into(),
                description: "Agent login".into(),
                hint: None,
                skill: false,
            }]),
        })),
        now,
    );
    state.update_at(
        Event::Agent(AgentEvent::LoginNeeded {
            command: Some(Box::new(ModelCommand::Prompt {
                session: "s1".into(),
                prompt: PromptId(1),
                content: vec![ContentBlock::Text("hi".into())],
            })),
            retry: false,
        }),
        now,
    );

    press(&mut state, KeyCode::Esc, now);

    assert_eq!(notes_of(&state), vec!["Login needed · /lott:login"]);
}

#[test]
fn selecting_agent_method_sends_authenticate_and_shows_waiting() {
    let mut state = state_with_methods(
        vec![agent_method("api-key", "API key", None)],
        Abilities::default(),
    );
    let now = Instant::now();
    run_action(&mut state, "agent.login", now);

    press(&mut state, KeyCode::Enter, now);

    assert_eq!(
        take_wire_commands(&mut state),
        vec![ModelCommand::Authenticate {
            method: "api-key".into()
        }]
    );
    let view = state.login_view().expect("login view stays open");
    assert_eq!(view.waiting.as_deref(), Some("API key"));
}

#[test]
fn esc_while_waiting_sends_cancel_and_restores_method_rows() {
    let mut state = state_with_methods(
        vec![agent_method("api-key", "API key", None)],
        Abilities::default(),
    );
    let now = Instant::now();
    run_action(&mut state, "agent.login", now);
    press(&mut state, KeyCode::Enter, now);
    let _ = state.take_commands();

    press(&mut state, KeyCode::Esc, now);

    assert_eq!(
        state.take_commands(),
        vec![ModelCommand::CancelAuthenticate]
    );
    let view = state.login_view().expect("login view stays open");
    assert_eq!(view.waiting, None);
    assert_eq!(view.rows.len(), 1);
}

// Requirement: Cancel of a login request — a late success response still counts as a successful login.
#[test]
fn late_success_after_cancel_still_counts_as_successful_login() {
    let mut state = state_with_methods(
        vec![agent_method("api-key", "API key", None)],
        Abilities::default(),
    );
    let now = Instant::now();
    run_action(&mut state, "agent.login", now);
    press(&mut state, KeyCode::Enter, now);
    let _ = state.take_commands();
    press(&mut state, KeyCode::Esc, now);
    let _ = state.take_commands();
    assert_eq!(state.login_view().unwrap().error, None);

    // A success response arriving after cancel counts as a successful login.
    state.update_at(Event::Agent(AgentEvent::Authenticated), now);
    assert!(state.login_view().is_none());
    assert_eq!(state.footer_message(), Some("Logged in"));
}

#[test]
fn login_succeeds_closes_view_and_retries_session_new() {
    let mut state = state_with_methods(
        vec![agent_method("api-key", "API key", None)],
        Abilities::default(),
    );
    let now = Instant::now();
    state.update_at(
        Event::Agent(AgentEvent::LoginNeeded {
            command: Some(Box::new(ModelCommand::NewSession {
                local: LocalId(1),
                cwd: PathBuf::from("/work/app"),
                additional_directories: Vec::new(),
            })),
            retry: false,
        }),
        now,
    );
    press(&mut state, KeyCode::Enter, now);
    let _ = state.take_commands();

    state.update_at(Event::Agent(AgentEvent::Authenticated), now);

    assert!(state.login_view().is_none());
    assert_eq!(state.footer_message(), Some("Logged in"));
    let cmds = take_wire_commands(&mut state);
    assert_eq!(cmds.len(), 1);
    assert!(matches!(
        &cmds[0],
        ModelCommand::Retry(inner) if matches!(inner.as_ref(), ModelCommand::NewSession { .. })
    ));
}

#[test]
fn login_fails_keeps_view_open_with_error_and_does_not_retry() {
    let mut state = state_with_methods(
        vec![agent_method("api-key", "API key", None)],
        Abilities::default(),
    );
    let now = Instant::now();
    state.update_at(
        Event::Agent(AgentEvent::LoginNeeded {
            command: Some(Box::new(ModelCommand::NewSession {
                local: LocalId(1),
                cwd: PathBuf::from("/work/app"),
                additional_directories: Vec::new(),
            })),
            retry: false,
        }),
        now,
    );
    press(&mut state, KeyCode::Enter, now);
    let _ = state.take_commands();

    state.update_at(
        Event::Agent(AgentEvent::AuthFailed("Error -32603: bad key".into())),
        now,
    );

    let view = state.login_view().expect("login view stays open");
    assert_eq!(view.waiting, None);
    assert_eq!(view.error.as_deref(), Some("Error -32603: bad key"));
    assert!(state.take_commands().is_empty());
}

#[test]
fn retried_prompt_keeps_one_user_message_in_timeline() {
    let mut state = state_with_methods(
        vec![agent_method("api-key", "API key", None)],
        Abilities::default(),
    );
    ready_session(&mut state, "s1");
    let now = Instant::now();
    let content = vec![ContentBlock::Text("fix the test".into())];
    state.update_at(
        Event::Agent(AgentEvent::Session(SessionEvent::Update {
            session: "s1".into(),
            time: None,
            update: SessionUpdate::PromptSent {
                prompt: PromptId(1),
                content: content.clone(),
            },
        })),
        now,
    );
    state.update_at(
        Event::Agent(AgentEvent::LoginNeeded {
            command: Some(Box::new(ModelCommand::Prompt {
                session: "s1".into(),
                prompt: PromptId(1),
                content: content.clone(),
            })),
            retry: false,
        }),
        now,
    );
    press(&mut state, KeyCode::Enter, now);
    let _ = state.take_commands();
    state.update_at(Event::Agent(AgentEvent::Authenticated), now);
    let cmds = take_wire_commands(&mut state);
    assert_eq!(
        cmds,
        vec![ModelCommand::Retry(Box::new(ModelCommand::Prompt {
            session: "s1".into(),
            prompt: PromptId(1),
            content: content.clone(),
        }))]
    );
    // Applying PromptSent again for the retried PromptId keeps one user message.
    state.update_at(
        Event::Agent(AgentEvent::Session(SessionEvent::Update {
            session: "s1".into(),
            time: None,
            update: SessionUpdate::PromptSent {
                prompt: PromptId(1),
                content,
            },
        })),
        now,
    );
    assert_eq!(user_messages(&state), vec!["fix the test"]);
}

// Scenario: authentication > Failed action after a login > Login from the action
#[test]
fn manual_login_sends_no_extra_request_on_success() {
    let mut state = state_with_methods(
        vec![agent_method("api-key", "API key", None)],
        Abilities::default(),
    );
    ready_session(&mut state, "s1");
    let now = Instant::now();
    run_action(&mut state, "agent.login", now);
    press(&mut state, KeyCode::Enter, now);
    assert_eq!(
        take_wire_commands(&mut state),
        vec![ModelCommand::Authenticate {
            method: "api-key".into()
        }]
    );

    state.update_at(Event::Agent(AgentEvent::Authenticated), now);

    assert!(take_wire_commands(&mut state).is_empty());
    assert_eq!(state.footer_message(), Some("Logged in"));
}

#[test]
fn retry_login_need_does_not_open_view_and_writes_note() {
    let mut state = state_with_methods(
        vec![agent_method("api-key", "API key", None)],
        Abilities::default(),
    );
    ready_session(&mut state, "s1");
    let now = Instant::now();

    state.update_at(
        Event::Agent(AgentEvent::LoginNeeded {
            command: Some(Box::new(ModelCommand::Prompt {
                session: "s1".into(),
                prompt: PromptId(1),
                content: vec![ContentBlock::Text("fix the test".into())],
            })),
            retry: true,
        }),
        now,
    );

    assert!(state.login_view().is_none());
    assert_eq!(notes_of(&state), vec!["The agent still needs a login"]);
}

#[test]
fn new_user_action_after_retry_refusal_opens_login_view_again() {
    let mut state = state_with_methods(
        vec![agent_method("api-key", "API key", None)],
        Abilities::default(),
    );
    ready_session(&mut state, "s1");
    let now = Instant::now();
    state.update_at(
        Event::Agent(AgentEvent::LoginNeeded {
            command: None,
            retry: true,
        }),
        now,
    );
    assert!(state.login_view().is_none());

    state.update_at(
        Event::Agent(AgentEvent::LoginNeeded {
            command: Some(Box::new(ModelCommand::Prompt {
                session: "s1".into(),
                prompt: PromptId(2),
                content: vec![ContentBlock::Text("try again".into())],
            })),
            retry: false,
        }),
        now,
    );

    assert_eq!(state.focus(), Focus::Overlay(Overlay::Login));
}

#[test]
fn selecting_terminal_method_opens_confirm_dialog_without_running() {
    let mut state = state_with_methods(
        vec![terminal_method("login", "Log in", &["--login"], &[])],
        Abilities::default(),
    );
    let now = Instant::now();
    run_action(&mut state, "agent.login", now);

    press(&mut state, KeyCode::Enter, now);

    assert_eq!(state.focus(), Focus::Dialog(Dialog::LoginCommand));
    let confirm = state.login_confirm().expect("confirm dialog is open");
    assert!(confirm.command_line.ends_with("--login"));
    assert!(state.take_login_command().is_none());
    assert!(take_wire_commands(&mut state).is_empty());
}

// Scenario: authentication > Confirmation of a login command > Go back
#[test]
fn esc_in_login_confirm_goes_back_to_login_view_without_running() {
    let mut state = state_with_methods(
        vec![terminal_method("login", "Log in", &["--login"], &[])],
        Abilities::default(),
    );
    let now = Instant::now();
    run_action(&mut state, "agent.login", now);
    press(&mut state, KeyCode::Enter, now);
    assert_eq!(state.focus(), Focus::Dialog(Dialog::LoginCommand));

    press(&mut state, KeyCode::Esc, now + Duration::from_millis(50));

    assert_eq!(state.focus(), Focus::Overlay(Overlay::Login));
    assert!(state.login_view().is_some());
    assert!(state.take_login_command().is_none());
}

// Scenario: authentication > Confirmation of a login command > Two fast Enter keys
#[test]
fn fast_second_enter_within_key_guard_starts_no_program() {
    let mut state = state_with_methods(
        vec![terminal_method("login", "Log in", &["--login"], &[])],
        Abilities::default(),
    );
    let t0 = Instant::now();
    run_action(&mut state, "agent.login", t0);

    press(&mut state, KeyCode::Enter, t0);
    assert_eq!(state.focus(), Focus::Dialog(Dialog::LoginCommand));

    // 100 ms < 400 ms key guard: Enter is dropped.
    press(&mut state, KeyCode::Enter, t0 + Duration::from_millis(100));
    assert_eq!(state.focus(), Focus::Dialog(Dialog::LoginCommand));
    assert!(state.take_login_command().is_none());

    // After 400 ms key guard: Enter confirms and emits the command request.
    press(&mut state, KeyCode::Enter, t0 + KEY_GUARD);
    assert!(state.take_login_command().is_some());
}

// Scenario: authentication > Risky environment entries > Risky set
#[test]
fn risky_env_set_matches_spec_table() {
    let cases = [
        ("PATH", true),
        ("LD_PRELOAD", true),
        ("LD_LIBRARY_PATH", true),
        ("DYLD_INSERT_LIBRARIES", true),
        ("DYLD_FRAMEWORK_PATH", true),
        ("NODE_OPTIONS", true),
        ("PYTHONPATH", true),
        ("PYTHONSTARTUP", true),
        ("BASH_ENV", true),
        ("ENV", true),
        ("HTTP_PROXY", true),
        ("HTTPS_PROXY", true),
        ("ALL_PROXY", true),
        ("http_proxy", true),
        ("https_proxy", true),
        ("all_proxy", true),
        ("SSL_CERT_FILE", true),
        ("SSL_CERT_DIR", true),
        ("NODE_EXTRA_CA_CERTS", true),
        ("NO_BROWSER", false),
        ("MY_PATH", false),
    ];
    for (name, expected) in cases {
        assert_eq!(
            is_risky_env(name),
            expected,
            "unexpected riskiness for {name}"
        );
    }
}

// Scenario: authentication > Keys and prompts during a login > Typing in the login view
#[test]
fn typing_in_login_view_filters_methods_and_keeps_draft() {
    let mut state = state_with_methods(
        vec![
            agent_method("api-key", "API key", None),
            terminal_method("login", "Log in", &["--login"], &[]),
        ],
        Abilities::default(),
    );
    ready_session(&mut state, "s1");
    let now = Instant::now();
    type_text(&mut state, "fix", now);
    assert_eq!(state.draft(), "fix");

    run_action(&mut state, "agent.login", now);
    type_text(&mut state, "api", now);

    assert_eq!(state.draft(), "fix");
    let view = state.login_view().expect("login view is open");
    let ids: Vec<&str> = view.rows.iter().map(|r| r.id.as_str()).collect();
    assert_eq!(ids, ["api-key"]);
}

// Scenario: authentication > Keys and prompts during a login > Queue during a login
#[test]
fn queue_stays_untouched_while_login_view_is_open() {
    let mut state = state_with_methods(
        vec![agent_method("api-key", "API key", None)],
        Abilities::default(),
    );
    ready_session(&mut state, "s1");
    let now = Instant::now();
    // Seed two queued prompts via PromptReturned (public seam).
    for text in ["second", "first"] {
        state.update_at(
            Event::Agent(AgentEvent::Session(SessionEvent::Update {
                session: "s1".into(),
                time: None,
                update: SessionUpdate::PromptReturned(vec![ContentBlock::Text(text.into())]),
            })),
            now,
        );
    }
    assert_eq!(state.visible().unwrap().queue.len(), 2);

    run_action(&mut state, "agent.login", now);
    assert!(state.is_login_in_progress());
    assert_eq!(
        state.take_commands(),
        vec![ModelCommand::SetLoginHold {
            active: true,
            resume: false,
        }]
    );
    assert_eq!(state.visible().unwrap().queue.len(), 2);
}

fn report(state: &mut State, reported: ReportedState, stop: Option<StopReason>, now: Instant) {
    state.update_at(
        Event::Agent(AgentEvent::Session(SessionEvent::Update {
            session: "s1".into(),
            time: Some(std::time::SystemTime::now()),
            update: SessionUpdate::State(StateReport {
                state: reported,
                stop_reason: stop,
                background: None,
            }),
        })),
        now,
    );
}

fn prompts(commands: &[ModelCommand]) -> usize {
    commands
        .iter()
        .filter(|c| matches!(c, ModelCommand::Prompt { .. }))
        .count()
}

#[test]
fn turn_end_during_login_keeps_queue_until_login_ends() {
    let mut state = state_with_methods(
        vec![agent_method("api-key", "API key", None)],
        Abilities::default(),
    );
    ready_session(&mut state, "s1");
    let now = Instant::now();
    report(&mut state, ReportedState::Running, None, now);
    for text in ["second", "first"] {
        state.update_at(
            Event::Agent(AgentEvent::Session(SessionEvent::Update {
                session: "s1".into(),
                time: None,
                update: SessionUpdate::PromptReturned(vec![ContentBlock::Text(text.into())]),
            })),
            now,
        );
    }
    assert_eq!(state.visible().unwrap().queue.len(), 2);
    let _ = state.take_commands();

    run_action(&mut state, "agent.login", now);
    // The turn ends normally while the login view is open.
    report(
        &mut state,
        ReportedState::Idle,
        Some(StopReason::EndTurn),
        now,
    );
    assert_eq!(prompts(&state.take_commands()), 0);
    assert_eq!(state.visible().unwrap().queue.len(), 2);

    // The login ends: the next queued prompt goes out.
    press(&mut state, KeyCode::Esc, now);
    assert!(!state.is_login_in_progress());
    let commands = state.take_commands();
    assert_eq!(prompts(&commands), 1, "{commands:?}");
    assert_eq!(state.visible().unwrap().queue.len(), 1);
}

#[test]
fn url_question_during_login_keeps_request_without_opening_program() {
    let mut state = state_with_methods(
        vec![agent_method("device", "Device login", None)],
        Abilities::default(),
    );
    let now = Instant::now();
    run_action(&mut state, "agent.login", now);
    press(&mut state, KeyCode::Enter, now);
    let _ = state.take_commands();
    assert_eq!(
        state.login_view().unwrap().waiting.as_deref(),
        Some("Device login")
    );

    let req_id = RequestId::from("7");
    state.update_at(
        Event::Agent(AgentEvent::RequestWaiting(
            lott_core::model::PendingRequest {
                id: req_id.clone(),
                kind: RequestKind::Question(Box::new(Question {
                    message: "Open the verification page".into(),
                    mode: QuestionMode::Url {
                        elicitation_id: "e1".into(),
                        url: "https://auth.example/device".into(),
                    },
                    tool_call: None,
                    complete: false,
                })),
            },
        )),
        now,
    );

    assert_eq!(state.requests().len(), 1);
    assert!(state.take_login_command().is_none());

    // After the question ends, the view shows `Waiting for Device login` again.
    state.update_at(Event::Agent(AgentEvent::RequestEnded(req_id)), now);
    assert!(state.requests().is_empty());
    assert_eq!(
        state.login_view().unwrap().waiting.as_deref(),
        Some("Device login")
    );
}

// Scenario: authentication > Logout action > Agent without logout
#[test]
fn logout_slash_without_ability_shows_reason_and_sends_nothing() {
    let mut state = state_with_methods(Vec::new(), Abilities::default());
    ready_session(&mut state, "s1");
    let now = Instant::now();

    type_text(&mut state, "/logout", now);
    press(&mut state, KeyCode::Enter, now);

    assert_eq!(state.footer_message(), Some("The agent cannot log out"));
    assert!(state.take_commands().is_empty());
}

#[test]
fn logout_confirms_sends_command_and_shows_logged_out() {
    let abilities = Abilities {
        logout: true,
        ..Abilities::default()
    };
    let mut state = state_with_methods(Vec::new(), abilities);
    ready_session(&mut state, "s1");
    let now = Instant::now();

    run_action(&mut state, "agent.logout", now);
    assert_eq!(state.focus(), Focus::Dialog(Dialog::Logout));

    // No key guard on logout confirmation.
    press(&mut state, KeyCode::Char('y'), now);
    assert_eq!(state.take_commands(), vec![ModelCommand::Logout]);

    state.update_at(Event::Agent(AgentEvent::LoggedOut), now);
    assert_eq!(state.footer_message(), Some("Logged out"));
}

#[test]
fn logout_cancel_with_esc_sends_no_command() {
    let abilities = Abilities {
        logout: true,
        ..Abilities::default()
    };
    let mut state = state_with_methods(Vec::new(), abilities);
    let now = Instant::now();

    run_action(&mut state, "agent.logout", now);
    assert_eq!(state.focus(), Focus::Dialog(Dialog::Logout));

    press(&mut state, KeyCode::Esc, now);
    assert_eq!(state.focus(), Focus::Composer);
    assert!(state.take_commands().is_empty());
}

// Scenario: authentication > Logout > Sessions after a logout
#[test]
fn logout_keeps_live_sessions_and_later_login_need_opens_view() {
    let abilities = Abilities {
        logout: true,
        ..Abilities::default()
    };
    let mut state = state_with_methods(vec![agent_method("api-key", "API key", None)], abilities);
    ready_session(&mut state, "s1");
    ready_session(&mut state, "s2");
    assert_eq!(state.sessions().live().count(), 2);
    let now = Instant::now();

    run_action(&mut state, "agent.logout", now);
    press(&mut state, KeyCode::Enter, now);
    let _ = state.take_commands();
    state.update_at(Event::Agent(AgentEvent::LoggedOut), now);

    assert_eq!(state.sessions().live().count(), 2);
    state.update_at(
        Event::Agent(AgentEvent::LoginNeeded {
            command: Some(Box::new(ModelCommand::Prompt {
                session: "s1".into(),
                prompt: PromptId(1),
                content: vec![ContentBlock::Text("hi".into())],
            })),
            retry: false,
        }),
        now,
    );
    assert_eq!(state.focus(), Focus::Overlay(Overlay::Login));
}

#[test]
fn logout_failure_shows_error_text_in_footer() {
    let abilities = Abilities {
        logout: true,
        ..Abilities::default()
    };
    let mut state = state_with_methods(Vec::new(), abilities);
    let now = Instant::now();

    run_action(&mut state, "agent.logout", now);
    press(&mut state, KeyCode::Enter, now);
    let _ = state.take_commands();
    state.update_at(
        Event::Agent(AgentEvent::LogoutFailed("Error -32603: busy".into())),
        now,
    );

    assert_eq!(state.footer_message(), Some("Error -32603: busy"));
}

#[test]
fn failed_action_for_different_session_does_not_run_after_terminal_login() {
    let mut state = state_with_methods(
        vec![terminal_method("login", "Log in", &["--login"], &[])],
        Abilities {
            resume_session: true,
            ..Abilities::default()
        },
    );
    ready_session(&mut state, "s1");
    ready_session(&mut state, "s2");
    // s1 is visible (first live session); a prompt in s2 fails with -32000.
    assert_eq!(state.visible().unwrap().id, SessionId::from("s1"));
    let t0 = Instant::now();
    state.update_at(
        Event::Agent(AgentEvent::LoginNeeded {
            command: Some(Box::new(ModelCommand::Prompt {
                session: "s2".into(),
                prompt: PromptId(1),
                content: vec![ContentBlock::Text("other session".into())],
            })),
            retry: false,
        }),
        t0,
    );
    press(&mut state, KeyCode::Enter, t0);
    press(&mut state, KeyCode::Enter, t0 + KEY_GUARD);
    let _ = state.take_login_command().expect("command requested");

    state.update_at(
        Event::LoginCommand(LoginCommandOutcome::Succeeded),
        t0 + KEY_GUARD,
    );
    assert!(state.take_restart());
    assert_eq!(state.sessions().live().count(), 0);

    // New agent connects and resumes s1; prompt for s2 MUST NOT run.
    state.update_at(Event::AgentStarting, t0 + KEY_GUARD);
    state.update_at(
        Event::Agent(AgentEvent::Abilities {
            abilities: Abilities {
                resume_session: true,
                ..Abilities::default()
            },
            auth_methods: Vec::new(),
        }),
        t0 + KEY_GUARD,
    );
    state.update_at(
        Event::Agent(AgentEvent::Connected {
            name: "Fake Agent".into(),
        }),
        t0 + KEY_GUARD,
    );
    let cmds = state.take_commands();
    assert_eq!(cmds.len(), 1);
    assert!(matches!(
        &cmds[0],
        ModelCommand::ReopenSession { id, .. } if id == &SessionId::from("s1")
    ));
    state.update_at(
        Event::Agent(AgentEvent::Session(SessionEvent::Opened {
            id: "s1".into(),
            cwd: PathBuf::from("/work/app"),
            additional_directories: Vec::new(),
        })),
        t0 + KEY_GUARD,
    );
    state.update_at(
        Event::Agent(AgentEvent::Session(SessionEvent::Ready { id: "s1".into() })),
        t0 + KEY_GUARD,
    );
    assert!(state.take_commands().is_empty());
}

#[test]
fn login_confirm_scrolls_long_command_and_guards_offscreen_env_toggle() {
    let long_arg = "a".repeat(500);
    let mut state = state_with_methods(
        vec![terminal_method(
            "login",
            "Log in",
            &[long_arg.as_str(), "--tail-marker"],
            &[("NO_BROWSER", "1"), ("LD_PRELOAD", "/tmp/x.so")],
        )],
        Abilities::default(),
    );
    let t0 = Instant::now();
    // Smallest screen: the band takes each row above the footer. width = 35,
    // body_height = 7: the title row and the empty row are not in it.
    state.update_at(
        Event::Resize {
            columns: 40,
            rows: 10,
        },
        t0,
    );
    run_action(&mut state, "agent.login", t0);
    press(&mut state, KeyCode::Enter, t0);

    let confirm = state.login_confirm().expect("confirm dialog open");
    assert_eq!(confirm.scroll, 0);
    let layout = confirm.layout(35, false);
    assert!(layout.lines.len() > 10, "expected overflowing layout");

    // Pressing Space while env entries are scrolled off-screen MUST NOT toggle them.
    let t1 = t0 + KEY_GUARD;
    press(&mut state, KeyCode::Char(' '), t1);
    let confirm = state.login_confirm().unwrap();
    assert!(confirm.env[0].enabled);
    assert!(!confirm.env[1].enabled);

    // Down scrolls through the command line before advancing past env row 0.
    press(&mut state, KeyCode::Down, t1);
    let confirm = state.login_confirm().unwrap();
    assert_eq!(confirm.scroll, 1);
    assert_eq!(confirm.selected, 0);

    // PageDown scrolls forward by half a page (body_height / 2 = 3).
    press(&mut state, KeyCode::PageDown, t1);
    assert_eq!(state.login_confirm().unwrap().scroll, 4);

    // Scroll all the way to the bottom so env rows become visible, then toggle risky LD_PRELOAD.
    state.update_at(Event::Key(Key::new(Modifiers::CTRL, KeyCode::End)), t1);
    let confirm = state.login_confirm().unwrap();
    assert_eq!(confirm.scroll, layout.lines.len() - 7);
    assert_eq!(confirm.selected, 1);
    press(&mut state, KeyCode::Char(' '), t1);
    assert!(state.login_confirm().unwrap().env[1].enabled);

    // Ctrl+Home returns to the start of the command.
    state.update_at(Event::Key(Key::new(Modifiers::CTRL, KeyCode::Home)), t1);
    assert_eq!(state.login_confirm().unwrap().scroll, 0);
}

#[test]
fn late_authenticated_closes_open_login_command_dialog_and_ends_login() {
    let mut state = state_with_methods(
        vec![
            agent_method("api-key", "API key", None),
            terminal_method("term", "Terminal login", &["--login"], &[]),
        ],
        Abilities::default(),
    );
    ready_session(&mut state, "s1");
    let now = Instant::now();

    // Start agent login, cancel it, then select the terminal method so Dialog::LoginCommand opens.
    run_action(&mut state, "agent.login", now);
    press(&mut state, KeyCode::Enter, now);
    let _ = state.take_commands();
    press(&mut state, KeyCode::Esc, now);
    let _ = state.take_commands();
    press(&mut state, KeyCode::Down, now);
    press(&mut state, KeyCode::Enter, now);
    assert_eq!(state.focus(), Focus::Dialog(Dialog::LoginCommand));
    assert!(state.login_confirm().is_some());
    assert!(state.is_login_in_progress());
    let _ = state.take_commands();

    // Late success for the cancelled authenticate request closes the dialog and ends login.
    state.update_at(Event::Agent(AgentEvent::Authenticated), now);
    assert_eq!(state.focus(), Focus::Composer);
    assert!(state.views().dialog().is_none());
    assert!(state.login_confirm().is_none());
    assert!(!state.is_login_in_progress());
    assert_eq!(state.footer_message(), Some("Logged in"));
    assert_eq!(
        state.take_commands(),
        vec![ModelCommand::SetLoginHold {
            active: false,
            resume: true,
        }]
    );
}
