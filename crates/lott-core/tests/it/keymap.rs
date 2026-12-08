//! The action registry and the key map, through the public interface of `lott-core`.
//! The tables below come from the delta specs `commands` and `keymap`.

use std::collections::BTreeMap;

use lott_core::action::{self, CANCEL_OR_QUIT};
use lott_core::settings::KeyEntries;
use lott_core::{
    Context, Dispatch, Event, Exit, Key, KeyCode, Keymap, Modifiers, Note, Settings, State,
};

/// A row of a key table: the action and its default keys.
type Row = (&'static str, &'static [&'static str]);

/// The action that `key` runs in `context`, with the default keys.
fn run(context: Context, key: &str) -> Option<&'static str> {
    run_in(&Keymap::default(), context, key)
}

fn run_in(keymap: &Keymap, context: Context, key: &str) -> Option<&'static str> {
    match keymap.dispatch(context, Key::parse(key).expect("a valid key name")) {
        Dispatch::Action(action) => Some(action.id),
        _ => None,
    }
}

/// The keymap for the entries of one context.
fn configured(context: &str, entries: &[(&str, &[&str])]) -> (Keymap, Vec<Note>) {
    let entries: KeyEntries = entries
        .iter()
        .map(|(action, keys)| {
            (
                action.to_string(),
                keys.iter().map(|key| key.to_string()).collect(),
            )
        })
        .collect();
    Keymap::new(&BTreeMap::from([(context.to_string(), entries)]))
}

fn texts(notes: &[Note]) -> Vec<&str> {
    notes.iter().map(|note| note.text.as_str()).collect()
}

fn assert_table(context: Context, table: &[Row]) {
    for (action, keys) in table {
        for key in *keys {
            assert_eq!(run(context, key), Some(*action), "{key} in {context:?}");
        }
    }
}

/// Rows of the client command table: action, slash name, argument.
const CLIENT: &[(&str, Option<&str>, Option<&str>)] = &[
    ("app.cancel_or_quit", None, None),
    ("app.interrupt", None, None),
    ("app.quit", Some("/quit"), None),
    ("app.suspend", None, None),
    ("app.redraw", None, None),
    ("app.help", Some("/help"), None),
    ("app.palette", None, None),
    ("app.status", Some("/status"), None),
    ("app.protocol_log", Some("/log"), None),
    ("config.reload", Some("/reload"), None),
    ("theme.pick", Some("/theme"), Some("theme name")),
    ("agent.login", Some("/login"), None),
    ("agent.logout", Some("/logout"), None),
    ("agent.restart", Some("/restart"), None),
    ("session.new", Some("/new"), None),
    ("session.list", Some("/sessions"), None),
    ("session.next", None, None),
    ("session.previous", None, None),
    ("session.next_waiting", None, None),
    ("session.close", Some("/close"), None),
    ("session.fork", Some("/fork"), None),
    ("providers.view", Some("/providers"), None),
    ("session.rename", Some("/rename"), Some("title")),
    ("session.config", Some("/config"), None),
    ("session.mode", Some("/mode"), Some("value name")),
    ("session.mode_cycle", None, None),
    ("session.model", Some("/model"), Some("value name")),
    (
        "session.thought_level",
        Some("/thinking"),
        Some("value name"),
    ),
    ("session.thought_raise", None, None),
    ("session.thought_lower", None, None),
    ("prompt.submit", None, None),
    ("prompt.send_now", None, None),
    ("prompt.newline", None, None),
    ("prompt.editor", Some("/editor"), None),
    ("prompt.stash", None, None),
    ("prompt.history_search", None, None),
    ("prompt.paste_image", None, None),
    ("prompt.accept_suggestion", None, None),
    ("prompt.expand_paste", None, None),
    ("queue.open", Some("/queue"), None),
    ("queue.pull_last", None, None),
    ("transcript.view", Some("/transcript"), None),
    ("transcript.find", Some("/find"), Some("search text")),
    ("transcript.detail_toggle", None, None),
    ("transcript.thoughts_toggle", None, None),
    ("transcript.scroll_up", None, None),
    ("transcript.scroll_down", None, None),
    ("transcript.top", None, None),
    ("transcript.bottom", None, None),
    ("transcript.copy_last", Some("/copy"), None),
    ("transcript.export", Some("/export"), Some("file path")),
    ("plan.toggle", None, None),
    ("plan.view", Some("/plan"), None),
    ("diff.review", Some("/diff"), None),
    ("subagent.view", Some("/subagents"), None),
];

