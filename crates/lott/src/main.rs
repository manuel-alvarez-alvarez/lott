//! The lott binary.

use std::io::Write;
use std::process::ExitCode;
use std::sync::Arc;

use lott::cli::{self, Action, ResolvedTarget, UnknownAgent};
use lott_core::settings::Clipboard;
use lott_core::{EditorOutcome, HistoryEntry, HostPort, Note, Settings, State, WireTap};
use lott_host::{
    Config, Environment, Host, NativeCopy, SharedLogFile, has_ssh, in_tmux, write_native_clipboard,
};
use lott_tui::CopyOutcome;

/// The host of the process: the editor and the history of `lott-host`, and
/// the configuration file and the log file that `config.reload` reloads.
struct ProcessHost {
    host: Host,
    config: Config,
    log_file: SharedLogFile,
    env: Environment,
}

impl HostPort for ProcessHost {
    fn edit(
        &self,
        content: &str,
        suspend: &mut dyn FnMut(),
        resume: &mut dyn FnMut(),
    ) -> EditorOutcome {
        self.host.edit(content, suspend, resume)
    }

    fn save_history(&self, entries: &[HistoryEntry]) {
        self.host.save_history(entries);
    }
}

impl lott_tui::Host for ProcessHost {
    fn reload_config(&mut self) -> Option<(Settings, Vec<Note>, Option<String>)> {
        let notes = self.config.reload();
        let settings = self.config.settings().clone();
        let log_fault = self.log_file.reload(settings.log.file.as_deref());
        Some((settings, notes, log_fault))
    }

    fn copy_to_clipboard(&mut self, mode: Clipboard, text: &str) -> CopyOutcome {
        match mode {
            Clipboard::Osc52 => CopyOutcome::UseOsc52,
            Clipboard::Native => match write_native_clipboard(text, &self.env) {
                NativeCopy::Copied(program) => CopyOutcome::Native(program),
                NativeCopy::NoProgram => {
                    CopyOutcome::Error("No clipboard program found".to_owned())
                }
                NativeCopy::Failed(program) => {
                    CopyOutcome::Error(format!("Could not copy: {program} failed"))
                }
            },
            Clipboard::Auto => {
                if has_ssh(&self.env) {
                    return CopyOutcome::UseOsc52;
                }
                match write_native_clipboard(text, &self.env) {
                    NativeCopy::Copied(program) => CopyOutcome::Native(program),
                    NativeCopy::NoProgram => CopyOutcome::UseOsc52,
                    NativeCopy::Failed(program) => {
                        CopyOutcome::Error(format!("Could not copy: {program} failed"))
                    }
                }
            }
        }
    }

    fn in_tmux(&self) -> bool {
        in_tmux(&self.env)
    }
}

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
    let env = Environment::from_process();
    let loaded = match Config::load(
        command_line.config.as_deref(),
        command_line.overrides(),
        &env,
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

    // 5. Open the log file before starting the agent.
    let home = env.path("HOME");
    let (log_file, log_fault) = SharedLogFile::open(
        &cwd,
        home.as_deref(),
        settings.log.file.as_deref(),
        command_line.log.is_some(),
    );
    let mut state = State::new(settings.clone(), loaded.notes);
    if let Some(fault) = log_fault {
        state.note_log_file_fault(fault);
    }
    state.set_directory(cwd);

    // 6. Take the terminal and run the UI.
    let host = Host::new(&env);
    state.load_history(host.read_history());
    let acp = lott_acp::Acp::with_tap(Arc::new(log_file.clone()) as Arc<dyn WireTap>);
    let mut process_host = ProcessHost {
        host,
        config: loaded.config,
        log_file,
        env,
    };
    match lott_tui::run(state, &acp, command, &mut process_host) {
        Ok(exit) => ExitCode::from(exit.status()),
        Err(error) => {
            // `eprintln!` panics when standard error is gone.
            let _ = writeln!(std::io::stderr(), "lott: {error}");
            ExitCode::FAILURE
        }
    }
}
