//! What `lott` tells the terminal about its state: the title, the progress,
//! the program status and the notifications.

use std::io::{self, Write};
use std::time::{Duration, Instant};

use lott_core::State;
use lott_core::settings::NotifyMethod;
use lott_core::terminal_signals::ProgramState;

use crate::probe::ProbeResults;
use crate::terminal;

/// The time between two progress reports. iTerm2 hides the bar after 15
/// seconds without a report.
pub(crate) const PROGRESS_REPEAT: Duration = Duration::from_secs(10);

/// The notification form that the variable `TERM_PROGRAM` selects.
fn automatic_method(term_program: Option<&str>) -> NotifyMethod {
    match term_program {
        Some("iTerm.app" | "ghostty") => NotifyMethod::Osc9,
        Some("WezTerm") => NotifyMethod::Osc777,
        _ => NotifyMethod::Bell,
    }
}

/// The writer of the terminal state. It remembers what the terminal has.
#[derive(Debug)]
pub(crate) struct Announcer {
    tmux: bool,
    term_program: Option<String>,
    program_status: bool,
    title: Option<String>,
    progress_next: Option<Instant>,
    status: Option<ProgramState>,
}

impl Announcer {
    pub(crate) fn new(probes: &ProbeResults, tmux: bool, term_program: Option<String>) -> Self {
        terminal::set_tmux(tmux);
        Announcer {
            tmux,
            term_program,
            program_status: probes.program_status,
            title: None,
            progress_next: None,
            status: None,
        }
    }

    /// Forget what the terminal has, after the terminal was given back and
    /// taken again. The next [`Announcer::sync`] writes it all again.
    pub(crate) fn forget(&mut self) {
        self.title = None;
        self.progress_next = None;
        self.status = None;
    }

    /// The time of the next progress report, while a session runs.
    pub(crate) fn deadline(&self) -> Option<Instant> {
        self.progress_next
    }

    /// Write what changed since the last call, and send the notifications.
    pub(crate) fn sync(&mut self, state: &mut State, now: Instant) -> io::Result<()> {
        let settings = state.settings().clone();
        let mut out = io::stdout().lock();
        let mut written = false;
        if settings.terminal.title {
            let title = state.terminal_title();
            if self.title.as_deref() != Some(&title) {
                if self.title.is_none() {
                    terminal::save_title(&mut out)?;
                }
                // The title sequence is never wrapped for tmux.
                terminal::write_osc(&mut out, &format!("2;{title}"), false)?;
                self.title = Some(title);
                written = true;
            }
        }
        if settings.terminal.progress {
            let running = state.any_running();
            if running && self.progress_next.is_none_or(|next| now >= next) {
                terminal::write_osc(&mut out, "9;4;3", self.tmux)?;
                terminal::note_progress(true);
                self.progress_next = Some(now + PROGRESS_REPEAT);
                written = true;
            } else if !running && self.progress_next.take().is_some() {
                terminal::write_osc(&mut out, "9;4;0", self.tmux)?;
                terminal::note_progress(false);
                written = true;
            }
        }
        if settings.terminal.program_status && self.program_status {
            let program = state.program_state();
            if self.status != Some(program) {
                let body = format!("7501;{}:app=lott", program.pairs());
                terminal::write_osc(&mut out, &body, self.tmux)?;
                terminal::note_program_status(true);
                self.status = Some(program);
                written = true;
            }
        }
        let method = match settings.notifications.method {
            NotifyMethod::Auto => automatic_method(self.term_program.as_deref()),
            method => method,
        };
        for message in state.take_terminal_notifications() {
            match method {
                NotifyMethod::Osc9 => {
                    terminal::write_osc(&mut out, &format!("9;{message}"), self.tmux)?
                }
                NotifyMethod::Osc777 => {
                    terminal::write_osc(&mut out, &format!("777;notify;lott;{message}"), self.tmux)?
                }
                NotifyMethod::Bell => out.write_all(b"\x07")?,
                NotifyMethod::Off | NotifyMethod::Auto => continue,
            }
            written = true;
        }
        if written {
            out.flush()?;
        }
        Ok(())
    }
}
