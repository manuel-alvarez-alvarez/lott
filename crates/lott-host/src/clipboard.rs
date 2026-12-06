//! Native clipboard program discovery and writing, plus SSH/tmux environment checks.

use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};

use crate::Environment;

const CANDIDATES: [(&str, &[&str]); 4] = [
    ("pbcopy", &[]),
    ("wl-copy", &[]),
    ("xclip", &["-selection", "clipboard"]),
    ("xsel", &["--clipboard", "--input"]),
];

/// Outcome of writing text to a native clipboard program.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NativeCopy {
    /// Text was written to the named clipboard program and it exited with status 0.
    Copied(&'static str),
    /// None of the supported clipboard programs was found in `PATH`.
    NoProgram,
    /// The named clipboard program failed to run or exited with a non-zero status.
    Failed(&'static str),
}

/// Write `text` to the first supported clipboard program found in `PATH`.
pub fn write_native_clipboard(text: &str, env: &Environment) -> NativeCopy {
    let Some((executable, name, args)) = find_program(env) else {
        return NativeCopy::NoProgram;
    };
    let mut child = match Command::new(executable)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    {
        Ok(child) => child,
        Err(_) => return NativeCopy::Failed(name),
    };
    let write_ok = child
        .stdin
        .take()
        .is_some_and(|mut stdin| stdin.write_all(text.as_bytes()).is_ok());
    let exited_ok = child.wait().is_ok_and(|status| status.success());
    if write_ok && exited_ok {
        NativeCopy::Copied(name)
    } else {
        NativeCopy::Failed(name)
    }
}

/// Whether the session is running over SSH (`SSH_CONNECTION` or `SSH_TTY` is set).
pub fn has_ssh(env: &Environment) -> bool {
    ["SSH_CONNECTION", "SSH_TTY"]
        .into_iter()
        .any(|var| env.get(var).is_some_and(|v| !v.is_empty()))
}

/// Whether `lott` is running inside tmux (`TMUX` is set and non-empty).
pub fn in_tmux(env: &Environment) -> bool {
    env.get("TMUX").is_some_and(|v| !v.is_empty())
}

fn find_program(env: &Environment) -> Option<(PathBuf, &'static str, &'static [&'static str])> {
    let path_var = env.get("PATH")?;
    let dirs: Vec<PathBuf> = std::env::split_paths(path_var).collect();
    for (name, args) in CANDIDATES {
        for dir in &dirs {
            let candidate = dir.join(name);
            if is_executable(&candidate) {
                return Some((candidate, name, args));
            }
        }
    }
    None
}

fn is_executable(path: &std::path::Path) -> bool {
    std::fs::metadata(path)
        .is_ok_and(|meta| meta.is_file() && (meta.permissions().mode() & 0o111 != 0))
}
