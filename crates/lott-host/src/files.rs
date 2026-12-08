//! The state and cache files that `lott` writes.

use std::fs::{self, DirBuilder, OpenOptions};
use std::io::{self, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};

use crate::Environment;

const DIRECTORY_MODE: u32 = 0o700;
const FILE_MODE: u32 = 0o600;

/// The directory of a file of `lott`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    State,
    Cache,
}

/// A file or directory that `lott` writes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LottFile {
    /// The prompt history.
    History,
    /// The local session index.
    Sessions,
    /// The registry agents that the user approved.
    Consent,
    /// The registry index.
    Registry,
    /// The quarantine list.
    Quarantine,
    /// The directory of the installed registry agents.
    Agents,
    /// The directory of the files of the images and the audio that the user opens.
    Media,
}

impl LottFile {
    /// The name in its directory.
    pub fn name(self) -> &'static str {
        match self {
            LottFile::History => "history.jsonl",
            LottFile::Sessions => "sessions.json",
            LottFile::Consent => "consent.json",
            LottFile::Registry => "registry.json",
            LottFile::Quarantine => "quarantine.json",
            LottFile::Agents => "agents",
            LottFile::Media => "media",
        }
    }

    pub fn place(self) -> Place {
        match self {
            LottFile::History | LottFile::Sessions | LottFile::Consent => Place::State,
            LottFile::Registry | LottFile::Quarantine | LottFile::Agents | LottFile::Media => {
                Place::Cache
            }
        }
    }
}

/// The state and cache directories of `lott`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Dirs {
    pub state: PathBuf,
    pub cache: PathBuf,
}

impl Dirs {
    /// `$XDG_STATE_HOME/lott/` or `~/.local/state/lott/`, and
    /// `$XDG_CACHE_HOME/lott/` or `~/.cache/lott/`.
    ///
    /// `None` when a variable is not set and no home is set.
    pub fn locate(environment: &Environment) -> Option<Self> {
        let home = environment.path("HOME");
        let state = environment
            .path("XDG_STATE_HOME")
            .or_else(|| Some(home.as_ref()?.join(".local").join("state")))?;
        let cache = environment
            .path("XDG_CACHE_HOME")
            .or_else(|| Some(home.as_ref()?.join(".cache")))?;
        Some(Dirs {
            state: state.join("lott"),
            cache: cache.join("lott"),
        })
    }

    /// The directory of `place`.
    pub fn dir(&self, place: Place) -> &Path {
        match place {
            Place::State => &self.state,
            Place::Cache => &self.cache,
        }
    }

    /// The path of `file`.
    pub fn path(&self, file: LottFile) -> PathBuf {
        self.dir(file.place()).join(file.name())
    }

    /// Write `content` to `file` with mode `0600`.
    ///
    /// Write a temporary file in the same directory, then rename it, so that
    /// a reader sees the old or the new content and nothing between.
    ///
    /// # Errors
    ///
    /// Fails when the system cannot make the directory or write the file.
    pub fn write(&self, file: LottFile, content: &[u8]) -> io::Result<()> {
        let dir = self.dir(file.place());
        make_dir(dir)?;
        let path = self.path(file);
        let temporary = dir.join(format!(".{}.{}.tmp", file.name(), std::process::id()));
        let written = (|| {
            let mut out = OpenOptions::new()
                .write(true)
                .create(true)
                .truncate(true)
                .mode(FILE_MODE)
                .open(&temporary)?;
            out.write_all(content)?;
            out.sync_all()?;
            fs::rename(&temporary, &path)
        })();
        if written.is_err() {
            let _ = fs::remove_file(&temporary);
        }
        written
    }

    /// Read `file` with `parse`. A missing file, a file that the system cannot
    /// read and a file that `parse` refuses give the empty value.
    pub fn read<T: Default>(&self, file: LottFile, parse: impl FnOnce(&[u8]) -> Option<T>) -> T {
        fs::read(self.path(file))
            .ok()
            .and_then(|bytes| parse(&bytes))
            .unwrap_or_default()
    }

    /// Make the directory of `place`, or a directory such as
    /// [`LottFile::Agents`] in it, with mode `0700`.
    ///
    /// # Errors
    ///
    /// Fails when the system cannot make the directory.
    pub fn make_dir(&self, file: LottFile) -> io::Result<PathBuf> {
        let path = self.path(file);
        make_dir(&path)?;
        Ok(path)
    }
}

/// Make `dir` and each missing parent with mode `0700`.
fn make_dir(dir: &Path) -> io::Result<()> {
    DirBuilder::new()
        .recursive(true)
        .mode(DIRECTORY_MODE)
        .create(dir)
}
