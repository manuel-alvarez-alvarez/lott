//! The default keys of the `keymap` capability, from the bytes that a
//! terminal sends to the action of the registry.
//!
//! Each key of a table of the spec goes the whole way: the bytes go through
//! the decoder of the terminal input, and the key that comes out goes through
//! the key map of the context. The tables below are copies of the tables of
//! the delta spec `keymap`, not of the code.

use std::time::{Duration, Instant};

use lott_core::model::{
    ConfigOption, ConfigValue, LocalId, ReportedState, SelectValue, SessionEvent, SessionUpdate,
    StateReport,
};
use lott_core::shell::{Focus, Overlay};
use lott_core::{
    AgentEvent, Context, Dispatch, Event, Key, KeyCode, Keymap, ModelCommand, Modifiers,
    OptionValue, State,
};
use lott_tui::{Decoded, Decoder, ESC_TIMEOUT};

/// Each row of the queue in the live area: its text, and its fact after `|`.
fn queue_lines(state: &State) -> Vec<String> {
    state
        .queue_rows()
        .into_iter()
        .map(|row| match row.fact {
            Some(fact) => format!("{} | {fact}", row.text),
            None => row.text,
        })
        .collect()
}

/// A row of a key table: the action and its keys.
type Row = (&'static str, &'static [&'static str]);

/// The bytes that a terminal with the extended keyboard protocol sends for
/// `key`: `CSI code ; modifiers u`, or the legacy form of a key with no code
/// point.
fn extended(key: Key) -> Vec<u8> {
    let modifiers = 1
        + u32::from(key.modifiers.shift)
        + 2 * u32::from(key.modifiers.alt)
        + 4 * u32::from(key.modifiers.ctrl);
    let with_modifiers = |code: &str, end: char| -> Vec<u8> {
        if modifiers == 1 {
            format!("\x1b[{code}{end}")
        } else {
            format!("\x1b[{code};{modifiers}{end}")
        }
        .into_bytes()
    };
    let arrow = |end: char| -> Vec<u8> {
        if modifiers == 1 {
            format!("\x1b[{end}").into_bytes()
        } else {
            format!("\x1b[1;{modifiers}{end}").into_bytes()
        }
    };
    match key.code {
        KeyCode::Char(c) => with_modifiers(&u32::from(c).to_string(), 'u'),
        KeyCode::Enter => with_modifiers("13", 'u'),
        KeyCode::Esc => with_modifiers("27", 'u'),
        KeyCode::Tab => with_modifiers("9", 'u'),
        KeyCode::Space => with_modifiers("32", 'u'),
        KeyCode::Backspace => with_modifiers("127", 'u'),
        KeyCode::Up => arrow('A'),
        KeyCode::Down => arrow('B'),
        KeyCode::Right => arrow('C'),
        KeyCode::Left => arrow('D'),
        KeyCode::Home => arrow('H'),
        KeyCode::End => arrow('F'),
        KeyCode::Delete => with_modifiers("3", '~'),
        KeyCode::Insert => with_modifiers("2", '~'),
        KeyCode::PageUp => with_modifiers("5", '~'),
        KeyCode::PageDown => with_modifiers("6", '~'),
        KeyCode::F(n @ 1..=4) => arrow(['P', 'Q', 'R', 'S'][usize::from(n) - 1]),
        KeyCode::F(n) => {
            let code = [15, 17, 18, 19, 20, 21, 23, 24][usize::from(n) - 5];
            with_modifiers(&code.to_string(), '~')
        }
    }
}

/// The bytes that each terminal sends for `key`, with no extended keyboard
/// protocol. `None`: a terminal without the protocol cannot send the key.
fn legacy(key: Key) -> Option<Vec<u8>> {
    let Modifiers { ctrl, alt, shift } = key.modifiers;
    let escape = |mut bytes: Vec<u8>| -> Vec<u8> {
        if alt {
            bytes.insert(0, 0x1b);
        }
        bytes
    };
    match key.code {
        KeyCode::Char(c) if ctrl && !shift => match c {
            'a'..='z' => Some(escape(vec![c as u8 - b'a' + 1])),
            '_' => Some(escape(vec![0x1f])),
            _ => None,
        },
        KeyCode::Char(_) if ctrl => None,
        KeyCode::Char(c) => {
            let c = if shift { c.to_ascii_uppercase() } else { c };
            let mut buffer = [0; 4];
            Some(escape(c.encode_utf8(&mut buffer).as_bytes().to_vec()))
        }
        KeyCode::Space if !ctrl && !shift => Some(escape(vec![b' '])),
        KeyCode::Enter if !ctrl && !shift => Some(escape(vec![b'\r'])),
        KeyCode::Tab if !ctrl && !alt && !shift => Some(vec![b'\t']),
        KeyCode::Tab if shift && !ctrl && !alt => Some(b"\x1b[Z".to_vec()),
        KeyCode::Esc if !ctrl && !alt && !shift => Some(vec![0x1b]),
        KeyCode::Backspace if !ctrl && !shift => Some(escape(vec![0x7f])),
        KeyCode::Space | KeyCode::Enter | KeyCode::Tab | KeyCode::Esc | KeyCode::Backspace => None,
        // The other named keys have the same form with and without the protocol.
        _ => Some(extended(key)),
    }
}

/// The keys that the decoder reads in `bytes`.
fn decode(bytes: &[u8]) -> Vec<Key> {
    let mut decoder = Decoder::new();
    let start = Instant::now();
    let mut out = Vec::new();
    decoder.push(bytes, start, &mut out);
    decoder.flush_timeout(start + ESC_TIMEOUT + Duration::from_millis(1), &mut out);
    out.into_iter()
        .filter_map(|item| match item {
            Decoded::Key(key) => Some(key),
            _ => None,
        })
        .collect()
}

fn key(name: &str) -> Key {
    Key::parse(name).expect("a valid key name")
}

/// The action that the key named `name` runs in `context`, after the bytes
/// of the extended keyboard protocol went through the decoder.
fn run(context: Context, name: &str) -> Option<&'static str> {
    let wanted = key(name);
    assert_eq!(
        decode(&extended(wanted)),
        [wanted],
        "the decoder reads {name}"
    );
    match Keymap::default().dispatch(context, wanted) {
        Dispatch::Action(action) => Some(action.id),
        _ => None,
    }
}

fn assert_table(context: Context, table: &[Row]) {
    for (action, keys) in table {
        for name in *keys {
            assert_eq!(run(context, name), Some(*action), "{name} in {context:?}");
        }
    }
}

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
    ("view.open_media", &["shift+o"]),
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

// Scenario: keymap > Default keys of the global context > Global key table
#[test]
fn each_key_of_the_global_key_table_runs_its_action_in_the_global_context() {
    assert_table(Context::Global, GLOBAL);
}

// Scenario: keymap > Default keys of the composer > Composer key table
#[test]
fn each_key_of_the_composer_key_table_runs_its_action_in_the_composer_context() {
    assert_table(Context::Composer, COMPOSER);
}

// Scenario: keymap > Default keys of the composer > Composer key table
#[test]
fn each_action_of_the_composer_key_table_has_a_key_that_each_terminal_sends() {
    // On a terminal without the protocol, `ESC _` starts an APC string for the
    // decoder, so `alt+_` is no key that each terminal sends. `edit.redo` has
    // a second key.
    let extra: &[Row] = &[("edit.redo", &["alt+shift+z"])];
    for (action, keys) in COMPOSER {
        let more = extra
            .iter()
            .filter(|(id, _)| id == action)
            .flat_map(|(_, k)| *k);
        let sent = keys.iter().chain(more).any(|name| {
            let wanted = key(name);
            legacy(wanted).is_some_and(|bytes| {
                decode(&bytes) == [wanted]
                    && matches!(
                        Keymap::default().dispatch(Context::Composer, wanted),
                        Dispatch::Action(found) if found.id == *action
                    )
            })
        });
        assert!(
            sent,
            "{action} has no key that a terminal without the protocol sends"
        );
    }
}

// Scenario: keymap > Default keys of lists and popups > List key table
#[test]
fn each_key_of_the_list_key_table_runs_its_action_in_the_list_context() {
    assert_table(Context::List, LIST);
}

// Scenario: keymap > Default keys of lists and popups > Popup key table
#[test]
fn each_key_of_the_popup_key_table_runs_its_action_in_the_popup_context() {
    assert_table(Context::Popup, POPUP);
    // The popup has the keys of `list.up` to `list.cancel` and no other key of the list.
    let navigation: Vec<Row> = LIST[..8]
        .iter()
        .filter(|(action, _)| *action != "list.accept")
        .copied()
        .collect();
    assert_table(Context::Popup, &navigation);
    assert_eq!(run(Context::Popup, "delete"), Some("edit.delete_forward"));
}

// Scenario: keymap > Default keys of the session list > Session list key table
#[test]
fn each_key_of_the_session_list_key_table_runs_its_action_in_the_sessions_context() {
    assert_table(Context::Sessions, SESSIONS);
    assert_table(Context::Sessions, &LIST[..8]);
}

// Scenario: keymap > Default keys of dialogs > Dialog key table
#[test]
fn each_key_of_the_dialog_key_table_runs_its_action_in_the_dialog_context() {
    assert_table(Context::Dialog, DIALOG);
}

// Scenario: keymap > Default keys of forms > Form key table
#[test]
fn each_key_of_the_form_key_table_runs_its_action_in_the_form_context() {
    assert_table(Context::Form, FORM);
}

// Scenario: keymap > Default keys of the viewer > Viewer key table
#[test]
fn each_key_of_the_viewer_key_table_runs_its_action_in_the_viewer_context() {
    assert_table(Context::Viewer, VIEWER);
}

// Scenario: keymap > Default keys of the review > Review key table
#[test]
fn each_key_of_the_review_key_table_runs_its_action_in_the_review_context() {
    assert_table(Context::Review, REVIEW);
}

// Scenario: keymap > Default keys of confirmations > Confirmation key table
#[test]
fn each_key_of_the_confirmation_key_table_runs_its_action_in_the_confirm_context() {
    assert_table(Context::Confirm, CONFIRM);
}

/// A state with the session `s1`, which works when `busy`.
fn session(busy: bool) -> State {
    let mut state = State::default();
    state.update(Event::Agent(AgentEvent::Session(SessionEvent::Opened {
        id: "s1".into(),
        cwd: "/work".into(),
        additional_directories: Vec::new(),
    })));
    if busy {
        state.update(Event::Agent(AgentEvent::Session(SessionEvent::Update {
            session: "s1".into(),
            time: None,
            update: SessionUpdate::State(StateReport {
                state: ReportedState::Running,
                stop_reason: None,
                background: None,
            }),
        })));
    }
    state
}

/// Send `bytes` to `state` as a terminal does, and return the keys.
fn send(state: &mut State, bytes: &[u8]) -> Vec<Key> {
    let keys = decode(bytes);
    for key in &keys {
        state.update(Event::Key(*key));
    }
    keys
}

// Scenario: keymap > Default keys of the global context > Palette key
#[test]
fn the_byte_of_ctrl_p_in_the_composer_opens_the_command_palette() {
    let mut state = session(false);

    send(&mut state, &[0x10]);

    assert_eq!(state.focus(), Focus::Overlay(Overlay::Palette));
}

// Scenario: keymap > Default keys of the global context > Mode key
#[test]
fn the_escape_sequence_of_shift_tab_asks_the_agent_for_the_next_mode() {
    let value = |id: &str, name: &str| SelectValue {
        id: id.into(),
        name: name.into(),
        description: None,
        group: None,
    };
    let mut state = State::default();
    state.update(Event::Agent(AgentEvent::Connected {
        name: "Fake Agent".into(),
    }));
    state.take_commands();
    state.update(Event::Agent(AgentEvent::Session(SessionEvent::Started {
        local: LocalId(1),
        id: "s1".into(),
        cwd: "/work".into(),
        additional_directories: Vec::new(),
        config_options: vec![ConfigOption {
            id: "mode".into(),
            name: "Mode".into(),
            description: None,
            category: Some("mode".to_owned()),
            value: ConfigValue::Select {
                current: "default".into(),
                values: vec![value("default", "Default"), value("plan", "Plan")],
            },
        }],
    })));

    let keys = send(&mut state, b"\x1b[Z");

    assert_eq!(keys, [key("shift+tab")]);
    assert_eq!(
        state.take_commands(),
        [ModelCommand::SetOption {
            session: "s1".into(),
            option: "mode".into(),
            value: OptionValue::Select("plan".into()),
        }]
    );
}

// Scenario: keymap > Default keys of the composer > Line break without the extended keyboard protocol
#[test]
fn the_byte_of_ctrl_j_puts_a_line_break_in_the_draft_and_sends_no_prompt() {
    let mut state = session(false);
    send(&mut state, b"one");

    let keys = send(&mut state, &[0x0a]);
    send(&mut state, b"two");

    assert_eq!(keys, [key("ctrl+j")]);
    assert_eq!(state.draft(), "one\ntwo");
    assert_eq!(state.take_submitted(), None);
    assert!(state.take_commands().is_empty());
}

// Scenario: keymap > Default keys of the composer > Send now without the extended keyboard protocol
#[test]
fn the_byte_of_ctrl_x_runs_send_now_while_the_session_is_busy() {
    let mut state = session(true);
    state.take_commands();
    send(&mut state, b"stop");

    let keys = send(&mut state, &[0x18]);

    assert_eq!(keys, [key("ctrl+x")]);
    assert_eq!(state.draft(), "");
    assert_eq!(
        state.take_commands(),
        [ModelCommand::Interrupt("s1".into())]
    );
    assert_eq!(queue_lines(&state), ["stop | queued · Alt+Up edit"]);
}

// Scenario: keymap > Key names > Upper case letter
#[test]
fn the_byte_g_is_the_key_shift_g_of_the_viewer() {
    assert_eq!(decode(b"G"), [key("shift+g")]);
    assert_eq!(decode(b"\x1b[103;2u"), [key("G")]);
    assert_eq!(run(Context::Viewer, "G"), Some("view.bottom"));
}
