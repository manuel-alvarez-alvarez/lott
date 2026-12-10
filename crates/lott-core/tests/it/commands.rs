//! The state rules of the `commands` capability: the palette, the slash list,
//! the agent commands and the help, through the public interface.
//!
//! The prompt that `lott` sends is the draft that `prompt.submit` hands over
//! (`State::take_submitted`). The task of `prompt-turn` sends it.

use std::collections::BTreeMap;
use std::path::PathBuf;

use lott_core::action;
use lott_core::model::{AdvertisedCommand, SessionEvent, SessionUpdate, SubagentUpdate};
use lott_core::settings::KeyEntries;
use lott_core::shell::{Focus, Overlay};
use lott_core::{Abilities, AgentEvent, Event, Key, ModelCommand, Settings, State};

fn key(name: &str) -> Event {
    Event::Key(Key::parse(name).expect("a valid key name"))
}

fn press(state: &mut State, names: &[&str]) {
    for name in names {
        state.update(key(name));
    }
}

fn typed(state: &mut State, text: &str) {
    for c in text.chars() {
        let name = if c == ' ' {
            "space".to_owned()
        } else {
            c.to_string()
        };
        state.update(key(&name));
    }
}

fn run(id: &str) -> Event {
    Event::Run(action::action(id).expect("the action exists"))
}

fn command(name: &str, hint: Option<&str>) -> AdvertisedCommand {
    AdvertisedCommand {
        name: name.to_owned(),
        description: format!("Run {name}"),
        hint: hint.map(str::to_owned),
        skill: false,
    }
}

fn commands_event(session: &str, commands: Vec<AdvertisedCommand>) -> Event {
    Event::Agent(AgentEvent::Session(SessionEvent::Update {
        session: session.into(),
        time: None,
        update: SessionUpdate::Commands(commands),
    }))
}

/// A state with a visible session `s1` of the agent `Fake Agent`.
fn state_with(commands: Vec<AdvertisedCommand>) -> State {
    state_configured(Settings::default(), Abilities::default(), commands)
}

fn state_configured(
    settings: Settings,
    abilities: Abilities,
    commands: Vec<AdvertisedCommand>,
) -> State {
    let mut state = State::new(settings, Vec::new());
    state.set_directory(PathBuf::from("/work"));
    state.update(Event::Agent(AgentEvent::Connected {
        name: "Fake Agent".into(),
    }));
    state.update(Event::Agent(AgentEvent::Abilities {
        abilities,
        auth_methods: Vec::new(),
    }));
    state.take_commands();
    state.update(Event::Agent(AgentEvent::Session(SessionEvent::Opened {
        id: "s1".into(),
        cwd: PathBuf::from("/work"),
        additional_directories: Vec::new(),
    })));
    state.update(commands_event("s1", commands));
    state
}

fn slash_names(state: &State) -> Vec<String> {
    state
        .slash_list()
        .map(|list| list.rows.iter().map(|row| row.name.clone()).collect())
        .unwrap_or_default()
}

fn palette_ids(state: &State) -> Vec<&'static str> {
    state
        .palette()
        .map(|view| view.rows.iter().map(|row| row.action.id).collect())
        .unwrap_or_default()
}

fn select_palette_row(state: &mut State, id: &str) {
    for _ in 0..200 {
        let view = state.palette().expect("the palette is open");
        if view.rows[view.selected].action.id == id {
            return;
        }
        press(state, &["down"]);
    }
    panic!("no row {id}");
}

/// The table of the client commands: action and slash name, from the spec.
const SLASH_NAMES: &[(&str, &str)] = &[
    ("app.quit", "/quit"),
    ("app.help", "/help"),
    ("app.status", "/status"),
    ("app.protocol_log", "/log"),
    ("config.reload", "/reload"),
    ("theme.pick", "/theme"),
    ("agent.login", "/login"),
    ("agent.logout", "/logout"),
    ("agent.restart", "/restart"),
    ("session.new", "/new"),
    ("session.list", "/sessions"),
    ("session.close", "/close"),
    ("session.fork", "/fork"),
    ("providers.view", "/providers"),
    ("session.rename", "/rename"),
    ("session.config", "/config"),
    ("session.mode", "/mode"),
    ("session.model", "/model"),
    ("session.thought_level", "/thinking"),
    ("prompt.editor", "/editor"),
    ("queue.open", "/queue"),
    ("transcript.view", "/transcript"),
    ("transcript.find", "/find"),
    ("transcript.copy_last", "/copy"),
    ("transcript.export", "/export"),
    ("plan.view", "/plan"),
    ("diff.review", "/diff"),
    ("subagent.view", "/subagents"),
];

