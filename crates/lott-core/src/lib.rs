//! Core layer of lott. It depends on no other workspace crate.
//!
//! It holds the state of the user interface, the events that change it and
//! the port to an agent.

pub mod action;
mod agent;
mod key;
mod keymap;
pub mod model;
pub mod safety;
pub mod settings;
pub mod shell;

pub use action::{Action, Context};
pub use agent::{
    AgentCommand, AgentEvent, AgentFailure, AgentLink, AgentPort, Connection, FailureKind,
    ProcessEnd, safe_text,
};
pub use key::{InvalidKeyName, Key, KeyCode, Modifiers};
pub use keymap::{Dispatch, Keymap};
use model::{Activity, Session, Sessions};
pub use settings::{Note, NoteLevel, Settings};
use shell::{Dialog, Focus, Overlay, SECOND_CTRL_C, Views};
use std::time::Instant;

/// A signal that asks `lott` to end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Signal {
    Interrupt,
    Terminate,
    Hangup,
}

impl Signal {
    /// The number of the signal. It is the same on Linux and macOS.
    pub fn number(self) -> u8 {
        match self {
            Signal::Hangup => 1,
            Signal::Interrupt => 2,
            Signal::Terminate => 15,
        }
    }
}

/// An input that can change the state.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Key(Key),
    Signal(Signal),
    Agent(AgentEvent),
    /// The user runs an action without a key: from the palette or a slash
    /// command.
    Run(&'static Action),
    /// Time passed. A timed part of the state can end.
    Tick,
}

/// The cause of the end of a run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Exit {
    /// The user quit `lott`.
    Quit,
    Signal(Signal),
}

impl Exit {
    /// The exit status of the process.
    pub fn status(self) -> u8 {
        match self {
            Exit::Quit => 0,
            Exit::Signal(signal) => 128 + signal.number(),
        }
    }
}

/// The state of the user interface. Only an event changes it.
#[derive(Debug, Default)]
pub struct State {
    exit: Option<Exit>,
    connection: Connection,
    sessions: Sessions,
    settings: Settings,
    notes: Vec<Note>,
    keymap: Keymap,
    views: Views,
    /// The draft of the composer.
    draft: String,
    /// The time of the step `Ctrl+C again to quit` of the cancel table.
    quit_armed: Option<Instant>,
    /// The count of the requests to draw each cell again.
    redraws: u64,
}

impl State {
    /// The state at the start, with the settings in effect and the notes of
    /// the configuration.
    pub fn new(settings: Settings, notes: Vec<Note>) -> Self {
        // A key of the configuration file can hold a control character.
        let (keymap, key_notes) = Keymap::new(&settings.keys);
        let notes = notes
            .into_iter()
            .chain(key_notes)
            .map(|note| Note {
                text: safe_text(&note.text),
                ..note
            })
            .collect();
        State {
            settings,
            notes,
            keymap,
            ..State::default()
        }
    }

    /// Change the state as `event` tells, at the time of now.
    pub fn update(&mut self, event: Event) {
        self.update_at(event, Instant::now());
    }

    /// Change the state as `event` tells, at the time `now`.
    pub fn update_at(&mut self, event: Event, now: Instant) {
        match event {
            Event::Key(key) => match self.keymap.dispatch(self.focus().context(), key) {
                Dispatch::Action(action) => self.run(action, now),
                Dispatch::Text(text) => {
                    self.quit_armed = None;
                    if self.focus() == Focus::Composer {
                        self.draft.push(text);
                    }
                }
                Dispatch::Unbound => {}
            },
            Event::Run(action) => self.run(action, now),
            Event::Tick => {
                if self.deadline().is_some_and(|deadline| now >= deadline) {
                    self.quit_armed = None;
                }
            }
            Event::Signal(signal) => self.end(Exit::Signal(signal)),
            Event::Agent(AgentEvent::Session(event)) => self.sessions.apply(event),
            Event::Agent(event) => self.connection.update(event),
        }
    }

