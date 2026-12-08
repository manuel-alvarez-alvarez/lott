//! The decoding of the keys of the terminal.

use lott_core::Key;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

fn decode(code: KeyCode, modifiers: KeyModifiers) -> Option<String> {
    lott_tui::key_of(KeyEvent::new(code, modifiers)).map(|key| key.name())
}

fn name_of(code: KeyCode, modifiers: KeyModifiers) -> String {
    decode(code, modifiers).expect("the key has a name")
}

#[test]
fn a_key_with_modifiers_has_its_name_with_the_modifiers_in_order() {
    let all = KeyModifiers::CONTROL | KeyModifiers::ALT | KeyModifiers::SHIFT;

    assert_eq!(name_of(KeyCode::Char('c'), KeyModifiers::CONTROL), "ctrl+c");
    assert_eq!(name_of(KeyCode::Char('.'), KeyModifiers::ALT), "alt+.");
    assert_eq!(
        name_of(KeyCode::Left, KeyModifiers::CONTROL | KeyModifiers::ALT),
        "ctrl+alt+left"
    );
    assert_eq!(name_of(KeyCode::F(12), all), "ctrl+alt+shift+f12");
}

#[test]
fn an_upper_case_letter_is_the_letter_with_shift() {
    let key = lott_tui::key_of(KeyEvent::new(KeyCode::Char('G'), KeyModifiers::SHIFT));

    assert_eq!(key, Key::parse("G").ok());
    assert_eq!(key, Key::parse("shift+g").ok());
    // A terminal can send the upper case letter with no modifier.
    assert_eq!(name_of(KeyCode::Char('G'), KeyModifiers::NONE), "shift+g");
}

#[test]
fn shift_is_not_part_of_a_character_that_is_not_a_letter() {
    assert_eq!(name_of(KeyCode::Char('{'), KeyModifiers::SHIFT), "{");
}

#[test]
fn the_back_tab_is_shift_tab() {
    assert_eq!(name_of(KeyCode::BackTab, KeyModifiers::SHIFT), "shift+tab");
    assert_eq!(name_of(KeyCode::BackTab, KeyModifiers::NONE), "shift+tab");
}

#[test]
fn the_space_character_is_the_key_space() {
    assert_eq!(name_of(KeyCode::Char(' '), KeyModifiers::NONE), "space");
}

#[test]
fn the_byte_that_a_terminal_sends_for_ctrl_underscore_is_ctrl_underscore() {
    // Crossterm reads the byte 0x1f as `ctrl+7`.
    assert_eq!(name_of(KeyCode::Char('7'), KeyModifiers::CONTROL), "ctrl+_");
}

#[test]
fn each_named_key_has_its_name() {
    for (code, name) in [
        (KeyCode::Enter, "enter"),
        (KeyCode::Esc, "esc"),
        (KeyCode::Tab, "tab"),
        (KeyCode::Backspace, "backspace"),
        (KeyCode::Delete, "delete"),
        (KeyCode::Insert, "insert"),
        (KeyCode::Up, "up"),
        (KeyCode::Down, "down"),
        (KeyCode::Left, "left"),
        (KeyCode::Right, "right"),
        (KeyCode::Home, "home"),
        (KeyCode::End, "end"),
        (KeyCode::PageUp, "pageup"),
        (KeyCode::PageDown, "pagedown"),
        (KeyCode::F(1), "f1"),
    ] {
        assert_eq!(name_of(code, KeyModifiers::NONE), name);
    }
}

#[test]
fn a_key_without_a_name_gives_nothing() {
    assert_eq!(decode(KeyCode::F(13), KeyModifiers::NONE), None);
    assert_eq!(decode(KeyCode::CapsLock, KeyModifiers::NONE), None);
    assert_eq!(decode(KeyCode::Null, KeyModifiers::NONE), None);
}
