//! The state rules of the `session-config` capability, through the public interface.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::SystemTime;

use lott_core::action;
use lott_core::catalog::SelectedAgent;
use lott_core::model::{
    ConfigOption, ConfigValue, Item, LocalId, NoteKind, ReportedState, SelectGroup, SelectValue,
    SessionEvent, SessionUpdate, StateReport, SubagentUpdate,
};
use lott_core::settings::AgentSettings;
use lott_core::shell::Overlay;
use lott_core::{
    AgentEvent, AgentFailure, Event, FailureKind, Key, KeyCode, ModelCommand, OptionValue,
    ProcessEnd, Settings, State, ValuePickerRow,
};

fn key(name: &str) -> Event {
    Event::Key(Key::parse(name).expect("a valid key name"))
}

fn typed(state: &mut State, text: &str) {
    for c in text.chars() {
        let k = if c == ' ' {
            Key::plain(KeyCode::Space)
        } else {
            Key::plain(KeyCode::Char(c))
        };
        state.update(Event::Key(k));
    }
}

fn send_draft(state: &mut State, text: &str) {
    typed(state, text);
    state.update(key("enter"));
}

#[allow(dead_code)]
fn run(id: &str) -> Event {
    Event::Run(action::action(id).expect("the action exists"))
}

fn val(id: &str, name: &str) -> SelectValue {
    SelectValue {
        id: id.into(),
        name: name.into(),
        description: None,
        group: None,
    }
}

#[allow(dead_code)]
fn grouped_val(id: &str, name: &str, group_id: &str, group_name: &str) -> SelectValue {
    SelectValue {
        id: id.into(),
        name: name.into(),
        description: None,
        group: Some(SelectGroup {
            id: group_id.into(),
            name: group_name.into(),
        }),
    }
}

fn select_opt(
    id: &str,
    name: &str,
    category: Option<&str>,
    current: &str,
    values: Vec<SelectValue>,
) -> ConfigOption {
    ConfigOption {
        id: id.into(),
        name: name.into(),
        description: None,
        category: category.map(str::to_owned),
        value: ConfigValue::Select {
            current: current.into(),
            values,
        },
    }
}

fn bool_opt(id: &str, name: &str, category: Option<&str>, current: bool) -> ConfigOption {
    ConfigOption {
        id: id.into(),
        name: name.into(),
        description: None,
        category: category.map(str::to_owned),
        value: ConfigValue::Boolean(current),
    }
}

fn state_with_options(options: Vec<ConfigOption>) -> State {
    let mut state = State::default();
    state.set_directory(PathBuf::from("/work"));
    state.update(Event::Agent(AgentEvent::Connected {
        name: "Fake Agent".into(),
    }));
    state.take_commands();
    state.update(Event::Agent(AgentEvent::Session(SessionEvent::Started {
        local: LocalId(1),
        id: "s1".into(),
        cwd: PathBuf::from("/work"),
        additional_directories: Vec::new(),
        config_options: options,
    })));
    state
}

fn notes(state: &State, id: &str) -> Vec<(NoteKind, String)> {
    state
        .sessions()
        .get(&id.into())
        .expect("session exists")
        .timeline
        .items()
        .iter()
        .filter_map(|item| match item {
            Item::Note(note) => Some((note.kind, note.text.clone())),
            _ => None,
        })
        .collect()
}

fn mode_option(current: &str) -> ConfigOption {
    select_opt(
        "mode",
        "Mode",
        Some("mode"),
        current,
        vec![
            val("default", "Default"),
            val("plan", "Plan"),
            val("auto", "Auto"),
        ],
    )
}

fn model_option(current: &str) -> ConfigOption {
    select_opt(
        "model",
        "Model",
        Some("model"),
        current,
        vec![val("opus", "Opus"), val("haiku", "Haiku")],
    )
}

fn thought_option(current: &str) -> ConfigOption {
    select_opt(
        "effort",
        "Thought level",
        Some("thought_level"),
        current,
        vec![
            val("low", "low"),
            val("medium", "medium"),
            val("high", "high"),
        ],
    )
}