const GLOBAL: &[Row] = &[
    ("app.cancel_or_quit", &["ctrl+c"]),
    ("app.interrupt", &["esc"]),
    ("app.suspend", &["ctrl+z"]),
    ("app.redraw", &["ctrl+l"]),
    ("app.help", &["f1"]),
    ("app.palette", &["ctrl+p"]),
    ("app.protocol_log", &["f12"]),
    ("session.list", &["f2"]),
    ("transcript.view", &["f3"]),
    ("diff.review", &["f4"]),
    ("session.new", &["ctrl+n"]),
    ("session.next", &["alt+."]),
    ("session.previous", &["alt+,"]),
    ("session.next_waiting", &["alt+w"]),
    ("session.mode_cycle", &["shift+tab"]),
    ("session.model", &["alt+m"]),
    ("session.thought_raise", &["alt+="]),
    ("session.thought_lower", &["alt+-"]),
    ("transcript.detail_toggle", &["ctrl+o"]),
    ("transcript.thoughts_toggle", &["alt+t"]),
    ("transcript.scroll_up", &["pageup"]),
    ("transcript.scroll_down", &["pagedown"]),
    ("transcript.top", &["ctrl+home"]),
    ("transcript.bottom", &["ctrl+end"]),
    ("transcript.copy_last", &["alt+c"]),
    ("plan.toggle", &["ctrl+t"]),
];

const COMPOSER: &[Row] = &[
    ("prompt.submit", &["enter"]),
    ("prompt.newline", &["shift+enter", "alt+enter", "ctrl+j"]),
    ("prompt.send_now", &["ctrl+enter", "ctrl+x"]),
    ("queue.pull_last", &["alt+up"]),
    ("prompt.editor", &["ctrl+g"]),
    ("prompt.stash", &["ctrl+s"]),
    ("prompt.history_search", &["ctrl+r"]),
    ("prompt.paste_image", &["ctrl+v"]),
    ("prompt.accept_suggestion", &["tab"]),
    ("prompt.expand_paste", &["alt+e"]),
    ("edit.char_left", &["left", "ctrl+b"]),
    ("edit.char_right", &["right", "ctrl+f"]),
    ("edit.word_left", &["ctrl+left", "alt+left", "alt+b"]),
    ("edit.word_right", &["ctrl+right", "alt+right", "alt+f"]),
    ("edit.line_start", &["home", "ctrl+a"]),
    ("edit.line_end", &["end", "ctrl+e"]),
    ("edit.up", &["up"]),
    ("edit.down", &["down"]),
    ("edit.delete_back", &["backspace", "ctrl+h"]),
    ("edit.delete_forward", &["delete"]),
    ("edit.delete_forward_or_quit", &["ctrl+d"]),
    ("edit.delete_word_back", &["ctrl+w", "alt+backspace"]),
    ("edit.delete_word_forward", &["alt+d"]),
    ("edit.kill_line_end", &["ctrl+k"]),
    ("edit.kill_line_start", &["ctrl+u"]),
    ("edit.yank", &["ctrl+y"]),
    ("edit.yank_cycle", &["alt+y"]),
    ("edit.undo", &["ctrl+_"]),
    ("edit.redo", &["alt+_"]),
];

