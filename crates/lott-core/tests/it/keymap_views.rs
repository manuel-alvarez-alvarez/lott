//! The `keymap` scenarios that need an open view: which context gets a key,
//! what a key does in a text view, in a list, in a confirmation and during
//! the key guard. The tests press keys on the public state.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime};

use lott_core::auth::KEY_GUARD;
use lott_core::catalog::{
    Distribution, IndexLoad, InstallRequest, RegistryAvailability, RegistryEntry, RegistryStatus,
    StartPlan,
};
use lott_core::model::{
    ChildState, ContentBlock, Field, FieldKind, FormField, FormSchema, MessageKind, OptionKind,
    PendingRequest, PermissionOption, Question, QuestionMode, ReportedState, RequestKind,
    SessionEvent, SessionUpdate, SubagentUpdate,
};
use lott_core::settings::KeyEntries;
use lott_core::shell::{Dialog, Focus, Overlay};
use lott_core::{
    Abilities, AgentCommand, AgentEvent, AuthKind, AuthMethod, Context, Event, Key, KeyCode,
    ModelCommand, Settings, State, StoredSession, action,
};

fn key(name: &str) -> Event {
    Event::Key(Key::parse(name).expect("a valid key name"))
}

fn press(state: &mut State, names: &[&str]) {
    for name in names {
        state.update(key(name));
    }
}