// Scenario: session-config > Mode cycle > Next mode
// Scenario: keymap > Default keys of the global context > Mode key
#[test]
fn mode_cycle_sends_the_next_mode() {
    let mut state = state_with_options(vec![mode_option("default")]);

    state.update(key("shift+tab"));

    assert_eq!(
        state.take_commands(),
        vec![ModelCommand::SetOption {
            session: "s1".into(),
            option: "mode".into(),
            value: OptionValue::Select("plan".into()),
        }]
    );
}

// Scenario: session-config > Mode cycle > Last mode goes to the first mode
#[test]
fn mode_cycle_wraps_from_the_last_mode_to_the_first() {
    let mut state = state_with_options(vec![mode_option("auto")]);

    state.update(key("shift+tab"));

    assert_eq!(
        state.take_commands(),
        vec![ModelCommand::SetOption {
            session: "s1".into(),
            option: "mode".into(),
            value: OptionValue::Select("default".into()),
        }]
    );
}

// Scenario: session-config > Mode cycle > Session with no mode option
#[test]
fn mode_cycle_without_mode_option_shows_footer_message() {
    let mut state = state_with_options(vec![model_option("opus")]);

    state.update(key("shift+tab"));

    assert!(state.take_commands().is_empty());
    assert_eq!(state.footer_message(), Some("The agent has no modes"));
}

// Scenario: session-config > Pending value > Two steps before the first response
#[test]
fn two_mode_steps_before_response_start_from_pending_value() {
    let mut state = state_with_options(vec![mode_option("default")]);

    state.update(key("shift+tab"));
    state.update(key("shift+tab"));

    assert_eq!(
        state.take_commands(),
        vec![
            ModelCommand::SetOption {
                session: "s1".into(),
                option: "mode".into(),
                value: OptionValue::Select("plan".into()),
            },
            ModelCommand::SetOption {
                session: "s1".into(),
                option: "mode".into(),
                value: OptionValue::Select("auto".into()),
            },
        ]
    );
}

// Scenario: session-config > Value by argument > Value by name
#[test]
fn slash_mode_with_argument_matches_value_by_name_case_insensitively() {
    let mut state = state_with_options(vec![select_opt(
        "mode",
        "Mode",
        Some("mode"),
        "default",
        vec![
            val("default", "Default"),
            val("acceptEdits", "Accept edits"),
        ],
    )]);

    send_draft(&mut state, "/mode accept edits");

    assert_eq!(
        state.take_commands(),
        vec![ModelCommand::SetOption {
            session: "s1".into(),
            option: "mode".into(),
            value: OptionValue::Select("acceptEdits".into()),
        }]
    );
}

// Scenario: session-config > Value by argument > Value by ID
#[test]
fn slash_model_with_argument_matches_value_by_id_case_insensitively() {
    let mut state = state_with_options(vec![model_option("haiku")]);

    send_draft(&mut state, "/model OPUS");

    assert_eq!(
        state.take_commands(),
        vec![ModelCommand::SetOption {
            session: "s1".into(),
            option: "model".into(),
            value: OptionValue::Select("opus".into()),
        }]
    );
}

// Scenario: session-config > Value by argument > Unknown value
#[test]
fn slash_model_with_unknown_value_shows_no_value_message() {
    let mut state = state_with_options(vec![model_option("opus")]);

    send_draft(&mut state, "/model gpt");

    assert!(state.take_commands().is_empty());
    assert_eq!(state.footer_message(), Some("No value gpt"));
}

// Scenario: session-config > Session with no option of a category > No model option
#[test]
fn alt_m_without_model_option_shows_reason_and_opens_no_picker() {
    let mut state = state_with_options(vec![mode_option("default")]);

    state.update(key("alt+m"));

    assert_eq!(state.views().overlay(), None);
    assert_eq!(
        state.footer_message(),
        Some("The agent has no model choice")
    );
}

// Scenario: session-config > Session with no option of a category > No thought level option
#[test]
fn alt_equals_without_thought_level_option_shows_reason() {
    let mut state = state_with_options(vec![mode_option("default")]);

    state.update(key("alt+="));

    assert!(state.take_commands().is_empty());
    assert_eq!(
        state.footer_message(),
        Some("The agent has no thought levels")
    );
}

// Scenario: session-config > Raise and lower the thought level > Raise the level
#[test]
fn thought_raise_sends_next_higher_level() {
    let mut state = state_with_options(vec![thought_option("low")]);

    state.update(key("alt+="));

    assert_eq!(
        state.take_commands(),
        vec![ModelCommand::SetOption {
            session: "s1".into(),
            option: "effort".into(),
            value: OptionValue::Select("medium".into()),
        }]
    );
}

