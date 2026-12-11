//! The `icons` capability, proved on the icon table, the detection and the
//! state.

use lott_core::State;
use lott_core::icons::{Icon, IconEnvironment, IconForm, find_form};
use lott_core::settings::{Icons, Settings};

/// The icon table: the Nerd Font code point, the Unicode form and the ASCII form.
const ICON_TABLE: [(Icon, char, &str, &str); 30] = [
    (Icon::User, '\u{F0013}', "»", ">"),
    (Icon::Agent, '\u{F167A}', "◇", "~"),
    (Icon::Thought, '\u{F1345}', "∴", ":"),
    (Icon::Question, '\u{F1739}', "?", "?"),
    (Icon::Permission, '\u{F0BC5}', "⚑", "!"),
    (Icon::ToolRead, '\u{F09EE}', "≡", "r"),
    (Icon::ToolEdit, '\u{F0CB6}', "✎", "e"),
    (Icon::ToolDelete, '\u{F09E7}', "⌫", "d"),
    (Icon::ToolMove, '\u{F1031}', "⇄", "m"),
    (Icon::ToolSearch, '\u{F0349}', "⌕", "s"),
    (Icon::ToolExecute, '\u{F07B7}', "▷", "$"),
    (Icon::ToolFetch, '\u{F059F}', "⇣", "f"),
    (Icon::ModeSwitch, '\u{F1396}', "◐", "%"),
    (Icon::ToolOther, '\u{F0BE0}', "•", "t"),
    (Icon::Subagent, '\u{F14DD}', "◈", "&"),
    (Icon::Image, '\u{F0976}', "▣", "i"),
    (Icon::Audio, '\u{F057E}', "♪", "a"),
    (Icon::ResourceLink, '\u{F03CC}', "↗", "^"),
    (Icon::Folded, '\u{F0142}', "▸", ">"),
    (Icon::Open, '\u{F0140}', "▾", "v"),
    (Icon::Send, '\u{F1165}', "⏎", "<"),
    (Icon::Pending, '\u{F0766}', "○", "o"),
    (Icon::InProgress, '\u{F0772}', "●", "*"),
    (Icon::Completed, '\u{F05E1}', "✓", "+"),
    (Icon::Failed, '\u{F015A}', "✗", "x"),
    (Icon::Cancelled, '\u{F073A}', "⊘", "-"),
    (Icon::Stopped, '\u{F0667}', "◌", "."),
    (Icon::Paused, '\u{F03E6}', "‖", "="),
    (Icon::Fork, '\u{F0617}', "⑂", "Y"),
    (Icon::Installed, '\u{F05E0}', "●", "*"),
];

fn environment(pairs: &[(&str, &str)]) -> IconEnvironment {
    let mut environment = IconEnvironment::default();
    for (name, value) in pairs {
        let value = Some((*value).to_owned());
        match *name {
            "TERM_PROGRAM" => environment.term_program = value,
            "TERM" => environment.term = value,
            "KITTY_WINDOW_ID" => environment.kitty_window_id = value,
            "TMUX" => environment.tmux = value,
            other => panic!("no variable {other}"),
        }
    }
    environment
}

// Scenario: icons > Icon set > Icon table
#[test]
fn each_icon_has_the_character_of_its_row_in_each_form() {
    assert_eq!(Icon::ALL.len(), ICON_TABLE.len(), "one row for each icon");
    for (icon, nerd, unicode, ascii) in ICON_TABLE {
        assert_eq!(icon.glyph(IconForm::Nerd), nerd.to_string(), "{icon:?}");
        assert_eq!(icon.glyph(IconForm::Unicode), unicode, "{icon:?}");
        assert_eq!(icon.glyph(IconForm::Ascii), ascii, "{icon:?}");
    }
}

// Scenario: icons > Icon set > Agent icon in each form
#[test]
fn the_agent_icon_has_its_three_forms() {
    let forms: Vec<&str> = [IconForm::Nerd, IconForm::Unicode, IconForm::Ascii]
        .into_iter()
        .map(|form| Icon::Agent.glyph(form))
        .collect();
    assert_eq!(forms, ["\u{F167A}", "◇", "~"]);
}

