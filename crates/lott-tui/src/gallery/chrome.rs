//! The scenes of the group `chrome`: the live area, the composer, the popups
//! and the footer.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use lott_core::model::{
    AdvertisedCommand, BackgroundWork, ChildState, ConfigOption, ConfigValue, ContextUse, Cost,
    EntryStatus, Field, PendingRequest, Plan, PlanEntry, Priority, ReportedState, RequestKind,
    SelectValue, SessionEvent, SessionUpdate, StateReport, SubagentUpdate, TokenUse,
};
use lott_core::{
    Abilities, AgentEvent, ClipboardImageOutcome, Event, IndexEntry, IndexEvent, IndexRequest, Key,
    KeyCode, ShellEvent, ShellExit, ShellRequest, State,
};

use super::Scene;
use super::fixture::{DIRECTORY, SESSION, Setup};

pub(super) fn scenes() -> Vec<Scene> {
    vec![
        Scene::new("chrome-busy-turn", "12s", busy_turn),
        Scene::new("chrome-plan-items", "Fix the parser", plan_items),
        Scene::new("chrome-plan-open", "Plan 3/12", plan_open),
        Scene::new("chrome-plan-markdown", "Plan", plan_markdown),
        Scene::new("chrome-subagents-row", "Subagent", subagents_row),
        Scene::new("chrome-queue", "queued", queue),
        Scene::new("chrome-queue-paused", "Queue paused", queue_paused),
        Scene::new(
            "chrome-composer-placeholder",
            "Write a request",
            composer_placeholder,
        ),
        Scene::new(
            "chrome-composer-suggestion",
            "Run the tests",
            composer_suggestion,
        ),
        Scene::new("chrome-composer-draft", "Pasted", composer_draft),
        Scene::new("chrome-composer-not-ready", "session", composer_not_ready),
        Scene::new("chrome-shell-mode", "shell", shell_mode),
        Scene::new("chrome-vim-normal", "NORMAL", vim_normal),
        Scene::new("chrome-vim-visual", "VISUAL", vim_visual),
        Scene::new("chrome-slash-list", "/web", slash_list),
        Scene::new("chrome-mention-list", "src/parser.rs", mention_list),
        Scene::new(
            "chrome-mention-no-match",
            "No file matches",
            mention_no_match,
        ),
        Scene::new("chrome-footer-items", "Fake Agent", footer_items),
        Scene::new("chrome-footer-pending", "%", footer_pending),
        Scene::new(
            "chrome-footer-message",
            "No image in the clipboard",
            footer_message,
        ),
        Scene::new("chrome-quit-hint", "Ctrl+C again to quit", quit_hint),
        Scene::new("chrome-session-marks", "Sessions", session_marks),
    ]
}

fn update(setup: &Setup, state: &mut State, session: &str, update: SessionUpdate) {
    setup.send(
        state,
        Event::Agent(AgentEvent::Session(SessionEvent::Update {
            session: session.into(),
            // A time marks a live update. No time marks a replay.
            time: Some(setup.wall()),
            update,
        })),
    );
}

fn report(setup: &Setup, state: &mut State, reported: ReportedState) {
    update(
        setup,
        state,
        SESSION,
        SessionUpdate::State(StateReport {
            state: reported,
            stop_reason: None,
            background: None,
        }),
    );
}

/// Open one more live session in `state`.
fn open_other(setup: &Setup, state: &mut State, id: &str) {
    setup.send(
        state,
        Event::Agent(AgentEvent::Session(SessionEvent::Opened {
            id: id.into(),
            cwd: PathBuf::from(DIRECTORY),
            additional_directories: Vec::new(),
        })),
    );
}

fn typed(setup: &Setup, state: &mut State, text: &str) {
    for c in text.chars() {
        setup.send(state, Event::Key(Key::plain(KeyCode::Char(c))));
    }
}

fn press(setup: &Setup, state: &mut State, name: &str) {
    setup.send(state, Event::Key(Key::parse(name).expect("a key name")));
}

/// A session with a turn that runs.
fn running(setup: &Setup) -> State {
    let mut state = setup.session();
    report(setup, &mut state, ReportedState::Running);
    state
}

fn entry(content: &str, priority: Priority, status: EntryStatus) -> PlanEntry {
    PlanEntry {
        content: content.to_owned(),
        priority,
        status,
    }
}