// Scenario: session-config > Raise and lower the thought level > Lower the level
#[test]
fn thought_lower_sends_next_lower_level() {
    let mut state = state_with_options(vec![thought_option("high")]);

    state.update(key("alt+-"));

    assert_eq!(
        state.take_commands(),
        vec![ModelCommand::SetOption {
            session: "s1".into(),
            option: "effort".into(),
            value: OptionValue::Select("medium".into()),
        }]
    );
}

// Scenario: session-config > Ends of the thought levels > Highest level
#[test]
fn thought_raise_at_highest_level_shows_message_and_sends_nothing() {
    let mut state = state_with_options(vec![thought_option("high")]);

    state.update(key("alt+="));

    assert!(state.take_commands().is_empty());
    assert_eq!(state.footer_message(), Some("Highest thought level"));
}

// Scenario: session-config > Ends of the thought levels > Lowest level
#[test]
fn thought_lower_at_lowest_level_shows_message_and_sends_nothing() {
    let mut state = state_with_options(vec![thought_option("low")]);

    state.update(key("alt+-"));

    assert!(state.take_commands().is_empty());
    assert_eq!(state.footer_message(), Some("Lowest thought level"));
}

// Scenario: session-config > Boolean options > Boolean value by name
#[test]
fn slash_thinking_off_sets_boolean_option_to_false() {
    let mut state = state_with_options(vec![bool_opt(
        "thinking",
        "Thinking",
        Some("thought_level"),
        true,
    )]);

    send_draft(&mut state, "/thinking off");

    assert_eq!(
        state.take_commands(),
        vec![ModelCommand::SetOption {
            session: "s1".into(),
            option: "thinking".into(),
            value: OptionValue::Boolean(false),
        }]
    );
}

// Scenario: session-config > Note for a change by the agent > Agent leaves the plan mode
#[test]
fn agent_mode_change_writes_note() {
    let mut state = state_with_options(vec![mode_option("plan")]);

    state.update(Event::Agent(AgentEvent::Session(SessionEvent::Update {
        session: "s1".into(),
        time: Some(SystemTime::UNIX_EPOCH),
        update: SessionUpdate::ConfigOptions(vec![mode_option("default")]),
    })));

    assert_eq!(
        notes(&state, "s1"),
        vec![(NoteKind::Information, "Mode: Plan → Default".to_owned())]
    );
}

// Scenario: session-config > Note for a change by the agent > Agent changes the model
#[test]
fn agent_model_change_writes_note() {
    let mut state = state_with_options(vec![model_option("opus")]);

    state.update(Event::Agent(AgentEvent::Session(SessionEvent::Update {
        session: "s1".into(),
        time: Some(SystemTime::UNIX_EPOCH),
        update: SessionUpdate::ConfigOptions(vec![model_option("haiku")]),
    })));

    assert_eq!(
        notes(&state, "s1"),
        vec![(NoteKind::Information, "Model: Opus → Haiku".to_owned())]
    );
}

// Scenario: session-config > Note for a change by the agent > Agent changes the thought level
#[test]
fn agent_thought_level_change_writes_no_note() {
    let mut state = state_with_options(vec![thought_option("low")]);

    state.update(Event::Agent(AgentEvent::Session(SessionEvent::Update {
        session: "s1".into(),
        time: Some(SystemTime::UNIX_EPOCH),
        update: SessionUpdate::ConfigOptions(vec![thought_option("high")]),
    })));

    assert!(notes(&state, "s1").is_empty());
}

// Scenario: session-config > Change that the user asked for > First list of a session
#[test]
fn first_list_of_a_session_writes_no_note() {
    let state = state_with_options(vec![mode_option("default")]);
    assert!(notes(&state, "s1").is_empty());
}

// Scenario: session-config > Value that is not in the list > Cycle from an unknown value
#[test]
fn mode_cycle_from_unknown_current_value_sets_first_value() {
    let mut state = state_with_options(vec![select_opt(
        "mode",
        "Mode",
        Some("mode"),
        "x",
        vec![val("default", "Default"), val("plan", "Plan")],
    )]);

    state.update(key("shift+tab"));

    assert_eq!(
        state.take_commands(),
        vec![ModelCommand::SetOption {
            session: "s1".into(),
            option: "mode".into(),
            value: OptionValue::Select("default".into()),
        }]
    );
}

