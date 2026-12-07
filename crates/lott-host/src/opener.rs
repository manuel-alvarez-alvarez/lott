//! The system opener of a URL question.
//!
//! The program is `open` on macOS and `xdg-open` elsewhere. It runs with no
//! shell, with the URL as its one argument, and with no terminal input and no
//! terminal output.

use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use lott_core::OpenOutcome;

use crate::Environment;
use crate::clipboard::find_in_path;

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
    let Some(program) = find_in_path(env, opener_name()) else {
        return OpenOutcome::Failed;
    };
    let Ok(mut child) = Command::new(program)
        .arg(url)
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