    /// Run the action. An action that a later task implements does nothing.
    fn run(&mut self, action: &'static Action, now: Instant) {
        let armed = self.quit_armed.take();
        match action.id {
            action::CANCEL_OR_QUIT => self.cancel_or_quit(armed, now),
            action::QUIT => self.quit(),
            action::REDRAW => {
                // A redraw is not a step of the cancel table.
                self.quit_armed = armed;
                self.redraws += 1;
            }
            "session.list" => self.views.open_overlay(Overlay::SessionList),
            "transcript.view" => self.views.open_overlay(Overlay::TranscriptViewer),
            "confirm.yes" if matches!(self.focus(), Focus::Dialog(Dialog::Quit { .. })) => {
                self.end(Exit::Quit);
            }
            "confirm.no" if matches!(self.focus(), Focus::Dialog(_)) => {
                self.views.close_focus();
            }
            _ => {}
        }
    }

    /// Do the first step of the cancel table that applies.
    ///
    /// The rows of the `!` command, the shell mode and the turn come with
    /// the tasks of `shell-commands` and `prompt-turn`.
    fn cancel_or_quit(&mut self, armed: Option<Instant>, now: Instant) {
        if armed.is_some_and(|armed| now.saturating_duration_since(armed) < SECOND_CTRL_C) {
            self.quit();
            return;
        }
        if self.views.close_focus() {
            return;
        }
        if self.draft.is_empty() {
            self.quit_armed = Some(now);
        } else {
            self.draft.clear();
        }
    }

    /// Quit, or ask first when a live session still works.
    fn quit(&mut self) {
        let working = self.sessions.live().filter(|s| works(s)).count();
        if working == 0 {
            self.end(Exit::Quit);
        } else {
            // The overlay closes, so that the confirmation has the focus.
            self.views.close_overlay();
            self.views.open_dialog(Dialog::Quit { working });
        }
    }

    fn end(&mut self, exit: Exit) {
        // The first cause of the end stays.
        self.exit = self.exit.or(Some(exit));
    }

    /// The cause of the end, after an event ends the run.
    pub fn exit(&self) -> Option<Exit> {
        self.exit
    }

    /// The time at which a timed part of the state ends. The loop sends
    /// [`Event::Tick`] at that time.
    pub fn deadline(&self) -> Option<Instant> {
        self.quit_armed.map(|armed| armed + SECOND_CTRL_C)
    }

    /// Whether the footer shows `Ctrl+C again to quit`.
    pub fn quit_hint(&self) -> bool {
        self.quit_armed.is_some()
    }

    /// The count of the requests to draw each cell of the screen again.
    pub fn redraws(&self) -> u64 {
        self.redraws
    }

    /// The overlay and the dialogs.
    pub fn views(&self) -> &Views {
        &self.views
    }

    /// The view that has the focus.
    pub fn focus(&self) -> Focus {
        self.views.focus()
    }

    /// The draft of the composer.
    pub fn draft(&self) -> &str {
        &self.draft
    }

    /// The session that the main screen shows: the first live session.
    pub fn visible(&self) -> Option<&Session> {
        self.sessions.live().next()
    }

    /// The state of the connection to the agent.
    pub fn connection(&self) -> &Connection {
        &self.connection
    }

    /// The sessions of the run.
    pub fn sessions(&self) -> &Sessions {
        &self.sessions
    }

    /// The settings in effect.
    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    /// The key map in effect.
    pub fn keymap(&self) -> &Keymap {
        &self.keymap
    }

    /// The notes that `lott` wrote, the oldest first.
    pub fn notes(&self) -> &[Note] {
        &self.notes
    }
}

/// Whether a live session still works: it is not idle, or it has a queued
/// prompt.
fn works(session: &Session) -> bool {
    session.activity() != Activity::Idle || !session.queue.is_empty()
}