pub(super) fn busy_turn(setup: &Setup) -> State {
    let mut state = setup.session();
    // The turn began 12 seconds before the frame.
    let began = setup.now() - Duration::from_secs(12);
    state.update_at(
        Event::Agent(AgentEvent::Session(SessionEvent::Update {
            session: SESSION.into(),
            time: Some(setup.wall()),
            update: SessionUpdate::State(StateReport {
                state: ReportedState::Running,
                stop_reason: None,
                background: None,
            }),
        })),
        began,
    );
    update(
        setup,
        &mut state,
        SESSION,
        SessionUpdate::TurnUsage(TokenUse {
            input: Some(12_345),
            output: Some(950),
            total: 13_295,
            thought: None,
            cached_read: None,
            cached_write: None,
        }),
    );
    typed(setup, &mut state, "and check the lexer too");
    state
}

fn items_plan() -> Plan {
    Plan::Items(vec![
        entry(
            "Read the failing test",
            Priority::High,
            EntryStatus::Completed,
        ),
        entry("Fix the parser", Priority::High, EntryStatus::InProgress),
        entry(
            "Run the whole suite",
            Priority::Medium,
            EntryStatus::Pending,
        ),
        entry("Update the changelog", Priority::Low, EntryStatus::Pending),
    ])
}

fn plan_items(setup: &Setup) -> State {
    let mut state = running(setup);
    update(
        setup,
        &mut state,
        SESSION,
        SessionUpdate::Plan {
            id: "default".into(),
            plan: items_plan(),
        },
    );
    state
}

fn plan_open(setup: &Setup) -> State {
    let mut state = running(setup);
    let entries = (1..=12)
        .map(|n| {
            let status = match n {
                1..=3 => EntryStatus::Completed,
                4 => EntryStatus::InProgress,
                _ => EntryStatus::Pending,
            };
            entry(
                &format!("Step {n} of the parser rewrite"),
                Priority::Medium,
                status,
            )
        })
        .collect();
    update(
        setup,
        &mut state,
        SESSION,
        SessionUpdate::Plan {
            id: "default".into(),
            plan: Plan::Items(entries),
        },
    );
    setup.send(
        &mut state,
        Event::Run(lott_core::action::action("plan.toggle").expect("an action")),
    );
    state
}

fn plan_markdown(setup: &Setup) -> State {
    let mut state = running(setup);
    update(
        setup,
        &mut state,
        SESSION,
        SessionUpdate::Plan {
            id: "default".into(),
            plan: Plan::Markdown {
                content: "# Plan\n\n1. Fix the parser\n2. Run the tests\n".into(),
                path: Some(PathBuf::from("/home/dev/work/parser/PLAN.md")),
            },
        },
    );
    state
}

fn subagents_row(setup: &Setup) -> State {
    let mut state = running(setup);
    for (id, title, reported) in [
        ("c1", "Explore", ReportedState::Running),
        ("c2", "Review", ReportedState::Idle),
    ] {
        update(
            setup,
            &mut state,
            SESSION,
            SessionUpdate::Subagent(Box::new(SubagentUpdate {
                session: id.into(),
                title: Field::Value(title.into()),
                state: Field::Value(ChildState {
                    state: reported,
                    stop_reason: None,
                }),
                ..SubagentUpdate::default()
            })),
        );
    }
    update(
        setup,
        &mut state,
        SESSION,
        SessionUpdate::State(StateReport {
            state: ReportedState::Running,
            stop_reason: None,
            background: Some(vec![
                BackgroundWork::Terminal("t1".into()),
                BackgroundWork::Terminal("t2".into()),
                BackgroundWork::ToolCall("k1".into()),
                BackgroundWork::Subagent("c1".into()),
            ]),
        }),
    );
    state
}

/// A running turn that takes steering, with a prompt that waits to send and
/// queued prompts.
fn queue(setup: &Setup) -> State {
    let mut state = running(setup);
    setup.send(
        &mut state,
        Event::Agent(AgentEvent::Abilities {
            abilities: Abilities {
                steering: true,
                ..Abilities::default()
            },
            auth_methods: Vec::new(),
        }),
    );
    typed(setup, &mut state, "use the other file");
    press(setup, &mut state, "ctrl+x");
    for prompt in [
        "and run the tests",
        "then update the docs",
        "then tag a release",
        "then write the notes",
        "then close the issue",
    ] {
        typed(setup, &mut state, prompt);
        press(setup, &mut state, "enter");
    }
    state
}

