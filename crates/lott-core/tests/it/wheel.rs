//! A batch of wheel steps over a list or a dialog: it moves as the keys do,
//! and its work ends at the end of the list.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fmt::Debug;
use std::path::PathBuf;

use lott_core::action;
use lott_core::catalog::{
    Distribution, IndexLoad, RegistryAvailability, RegistryEntry, RegistryStatus, StartPlan,
};
use lott_core::model::{
    ConfigOption, ConfigValue, Field, LocalId, OptionKind, PendingRequest, PermissionOption,
    ReportedState, RequestKind, SelectValue, SessionEvent, SessionUpdate, StateReport,
    SubagentUpdate,
};
use lott_core::mouse::WheelView;
use lott_core::settings::AgentSettings;
use lott_core::{
    Abilities, AgentCommand, AgentEvent, AuthKind, AuthMethod, Event, Key, KeyCode, ProviderInfo,
    Settings, State, StoredSession,
};

/// The count of the rows of each list.
const ROWS: usize = 10;

fn press(state: &mut State, name: &str) {
    state.update(Event::Key(Key::parse(name).expect("a valid key name")));
}

fn typed(state: &mut State, text: &str) {
    for c in text.chars() {
        state.update(Event::Key(Key::plain(KeyCode::Char(c))));
    }
}

fn run(state: &mut State, id: &str) {
    state.update(Event::Run(action::action(id).expect("the action exists")));
}

fn update(state: &mut State, update: SessionUpdate) {
    state.update(Event::Agent(AgentEvent::Session(SessionEvent::Update {
        session: "s1".into(),
        time: None,
        update,
    })));
}

fn connect(state: &mut State, abilities: Abilities, auth_methods: Vec<AuthMethod>) {
    state.set_directory(PathBuf::from("/work"));
    state.update(Event::Agent(AgentEvent::Abilities {
        abilities,
        auth_methods,
    }));
    state.update(Event::Agent(AgentEvent::Connected {
        name: "Fake".into(),
    }));
}

fn resize(state: &mut State, columns: u16, rows: u16) {
    state.update(Event::Resize { columns, rows });
}

/// A state on a screen of 80 columns and 40 rows with the session `s1`.
fn opened_with(abilities: Abilities, auth: Vec<AuthMethod>, options: Vec<ConfigOption>) -> State {
    let mut state = State::default();
    resize(&mut state, 80, 40);
    connect(&mut state, abilities, auth);
    state.update(Event::Agent(AgentEvent::Session(SessionEvent::Started {
        local: LocalId(1),
        id: "s1".into(),
        cwd: PathBuf::from("/work"),
        additional_directories: Vec::new(),
        config_options: options,
    })));
    state
}

fn opened() -> State {
    opened_with(Abilities::default(), Vec::new(), Vec::new())
}

/// A batch of steps moves the list as three `down` or `up` keys for each step
/// do, and a batch of each count stops at the end.
fn assert_moves_as_the_keys<V: PartialEq + Debug>(
    make: impl Fn() -> State,
    view: WheelView,
    list: impl Fn(&State) -> V,
) {
    let mut keys = make();
    let mut wheel = make();
    let first = list(&wheel);
    for (up, steps, presses) in [
        (false, 2, 6),
        (false, usize::MAX, 60),
        (true, 1, 3),
        (true, usize::MAX, 60),
    ] {
        for _ in 0..presses {
            press(&mut keys, if up { "up" } else { "down" });
        }
        wheel.update(Event::WheelSteps { view, up, steps });
        assert_eq!(list(&wheel), list(&keys), "up {up}, {steps} steps");
    }
    assert_eq!(list(&wheel), first);
    wheel.update(Event::WheelSteps {
        view,
        up: false,
        steps: 1,
    });
    assert_ne!(list(&wheel), first, "the list moves");
}

#[test]
fn a_batch_of_wheel_steps_moves_the_palette() {
    let make = || {
        let mut state = opened();
        run(&mut state, "app.palette");
        state
    };
    assert_moves_as_the_keys(make, WheelView::List, State::palette);
}

#[test]
fn a_batch_of_wheel_steps_moves_the_help() {
    let make = || {
        let mut state = opened();
        run(&mut state, "app.help");
        state
    };
    assert_moves_as_the_keys(make, WheelView::List, State::help);
}

