//! The decoding of a key of the terminal into a key name of `lott`.

use lott_core::{Key, KeyCode, Modifiers};
use ratatui::crossterm::event::{KeyCode as Code, KeyEvent, KeyModifiers};

/// The key that a key event of the terminal stands for, in its normal form.
/// A key that the key names do not cover gives `None`.
pub fn key_of(event: KeyEvent) -> Option<Key> {
    let mut modifiers = Modifiers {
        ctrl: event.modifiers.contains(KeyModifiers::CONTROL),
        alt: event.modifiers.contains(KeyModifiers::ALT),
        shift: event.modifiers.contains(KeyModifiers::SHIFT),
    };
    let code = match event.code {
        Code::Char(c) => {
            // A terminal without the extended keyboard protocol sends the
            // byte 0x1f for `ctrl+_`, and Crossterm reads it as `ctrl+7`.
            let c = if modifiers.ctrl && c == '7' { '_' } else { c };
            // `shift` is part of a character that is not a letter.
            if !c.is_alphabetic() {
                modifiers.shift = false;
            }
            KeyCode::Char(c)
        }
        // The key `shift+tab` is a key of its own for Crossterm.
        Code::BackTab => {
            modifiers.shift = true;
            KeyCode::Tab
        }
        Code::Enter => KeyCode::Enter,
        Code::Esc => KeyCode::Esc,
        Code::Tab => KeyCode::Tab,
        Code::Backspace => KeyCode::Backspace,
        Code::Delete => KeyCode::Delete,
        Code::Insert => KeyCode::Insert,
        Code::Up => KeyCode::Up,
        Code::Down => KeyCode::Down,
        Code::Left => KeyCode::Left,
        Code::Right => KeyCode::Right,
        Code::Home => KeyCode::Home,
        Code::End => KeyCode::End,
        Code::PageUp => KeyCode::PageUp,
        Code::PageDown => KeyCode::PageDown,
        Code::F(n @ 1..=12) => KeyCode::F(n),
        _ => return None,
    };
    Some(Key::new(modifiers, code))
}
