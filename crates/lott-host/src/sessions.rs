//! The file `sessions.json`: the local session index of `sessions`.
//!
//! The file is one JSON object: `{"version": 1, "sessions": [...]}`. Each
//! entry has the keys `agent`, `sessionId`, `cwd`, `title` and `updatedAt`,
//! and the optional keys `firstPrompt` and `messages`.

use std::io;
use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use lott_core::composer::rfc3339_utc;
use lott_core::{SessionEntry, SessionIndex};
use serde_json::{Map, Value, json};

use crate::{Dirs, LottFile};

/// The version of the file that `lott` reads and writes.
const VERSION: u64 = 1;

/// The local session index. A missing file, a file that is not valid and a
/// file of a different version give an empty index. An entry that is not
/// valid is skipped.
pub fn read_session_index(dirs: &Dirs) -> SessionIndex {
    SessionIndex::new(dirs.read(LottFile::Sessions, parse))
}

fn parse(bytes: &[u8]) -> Option<Vec<SessionEntry>> {
    let Value::Object(root) = serde_json::from_slice(bytes).ok()? else {
        return None;
    };
    if root.get("version").and_then(Value::as_u64) != Some(VERSION) {
        return None;
    }
    let sessions = root.get("sessions")?.as_array()?;
    Some(sessions.iter().filter_map(entry).collect())
}

fn entry(value: &Value) -> Option<SessionEntry> {
    let object = value.as_object()?;
    let text = |key: &str| object.get(key).and_then(Value::as_str);
    let title = match object.get("title") {
        Some(Value::String(title)) => Some(title.clone()),
        Some(Value::Null) | None => None,
        Some(_) => return None,
    };
    Some(SessionEntry {
        agent: text("agent")?.to_owned(),
        id: text("sessionId")?.into(),
        cwd: PathBuf::from(text("cwd")?),
        title,
        updated_at: time(text("updatedAt")?)?,
        first_prompt: text("firstPrompt").map(str::to_owned),
        messages: object
            .get("messages")
            .and_then(Value::as_u64)
            .and_then(|count| usize::try_from(count).ok()),
    })
}

fn time(text: &str) -> Option<SystemTime> {
    let stamp: jiff::Timestamp = text.parse().ok()?;
    let seconds = u64::try_from(stamp.as_second()).ok()?;
    Some(UNIX_EPOCH + Duration::from_secs(seconds))
}

/// Write the local session index to its file.
///
/// # Errors
///
/// Fails when the system cannot write the file.
pub fn write_session_index(dirs: &Dirs, entries: &[SessionEntry]) -> io::Result<()> {
    let sessions: Vec<Value> = entries
        .iter()
        .map(|entry| {
            let mut object = Map::new();
            object.insert("agent".into(), entry.agent.clone().into());
            object.insert("sessionId".into(), entry.id.0.clone().into());
            object.insert(
                "cwd".into(),
                entry.cwd.to_string_lossy().into_owned().into(),
            );
            object.insert(
                "title".into(),
                entry.title.clone().map_or(Value::Null, Value::from),
            );
            object.insert("updatedAt".into(), rfc3339_utc(entry.updated_at).into());
            if let Some(prompt) = &entry.first_prompt {
                object.insert("firstPrompt".into(), prompt.clone().into());
                if let Some(count) = entry.messages {
                    object.insert("messages".into(), count.into());
                }
            }
            Value::Object(object)
        })
        .collect();
    let content = json!({ "version": VERSION, "sessions": sessions });
    dirs.write(LottFile::Sessions, content.to_string().as_bytes())
}