const LIST: &[Row] = &[
    ("list.up", &["up"]),
    ("list.down", &["down"]),
    ("list.page_up", &["pageup"]),
    ("list.page_down", &["pagedown"]),
    ("list.first", &["home"]),
    ("list.last", &["end"]),
    ("list.accept", &["enter"]),
    ("list.cancel", &["esc"]),
    ("queue.remove", &["delete"]),
    ("queue.move_up", &["alt+up"]),
    ("queue.move_down", &["alt+down"]),
    ("subagent.cancel", &["ctrl+x"]),
];

const POPUP: &[Row] = &[("list.accept", &["tab"]), ("popup.submit", &["enter"])];

const SESSIONS: &[Row] = &[
    ("sessions.scope", &["tab"]),
    ("session.new", &["ctrl+n"]),
    ("session.rename", &["ctrl+r"]),
    ("session.fork", &["ctrl+f"]),
    ("session.close", &["ctrl+w"]),
    ("session.delete", &["delete", "ctrl+d"]),
    ("session.archive", &["ctrl+a"]),
];

const DIALOG: &[Row] = &[
    ("permission.option_1", &["1"]),
    ("permission.option_2", &["2"]),
    ("permission.option_3", &["3"]),
    ("permission.option_4", &["4"]),
    ("permission.option_5", &["5"]),
    ("permission.option_6", &["6"]),
    ("permission.option_7", &["7"]),
    ("permission.option_8", &["8"]),
    ("permission.option_9", &["9"]),
    ("permission.allow_once", &["y"]),
    ("permission.allow_always", &["a"]),
    ("permission.reject_once", &["n"]),
    ("permission.reject_always", &["d"]),
    ("permission.full_view", &["ctrl+f"]),
    ("list.up", &["up"]),
    ("list.down", &["down"]),
    ("list.accept", &["enter"]),
];

const FORM: &[Row] = &[
    ("form.next", &["tab", "down"]),
    ("form.previous", &["shift+tab", "up"]),
    ("form.toggle", &["space"]),
    ("form.accept", &["enter"]),
    ("form.cancel", &["esc"]),
    ("form.scroll_down", &["ctrl+d"]),
    ("form.scroll_up", &["ctrl+u"]),
];

const VIEWER: &[Row] = &[
    ("view.down", &["j", "down"]),
    ("view.up", &["k", "up"]),
    ("view.half_down", &["ctrl+d", "pagedown", "space"]),
    ("view.half_up", &["ctrl+u", "pageup"]),
    ("view.top", &["g", "home"]),
    ("view.bottom", &["shift+g", "end"]),
    ("view.previous_prompt", &["{"]),
    ("view.next_prompt", &["}"]),
    ("view.previous_tool", &["["]),
    ("view.next_tool", &["]"]),
    ("view.toggle_item", &["enter"]),
    ("view.toggle_all", &["a"]),
    ("view.search", &["/"]),
    ("view.search_next", &["n"]),
    ("view.search_previous", &["shift+n"]),
    ("view.copy_item", &["y"]),
    ("view.copy_code", &["c"]),
    ("view.open_editor", &["v"]),
    ("view.cancel_item", &["x"]),
    ("view.open_subagent", &["o"]),
    ("view.fork_here", &["f"]),
    ("view.next_section", &["tab"]),
    ("view.close", &["q", "esc"]),
];

const REVIEW: &[Row] = &[
    ("review.down", &["j", "down"]),
    ("review.up", &["k", "up"]),
    ("review.half_down", &["ctrl+d", "pagedown"]),
    ("review.half_up", &["ctrl+u", "pageup"]),
    ("review.next_hunk", &["]"]),
    ("review.previous_hunk", &["["]),
    ("review.next_file", &["n"]),
    ("review.previous_file", &["p"]),
    ("review.comment", &["c", "enter"]),
    ("review.delete_comment", &["d"]),
    ("review.submit", &["s"]),
    ("review.copy", &["y"]),
    ("review.close", &["q", "esc"]),
];