// Scenario: commands > Client commands > Client command table
#[test]
fn the_palette_and_the_slash_list_have_each_client_command() {
    let mut state = state_with(Vec::new());
    press(&mut state, &["ctrl+p"]);
    let ids = palette_ids(&state);
    // The palette lists the actions in the order of the group table.
    let areas: [&[&str]; 5] = [
        &["prompt", "edit", "queue", "mention", "popup"],
        &["transcript", "view", "plan", "diff", "review"],
        &["session", "sessions", "subagent"],
        &["list", "confirm", "permission", "form"],
        &["app", "config", "theme", "agent", "providers"],
    ];
    let expected: Vec<&str> = areas
        .iter()
        .flat_map(|group| {
            action::actions()
                .iter()
                .filter(|a| a.command)
                .filter(|a| group.contains(&a.id.split('.').next().unwrap()))
                .map(|a| a.id)
        })
        .collect();
    assert_eq!(ids, expected);
    assert_eq!(ids.len(), 55);
    let detail_toggle = action::actions()
        .iter()
        .find(|a| a.id == "transcript.detail_toggle")
        .expect("the detail toggle");
    assert_eq!(detail_toggle.description, "Change to the next detail level");
    press(&mut state, &["esc"]);
    typed(&mut state, "/");
    let names = slash_names(&state);
    for (_, slash) in SLASH_NAMES {
        assert!(names.contains(&(*slash).to_owned()), "{slash}");
    }
}

// Scenario: commands > Slash list > Slash at the start of the draft
#[test]
fn the_slash_list_shows_agent_commands_and_client_commands_with_sources() {
    let mut state = state_with(vec![command("web", None)]);
    typed(&mut state, "/");
    let list = state.slash_list().expect("the popup is open");
    let web = list.rows.iter().find(|r| r.name == "/web").expect("/web");
    assert_eq!(web.source, "Fake Agent");
    assert_eq!(web.description, "Run web");
    let new = list.rows.iter().find(|r| r.name == "/new").expect("/new");
    assert_eq!(new.source, "lott");
}

// Scenario: commands > Slash list > No slash list in the middle of a draft
#[test]
fn no_slash_list_shows_in_the_middle_of_a_draft() {
    let mut state = state_with(Vec::new());
    typed(&mut state, "see /tmp");
    assert!(state.slash_list().is_none());
    let mut state = state_with(Vec::new());
    typed(&mut state, "/tm");
    press(&mut state, &["alt+enter"]);
    typed(&mut state, "p");
    assert!(state.slash_list().is_none());
}

// Scenario: commands > Slash list filter > Filter by the start of the name
#[test]
fn the_slash_list_filters_by_the_start_of_the_name() {
    let mut state = state_with(vec![command("compact", None), command("web", None)]);
    typed(&mut state, "/co");
    let names = slash_names(&state);
    assert_eq!(names[..3], ["/compact", "/config", "/copy"]);
    assert!(!names.contains(&"/web".to_owned()));
}

#[test]
fn a_name_that_contains_the_text_comes_after_the_names_that_start_with_it() {
    let mut state = state_with(vec![command("scope", None)]);
    typed(&mut state, "/co");
    let names = slash_names(&state);
    let scope = names.iter().position(|n| n == "/scope").expect("/scope");
    let copy = names.iter().position(|n| n == "/copy").expect("/copy");
    assert!(copy < scope, "{names:?}");
}

// Scenario: commands > Slash list selection > Complete a name
#[test]
fn tab_completes_the_name_and_closes_the_popup() {
    let mut state = state_with(vec![command("web", None)]);
    typed(&mut state, "/we");
    assert_eq!(slash_names(&state), ["/web"]);
    press(&mut state, &["tab"]);
    assert_eq!(state.draft(), "/web ");
    assert!(state.slash_list().is_none());
}

// Scenario: commands > Slash list selection > Enter on an agent command
#[test]
fn enter_on_an_agent_command_sends_it_as_a_prompt() {
    let mut state = state_with(vec![command("web", None)]);
    typed(&mut state, "/we");
    press(&mut state, &["enter"]);
    assert_eq!(state.take_submitted().as_deref(), Some("/web"));
    assert_eq!(state.draft(), "");
}

// Scenario: commands > Slash list selection > Input hint
#[test]
fn the_input_hint_shows_after_the_name_with_no_argument() {
    let mut state = state_with(vec![command("web", Some("query to search for"))]);
    typed(&mut state, "/web ");
    assert_eq!(state.input_hint().as_deref(), Some("query to search for"));
    typed(&mut state, "a");
    assert_eq!(state.input_hint(), None);
}

#[test]
fn escape_closes_the_slash_list_and_keeps_the_draft() {
    let mut state = state_with(vec![command("web", None)]);
    typed(&mut state, "/we");
    press(&mut state, &["esc"]);
    assert!(state.slash_list().is_none());
    assert_eq!(state.draft(), "/we");
    typed(&mut state, "b");
    assert!(state.slash_list().is_some());
}