// Scenario: session-config > Set actions without a ready session > Reason table
#[test]
fn set_actions_without_ready_session_show_each_reason() {
    // No session is visible.
    let mut state = State::default();
    state.update(key("shift+tab"));
    assert!(state.take_commands().is_empty());
    assert_eq!(state.footer_message(), Some("There is no session"));

    // The visible session is a starting session.
    let mut state = State::default();
    state.set_directory(PathBuf::from("/work"));
    state.update(Event::Agent(AgentEvent::Connected {
        name: "Fake Agent".into(),
    }));
    state.take_commands();
    state.update(key("shift+tab"));
    assert!(state.take_commands().is_empty());
    assert_eq!(state.footer_message(), Some("The session is not ready"));

    // The visible session is disconnected.
    let mut state = state_with_options(vec![mode_option("default")]);
    state.update(Event::Agent(AgentEvent::Failed(AgentFailure {
        kind: FailureKind::Exit(ProcessEnd::Status(1)),
        error_output: Vec::new(),
    })));
    state.update(key("shift+tab"));
    assert!(state.take_commands().is_empty());
    assert_eq!(state.footer_message(), Some("The session is disconnected"));
}

// Scenario: session-config > Change at any time > Mode change in a turn
#[test]
fn mode_change_sends_immediately_while_a_turn_is_running() {
    let mut state = state_with_options(vec![mode_option("default")]);
    state.update(Event::Agent(AgentEvent::Session(SessionEvent::Update {
        session: "s1".into(),
        time: Some(SystemTime::UNIX_EPOCH),
        update: SessionUpdate::State(StateReport {
            state: ReportedState::Running,
            stop_reason: None,
            background: None,
        }),
    })));

    state.update(key("shift+tab"));

    assert_eq!(
        state.take_commands(),
        vec![ModelCommand::SetOption {
            session: "s1".into(),
            option: "mode".into(),
            value: OptionValue::Select("plan".into()),
        }]
    );
}

// Scenario: session-config > Session defaults > Defaults of a named agent
#[test]
fn session_defaults_apply_in_category_order_waiting_for_each_response() {
    let mut settings = Settings::default();
    let mut defaults = BTreeMap::new();
    defaults.insert("thought_level".into(), "high".into());
    defaults.insert("mode".into(), "plan".into());
    settings.agents.insert(
        "claude".into(),
        AgentSettings {
            command: Some("fake-agent".into()),
            session_defaults: defaults,
            ..AgentSettings::default()
        },
    );
    let mut state = State::new(settings, Vec::new());
    state.set_directory(PathBuf::from("/work"));
    state.set_selected_agent(SelectedAgent::Named {
        name: "claude".into(),
    });
    state.update(Event::Agent(AgentEvent::Connected {
        name: "Claude".into(),
    }));
    state.take_commands();

    state.update(Event::Agent(AgentEvent::Session(SessionEvent::Started {
        local: LocalId(1),
        id: "s1".into(),
        cwd: PathBuf::from("/work"),
        additional_directories: Vec::new(),
        config_options: vec![mode_option("default"), thought_option("low")],
    })));

    // Only the mode request goes first; thought_level waits for its response.
    assert_eq!(
        state.take_commands(),
        vec![ModelCommand::SetOption {
            session: "s1".into(),
            option: "mode".into(),
            value: OptionValue::Select("plan".into()),
        }]
    );
    assert!(state.visible().unwrap().is_starting());

    state.update(Event::Agent(AgentEvent::Session(SessionEvent::Update {
        session: "s1".into(),
        time: Some(SystemTime::UNIX_EPOCH),
        update: SessionUpdate::OptionSet {
            option: "mode".into(),
            value: OptionValue::Select("plan".into()),
            outcome: Ok(Some(vec![mode_option("plan"), thought_option("low")])),
        },
    })));

    assert_eq!(
        state.take_commands(),
        vec![ModelCommand::SetOption {
            session: "s1".into(),
            option: "effort".into(),
            value: OptionValue::Select("high".into()),
        }]
    );
    assert!(state.visible().unwrap().is_starting());

    state.update(Event::Agent(AgentEvent::Session(SessionEvent::Update {
        session: "s1".into(),
        time: Some(SystemTime::UNIX_EPOCH),
        update: SessionUpdate::OptionSet {
            option: "effort".into(),
            value: OptionValue::Select("high".into()),
            outcome: Ok(Some(vec![mode_option("plan"), thought_option("high")])),
        },
    })));

    assert!(!state.visible().unwrap().is_starting());
    assert!(state.take_commands().is_empty());
}

