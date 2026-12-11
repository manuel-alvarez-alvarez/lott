//! The agent process: its start, its streams, its end and its stop.
//!
//! This part does not depend on the protocol version. A [`Protocol`] gives
//! the rules for the lines of the agent output and runs the handshake.
//!
//! Threads:
//!
//! - The writer writes the lines of the protocol to the input of the agent.
//! - The reader reads the output of the agent and gives each line to the protocol.
//! - The error reader keeps the last lines of the error output.
//! - The protocol thread runs the handshake and the connection.
//! - The supervisor owns the process. It alone sends events to the state.
//! - The starter starts each agent process. It runs until `lott` exits.

use std::collections::VecDeque;
use std::ffi::OsStr;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::Path;
use std::process::{Child, ChildStdin, Command, ExitStatus, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant, SystemTime};

use futures::channel::mpsc as async_mpsc;
use lott_core::diagnostics::{
    Direction, EntryKind, IgnoreReason, LogEntry, MAX_ERROR_LINE_CHARS, WireItem, WireTap,
};
use lott_core::{
    AgentCommand, AgentEvent, AgentFailure, AgentLink, FailureKind, ModelCommand, ProcessEnd,
};

use crate::local_clock;

/// The number of lines of error output that a failure shows.
const ERROR_LINES: usize = 10;
/// The longest line of error output that `lott` keeps, in characters.
const ERROR_LINE_LENGTH: usize = 500;
/// The time that the agent gets to stop after the end of its input.
const STOP_TIME: Duration = Duration::from_secs(2);
/// The time that the supervisor waits for the last data of a stream.
const DRAIN_TIME: Duration = Duration::from_millis(500);
/// The time between two checks of the process state.
const POLL_TIME: Duration = Duration::from_millis(20);

/// The lines that the protocol writes to the agent.
pub(crate) type Outgoing =
    std::pin::Pin<Box<dyn futures::Sink<String, Error = std::io::Error> + Send>>;
/// The lines of the agent output that the protocol reads.
pub(crate) type Incoming = async_mpsc::UnboundedReceiver<std::io::Result<String>>;
/// The commands of the model that the protocol reads.
pub(crate) type Commands = async_mpsc::UnboundedReceiver<ModelCommand>;

/// The rules of one protocol version.
pub(crate) trait Protocol: Sync {
    /// Tell what one line of the agent output is.
    fn classify(&self, line: &str) -> Line;

    /// Run the handshake and then the connection, until the incoming lines end.
    /// Give the result of the handshake to `report` one time, and then the
    /// events of the connection.
    ///
    /// `program` is the file name of the agent program.
    fn run(
        &self,
        outgoing: Outgoing,
        incoming: Incoming,
        commands: Commands,
        program: String,
        tap: Option<Arc<dyn WireTap>>,
        report: Box<dyn Fn(Report) + Send>,
    );
}

/// What the protocol reports to the supervisor.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Report {
    Handshake(Handshake),
    /// An event of the connection after the handshake.
    Event(AgentEvent),
}

/// The kind of a line of the agent output.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Line {
    /// A valid message.
    Message,
    /// A valid response. The handshake has only one response.
    Response,
    /// A line that is not a valid message.
    Invalid,
}

/// The result of the handshake.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Handshake {
    Connected {
        name: String,
    },
    Failed {
        cause: String,
    },
    /// The connection ended before a response.
    Ended,
    /// The agent selected ACP v1 in answer to a v2 request.
    Downgrade,
}

/// A notice to the supervisor.
enum Notice {
    Handshake(Handshake),
    Event(AgentEvent),
    InvalidMessage,
    OutputClosed,
    ErrorOutputClosed,
    Stop,
}

enum Writer {
    Line(String),
    Close,
}

/// What the supervisor runs after a downgrade stopped the agent process.
pub(crate) type Downgrade = Box<dyn FnOnce() + Send>;

