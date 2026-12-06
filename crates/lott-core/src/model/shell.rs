//! The `!` commands of the user: the item of the timeline, its output and the
//! text that a shell chip puts in a prompt.
//!
//! The `shell-commands` capability owns the rules.

use std::sync::OnceLock;
use std::time::{Duration, Instant};

use crate::safety::TerminalLine;
use crate::safety::TerminalOutput;

/// The bytes of output that `lott` keeps for one command. The limit bounds the
/// memory of `lott`.
pub const KEPT_OUTPUT_BYTES: usize = 1 << 20;

/// The first line of the output of a command that dropped earlier output.
pub const DROPPED_LINE: &str = "\u{2026} earlier output dropped";

/// The first line inside the fence of an attached output that has left out
/// characters.
pub const CUT_LINE: &str = "[output cut]";

/// How a command ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ShellState {
    /// The process runs.
    Running,
    /// The process exited with this status.
    Exited(i32),
    /// A signal ended the process. It holds the name, such as `SIGKILL`.
    Signaled(String),
    /// The shell program did not start. It holds the system error.
    NotStarted(String),
}

/// The output of a command: exactly its last [`KEPT_OUTPUT_BYTES`] bytes.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ShellOutput {
    raw: Vec<u8>,
    dropped: bool,
    /// The lines of `raw`. A read makes them, so that a burst of output costs
    /// no parse for each chunk.
    text: OnceLock<TerminalOutput>,
}

impl ShellOutput {
    /// Add `bytes`. Past the limit, the earliest bytes go.
    pub fn push(&mut self, bytes: &[u8]) {
        self.raw.extend_from_slice(bytes);
        if self.raw.len() > KEPT_OUTPUT_BYTES {
            let cut = self.raw.len() - KEPT_OUTPUT_BYTES;
            self.raw.drain(..cut);
            self.dropped = true;
        }
        self.text = OnceLock::new();
    }

    /// The output has ended. A partial UTF-8 sequence at its end is U+FFFD.
    pub fn finish(&mut self) {}

    fn parsed(&self) -> &TerminalOutput {
        self.text
            .get_or_init(|| TerminalOutput::from_bytes(&self.raw))
    }

    /// Whether `lott` dropped earlier output.
    pub fn dropped(&self) -> bool {
        self.dropped
    }

    /// Whether the command wrote no output.
    pub fn is_empty(&self) -> bool {
        self.raw.is_empty() && !self.dropped
    }

    /// The lines of the kept output. A line break at the end of the output
    /// does not start a new line.
    pub fn lines(&self) -> Vec<&TerminalLine> {
        let mut lines: Vec<&TerminalLine> = self.parsed().lines().collect();
        if self.raw.last() == Some(&b'\n')
            && lines
                .last()
                .is_some_and(|line| line.plain_text().is_empty())
        {
            lines.pop();
        }
        lines
    }

    /// The text of the lines, with no colour and no control sequence.
    pub fn plain_text(&self) -> String {
        self.lines()
            .iter()
            .map(|line| line.plain_text())
            .collect::<Vec<_>>()
            .join("\n")
    }
}

/// A local `!` command of the user.
#[derive(Clone, Debug, PartialEq)]
pub struct ShellCommand {
    /// The number that `lott` gave to the command.
    pub id: u64,
    pub command: String,
    pub state: ShellState,
    pub output: ShellOutput,
    /// The time from the start of the process to its end.
    pub duration: Option<Duration>,
    /// The time when `lott` started the command, on the clock of `lott`.
    pub started: Instant,
}

impl ShellCommand {
    pub(crate) fn new(id: u64, command: String, started: Instant) -> Self {
        ShellCommand {
            id,
            command,
            state: ShellState::Running,
            output: ShellOutput::default(),
            duration: None,
            started,
        }
    }

    /// Whether the process runs.
    pub fn running(&self) -> bool {
        self.state == ShellState::Running
    }

    /// The first line of the command.
    pub fn first_line(&self) -> &str {
        self.command.lines().next().unwrap_or_default()
    }

