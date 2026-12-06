//! The lott binary.

use std::io::Write;
use std::process::ExitCode;

use lott_core::settings::Overrides;
use lott_core::{AgentCommand, State, USAGE};
use lott_host::{Config, Environment};

fn main() -> ExitCode {
    // Check the command line before the configuration file and the terminal.
    let Some(command) = AgentCommand::from_args(std::env::args_os().skip(1)) else {
        let _ = writeln!(std::io::stderr(), "{USAGE}");
        return ExitCode::from(2);
    };
    // A fault of the file stops `lott` before the terminal and the agent.
    let loaded = match Config::load(None, Overrides::default(), &Environment::from_process()) {
        Ok(loaded) => loaded,
        Err(error) => {
            let _ = writeln!(std::io::stderr(), "lott: {error}");
            return ExitCode::from(error.status());
        }
    };
    let state = State::new(loaded.config.settings().clone(), loaded.notes);
    match lott_tui::run(state, &lott_acp::Acp, command) {
        Ok(exit) => ExitCode::from(exit.status()),
        Err(error) => {
            // `eprintln!` panics when standard error is gone.
            let _ = writeln!(std::io::stderr(), "lott: {error}");
            ExitCode::FAILURE
        }
    }
}
