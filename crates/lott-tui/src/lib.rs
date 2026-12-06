//! Terminal user interface layer of lott: the view and the terminal loop.
//!
//! The data flows in one direction. An event changes the [`State`], and
//! [`view`] draws the state.

mod input;
mod keys;
mod layout;
mod screen;
mod terminal;

use std::io;

use input::Events;
use lott_core::{AgentCommand, AgentPort, Event, Exit, State};
use ratatui::backend::Backend;
use ratatui::{DefaultTerminal, Terminal};

pub use keys::key_of;
pub use layout::{LIVE_ROWS, LiveArea, Regions};
pub use screen::{QUIT_HINT, regions, view};
pub use terminal::{require_terminal, with_terminal};

/// Take the terminal, connect to the agent and run the user interface until
/// an event ends it. Stop the agent before the return.
///
/// # Errors
///
/// Fails when standard input or standard output is not a terminal, and when
/// the terminal gives an error.
pub fn run(mut state: State, agent: &dyn AgentPort, command: AgentCommand) -> io::Result<Exit> {
    // Without a terminal, no agent starts.
    terminal::require_terminal()?;
    // Listen for the signals before the terminal changes.
    let signals = input::signals()?;
    let mut link = None;
    let result = with_terminal(|terminal| {
        let (events, sender) = input::start(signals)?;
        // The connection does not wait for the agent.
        link = Some(agent.connect(command, input::agent_events(sender)));
        drive(terminal, &mut state, &events).or_else(|error| {
            // A closed terminal gives an error and `SIGHUP` in any order.
            // The signal is then the cause of the end.
            state.update(events.late_signal().ok_or(error)?);
            state
                .exit()
                .ok_or_else(|| io::Error::other("the signal did not end the run"))
        })
    });
    // The terminal is back. The stop of the agent can take some time.
    if let Some(link) = link {
        link.stop();
    }
    result
}

/// Draw the state and apply the events, until an event ends the run.
fn drive(terminal: &mut DefaultTerminal, state: &mut State, events: &Events) -> io::Result<Exit> {
    let size = terminal.size()?;
    state.update(Event::Resize {
        columns: size.width,
        rows: size.height,
    });
    let mut painter = Painter::default();
    loop {
        painter.draw(terminal, state)?;
        match events.next(state.deadline())? {
            Some(Some(event)) => state.update(event),
            Some(None) => {}
            None => state.update(Event::Tick),
        }
        if let Some(exit) = state.exit() {
            return Ok(exit);
        }
    }
}

/// The drawer of the screen. It draws each cell again after `app.redraw`.
#[derive(Debug, Default)]
pub struct Painter {
    redraws: u64,
}

impl Painter {
    /// Draw `state`. After a new `app.redraw`, clear the terminal first, so
    /// that the draw writes each cell.
    ///
    /// # Errors
    ///
    /// Fails when the terminal gives an error.
    pub fn draw<B: Backend>(
        &mut self,
        terminal: &mut Terminal<B>,
        state: &State,
    ) -> Result<(), B::Error> {
        if state.redraws() != self.redraws {
            self.redraws = state.redraws();
            terminal.clear()?;
        }
        terminal.draw(|frame| view(state, frame))?;
        Ok(())
    }
}
