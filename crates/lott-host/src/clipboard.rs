//! Native clipboard program discovery, text writing, image reading, and
//! SSH/tmux environment checks.

use std::io::{Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use lott_core::attachments::{CLIPBOARD_TIMEOUT, ClipboardImageOutcome};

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

fn is_executable(path: &Path) -> bool {
    std::fs::metadata(path)
        .is_ok_and(|meta| meta.is_file() && (meta.permissions().mode() & 0o111 != 0))
}

fn find_in_path(env: &Environment, name: &str) -> Option<PathBuf> {
    let path_var = env.get("PATH")?;
    for dir in std::env::split_paths(path_var) {
        let candidate = dir.join(name);
        if is_executable(&candidate) {
            return Some(candidate);
        }
    }
    None
}

const SUPPORTED_IMAGE_MIMES: [&str; 4] = ["image/png", "image/jpeg", "image/gif", "image/webp"];

/// Read an image from the system clipboard within [`CLIPBOARD_TIMEOUT`].
pub fn read_clipboard_image(env: &Environment) -> ClipboardImageOutcome {
    #[cfg(target_os = "macos")]
    {
        read_clipboard_image_macos(env, CLIPBOARD_TIMEOUT)
    }
    #[cfg(not(target_os = "macos"))]
    {
        read_clipboard_image_linux(env, CLIPBOARD_TIMEOUT)
    }
}

/// Read an image from the Linux clipboard using `wl-paste` when
/// `WAYLAND_DISPLAY` is set and `xclip` otherwise, stopping the child after
/// `timeout`.
pub fn read_clipboard_image_linux(env: &Environment, timeout: Duration) -> ClipboardImageOutcome {
    let wayland = env.get("WAYLAND_DISPLAY").is_some_and(|v| !v.is_empty());
    let program = if wayland { "wl-paste" } else { "xclip" };
    let Some(executable) = find_in_path(env, program) else {
        return ClipboardImageOutcome::NoProgram;
    };
    let deadline = Instant::now() + timeout;
    let list_args: &[&str] = if wayland {
        &["--list-types"]
    } else {
        &["-selection", "clipboard", "-t", "TARGETS", "-o"]
    };
    let Ok(list_out) = run_with_timeout(&executable, list_args, deadline) else {
        return ClipboardImageOutcome::NoImage;
    };
    let types: Vec<String> = String::from_utf8_lossy(&list_out)
        .lines()
        .map(|line| line.trim().to_ascii_lowercase())
        .filter(|line| !line.is_empty())
        .collect();

    if let Some(&mime) = SUPPORTED_IMAGE_MIMES
        .iter()
        .find(|&&supported| types.iter().any(|t| t == supported))
    {
        let fetch_args: Vec<&str> = if wayland {
            vec!["--no-newline", "--type", mime]
        } else {
            vec!["-selection", "clipboard", "-t", mime, "-o"]
        };
        return match run_with_timeout(&executable, &fetch_args, deadline) {
            Ok(bytes) if !bytes.is_empty() => ClipboardImageOutcome::Image(bytes.into()),
            _ => ClipboardImageOutcome::NoImage,
        };
    }

    if types.iter().any(|t| t.starts_with("image/")) {
        return ClipboardImageOutcome::UnsupportedFormat;
    }

    ClipboardImageOutcome::NoImage
}

#[cfg(target_os = "macos")]
fn read_clipboard_image_macos(env: &Environment, timeout: Duration) -> ClipboardImageOutcome {
    let deadline = Instant::now() + timeout;
    if let Some(pngpaste) = find_in_path(env, "pngpaste") {
        if let Ok(bytes) = run_with_timeout(&pngpaste, &["-"], deadline)
            && !bytes.is_empty()
        {
            return ClipboardImageOutcome::Image(bytes.into());
        }
    }
    let Some(osascript) = find_in_path(env, "osascript") else {
        return ClipboardImageOutcome::NoImage;
    };
    let Ok(info_out) = run_with_timeout(&osascript, &["-e", "clipboard info"], deadline) else {
        return ClipboardImageOutcome::NoImage;
    };
    let info = String::from_utf8_lossy(&info_out);
    let class = if info.contains("«class PNGf»") {
        Some("«class PNGf»")
    } else if info.contains("JPEG picture") {
        Some("JPEG picture")
    } else if info.contains("GIF picture") {
        Some("GIF picture")
    } else if info.contains("TIFF picture") {
        return ClipboardImageOutcome::UnsupportedFormat;
    } else {
        None
    };
    let Some(class) = class else {
        return ClipboardImageOutcome::NoImage;
    };
    let script = format!(
        "set raw to the clipboard as {class}\n\
         set tmp to (POSIX path of (path to temporary items)) & \"lott-clip.bin\"\n\
         set f to open for access (POSIX file tmp) with write permission\n\
         set eof of f to 0\n\
         write raw to f\n\
         close access f\n\
         return tmp"
    );
    let Ok(path_out) = run_with_timeout(&osascript, &["-e", &script], deadline) else {
        return ClipboardImageOutcome::NoImage;
    };
    let tmp_path = String::from_utf8_lossy(&path_out).trim().to_owned();
    let result = match std::fs::read(&tmp_path) {
        Ok(bytes) if !bytes.is_empty() => ClipboardImageOutcome::Image(bytes.into()),
        _ => ClipboardImageOutcome::NoImage,
    };
    let _ = std::fs::remove_file(&tmp_path);
    result
}

fn run_with_timeout(executable: &Path, args: &[&str], deadline: Instant) -> Result<Vec<u8>, ()> {
    let mut child = Command::new(executable)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| ())?;
    let mut stdout = child.stdout.take().ok_or(())?;
    let reader = std::thread::spawn(move || {
        let mut buf = Vec::new();
        let _ = stdout.read_to_end(&mut buf);
        buf
    });
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                let data = reader.join().unwrap_or_default();
                return if status.success() { Ok(data) } else { Err(()) };
            }
            Ok(None) => {
                if Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    let _ = reader.join();
                    return Err(());
                }
                let remaining = deadline.saturating_duration_since(Instant::now());
                std::thread::sleep(remaining.min(Duration::from_millis(10)));
            }
            Err(_) => {
                let _ = child.kill();
                let _ = child.wait();
                let _ = reader.join();
                return Err(());
            }
        }
    }
}
