//! The local processes of the `!` commands.
//!
//! A command runs as `<shell> -c <text>`, with the standard input at
//! `/dev/null`, one pipe for the standard output and the standard error, and a
//! process group of its own.

use std::collections::HashMap;
use std::io::Read;
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use lott_core::{ShellEvent, ShellExit};
use rustix::event::{PollFd, PollFlags, poll};
use rustix::process::{Pid, Signal, kill_process_group};

use crate::Environment;

/// The shell when `SHELL` is not set or is empty.
pub const DEFAULT_SHELL: &str = "/bin/sh";

/// The longest wait of the reader for new output.
const READ_POLL: Duration = Duration::from_millis(20);

/// The bytes that one read takes from the pipe.
const READ_CHUNK: usize = 16 * 1024;

type Emit = Arc<dyn Fn(ShellEvent) + Send + Sync>;

/// The running `!` commands, by their numbers. Each value is the number of the
/// process, which is also the number of its process group.
#[derive(Clone, Debug, Default)]
pub struct ShellRunner {
    shell: Option<std::ffi::OsString>,
    running: Arc<Mutex<HashMap<u64, u32>>>,
}

impl ShellRunner {
    /// A runner for the shell that `SHELL` of `environment` names.
    pub fn new(environment: &Environment) -> Self {
        ShellRunner {
            shell: environment
                .get("SHELL")
                .filter(|value| !value.is_empty())
                .map(std::ffi::OsStr::to_os_string),
            running: Arc::default(),
        }
    }

    /// Start `command` in `directory`, and report through `emit`. The call
    /// does not wait. `emit` gets the output in order, then the end.
    pub fn start(
        &self,
        id: u64,
        command: &str,
        directory: &Path,
        emit: impl Fn(ShellEvent) + Send + Sync + 'static,
    ) {
        let emit: Emit = Arc::new(emit);
        let shell = self.shell.clone().unwrap_or_else(|| DEFAULT_SHELL.into());
        let (reader, writer) = match std::io::pipe() {
            Ok(pipe) => pipe,
            Err(error) => {
                emit(ShellEvent::NotStarted {
                    id,
                    error: error.to_string(),
                });
                return;
            }
        };
        let started = Instant::now();
        let spawned = Command::new(&shell)
            .arg("-c")
            .arg(command)
            .current_dir(directory)
            .stdin(Stdio::null())
            .stdout(
                writer
                    .try_clone()
                    .map(Stdio::from)
                    .unwrap_or_else(|_| Stdio::null()),
            )
            .stderr(Stdio::from(writer))
            .process_group(0)
            .spawn();
        let mut child = match spawned {
            Ok(child) => child,
            Err(error) => {
                emit(ShellEvent::NotStarted {
                    id,
                    error: error.to_string(),
                });
                return;
            }
        };
        if let Ok(mut running) = self.running.lock() {
            running.insert(id, child.id());
        }
        // `Command` closed its copies of the write end. Only the process and
        // the processes that it started hold the pipe now.
        let ended = Arc::new(AtomicBool::new(false));
        let (done_tx, done_rx) = channel::<()>();
        {
            let (emit, ended) = (emit.clone(), ended.clone());
            thread::spawn(move || {
                let mut reader = read_output(id, reader, &ended, &emit);
                let _ = done_tx.send(());
                // A process that the command left in the background can still
                // write. The pipe stays open and its output goes nowhere, so
                // that the process gets no `SIGPIPE` and no full pipe.
                let mut sink = vec![0u8; READ_CHUNK];
                while matches!(reader.read(&mut sink), Ok(1..)) {}
            });
        }
        let running = self.running.clone();
        thread::spawn(move || {
            let status = child.wait();
            let duration = started.elapsed();
            ended.store(true, Ordering::SeqCst);
            // The reader reads what is ready and stops.
            let _ = done_rx.recv();
            if let Ok(mut running) = running.lock() {
                running.remove(&id);
            }
            let exit = match status {
                Ok(status) => match (status.code(), status.signal()) {
                    (Some(code), _) => ShellExit::Code(code),
                    (None, Some(signal)) => ShellExit::Signal(signal_name(signal)),
                    (None, None) => ShellExit::Code(-1),
                },
                Err(_) => ShellExit::Code(-1),
            };
            emit(ShellEvent::Ended { id, exit, duration });
        });
    }