/// Start the agent process and the handshake.
///
/// After a [`Handshake::Downgrade`], the supervisor stops the process, reports
/// no failure and runs `downgrade`.
pub(crate) fn start(
    command: &AgentCommand,
    events: Box<dyn Fn(AgentEvent) + Send>,
    protocol: &'static dyn Protocol,
    tap: Option<Arc<dyn WireTap>>,
    downgrade: Option<Downgrade>,
) -> Box<dyn AgentLink + Send> {
    let mut agent = Command::new(&command.program);
    agent
        .args(&command.args)
        .envs(&command.env)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .process_group(0);
    let spawned = spawn(agent);
    let mut child = match spawned {
        Ok(child) => child,
        Err(error) => {
            events(AgentEvent::Failed(AgentFailure {
                kind: FailureKind::Start {
                    program: command.program.to_string_lossy().into_owned(),
                    error: error.to_string(),
                    not_found: error.kind() == std::io::ErrorKind::NotFound,
                },
                error_output: Vec::new(),
            }));
            return Box::new(Stopped);
        }
    };
    let (input, output, error) = (
        child.stdin.take().expect("the input is a pipe"),
        child.stdout.take().expect("the output is a pipe"),
        child.stderr.take().expect("the error output is a pipe"),
    );
    let (notices, inbox) = mpsc::channel();
    let tail = Arc::new(Mutex::new(VecDeque::new()));

    let writer = start_writer(input);
    start_error_reader(error, Arc::clone(&tail), notices.clone(), tap.clone());
    let incoming = start_reader(output, protocol, notices.clone(), tap.clone());
    let outgoing = outgoing_sink(writer.clone());
    let program = program_file_name(&command.program);
    let report = Mutex::new(notices.clone());
    let (commands, orders) = async_mpsc::unbounded();
    thread::spawn(move || {
        protocol.run(
            outgoing,
            incoming,
            orders,
            program,
            tap,
            Box::new(move |report_item| {
                let notice = match report_item {
                    Report::Handshake(handshake) => Notice::Handshake(handshake),
                    Report::Event(event) => Notice::Event(event),
                };
                let _ = report.lock().expect("the sender is whole").send(notice);
            }),
        );
    });

    let supervisor = Supervisor {
        child,
        inbox,
        writer,
        tail,
        events,
        settled: false,
        output_closed: false,
        error_closed: false,
        downgrade,
    };
    let thread = thread::spawn(move || supervisor.run());
    Box::new(Running {
        notices,
        commands,
        thread,
    })
}

/// A request to the starter: the command and where its result goes.
type Start = (Command, Sender<std::io::Result<Child>>);

/// Start `command` on the starter thread.
///
/// On Linux, the parent-death signal of a process comes when the thread that
/// started it ends. A thread that ends early, such as the supervisor after a
/// downgrade, must not start an agent.
fn spawn(command: Command) -> std::io::Result<Child> {
    static STARTER: OnceLock<Mutex<Sender<Start>>> = OnceLock::new();
    let starter = STARTER.get_or_init(|| {
        let (sender, requests) = mpsc::channel::<Start>();
        thread::Builder::new()
            .name("agent starter".into())
            .spawn(move || {
                for (mut command, result) in requests {
                    let _ = result.send(command.spawn());
                }
            })
            .expect("the starter thread starts");
        Mutex::new(sender)
    });
    let (result, spawned) = mpsc::channel();
    starter
        .lock()
        .expect("the starter is whole")
        .send((command, result))
        .expect("the starter runs until lott exits");
    spawned.recv().expect("the starter answers each request")
}

fn program_file_name(program: &OsStr) -> String {
    Path::new(program)
        .file_name()
        .unwrap_or(program)
        .to_string_lossy()
        .into_owned()
}

fn start_writer(mut input: ChildStdin) -> Sender<Writer> {
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || {
        // The end of the loop drops the input. The agent then reads its end.
        while let Ok(Writer::Line(line)) = receiver.recv() {
            let written = input
                .write_all(line.as_bytes())
                .and_then(|()| input.write_all(b"\n"))
                .and_then(|()| input.flush());
            if written.is_err() {
                break;
            }
        }
    });
    sender
}

fn outgoing_sink(writer: Sender<Writer>) -> Outgoing {
    Box::pin(futures::sink::unfold(
        writer,
        |writer, line: String| async move {
            // A stopped writer means that the agent ends. The supervisor reports it.
            let _ = writer.send(Writer::Line(line));
            Ok(writer)
        },
    ))
}

