//! The custom theme files `themes/<name>.toml` beside the configuration file.

use std::path::Path;

use lott_core::theme::{ThemeEntry, ThemeFile, ThemeSource};

/// Read each file `*.toml` of the directory `themes` in `directory`.
///
/// A file that the system cannot read gives no entry. A file that is not
/// valid TOML gives an entry with the fault and its line.
pub fn read_theme_files(directory: &Path) -> Vec<ThemeFile> {
    let Ok(entries) = std::fs::read_dir(directory.join("themes")) else {
        return Vec::new();
    };
    let mut files = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|extension| extension.to_str()) != Some("toml") {
            continue;
        }
        let Some(name) = path.file_stem().and_then(|stem| stem.to_str()) else {
            continue;
        };
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        files.push(ThemeFile {
            name: name.to_owned(),
            source: parse(&text),
        });
    }
    files.sort_by(|a, b| a.name.cmp(&b.name));
    files
}

/// Read the text of a theme file.
fn parse(text: &str) -> Result<ThemeSource, String> {
    let table = text.parse::<toml::Table>().map_err(|error| {
        let line = error.span().map_or(1, |span| line_of(text, span.start));
        format!("line {line}: {}", error.message())
    })?;
    let base = table.get("base").map(|value| match value {
        toml::Value::String(name) => name.clone(),
        other => other.to_string(),
    });
    let colours = table
        .get("colors")
        .and_then(toml::Value::as_table)
        .map(|colours| {
            colours
                .iter()
                .map(|(key, value)| {
                    let entry = match value {
                        toml::Value::String(text) => ThemeEntry::Text(text.clone()),
                        toml::Value::Integer(number) => ThemeEntry::Integer(*number),
                        other => ThemeEntry::Other(other.to_string()),
                    };
                    (key.clone(), entry)
                })
                .collect()
        })
        .unwrap_or_default();
    Ok(ThemeSource { base, colours })
}

/// The line number of the byte `offset`, from 1.
fn line_of(text: &str, offset: usize) -> usize {
    text.get(..offset)
        .map_or(1, |before| before.matches('\n').count() + 1)
}
