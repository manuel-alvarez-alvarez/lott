//! The screen reader mode: the second front end of `lott` (decision D21).
//!
//! It reads the same state as the full screen UI and runs the same actions.
//! It writes on the primary screen, whole lines in order. It writes no
//! escape sequence other than bracketed paste, and none with `TERM=dumb`.
//!
//! The data flows in one direction, as in the full screen UI: an event
//! changes the state, then the printer reads the state and gives new lines.

mod line;
mod printer;

use std::io;

use lott_core::reader::ReaderRequest;
use lott_core::settings::NotifyMethod;
use lott_core::{AgentCommand, AgentPort, Event, Exit, Key, KeyCode, State};
use signal_hook::iterator::Signals;

use crate::decoder::Decoder;
use crate::input::{self, Events, InputControl};
use crate::probe::ProbeResults;
use crate::{AgentConnection, Host, terminal};

use line::Writer;
pub use printer::Printer;

/// Run the screen reader mode until an event ends it.
pub(crate) fn run<'a>(
    state: &mut State,
    agent: &'a dyn AgentPort,
    command: Option<AgentCommand>,
    host: &mut dyn Host,
    signals: Signals,
    connection: &mut Option<AgentConnection<'a>>,
) -> io::Result<Exit> {
    // A dumb terminal gets no escape sequence at all.
    let paste = host.variable("TERM").as_deref() != Some("dumb");
    terminal::with_reader_terminal(paste, || {
        state.set_status_context(crate::status_context(
            state,
            &command,
            &ProbeResults::default(),
        ));
        if let Ok((columns, rows)) = ratatui::crossterm::terminal::size() {
            state.update(Event::Resize { columns, rows });
        }
        let mut front = Front {
            printer: Printer::default(),
            writer: Writer::default(),
            paste,
        };
        front.print(state, false)?;
        let (events, sender, control) = input::start(signals, Decoder::new(), Vec::new())?;
        let connection = connection.insert(AgentConnection::new(agent, command, sender));
        let result =
            drive(&mut front, state, &events, &control, host, connection).or_else(|error| {
                // A closed terminal gives an error and `SIGHUP` in any order.
                // The signal is then the cause of the end.
                state.update(events.late_signal().ok_or(error)?);
                state
                    .exit()
                    .ok_or_else(|| io::Error::other("the signal did not end the run"))
            });
        // A terminal that is gone takes no more output.
        let _ = front.writer.finish(&mut io::stdout().lock());
        result
    })
}

/// The printer and the writer of the mode.
struct Front {
    printer: Printer,
    writer: Writer,
    /// Bracketed paste is on.
    paste: bool,
}

impl Front {
    /// Write the bells and the new lines of `state`, then the input line.
    fn print(&mut self, state: &mut State, sent: bool) -> io::Result<()> {
        let mut lines = self.printer.lines(state);
        for request in state.take_reader_requests() {
            match request {
                ReaderRequest::Lines(more) => lines.extend(more),
                ReaderRequest::Full => lines.extend(self.printer.full_lines()),
                ReaderRequest::Transcript => lines.extend(self.printer.transcript_lines(state)),
                ReaderRequest::Find(text) => lines.extend(self.printer.find_lines(state, &text)),
                ReaderRequest::Diffs(diffs) => lines.extend(self.printer.diff_lines(diffs)),
            }
        }
        let notifications = state.take_terminal_notifications().len();
        let bells = if state.settings().notifications.method == NotifyMethod::Off {
            0
        } else {
            notifications
        };
        let prompt = if state.reader_form().is_some() {
            line::FORM_PROMPT
        } else if state.reader_permission().is_some() || state.reader_menu().is_some() {
            line::MENU_PROMPT
        } else {
            line::PROMPT
        };
        let draft = state.composer();
        let input = (draft.text(), draft.cursor());
        self.writer.update(
            &mut io::stdout().lock(),
            bells,
            lines,
            input,
            (sent, prompt),
        )
    }
}

/// Apply the events and print the state, until an event ends the run.
fn drive(
    front: &mut Front,
    state: &mut State,
    events: &Events,
    control: &InputControl,
    host: &mut dyn Host,
    connection: &mut AgentConnection<'_>,
) -> io::Result<Exit> {
    connection.service(state, host);
    loop {
        let mut sent = false;
        match events.next(state.deadline())? {
            // The mode has no mouse, no focus reports and nothing to draw again.
            Some(Some(Event::Mouse(_) | Event::Focus(_))) | Some(None) => {}
            Some(Some(Event::Key(key))) => {
                sent = key == Key::plain(KeyCode::Enter);
                state.update(Event::Key(key));
            }
            Some(Some(event)) => state.update(event),
            None => state.update(Event::Tick),
        }
        crate::serve_config(state, host);
        if let Some(copy) = state.take_copy() {
            let message =
                match host.copy_to_clipboard(state.settings().terminal.clipboard, &copy.text) {
                    crate::CopyOutcome::Native(program) => format!("{} ({program})", copy.label),
                    // The mode writes no OSC sequence.
                    crate::CopyOutcome::UseOsc52 => "No clipboard program found".to_owned(),
                    crate::CopyOutcome::Error(error) => error,
                };
            state.set_footer_message(message);
        }
        if let Some(request) = state.take_export_request() {
            let message = host.write_export(&request);
            state.set_footer_message(message);
        }
        if state.take_suspend() {
            front.writer.finish(&mut io::stdout().lock())?;
            terminal::suspend_reader(front.paste, || control.pause(), || control.resume())?;
        }
        if let Some(draft) = state.take_editor_request() {
            front.writer.finish(&mut io::stdout().lock())?;
            let mut released = false;
            let outcome = host.edit(
                &draft,
                &mut || {
                    released = true;
                    terminal::release(|| control.pause());
                },
                &mut || {},
            );
            if released {
                terminal::take_reader(front.paste)?;
                control.resume();
            }
            state.update(Event::Editor(outcome));
        }
        crate::serve_background(state, host, connection);
        crate::save_files(state, host);
        if let Some(exit) = state.exit() {
            front.print(state, sent)?;
            return Ok(exit);
        }
        connection.service(state, host);
        for command in state.take_commands() {
            connection.link.send(command);
        }
        if state.take_restart() {
            front.print(state, sent)?;
            connection.restart();
        }
        front.print(state, sent)?;
    }
}