/// Read the agent output. Before the handshake ends, an invalid line fails it.
/// After the handshake, the protocol reads each line and ignores an invalid line.
fn start_reader(
    output: impl Read + Send + 'static,
    protocol: &'static dyn Protocol,
    notices: Sender<Notice>,
    tap: Option<Arc<dyn WireTap>>,
) -> Incoming {
    let (lines, incoming) = async_mpsc::unbounded();
    thread::spawn(move || {
        let mut output = BufReader::new(output);
        let mut handshake = true;
        while let Some(line) = read_line(&mut output) {
            match protocol.classify(&line) {
                Line::Invalid if handshake => {
                    let time = SystemTime::now();
                    let item = WireItem::Message {
                        time,
                        local_time: local_clock(time),
                        direction: Direction::Receive,
                        kind: EntryKind::InvalidLine,
                        method: None,
                        session_update: None,
                        request_id: None,
                        size: line.len(),
                        text: line,
                        ignored: Some(IgnoreReason::InvalidLine),
                    };
                    if let Some(tap) = &tap
                        && let Some(fault) = tap.record(&item)
                    {
                        let _ = notices.send(Notice::Event(AgentEvent::LogFileFault(fault)));
                    }
                    if let Some(entry) = LogEntry::from_wire_item(&item) {
                        let _ = notices.send(Notice::Event(AgentEvent::LogEntry(Box::new(entry))));
                    }
                    let _ = notices.send(Notice::InvalidMessage);
                    return;
                }
                Line::Response => handshake = false,
                Line::Invalid | Line::Message => {}
            }
            if lines.unbounded_send(Ok(line)).is_err() {
                break;
            }
        }
        // The end of `lines` ends the incoming lines of the protocol first.
        drop(lines);
        let _ = notices.send(Notice::OutputClosed);
    });
    incoming
}

fn start_error_reader(
    error: impl Read + Send + 'static,
    tail: Arc<Mutex<VecDeque<String>>>,
    notices: Sender<Notice>,
    tap: Option<Arc<dyn WireTap>>,
) {
    thread::spawn(move || {
        let mut error = BufReader::new(error);
        while let Some(line) = read_line(&mut error) {
            let time = SystemTime::now();
            if let Some(tap) = &tap {
                let item = WireItem::Stderr {
                    time,
                    line: line.clone(),
                };
                if let Some(fault) = tap.record(&item) {
                    let _ = notices.send(Notice::Event(AgentEvent::LogFileFault(fault)));
                }
            }
            let kept: String = line.chars().take(MAX_ERROR_LINE_CHARS).collect();
            let _ = notices.send(Notice::Event(AgentEvent::ErrorLine(kept)));
            let mut tail = tail.lock().expect("the tail is whole");
            if tail.len() == ERROR_LINES {
                tail.pop_front();
            }
            tail.push_back(line.chars().take(ERROR_LINE_LENGTH).collect());
        }
        let _ = notices.send(Notice::ErrorOutputClosed);
    });
}

/// Read one line without its end. Replace each byte that is not UTF-8.
fn read_line(reader: &mut impl BufRead) -> Option<String> {
    let mut line = Vec::new();
    match reader.read_until(b'\n', &mut line) {
        Ok(0) | Err(_) => None,
        Ok(_) => {
            if line.ends_with(b"\n") {
                line.pop();
                if line.ends_with(b"\r") {
                    line.pop();
                }
            }
            Some(String::from_utf8_lossy(&line).into_owned())
        }
    }
}

/// What ends the work of the supervisor before the agent ends.
enum Interrupt {
    Stop,
    HandshakeFailed(String),
    Downgrade,
}

struct Supervisor {
    child: Child,
    inbox: Receiver<Notice>,
    writer: Sender<Writer>,
    tail: Arc<Mutex<VecDeque<String>>>,
    events: Box<dyn Fn(AgentEvent) + Send>,
    /// The handshake has a result.
    settled: bool,
    output_closed: bool,
    error_closed: bool,
    downgrade: Option<Downgrade>,
}

impl Supervisor {
    fn run(mut self) {
        match self.watch() {
            Ok(()) => self.end(),
            Err(interrupt) => self.interrupt(interrupt),
        }
    }

    /// Wait until the agent exits or closes its output.
    fn watch(&mut self) -> Result<(), Interrupt> {
        while !self.output_closed && !self.exited() {
            self.receive(POLL_TIME)?;
        }
        Ok(())
    }

    /// The agent exited or closed its output.
    fn end(mut self) {
        let ended = self
            .wait_until(DRAIN_TIME, |s| s.output_closed)
            .and_then(|()| {
                // The protocol reads all the output before its incoming lines end.
                // A response in the last output then still counts.
                if self.output_closed {
                    self.wait_until(DRAIN_TIME, |s| s.settled)
                } else {
                    Ok(())
                }
            });
        if let Err(interrupt) = ended {
            return self.interrupt(interrupt);
        }
        let end = self.stop_process();
        self.fail(FailureKind::Exit(end));
    }

