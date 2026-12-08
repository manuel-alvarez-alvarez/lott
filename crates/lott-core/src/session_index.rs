//! The local session index of `sessions`: the sessions that `lott` made or
//! opened, for each agent. The host keeps it in the state file `sessions.json`.

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use crate::agent::StoredSession;
use crate::model::SessionId;

/// The most entries of the index. It bounds the file.
pub const INDEX_LIMIT: usize = 1000;

/// One session of the local index.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SessionEntry {
    /// The identity of the agent, as the capability `agent-catalog` defines it.
    pub agent: String,
    pub id: SessionId,
    pub cwd: PathBuf,
    /// The title from the agent, or the first line of the first user message.
    pub title: Option<String>,
    /// The time of the last activity.
    pub updated_at: SystemTime,
    /// The first line of the first user message.
    pub first_prompt: Option<String>,
    /// The count of the user messages and the agent messages.
    pub messages: Option<usize>,
}

/// The entries of the local index, and whether the file must be written.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SessionIndex {
    entries: Vec<SessionEntry>,
    dirty: bool,
}

impl SessionIndex {
    /// An index with `entries`, as the host read them. The oldest entries
    /// over the limit leave.
    pub fn new(entries: Vec<SessionEntry>) -> Self {
        let mut index = SessionIndex {
            entries,
            dirty: false,
        };
        index.trim();
        index
    }

    /// The entries of the index.
    pub fn entries(&self) -> &[SessionEntry] {
        &self.entries
    }

    /// Write the entry of a session. It replaces the old entry of the session.
    /// A session that shows no first prompt keeps the first prompt and the
    /// count of the old entry.
    pub(crate) fn write(&mut self, mut entry: SessionEntry) {
        if let Some(old) = self
            .entries
            .iter()
            .find(|e| e.agent == entry.agent && e.id == entry.id)
            && entry.first_prompt.is_none()
        {
            entry.first_prompt = old.first_prompt.clone();
            entry.messages = old.messages;
        }
        self.entries
            .retain(|e| !(e.agent == entry.agent && e.id == entry.id));
        self.entries.push(entry);
        self.trim();
        self.dirty = true;
    }

    /// Remove the entry of the session `id` of `agent`.
    pub(crate) fn remove(&mut self, agent: &str, id: &SessionId) {
        let count = self.entries.len();
        self.entries.retain(|e| !(e.agent == agent && e.id == *id));
        if self.entries.len() != count {
            self.dirty = true;
        }
    }

    /// Set the title of the entry of the session `id` of `agent`, when it has one.
    pub(crate) fn set_title(&mut self, agent: &str, id: &SessionId, title: Option<String>) {
        if let Some(entry) = self
            .entries
            .iter_mut()
            .find(|e| e.agent == agent && e.id == *id)
        {
            entry.title = title;
            self.dirty = true;
        }
    }

    /// The stored sessions of `agent`, only of the directory `cwd` when given.
    pub(crate) fn stored(&self, agent: &str, cwd: Option<&Path>) -> Vec<StoredSession> {
        self.entries
            .iter()
            .filter(|e| e.agent == agent && cwd.is_none_or(|cwd| e.cwd == cwd))
            .map(|e| StoredSession {
                id: e.id.clone(),
                cwd: e.cwd.clone(),
                title: e.title.clone(),
                updated_at: Some(e.updated_at),
            })
            .collect()
    }

    /// The entry of the session `id` of `agent`.
    pub(crate) fn entry(&self, agent: &str, id: &SessionId) -> Option<&SessionEntry> {
        self.entries
            .iter()
            .find(|e| e.agent == agent && e.id == *id)
    }

    /// The directory of the entry of `id` for `agent`.
    pub(crate) fn cwd_of(&self, agent: &str, id: &SessionId) -> Option<PathBuf> {
        self.entries
            .iter()
            .find(|e| e.agent == agent && e.id == *id)
            .map(|e| e.cwd.clone())
    }

    /// Whether the index changed since the last call.
    pub(crate) fn take_dirty(&mut self) -> bool {
        std::mem::take(&mut self.dirty)
    }

    /// Drop the entries with the oldest time until the limit holds.
    fn trim(&mut self) {
        while self.entries.len() > INDEX_LIMIT {
            let oldest = self
                .entries
                .iter()
                .enumerate()
                .min_by_key(|(_, e)| e.updated_at)
                .map(|(index, _)| index);
            match oldest {
                Some(index) => {
                    self.entries.remove(index);
                }
                None => break,
            }
        }
    }
}
