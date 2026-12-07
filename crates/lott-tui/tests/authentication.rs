//! View and rendering tests for the `authentication` capability.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use lott_core::action;
use lott_core::auth::KEY_GUARD;
use lott_core::model::{
    LocalId, PendingRequest, Question, QuestionMode, RequestId, RequestKind, SessionEvent,
};
use lott_core::{
    Abilities, AgentCommand, AgentEvent, AuthKind, AuthMethod, Event, Key, KeyCode, ModelCommand,
    State,
};
use ratatui::Terminal;
use ratatui::backend::TestBackend;

fn render(state: &State, width: u16, height: u16) -> String {
    let backend = TestBackend::new(width, height);
    let mut terminal = Terminal::new(backend).expect("test terminal");
    terminal
        .draw(|frame| lott_tui::view(state, frame))
        .expect("draw succeeds");
    let buf = terminal.backend().buffer();
    let mut lines = Vec::with_capacity(usize::from(height));
    for y in 0..height {
        let mut row = String::new();
        for x in 0..width {
            row.push_str(buf[(x, y)].symbol());
        }
        lines.push(row.trim_end().to_owned());
    }
    lines.join("\n")
}

fn state_with(
    program: &str,
    agent_args: &[&str],
    methods: Vec<AuthMethod>,
    abilities: Abilities,
) -> State {
    let mut state = State::default();
    state.set_directory(PathBuf::from("/work/app"));
    state.set_agent_command(AgentCommand {
        program: OsString::from(program),
        args: agent_args.iter().map(OsString::from).collect(),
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
    let _ = state.take_commands();
    state
}

fn open_login(state: &mut State, now: Instant) {
    let act = action::action("agent.login").expect("agent.login exists");
    state.update_at(Event::Run(act), now);
}

fn press(state: &mut State, code: KeyCode, now: Instant) {
    state.update_at(Event::Key(Key::plain(code)), now);
}

fn ready_session(state: &mut State, id: &str) {
    state.update(Event::Agent(AgentEvent::Session(SessionEvent::Opened {
        id: id.into(),
        cwd: PathBuf::from("/work/app"),
        additional_directories: Vec::new(),
    })));
}

// Scenario: authentication > Login view > View with two methods
#[test]
fn login_view_shows_title_and_two_methods_with_descriptions() {
    let methods = vec![
        AuthMethod {
            id: "api-key".into(),
            name: "API key".into(),
            description: Some("Use a key".into()),
            kind: AuthKind::Agent,
        },
        AuthMethod {
            id: "login".into(),
            name: "Log in".into(),
            description: None,
            kind: AuthKind::Terminal {
                args: vec!["--login".into()],
                env: Vec::new(),
            },
        },
    ];
    let mut state = state_with("fake-agent", &[], methods, Abilities::default());
    open_login(&mut state, Instant::now());

    let screen = render(&state, 80, 24);
    assert!(screen.contains("Log in to Fake Agent"), "{screen}");
    let rows: Vec<&str> = screen
        .lines()
        .filter_map(|line| Some(line.strip_prefix('│')?.strip_suffix('│')?.trim()))
        .collect();
    let api_row = rows
        .iter()
        .position(|&row| row == "API key")
        .unwrap_or_else(|| panic!("missing API key row:\n{screen}"));
    let desc_row = rows
        .iter()
        .position(|&row| row == "Use a key")
        .unwrap_or_else(|| panic!("missing Use a key description row:\n{screen}"));
    let login_row = rows
        .iter()
        .position(|&row| row == "Log in")
        .unwrap_or_else(|| panic!("missing Log in row:\n{screen}"));
    assert_eq!(
        desc_row,
        api_row + 1,
        "description below API key:\n{screen}"
    );
    assert!(
        desc_row < login_row,
        "Log in row appears after API key and description:\n{screen}"
    );
}

// Scenario: authentication > Login view > Long description
#[test]
fn login_view_cuts_description_to_three_lines_with_ellipsis() {
    let desc = (1..=10)
        .map(|n| format!("line-{n}"))
        .collect::<Vec<_>>()
        .join("\n");
    let methods = vec![AuthMethod {
        id: "api-key".into(),
        name: "API key".into(),
        description: Some(desc),
        kind: AuthKind::Agent,
    }];
    let mut state = state_with("fake-agent", &[], methods, Abilities::default());
    open_login(&mut state, Instant::now());

    let screen = render(&state, 80, 24);
    assert!(screen.contains("line-1"), "{screen}");
    assert!(screen.contains("line-2"), "{screen}");
    assert!(screen.contains("line-3…"), "{screen}");
    assert!(!screen.contains("line-4"), "{screen}");
}

// Scenario: authentication > No login method > Agent without methods
#[test]
fn no_login_method_view_shows_stderr_and_program_file_name() {
    let mut state = state_with("/opt/bin/fake-agent", &[], Vec::new(), Abilities::default());
    let now = Instant::now();
    state.update_at(
        Event::Agent(AgentEvent::ErrorLine("run fake-agent login".into())),
        now,
    );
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

    let screen = render(&state, 80, 24);
    assert!(
        screen.contains("The agent gave no login method"),
        "{screen}"
    );
    assert!(screen.contains("run fake-agent login"), "{screen}");
    assert!(
        screen.contains("Log in with fake-agent outside lott, then run /restart"),
        "{screen}"
    );
    // list.accept has no effect in this state.
    let _ = state.take_commands();
    press(&mut state, KeyCode::Enter, now);
    assert!(state.login_view().is_some());
    assert!(state.take_commands().is_empty());
}

// Scenario: authentication > Close of the login view > Close after a failed new session
#[test]
fn start_view_shows_login_needed_after_closing_failed_new_session_login() {
    let methods = vec![AuthMethod {
        id: "api-key".into(),
        name: "API key".into(),
        description: None,
        kind: AuthKind::Agent,
    }];
    let mut state = state_with("fake-agent", &[], methods, Abilities::default());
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

    let screen = render(&state, 80, 24);
    assert!(state.login_view().is_none());
    assert!(screen.contains("Login needed · /login"), "{screen}");
    assert!(
        state
            .take_commands()
            .into_iter()
            .all(|cmd| matches!(cmd, ModelCommand::SetLoginHold { .. }))
    );
}

#[test]
fn login_view_shows_waiting_for_name_and_no_method_rows() {
    let methods = vec![
        AuthMethod {
            id: "api-key".into(),
            name: "API key".into(),
            description: None,
            kind: AuthKind::Agent,
        },
        AuthMethod {
            id: "oauth".into(),
            name: "OAuth".into(),
            description: None,
            kind: AuthKind::Agent,
        },
    ];
    let mut state = state_with("fake-agent", &[], methods, Abilities::default());
    let now = Instant::now();
    open_login(&mut state, now);
    press(&mut state, KeyCode::Enter, now);

    let screen = render(&state, 80, 24);
    assert!(screen.contains("Waiting for API key"), "{screen}");
    assert!(!screen.contains("OAuth"), "{screen}");
}

// Scenario: authentication > Confirmation of a login command > Dialog before the run
// Scenario: authentication > Command line of a login command > Standard method
#[test]
fn confirm_dialog_shows_title_and_standard_command_line() {
    let methods = vec![AuthMethod {
        id: "login".into(),
        name: "Log in".into(),
        description: None,
        kind: AuthKind::Terminal {
            args: vec!["--cli".into(), "auth".into(), "login".into()],
            env: Vec::new(),
        },
    }];
    let mut state = state_with(
        "claude-agent-acp",
        &["--fast"],
        methods,
        Abilities::default(),
    );
    let now = Instant::now();
    open_login(&mut state, now);
    press(&mut state, KeyCode::Enter, now);

    let screen = render(&state, 80, 24);
    assert!(screen.contains("Run this command to log in?"), "{screen}");
    assert!(
        screen.contains("claude-agent-acp --fast --cli auth login"),
        "{screen}"
    );
    assert!(state.take_login_command().is_none());
}

// Scenario: authentication > Command line of a login command > Legacy method
#[test]
fn confirm_dialog_shows_legacy_command_line() {
    let methods = vec![AuthMethod {
        id: "oc".into(),
        name: "Login".into(),
        description: None,
        kind: AuthKind::LegacyTerminal {
            command: "opencode".into(),
            args: vec!["auth".into(), "login".into()],
            env: Vec::new(),
        },
    }];
    let mut state = state_with("fake-agent", &["--ignored"], methods, Abilities::default());
    let now = Instant::now();
    open_login(&mut state, now);
    press(&mut state, KeyCode::Enter, now);

    let screen = render(&state, 80, 24);
    assert!(screen.contains("opencode auth login"), "{screen}");
    assert!(!screen.contains("--ignored"), "{screen}");
}

// Scenario: authentication > Command line of a login command > Argument with a space
#[test]
fn confirm_dialog_single_quotes_argument_with_space() {
    let methods = vec![AuthMethod {
        id: "login".into(),
        name: "Log in".into(),
        description: None,
        kind: AuthKind::Terminal {
            args: vec!["--profile".into(), "my work".into()],
            env: Vec::new(),
        },
    }];
    let mut state = state_with("fake-agent", &[], methods, Abilities::default());
    let now = Instant::now();
    open_login(&mut state, now);
    press(&mut state, KeyCode::Enter, now);

    let screen = render(&state, 80, 24);
    assert!(screen.contains("--profile 'my work'"), "{screen}");
}

// Scenario: authentication > Command line of a login command > Long command on a narrow screen
#[test]
fn confirm_dialog_wraps_long_command_without_cutting_on_40_columns() {
    // Construct a command line with 120 characters.
    let long_arg = "a".repeat(109);
    let methods = vec![AuthMethod {
        id: "login".into(),
        name: "Log in".into(),
        description: None,
        kind: AuthKind::Terminal {
            args: vec![long_arg.clone()],
            env: Vec::new(),
        },
    }];
    let mut state = state_with("fake-agent", &[], methods, Abilities::default());
    let now = Instant::now();
    open_login(&mut state, now);
    press(&mut state, KeyCode::Enter, now);

    let full = format!("fake-agent {long_arg}");
    assert_eq!(full.len(), 120);
    let screen = render(&state, 40, 24);
    // Strip box border characters and join wrapped inner text.
    let joined: String = screen
        .lines()
        .filter_map(|line| {
            let trimmed = line.trim();
            trimmed.strip_prefix('│').and_then(|s| s.strip_suffix('│'))
        })
        .map(str::trim_end)
        .collect::<Vec<_>>()
        .join("");
    assert!(
        joined.contains(&full),
        "screen:\n{screen}\njoined:\n{joined}"
    );
    // Confirm the command spanned more than one row.
    let a_rows = screen.lines().filter(|l| l.contains("aaaa")).count();
    assert!(a_rows > 1, "expected wrapped rows, got {a_rows}:\n{screen}");
}

// Scenario: authentication > Environment entries of a login command > Entry that is on
#[test]
fn confirm_dialog_hides_env_value_and_checks_non_risky_entry() {
    let methods = vec![AuthMethod {
        id: "login".into(),
        name: "Log in".into(),
        description: None,
        kind: AuthKind::Terminal {
            args: vec!["--login".into()],
            env: vec![("NO_BROWSER".into(), "1".into())],
        },
    }];
    let mut state = state_with("fake-agent", &[], methods, Abilities::default());
    let now = Instant::now();
    open_login(&mut state, now);
    press(&mut state, KeyCode::Enter, now);

    let screen = render(&state, 80, 24);
    assert!(screen.contains("[x] NO_BROWSER=•••"), "{screen}");
    assert!(!screen.contains("NO_BROWSER=1"), "{screen}");
}

// Scenario: authentication > Environment entries of a login command > Method without entries
#[test]
fn confirm_dialog_shows_no_entry_row_without_env() {
    let methods = vec![AuthMethod {
        id: "login".into(),
        name: "Log in".into(),
        description: None,
        kind: AuthKind::Terminal {
            args: vec!["--login".into()],
            env: Vec::new(),
        },
    }];
    let mut state = state_with("fake-agent", &[], methods, Abilities::default());
    let now = Instant::now();
    open_login(&mut state, now);
    press(&mut state, KeyCode::Enter, now);

    let screen = render(&state, 80, 24);
    assert!(!screen.contains("[x]"), "{screen}");
    assert!(!screen.contains("[ ]"), "{screen}");
}

#[test]
fn confirm_dialog_marks_risky_entry_off_with_warning() {
    let methods = vec![AuthMethod {
        id: "login".into(),
        name: "Log in".into(),
        description: None,
        kind: AuthKind::Terminal {
            args: vec!["--login".into()],
            env: vec![
                ("NO_BROWSER".into(), "1".into()),
                ("LD_PRELOAD".into(), "/tmp/evil.so".into()),
            ],
        },
    }];
    let mut state = state_with("fake-agent", &[], methods, Abilities::default());
    let t0 = Instant::now();
    open_login(&mut state, t0);
    press(&mut state, KeyCode::Enter, t0);

    let screen = render(&state, 80, 24);
    assert!(screen.contains("[x] NO_BROWSER=•••"), "{screen}");
    assert!(screen.contains("[ ] LD_PRELOAD=••• ⚠ risky"), "{screen}");
    assert!(!screen.contains("/tmp/evil.so"), "{screen}");

    // Confirm after key guard: NO_BROWSER is in env, LD_PRELOAD is not.
    press(&mut state, KeyCode::Enter, t0 + KEY_GUARD);
    let req = state.take_login_command().expect("command requested");
    assert_eq!(req.env.get("NO_BROWSER").map(String::as_str), Some("1"));
    assert!(!req.env.contains_key("LD_PRELOAD"));
}

// Scenario: authentication > Live sessions in the confirmation > Three live sessions
#[test]
fn confirm_dialog_shows_three_live_sessions_warning() {
    let methods = vec![AuthMethod {
        id: "login".into(),
        name: "Log in".into(),
        description: None,
        kind: AuthKind::Terminal {
            args: vec!["--login".into()],
            env: Vec::new(),
        },
    }];
    let mut state = state_with("fake-agent", &[], methods, Abilities::default());
    ready_session(&mut state, "s1");
    ready_session(&mut state, "s2");
    ready_session(&mut state, "s3");
    let now = Instant::now();
    open_login(&mut state, now);
    press(&mut state, KeyCode::Enter, now);

    let screen = render(&state, 80, 24);
    assert!(screen.contains("This ends 3 live sessions"), "{screen}");
}

// Scenario: authentication > Live sessions in the confirmation > No live session
#[test]
fn confirm_dialog_omits_live_sessions_line_when_none_exist() {
    let methods = vec![AuthMethod {
        id: "login".into(),
        name: "Log in".into(),
        description: None,
        kind: AuthKind::Terminal {
            args: vec!["--login".into()],
            env: Vec::new(),
        },
    }];
    let mut state = state_with("fake-agent", &[], methods, Abilities::default());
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
    press(&mut state, KeyCode::Enter, now);

    let screen = render(&state, 80, 24);
    assert!(!screen.contains("This ends"), "{screen}");
}

// Scenario: authentication > Question during a login > Device login with a URL
#[test]
fn url_question_shows_above_login_view_while_authenticate_is_pending() {
    let methods = vec![AuthMethod {
        id: "device".into(),
        name: "Device login".into(),
        description: None,
        kind: AuthKind::Agent,
    }];
    let mut state = state_with("fake-agent", &[], methods, Abilities::default());
    let now = Instant::now();
    open_login(&mut state, now);
    press(&mut state, KeyCode::Enter, now);
    let _ = state.take_commands();

    let req_id = RequestId::from("7");
    state.update_at(
        Event::Agent(AgentEvent::RequestWaiting(PendingRequest {
            id: req_id.clone(),
            kind: RequestKind::Question(Box::new(Question {
                message: "Visit this URL to sign in".into(),
                mode: QuestionMode::Url {
                    elicitation_id: "e1".into(),
                    url: "https://auth.example/device".into(),
                },
                tool_call: None,
                complete: false,
            })),
        })),
        now,
    );

    let screen = render(&state, 80, 24);
    assert!(screen.contains("Log in to Fake Agent"), "{screen}");
    assert!(screen.contains("Question from Fake Agent"), "{screen}");
    assert!(screen.contains("Visit this URL to sign in"), "{screen}");
    assert!(screen.contains("https://auth.example/device"), "{screen}");
    assert!(state.take_login_command().is_none());
    assert!(state.take_commands().is_empty());

    // Once answered/ended, Waiting for Device login shows again.
    state.update_at(Event::Agent(AgentEvent::RequestEnded(req_id)), now);
    let after = render(&state, 80, 24);
    assert!(!after.contains("Question from Fake Agent"), "{after}");
    assert!(after.contains("Waiting for Device login"), "{after}");
    let _ = Duration::ZERO;
}

// Scenario: authentication > Logout > User does not confirm
#[test]
fn logout_dialog_shows_agent_name_and_esc_sends_no_logout() {
    let abilities = Abilities {
        logout: true,
        ..Abilities::default()
    };
    let mut state = state_with("fake-agent", &[], Vec::new(), abilities);
    let now = Instant::now();
    state.update_at(
        Event::Run(lott_core::action::action("agent.logout").expect("agent.logout")),
        now,
    );

    let dialog = render(&state, 80, 24);
    assert!(dialog.contains("Log out of Fake Agent?"), "{dialog}");

    press(&mut state, KeyCode::Esc, now);
    assert!(state.take_commands().is_empty());
}

#[test]
fn confirm_dialog_scrolls_overflowing_command_so_every_character_is_visible() {
    let head = "HEAD_TOKEN_0001";
    let mid = "MIDDLE_TOKEN_0002";
    let tail = "TAIL_TOKEN_0003";
    let filler_a = "x".repeat(220);
    let filler_b = "y".repeat(220);
    let methods = vec![AuthMethod {
        id: "login".into(),
        name: "Log in".into(),
        description: None,
        kind: AuthKind::Terminal {
            args: vec![head.into(), filler_a, mid.into(), filler_b, tail.into()],
            env: Vec::new(),
        },
    }];
    let mut state = state_with("fake-agent", &[], methods, Abilities::default());
    let now = Instant::now();
    state.update_at(
        Event::Resize {
            columns: 40,
            rows: 10,
        },
        now,
    );
    open_login(&mut state, now);
    press(&mut state, KeyCode::Enter, now);

    let confirm = state.login_confirm().unwrap();
    let expected_lines: Vec<String> = confirm
        .layout(38, false)
        .lines
        .into_iter()
        .map(|l| l.text)
        .collect();
    assert_eq!(
        expected_lines[..expected_lines.len() - 1].concat(),
        confirm.command_line
    );

    // Extract inner dialog body lines (between borders, excluding the pinned hint row).
    let dialog_body_lines = |screen: &str| -> Vec<String> {
        let mut rows: Vec<String> = screen
            .lines()
            .filter_map(|line| {
                let inner = line.strip_prefix('│')?.strip_suffix('│')?;
                Some(inner.to_owned())
            })
            .collect();
        // Drop the pinned hint row at the bottom.
        rows.pop();
        rows
    };

    // Initially the top of the command and the scroll indicator are visible.
    let first_screen = render(&state, 40, 10);
    assert!(first_screen.contains("1-7/"), "{first_screen}");
    assert!(first_screen.contains("↑/↓ PgUp/PgDn"), "{first_screen}");
    assert!(first_screen.contains("y/n"), "{first_screen}");
    let first_joined: String = dialog_body_lines(&first_screen).concat();
    assert!(first_joined.contains(head), "{first_screen}");
    assert!(!first_joined.contains(tail), "{first_screen}");

    // Scroll down line by line, collecting each newly revealed line so we verify
    // every single character of the overflowing command is accessible.
    let mut collected = dialog_body_lines(&first_screen);
    let mut prev_scroll = 0;
    for _ in 0..30 {
        press(&mut state, KeyCode::Down, now);
        let cur_scroll = state.login_confirm().unwrap().scroll;
        if cur_scroll > prev_scroll {
            let screen = render(&state, 40, 10);
            let rows = dialog_body_lines(&screen);
            if let Some(last) = rows.last() {
                collected.push(last.clone());
            }
            prev_scroll = cur_scroll;
        }
    }
    assert_eq!(collected.len(), expected_lines.len());
    for (rendered, expected) in collected.iter().zip(&expected_lines) {
        assert_eq!(rendered.trim_end(), expected.trim_end());
        assert!(rendered.starts_with(expected));
    }
    assert!(collected.concat().contains(mid));
    assert!(
        collected
            .iter()
            .map(|r| r.trim_end())
            .collect::<String>()
            .contains(tail)
    );

    // Scroll back up to the top with PageUp.
    for _ in 0..20 {
        press(&mut state, KeyCode::PageUp, now);
    }
    let back_top = render(&state, 40, 10);
    assert!(
        dialog_body_lines(&back_top).concat().contains(head),
        "{back_top}"
    );
}

#[test]
fn confirm_dialog_scrolls_many_environment_rows_into_view() {
    let env: Vec<(String, String)> = (1..=12)
        .map(|i| (format!("VAR_{i:02}"), format!("secret-{i}")))
        .chain(std::iter::once((
            "LD_PRELOAD".into(),
            "/tmp/evil.so".into(),
        )))
        .collect();
    let methods = vec![AuthMethod {
        id: "login".into(),
        name: "Log in".into(),
        description: None,
        kind: AuthKind::Terminal {
            args: vec!["--login".into()],
            env,
        },
    }];
    let mut state = state_with("fake-agent", &[], methods, Abilities::default());
    let t0 = Instant::now();
    state.update_at(
        Event::Resize {
            columns: 50,
            rows: 10,
        },
        t0,
    );
    open_login(&mut state, t0);
    press(&mut state, KeyCode::Enter, t0);

    let top = render(&state, 50, 10);
    assert!(top.contains("[x] VAR_01=•••"), "{top}");
    assert!(!top.contains("LD_PRELOAD"), "{top}");
    assert!(!top.contains("secret-1"), "{top}");

    // Navigate down to the last entry (LD_PRELOAD) and toggle it on after key guard.
    let t1 = t0 + Duration::from_millis(500);
    for _ in 0..12 {
        press(&mut state, KeyCode::Down, t1);
    }
    let bottom = render(&state, 50, 10);
    assert!(bottom.contains("[ ] LD_PRELOAD=••• ⚠ risky"), "{bottom}");
    assert!(!bottom.contains("/tmp/evil.so"), "{bottom}");

    press(&mut state, KeyCode::Char(' '), t1);
    let toggled = render(&state, 50, 10);
    assert!(toggled.contains("[x] LD_PRELOAD=••• ⚠ risky"), "{toggled}");
}
