//! Terminal user interface layer of lott: the view and the terminal loop.
//!
//! The data flows in one direction. An event changes the [`State`], and
//! [`view`] draws the state.

mod input;
mod keys;
mod screen;
mod terminal;

use std::io;

use input::Events;
use lott_core::{AgentCommand, AgentPort, Exit, State};
use ratatui::DefaultTerminal;

pub use keys::key_of;
pub use screen::view;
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