// Scenario: icons > Icon setting > Forced Nerd Font icons
#[test]
fn the_setting_nerd_gives_the_nerd_form_in_each_terminal() {
    let apple = environment(&[("TERM_PROGRAM", "Apple_Terminal")]);
    assert_eq!(find_form(Icons::Nerd, false, &apple), IconForm::Nerd);
}

// Scenario: icons > Icon setting > Forced Unicode icons
#[test]
fn the_setting_unicode_gives_the_unicode_form_in_ghostty() {
    let ghostty = environment(&[("TERM_PROGRAM", "ghostty")]);
    assert_eq!(
        find_form(Icons::Unicode, false, &ghostty),
        IconForm::Unicode
    );
}

// Scenario: icons > Icon setting > Icon setting at a reload
#[test]
fn a_reload_with_a_new_icon_setting_draws_the_screen_again_with_the_new_form() {
    let mut settings = Settings::default();
    settings.ui.icons = Icons::Unicode;
    let mut state = State::new(settings, Vec::new());
    state.set_theme_files(Vec::new());
    assert_eq!(state.icon_form(), IconForm::Unicode);
    let before = state.redraws();

    let mut changed = Settings::default();
    changed.ui.icons = Icons::Nerd;
    state.apply_reload(changed, Vec::new(), None);

    assert_eq!(state.icon_form(), IconForm::Nerd);
    assert!(
        state.redraws() > before,
        "the loop draws the full screen again"
    );
}

// Scenario: icons > Detection of the Nerd Font symbols > Detection table
#[test]
fn the_environment_selects_the_form_of_each_row() {
    let rows: [(&str, &str, IconForm); 8] = [
        ("TERM_PROGRAM", "ghostty", IconForm::Nerd),
        ("TERM", "xterm-ghostty", IconForm::Nerd),
        ("KITTY_WINDOW_ID", "1", IconForm::Nerd),
        ("TERM", "xterm-kitty", IconForm::Nerd),
        ("TERM_PROGRAM", "WezTerm", IconForm::Nerd),
        ("TERM_PROGRAM", "iTerm.app", IconForm::Unicode),
        ("TERM", "alacritty", IconForm::Unicode),
        ("TERM", "xterm-256color", IconForm::Unicode),
    ];
    for (name, value, form) in rows {
        let found = find_form(Icons::Auto, false, &environment(&[(name, value)]));
        assert_eq!(found, form, "{name}={value}");
    }
}

// Scenario: icons > Icons inside tmux > kitty variable inside tmux
#[test]
fn a_kitty_variable_inside_tmux_gives_the_unicode_form() {
    let inside = environment(&[
        ("KITTY_WINDOW_ID", "1"),
        ("TMUX", "/tmp/tmux-1000/default,123,0"),
    ]);
    assert_eq!(find_form(Icons::Auto, false, &inside), IconForm::Unicode);
    let program = environment(&[("TERM_PROGRAM", "tmux"), ("TERM", "xterm-kitty")]);
    assert_eq!(find_form(Icons::Auto, false, &program), IconForm::Unicode);
}

// Scenario: icons > Icons inside tmux > Forced icons inside tmux
#[test]
fn the_setting_nerd_wins_inside_tmux() {
    let inside = environment(&[("TMUX", "/tmp/tmux-1000/default,123,0")]);
    assert_eq!(find_form(Icons::Nerd, false, &inside), IconForm::Nerd);
}

// Scenario: icons > ASCII icons > ASCII wins over the icon setting
#[test]
fn ascii_wins_over_the_icon_setting() {
    let mut settings = Settings::default();
    settings.ui.ascii = true;
    settings.ui.icons = Icons::Nerd;
    let mut state = State::new(settings, Vec::new());
    state.set_theme_files(Vec::new());
    assert_eq!(state.icon_form(), IconForm::Ascii);
    assert_eq!(Icon::User.glyph(state.icon_form()), ">");
    for icon in Icon::ALL {
        let glyph = icon.glyph(IconForm::Ascii);
        assert!(
            glyph.chars().all(|c| (' '..='~').contains(&c)),
            "{icon:?}: {glyph}"
        );
    }
}

// ---- Icons of the rows ----

use std::path::PathBuf;
use std::time::SystemTime;

