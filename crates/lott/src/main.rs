//! The lott binary.

use std::io::Write;
use std::process::ExitCode;

use lott_core::State;

fn main() -> ExitCode {
    match lott_tui::run(State::default()) {
        Ok(exit) => ExitCode::from(exit.status()),
        Err(error) => {
            // `eprintln!` panics when standard error is gone.
            let _ = writeln!(std::io::stderr(), "lott: {error}");
            ExitCode::FAILURE
        }
    }
}
