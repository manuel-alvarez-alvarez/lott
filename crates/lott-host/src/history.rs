//! The file `history.jsonl`.

use std::io;

use lott_core::HistoryEntry;
use serde_json::{Map, Value};

use crate::{Dirs, LottFile};

/// The entries of the history file, the oldest first.
///
/// A line that is not a JSON object with a string `text` is skipped. A line
/// with no `kind` has the kind `prompt`. A file that is missing or that the
/// system cannot read gives no entry.
pub fn read_history(dirs: &Dirs) -> Vec<HistoryEntry> {
    dirs.read(LottFile::History, |bytes| {
        Some(
            String::from_utf8_lossy(bytes)
                .lines()
                .filter_map(parse_line)
                .collect(),
        )
    })
}

fn parse_line(line: &str) -> Option<HistoryEntry> {
    let Value::Object(object) = serde_json::from_str(line).ok()? else {
        return None;
    };
    let text = object.get("text")?.as_str()?;
    let field = |name: &str| {
        object
            .get(name)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned()
    };
    Some(HistoryEntry {
        kind: object
            .get("kind")
            .and_then(Value::as_str)
            .unwrap_or(lott_core::composer::KIND_PROMPT)
            .to_owned(),
        text: text.to_owned(),
        cwd: field("cwd"),
        time: field("time"),
    })
}

/// Write `entries` to the history file, one JSON object for each line. An
/// empty list of entries writes no file.
///
/// # Errors
///
/// Fails when the system cannot write the file.
pub fn write_history(dirs: &Dirs, entries: &[HistoryEntry]) -> io::Result<()> {
    if entries.is_empty() {
        return Ok(());
    }
    let mut content = String::new();
    for entry in entries {
        let mut object = Map::new();
        object.insert("kind".into(), entry.kind.clone().into());
        object.insert("text".into(), entry.text.clone().into());
        object.insert("cwd".into(), entry.cwd.clone().into());
        object.insert("time".into(), entry.time.clone().into());
        content.push_str(&Value::Object(object).to_string());
        content.push('\n');
    }
    dirs.write(LottFile::History, content.as_bytes())
}
