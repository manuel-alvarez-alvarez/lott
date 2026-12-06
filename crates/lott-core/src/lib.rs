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

pub use action::{Action, Context};
pub use agent::{
    AgentCommand, AgentEvent, AgentFailure, AgentLink, AgentPort, Connection, FailureKind,
    ProcessEnd, USAGE, safe_text,
};
pub use key::{InvalidKeyName, Key, KeyCode, Modifiers};
pub use keymap::{Dispatch, Keymap};
use model::Sessions;
pub use settings::{Note, NoteLevel, Settings};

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
}

/// The cause of the end of a run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Exit {
    /// The user pressed the quit key.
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

    /// Change the state as `event` tells.
    pub fn update(&mut self, event: Event) {
        let exit = match event {
            Event::Key(key) => match self.keymap.dispatch(Context::Composer, key) {
                // The layers of the key are the work of the app shell.
                Dispatch::Action(action) if action.id == action::CANCEL_OR_QUIT => Some(Exit::Quit),
                _ => None,
            },
            Event::Signal(signal) => Some(Exit::Signal(signal)),
            Event::Agent(AgentEvent::Session(event)) => {
                self.sessions.apply(event);
                None
            }
            Event::Agent(event) => {
                self.connection.update(event);
                None
            }
        };
        // The first cause of the end stays.
        self.exit = self.exit.or(exit);
    }

    /// The cause of the end, after an event ends the run.
    pub fn exit(&self) -> Option<Exit> {
        self.exit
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