// Scenario: session-config > Options by category > Two options of the category mode
#[test]
fn two_mode_options_use_the_first_for_shift_tab_and_show_both_in_config_list() {
    let mut state = state_with_options(vec![
        select_opt(
            "mode",
            "Mode",
            Some("mode"),
            "default",
            vec![val("default", "Default"), val("plan", "Plan")],
        ),
        select_opt(
            "sandbox",
            "Sandbox",
            Some("mode"),
            "ro",
            vec![val("ro", "Read only"), val("rw", "Write")],
        ),
    ]);

    state.update(key("shift+tab"));

    assert_eq!(
        state.take_commands(),
        vec![ModelCommand::SetOption {
            session: "s1".into(),
            option: "mode".into(),
            value: OptionValue::Select("plan".into()),
        }]
    );
    state.update(run("session.config"));
    let ids: Vec<String> = state
        .config_list()
        .unwrap()
        .rows
        .into_iter()
        .map(|r| r.id)
        .collect();
    assert_eq!(ids, vec!["mode", "sandbox"]);
}

// Scenario: session-config > Options by category > Option with an unknown category
#[test]
fn unknown_category_option_is_absent_from_footer_and_shown_in_config_list() {
    let mut state = state_with_options(vec![select_opt(
        "speed",
        "Speed",
        Some("_speed"),
        "fast",
        vec![val("fast", "Fast"), val("slow", "Slow")],
    )]);

    assert_eq!(state.footer_option("mode"), None);
    assert_eq!(state.footer_option("model"), None);
    assert_eq!(state.footer_option("thought_level"), None);

    state.update(run("session.config"));
    let ids: Vec<String> = state
        .config_list()
        .unwrap()
        .rows
        .into_iter()
        .map(|r| r.id)
        .collect();
    assert_eq!(ids, vec!["speed"]);
}

// Scenario: session-config > Keys of a value picker > Select a value
#[test]
fn value_picker_enter_sends_selected_value_and_closes_picker() {
    let mut state = state_with_options(vec![model_option("haiku")]);
    state.update(key("alt+m"));
    assert_eq!(state.views().overlay(), Some(Overlay::ValuePicker));

    // Selection started on Haiku (index 1); move up to Opus (index 0).
    state.update(key("up"));
    state.update(key("enter"));

    assert_eq!(
        state.take_commands(),
        vec![ModelCommand::SetOption {
            session: "s1".into(),
            option: "model".into(),
            value: OptionValue::Select("opus".into()),
        }]
    );
    assert_eq!(state.views().overlay(), None);
}

// Scenario: session-config > Keys of a value picker > Filter the values
#[test]
fn value_picker_filters_rows_case_insensitively_by_name_and_id() {
    let mut state = state_with_options(vec![model_option("opus")]);
    state.update(key("alt+m"));

    typed(&mut state, "hai");

    let picker = state.value_picker().unwrap();
    let names: Vec<&str> = picker
        .rows
        .iter()
        .filter_map(|r| match r {
            ValuePickerRow::Value { name, .. } => Some(name.as_str()),
            ValuePickerRow::Heading(_) => None,
        })
        .collect();
    assert_eq!(names, vec!["Haiku"]);
}

// Scenario: session-config > Keys of a value picker > Escape
#[test]
fn value_picker_escape_closes_without_sending() {
    let mut state = state_with_options(vec![model_option("opus")]);
    state.update(key("alt+m"));
    state.update(key("down"));

    state.update(key("esc"));

    assert_eq!(state.views().overlay(), None);
    assert!(state.take_commands().is_empty());
}