const CONFIRM: &[Row] = &[
    ("confirm.yes", &["y", "enter"]),
    ("confirm.no", &["n", "esc"]),
    ("confirm.toggle", &["space"]),
    ("list.up", &["up"]),
    ("list.down", &["down"]),
];

#[test]
fn the_registry_has_each_action_of_the_client_command_table() {
    for (id, slash, argument) in CLIENT {
        let action = action::action(id).unwrap_or_else(|| panic!("no action {id}"));

        assert_eq!(action.slash, *slash, "{id}");
        assert_eq!(action.argument, *argument, "{id}");
        assert!(action.command, "{id} is a row of the client command table");
    }
    let rows = action::actions().iter().filter(|a| a.command).count();
    assert_eq!(rows, CLIENT.len());
}

#[test]
fn each_action_has_an_id_of_the_form_area_verb_and_a_description_of_one_line() {
    let mut seen = std::collections::HashSet::new();
    for action in action::actions() {
        let (area, verb) = action.id.split_once('.').expect("an ID has a dot");

        let word = |text: &str| {
            !text.is_empty()
                && text
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c == '_' || c.is_ascii_digit())
        };
        assert!(word(area) && word(verb), "{}", action.id);
        assert!(
            seen.insert(action.id),
            "{} is twice in the registry",
            action.id
        );
        assert!(!action.description.is_empty() && !action.description.contains('\n'));
    }
}

#[test]
fn no_context_has_a_default_key_for_two_actions() {
    for context in Context::ALL {
        let mut keys = std::collections::HashMap::new();
        for action in action::actions() {
            for (_, names) in action.defaults.iter().filter(|(c, _)| *c == context) {
                for name in *names {
                    let key = Key::parse(name).unwrap_or_else(|_| panic!("{name} is valid"));
                    let other = keys.insert(key, action.id);
                    assert_eq!(other, None, "{name} in {context:?}");
                }
            }
        }
    }
}

#[test]
fn a_key_that_the_context_does_not_bind_goes_to_the_global_context() {
    assert_eq!(run(Context::Sessions, "f12"), Some("app.protocol_log"));
}

#[test]
fn a_default_key_of_the_context_hides_a_default_key_of_the_global_context() {
    // The default keys of `global` and of the viewer share `pageup`.
    assert_eq!(run(Context::Global, "pageup"), Some("transcript.scroll_up"));
    assert_eq!(run(Context::Viewer, "pageup"), Some("view.half_up"));
}

#[test]
fn a_key_that_the_user_binds_in_global_does_not_take_the_default_key_of_a_context() {
    let (keymap, _) = configured("global", &[("app.cancel_or_quit", &["ctrl+d"])]);

    assert_eq!(
        run_in(&keymap, Context::Global, "ctrl+d"),
        Some(CANCEL_OR_QUIT)
    );
    assert_eq!(
        run_in(&keymap, Context::Viewer, "ctrl+d"),
        Some("view.half_down")
    );
    assert_eq!(
        run_in(&keymap, Context::Composer, "ctrl+d"),
        Some("edit.delete_forward_or_quit")
    );
}

#[test]
fn a_letter_in_the_composer_is_text() {
    let key = Key::parse("q").unwrap();

    assert_eq!(
        Keymap::default().dispatch(Context::Composer, key),
        Dispatch::Text('q')
    );
}

#[test]
fn a_letter_in_the_viewer_runs_its_action() {
    assert_eq!(run(Context::Viewer, "q"), Some("view.close"));
}

#[test]
fn a_key_that_makes_a_character_never_runs_a_global_action_in_a_text_view() {
    let (keymap, _) = configured("global", &[("app.help", &["q"])]);
    let key = Key::parse("q").unwrap();

    assert_eq!(keymap.dispatch(Context::Composer, key), Dispatch::Text('q'));
    assert_eq!(keymap.dispatch(Context::List, key), Dispatch::Text('q'));
    assert_eq!(run_in(&keymap, Context::Viewer, "q"), Some("view.close"));
    assert_eq!(run_in(&keymap, Context::Dialog, "q"), Some("app.help"));
}

