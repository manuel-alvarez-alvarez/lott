//! A pseudo-terminal for the tests that need a real process and a real terminal.

use std::io::{Read, Write};
use std::num::NonZeroU16;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use nix::sys::termios::{LocalFlags, cfgetispeed, cfgetospeed};
use portable_pty::{
    Child, CommandBuilder, ExitStatus, MasterPty, PtyPair, PtySize, SlavePty, native_pty_system,
};

const TIMEOUT: Duration = Duration::from_secs(10);
/// The longest wait between two checks of a condition. New output wakes a
/// wait at once; this bound is for a condition outside the output, such as a
/// file.
const POLL: Duration = Duration::from_millis(10);
/// The longest wait between two checks of a condition that a test times closely.
const FAST_POLL: Duration = Duration::from_millis(1);
/// The quiet time after which the output of a process that exited is complete.
const SETTLE: Duration = Duration::from_millis(30);
/// The time that a dropped terminal gives its process to stop after `SIGHUP`.
const STOP_LIMIT: Duration = Duration::from_secs(5);

/// The count of the reads of the output. The reader thread counts each read
/// and wakes each wait.
#[derive(Default)]
struct Reads {
    count: Mutex<u64>,
    changed: Condvar,
}

impl Reads {
    fn count(&self) -> u64 {
        *self.count.lock().unwrap()
    }

    fn add(&self) {
        *self.count.lock().unwrap() += 1;
        self.changed.notify_all();
    }

    /// Wait until a read after `seen`, or until `timeout`. True for a read.
    fn wait_after(&self, seen: u64, timeout: Duration) -> bool {
        let count = self.count.lock().unwrap();
        let (count, _) = self
            .changed
            .wait_timeout_while(count, timeout, |count| *count == seen)
            .unwrap();
        *count != seen
    }
}

pub const ENTER_ALTERNATE_SCREEN: &str = "\x1b[?1049h";
pub const LEAVE_ALTERNATE_SCREEN: &str = "\x1b[?1049l";
/// Two `Ctrl+C` within 2 seconds: the keys that quit when no session works.
pub const QUIT: &[u8] = b"\x03\x03";
/// The name and the version of `lott`, as the start view shows them.
pub const NAME_AND_VERSION: &str = concat!("lott ", env!("CARGO_PKG_VERSION"));

/// The variables that name the terminal that runs the tests, and its colours.
/// They change the icons, the colors and the notification method of `lott`.
const TERMINAL_VARIABLES: &[&str] = &[
    "COLORFGBG",
    "COLORTERM",
    "NO_COLOR",
    "TERM_PROGRAM",
    "TERM_PROGRAM_VERSION",
    "KITTY_WINDOW_ID",
    "TMUX",
    "WEZTERM_EXECUTABLE",
    "GHOSTTY_RESOURCES_DIR",
];

/// A command for `program` in the terminal of a test.
///
/// The terminal of the test is not the terminal that runs the tests, so the
/// command has none of [`TERMINAL_VARIABLES`], and `TERM` names an xterm of
/// 256 colors. A test sets a variable after this call to name a terminal.
pub fn command(program: impl AsRef<std::ffi::OsStr>) -> CommandBuilder {
    let mut command = CommandBuilder::new(program);
    for name in TERMINAL_VARIABLES {
        command.env_remove(name);
    }
    command.env("TERM", "xterm-256color");
    command
}

pub struct Terminal {
    // `None` after `close`.
    master: Option<Box<dyn MasterPty + Send>>,
    input: Option<Box<dyn Write + Send>>,
    reader: Option<JoinHandle<()>>,
    closing: Arc<AtomicBool>,
    // The slave stays open, so the terminal modes stay readable after the exit.
    _slave: Box<dyn SlavePty + Send>,
    child: Box<dyn Child + Send + Sync>,
    output: Arc<Mutex<Vec<u8>>>,
    reads: Arc<Reads>,
    modes_before_start: String,
    // The state directory of a test that names none, so that no test
    // writes the state files of the user.
    _state: Option<tempfile::TempDir>,
}