// Scenario: session-config > Thought level in the model picker > Change the level in the picker
#[test]
fn right_in_model_picker_raises_thought_level_and_keeps_picker_open() {
    let mut state = state_with_options(vec![model_option("opus"), thought_option("medium")]);
    state.update(key("alt+m"));

    state.update(key("right"));

    assert_eq!(
        state.take_commands(),
        vec![ModelCommand::SetOption {
            session: "s1".into(),
            option: "effort".into(),
            value: OptionValue::Select("high".into()),
        }]
    );
    assert_eq!(state.views().overlay(), Some(Overlay::ValuePicker));

    state.update(Event::Agent(AgentEvent::Session(SessionEvent::Update {
        session: "s1".into(),
        time: Some(SystemTime::UNIX_EPOCH),
        update: SessionUpdate::OptionSet {
            option: "effort".into(),
            value: OptionValue::Select("high".into()),
            outcome: Ok(Some(vec![model_option("opus"), thought_option("high")])),
        },
    })));
    let picker = state.value_picker().unwrap();
    assert!(picker.rows.iter().any(|row| matches!(
        row,
        ValuePickerRow::Value {
            name,
            thought_level: Some(level),
            is_current: true,
            ..
        } if name == "Opus" && level == "high"
    )));
}

// Scenario: session-config > Thought level in the model picker > Model with no thought level
#[test]
fn left_in_model_picker_without_thought_level_sends_nothing_and_shows_no_message() {
    let mut state = state_with_options(vec![model_option("opus")]);
    state.update(key("alt+m"));

    state.update(key("left"));

    assert!(state.take_commands().is_empty());
    assert_eq!(state.footer_message(), None);
    assert_eq!(state.views().overlay(), Some(Overlay::ValuePicker));
}

// Scenario: session-config > Change a value in the config list > Select option
#[test]
fn config_list_enter_on_select_option_opens_picker_and_returns_to_config_list() {
    let mut state = state_with_options(vec![model_option("opus")]);
    state.update(run("session.config"));

    state.update(key("enter"));
    assert_eq!(state.views().overlay(), Some(Overlay::ValuePicker));

    state.update(key("down"));
    state.update(key("enter"));

    assert_eq!(
        state.take_commands(),
        vec![ModelCommand::SetOption {
            session: "s1".into(),
            option: "model".into(),
            value: OptionValue::Select("haiku".into()),
        }]
    );
    assert_eq!(state.views().overlay(), Some(Overlay::ConfigList));
}

// Scenario: session-config > Options of a child session > Mode key in a child view
#[test]
fn mode_key_in_child_view_sends_nothing_and_shows_subagent_reason() {
    let mut state = state_with_options(vec![mode_option("default")]);
    state.update(Event::Agent(AgentEvent::Session(SessionEvent::Update {
        session: "s1".into(),
        time: Some(SystemTime::UNIX_EPOCH),
        update: SessionUpdate::Subagent(Box::new(SubagentUpdate {
            session: "c1".into(),
            ..SubagentUpdate::default()
        })),
    })));
    state.set_child_view(Some("c1".into()));

    state.update(key("shift+tab"));

    assert!(state.take_commands().is_empty());
    assert_eq!(
        state.footer_message(),
        Some("A subagent has its own settings")
    );
}

fn state_with_defaults(defaults: &[(&str, &str)], options: Vec<ConfigOption>) -> State {
    let mut settings = Settings::default();
    let map: BTreeMap<String, String> = defaults
        .iter()
        .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
        .collect();
    settings.agents.insert(
        "claude".into(),
        AgentSettings {
            command: Some("fake-agent".into()),
            session_defaults: map,
            ..AgentSettings::default()
        },
    );
    let mut state = State::new(settings, Vec::new());
    state.set_directory(PathBuf::from("/work"));
    state.set_selected_agent(SelectedAgent::Named {
        name: "claude".into(),
    });
    state.update(Event::Agent(AgentEvent::Connected {
        name: "Claude".into(),
    }));
    state.take_commands();
    state.update(Event::Agent(AgentEvent::Session(SessionEvent::Started {
        local: LocalId(1),
        id: "s1".into(),
        cwd: PathBuf::from("/work"),
        additional_directories: Vec::new(),
        config_options: options,
    })));
    state
}

