//! The ownership of the terminal: take it, and give it back.

use std::io::{self, IsTerminal};
use std::mem::ManuallyDrop;
use std::panic;
use std::sync::Once;

use ratatui::backend::CrosstermBackend;
use ratatui::crossterm::cursor::Show;
use ratatui::crossterm::execute;
use ratatui::crossterm::terminal::{
    EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode,
};
use ratatui::{DefaultTerminal, Terminal};

/// Check that standard input and standard output are terminals.
///
/// # Errors
///
/// Fails when standard input or standard output is not a terminal.
pub fn require_terminal() -> io::Result<()> {
    if io::stdin().is_terminal() && io::stdout().is_terminal() {
        Ok(())
    } else {
        Err(io::Error::other(
            "standard input and standard output must be a terminal",
        ))
    }
}

/// Run `body` on the alternate screen in raw mode.
///
/// The terminal is restored when `body` returns and when it panics. After a
/// panic, the error message comes after the restore.
///
/// # Errors
///
/// Fails when the terminal cannot be taken, and when `body` fails.
pub fn with_terminal<T>(body: impl FnOnce(&mut DefaultTerminal) -> io::Result<T>) -> io::Result<T> {
    restore_on_panic();
    // `restore` does all the work of the drop of a Ratatui terminal. That drop
    // also panics when the terminal is gone, so it must not run.
    let result = take().and_then(|terminal| body(&mut ManuallyDrop::new(terminal)));
    restore();
    result
}

fn take() -> io::Result<DefaultTerminal> {
    enable_raw_mode()?;
    execute!(io::stdout(), EnterAlternateScreen)?;
    Terminal::new(CrosstermBackend::new(io::stdout()))
}

/// Give the primary screen, the cursor and the earlier input mode back.
fn restore() {
    // Each step runs, also after an error. A terminal that is gone cannot be
    // restored, and the error must not hide the result of the run.
    let _ = disable_raw_mode();
    let _ = execute!(io::stdout(), LeaveAlternateScreen, Show);
}

fn restore_on_panic() {
    static HOOK: Once = Once::new();
    HOOK.call_once(|| {
        let report = panic::take_hook();
        panic::set_hook(Box::new(move |info| {
            restore();
            report(info);
        }));
    });
}