#[test]
fn a_batch_of_wheel_steps_moves_the_theme_picker() {
    let make = || {
        let mut state = opened();
        run(&mut state, "theme.pick");
        state
    };
    assert_moves_as_the_keys(make, WheelView::List, State::theme_picker);
}

#[test]
fn a_batch_of_wheel_steps_moves_the_history_search() {
    let make = || {
        let mut state = opened();
        for n in 0..ROWS {
            typed(&mut state, &format!("prompt {n}"));
            press(&mut state, "enter");
        }
        run(&mut state, "prompt.history_search");
        state
    };
    assert_moves_as_the_keys(make, WheelView::List, State::history_search);
}

#[test]
fn a_batch_of_wheel_steps_moves_the_queue() {
    let make = || {
        let mut state = opened();
        update(
            &mut state,
            SessionUpdate::State(StateReport {
                state: ReportedState::Running,
                stop_reason: None,
                background: None,
            }),
        );
        for n in 0..ROWS {
            typed(&mut state, &format!("prompt {n}"));
            press(&mut state, "enter");
        }
        run(&mut state, "queue.open");
        state
    };
    assert_moves_as_the_keys(make, WheelView::List, State::queue_view);
}

#[test]
fn a_batch_of_wheel_steps_moves_the_config_list() {
    let make = || {
        let options = (0..ROWS)
            .map(|n| ConfigOption {
                id: format!("option{n}"),
                name: format!("Option {n}"),
                description: None,
                category: None,
                value: ConfigValue::Boolean(false),
            })
            .collect();
        let mut state = opened_with(Abilities::default(), Vec::new(), options);
        run(&mut state, "session.config");
        state
    };
    assert_moves_as_the_keys(make, WheelView::List, State::config_list);
}

#[test]
fn a_batch_of_wheel_steps_moves_the_value_picker() {
    let make = || {
        let options = (0..ROWS)
            .map(|n| SelectValue {
                id: format!("value{n}"),
                name: format!("Value {n}"),
                description: None,
                group: None,
            })
            .collect();
        let option = ConfigOption {
            id: "choice".into(),
            name: "Choice".into(),
            description: None,
            category: None,
            value: ConfigValue::Select {
                current: "value0".into(),
                values: options,
            },
        };
        let mut state = opened_with(Abilities::default(), Vec::new(), vec![option]);
        run(&mut state, "session.config");
        press(&mut state, "enter");
        state
    };
    assert_moves_as_the_keys(make, WheelView::List, State::value_picker);
}

#[test]
fn a_batch_of_wheel_steps_moves_the_permission_dialog() {
    let make = || {
        let mut state = opened();
        let options = (0..ROWS)
            .map(|n| PermissionOption {
                id: format!("o{n}"),
                name: format!("Option {n}"),
                kind: OptionKind::AllowOnce,
            })
            .collect();
        update(
            &mut state,
            SessionUpdate::RequestWaiting(PendingRequest {
                id: "req".into(),
                kind: RequestKind::Permission {
                    details: None,
                    tool_call: None,
                    options,
                },
            }),
        );
        state
    };
    assert_moves_as_the_keys(make, WheelView::Dialog, State::permission_layout);
}

#[test]
fn a_batch_of_wheel_steps_moves_the_subagent_list() {
    let make = || {
        let mut state = opened();
        for n in 0..ROWS {
            update(
                &mut state,
                SessionUpdate::Subagent(Box::new(SubagentUpdate {
                    session: format!("child{n}").as_str().into(),
                    title: Field::Value(format!("Child {n}")),
                    ..SubagentUpdate::default()
                })),
            );
        }
        run(&mut state, "subagent.view");
        state
    };
    assert_moves_as_the_keys(make, WheelView::List, State::subagent_list);
}

#[test]
fn a_batch_of_wheel_steps_moves_the_session_list() {
    let make = || {
        let abilities = Abilities {
            list_sessions: true,
            ..Abilities::default()
        };
        let mut state = opened_with(abilities, Vec::new(), Vec::new());
        run(&mut state, "session.list");
        let sessions = (0..ROWS)
            .map(|n| StoredSession {
                id: format!("stored{n}").as_str().into(),
                cwd: PathBuf::from("/work"),
                title: Some(format!("Stored {n}")),
                updated_at: None,
            })
            .collect();
        state.update(Event::Agent(AgentEvent::SessionList {
            sessions,
            next_cursor: None,
        }));
        state
    };
    assert_moves_as_the_keys(make, WheelView::List, State::session_list);
}