// Scenario: commands > Client commands > Slash name runs the action
#[test]
fn a_slash_name_runs_its_action_and_sends_no_prompt() {
    let mut state = state_with(Vec::new());
    typed(&mut state, "/sess");
    assert_eq!(slash_names(&state), ["/sessions"]);
    press(&mut state, &["enter"]);
    assert_eq!(state.focus(), Focus::Overlay(Overlay::SessionList));
    assert_eq!(state.take_submitted(), None);
}

// Scenario: commands > Client commands > Argument of a client command
#[test]
fn a_client_command_takes_its_argument() {
    let abilities = Abilities {
        rename_session: true,
        ..Abilities::default()
    };
    let mut state = state_configured(Settings::default(), abilities, Vec::new());
    typed(&mut state, "/rename Port race");
    press(&mut state, &["enter"]);
    assert_eq!(
        state.take_commands(),
        vec![ModelCommand::SetTitle {
            session: "s1".into(),
            title: "Port race".into()
        }]
    );
    assert_eq!(state.take_submitted(), None);
}

// Scenario: commands > Agent command as a prompt > Send an agent command
#[test]
fn an_agent_command_goes_as_text_with_its_arguments() {
    let mut state = state_with(vec![command("web", None)]);
    typed(&mut state, "/web agent client protocol");
    press(&mut state, &["enter"]);
    assert_eq!(
        state.take_submitted().as_deref(),
        Some("/web agent client protocol")
    );
}

// Scenario: commands > Same name for an agent command and a client command > Agent offers `model`
#[test]
fn an_agent_command_keeps_its_name_and_the_client_command_gets_the_lott_prefix() {
    let mut state = state_with(vec![command("model", None)]);
    typed(&mut state, "/model");
    press(&mut state, &["esc", "enter"]);
    assert_eq!(state.take_submitted().as_deref(), Some("/model"));
    typed(&mut state, "/lott:m");
    assert_eq!(slash_names(&state), ["/lott:model"]);
    // The palette lists the client command in each case.
    state.update(run("app.palette"));
    assert!(palette_ids(&state).contains(&"session.model"));
}

#[test]
fn a_client_command_with_a_free_name_keeps_its_name() {
    let mut state = state_with(vec![command("web", None)]);
    typed(&mut state, "/mod");
    assert_eq!(slash_names(&state)[..1], ["/mode"]);
}

// Scenario: commands > Unknown slash text > Command that nobody advertised
#[test]
fn unknown_slash_text_goes_as_a_prompt() {
    let mut state = state_with(Vec::new());
    typed(&mut state, "/review");
    press(&mut state, &["enter"]);
    assert_eq!(state.take_submitted().as_deref(), Some("/review"));
}

// Scenario: commands > Agent command list > New list replaces the old list
#[test]
fn a_new_command_list_replaces_the_old_list() {
    let mut state = state_with(vec![command("a", None), command("b", None)]);
    state.update(commands_event("s1", vec![command("b", None)]));
    typed(&mut state, "/");
    let names = slash_names(&state);
    assert!(names.contains(&"/b".to_owned()));
    assert!(!names.contains(&"/a".to_owned()));
}

// Scenario: commands > Agent command list > Commands of a child session
#[test]
fn the_commands_of_a_child_session_stay_out_of_the_slash_list() {
    let mut state = state_with(Vec::new());
    state.update(Event::Agent(AgentEvent::Session(SessionEvent::Update {
        session: "s1".into(),
        time: None,
        update: SessionUpdate::Subagent(Box::new(SubagentUpdate {
            session: "child".into(),
            ..SubagentUpdate::default()
        })),
    })));
    state.update(commands_event("child", vec![command("child_only", None)]));
    typed(&mut state, "/");
    assert!(!slash_names(&state).contains(&"/child_only".to_owned()));
}

// Scenario: commands > Command palette > Run an action from the palette
#[test]
fn enter_in_the_palette_runs_the_selected_action_and_closes_it() {
    let mut state = state_with(Vec::new());
    press(&mut state, &["ctrl+p"]);
    select_palette_row(&mut state, "session.new");
    press(&mut state, &["enter"]);
    assert_eq!(state.focus(), Focus::Composer);
    assert!(matches!(
        state.take_commands().as_slice(),
        [ModelCommand::NewSession { .. }]
    ));
}

// Scenario: commands > Command palette > Palette keeps the draft
#[test]
fn the_palette_keeps_the_draft() {
    let mut state = state_with(Vec::new());
    typed(&mut state, "fix the test");
    press(&mut state, &["ctrl+p", "n", "esc"]);
    assert_eq!(state.focus(), Focus::Composer);
    assert_eq!(state.draft(), "fix the test");
}