fn queue_paused(setup: &Setup) -> State {
    let mut state = running(setup);
    for prompt in ["run the tests", "update the docs"] {
        typed(setup, &mut state, prompt);
        press(setup, &mut state, "enter");
    }
    state.take_commands();
    update(
        setup,
        &mut state,
        SESSION,
        SessionUpdate::State(StateReport {
            state: ReportedState::Idle,
            stop_reason: Some(lott_core::model::StopReason::Cancelled),
            background: None,
        }),
    );
    state
}

fn composer_placeholder(setup: &Setup) -> State {
    setup.session()
}

fn composer_suggestion(setup: &Setup) -> State {
    let mut state = setup.session();
    update(
        setup,
        &mut state,
        SESSION,
        SessionUpdate::Suggestions(vec![vec![lott_core::model::ContentBlock::Text(
            "Run the tests".into(),
        )]]),
    );
    state
}

/// A state with the file index of the scenes, built for the query that the
/// draft holds.
fn index(setup: &Setup, state: &mut State) {
    let generation = match state.take_index_requests().as_slice() {
        [IndexRequest::Build { generation, .. }] => *generation,
        other => panic!("one build request expected, got {other:?}"),
    };
    let entries = [
        "src/parser.rs",
        "src/lexer.rs",
        "src/main.rs",
        "tests/parser.rs",
        "Cargo.toml",
        "README.md",
    ]
    .iter()
    .map(|path| IndexEntry {
        path: (*path).to_owned(),
        absolute_path: PathBuf::from(DIRECTORY).join(path),
        is_dir: false,
        hidden: false,
    })
    .collect();
    setup.send(
        state,
        Event::Index(IndexEvent::Finished {
            generation,
            entries,
            at_limit: false,
        }),
    );
}

fn composer_draft(setup: &Setup) -> State {
    let mut state = setup.connected();
    setup.send(
        &mut state,
        Event::Agent(AgentEvent::Abilities {
            abilities: Abilities {
                image_prompt: true,
                ..Abilities::default()
            },
            auth_methods: Vec::new(),
        }),
    );
    setup.open(&mut state);
    // A shell chip comes from a command that ended.
    typed(setup, &mut state, "!cargo test");
    press(setup, &mut state, "enter");
    if let [ShellRequest::Start { id, .. }] = state.take_shell_requests().as_slice() {
        setup.send(
            &mut state,
            Event::Shell(ShellEvent::Ended {
                id: *id,
                exit: ShellExit::Code(0),
                duration: Duration::from_secs(3),
            }),
        );
    }
    // More lines than the composer has rows.
    for number in 1..=10 {
        press(setup, &mut state, "ctrl+j");
        typed(
            setup,
            &mut state,
            &format!("note {number} on the failing build"),
        );
    }
    press(setup, &mut state, "ctrl+j");
    typed(setup, &mut state, "Look at ");
    typed(setup, &mut state, "@parser");
    index(setup, &mut state);
    press(setup, &mut state, "enter");
    typed(setup, &mut state, " and this log:");
    setup.send(
        &mut state,
        Event::Paste("error: expected `;`\n  --> src/parser.rs:41:9\n   |\n41 |     let x = 1\n   |              ^ help: add `;`\nerror: aborting\n".into()),
    );
    setup.send(
        &mut state,
        Event::ClipboardImage(ClipboardImageOutcome::Image(Arc::from(
            &b"\x89PNG\r\n\x1a\n0000"[..],
        ))),
    );
    state
}

fn composer_not_ready(setup: &Setup) -> State {
    let mut state = setup.session();
    setup.send(
        &mut state,
        Event::Agent(AgentEvent::Session(SessionEvent::Lost {
            id: SESSION.into(),
        })),
    );
    state
}

fn shell_mode(setup: &Setup) -> State {
    let mut state = setup.session();
    typed(setup, &mut state, "!");
    state
}

fn vim(setup: &Setup) -> State {
    let mut state = setup.state_with(|settings| settings.composer.vim = true);
    setup.connect(&mut state);
    setup.open(&mut state);
    typed(setup, &mut state, "fix the failing parser test");
    press(setup, &mut state, "esc");
    state
}

fn vim_normal(setup: &Setup) -> State {
    vim(setup)
}

fn vim_visual(setup: &Setup) -> State {
    let mut state = vim(setup);
    typed(setup, &mut state, "0v");
    typed(setup, &mut state, "ee");
    state
}