#[test]
fn an_upper_case_letter_is_the_letter_with_shift() {
    let (keymap, notes) = configured("viewer", &[("view.bottom", &["shift+g"])]);

    assert_eq!(notes, []);
    assert_eq!(Key::parse("G"), Key::parse("shift+g"));
    assert_eq!(run_in(&keymap, Context::Viewer, "G"), Some("view.bottom"));
}

#[test]
fn a_key_name_has_the_modifiers_in_order_and_names_in_lower_case() {
    for name in [
        "ctrl+k",
        "alt+.",
        "shift+tab",
        "ctrl+alt+shift+f12",
        "+",
        "ctrl++",
        "space",
        "pageup",
        "alt+_",
        "{",
        "é",
    ] {
        let key = Key::parse(name).unwrap_or_else(|_| panic!("{name} is valid"));

        assert_eq!(key.name(), name);
    }
    for name in [
        "",
        "ctrl+",
        "Ctrl+k",
        "alt+ctrl+k",
        "ctrl+ctrl+k",
        "ctrl+escape",
        "f0",
        "f13",
        "f01",
        "ab",
        " ",
        "ctrl+ ",
        "Enter",
    ] {
        assert!(Key::parse(name).is_err(), "{name:?} is not valid");
    }
    assert_eq!(
        Key::parse("shift+g").unwrap(),
        Key::new(Modifiers::NONE, KeyCode::Char('G'))
    );
}

#[test]
fn each_key_of_the_global_key_table_runs_its_action() {
    assert_table(Context::Global, GLOBAL);
    assert_table(Context::Composer, GLOBAL);
}

#[test]
fn ctrl_p_in_the_composer_runs_the_palette_action() {
    assert_eq!(run(Context::Composer, "ctrl+p"), Some("app.palette"));
}

#[test]
fn each_key_of_the_composer_key_table_runs_its_action() {
    assert_table(Context::Composer, COMPOSER);
}

#[test]
fn ctrl_j_runs_the_line_break_and_not_the_submit() {
    assert_eq!(run(Context::Composer, "ctrl+j"), Some("prompt.newline"));
}

#[test]
fn ctrl_x_runs_send_now() {
    assert_eq!(run(Context::Composer, "ctrl+x"), Some("prompt.send_now"));
}

#[test]
fn each_key_of_the_list_key_table_runs_its_action() {
    assert_table(Context::List, LIST);
}

#[test]
fn each_key_of_the_popup_key_table_runs_its_action() {
    assert_table(Context::Popup, POPUP);
}

#[test]
fn the_popup_has_the_navigation_keys_of_the_list_and_no_other_list_key() {
    assert_eq!(run(Context::Popup, "down"), Some("list.down"));
    assert_eq!(run(Context::Popup, "esc"), Some("list.cancel"));
    // The keys of the queue are not for a popup: they go to the composer.
    assert_eq!(run(Context::Popup, "delete"), Some("edit.delete_forward"));
}

#[test]
fn the_letter_x_in_a_list_is_text_and_ctrl_x_stops_a_subagent() {
    let key = Key::parse("x").unwrap();

    assert_eq!(
        Keymap::default().dispatch(Context::List, key),
        Dispatch::Text('x')
    );
    assert_eq!(run(Context::List, "ctrl+x"), Some("subagent.cancel"));
}

#[test]
fn a_letter_in_a_popup_is_text_for_the_draft() {
    let key = Key::parse("s").unwrap();

    assert_eq!(
        Keymap::default().dispatch(Context::Popup, key),
        Dispatch::Text('s')
    );
}

#[test]
fn backspace_in_a_popup_goes_to_the_composer() {
    assert_eq!(run(Context::Popup, "backspace"), Some("edit.delete_back"));
}