impl Terminal {
    /// Start `command` as the owner of a new terminal of 100x30.
    pub fn start(mut command: CommandBuilder) -> Self {
        // The test terminal shows the full screen. A test that sets `TERM` keeps it.
        if command.get_env("TERM").is_none_or(|term| term.is_empty()) {
            command.env("TERM", "xterm-256color");
        }
        // A test that sets its own home or state directory keeps it.
        let inherited = |name: &str| command.get_env(name) == std::env::var_os(name).as_deref();
        let state = (inherited("HOME") && inherited("XDG_STATE_HOME")).then(|| {
            let dir = tempfile::tempdir().expect("a temporary directory");
            command.env("XDG_STATE_HOME", dir.path());
            dir
        });
        let pty = open_pty();
        let modes_before_start = modes(pty.master.as_ref());
        let mut reader = pty.master.try_clone_reader().expect("the reader opens");
        let input = pty.master.take_writer().expect("the writer opens");
        let child = pty
            .slave
            .spawn_command(command)
            .expect("the process starts");
        let output = Arc::new(Mutex::new(Vec::new()));
        let sink = Arc::clone(&output);
        let reads = Arc::new(Reads::default());
        let counter = Arc::clone(&reads);
        let closing = Arc::new(AtomicBool::new(false));
        let stop = Arc::clone(&closing);
        let reader = thread::spawn(move || {
            let mut buffer = [0; 4096];
            while let Ok(count @ 1..) = reader.read(&mut buffer) {
                sink.lock().unwrap().extend_from_slice(&buffer[..count]);
                counter.add();
                if stop.load(Ordering::SeqCst) {
                    break;
                }
            }
        });
        Terminal {
            master: Some(pty.master),
            input: Some(input),
            reader: Some(reader),
            closing,
            _slave: pty.slave,
            child,
            output,
            reads,
            modes_before_start,
            _state: state,
        }
    }

    /// Everything that the process wrote to the terminal.
    pub fn output(&self) -> String {
        String::from_utf8_lossy(&self.output.lock().unwrap()).into_owned()
    }

    /// The position of the end of the output, for [`Self::output_since`].
    ///
    /// The position counts bytes. A read can end inside a character, so the
    /// length of [`Self::output`] can differ from it.
    pub fn mark(&self) -> usize {
        self.output.lock().unwrap().len()
    }

    /// The output that the process wrote after `mark`.
    pub fn output_since(&self, mark: usize) -> String {
        String::from_utf8_lossy(&self.output.lock().unwrap()[mark..]).into_owned()
    }

    /// What a terminal of the present size shows after all the output.
    pub fn screen(&self) -> vt100::Screen {
        let size = self.master().get_size().expect("the size is readable");
        screen_of(&self.output.lock().unwrap(), size.cols, size.rows)
    }

    /// Wait until `holds` is true. Fail after the timeout.
    pub fn wait_until(&self, claim: &str, holds: impl Fn(&Self) -> bool) {
        self.poll_until(POLL, claim, holds);
    }

    /// Wait as [`Self::wait_until`] does, with more checks for a test that measures the time.
    pub fn wait_until_fast(&self, claim: &str, holds: impl Fn(&Self) -> bool) {
        self.poll_until(FAST_POLL, claim, holds);
    }

    /// Wait as [`Self::wait_until`] does, for a claim that needs `timeout` of real time.
    pub fn wait_until_within(&self, timeout: Duration, claim: &str, holds: impl Fn(&Self) -> bool) {
        self.poll_until_within(POLL, timeout, claim, holds);
    }

    fn poll_until(&self, poll: Duration, claim: &str, holds: impl Fn(&Self) -> bool) {
        self.poll_until_within(poll, TIMEOUT, claim, holds);
    }

    fn poll_until_within(
        &self,
        poll: Duration,
        timeout: Duration,
        claim: &str,
        holds: impl Fn(&Self) -> bool,
    ) {
        assert!(
            self.holds_within(poll, timeout, holds),
            "timeout: {claim}\noutput: {:?}",
            self.output()
        );
    }

    /// Wait until `holds` is true, or until `timeout`. True when it holds.
    /// For a test that acts when a wait ends without the condition.
    pub fn wait_at_most(&self, timeout: Duration, holds: impl Fn(&Self) -> bool) -> bool {
        self.holds_within(POLL, timeout, holds)
    }

    /// Check `holds` at each new output, and at least once per `poll`.
    fn holds_within(
        &self,
        poll: Duration,
        timeout: Duration,
        holds: impl Fn(&Self) -> bool,
    ) -> bool {
        let start = Instant::now();
        loop {
            let seen = self.reads.count();
            if holds(self) {
                return true;
            }
            let left = timeout.saturating_sub(start.elapsed());
            if left.is_zero() {
                return false;
            }
            self.reads.wait_after(seen, poll.min(left));
        }
    }

