//! The sources of events: the keys of the terminal and the signals.
//!
//! Each source has its own thread. A closed terminal can block the reader of
//! the keys, and the signal `SIGHUP` must still arrive.

use std::io;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread;
use std::time::{Duration, Instant};

use lott_core::{AgentEvent, Event, Signal};
use ratatui::crossterm::event;
use signal_hook::consts::{SIGHUP, SIGINT, SIGTERM};
use signal_hook::iterator::Signals;

use crate::keys::key_of;

/// `None` tells that only the terminal changed, such as its size.
pub(crate) type Message = io::Result<Option<Event>>;

pub(crate) struct Events(Receiver<Message>);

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
        let stopped = || io::Error::other("the event sources stopped");
        let Some(deadline) = deadline else {
            return self.0.recv().map_err(|_| stopped())?.map(Some);
        };
        let left = deadline.saturating_duration_since(Instant::now());
        match self.0.recv_timeout(left) {
            Ok(message) => message.map(Some),
            Err(RecvTimeoutError::Timeout) => Ok(None),
            Err(RecvTimeoutError::Disconnected) => Err(stopped()),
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

/// Catch the signals that end a run. From here on they do not kill the process.
pub(crate) fn signals() -> io::Result<Signals> {
    Signals::new([SIGINT, SIGTERM, SIGHUP])
}

/// Start the sources. The terminal must be in raw mode.
///
/// The sender gives the loop the messages of one more source.
pub(crate) fn start(mut signals: Signals) -> io::Result<(Events, Sender<Message>)> {
    // The first poll makes Crossterm listen for a new size. Do it before the
    // first draw, so that no change of the size is lost.
    event::poll(Duration::ZERO)?;
    let (sender, receiver) = mpsc::channel();
    let other = sender.clone();
    let keys: Sender<Message> = sender.clone();
    thread::spawn(move || {
        loop {
            let message = event::read().map(|input| match input {
                event::Event::Key(key) if key.is_press() => key_of(key).map(Event::Key),
                event::Event::Paste(text) => Some(Event::Paste(text)),
                event::Event::Resize(columns, rows) => Some(Event::Resize { columns, rows }),
                _ => None,
            });
            let failed = message.is_err();
            if keys.send(message).is_err() || failed {
                break;
            }
        }
    });
    thread::spawn(move || {
        for number in signals.forever() {
            let signal = match number {
                SIGINT => Signal::Interrupt,
                SIGTERM => Signal::Terminate,
                _ => Signal::Hangup,
            };
            if sender.send(Ok(Some(Event::Signal(signal)))).is_err() {
                break;
            }
        }
    });
    Ok((Events(receiver), other))
}
