//! The view rules of the `session-config` capability, on a backend in memory.

use std::path::PathBuf;
use std::time::SystemTime;

use lott_core::action;
use lott_core::model::{
    ConfigOption, ConfigValue, LocalId, SelectGroup, SelectValue, SessionEvent, SessionUpdate,
    SubagentUpdate,
};
use lott_core::{AgentEvent, Event, Key, KeyCode, OptionValue, Settings, State};
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::style::Modifier;

fn render(state: &State, columns: u16, rows: u16) -> ratatui::buffer::Buffer {
    let mut terminal = Terminal::new(TestBackend::new(columns, rows)).unwrap();
    terminal
        .draw(|frame| lott_tui::view(state, frame))
        .expect("the screen draws");
    terminal.backend().buffer().clone()
}

fn lines(state: &State, columns: u16, rows: u16) -> Vec<String> {
    let buffer = render(state, columns, rows);
    (0..rows)
        .map(|y| {
            (0..columns)
                .map(|x| buffer[(x, y)].symbol())
                .collect::<String>()
                .trim_end()
                .to_owned()
        })
        .collect()
}

fn footer(state: &State, columns: u16) -> String {
    lines(state, columns, 16).pop().unwrap()
}

fn key(name: &str) -> Event {
    Event::Key(Key::parse(name).expect("valid key name"))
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

fn run(id: &str) -> Event {
    Event::Run(action::action(id).expect("action exists"))
}

fn val(
    id: &str,
    name: &str,
    description: Option<&str>,
    group: Option<(&str, &str)>,
) -> SelectValue {
    SelectValue {
        id: id.into(),
        name: name.into(),
        description: description.map(str::to_owned),
        group: group.map(|(gid, gname)| SelectGroup {
            id: gid.into(),
            name: gname.into(),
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

fn state_with(settings: Settings, options: Vec<ConfigOption>) -> State {
    let mut state = State::new(settings, Vec::new());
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

fn has_modifier(buffer: &ratatui::buffer::Buffer, text: &str, modifier: Modifier) -> bool {
    let area = buffer.area();
    for y in 0..area.height {
        let row: String = (0..area.width).map(|x| buffer[(x, y)].symbol()).collect();
        if let Some(byte_idx) = row.find(text) {
            let col = row[..byte_idx].chars().count();
            let len = text.chars().count();
            return (0..len).all(|offset| {
                let x = u16::try_from(col + offset).unwrap();
                buffer[(x, y)].modifier.contains(modifier)
            });
        }
    }
    false
}

// Scenario: session-config > Source of the options > Agent gives neither
#[test]
fn config_list_shows_no_options_message_when_agent_gives_neither() {
    let mut state = state_with(Settings::default(), Vec::new());

    state.update(run("session.config"));
    let screen = lines(&state, 80, 16).join("\n");

    assert!(screen.contains("The agent has no options"), "{screen}");
}

// Scenario: session-config > Value pickers > Model picker
#[test]
fn model_picker_shows_values_in_order_with_check_and_selection_on_current() {
    let mut state = state_with(
        Settings::default(),
        vec![select_opt(
            "model",
            "Model",
            Some("model"),
            "haiku",
            vec![
                val("opus", "Opus", None, None),
                val("haiku", "Haiku", None, None),
            ],
        )],
    );

    state.update(key("alt+m"));
    let buffer = render(&state, 80, 16);
    let rows = lines(&state, 80, 16);
    let opus_y = rows
        .iter()
        .position(|r| r.contains("Opus"))
        .expect("Opus row");
    let haiku_y = rows
        .iter()
        .position(|r| r.contains("Haiku"))
        .expect("Haiku row");

    assert!(opus_y < haiku_y, "Opus comes before Haiku");
    assert!(rows[haiku_y].contains("✓  Haiku"), "{}", rows[haiku_y]);
    assert!(rows[haiku_y].starts_with('▌'), "{}", rows[haiku_y]);
    assert!(has_modifier(&buffer, "Haiku", Modifier::REVERSED));
}

// Scenario: session-config > Value pickers > Picker with groups
#[test]
fn picker_with_groups_shows_headings_before_each_group() {
    let mut state = state_with(
        Settings::default(),
        vec![select_opt(
            "mode",
            "Mode",
            Some("mode"),
            "read-only",
            vec![
                val("read-only", "Read only", None, Some(("sandbox", "Sandbox"))),
                val(
                    "workspace-write",
                    "Workspace write",
                    None,
                    Some(("sandbox", "Sandbox")),
                ),
                val("strict", "Strict", None, Some(("profiles", "Profiles"))),
            ],
        )],
    );

    send_draft(&mut state, "/mode");
    let rows = lines(&state, 80, 16);
    let sandbox_y = rows.iter().position(|r| r.contains("Sandbox")).unwrap();
    let ro_y = rows.iter().position(|r| r.contains("Read only")).unwrap();
    let ww_y = rows
        .iter()
        .position(|r| r.contains("Workspace write"))
        .unwrap();
    let profiles_y = rows.iter().position(|r| r.contains("Profiles")).unwrap();
    let strict_y = rows.iter().position(|r| r.contains("Strict")).unwrap();

    assert!(sandbox_y < ro_y && ro_y < ww_y && ww_y < profiles_y && profiles_y < strict_y);
}

// Scenario: session-config > Thought level in the model picker > Level on the row of the current model
#[test]
fn model_picker_shows_current_thought_level_on_current_model_row() {
    let mut state = state_with(
        Settings::default(),
        vec![
            select_opt(
                "model",
                "Model",
                Some("model"),
                "opus",
                vec![
                    val("opus", "Opus", None, None),
                    val("haiku", "Haiku", None, None),
                ],
            ),
            select_opt(
                "effort",
                "Thought level",
                Some("thought_level"),
                "medium",
                vec![
                    val("low", "low", None, None),
                    val("medium", "medium", None, None),
                    val("high", "high", None, None),
                ],
            ),
        ],
    );

    state.update(key("alt+m"));
    let screen = lines(&state, 80, 16).join("\n");

    assert!(screen.contains("Opus · medium"), "{screen}");
}

// Scenario: session-config > Config list > Options in the order of the agent
#[test]
fn config_list_shows_options_and_values_in_agent_order() {
    let mut state = state_with(
        Settings::default(),
        vec![
            select_opt(
                "model",
                "Model",
                Some("model"),
                "opus",
                vec![val("opus", "Opus", None, None)],
            ),
            ConfigOption {
                id: "fast".into(),
                name: "Fast mode".into(),
                description: None,
                category: None,
                value: ConfigValue::Boolean(false),
            },
            select_opt(
                "mode",
                "Mode",
                Some("mode"),
                "plan",
                vec![val("plan", "Plan", None, None)],
            ),
        ],
    );

    state.update(run("session.config"));
    let rows = lines(&state, 80, 16);
    let model_y = rows
        .iter()
        .position(|r| r.contains("Model") && r.contains("Opus"))
        .expect("Model row");
    let fast_y = rows
        .iter()
        .position(|r| r.contains("Fast mode") && r.contains("off"))
        .expect("Fast mode row");
    let mode_y = rows
        .iter()
        .position(|r| r.contains("Mode") && r.contains("Plan"))
        .expect("Mode row");

    assert!(model_y < fast_y && fast_y < mode_y);
}

// Scenario: session-config > Config list > Option of an unknown type
#[test]
fn config_list_hides_options_of_unknown_type() {
    let mut state = state_with(
        Settings::default(),
        vec![
            ConfigOption {
                id: "budget".into(),
                name: "Budget".into(),
                description: None,
                category: None,
                value: ConfigValue::Unknown {
                    type_name: "number".into(),
                },
            },
            select_opt(
                "model",
                "Model",
                Some("model"),
                "opus",
                vec![val("opus", "Opus", None, None)],
            ),
        ],
    );

    state.update(run("session.config"));
    let screen = lines(&state, 80, 16).join("\n");

    assert!(!screen.contains("Budget"), "{screen}");
    assert!(screen.contains("Model"), "{screen}");
}

// Scenario: session-config > Value that is not in the list > Current value outside the list
#[test]
fn unknown_current_value_shows_raw_id_in_footer_and_no_check_in_picker() {
    let mut state = state_with(
        Settings::default(),
        vec![select_opt(
            "model",
            "Model",
            Some("model"),
            "custom-1",
            vec![
                val("opus", "Opus", None, None),
                val("haiku", "Haiku", None, None),
            ],
        )],
    );

    assert!(footer(&state, 100).contains("custom-1"));

    state.update(key("alt+m"));
    let screen = lines(&state, 80, 16).join("\n");
    assert!(!screen.contains('✓'), "{screen}");
}

// Scenario: session-config > Descriptions > Description with Markdown
#[test]
fn description_with_markdown_renders_on_one_line_with_bold() {
    let mut state = state_with(
        Settings::default(),
        vec![select_opt(
            "model",
            "Model",
            Some("model"),
            "opus",
            vec![
                val("opus", "Opus", None, None),
                val("haiku", "Haiku", Some("Uses **more**\ntokens"), None),
            ],
        )],
    );

    state.update(key("alt+m"));
    let buffer = render(&state, 80, 16);
    let screen = lines(&state, 80, 16).join("\n");

    assert!(screen.contains("Uses more tokens"), "{screen}");
    assert!(!screen.contains("**more**"), "{screen}");
    assert!(has_modifier(&buffer, "more", Modifier::BOLD));
}

// Scenario: session-config > Descriptions > Value with no description
#[test]
fn value_with_no_description_shows_only_the_name() {
    let mut state = state_with(
        Settings::default(),
        vec![select_opt(
            "model",
            "Model",
            Some("model"),
            "opus",
            vec![
                val("opus", "Opus", Some("Big"), None),
                val("haiku", "Haiku", None, None),
            ],
        )],
    );

    state.update(key("alt+m"));
    let rows = lines(&state, 80, 16);
    let haiku_row = rows
        .iter()
        .find(|r| r.contains("Haiku"))
        .expect("Haiku row");
    // Strip box borders to inspect the inner text of the row.
    let inner = haiku_row
        .trim_start_matches('│')
        .trim_end_matches('│')
        .trim();

    assert_eq!(inner, "Haiku");
}

// Scenario: status-line > Pending value > Mode change is pending
// Scenario: status-line > Pending value > Agent answers
// Scenario: status-line > Pending value > Agent refuses
#[test]
fn footer_shows_pending_value_dim_then_normal_after_response_or_error() {
    let mode = |current: &str| {
        select_opt(
            "mode",
            "Mode",
            Some("mode"),
            current,
            vec![
                val("default", "Default", None, None),
                val("plan", "Plan", None, None),
            ],
        )
    };
    let mut state = state_with(Settings::default(), vec![mode("default")]);

    state.update(key("shift+tab"));
    let pending_buf = render(&state, 100, 16);
    assert!(footer(&state, 100).contains("Plan"));
    assert!(has_modifier(&pending_buf, "Plan", Modifier::DIM));

    // Agent answers with Plan.
    state.update(Event::Agent(AgentEvent::Session(SessionEvent::Update {
        session: "s1".into(),
        time: Some(SystemTime::UNIX_EPOCH),
        update: SessionUpdate::OptionSet {
            option: "mode".into(),
            value: OptionValue::Select("plan".into()),
            outcome: Ok(Some(vec![mode("plan")])),
        },
    })));
    let settled_buf = render(&state, 100, 16);
    assert!(footer(&state, 100).contains("Plan"));
    assert!(!has_modifier(&settled_buf, "Plan", Modifier::DIM));

    // Next step refused: returns to Plan, not dim.
    state.update(key("shift+tab"));
    let pending_default = render(&state, 100, 16);
    assert!(has_modifier(&pending_default, "Default", Modifier::DIM));

    state.update(Event::Agent(AgentEvent::Session(SessionEvent::Update {
        session: "s1".into(),
        time: Some(SystemTime::UNIX_EPOCH),
        update: SessionUpdate::OptionSet {
            option: "mode".into(),
            value: OptionValue::Select("default".into()),
            outcome: Err("Error -32602: unknown value".into()),
        },
    })));
    let error_buf = render(&state, 100, 16);
    assert!(footer(&state, 100).contains("Plan"));
    assert!(!has_modifier(&error_buf, "Plan", Modifier::DIM));
}

// Scenario: session-config > Options of a child session > Config list of a child
#[test]
fn config_list_of_a_child_view_shows_child_options_and_enter_opens_no_picker() {
    let mut state = state_with(
        Settings::default(),
        vec![select_opt(
            "model",
            "Model",
            Some("model"),
            "opus",
            vec![val("opus", "Opus", None, None)],
        )],
    );
    state.update(Event::Agent(AgentEvent::Session(SessionEvent::Update {
        session: "s1".into(),
        time: Some(SystemTime::UNIX_EPOCH),
        update: SessionUpdate::Subagent(Box::new(SubagentUpdate {
            session: "c1".into(),
            ..SubagentUpdate::default()
        })),
    })));
    state.update(Event::Agent(AgentEvent::Session(SessionEvent::Update {
        session: "c1".into(),
        time: Some(SystemTime::UNIX_EPOCH),
        update: SessionUpdate::ConfigOptions(vec![select_opt(
            "model",
            "Model",
            Some("model"),
            "haiku",
            vec![
                val("haiku", "Haiku", None, None),
                val("opus", "Opus", None, None),
            ],
        )]),
    })));
    state.set_child_view(Some("c1".into()));

    state.update(run("session.config"));
    state.update(key("enter"));

    let screen = lines(&state, 80, 16).join("\n");
    assert!(
        screen.contains("Model") && screen.contains("Haiku"),
        "{screen}"
    );
    assert_eq!(state.value_picker(), None);
}