#[test]
fn a_key_of_neither_the_popup_nor_the_composer_goes_to_the_global_context() {
    assert_eq!(run(Context::Popup, "ctrl+p"), Some("app.palette"));
}

#[test]
fn each_key_of_the_session_list_key_table_runs_its_action() {
    assert_table(Context::Sessions, SESSIONS);
    // The session list also has the keys of the list context.
    assert_eq!(run(Context::Sessions, "up"), Some("list.up"));
    assert_eq!(run(Context::Sessions, "enter"), Some("list.accept"));
}

#[test]
fn each_key_of_the_dialog_key_table_runs_its_action() {
    assert_table(Context::Dialog, DIALOG);
}

#[test]
fn each_key_of_the_form_key_table_runs_its_action() {
    assert_table(Context::Form, FORM);
}

#[test]
fn each_key_of_the_viewer_key_table_runs_its_action() {
    assert_table(Context::Viewer, VIEWER);
}

#[test]
fn each_key_of_the_review_key_table_runs_its_action() {
    assert_table(Context::Review, REVIEW);
}

#[test]
fn each_key_of_the_confirmation_key_table_runs_its_action() {
    assert_table(Context::Confirm, CONFIRM);
}

#[test]
fn a_digit_in_a_confirmation_runs_no_action() {
    assert_eq!(run(Context::Confirm, "1"), None);
    // The permission actions have no key in a confirmation.
    assert_eq!(run(Context::Confirm, "y"), Some("confirm.yes"));
}

#[test]
fn a_configured_key_replaces_the_default_keys_of_the_action() {
    let (keymap, notes) = configured("global", &[("app.palette", &["f5"])]);

    assert_eq!(notes, []);
    for context in [Context::Global, Context::Composer, Context::Popup] {
        assert_eq!(run_in(&keymap, context, "f5"), Some("app.palette"));
        assert_eq!(run_in(&keymap, context, "ctrl+p"), None);
    }
}

#[test]
fn an_empty_list_leaves_the_action_with_no_key() {
    let (keymap, notes) = configured("global", &[("session.new", &[])]);

    assert_eq!(notes, []);
    assert_eq!(run_in(&keymap, Context::Composer, "ctrl+n"), None);
    assert_eq!(keymap.first_key("session.new"), None);
    assert_eq!(
        Keymap::default().first_key("session.new"),
        Some(Key::ctrl('n'))
    );
}

#[test]
fn a_key_that_the_user_binds_loses_its_default_action() {
    let (keymap, notes) = configured("global", &[("session.list", &["ctrl+n"])]);

    assert_eq!(notes, []);
    assert_eq!(
        run_in(&keymap, Context::Composer, "ctrl+n"),
        Some("session.list")
    );
    assert_eq!(keymap.keys(Context::Global, "session.new"), []);
}

#[test]
fn a_binding_in_one_context_changes_no_other_context() {
    let (keymap, _) = configured("viewer", &[("view.close", &["ctrl+q"])]);

    assert_eq!(
        run_in(&keymap, Context::Viewer, "ctrl+q"),
        Some("view.close")
    );
    assert_eq!(run_in(&keymap, Context::Viewer, "q"), None);
    assert_eq!(run_in(&keymap, Context::Review, "q"), Some("review.close"));
}

#[test]
fn an_unknown_action_gives_a_warning_and_changes_nothing() {
    let (keymap, notes) = configured("global", &[("app.fly", &["ctrl+k"])]);

    assert_eq!(texts(&notes), ["keys.global: unknown action app.fly"]);
    assert_eq!(
        run_in(&keymap, Context::Composer, "ctrl+p"),
        Some("app.palette")
    );
    assert_eq!(
        run_in(&keymap, Context::Composer, "ctrl+k"),
        Some("edit.kill_line_end")
    );
}