    /// Send `SIGINT` to the process group of the command.
    pub fn interrupt(&self, id: u64) {
        self.signal(id, Signal::INT);
    }

    /// Send `SIGKILL` to the process group of the command.
    pub fn kill(&self, id: u64) {
        self.signal(id, Signal::KILL);
    }

    /// Send `SIGKILL` to the process group of each command that runs.
    pub fn kill_all(&self) {
        let ids: Vec<u64> = self
            .running
            .lock()
            .map(|running| running.keys().copied().collect())
            .unwrap_or_default();
        for id in ids {
            self.kill(id);
        }
    }

    fn signal(&self, id: u64, signal: Signal) {
        let process = self
            .running
            .lock()
            .ok()
            .and_then(|running| running.get(&id).copied());
        if let Some(pid) = process.and_then(|pid| Pid::from_raw(i32::try_from(pid).ok()?)) {
            // The group can be gone already. That is not an error.
            let _ = kill_process_group(pid, signal);
        }
    }
}

/// The most bytes that the reader takes after the end of the process. It is
/// the room of a pipe, so it holds the output that was ready at the end.
const AFTER_EXIT_BYTES: usize = 1 << 20;

/// The longest time that the reader takes after the end of the process.
const AFTER_EXIT_TIME: Duration = Duration::from_millis(200);

/// Read the pipe and report each chunk. After the process ends, read the
/// output that is ready, within a bound of bytes and time, and stop. A
/// process that the command left in the background, and that still writes,
/// does not hold the command.
fn read_output(
    id: u64,
    mut reader: std::io::PipeReader,
    ended: &AtomicBool,
    emit: &Emit,
) -> std::io::PipeReader {
    let mut buffer = vec![0u8; READ_CHUNK];
    let mut after_exit: Option<(Instant, usize)> = None;
    loop {
        if after_exit.is_none() && ended.load(Ordering::SeqCst) {
            after_exit = Some((Instant::now() + AFTER_EXIT_TIME, AFTER_EXIT_BYTES));
        }
        if let Some((deadline, left)) = after_exit
            && (left == 0 || Instant::now() >= deadline)
        {
            return reader;
        }
        let mut fds = [PollFd::new(&reader, PollFlags::IN)];
        let timeout = rustix::event::Timespec {
            tv_sec: 0,
            tv_nsec: i64::try_from(READ_POLL.as_nanos()).unwrap_or(0),
        };
        let ready = poll(&mut fds, Some(&timeout)).unwrap_or(0);
        if ready == 0 {
            if after_exit.is_some() {
                return reader;
            }
            continue;
        }
        match reader.read(&mut buffer) {
            Ok(0) | Err(_) => return reader,
            Ok(count) => {
                if let Some((_, left)) = &mut after_exit {
                    *left = left.saturating_sub(count);
                }
                emit(ShellEvent::Output {
                    id,
                    bytes: buffer[..count].to_vec(),
                });
            }
        }
    }
}

/// The name of a signal number, such as `SIGKILL`.
fn signal_name(number: i32) -> String {
    match number {
        1 => "SIGHUP",
        2 => "SIGINT",
        3 => "SIGQUIT",
        4 => "SIGILL",
        5 => "SIGTRAP",
        6 => "SIGABRT",
        7 => "SIGBUS",
        8 => "SIGFPE",
        9 => "SIGKILL",
        10 => "SIGUSR1",
        11 => "SIGSEGV",
        12 => "SIGUSR2",
        13 => "SIGPIPE",
        14 => "SIGALRM",
        15 => "SIGTERM",
        _ => return format!("SIG{number}"),
    }
    .to_owned()
}