fn slash_list(setup: &Setup) -> State {
    let mut state = setup.session();
    update(
        setup,
        &mut state,
        SESSION,
        SessionUpdate::Commands(vec![
            AdvertisedCommand {
                name: "web".into(),
                description: "Search the web".into(),
                hint: Some("query to search for".into()),
                skill: false,
            },
            AdvertisedCommand {
                name: "review".into(),
                description: "Review the changes".into(),
                hint: None,
                skill: false,
            },
        ]),
    );
    typed(setup, &mut state, "/");
    state
}

fn mention_list(setup: &Setup) -> State {
    let mut state = setup.session();
    typed(setup, &mut state, "@pars");
    index(setup, &mut state);
    state
}

fn mention_no_match(setup: &Setup) -> State {
    let mut state = setup.session();
    typed(setup, &mut state, "@zzzz");
    index(setup, &mut state);
    state
}

fn footer_items(setup: &Setup) -> State {
    let mut state = setup.state_with(|settings| {
        settings.footer.items = [
            "agent",
            "mode",
            "model",
            "thought_level",
            "context",
            "cost",
            "sessions",
            "tokens",
        ]
        .map(str::to_owned)
        .to_vec();
    });
    setup.connect(&mut state);
    setup.open(&mut state);
    open_other(setup, &mut state, "s2");
    usage(setup, &mut state, 50_000);
    update(
        setup,
        &mut state,
        SESSION,
        SessionUpdate::Usage {
            context: Field::Keep,
            cost: Field::Value(Cost {
                amount: 0.416,
                currency: "USD".into(),
            }),
        },
    );
    update(
        setup,
        &mut state,
        SESSION,
        SessionUpdate::TurnUsage(TokenUse {
            input: Some(12_345),
            output: Some(950),
            total: 13_295,
            thought: None,
            cached_read: None,
            cached_write: None,
        }),
    );
    state
}

fn usage(setup: &Setup, state: &mut State, used: u64) {
    update(
        setup,
        state,
        SESSION,
        SessionUpdate::Usage {
            context: Field::Value(ContextUse {
                used,
                size: 200_000,
            }),
            cost: Field::Keep,
        },
    );
}

fn footer_pending(setup: &Setup) -> State {
    let mut state = setup.state_with(|settings| {
        settings.footer.items = ["agent", "mode", "context"].map(str::to_owned).to_vec();
    });
    setup.connect(&mut state);
    setup.open(&mut state);
    update(
        setup,
        &mut state,
        SESSION,
        SessionUpdate::ConfigOptions(vec![ConfigOption {
            id: "mode".into(),
            name: "Mode".into(),
            description: None,
            category: Some("mode".into()),
            value: ConfigValue::Select {
                current: "default".into(),
                values: ["default", "plan"]
                    .iter()
                    .map(|id| SelectValue {
                        id: (*id).into(),
                        name: id[..1].to_uppercase() + &id[1..],
                        description: None,
                        group: None,
                    })
                    .collect(),
            },
        }]),
    );
    // The change of the mode waits for the answer of the agent.
    press(setup, &mut state, "shift+tab");
    // The value of the context is still pending, and a high value warns.
    usage(setup, &mut state, 180_000);
    state
}

fn footer_message(setup: &Setup) -> State {
    let mut state = setup.session();
    // The clipboard holds no image, so the paste shows a message.
    setup.send(
        &mut state,
        Event::ClipboardImage(ClipboardImageOutcome::NoImage),
    );
    state
}

fn quit_hint(setup: &Setup) -> State {
    let mut state = setup.session();
    setup.send(&mut state, Event::Key(Key::ctrl('c')));
    state
}

fn session_marks(setup: &Setup) -> State {
    let mut state = setup.session();
    for id in ["s2", "s3", "s4"] {
        open_other(setup, &mut state, id);
    }
    // One session works, one waits for the user, and one has unread items.
    update(
        setup,
        &mut state,
        "s2",
        SessionUpdate::State(StateReport {
            state: ReportedState::Running,
            stop_reason: None,
            background: None,
        }),
    );
    update(
        setup,
        &mut state,
        "s3",
        SessionUpdate::RequestWaiting(PendingRequest {
            id: "r1".into(),
            kind: RequestKind::Permission {
                details: None,
                tool_call: None,
                options: Vec::new(),
            },
        }),
    );
    for reported in [ReportedState::Running, ReportedState::Idle] {
        update(
            setup,
            &mut state,
            "s4",
            SessionUpdate::State(StateReport {
                state: reported,
                stop_reason: None,
                background: None,
            }),
        );
    }
    setup.send(
        &mut state,
        Event::Run(lott_core::action::action("session.list").expect("an action")),
    );
    state
}
