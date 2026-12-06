//! The JSONL protocol log file of the `diagnostics` capability.

use std::fs::{File, OpenOptions};
use std::io::{self, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use lott_core::diagnostics::{EntryKind, WireItem, WireTap, format_rfc3339_utc};

const LOG_FILE_MODE: u32 = 0o600;

/// Writer for the optional JSONL protocol log file.
pub struct LogFile {
    start_dir: PathBuf,
    home: Option<PathBuf>,
    cli_fixed: bool,
    state: FileState,
}

enum FileState {
    Off,
    Open {
        path: PathBuf,
        writer: Box<dyn Write + Send>,
    },
    Faulted {
        path: PathBuf,
    },
}

impl LogFile {
    /// Open the log file before starting the agent.
    ///
    /// Returns `(log_file, Some(fault_note))` if opening failed; writes are then
    /// stopped until [`LogFile::reload`] reopens the file.
    pub fn open(
        start_dir: &Path,
        home: Option<&Path>,
        configured: Option<&Path>,
        cli_fixed: bool,
    ) -> (Self, Option<String>) {
        let mut log = LogFile {
            start_dir: start_dir.to_path_buf(),
            home: home.map(Path::to_path_buf),
            cli_fixed,
            state: FileState::Off,
        };
        let Some(raw) = configured else {
            return (log, None);
        };
        let resolved = resolve_log_path(raw, &log.start_dir, log.home.as_deref());
        let fault = log.open_resolved(resolved);
        (log, fault)
    }

    /// Construct a `LogFile` backed by an arbitrary writer (for testing write faults).
    pub fn with_writer(
        start_dir: &Path,
        home: Option<&Path>,
        path: PathBuf,
        writer: Box<dyn Write + Send>,
        cli_fixed: bool,
    ) -> Self {
        LogFile {
            start_dir: start_dir.to_path_buf(),
            home: home.map(Path::to_path_buf),
            cli_fixed,
            state: FileState::Open { path, writer },
        }
    }

    /// Append one [`WireItem`] as a single JSON line and flush immediately.
    ///
    /// On the first write fault, closes the file, stops future writes, and
    /// returns the single fault note for the session.
    pub fn write_item(&mut self, item: &WireItem) -> Option<String> {
        let FileState::Open { path, writer } = &mut self.state else {
            return None;
        };
        let line = format_jsonl(item);
        let result = writer
            .write_all(line.as_bytes())
            .and_then(|()| writer.flush());
        if let Err(err) = result {
            let path = path.clone();
            let note = fault_note(&path, &err);
            self.state = FileState::Faulted { path };
            return Some(note);
        }
        None
    }

    /// Apply a configuration reload (`config.reload`).
    ///
    /// - When `--log` fixed the path (`cli_fixed`), keeps that path for the full
    ///   run and only retries opening if it previously faulted.
    /// - Otherwise, switches to a new path immediately, closes when removed, or
    ///   reopens after a prior fault.
    pub fn reload(&mut self, new_path: Option<&Path>) -> Option<String> {
        if self.cli_fixed {
            if let FileState::Faulted { path } = &self.state {
                let path = path.clone();
                return self.open_resolved(path);
            }
            return None;
        }
        let Some(raw) = new_path else {
            self.state = FileState::Off;
            return None;
        };
        let resolved = resolve_log_path(raw, &self.start_dir, self.home.as_deref());
        if matches!(&self.state, FileState::Open { path, .. } if *path == resolved) {
            return None;
        }
        // Drop the old writer before opening the new path so the old file closes first.
        self.state = FileState::Off;
        self.open_resolved(resolved)
    }

    fn open_resolved(&mut self, path: PathBuf) -> Option<String> {
        match open_append_only(&path) {
            Ok(file) => {
                self.state = FileState::Open {
                    path,
                    writer: Box::new(file),
                };
                None
            }
            Err(err) => {
                let note = fault_note(&path, &err);
                self.state = FileState::Faulted { path };
                Some(note)
            }
        }
    }
}

/// Thread-safe handle to a [`LogFile`] that implements [`WireTap`].
#[derive(Clone)]
pub struct SharedLogFile(Arc<Mutex<LogFile>>);

impl SharedLogFile {
    /// Open a shared log file before starting the agent.
    pub fn open(
        start_dir: &Path,
        home: Option<&Path>,
        configured: Option<&Path>,
        cli_fixed: bool,
    ) -> (Self, Option<String>) {
        let (log, fault) = LogFile::open(start_dir, home, configured, cli_fixed);
        (SharedLogFile(Arc::new(Mutex::new(log))), fault)
    }

    /// Wrap an already-constructed [`LogFile`] (e.g. with a custom writer for tests).
    pub fn from_log_file(log: LogFile) -> Self {
        SharedLogFile(Arc::new(Mutex::new(log)))
    }

    /// Apply a `config.reload` update to the underlying [`LogFile`].
    pub fn reload(&self, new_path: Option<&Path>) -> Option<String> {
        self.0.lock().expect("log file lock").reload(new_path)
    }
}

impl WireTap for SharedLogFile {
    fn record(&self, item: &WireItem) -> Option<String> {
        self.0.lock().expect("log file lock").write_item(item)
    }
}

/// Resolve `raw` against `start_dir` (for relative paths) or `home` (for `~/`).
pub fn resolve_log_path(raw: &Path, start_dir: &Path, home: Option<&Path>) -> PathBuf {
    if let Ok(rest) = raw.strip_prefix("~")
        && !rest.as_os_str().is_empty()
        && let Some(home) = home
    {
        return home.join(rest);
    }
    if raw.is_absolute() {
        raw.to_path_buf()
    } else {
        start_dir.join(raw)
    }
}

fn open_append_only(path: &Path) -> io::Result<File> {
    OpenOptions::new()
        .create(true)
        .append(true)
        .mode(LOG_FILE_MODE)
        .open(path)
}

fn fault_note(path: &Path, err: &io::Error) -> String {
    format!("Cannot write the log file {}: {err}", path.display())
}

fn format_jsonl(item: &WireItem) -> String {
    match item {
        WireItem::Message {
            time,
            direction,
            kind,
            text,
            ..
        } => {
            let timestamp = format_rfc3339_utc(*time);
            if *kind == EntryKind::InvalidLine {
                let invalid = serde_json::to_string(text).unwrap_or_else(|_| "\"\"".to_owned());
                format!("{{\"time\":\"{timestamp}\",\"dir\":\"recv\",\"invalid\":{invalid}}}\n")
            } else {
                let dir = direction.wire_name();
                format!("{{\"time\":\"{timestamp}\",\"dir\":\"{dir}\",\"message\":{text}}}\n")
            }
        }
        WireItem::Stderr { time, line } => {
            let timestamp = format_rfc3339_utc(*time);
            let stderr = serde_json::to_string(line).unwrap_or_else(|_| "\"\"".to_owned());
            format!("{{\"time\":\"{timestamp}\",\"stderr\":{stderr}}}\n")
        }
    }
}
