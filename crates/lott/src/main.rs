//! The lott binary.

use std::io::Write;
use std::process::ExitCode;

use lott::cli::{self, Action, ResolvedTarget, UnknownAgent};
use lott_core::State;
use lott_host::{Config, Environment, Host};

fn main() -> ExitCode {
    // 1. Read the command line before the configuration file and the terminal.
    let cwd = std::env::current_dir().unwrap_or_default();
    let command_line = match cli::parse(std::env::args_os().skip(1), &cwd) {
        Ok(Action::Help) => {
            let _ = write!(std::io::stdout(), "{}", cli::HELP);
            return ExitCode::SUCCESS;
        }
        Ok(Action::Version) => {
            let _ = writeln!(
                std::io::stdout(),
                "{}",
                cli::version_line(env!("CARGO_PKG_VERSION"))
            );
            return ExitCode::SUCCESS;
        }
        Ok(Action::Run(command_line)) => command_line,
        Err(error) => {
            let _ = writeln!(std::io::stderr(), "{error}");
            return ExitCode::from(error.status());
        }
    };

    // 2. Read the configuration file before the terminal check and the agent.
    let loaded = match Config::load(
        command_line.config.as_deref(),
        command_line.overrides(),
        &Environment::from_process(),
    ) {
        Ok(loaded) => loaded,
        Err(error) => {
            let _ = writeln!(std::io::stderr(), "lott: {error}");
            return ExitCode::from(error.status());
        }
    };

    // 3. Check the terminal before looking up an agent name or taking the terminal.
    if let Err(error) = lott_tui::require_terminal() {
        let _ = writeln!(std::io::stderr(), "lott: {error}");
        return ExitCode::FAILURE;
    }

    // 4. Find the agent of a name before taking the terminal.
    let settings = loaded.config.settings();
    let command = match command_line.resolve_target(settings.default_agent.as_deref()) {
        ResolvedTarget::Program(command) => command,
        ResolvedTarget::Agent(name) => {
            if !settings.agents.contains_key(&name) && !settings.registry.enabled {
                let unknown = UnknownAgent::new(name, settings.agents.keys().cloned(), false);
                let _ = writeln!(std::io::stderr(), "{unknown}");
                return ExitCode::from(unknown.status());
            }
            // Named agents and the registry are owned by `agent-catalog` (tasks 7.1 and 7.2).
            let _ = writeln!(
                std::io::stderr(),
                "lott: named agents are not implemented yet; use -- <program>"
            );
            return ExitCode::from(cli::UNKNOWN_AGENT_STATUS);
        }
        ResolvedTarget::Picker => {
            // The agent picker is owned by `agent-catalog` (task 7.1).
            let _ = writeln!(
                std::io::stderr(),
                "lott: the agent picker is not implemented yet; use -- <program>"
            );
            return ExitCode::from(cli::UNKNOWN_AGENT_STATUS);
        }
    };

    // 5. Take the terminal and run the UI.
    let mut state = State::new(loaded.config.settings().clone(), loaded.notes);
    let host = Host::new(&Environment::from_process());
    state.load_history(host.read_history());
    match lott_tui::run(state, &lott_acp::Acp, command, &host) {
        Ok(exit) => ExitCode::from(exit.status()),
        Err(error) => {
            // `eprintln!` panics when standard error is gone.
            let _ = writeln!(std::io::stderr(), "lott: {error}");
            ExitCode::FAILURE
        }
    }
}
