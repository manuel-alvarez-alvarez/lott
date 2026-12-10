//! The sources of events: raw terminal input (probes, keys, pastes, focus)
//! and operating system signals.
//!
//! Each source has its own thread. A closed terminal can block or end the
//! input reader, and the signal `SIGHUP` must still arrive.

use std::io;
use std::os::fd::OwnedFd;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender, TryRecvError};
use std::sync::{Arc, Condvar, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use lott_core::{AgentEvent, Event, Signal};
use rustix::event::{PollFd, PollFlags, Timespec, poll};
use rustix::io::Errno;
use signal_hook::consts::{SIGHUP, SIGINT, SIGTERM, SIGWINCH};
use signal_hook::iterator::Signals;

use crate::decoder::{Decoded, Decoder};
use crate::probe::{self, PROBE_TIMEOUT, ProbeResults};

/// `None` tells that only the terminal changed, such as its size.
pub(crate) type Message = io::Result<Option<Event>>;

pub(crate) struct Events(Receiver<Message>);

/// Pause, resume and stop control for the background terminal input reader.
pub(crate) struct InputControl {
    wake_write: OwnedFd,
    state: Arc<(Mutex<ReaderState>, Condvar)>,
    ignore_sigint: Arc<AtomicBool>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ReaderState {
    Running,
    PauseRequested,
    Paused,
    Stopped,
}

impl InputControl {
    /// Pause reading standard input and wait until the reader thread is parked.
    pub(crate) fn pause(&self) {
        let (lock, cvar) = &*self.state;
        let mut guard = lock.lock().expect("reader state lock");
        if *guard == ReaderState::Running {
            *guard = ReaderState::PauseRequested;
            let _ = rustix::io::write(&self.wake_write, b"p");
            while *guard == ReaderState::PauseRequested {
                guard = cvar.wait(guard).expect("reader state condvar");
            }
        }
    }

    /// Resume reading standard input after a suspend.
    pub(crate) fn resume(&self) {
        let (lock, cvar) = &*self.state;
        let mut guard = lock.lock().expect("reader state lock");
        if *guard == ReaderState::Paused {
            *guard = ReaderState::Running;
            cvar.notify_all();
        }
    }

    /// Ignore or deliver `SIGINT` from the signal thread. While a terminal
    /// login command child runs, `lott` ignores `SIGINT`.
    pub(crate) fn set_ignore_sigint(&self, ignore: bool) {
        self.ignore_sigint.store(ignore, Ordering::SeqCst);
    }
}

impl Drop for InputControl {
    fn drop(&mut self) {
        let (lock, cvar) = &*self.state;
        let mut guard = lock.lock().expect("reader state lock");
        *guard = ReaderState::Stopped;
        cvar.notify_all();
        drop(guard);
        let _ = rustix::io::write(&self.wake_write, b"s");
    }
}

/// A source of agent events for the loop.
pub(crate) fn agent_events(sender: Sender<Message>) -> Box<dyn Fn(AgentEvent) + Send> {
    // A send fails only after the loop ends. The event is then of no use.
    Box::new(move |event| {
        let _ = sender.send(Ok(Some(Event::Agent(event))));
    })
}

impl Events {
    /// Wait for the next message of a source, until `deadline`. `None`
    /// tells that the deadline came first.
    pub(crate) fn next(&self, deadline: Option<Instant>) -> io::Result<Option<Option<Event>>> {
        let Some(deadline) = deadline else {
            return self
                .0
                .recv()
                .map_err(|_| event_sources_stopped())?
                .map(Some);
        };
        let left = deadline.saturating_duration_since(Instant::now());
        match self.0.recv_timeout(left) {
            Ok(message) => message.map(Some),
            Err(RecvTimeoutError::Timeout) => Ok(None),
            Err(RecvTimeoutError::Disconnected) => Err(event_sources_stopped()),
        }
    }

    /// Take the next message without waiting. `None` means the queue is empty.
    pub(crate) fn try_next(&self) -> Option<Message> {
        match self.0.try_recv() {
            Ok(message) => Some(message),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(Err(event_sources_stopped())),
        }
    }

    /// Wait a short time for a signal. Drop each other message.
    pub(crate) fn late_signal(&self) -> Option<Event> {
        let end = Instant::now() + Duration::from_millis(200);
        loop {
            let left = end.saturating_duration_since(Instant::now());
            match self.0.recv_timeout(left) {
                Ok(Ok(Some(event @ Event::Signal(_)))) => return Some(event),
                Ok(_) => {}
                Err(_) => return None,
            }
        }
    }
}

fn event_sources_stopped() -> io::Error {
    io::Error::other("the event sources stopped")
}

/// Catch the signals that end or resize a run. From here on they do not kill the process.
pub(crate) fn signals() -> io::Result<Signals> {
    Signals::new([SIGINT, SIGTERM, SIGHUP, SIGWINCH])
}

/// Write the start probes and read answers until device attributes arrive or
/// [`PROBE_TIMEOUT`] elapses. Any non-probe input decoded during the wait is
/// returned in `early` so it is not lost.
pub(crate) fn probe(program_status: bool) -> io::Result<(ProbeResults, Vec<Event>, Decoder)> {
    let start = Instant::now();
    let deadline = start + PROBE_TIMEOUT;
    probe::write_probe_queries(&mut io::stdout().lock(), program_status)?;

    let stdin = rustix::stdio::stdin();
    let mut decoder = Decoder::new();
    let mut results = ProbeResults::default();
    let mut early = Vec::new();
    let mut decoded = Vec::new();
    let mut buf = [0u8; 512];

    loop {
        let now = Instant::now();
        if now >= deadline {
            break;
        }
        let remaining = deadline.saturating_duration_since(now);
        let wait = decoder.timeout(now).map_or(remaining, |t| t.min(remaining));
        let ts = duration_to_timespec(wait);
        let mut fds = [PollFd::new(&stdin, PollFlags::IN)];
        match poll(&mut fds, Some(&ts)) {
            Ok(0) => {
                decoder.flush_timeout(Instant::now(), &mut decoded);
                if drain_probe(&mut decoded, &mut results, &mut early) {
                    break;
                }
            }
            Ok(_) => {
                let revents = fds[0].revents();
                if revents.contains(PollFlags::IN) {
                    match rustix::io::read(stdin, &mut buf) {
                        Ok(0) => break,
                        Ok(n) => {
                            decoder.push(&buf[..n], Instant::now(), &mut decoded);
                            if drain_probe(&mut decoded, &mut results, &mut early) {
                                break;
                            }
                        }
                        Err(Errno::INTR) => continue,
                        Err(err) => return Err(io::Error::from(err)),
                    }
                } else if revents.intersects(PollFlags::HUP | PollFlags::ERR | PollFlags::NVAL) {
                    break;
                }
            }
            Err(Errno::INTR) => continue,
            Err(err) => return Err(io::Error::from(err)),
        }
    }

    decoder.flush_timeout(Instant::now(), &mut decoded);
    drain_probe(&mut decoded, &mut results, &mut early);
    Ok((results, early, decoder))
}

fn drain_probe(
    decoded: &mut Vec<Decoded>,
    results: &mut ProbeResults,
    early: &mut Vec<Event>,
) -> bool {
    let mut ended = false;
    for item in decoded.drain(..) {
        match item {
            Decoded::Probe(answer) => {
                if !ended && results.record(answer) {
                    ended = true;
                }
            }
            Decoded::Key(key) => early.push(Event::Key(key)),
            Decoded::Paste(text) => early.push(Event::Paste(text)),
            Decoded::Focus(focused) => early.push(Event::Focus(focused)),
            Decoded::Palette(tone) => early.push(Event::PaletteReport(tone)),
            // The mouse events start after the probes.
            Decoded::Mouse(_) => {}
        }
    }
    ended
}

/// Start the event sources. The terminal must be in raw mode.
///
/// The sender gives the loop the messages of one more source (the agent).
pub(crate) fn start(
    mut signals: Signals,
    decoder: Decoder,
    early: Vec<Event>,
) -> io::Result<(Events, Sender<Message>, InputControl)> {
    let (wake_read, wake_write) = rustix::pipe::pipe().map_err(io::Error::from)?;
    let state = Arc::new((Mutex::new(ReaderState::Running), Condvar::new()));
    let ignore_sigint = Arc::new(AtomicBool::new(false));
    let (sender, receiver) = mpsc::channel();
    for event in early {
        let _ = sender.send(Ok(Some(event)));
    }
    let other = sender.clone();
    let keys = sender.clone();
    let reader_state = Arc::clone(&state);
    let signal_ignore_sigint = Arc::clone(&ignore_sigint);

    thread::spawn(move || {
        read_stdin_loop(wake_read, decoder, keys, reader_state);
    });

    thread::spawn(move || {
        for number in signals.forever() {
            let message = match number {
                SIGINT => {
                    if signal_ignore_sigint.load(Ordering::SeqCst) {
                        continue;
                    }
                    Ok(Some(Event::Signal(Signal::Interrupt)))
                }
                SIGTERM => Ok(Some(Event::Signal(Signal::Terminate))),
                SIGHUP => Ok(Some(Event::Signal(Signal::Hangup))),
                // The raw reader gets no resize event, so read the new size here.
                SIGWINCH => match ratatui::crossterm::terminal::size() {
                    Ok((columns, rows)) => Ok(Some(Event::Resize { columns, rows })),
                    Err(_) => Ok(None),
                },
                _ => continue,
            };
            if sender.send(message).is_err() {
                break;
            }
        }
    });

    Ok((
        Events(receiver),
        other,
        InputControl {
            wake_write,
            state,
            ignore_sigint,
        },
    ))
}

fn read_stdin_loop(
    wake_read: OwnedFd,
    mut decoder: Decoder,
    sender: Sender<Message>,
    state: Arc<(Mutex<ReaderState>, Condvar)>,
) {
    let stdin = rustix::stdio::stdin();
    let mut buf = [0u8; 512];
    let mut decoded = Vec::new();
    let mut wake_buf = [0u8; 64];

    loop {
        if !wait_if_paused(&state) {
            break;
        }
        let now = Instant::now();
        let timeout = decoder.timeout(now).map(duration_to_timespec);
        let mut fds = [
            PollFd::new(&stdin, PollFlags::IN),
            PollFd::new(&wake_read, PollFlags::IN),
        ];
        match poll(&mut fds, timeout.as_ref()) {
            Ok(0) => {
                decoder.flush_timeout(Instant::now(), &mut decoded);
                if !send_decoded(&mut decoded, &sender) {
                    break;
                }
            }
            Ok(_) => {
                if fds[1].revents().contains(PollFlags::IN) {
                    let _ = rustix::io::read(&wake_read, &mut wake_buf);
                    if !wait_if_paused(&state) {
                        break;
                    }
                    continue;
                }
                let revents = fds[0].revents();
                if revents.contains(PollFlags::IN) {
                    match rustix::io::read(stdin, &mut buf) {
                        Ok(0) => {
                            let _ = sender.send(Err(io::Error::new(
                                io::ErrorKind::UnexpectedEof,
                                "the terminal closed",
                            )));
                            break;
                        }
                        Ok(n) => {
                            decoder.push(&buf[..n], Instant::now(), &mut decoded);
                            if !send_decoded(&mut decoded, &sender) {
                                break;
                            }
                        }
                        Err(Errno::INTR) => continue,
                        Err(err) => {
                            let _ = sender.send(Err(io::Error::from(err)));
                            break;
                        }
                    }
                } else if revents.intersects(PollFlags::HUP | PollFlags::ERR | PollFlags::NVAL) {
                    let _ = sender.send(Err(io::Error::new(
                        io::ErrorKind::BrokenPipe,
                        "the terminal closed",
                    )));
                    break;
                }
            }
            Err(Errno::INTR) => continue,
            Err(err) => {
                let _ = sender.send(Err(io::Error::from(err)));
                break;
            }
        }
    }

    let (lock, cvar) = &*state;
    let mut guard = lock.lock().expect("reader state lock");
    *guard = ReaderState::Stopped;
    cvar.notify_all();
}

/// Return `false` if the reader should exit; park on the condvar while paused.
fn wait_if_paused(state: &(Mutex<ReaderState>, Condvar)) -> bool {
    let (lock, cvar) = state;
    let mut guard = lock.lock().expect("reader state lock");
    if *guard == ReaderState::PauseRequested {
        *guard = ReaderState::Paused;
        cvar.notify_all();
    }
    while *guard == ReaderState::Paused {
        guard = cvar.wait(guard).expect("reader state condvar");
    }
    *guard != ReaderState::Stopped
}

fn send_decoded(decoded: &mut Vec<Decoded>, sender: &Sender<Message>) -> bool {
    for item in decoded.drain(..) {
        let event = match item {
            Decoded::Key(key) => Event::Key(key),
            Decoded::Paste(text) => Event::Paste(text),
            Decoded::Focus(focused) => Event::Focus(focused),
            Decoded::Palette(tone) => Event::PaletteReport(tone),
            Decoded::Mouse(mouse) => Event::Mouse(mouse),
            // Late probe answers are dropped silently.
            Decoded::Probe(_) => continue,
        };
        if sender.send(Ok(Some(event))).is_err() {
            return false;
        }
    }
    true
}

fn duration_to_timespec(duration: Duration) -> Timespec {
    Timespec {
        tv_sec: i64::try_from(duration.as_secs()).unwrap_or(i64::MAX),
        tv_nsec: i64::from(duration.subsec_nanos()),
    }
}