    /// The text of the state: `✓` (`+` in ASCII), `exit N`, `signal NAME` or
    /// `Could not start: <error>`. A command that runs has none.
    pub fn state_text(&self, ascii: bool) -> Option<String> {
        match &self.state {
            ShellState::Running => None,
            ShellState::Exited(0) => Some(if ascii { "+" } else { "\u{2713}" }.to_owned()),
            ShellState::Exited(code) => Some(format!("exit {code}")),
            ShellState::Signaled(name) => Some(format!("signal {name}")),
            ShellState::NotStarted(error) => Some(format!("Could not start: {error}")),
        }
    }

    /// The text of the duration, when it is 1 second or more.
    pub fn duration_text(&self) -> Option<String> {
        self.duration
            .filter(|duration| *duration >= Duration::from_secs(1))
            .map(format_duration)
    }

    /// The output as the full detail of the item shows it, with no colour:
    /// the line of dropped output, then each kept line.
    pub fn full_text(&self) -> String {
        let mut lines: Vec<String> = Vec::new();
        if self.output.dropped() {
            lines.push(DROPPED_LINE.to_owned());
        }
        lines.extend(self.output.lines().iter().map(|line| line.plain_text()));
        lines.join("\n")
    }

    /// The `text` block that the shell chip of this command puts in a prompt:
    /// the command, the status and the fenced output. At most the last
    /// `max_chars` characters of the output stay.
    pub fn prompt_text(&self, max_chars: u64) -> String {
        let status = match &self.state {
            ShellState::Exited(code) => code.to_string(),
            ShellState::Signaled(name) => format!("signal {name}"),
            ShellState::Running | ShellState::NotStarted(_) => "unknown".to_owned(),
        };
        let mut text = format!("Shell command: {}\nExit status: {status}\n", self.command);
        if self.output.is_empty() {
            text.push_str("(no output)");
            return text;
        }
        let output = self.output.plain_text();
        let count = output.chars().count();
        let max = usize::try_from(max_chars).unwrap_or(usize::MAX);
        let (kept, cut) = if count > max {
            (output.chars().skip(count - max).collect::<String>(), true)
        } else {
            (output, self.output.dropped())
        };
        let fence = "`".repeat(longest_backtick_run(&kept).max(2) + 1);
        text.push_str(&fence);
        text.push('\n');
        if cut {
            text.push_str(CUT_LINE);
            text.push('\n');
        }
        text.push_str(&kept);
        text.push('\n');
        text.push_str(&fence);
        text
    }
}

fn longest_backtick_run(text: &str) -> usize {
    let mut longest = 0;
    let mut run = 0;
    for c in text.chars() {
        if c == '`' {
            run += 1;
            longest = longest.max(run);
        } else {
            run = 0;
        }
    }
    longest
}

/// A duration as `2.1s`, `1m 02s` or `1h 01m 02s`. The tenth rounds down.
pub fn format_duration(duration: Duration) -> String {
    let total = duration.as_secs();
    let (hours, minutes, seconds) = (total / 3600, total / 60 % 60, total % 60);
    if hours > 0 {
        format!("{hours}h {minutes:02}m {seconds:02}s")
    } else if minutes > 0 {
        format!("{minutes}m {seconds:02}s")
    } else {
        format!("{seconds}.{}s", duration.subsec_millis() / 100)
    }
}

/// What the host reports about a running command.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ShellEvent {
    /// The process wrote these bytes. Standard output and standard error are
    /// one stream.
    Output { id: u64, bytes: Vec<u8> },
    /// The shell process ended, and the output that was ready came before.
    Ended {
        id: u64,
        exit: ShellExit,
        duration: Duration,
    },
    /// The shell program did not start.
    NotStarted { id: u64, error: String },
}

/// The end of a shell process.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ShellExit {
    Code(i32),
    /// The name of the signal, such as `SIGKILL`.
    Signal(String),
}

/// A request of the state to the host.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ShellRequest {
    /// Run `command` as `<shell> -c <command>` in `directory`.
    Start {
        id: u64,
        command: String,
        directory: std::path::PathBuf,
    },
    /// Send `SIGINT` to the process group of the command.
    Interrupt(u64),
    /// Send `SIGKILL` to the process group of the command.
    Kill(u64),
}
