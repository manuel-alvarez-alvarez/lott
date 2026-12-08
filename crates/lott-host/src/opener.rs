//! The system opener of a URL question and of a media item.
//!
//! The program is `open` on macOS and `xdg-open` elsewhere. It runs with no
//! shell, with the URL as its one argument, and with no terminal input and no
//! terminal output.

use std::ffi::OsStr;
use std::fs::OpenOptions;
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use lott_core::OpenOutcome;

use crate::Environment;
use crate::clipboard::find_in_path;
use crate::files::{Dirs, LottFile};

/// How long the opener has to fail before it counts as started.
pub const OPEN_WAIT: Duration = Duration::from_secs(2);

/// The name of the opener program of this system.
pub const fn opener_name() -> &'static str {
    if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    }
}

/// Start the opener for `url` and wait up to [`OPEN_WAIT`]. The opener
/// started when it runs on, or exits with status 0, in that time.
pub fn open_url(env: &Environment, url: &str) -> OpenOutcome {
    open_argument(env, url.as_ref())
}

/// Write `data` to a new file with `extension` in `media/` of the cache
/// directory, and start the opener with its path.
pub fn open_media(env: &Environment, data: &[u8], extension: &str) -> OpenOutcome {
    match write_media(env, data, extension) {
        Some(path) => open_argument(env, path.as_os_str()),
        None => OpenOutcome::Failed,
    }
}

fn write_media(env: &Environment, data: &[u8], extension: &str) -> Option<PathBuf> {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let dir = Dirs::locate(env)?.make_dir(LottFile::Media).ok()?;
    let name = format!(
        "{}-{}.{extension}",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::Relaxed)
    );
    let path = dir.join(name);
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&path)
        .ok()?;
    file.write_all(data).ok()?;
    Some(path)
}

fn open_argument(env: &Environment, argument: &OsStr) -> OpenOutcome {
    let Some(program) = find_in_path(env, opener_name()) else {
        return OpenOutcome::Failed;
    };
    let Ok(mut child) = Command::new(program)
        .arg(argument)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    else {
        return OpenOutcome::Failed;
    };
    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                return if status.success() {
                    OpenOutcome::Started
                } else {
                    OpenOutcome::Failed
                };
            }
            Ok(None) if start.elapsed() >= OPEN_WAIT => {
                // The opener runs on: let it finish by itself.
                thread::spawn(move || {
                    let _ = child.wait();
                });
                return OpenOutcome::Started;
            }
            Ok(None) => thread::sleep(Duration::from_millis(20)),
            Err(_) => return OpenOutcome::Failed,
        }
    }
}