    fn interrupt(mut self, interrupt: Interrupt) {
        self.stop_process();
        match interrupt {
            Interrupt::HandshakeFailed(cause) => self.fail(FailureKind::Handshake { cause }),
            Interrupt::Downgrade => {
                if let Some(downgrade) = self.downgrade.take() {
                    downgrade();
                }
            }
            Interrupt::Stop => {}
        }
    }

    /// Report a failure after the process stops, with the last error output.
    fn fail(mut self, kind: FailureKind) {
        // An interrupt cannot come now. The agent process has stopped.
        let _ = self.wait_until(DRAIN_TIME, |s| s.error_closed);
        let error_output = self
            .tail
            .lock()
            .expect("the tail is whole")
            .iter()
            .cloned()
            .collect();
        (self.events)(AgentEvent::Failed(AgentFailure { kind, error_output }));
    }

    /// Receive the notices until `done` holds or the time ends.
    fn wait_until(&mut self, limit: Duration, done: fn(&Self) -> bool) -> Result<(), Interrupt> {
        let end = Instant::now() + limit;
        while !done(self) {
            let left = end.saturating_duration_since(Instant::now());
            if left.is_zero() {
                break;
            }
            self.receive(left.min(POLL_TIME))?;
        }
        Ok(())
    }

    /// Receive and apply the next notice, if one comes within `limit`.
    fn receive(&mut self, limit: Duration) -> Result<(), Interrupt> {
        let notice = match self.inbox.recv_timeout(limit) {
            Ok(notice) => notice,
            Err(RecvTimeoutError::Timeout) => return Ok(()),
            // The link holds a sender until it stops, so this does not occur.
            Err(RecvTimeoutError::Disconnected) => return Err(Interrupt::Stop),
        };
        match notice {
            Notice::Handshake(Handshake::Connected { name }) => {
                self.settled = true;
                (self.events)(AgentEvent::Connected { name });
            }
            Notice::Handshake(Handshake::Failed { cause }) => {
                return Err(Interrupt::HandshakeFailed(cause));
            }
            Notice::Handshake(Handshake::Ended) => self.settled = true,
            Notice::Handshake(Handshake::Downgrade) => return Err(Interrupt::Downgrade),
            Notice::Event(event) => (self.events)(event),
            Notice::InvalidMessage => {
                return Err(Interrupt::HandshakeFailed("invalid message".into()));
            }
            Notice::OutputClosed => self.output_closed = true,
            Notice::ErrorOutputClosed => self.error_closed = true,
            Notice::Stop => return Err(Interrupt::Stop),
        }
        Ok(())
    }

    fn exited(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(Some(_)))
    }

    /// Close the input of the agent. Kill the agent if it still runs after
    /// [`STOP_TIME`]. Return after the process stops.
    fn stop_process(&mut self) -> ProcessEnd {
        let _ = self.writer.send(Writer::Close);
        let end = Instant::now() + STOP_TIME;
        let status = loop {
            match self.child.try_wait() {
                Ok(Some(status)) => break Ok(status),
                Ok(None) if Instant::now() < end => thread::sleep(POLL_TIME),
                _ => {
                    let _ = self.child.kill();
                    break self.child.wait();
                }
            }
        };
        status.map_or(ProcessEnd::Status(-1), process_end)
    }
}

fn process_end(status: ExitStatus) -> ProcessEnd {
    match (status.code(), status.signal()) {
        (Some(code), _) => ProcessEnd::Status(code),
        (None, Some(signal)) => ProcessEnd::Signal(signal),
        (None, None) => ProcessEnd::Status(-1),
    }
}

/// The link to a running agent.
struct Running {
    notices: Sender<Notice>,
    commands: async_mpsc::UnboundedSender<ModelCommand>,
    thread: JoinHandle<()>,
}

impl AgentLink for Running {
    fn send(&self, command: ModelCommand) {
        // The protocol has ended when the send fails. The supervisor reports the end.
        let _ = self.commands.unbounded_send(command);
    }

    fn stop(self: Box<Self>) {
        // The supervisor has ended when the send fails.
        let _ = self.notices.send(Notice::Stop);
        let _ = self.thread.join();
    }
}

/// The link to an agent that did not start.
struct Stopped;

impl AgentLink for Stopped {
    fn send(&self, _command: ModelCommand) {}

    fn stop(self: Box<Self>) {}
}
