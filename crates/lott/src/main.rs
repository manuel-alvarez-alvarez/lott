//! The lott binary.

use std::io::Write;
use std::process::ExitCode;

use lott_core::{AgentCommand, State, USAGE};

fn main() -> ExitCode {
    // Check the command line before the terminal.
    let Some(command) = AgentCommand::from_args(std::env::args_os().skip(1)) else {
        let _ = writeln!(std::io::stderr(), "{USAGE}");
        return ExitCode::from(2);
    };
    match lott_tui::run(State::default(), &lott_acp::Acp, command) {
        Ok(exit) => ExitCode::from(exit.status()),
        Err(error) => {
            // `eprintln!` panics when standard error is gone.
            let _ = writeln!(std::io::stderr(), "lott: {error}");
            ExitCode::FAILURE
        }
    }
}
