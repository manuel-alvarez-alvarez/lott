//! The custom theme files of the `themes` capability.

use std::collections::{BTreeMap, BTreeSet};

use super::role::Role;
use super::{BUILTIN_NAMES, Depth, Theme, Tone, Value, builtin_reference, builtin_values};

/// One entry of the table `[colors]`, as TOML gave it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ThemeEntry {
    Text(String),
    Integer(i64),
    /// A value of another type, as text.
    Other(String),
}

/// The content of a theme file that is valid TOML.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ThemeSource {
    /// The key `base`, as text.
    pub base: Option<String>,
    pub colours: Vec<(String, ThemeEntry)>,
}

/// A file `themes/<name>.toml`, as the host read it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ThemeFile {
    /// The name of the file without `.toml`.
    pub name: String,
    /// The content, or the text of the TOML fault with its line.
    pub source: Result<ThemeSource, String>,
}

#[derive(Clone, Debug)]
struct Custom {
    base: String,
    overrides: Vec<(Role, Value)>,
}

/// The custom themes that the files gave.
#[derive(Clone, Debug, Default)]
pub struct Catalog {
    custom: BTreeMap<String, Custom>,
    broken: BTreeSet<String>,
}

fn valid_name(name: &str) -> bool {
    let mut chars = name.chars();
    chars.next().is_some_and(|c| c.is_ascii_lowercase())
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

impl Catalog {
    /// Read the theme files. The second value holds a note for each fault.
    pub fn from_files(files: Vec<ThemeFile>) -> (Catalog, Vec<String>) {
        let mut catalog = Catalog::default();
        let mut notes = Vec::new();
        let mut files = files;
        files.sort_by(|a, b| a.name.cmp(&b.name));
        for file in files.into_iter().filter(|file| valid_name(&file.name)) {
            let path = format!("themes/{}.toml", file.name);
            if BUILTIN_NAMES.contains(&file.name.as_str()) {
                notes.push(format!("{path}: a built-in theme has this name"));
                continue;
            }
            match file.source {
                Err(fault) => {
                    notes.push(format!("{path}: {fault}"));
                    catalog.broken.insert(file.name);
                }
                Ok(source) => {
                    let custom = read_source(&path, source, &mut notes);
                    catalog.custom.insert(file.name, custom);
                }
            }
        }
        (catalog, notes)
    }

    /// The names of the themes: the built-in themes, then the custom themes
    /// in alphabetical order.
    pub fn names(&self) -> Vec<String> {
        BUILTIN_NAMES
            .iter()
            .map(|name| (*name).to_owned())
            .chain(self.custom.keys().cloned())
            .collect()
    }

    /// Whether a file of this name was read but gave no theme.
    pub fn is_broken(&self, name: &str) -> bool {
        self.broken.contains(name)
    }

    /// The theme `name` for the background `tone`, at the colour depth
    /// `truecolor`.
    pub fn theme(&self, name: &str, tone: Tone) -> Option<Theme> {
        self.theme_at(name, tone, Depth::TrueColor)
    }

    /// The theme `name` for the background `tone` at `depth`.
    pub fn theme_at(&self, name: &str, tone: Tone, depth: Depth) -> Option<Theme> {
        if let Some(theme) = Theme::builtin_at(name, tone, depth) {
            return Some(theme);
        }
        let custom = self.custom.get(name)?;
        let mut values = builtin_values(&custom.base, tone, depth)?;
        for (role, value) in &custom.overrides {
            values[role.index()] = *value;
        }
        let reference = builtin_reference(&custom.base, tone);
        Some(Theme::new(name, values, reference, true))
    }
}

fn read_source(path: &str, source: ThemeSource, notes: &mut Vec<String>) -> Custom {
    let base = match source.base {
        Some(base) if BUILTIN_NAMES.contains(&base.as_str()) => base,
        Some(base) => {
            notes.push(format!("{path}: unknown base {base}"));
            "terminal".to_owned()
        }
        None => "terminal".to_owned(),
    };
    let mut overrides = Vec::new();
    for (key, entry) in source.colours {
        let Some(role) = Role::from_name(&key) else {
            notes.push(format!("{path}: unknown role {key}"));
            continue;
        };
        let value = match entry {
            ThemeEntry::Text(text) => Value::parse(&text),
            ThemeEntry::Integer(number) => Value::from_integer(number),
            ThemeEntry::Other(shown) => Err(format!("not a colour: {shown}")),
        };
        match value {
            Ok(value) => overrides.push((role, value)),
            Err(cause) => notes.push(format!("{path}: {key}: {cause}")),
        }
    }
    Custom { base, overrides }
}
