//! The external editor.

use std::ffi::OsString;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::os::unix::fs::OpenOptionsExt;
use std::os::unix::process::ExitStatusExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use lott_core::EditorOutcome;

use crate::Environment;

const FILE_MODE: u32 = 0o600;

static COUNTER: AtomicU64 = AtomicU64::new(0);

/// The external editor, run as a process.
#[derive(Clone, Debug)]
pub struct ProcessEditor {
    environment: Environment,
    temp_dir: PathBuf,
}

impl ProcessEditor {
    /// An editor that `VISUAL` or `EDITOR` of `environment` names. Its file
    /// is in the temporary directory of the system.
    pub fn new(environment: Environment) -> Self {
        Self::in_dir(environment, std::env::temp_dir())
    }

    /// An editor with its file in `temp_dir`.
    pub fn in_dir(environment: Environment, temp_dir: PathBuf) -> Self {
        ProcessEditor {
            environment,
            temp_dir,
        }
    }

    /// The program and its first arguments: the value of `VISUAL`, or when
    /// that is not set or empty, the value of `EDITOR`, split at spaces.
    fn command(&self) -> Option<(OsString, Vec<OsString>)> {
        let value = ["VISUAL", "EDITOR"]
            .into_iter()
            .filter_map(|name| self.environment.get(name))
            .find(|value| !value.is_empty())?;
        let mut parts = value
            .as_bytes()
            .split(|byte| *byte == b' ')
            .filter(|part| !part.is_empty())
            .map(|part| OsString::from_vec(part.to_vec()));
        let program = parts.next()?;
        Some((program, parts.collect()))
    }

    /// Write `content` to a new file, run the editor on it and remove the file.
    ///
    /// Call `suspend` before the editor takes the terminal, and `resume`
    /// after it gives the terminal back.
    pub fn edit(
        &self,
        content: &str,
        suspend: &mut dyn FnMut(),
        resume: &mut dyn FnMut(),
    ) -> EditorOutcome {
        let Some((program, args)) = self.command() else {
            return EditorOutcome::NoEditor;
        };
        let path = match self.write_file(content) {
            Ok(path) => path,
            Err(error) => return EditorOutcome::CouldNotStart(error.to_string()),
        };
        suspend();
        let status = Command::new(&program).args(&args).arg(&path).status();
        resume();
        let outcome = match status {
            Err(error) => EditorOutcome::CouldNotStart(error.to_string()),
            Ok(status) if status.success() => match fs::read(&path) {
                Ok(bytes) => EditorOutcome::Saved(bytes),
                Err(error) => EditorOutcome::CouldNotStart(error.to_string()),
            },
            Ok(status) => match (status.code(), status.signal()) {
                (Some(code), _) => EditorOutcome::Exited(code),
                (None, Some(signal)) => EditorOutcome::Signal(signal_name(signal)),
                (None, None) => EditorOutcome::Exited(-1),
            },
        };
        let _ = fs::remove_file(&path);
        outcome
    }

    fn write_file(&self, content: &str) -> std::io::Result<PathBuf> {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |elapsed| elapsed.as_nanos());
        let count = COUNTER.fetch_add(1, Ordering::Relaxed);
        let name = format!("lott-draft-{}-{nanos}-{count}.md", std::process::id());
        let path = self.temp_dir.join(name);
        let written = (|| {
            let mut file = OpenOptions::new()
                .write(true)
                .create_new(true)
                .mode(FILE_MODE)
                .open(&path)?;
            file.write_all(content.as_bytes())
        })();
        match written {
            Ok(()) => Ok(path),
            Err(error) => {
                remove(&path);
                Err(error)
            }
        }
    }
}

fn remove(path: &Path) {
    let _ = fs::remove_file(path);
}

/// The name of a signal that can stop an editor.
fn signal_name(signal: i32) -> String {
    let name = match signal {
        1 => "SIGHUP",
        2 => "SIGINT",
        3 => "SIGQUIT",
        4 => "SIGILL",
        6 => "SIGABRT",
        #[cfg(target_os = "linux")]
        7 => "SIGBUS",
        #[cfg(not(target_os = "linux"))]
        10 => "SIGBUS",
        8 => "SIGFPE",
        9 => "SIGKILL",
        11 => "SIGSEGV",
        13 => "SIGPIPE",
        14 => "SIGALRM",
        15 => "SIGTERM",
        _ => return format!("{signal}"),
    };
    name.to_owned()
}