#[test]
fn an_unknown_context_gives_a_warning() {
    let entries = KeyEntries::from([("app.palette".to_string(), vec!["ctrl+k".to_string()])]);

    let (keymap, notes) = Keymap::new(&BTreeMap::from([("popup2".to_string(), entries)]));

    assert_eq!(texts(&notes), ["keys.popup2: unknown context"]);
    assert_eq!(
        run_in(&keymap, Context::Global, "ctrl+p"),
        Some("app.palette")
    );
}

#[test]
fn an_entry_with_an_invalid_key_name_is_ignored_and_the_others_apply() {
    let (keymap, notes) = configured(
        "global",
        &[
            ("app.palette", &["ctrl+k", "Ctrl+X"]),
            ("session.list", &["ctrl+l"]),
        ],
    );

    assert_eq!(
        texts(&notes),
        ["keys.global: app.palette: invalid key name Ctrl+X"]
    );
    assert_eq!(
        run_in(&keymap, Context::Global, "ctrl+p"),
        Some("app.palette")
    );
    assert_eq!(run_in(&keymap, Context::Global, "ctrl+k"), None);
    assert_eq!(
        run_in(&keymap, Context::Global, "ctrl+l"),
        Some("session.list")
    );
}

// Scenario: keymap > Faults in the key configuration > One key for two actions
#[test]
fn one_key_for_two_actions_runs_none_of_them() {
    let (keymap, notes) = configured(
        "global",
        &[
            ("app.palette", &["ctrl+k"]),
            ("session.list", &["ctrl+k", "f9"]),
        ],
    );

    assert_eq!(
        texts(&notes),
        ["keys.global: ctrl+k is bound to app.palette and session.list"]
    );
    assert_eq!(run_in(&keymap, Context::Global, "ctrl+k"), None);
    // The other keys of the entries apply.
    assert_eq!(run_in(&keymap, Context::Global, "f9"), Some("session.list"));
}

// Scenario: keymap > A key to quit always exists > User removes the quit key
#[test]
fn ctrl_c_stays_when_the_user_removes_the_quit_key() {
    let mut settings = Settings::default();
    settings.keys.insert(
        "global".into(),
        KeyEntries::from([(CANCEL_OR_QUIT.to_string(), vec![])]),
    );
    let mut state = State::new(settings, Vec::new());

    state.update(Event::Key(Key::ctrl('c')));
    state.update(Event::Key(Key::ctrl('c')));

    assert_eq!(state.exit(), Some(Exit::Quit));
    assert_eq!(
        texts(state.notes()),
        ["keys.global: app.cancel_or_quit has no key: ctrl+c stays"]
    );
}

#[test]
fn the_quit_key_takes_ctrl_c_from_another_action() {
    let (keymap, notes) = configured(
        "global",
        &[(CANCEL_OR_QUIT, &[]), ("session.list", &["ctrl+c"])],
    );

    assert_eq!(notes.len(), 1);
    assert_eq!(
        run_in(&keymap, Context::Global, "ctrl+c"),
        Some(CANCEL_OR_QUIT)
    );
}

#[test]
fn the_state_gives_the_notes_of_the_key_configuration() {
    let mut settings = Settings::default();
    settings.keys.insert(
        "global".into(),
        KeyEntries::from([("app.fly\u{1b}".to_string(), vec!["ctrl+k".to_string()])]),
    );

    let state = State::new(settings, Vec::new());

    assert_eq!(state.notes().len(), 1);
    assert!(!state.notes()[0].text.contains('\u{1b}'));
}

/// The entries of one context: each action and its keys.
type ContextEntries<'a> = (&'a str, &'a [(&'a str, &'a [&'a str])]);