    pub fn wait_for_first_screen(&self) {
        self.wait_until("the first screen appears", |terminal| {
            let screen = terminal.screen();
            // A fast agent can replace the start screen, so the version text
            // is not a safe condition.
            screen.alternate_screen() && !screen.contents().trim().is_empty()
        });
    }

    pub fn press(&mut self, keys: &[u8]) {
        let input = self.input.as_mut().expect("the terminal is open");
        input.write_all(keys).expect("the terminal takes keys");
        input.flush().expect("the terminal takes keys");
    }

    /// Change the terminal size. The process receives `SIGWINCH`.
    pub fn resize(&self, columns: u16, rows: u16) {
        self.master()
            .resize(size(columns, rows))
            .expect("the terminal changes its size");
    }

    /// Send a signal from another process.
    pub fn signal(&self, name: &str) {
        let process = self.child.process_id().expect("the process has an id");
        let status = std::process::Command::new("kill")
            .args(["-s", name, &process.to_string()])
            .status()
            .expect("kill runs");
        assert!(status.success());
    }

    pub fn is_running(&mut self) -> bool {
        self.child
            .try_wait()
            .expect("the state is readable")
            .is_none()
    }

    pub fn wait_for_exit(&mut self) -> ExitStatus {
        let start = Instant::now();
        loop {
            if let Some(status) = self.child.try_wait().expect("the state is readable") {
                self.wait_for_output_to_settle();
                return status;
            }
            assert!(
                start.elapsed() < TIMEOUT,
                "timeout: the process exits\noutput: {:?}",
                self.output()
            );
            // The exit is not an event of the output: check it at each bound.
            self.reads.wait_after(self.reads.count(), POLL);
        }
    }

    /// The reader thread can still hold the last output of a process that
    /// exited. Wait until the output stops growing.
    fn wait_for_output_to_settle(&self) {
        while self.reads.wait_after(self.reads.count(), SETTLE) {}
    }

    /// Close the terminal, as a closed window does.
    pub fn close(mut self) -> ExitStatus {
        // The reader holds the terminal open until it reads again and stops.
        // A new size makes the process write.
        self.closing.store(true, Ordering::SeqCst);
        self.resize(90, 25);
        let reader = self.reader.take().expect("the terminal is open");
        reader.join().expect("the reader stops");
        self.input = None;
        self.master = None;
        self.wait_for_exit()
    }

    fn master(&self) -> &(dyn MasterPty + Send) {
        self.master.as_deref().expect("the terminal is open")
    }

    /// Whether the input mode differs from the mode before the start.
    pub fn input_mode_changed(&self) -> bool {
        modes(self.master()) != self.modes_before_start
    }

    /// Wait for the primary screen, then check the cursor and the input mode.
    pub fn assert_restored(&self) {
        self.wait_until("the terminal has the primary screen", |terminal| {
            terminal.output().contains(LEAVE_ALTERNATE_SCREEN)
                && !terminal.screen().alternate_screen()
                && !terminal.screen().hide_cursor()
        });
        assert_eq!(modes(self.master()), self.modes_before_start);
    }
}

impl Drop for Terminal {
    fn drop(&mut self) {
        // A failed test must not leave a process behind. `SIGHUP` makes
        // `lott` stop its agent, which takes up to 2 seconds. A kill comes
        // after `STOP_LIMIT`, and the fake agent then exits on its own.
        if !matches!(self.child.try_wait(), Ok(None)) {
            return;
        }
        if let Some(pid) = self
            .child
            .process_id()
            .and_then(|id| rustix::process::Pid::from_raw(i32::try_from(id).ok()?))
        {
            let _ = rustix::process::kill_process(pid, rustix::process::Signal::HUP);
        }
        let start = Instant::now();
        while matches!(self.child.try_wait(), Ok(None)) && start.elapsed() < STOP_LIMIT {
            thread::sleep(POLL);
        }
        if matches!(self.child.try_wait(), Ok(None)) {
            let _ = self.child.kill();
        }
        let _ = self.child.wait();
    }
}

/// What a new terminal of the given size shows after `output`.
pub fn screen_of(output: &[u8], columns: u16, rows: u16) -> vt100::Screen {
    let nonzero = |number| NonZeroU16::new(number).expect("the size is not zero");
    let mut parser = vt100::Parser::new(nonzero(rows), nonzero(columns), 0);
    parser.process(output);
    parser.screen().clone()
}