// Scenario: commands > Palette filter > Filter by words
#[test]
fn the_palette_filters_by_words_in_the_description_or_the_id() {
    let mut state = state_with(Vec::new());
    press(&mut state, &["ctrl+p"]);
    typed(&mut state, "NEW s");
    let ids = palette_ids(&state);
    assert!(ids.contains(&"session.new"));
    assert!(!ids.contains(&"app.quit"));
}

// Scenario: commands > Palette filter > Row that is not available
#[test]
fn a_row_that_is_not_available_shows_its_reason_and_runs_nothing() {
    let mut state = state_with(Vec::new());
    press(&mut state, &["ctrl+p"]);
    select_palette_row(&mut state, "session.fork");
    let view = state.palette().expect("open");
    assert_eq!(
        view.rows[view.selected].unavailable,
        Some("The agent cannot fork a session")
    );
    press(&mut state, &["enter"]);
    assert_eq!(state.focus(), Focus::Overlay(Overlay::Palette));
    assert!(state.take_commands().is_empty());
}

// Scenario: commands > Action registry > Action that is not available
#[test]
fn an_action_that_is_not_available_sends_no_request_and_tells_why() {
    let mut state = state_with(Vec::new());
    state.update(run("session.fork"));
    assert!(state.take_commands().is_empty());
    assert_eq!(
        state.footer_message(),
        Some("The agent cannot fork a session")
    );
}

// Scenario: keymap > Filter text of a list > Backspace on an empty filter
#[test]
fn backspace_on_an_empty_palette_filter_does_nothing() {
    let mut state = state_with(Vec::new());
    press(&mut state, &["ctrl+p", "backspace"]);
    assert_eq!(state.focus(), Focus::Overlay(Overlay::Palette));
    assert_eq!(state.palette().expect("open").filter, "");
    typed(&mut state, "ab");
    press(&mut state, &["backspace"]);
    assert_eq!(state.palette().expect("open").filter, "a");
}

// Scenario: commands > Action registry > Help shows a changed key
#[test]
fn the_help_shows_the_keys_in_effect() {
    let settings = Settings {
        keys: BTreeMap::from([(
            "global".to_owned(),
            KeyEntries::from([("app.palette".to_owned(), vec!["ctrl+k".to_owned()])]),
        )]),
        ..Settings::default()
    };
    let mut state = state_configured(settings, Abilities::default(), Vec::new());
    press(&mut state, &["f1"]);
    let help = state.help().expect("the help is open");
    let row = help
        .rows
        .iter()
        .find(|row| row.id == "app.palette")
        .expect("a row");
    assert_eq!(row.keys, ["Ctrl+K"]);
    assert!(
        help.rows
            .iter()
            .all(|row| !row.keys.contains(&"Ctrl+P".to_owned()))
    );
}

// Scenario: status-line > Key names in the hints > Same spelling in the help
#[test]
fn the_help_spells_each_key_as_the_hints_do() {
    let mut state = state_with(Vec::new());
    press(&mut state, &["f1"]);
    let help = state.help().expect("the help is open");
    let row = help
        .rows
        .iter()
        .find(|row| row.id == "app.palette")
        .expect("a row");
    assert_eq!(row.keys, ["Ctrl+P"]);
    assert!(
        help.rows
            .iter()
            .all(|row| !row.keys.contains(&"ctrl+p".to_owned()))
    );
}

#[test]
fn the_help_shows_the_context_first_then_the_global_context() {
    let mut state = state_with(Vec::new());
    press(&mut state, &["f1"]);
    let help = state.help().expect("open");
    let ids: Vec<&str> = help.rows.iter().map(|row| row.id).collect();
    let submit = ids
        .iter()
        .position(|id| *id == "prompt.submit")
        .expect("composer");
    let palette = ids
        .iter()
        .position(|id| *id == "app.palette")
        .expect("global");
    assert!(submit < palette);
    // An action with no key has no row.
    assert!(!ids.contains(&"app.quit"));
    press(&mut state, &["esc"]);
    assert_eq!(state.focus(), Focus::Composer);
}

// Scenario: commands > Help > Question mark in an empty draft
#[test]
fn a_question_mark_in_an_empty_draft_opens_the_help() {
    let mut state = state_with(Vec::new());
    typed(&mut state, "?");
    assert_eq!(state.focus(), Focus::Overlay(Overlay::Help));
    assert_eq!(state.draft(), "");
}

// Scenario: commands > Help > Question mark in a draft with text
#[test]
fn a_question_mark_in_a_draft_with_text_is_text() {
    let mut state = state_with(Vec::new());
    typed(&mut state, "why?");
    assert_eq!(state.focus(), Focus::Composer);
    assert_eq!(state.draft(), "why?");
}
