//! The port to the host work of the composer: the external editor and the
//! history file.

use crate::composer::HistoryEntry;

/// How a run of the external editor ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EditorOutcome {
    /// `VISUAL` and `EDITOR` give no program. No process started.
    NoEditor,
    /// The editor could not start. The text is the error of the system.
    CouldNotStart(String),
    /// The editor exited with status 0. The bytes are the content of the file.
    Saved(Vec<u8>),
    /// The editor exited with another status.
    Exited(i32),
    /// A signal stopped the editor. The text is the name of the signal.
    Signal(String),
}

/// The work of the host that the user interface needs.
pub trait HostPort {
    /// Run the external editor on a file with `content`.
    ///
    /// Call `suspend` before the editor takes the terminal and `resume` after
    /// it gives the terminal back. Call neither when no editor starts.
    fn edit(
        &self,
        content: &str,
        suspend: &mut dyn FnMut(),
        resume: &mut dyn FnMut(),
    ) -> EditorOutcome;

    /// Write the history to its file.
    fn save_history(&self, entries: &[HistoryEntry]);

    /// Write the local session index to its file.
    fn save_session_index(&self, entries: &[crate::SessionEntry]);
}