use lott_core::AgentEvent;
use lott_core::Event;
use lott_core::model::{
    ChildState, Field, ReportedState, SessionEvent, SessionUpdate, SubagentUpdate, ToolCallId,
    ToolCallUpdate, ToolKind, ToolStatus,
};

fn state_in(form: &str) -> State {
    let mut settings = Settings::default();
    settings.transcript.detail = lott_core::settings::Detail::Compact;
    match form {
        "nerd" => settings.ui.icons = Icons::Nerd,
        "unicode" => settings.ui.icons = Icons::Unicode,
        _ => settings.ui.ascii = true,
    }
    let mut state = State::new(settings, Vec::new());
    state.update(Event::Agent(AgentEvent::Session(SessionEvent::Opened {
        id: "s1".into(),
        cwd: PathBuf::from("/work"),
        additional_directories: Vec::new(),
    })));
    state
}

fn update(update: SessionUpdate) -> Event {
    Event::Agent(AgentEvent::Session(SessionEvent::Update {
        session: "s1".into(),
        time: Some(SystemTime::UNIX_EPOCH),
        update,
    }))
}

fn call(id: &str, title: &str, kind: ToolKind) -> SessionUpdate {
    SessionUpdate::ToolCall(Box::new(ToolCallUpdate {
        id: ToolCallId::from(id),
        title: Field::Value(title.into()),
        kind: Field::Value(kind),
        status: Field::Value(ToolStatus::Completed),
        ..ToolCallUpdate::default()
    }))
}

/// The icon in the gutter of the first row that has `text`, or that starts
/// the item that has it.
fn gutter_of(state: &State, text: &str) -> String {
    state
        .transcript_frame(80, 200)
        .rows
        .into_iter()
        .find(|row| row.plain_text().contains(text))
        .and_then(|row| row.gutter.map(|gutter| gutter.text))
        .unwrap_or_else(|| panic!("no row with {text:?}"))
}

// Scenario: icons > Icon set > Icons of the new rows
#[test]
fn icons_of_the_new_rows() {
    for (form, search, switch, subagent) in [
        ("nerd", "\u{F0349}", "\u{F1396}", "\u{F14DD}"),
        ("unicode", "⌕", "◐", "◈"),
        ("ascii", "s", "%", "&"),
    ] {
        let mut state = state_in(form);
        state.update(update(call("t1", "Search port", ToolKind::Search)));
        state.update(update(call("t2", "Switch to plan", ToolKind::SwitchMode)));
        state.update(update(SessionUpdate::Subagent(Box::new(SubagentUpdate {
            session: "c1".into(),
            title: Field::Value("Scout".into()),
            state: Field::Value(ChildState {
                state: ReportedState::Running,
                stop_reason: None,
            }),
            ..SubagentUpdate::default()
        }))));

        assert_eq!(gutter_of(&state, "Search port"), search, "{form}");
        assert_eq!(gutter_of(&state, "Switch to plan"), switch, "{form}");
        assert_eq!(gutter_of(&state, "Scout"), subagent, "{form}");
    }
}

// Scenario: icons > Icon set > No icon of a run
#[test]
fn no_icon_of_a_run() {
    for icon in Icon::ALL {
        let name = format!("{icon:?}").to_lowercase();
        assert!(!name.contains("run"), "{icon:?}");
    }
    assert_eq!(Icon::ALL.len(), ICON_TABLE.len());
}

// Scenario: icons > Fork icon > Fork icon table
#[test]
fn the_fork_icon_has_the_character_of_its_row_in_each_form() {
    assert_eq!(Icon::Fork.glyph(IconForm::Nerd), "\u{F0617}");
    assert_eq!(Icon::Fork.glyph(IconForm::Unicode), "⑂");
    assert_eq!(Icon::Fork.glyph(IconForm::Ascii), "Y");
}

// Scenario: icons > Fork icon > Width of the fork icon
#[test]
fn the_fork_icon_takes_one_column_in_each_form() {
    for form in [IconForm::Nerd, IconForm::Unicode, IconForm::Ascii] {
        let glyph = Icon::Fork.glyph(form);
        assert_eq!(lott_core::safety::display_width(glyph), 1, "{form:?}");
    }
}
