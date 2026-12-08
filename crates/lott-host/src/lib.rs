//! Host layer of lott. It holds the work on the operating system that is not
//! the terminal and not the agent protocol.
//!
//! It depends on `lott-core` only.

mod catalog;
mod clipboard;
mod config;
mod editor;
mod environment;
mod export;
mod files;
mod history;
mod http;
mod index;
mod install;
mod log;
mod opener;
mod parse;
mod registry;
mod registry_index;
mod sessions;
mod shell;
mod themes;

pub use catalog::{program_identity, resolve_program};
pub use clipboard::{
    NativeCopy, has_ssh, in_tmux, read_clipboard_image, read_clipboard_image_linux,
    write_native_clipboard,
};
pub use config::{Config, ConfigError, ConfigFile, FAULT_STATUS, Loaded};
pub use editor::ProcessEditor;
pub use environment::Environment;
pub use export::{local_utc_offset, write_export, write_export_at};
pub use files::{Dirs, LottFile, Place};
pub use history::{read_history, write_history};
pub use http::{
    FetchError, Fetched, HttpError, HttpRequest, HttpResponse, Transport, UreqTransport,
    fetch_limited, get_following,
};
pub use index::{
    IndexBuild, build_file_index, build_file_index_with_limit, inspect_pasted_path,
    read_directory_at_limit, resolve_mention_target,
};
pub use install::{Cancel, Limits};
pub use registry::{Catalog, read_consents};
pub use registry_index::{Platform, normalize_cmd, parse_entries, platform_key};
pub use sessions::{read_session_index, write_session_index};
pub use themes::read_theme_files;

use lott_core::{EditorOutcome, HistoryEntry, HostPort, SessionEntry, SessionIndex};

/// The host work of the user interface: the external editor and the history
/// file.
#[derive(Clone, Debug)]
pub struct Host {
    editor: ProcessEditor,
    dirs: Option<Dirs>,
}

impl Host {
    /// The host for `environment`. With no state directory, the history stays
    /// in memory.
    pub fn new(environment: &Environment) -> Self {
        Host {
            editor: ProcessEditor::new(environment.clone()),
            dirs: Dirs::locate(environment),
        }
    }

    /// The entries of the history file, the oldest first.
    pub fn read_history(&self) -> Vec<HistoryEntry> {
        self.dirs.as_ref().map(read_history).unwrap_or_default()
    }

    /// The local session index of the state file `sessions.json`.
    pub fn read_session_index(&self) -> SessionIndex {
        self.dirs
            .as_ref()
            .map(read_session_index)
            .unwrap_or_default()
    }
}

impl HostPort for Host {
    fn edit(
        &self,
        content: &str,
        suspend: &mut dyn FnMut(),
        resume: &mut dyn FnMut(),
    ) -> EditorOutcome {
        self.editor.edit(content, suspend, resume)
    }

    fn save_history(&self, entries: &[HistoryEntry]) {
        if let Some(dirs) = &self.dirs {
            // A history that cannot be written is not a reason to stop.
            let _ = write_history(dirs, entries);
        }
    }

    fn save_session_index(&self, entries: &[SessionEntry]) {
        if let Some(dirs) = &self.dirs {
            // An index that cannot be written is not a reason to stop.
            let _ = write_session_index(dirs, entries);
        }
    }
}
pub use log::{LogFile, SharedLogFile, resolve_log_path};
pub use opener::{OPEN_WAIT, open_media, open_url, opener_name};
pub use shell::{DEFAULT_SHELL, ShellRunner};