// Scenario: session-config > One entry of the session defaults > Value is current
#[test]
fn session_default_matching_current_value_sends_no_set_request() {
    let mut state = state_with_defaults(&[("mode", "plan")], vec![mode_option("plan")]);

    assert!(state.take_commands().is_empty());
    assert!(!state.visible().unwrap().is_starting());
    assert!(notes(&state, "s1").is_empty());
}

// Scenario: session-config > One entry of the session defaults > Value that the agent does not have
#[test]
fn session_default_with_unknown_value_writes_warning_note() {
    let mut state = state_with_defaults(&[("model", "gpt")], vec![model_option("opus")]);

    assert!(state.take_commands().is_empty());
    assert_eq!(
        notes(&state, "s1"),
        vec![(NoteKind::Warning, "No model value gpt".to_owned())]
    );
}

// Scenario: session-config > One entry of the session defaults > Category that the agent does not have
#[test]
fn session_default_with_missing_category_writes_warning_note() {
    let mut state = state_with_defaults(&[("thought_level", "high")], vec![mode_option("default")]);

    assert!(state.take_commands().is_empty());
    assert_eq!(
        notes(&state, "s1"),
        vec![(NoteKind::Warning, "No thought_level value high".to_owned())]
    );
}

// Scenario: session-config > One entry of the session defaults > Agent refuses a default
#[test]
fn session_default_error_writes_error_note_and_continues_to_next_entry() {
    let mut state = state_with_defaults(
        &[("mode", "plan"), ("model", "haiku")],
        vec![mode_option("default"), model_option("opus")],
    );
    assert_eq!(
        state.take_commands(),
        vec![ModelCommand::SetOption {
            session: "s1".into(),
            option: "mode".into(),
            value: OptionValue::Select("plan".into()),
        }]
    );

    state.update(Event::Agent(AgentEvent::Session(SessionEvent::Update {
        session: "s1".into(),
        time: Some(SystemTime::UNIX_EPOCH),
        update: SessionUpdate::OptionSet {
            option: "mode".into(),
            value: OptionValue::Select("plan".into()),
            outcome: Err("Error -32602: not now".into()),
        },
    })));

    assert_eq!(
        notes(&state, "s1"),
        vec![(NoteKind::Error, "Error -32602: not now".to_owned())]
    );
    assert_eq!(
        state.take_commands(),
        vec![ModelCommand::SetOption {
            session: "s1".into(),
            option: "model".into(),
            value: OptionValue::Select("haiku".into()),
        }]
    );
}

// Scenario: session-config > Session defaults before the first prompt > Prompt while the defaults apply
#[test]
fn prompt_submitted_while_defaults_apply_waits_for_the_last_default_response() {
    let mut state = state_with_defaults(&[("mode", "plan")], vec![mode_option("default")]);
    let _default_cmd = state.take_commands();
    assert!(state.visible().unwrap().is_starting());

    send_draft(&mut state, "hello");
    assert!(
        state.take_commands().is_empty(),
        "no session/prompt before the default response"
    );

    state.update(Event::Agent(AgentEvent::Session(SessionEvent::Update {
        session: "s1".into(),
        time: Some(SystemTime::UNIX_EPOCH),
        update: SessionUpdate::OptionSet {
            option: "mode".into(),
            value: OptionValue::Select("plan".into()),
            outcome: Ok(Some(vec![mode_option("plan")])),
        },
    })));

    let commands = state.take_commands();
    assert!(
        matches!(
            commands.as_slice(),
            [ModelCommand::Prompt { session, content, .. }]
                if session.0 == "s1"
                    && content == &[lott_core::model::ContentBlock::Text("hello".into())]
        ),
        "prompt sent after default response: {commands:?}"
    );
}

// Scenario: session-config > Session defaults before the first prompt > No note for a default
#[test]
fn session_defaults_change_writes_no_mode_change_note() {
    let mut state = state_with_defaults(&[("mode", "plan")], vec![mode_option("default")]);
    state.take_commands();

    state.update(Event::Agent(AgentEvent::Session(SessionEvent::Update {
        session: "s1".into(),
        time: Some(SystemTime::UNIX_EPOCH),
        update: SessionUpdate::OptionSet {
            option: "mode".into(),
            value: OptionValue::Select("plan".into()),
            outcome: Ok(Some(vec![mode_option("plan")])),
        },
    })));

    assert!(notes(&state, "s1").is_empty());
}