/// The keymap of the entries of several contexts.
fn configured_in(contexts: &[ContextEntries]) -> Keymap {
    let map = contexts
        .iter()
        .map(|(context, entries)| {
            let entries: KeyEntries = entries
                .iter()
                .map(|(action, keys)| {
                    (
                        action.to_string(),
                        keys.iter().map(|key| key.to_string()).collect(),
                    )
                })
                .collect();
            (context.to_string(), entries)
        })
        .collect();
    Keymap::new(&map).0
}

// Scenario: status-line > Keys in the hints > Changed key
#[test]
fn a_changed_key_is_the_key_of_its_hint() {
    let keymap = configured_in(&[("composer", &[("prompt.newline", &["alt+n"])])]);
    let hints: Vec<lott_core::Hint> = [("prompt.submit", "send"), ("prompt.newline", "new line")]
        .into_iter()
        .filter_map(|(id, verb)| keymap.hint(Context::Composer, id, verb, |_| false))
        .collect();
    assert_eq!(lott_core::join_hints(&hints), "Enter send  Alt+N new line");
}

// Scenario: status-line > Keys in the hints > Action with no key
#[test]
fn an_action_with_no_key_has_no_hint() {
    let keymap = configured_in(&[("composer", &[("prompt.newline", &[])])]);
    assert_eq!(
        keymap.hint(Context::Composer, "prompt.newline", "new line", |_| false),
        None
    );
}

// Scenario: status-line > Keys in the hints > Last key of the list
#[test]
fn the_hint_key_is_the_last_key_of_the_list() {
    let hint = Keymap::default()
        .hint(Context::Composer, "prompt.newline", "new line", |_| false)
        .expect("a hint");
    assert_eq!(hint.to_string(), "Ctrl+J new line");
}

// Scenario: status-line > Keys in the hints > Last key that runs the action
#[test]
fn the_hint_key_in_a_text_field_is_the_last_key_that_does_not_edit_the_text() {
    let keymap = Keymap::default();
    let in_text = keymap
        .hint_key(Context::Form, "form.next", |key| key.edits_text())
        .expect("a key");
    assert_eq!(in_text.hint_label(), "Tab");
    // Outside a text field, the last key of the list runs the action.
    let elsewhere = keymap
        .hint_key(Context::Form, "form.next", |_| false)
        .expect("a key");
    assert_eq!(elsewhere.hint_label(), "Down");
}

// Scenario: status-line > Keys in the hints > Changed key of a confirmation
#[test]
fn the_hints_of_a_confirmation_name_its_changed_keys() {
    let keymap = configured_in(&[(
        "confirm",
        &[("confirm.yes", &["f5"]), ("confirm.no", &["f6"])],
    )]);
    let hints: Vec<lott_core::Hint> = [("confirm.yes", "quit"), ("confirm.no", "stay")]
        .into_iter()
        .filter_map(|(id, verb)| keymap.hint(Context::Confirm, id, verb, |_| false))
        .collect();
    assert_eq!(lott_core::join_hints(&hints), "F5 quit  F6 stay");
}

// Scenario: status-line > Key names in the hints > Key in the status row
#[test]
fn the_interrupt_hint_names_the_last_key_of_its_list() {
    let keymap = configured_in(&[("global", &[("app.interrupt", &["esc", "ctrl+g"])])]);
    // The hint of a global action names its key from the global context.
    let hint = keymap
        .hint(Context::Global, "app.interrupt", "interrupt", |_| false)
        .expect("a hint");
    assert_eq!(hint.to_string(), "Ctrl+G interrupt");
}

// Requirement: status-line > Key names in the hints (a pair of actions)
#[test]
fn a_pair_of_actions_has_one_hint_with_its_two_keys() {
    let keymap = configured_in(&[(
        "viewer",
        &[("view.previous_tool", &["["]), ("view.next_tool", &["]"])],
    )]);
    let hint = keymap
        .pair_hint(
            Context::Viewer,
            ("view.previous_tool", "view.next_tool"),
            "tool",
            |_| false,
        )
        .expect("a hint");
    assert_eq!(hint.to_string(), "[ ] tool");
}
