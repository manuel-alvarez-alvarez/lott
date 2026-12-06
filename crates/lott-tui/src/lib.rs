//! Terminal user interface layer of lott: the view and the terminal loop.
//!
//! The data flows in one direction. An event changes the [`State`], and
//! [`view`] draws the state.

mod input;
mod screen;
mod terminal;

use std::io;

use input::Events;
use lott_core::{Exit, State};
use ratatui::DefaultTerminal;

pub use screen::view;
pub use terminal::with_terminal;

/// Take the terminal and run the user interface until an event ends it.
///
/// # Errors
///
/// Fails when standard input or standard output is not a terminal, and when
/// the terminal gives an error.
pub fn run(mut state: State) -> io::Result<Exit> {
    terminal::require_terminal()?;
    // Listen for the signals before the terminal changes.
    let signals = input::signals()?;
    with_terminal(|terminal| {
        let events = input::start(signals)?;
        drive(terminal, &mut state, &events).or_else(|error| {
            // A closed terminal gives an error and `SIGHUP` in any order.
            // The signal is then the cause of the end.
            state.update(events.late_signal().ok_or(error)?);
            state
                .exit()
                .ok_or_else(|| io::Error::other("the signal did not end the run"))
        })
    })
}

/// Draw the state and apply the events, until an event ends the run.
fn drive(terminal: &mut DefaultTerminal, state: &mut State, events: &Events) -> io::Result<Exit> {
    loop {
        terminal.draw(|frame| view(state, frame))?;
        // A new size gives no event for the state. The next draw uses it.
        if let Some(event) = events.next()? {
            state.update(event);
        }
        if let Some(exit) = state.exit() {
            return Ok(exit);
        }
    }
}