/// The text of `screen`, with each run of white space as one space.
///
/// `lott` wraps a long line at a space, so a row end can stand for a space.
/// A long temporary path, as macOS gives, can wrap a line that fits on Linux.
pub fn flowing_text(screen: &vt100::Screen) -> String {
    screen
        .contents()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Open a pseudo-terminal of 100x30.
///
/// Under load, the macOS kernel can fail an open with its internal code -6
/// (`EREDRIVEOPEN`), which means "open again". So a failed open runs again.
fn open_pty() -> PtyPair {
    const ATTEMPTS: usize = 5;
    let mut attempt = 1;
    loop {
        match native_pty_system().openpty(size(100, 30)) {
            Ok(pty) => return pty,
            Err(error) if attempt < ATTEMPTS => {
                eprintln!("open of a pseudo-terminal, attempt {attempt}: {error}");
                attempt += 1;
            }
            Err(error) => panic!("a pseudo-terminal opens: {error}"),
        }
    }
}

fn size(columns: u16, rows: u16) -> PtySize {
    PtySize {
        rows,
        cols: columns,
        pixel_width: 0,
        pixel_height: 0,
    }
}

/// The modes of the terminal, without the state bits of the kernel.
///
/// The macOS kernel sets the state bit `PENDIN` at each change to canonical
/// input, and clears it at the next input. It is not a mode, so a restored
/// terminal can show it.
fn modes(master: &(dyn MasterPty + Send)) -> String {
    let mut modes = master.get_termios().expect("the modes are readable");
    modes.local_flags.remove(LocalFlags::PENDIN);
    // The debug text of `Termios` also shows a copy that ignores the change above.
    format!(
        "{:?} {:?} {:?} {:?} {:?} {:?} {:?}",
        modes.input_flags,
        modes.output_flags,
        modes.control_flags,
        modes.local_flags,
        modes.control_chars,
        cfgetispeed(&modes),
        cfgetospeed(&modes),
    )
}

/// The version of ACP that one run of a test speaks.
///
/// A test writes its script in the ACP v1 form. For [`Version::V2`],
/// [`Version::select`] makes `lott` ask for v2 and makes the fake agent speak
/// v2 through its bridge. Thus one test runs a scenario in both versions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Version {
    V1,
    V2,
}

impl Version {
    /// Select this version for the `lott` of `command`. Call it before the
    /// other arguments, because its option goes before `--`.
    pub fn select(self, command: &mut CommandBuilder) {
        if self == Version::V2 {
            command.args(["--protocol", "2"]);
            command.env(lott_fake_agent::V2_VARIABLE, "1");
        }
    }
}

/// The name of a test and its function, which takes the [`Version`].
pub type VersionTest = (&'static str, fn(Version));

/// One trial for each test and version, with the names `v1::<name>` and
/// `v2::<name>`, after the name of `module`.
pub fn in_both_versions(module: &str, tests: &[VersionTest]) -> Vec<libtest_mimic::Trial> {
    [Version::V1, Version::V2]
        .into_iter()
        .flat_map(|version| {
            let prefix = match version {
                Version::V1 => "v1",
                Version::V2 => "v2",
            };
            tests.iter().map(move |&(name, test)| {
                libtest_mimic::Trial::test(
                    trial_name(module, format!("{prefix}::{name}")),
                    move || {
                        test(version);
                        Ok(())
                    },
                )
            })
        })
        .collect()
}

/// One trial for each test, in ACP v1 only, with the name `v1::<name>`. Use
/// it for a test whose scenario does not apply to v2.
pub fn in_v1_only(module: &str, tests: &[VersionTest]) -> Vec<libtest_mimic::Trial> {
    tests
        .iter()
        .map(|&(name, test)| {
            libtest_mimic::Trial::test(trial_name(module, format!("v1::{name}")), move || {
                test(Version::V1);
                Ok(())
            })
        })
        .collect()
}

/// The name `<module>::<name>` of a trial of the module `module`, as
/// `module_path!` gives it. A filter on the module selects its tests.
pub fn trial_name(module: &str, name: impl std::fmt::Display) -> String {
    let module = module.rsplit("::").next().unwrap_or(module);
    format!("{module}::{name}")
}
