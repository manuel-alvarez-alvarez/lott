//! Host support for `agent-catalog`: locating programs in `PATH` or relative
//! to the working directory for agent identity.

use std::ffi::OsStr;
use std::fs;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::PermissionsExt;
use std::path::{Component, Path, PathBuf};

use lott_core::AgentCommand;

use crate::Environment;

/// Compute the agent identity for a program given after `--`.
pub fn program_identity(command: &AgentCommand, cwd: &Path, env: &Environment) -> String {
    let resolved = resolve_program(&command.program, cwd, env);
    lott_core::catalog::program_identity(command, resolved.as_deref())
}

/// Resolve `program` to its absolute path, searching `PATH` when it has no `/`,
/// or resolving against `cwd` when it has `/`. Returns `None` when not found.
pub fn resolve_program(program: &OsStr, cwd: &Path, env: &Environment) -> Option<PathBuf> {
    if program.is_empty() {
        return None;
    }
    if program.as_bytes().contains(&b'/') {
        let path = Path::new(program);
        let candidate = if path.is_absolute() {
            normalize(path)
        } else {
            normalize(&cwd.join(path))
        };
        return candidate.is_file().then_some(candidate);
    }
    let path_var = env.get("PATH")?;
    for dir in std::env::split_paths(path_var) {
        let base = if dir.as_os_str().is_empty() {
            cwd.to_path_buf()
        } else if dir.is_absolute() {
            dir
        } else {
            cwd.join(dir)
        };
        let candidate = normalize(&base.join(program));
        if is_executable(&candidate) {
            return Some(candidate);
        }
    }
    None
}

fn is_executable(path: &Path) -> bool {
    fs::metadata(path).is_ok_and(|meta| meta.is_file() && (meta.permissions().mode() & 0o111) != 0)
}

/// Remove `.` and `..` components lexically without following symlinks.
fn normalize(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}
