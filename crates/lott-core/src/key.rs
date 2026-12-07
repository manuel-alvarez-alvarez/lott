//! Key names: the one form of a key in the key map and in the configuration.
//!
//! The `keymap` capability owns the rules of the names.

use std::fmt;

/// The key of a [`Key`], with no modifier.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum KeyCode {
    /// A printable character. It is never an upper case letter and never a space.
    Char(char),
    Enter,
    Esc,
    Tab,
    Space,
    Backspace,
    Delete,
    Insert,
    Up,
    Down,
    Left,
    Right,
    Home,
    End,
    PageUp,
    PageDown,
    /// A function key, from 1 to 12.
    F(u8),
}

const NAMES: [(&str, KeyCode); 15] = [
    ("enter", KeyCode::Enter),
    ("esc", KeyCode::Esc),
    ("tab", KeyCode::Tab),
    ("space", KeyCode::Space),
    ("backspace", KeyCode::Backspace),
    ("delete", KeyCode::Delete),
    ("insert", KeyCode::Insert),
    ("up", KeyCode::Up),
    ("down", KeyCode::Down),
    ("left", KeyCode::Left),
    ("right", KeyCode::Right),
    ("home", KeyCode::Home),
    ("end", KeyCode::End),
    ("pageup", KeyCode::PageUp),
    ("pagedown", KeyCode::PageDown),
];

/// The modifiers of a key.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Modifiers {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
}

impl Modifiers {
    pub const NONE: Modifiers = Modifiers {
        ctrl: false,
        alt: false,
        shift: false,
    };
    pub const CTRL: Modifiers = Modifiers {
        ctrl: true,
        ..Modifiers::NONE
    };
    pub const ALT: Modifiers = Modifiers {
        alt: true,
        ..Modifiers::NONE
    };
    pub const SHIFT: Modifiers = Modifiers {
        shift: true,
        ..Modifiers::NONE
    };
}

/// A key that the user presses, in its one normal form.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Key {
    pub modifiers: Modifiers,
    pub code: KeyCode,
}

/// A key name that is not valid.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InvalidKeyName(pub String);

impl fmt::Display for InvalidKeyName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "invalid key name {}", self.0)
    }
}

impl Key {
    /// A key in its normal form: an upper case letter is the lower case
    /// letter with `shift`, and the character space is `space`.
    pub fn new(mut modifiers: Modifiers, code: KeyCode) -> Key {
        let code = match code {
            KeyCode::Char(' ') => KeyCode::Space,
            KeyCode::Char(c) if c.is_uppercase() => {
                let mut lower = c.to_lowercase();
                match (lower.next(), lower.next()) {
                    (Some(l), None) => {
                        modifiers.shift = true;
                        KeyCode::Char(l)
                    }
                    _ => code,
                }
            }
            other => other,
        };
        Key { modifiers, code }
    }

    /// A key with no modifier.
    pub fn plain(code: KeyCode) -> Key {
        Key::new(Modifiers::NONE, code)
    }

    /// A character key with `ctrl`.
    pub fn ctrl(c: char) -> Key {
        Key::new(Modifiers::CTRL, KeyCode::Char(c))
    }

    /// The name of the key for the user: `Esc`, `Ctrl+Q`, `PageUp`.
    pub fn label(&self) -> String {
        self.hint_label()
    }

    pub fn name(&self) -> String {
        self.to_string()
    }

    /// The name of the key for a hint: each part has an upper case first
    /// letter, `+` is between the parts, and `pageup` is `PageUp`.
    pub fn hint_label(&self) -> String {
        // A key that is one printable character shows as that character.
        if let Some(c) = self.text().filter(|c| !c.is_whitespace()) {
            return c.to_string();
        }
        self.name()
            .split('+')
            .map(|part| match part {
                "pageup" => "PageUp".to_owned(),
                "pagedown" => "PageDown".to_owned(),
                part => {
                    let mut chars = part.chars();
                    chars.next().map_or_else(String::new, |first| {
                        first.to_uppercase().chain(chars).collect()
                    })
                }
            })
            .collect::<Vec<_>>()
            .join("+")
    }

    /// Read a key name of the configuration file.
    ///
    /// # Errors
    ///
    /// Fails when the name does not follow the rules of the key names.
    pub fn parse(name: &str) -> Result<Key, InvalidKeyName> {
        let invalid = || InvalidKeyName(name.to_owned());
        let mut rest = name;
        let mut modifiers = Modifiers::NONE;
        for (prefix, flag) in [
            ("ctrl+", &mut modifiers.ctrl),
            ("alt+", &mut modifiers.alt),
            ("shift+", &mut modifiers.shift),
        ] {
            if let Some(after) = rest.strip_prefix(prefix).filter(|after| !after.is_empty()) {
                *flag = true;
                rest = after;
            }
        }
        let code = if let Some((_, code)) = NAMES.iter().find(|(text, _)| *text == rest) {
            *code
        } else if let Some(number) = rest.strip_prefix('f').and_then(|n| n.parse::<u8>().ok()) {
            // Only the plain decimal form is a name: `f01` and `f+1` are not.
            if !(1..=12).contains(&number) || rest != format!("f{number}") {
                return Err(invalid());
            }
            KeyCode::F(number)
        } else {
            let mut chars = rest.chars();
            match (chars.next(), chars.next()) {
                (Some(c), None) if !c.is_control() && !c.is_whitespace() => KeyCode::Char(c),
                _ => return Err(invalid()),
            }
        };
        Ok(Key::new(modifiers, code))
    }

    /// The character that the key makes, when it makes one.
    /// Whether a text field uses the key to edit its text: a character, a
    /// cursor key, `Home`, `End`, `Backspace` or `Delete`.
    pub fn edits_text(&self) -> bool {
        if self.text().is_some() {
            return true;
        }
        !self.modifiers.ctrl
            && !self.modifiers.alt
            && matches!(
                self.code,
                KeyCode::Up
                    | KeyCode::Down
                    | KeyCode::Left
                    | KeyCode::Right
                    | KeyCode::Home
                    | KeyCode::End
                    | KeyCode::Backspace
                    | KeyCode::Delete
            )
    }

    pub fn text(&self) -> Option<char> {
        if self.modifiers.ctrl || self.modifiers.alt {
            return None;
        }
        match self.code {
            KeyCode::Space => Some(' '),
            KeyCode::Char(c) if self.modifiers.shift => c.to_uppercase().next(),
            KeyCode::Char(c) => Some(c),
            _ => None,
        }
    }
}

impl fmt::Display for Key {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (on, name) in [
            (self.modifiers.ctrl, "ctrl+"),
            (self.modifiers.alt, "alt+"),
            (self.modifiers.shift, "shift+"),
        ] {
            if on {
                f.write_str(name)?;
            }
        }
        match self.code {
            KeyCode::Char(c) => write!(f, "{c}"),
            KeyCode::F(n) => write!(f, "f{n}"),
            code => {
                let (name, _) = NAMES
                    .iter()
                    .find(|(_, named)| *named == code)
                    .expect("each other code has a name");
                f.write_str(name)
            }
        }
    }
}