fn login_method(id: usize, kind: AuthKind) -> AuthMethod {
    AuthMethod {
        id: format!("login{id}").as_str().into(),
        name: format!("Login {id}"),
        description: None,
        kind,
    }
}

#[test]
fn a_batch_of_wheel_steps_moves_the_login_view() {
    let make = || {
        let methods = (0..ROWS)
            .map(|n| login_method(n, AuthKind::Agent))
            .collect();
        let mut state = opened_with(Abilities::default(), methods, Vec::new());
        run(&mut state, "agent.login");
        state
    };
    assert_moves_as_the_keys(make, WheelView::List, State::login_view);
}

#[test]
fn a_batch_of_wheel_steps_moves_the_login_command_dialog() {
    let make = || {
        let env: BTreeMap<String, String> = (0..ROWS)
            .map(|n| (format!("NAME_{n}"), "value".to_owned()))
            .collect();
        let kind = AuthKind::Terminal {
            args: vec!["--login".to_owned()],
            env: env.into_iter().collect(),
        };
        let mut state = opened_with(
            Abilities::default(),
            vec![login_method(0, kind)],
            Vec::new(),
        );
        state.set_agent_command(AgentCommand {
            program: OsString::from("agent"),
            args: Vec::new(),
            env: BTreeMap::new(),
            protocol: Default::default(),
        });
        run(&mut state, "agent.login");
        press(&mut state, "enter");
        resize(&mut state, 40, 12);
        state
    };
    assert_moves_as_the_keys(make, WheelView::Dialog, State::login_confirm);
}

#[test]
fn a_batch_of_wheel_steps_moves_the_provider_sheet() {
    let make = || {
        let abilities = Abilities {
            providers: true,
            ..Abilities::default()
        };
        let mut state = opened_with(abilities, Vec::new(), Vec::new());
        run(&mut state, "providers.view");
        let providers = (0..ROWS)
            .map(|n| ProviderInfo {
                id: format!("provider{n}"),
                required: false,
                current: None,
            })
            .collect();
        state.update(Event::Agent(AgentEvent::ProviderList(providers)));
        state
    };
    assert_moves_as_the_keys(make, WheelView::List, State::provider_sheet);
}

#[test]
fn a_batch_of_wheel_steps_moves_the_agent_picker() {
    let make = || {
        let agents = (0..ROWS)
            .map(|n| {
                let agent = AgentSettings {
                    command: Some("agent".to_owned()),
                    ..AgentSettings::default()
                };
                (format!("agent{n}"), agent)
            })
            .collect();
        let settings = Settings {
            agents,
            ..Settings::default()
        };
        let mut state = State::new(settings, Vec::new());
        resize(&mut state, 80, 40);
        state.open_agent_picker();
        state
    };
    assert_moves_as_the_keys(make, WheelView::List, State::agent_picker);
}

#[test]
fn a_batch_of_wheel_steps_moves_the_consent() {
    let make = || {
        let mut state = State::new(Settings::default(), Vec::new());
        // A small screen cuts the lines of the consent.
        resize(&mut state, 40, 10);
        state.open_agent_picker();
        let entry = RegistryEntry {
            id: "auggie".into(),
            name: "Auggie CLI".into(),
            version: "0.37.0".into(),
            license: Some("proprietary".into()),
            availability: RegistryAvailability::Package,
            plan: Some(StartPlan {
                installed_command: None,
                kind: Distribution::Npx,
                command: AgentCommand {
                    program: "npx".into(),
                    // A long command wraps to more rows than the band shows.
                    args: (0..80).map(|n| format!("--option-{n}").into()).collect(),
                    env: BTreeMap::new(),
                    protocol: Default::default(),
                },
                package: Some("@augmentcode/auggie@0.37.0".into()),
                install: None,
            }),
            ..RegistryEntry::default()
        };
        state.update(Event::RegistryIndex(IndexLoad {
            entries: vec![entry],
            status: RegistryStatus::Idle,
            quarantine_available: true,
        }));
        press(&mut state, "enter");
        state
    };
    assert_moves_as_the_keys(make, WheelView::Dialog, State::consent_scroll);
}