fn press_at(state: &mut State, name: &str, at: Instant) {
    state.update_at(key(name), at);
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

fn run(state: &mut State, id: &str) {
    state.update(Event::Run(action::action(id).expect("the action exists")));
}

fn session_event(event: SessionEvent) -> Event {
    Event::Agent(AgentEvent::Session(event))
}

fn update_of(session: &str, update: SessionUpdate) -> Event {
    session_event(SessionEvent::Update {
        session: session.into(),
        time: Some(SystemTime::UNIX_EPOCH),
        update,
    })
}

fn opened(id: &str) -> Event {
    session_event(SessionEvent::Opened {
        id: id.into(),
        cwd: PathBuf::from("/work"),
        additional_directories: Vec::new(),
    })
}

fn connected() -> Event {
    Event::Agent(AgentEvent::Connected {
        name: "Fake Agent".into(),
    })
}

/// A state with the session `s1` and `count` agent messages in it.
fn with_messages(count: usize) -> State {
    let mut settings = Settings::default();
    settings.ui.animations = false;
    let mut state = State::new(settings, Vec::new());
    state.update(Event::Resize {
        columns: 80,
        rows: 24,
    });
    state.update(opened("s1"));
    for n in 1..=count {
        state.update(update_of(
            "s1",
            SessionUpdate::MessageChunk {
                kind: MessageKind::Agent,
                id: Some(format!("m{n}").into()),
                block: ContentBlock::Text(format!("item {n}")),
            },
        ));
    }
    state
}

/// A state with a session that works, so that a quit asks first.
fn busy() -> State {
    let mut state = with_messages(0);
    state.update(update_of(
        "s1",
        SessionUpdate::State(lott_core::model::StateReport {
            state: ReportedState::Running,
            stop_reason: None,
            background: None,
        }),
    ));
    state
}

fn ask_permission(state: &mut State) {
    state.update(update_of(
        "s1",
        SessionUpdate::RequestWaiting(PendingRequest {
            id: "r1".into(),
            kind: RequestKind::Permission {
                tool_call: None,
                options: vec![
                    PermissionOption {
                        id: "yes".into(),
                        name: "Yes".into(),
                        kind: OptionKind::AllowOnce,
                    },
                    PermissionOption {
                        id: "no".into(),
                        name: "No".into(),
                        kind: OptionKind::RejectOnce,
                    },
                ],
                details: None,
            },
        }),
    ));
}

fn answers(state: &mut State) -> usize {
    state
        .take_commands()
        .iter()
        .filter(|command| matches!(command, ModelCommand::AnswerPermission { .. }))
        .count()
}

// Scenario: keymap > Contexts > Context table
#[test]
fn each_view_of_the_context_table_gives_its_keys_to_its_context() {
    // A permission dialog.
    let mut state = with_messages(1);
    ask_permission(&mut state);
    assert_eq!(state.focus().context(), Context::Dialog);

    // A confirmation of quit and of restart.
    let mut state = busy();
    run(&mut state, "app.quit");
    assert_eq!(state.focus(), Focus::Dialog(Dialog::Quit { working: 1 }));
    assert_eq!(state.focus().context(), Context::Confirm);
    state.update(key("esc"));
    state.update(connected());
    run(&mut state, "agent.restart");
    assert_eq!(state.focus(), Focus::Dialog(Dialog::Restart { working: 1 }));
    assert_eq!(state.focus().context(), Context::Confirm);

    // A confirmation of close, the consent dialog, the login command
    // confirmation and the confirmation of logout.
    let mut state = busy();
    state.update(connected());
    run(&mut state, "session.close");
    assert_eq!(state.focus(), Focus::Dialog(Dialog::Confirm));
    assert_eq!(state.focus().context(), Context::Confirm);
    for dialog in [Dialog::Consent, Dialog::LoginCommand, Dialog::Logout] {
        assert_eq!(dialog.context(), Context::Confirm, "{dialog:?}");
    }

    // The overlays.
    for (id, overlay, context) in [
        (
            "transcript.view",
            Overlay::TranscriptViewer,
            Context::Viewer,
        ),
        ("app.protocol_log", Overlay::ProtocolLog, Context::Viewer),
        ("app.status", Overlay::Status, Context::Viewer),
        ("session.list", Overlay::SessionList, Context::Sessions),
        ("app.palette", Overlay::Palette, Context::List),
        ("app.help", Overlay::Help, Context::List),
        ("queue.open", Overlay::Queue, Context::List),
    ] {
        let mut state = with_messages(1);
        run(&mut state, id);
        assert_eq!(state.focus(), Focus::Overlay(overlay), "{id}");
        assert_eq!(state.focus().context(), context, "{id}");
    }
    assert_eq!(Overlay::PlanView.context(), Context::Viewer);
    assert_eq!(Overlay::Providers.context(), Context::Providers);
    assert_eq!(Overlay::Review.context(), Context::Review);
    for overlay in [
        Overlay::AgentPicker,
        Overlay::ThemePicker,
        Overlay::ValuePicker,
    ] {
        assert_eq!(overlay.context(), Context::List, "{overlay:?}");
    }

    // The composer.
    assert_eq!(with_messages(0).focus().context(), Context::Composer);
}

// Scenario: keymap > Contexts > Context table
#[test]
fn a_question_form_gives_its_keys_to_the_form_context() {
    assert_eq!(Dialog::Question.context(), Context::Form);
}

// Scenario: keymap > Contexts > Global key in an overlay
#[test]
fn a_global_key_works_in_the_session_list() {
    let mut state = with_messages(1);
    press(&mut state, &["f2"]);
    assert_eq!(state.focus(), Focus::Overlay(Overlay::SessionList));

    press(&mut state, &["f12"]);

    assert_eq!(state.focus(), Focus::Overlay(Overlay::ProtocolLog));
}

// Scenario: keymap > Contexts > Context key hides a global key
#[test]
fn ctrl_d_in_the_viewer_scrolls_and_does_not_quit() {
    let mut state = with_messages(60);
    press(&mut state, &["f3", "g"]);
    assert_eq!(state.viewer_cursor(), Some(0));

    press(&mut state, &["ctrl+d"]);

    assert!(state.viewer_cursor().is_some_and(|cursor| cursor > 0));
    assert_eq!(state.focus(), Focus::Overlay(Overlay::TranscriptViewer));
    assert_eq!(state.exit(), None);
}

// Scenario: keymap > Contexts > Viewer over a dialog
#[test]
fn the_viewer_over_a_permission_dialog_takes_the_keys_and_answers_nothing() {
    let mut state = with_messages(3);
    ask_permission(&mut state);
    state.take_commands();

    press(&mut state, &["f3", "g"]);
    assert_eq!(state.viewer_cursor(), Some(0));
    press(&mut state, &["j"]);

    assert_eq!(state.viewer_cursor(), Some(1));
    assert_eq!(answers(&mut state), 0);
    assert!(state.permission_aside());
    press(&mut state, &["esc"]);
    assert_eq!(state.focus(), Focus::Dialog(Dialog::Permission));
    assert!(state.permission_request().is_some());
}

// Scenario: keymap > Contexts > Dialog that opens under an overlay
#[test]
fn a_dialog_that_opens_under_the_session_list_gets_the_keys_after_it_closes() {
    let mut state = with_messages(1);
    press(&mut state, &["f2"]);

    ask_permission(&mut state);
    press(&mut state, &["down"]);
    assert_eq!(state.focus(), Focus::Overlay(Overlay::SessionList));
    assert_eq!(state.focus().context(), Context::Sessions);
    assert_eq!(answers(&mut state), 0);

    press(&mut state, &["esc"]);
    assert_eq!(state.focus(), Focus::Dialog(Dialog::Permission));
    assert_eq!(state.focus().context(), Context::Dialog);
}

// Scenario: keymap > Keys that make text > Letter in the composer
#[test]
fn a_letter_in_the_composer_goes_in_the_draft() {
    let mut state = with_messages(0);

    typed(&mut state, "q");

    assert_eq!(state.draft(), "q");
    assert_eq!(state.exit(), None);
}

// Scenario: keymap > Keys that make text > Letter in the viewer
#[test]
fn a_letter_in_the_viewer_closes_it_and_leaves_the_draft() {
    let mut state = with_messages(2);
    typed(&mut state, "ab");
    press(&mut state, &["f3"]);
    assert_eq!(state.focus(), Focus::Overlay(Overlay::TranscriptViewer));

    typed(&mut state, "q");

    assert_eq!(state.focus(), Focus::Composer);
    assert_eq!(state.draft(), "ab");
}

// Scenario: keymap > Key names > Upper case letter
#[test]
fn the_key_g_in_the_viewer_runs_the_action_that_the_configuration_binds_to_shift_g() {
    let mut settings = Settings::default();
    settings.ui.animations = false;
    settings.keys.insert(
        "viewer".into(),
        KeyEntries::from([("view.bottom".to_string(), vec!["shift+g".to_string()])]),
    );
    let mut state = State::new(settings, Vec::new());
    state.update(Event::Resize {
        columns: 80,
        rows: 24,
    });
    state.update(opened("s1"));
    for n in 1..=5 {
        state.update(update_of(
            "s1",
            SessionUpdate::MessageChunk {
                kind: MessageKind::Agent,
                id: Some(format!("m{n}").into()),
                block: ContentBlock::Text(format!("item {n}")),
            },
        ));
    }
    assert!(state.notes().is_empty());
    press(&mut state, &["f3", "g"]);
    assert_eq!(state.viewer_cursor(), Some(0));

    state.update(Event::Key(Key::plain(KeyCode::Char('G'))));

    assert_eq!(state.viewer_cursor(), Some(4));
}

// Scenario: keymap > Keys in the configuration file > Replace a key
// Scenario: keymap > Keys in the configuration file > Remove a key
// Scenario: keymap > Keys in the configuration file > Take the key of a default action
#[test]
fn the_configured_keys_run_in_the_open_state() {
    let configured = |entries: &[(&str, &[&str])]| {
        let mut settings = Settings::default();
        settings.ui.animations = false;
        settings.keys.insert(
            "global".into(),
            entries
                .iter()
                .map(|(action, keys)| {
                    (
                        action.to_string(),
                        keys.iter().map(|k| k.to_string()).collect(),
                    )
                })
                .collect::<KeyEntries>(),
        );
        let mut state = State::new(settings, Vec::new());
        state.update(connected());
        state.take_commands();
        state.update(opened("s1"));
        state
    };

    // Replace a key.
    let mut state = configured(&[("app.palette", &["f5"])]);
    press(&mut state, &["f5"]);
    assert_eq!(state.focus(), Focus::Overlay(Overlay::Palette));
    let mut state = configured(&[("app.palette", &["f5"])]);
    press(&mut state, &["ctrl+p"]);
    assert_eq!(state.focus(), Focus::Composer);

    // Remove a key.
    let mut state = configured(&[("session.new", &[])]);
    press(&mut state, &["ctrl+n"]);
    assert!(state.take_commands().is_empty());
    run(&mut state, "app.palette");
    let row = state
        .palette()
        .expect("the palette is open")
        .rows
        .into_iter()
        .find(|row| row.action.id == "session.new")
        .expect("the palette shows session.new");
    assert_eq!(row.key, None);

    // Take the key of a default action.
    let mut state = configured(&[("session.list", &["ctrl+n"])]);
    press(&mut state, &["ctrl+n"]);
    assert_eq!(state.focus(), Focus::Overlay(Overlay::SessionList));
    assert!(
        !state
            .take_commands()
            .iter()
            .any(|command| matches!(command, ModelCommand::NewSession { .. }))
    );
}

// Scenario: keymap > Faults in the key configuration > Unknown action
#[test]
fn an_unknown_action_gives_a_warning_note_and_ctrl_p_still_opens_the_palette() {
    let mut settings = Settings::default();
    settings.keys.insert(
        "global".into(),
        KeyEntries::from([("app.fly".to_string(), vec!["ctrl+k".to_string()])]),
    );
    let mut state = State::new(settings, Vec::new());
    state.update(opened("s1"));

    let notes: Vec<&str> = state
        .notes()
        .iter()
        .map(|note| note.text.as_str())
        .collect();
    assert_eq!(notes, ["keys.global: unknown action app.fly"]);
    press(&mut state, &["ctrl+p"]);
    assert_eq!(state.focus(), Focus::Overlay(Overlay::Palette));
}

// Scenario: keymap > Default keys of confirmations > Confirm with a letter
#[test]
fn y_in_the_quit_confirmation_exits_with_status_0() {
    let mut state = busy();
    run(&mut state, "app.quit");
    assert_eq!(state.focus(), Focus::Dialog(Dialog::Quit { working: 1 }));

    press(&mut state, &["y"]);

    assert_eq!(state.exit().map(|exit| exit.status()), Some(0));
}

// Scenario: keymap > Default keys of confirmations > Digit in a confirmation
#[test]
fn a_digit_in_the_quit_confirmation_leaves_it_open() {
    let mut state = busy();
    run(&mut state, "app.quit");

    press(&mut state, &["1"]);

    assert_eq!(state.focus(), Focus::Dialog(Dialog::Quit { working: 1 }));
    assert_eq!(state.exit(), None);
}

// Scenario: keymap > Default keys of confirmations > Space in a confirmation with no list
#[test]
fn space_in_the_close_confirmation_leaves_it_open() {
    let mut state = busy();
    state.update(connected());
    state.take_commands();
    run(&mut state, "session.close");
    assert_eq!(
        state.confirmation_text(),
        Some("Close this session? It still works.")
    );

    press(&mut state, &["space"]);

    assert_eq!(state.focus(), Focus::Dialog(Dialog::Confirm));
    assert_eq!(
        state.confirmation_text(),
        Some("Close this session? It still works.")
    );
    assert!(state.take_commands().is_empty());
}

// Scenario: keymap > Keys in a popup > Typing in the slash list
#[test]
fn typing_in_the_slash_list_edits_the_draft_and_the_query() {
    let mut state = with_messages(0);
    typed(&mut state, "/se");
    let before = state
        .slash_list()
        .expect("the slash list is open")
        .rows
        .len();

    typed(&mut state, "s");

    assert_eq!(state.draft(), "/ses");
    let list = state.slash_list().expect("the slash list is open");
    assert!(list.rows.len() <= before);
    assert!(!list.rows.is_empty());
    assert!(
        list.rows.iter().all(|row| row.name.starts_with("/ses")),
        "{:?}",
        list.rows
    );
}

// Scenario: keymap > Keys in a popup > Backspace in the slash list
#[test]
fn backspace_in_the_slash_list_edits_the_draft_and_keeps_the_list_open() {
    let mut state = with_messages(0);
    typed(&mut state, "/ses");

    press(&mut state, &["backspace"]);

    assert_eq!(state.draft(), "/se");
    assert!(state.slash_list().is_some());
}

// Scenario: keymap > Keys in a popup > Global key in a popup
#[test]
fn a_global_key_in_the_slash_list_runs_its_action() {
    let mut state = with_messages(0);
    typed(&mut state, "/");
    assert!(state.slash_list().is_some());

    press(&mut state, &["ctrl+p"]);

    assert_eq!(state.focus(), Focus::Overlay(Overlay::Palette));
}

// Scenario: keymap > Default keys of lists and popups > Popup key table
#[test]
fn tab_and_enter_in_the_slash_list_have_their_effects() {
    let mut state = with_messages(0);
    typed(&mut state, "/ne");
    press(&mut state, &["tab"]);
    assert_eq!(state.draft(), "/new ");

    let mut state = with_messages(0);
    typed(&mut state, "/ne");
    press(&mut state, &["enter"]);
    assert_eq!(state.draft(), "");
    assert!(state.slash_list().is_none());
}

fn child_state(state: ReportedState) -> Field<ChildState> {
    Field::Value(ChildState {
        state,
        stop_reason: None,
    })
}

fn announce_child(state: &mut State, id: &str, title: &str) {
    state.update(update_of(
        "s1",
        SessionUpdate::Subagent(Box::new(SubagentUpdate {
            session: id.into(),
            title: Field::Value(title.into()),
            can_cancel: Field::Value(true),
            state: child_state(ReportedState::Running),
            ..SubagentUpdate::default()
        })),
    ));
}

// Scenario: keymap > Default keys of lists and popups > Letter x in the subagent list
#[test]
fn the_letter_x_in_the_subagent_list_goes_in_the_filter_and_stops_nothing() {
    let mut state = with_messages(0);
    announce_child(&mut state, "c1", "Explore");
    announce_child(&mut state, "c2", "Review");
    state.take_commands();
    run(&mut state, "subagent.view");
    assert_eq!(state.subagent_list().expect("open").rows.len(), 2);

    typed(&mut state, "x");

    let list = state.subagent_list().expect("the list stays open");
    assert_eq!(list.filter, "x");
    assert_eq!(
        list.rows
            .iter()
            .map(|row| row.title.as_str())
            .collect::<Vec<_>>(),
        ["Explore"]
    );
    assert!(
        !state
            .take_commands()
            .iter()
            .any(|command| matches!(command, ModelCommand::Interrupt(_)))
    );

    press(&mut state, &["backspace"]);
    assert_eq!(state.subagent_list().expect("open").filter, "");
}

fn stored(id: &str, title: &str) -> StoredSession {
    StoredSession {
        id: id.into(),
        cwd: PathBuf::from("/work"),
        title: Some(title.to_owned()),
        updated_at: Some(SystemTime::UNIX_EPOCH + Duration::from_secs(1_796_464_800)),
    }
}

/// A state with the live session `s1` and the stored sessions of `titles`,
/// with the session list open.
fn session_list_with(titles: &[&str]) -> State {
    let mut state = State::default();
    state.set_directory(PathBuf::from("/work"));
    state.update(Event::Agent(AgentEvent::Abilities {
        abilities: Abilities {
            list_sessions: true,
            delete_session: true,
            ..Abilities::default()
        },
        auth_methods: Vec::new(),
    }));
    state.update(connected());
    state.update(opened("s1"));
    state.take_commands();
    press(&mut state, &["f2"]);
    state.take_commands();
    state.update(Event::Agent(AgentEvent::SessionList {
        sessions: titles
            .iter()
            .enumerate()
            .map(|(n, title)| stored(&format!("old{n}"), title))
            .collect(),
        next_cursor: None,
    }));
    state
}

fn row_count(state: &State) -> usize {
    state.session_list().expect("the list is open").rows.len()
}

// Scenario: keymap > Filter text of a list > Text filters a list
#[test]
fn text_in_the_session_list_shows_only_the_matches() {
    let mut state = session_list_with(&["Report one", "Other", "Port the code"]);
    let all = row_count(&state);

    typed(&mut state, "port");

    let view = state.session_list().expect("the list is open");
    assert_eq!(view.filter, "port");
    assert!(view.rows.len() < all);
    let texts: Vec<String> = view
        .rows
        .iter()
        .map(|row| format!("{row:?}").to_lowercase())
        .collect();
    assert!(texts.iter().all(|text| text.contains("port")), "{texts:?}");
    assert!(texts.iter().any(|text| text.contains("report one")));
    assert!(texts.iter().any(|text| text.contains("port the code")));
    assert!(!texts.iter().any(|text| text.contains("other")));
}

// Scenario: keymap > Filter text of a list > Backspace in the filter
#[test]
fn backspace_in_the_session_list_removes_the_last_character_of_the_filter() {
    let mut state = session_list_with(&["Report one"]);
    typed(&mut state, "port");

    press(&mut state, &["backspace"]);

    assert_eq!(state.session_list().expect("open").filter, "por");
}

// Scenario: keymap > Views with a key guard > No guard for a confirmation that the user opens
#[test]
fn y_answers_a_delete_confirmation_50_ms_after_it_shows() {
    let mut state = session_list_with(&["Old one"]);
    let view = state.session_list().expect("the list is open");
    let stored_row = view
        .rows
        .iter()
        .position(|row| matches!(row, lott_core::SessionListRow::Stored { .. }))
        .expect("a stored row");
    for _ in 0..stored_row {
        press(&mut state, &["down"]);
    }
    let t0 = Instant::now();

    press_at(&mut state, "delete", t0);
    assert_eq!(state.focus(), Focus::Dialog(Dialog::Confirm));
    press_at(&mut state, "y", t0 + Duration::from_millis(50));

    assert!(
        state
            .take_commands()
            .iter()
            .any(|command| matches!(command, ModelCommand::DeleteSession(id) if id.0 == "old0"))
    );
}

fn binary_entry() -> RegistryEntry {
    RegistryEntry {
        id: "amp-acp".into(),
        name: "Amp".into(),
        version: "0.13.0".into(),
        availability: RegistryAvailability::Binary {
            installed_version: None,
        },
        plan: Some(StartPlan {
            installed_command: None,
            kind: Distribution::Binary,
            command: AgentCommand {
                program: "/cache/agents/amp-acp/0.13.0/amp-acp".into(),
                args: vec![OsString::from("--stdio")],
                env: BTreeMap::new(),
                protocol: Default::default(),
            },
            package: None,
            install: Some(InstallRequest {
                id: "amp-acp".into(),
                name: "Amp".into(),
                version: "0.13.0".into(),
                archive: "https://example.com/v1/amp.tar.gz".into(),
                sha256: None,
                cmd: "./amp-acp".into(),
            }),
        }),
        ..RegistryEntry::default()
    }
}

/// The consent dialog, shown at the time that the function returns.
fn consent() -> (State, Instant) {
    let mut state = State::new(Settings::default(), Vec::new());
    state.open_agent_picker();
    state.update(Event::RegistryIndex(IndexLoad {
        entries: vec![binary_entry()],
        status: RegistryStatus::Idle,
        quarantine_available: true,
    }));
    let t0 = Instant::now();
    press_at(&mut state, "enter", t0);
    assert_eq!(state.focus(), Focus::Dialog(Dialog::Consent));
    (state, t0)
}

// Scenario: keymap > Key guard of a confirmation > Esc during the guard
#[test]
fn esc_closes_the_consent_dialog_during_the_key_guard() {
    let (mut state, t0) = consent();

    press_at(&mut state, "esc", t0 + Duration::from_millis(100));

    assert_ne!(state.focus(), Focus::Dialog(Dialog::Consent));
    assert!(state.take_install_request().is_none());
}

// Scenario: keymap > Views with a key guard > Guard of the consent dialog
#[test]
fn enter_during_the_key_guard_starts_no_download_and_keeps_the_consent_open() {
    let (mut state, t0) = consent();

    press_at(&mut state, "enter", t0 + Duration::from_millis(100));

    assert_eq!(state.focus(), Focus::Dialog(Dialog::Consent));
    assert!(state.take_install_request().is_none());
}

// Scenario: keymap > Key guard of a confirmation > Space during the guard
#[test]
fn space_during_the_key_guard_leaves_the_environment_entry_off() {
    let mut state = State::default();
    state.set_directory(PathBuf::from("/work"));
    state.update(Event::Agent(AgentEvent::Abilities {
        abilities: Abilities::default(),
        auth_methods: vec![AuthMethod {
            id: "login".into(),
            name: "Log in".into(),
            description: None,
            kind: AuthKind::Terminal {
                args: vec!["--login".into()],
                env: vec![("HTTPS_PROXY".into(), "http://proxy".into())],
            },
        }],
    }));
    state.update(connected());
    state.take_commands();
    let t0 = Instant::now();
    state.update_at(Event::Run(action::action("agent.login").unwrap()), t0);
    press_at(&mut state, "enter", t0);
    assert_eq!(state.focus(), Focus::Dialog(Dialog::LoginCommand));
    let confirm = state.login_confirm().expect("the confirmation is open");
    assert_eq!(confirm.env[0].name, "HTTPS_PROXY");
    assert!(!confirm.env[0].enabled);

    press_at(&mut state, "space", t0 + Duration::from_millis(100));
    assert!(!state.login_confirm().expect("open").env[0].enabled);

    // The guard ends, and the same key turns the entry on.
    press_at(&mut state, "space", t0 + KEY_GUARD);
    assert!(state.login_confirm().expect("open").env[0].enabled);
}

/// A state with a permission request of the options `kinds`, after the key
/// guard. The option `n` has the ID `o{n}`.
fn asking(kinds: &[OptionKind]) -> (State, Instant) {
    let mut state = with_messages(1);
    state.update(update_of(
        "s1",
        SessionUpdate::RequestWaiting(PendingRequest {
            id: "r1".into(),
            kind: RequestKind::Permission {
                tool_call: None,
                options: kinds
                    .iter()
                    .enumerate()
                    .map(|(n, kind)| PermissionOption {
                        id: format!("o{}", n + 1),
                        name: format!("Option {}", n + 1),
                        kind: kind.clone(),
                    })
                    .collect(),
                details: None,
            },
        }),
    ));
    state.take_commands();
    (state, Instant::now() + Duration::from_secs(1))
}

fn answered(state: &mut State) -> Vec<Option<String>> {
    state
        .take_commands()
        .into_iter()
        .filter_map(|command| match command {
            ModelCommand::AnswerPermission { option, .. } => Some(option),
            _ => None,
        })
        .collect()
}

// Scenario: keymap > Default keys of dialogs > Digit answers a request
#[test]
fn a_digit_answers_with_the_option_of_that_number() {
    let kinds = [
        OptionKind::AllowOnce,
        OptionKind::AllowAlways,
        OptionKind::RejectOnce,
    ];
    let (mut state, later) = asking(&kinds);

    press_at(&mut state, "2", later);

    assert_eq!(answered(&mut state), [Some("o2".to_owned())]);
}

// Scenario: keymap > Default keys of dialogs > Dialog key table
#[test]
fn each_key_of_the_dialog_key_table_has_its_effect_after_the_key_guard() {
    let kinds = [
        OptionKind::AllowOnce,
        OptionKind::AllowAlways,
        OptionKind::RejectOnce,
        OptionKind::RejectAlways,
    ];
    // The digits, and the letters of the four kinds.
    for (name, option) in [
        ("1", "o1"),
        ("2", "o2"),
        ("3", "o3"),
        ("4", "o4"),
        ("y", "o1"),
        ("a", "o2"),
        ("n", "o3"),
        ("d", "o4"),
    ] {
        let (mut state, later) = asking(&kinds);
        press_at(&mut state, name, later);
        assert_eq!(answered(&mut state), [Some(option.to_owned())], "{name}");
    }
    // A digit with no option does nothing.
    let (mut state, later) = asking(&kinds);
    for name in ["5", "6", "7", "8", "9"] {
        press_at(&mut state, name, later);
    }
    assert!(answered(&mut state).is_empty());
    // Down, up and enter use the selected option.
    let (mut state, later) = asking(&kinds);
    press_at(&mut state, "down", later);
    press_at(&mut state, "down", later);
    press_at(&mut state, "up", later);
    press_at(&mut state, "enter", later);
    assert_eq!(answered(&mut state), [Some("o2".to_owned())]);
    // `ctrl+f` shows the request on the full screen, and goes back.
    let (mut state, later) = asking(&kinds);
    assert!(!state.permission_layout().expect("open").full);
    press_at(&mut state, "ctrl+f", later);
    assert!(state.permission_layout().expect("open").full);
    press_at(&mut state, "ctrl+f", later);
    assert!(!state.permission_layout().expect("open").full);
    assert!(answered(&mut state).is_empty());
}

// Scenario: keymap > Default keys of forms > Space in a text field
#[test]
fn space_in_a_text_field_of_a_form_puts_a_space_in_the_text() {
    let mut state = with_messages(0);
    state.update(update_of(
        "s1",
        SessionUpdate::RequestWaiting(PendingRequest {
            id: "q1".into(),
            kind: RequestKind::Question(Box::new(Question {
                message: "Which name?".to_owned(),
                mode: QuestionMode::Form(FormSchema {
                    title: None,
                    description: None,
                    fields: vec![FormField {
                        name: "name".to_owned(),
                        title: None,
                        description: None,
                        required: false,
                        kind: FieldKind::Text {
                            choices: None,
                            min_length: None,
                            max_length: None,
                            format: None,
                            pattern: None,
                        },
                        default: None,
                    }],
                }),
                tool_call: None,
                complete: false,
            })),
        }),
    ));
    let later = Instant::now() + Duration::from_secs(1);
    assert_eq!(state.focus(), Focus::Dialog(Dialog::Question));
    assert_eq!(state.focus().context(), Context::Form);

    for name in ["a", "space", "b"] {
        press_at(&mut state, name, later);
    }

    let lines = state.permission_layout().expect("the form shows").lines();
    assert!(lines.iter().any(|line| line.contains("a b")), "{lines:?}");
    assert!(state.take_commands().is_empty());
}

// Scenario: keymap > Default keys of the viewer > Jump between prompts
#[test]
fn the_previous_prompt_key_goes_to_the_last_user_message_before_the_item() {
    let mut state = with_messages(0);
    for (kind, id) in [
        (MessageKind::User, "u1"),
        (MessageKind::Agent, "a1"),
        (MessageKind::User, "u2"),
        (MessageKind::Agent, "a2"),
        (MessageKind::Agent, "a3"),
    ] {
        state.update(update_of(
            "s1",
            SessionUpdate::MessageChunk {
                kind,
                id: Some(id.into()),
                block: ContentBlock::Text(format!("text {id}")),
            },
        ));
    }
    press(&mut state, &["f3"]);
    assert_eq!(state.viewer_cursor(), Some(4));

    typed(&mut state, "{");

    assert_eq!(state.viewer_cursor(), Some(2));
}
