//! The lott binary.

use std::io::Write;
use std::path::Path;
use std::process::ExitCode;
use std::sync::Arc;
use std::thread;

use lott::cli::{self, Action, ResolvedTarget, UnknownAgent};
use lott_core::catalog::{SelectedAgent, named_agent_command};
use lott_core::safe_text;
use lott_core::settings::{Clipboard, Embed};
use lott_core::{
    CatalogPort, ClipboardImageOutcome, EditorOutcome, Event, ExportRequest, HistoryEntry,
    HostPort, IndexEvent, IndexRequest, MentionResolution, MentionTarget, Note, PastedPathOutcome,
    RegistryStatus, SessionEntry, Settings, ShellEvent, StartSession, State, StatusContext,
    WireTap,
};
use lott_host::{
    Catalog, Config, Environment, Host, NativeCopy, SharedLogFile, ShellRunner, build_file_index,
    has_ssh, in_tmux, inspect_pasted_path, program_identity, read_clipboard_image,
    read_directory_at_limit, resolve_mention_target, write_native_clipboard,
};
use lott_tui::CopyOutcome;

/// The host of the process: the editor and the history of `lott-host`, and
/// the configuration file and the log file that `config.reload` reloads.
struct ProcessHost {
    host: Host,
    config: Config,
    log_file: SharedLogFile,
    env: Environment,
    catalog: Option<Arc<Catalog>>,
    shell: ShellRunner,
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

    fn save_session_index(&self, entries: &[SessionEntry]) {
        self.host.save_session_index(entries);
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

    fn term_program(&self) -> Option<String> {
        self.env
            .get("TERM_PROGRAM")
            .map(|value| value.to_string_lossy().into_owned())
    }

    fn variable(&self, name: &str) -> Option<String> {
        self.env
            .get(name)
            .map(|value| value.to_string_lossy().into_owned())
    }

    fn utc_offset(&self) -> i32 {
        lott_host::local_utc_offset()
    }

    fn theme_files(&self) -> Vec<lott_core::theme::ThemeFile> {
        self.config
            .file()
            .and_then(|file| file.path.parent())
            .map(lott_host::read_theme_files)
            .unwrap_or_default()
    }

    fn start_shell(
        &self,
        id: u64,
        command: &str,
        directory: &Path,
        emit: Box<dyn Fn(ShellEvent) + Send + Sync>,
    ) {
        self.shell.start(id, command, directory, emit);
    }

    fn open_url(&self, url: &str, emit: Box<dyn FnOnce(lott_core::OpenOutcome) + Send>) {
        let env = self.env.clone();
        let url = url.to_owned();
        thread::spawn(move || emit(lott_host::open_url(&env, &url)));
    }

    fn open_media(
        &self,
        data: std::sync::Arc<[u8]>,
        extension: &str,
        emit: Box<dyn FnOnce(lott_core::OpenOutcome) + Send>,
    ) {
        let env = self.env.clone();
        let extension = extension.to_owned();
        thread::spawn(move || emit(lott_host::open_media(&env, &data, &extension)));
    }

    fn interrupt_shell(&self, id: u64) {
        self.shell.interrupt(id);
    }

    fn kill_shell(&self, id: u64) {
        self.shell.kill(id);
    }

    fn kill_shells(&self) {
        self.shell.kill_all();
    }

    fn write_export(&self, request: &ExportRequest) -> String {
        lott_host::write_export(request)
    }

    fn request_index(&self, request: IndexRequest, emit: Box<dyn Fn(IndexEvent) + Send>) {
        let env = self.env.clone();
        thread::spawn(move || match request {
            IndexRequest::Build {
                generation,
                run_dir,
                additional_dirs,
            } => {
                let built = build_file_index(&run_dir, &additional_dirs, &env, |entries| {
                    emit(IndexEvent::Batch {
                        generation,
                        entries,
                    });
                });
                emit(IndexEvent::Finished {
                    generation,
                    entries: built.entries,
                    at_limit: built.at_limit,
                });
            }
            IndexRequest::ReadDir {
                generation,
                run_dir,
                additional_dirs,
                dir_prefix,
            } => {
                let entries =
                    read_directory_at_limit(&run_dir, &additional_dirs, &dir_prefix, &env);
                emit(IndexEvent::DirEntries {
                    generation,
                    dir_prefix,
                    entries,
                });
            }
        });
    }

    fn read_clipboard_image(&self, emit: Box<dyn FnOnce(ClipboardImageOutcome) + Send>) {
        let env = self.env.clone();
        thread::spawn(move || {
            let outcome = read_clipboard_image(&env);
            emit(outcome);
        });
    }

    fn inspect_pasted_path(
        &self,
        raw: &str,
        path: &Path,
        max_image_bytes: u64,
    ) -> PastedPathOutcome {
        inspect_pasted_path(raw, path, max_image_bytes)
    }

    fn resolve_mention(
        &self,
        target: &MentionTarget,
        embed: Embed,
        embed_max_bytes: u64,
        can_embed: bool,
    ) -> MentionResolution {
        resolve_mention_target(target, embed, embed_max_bytes, can_embed)
    }

    fn catalog(&self) -> Option<Arc<dyn CatalogPort>> {
        let catalog: Arc<dyn CatalogPort> = self.catalog.clone()?;
        Some(catalog)
    }
}

/// The agent part of the command line of the run, for the resume hint.
fn agent_words(target: &cli::Target, default_agent: Option<&str>) -> Vec<String> {
    match target {
        cli::Target::Program(command) => {
            let mut words = vec![
                "--".to_owned(),
                command.program.to_string_lossy().into_owned(),
            ];
            words.extend(
                command
                    .args
                    .iter()
                    .map(|a| a.to_string_lossy().into_owned()),
            );
            words
        }
        cli::Target::Agent(name) => vec![name.clone()],
        cli::Target::Default => default_agent.map(str::to_owned).into_iter().collect(),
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
    // A terminal with no screen control shows only the screen reader mode.
    let term = env.get("TERM").unwrap_or_default();
    if !loaded.config.settings().ui.screen_reader && (term.is_empty() || term == "dumb") {
        let _ = writeln!(
            std::io::stderr(),
            "This terminal cannot show lott. Use --screen-reader."
        );
        return ExitCode::FAILURE;
    }

    // 4. Find the agent of a name before taking the terminal.
    let settings = loaded.config.settings();
    let catalog = Catalog::new(&env).map(Arc::new);
    let mut registry_start: Option<(lott_core::IndexLoad, String)> = None;
    let (command, selected_agent) =
        match command_line.resolve_target(settings.default_agent.as_deref()) {
            ResolvedTarget::Program(mut command) => {
                command.protocol = settings.protocol;
                let identity = program_identity(&command, &cwd, &env);
                (Some(command), Some(SelectedAgent::Program { identity }))
            }
            ResolvedTarget::Agent(name) => {
                if let Some(command) = settings
                    .agents
                    .get(&name)
                    .and_then(|agent| named_agent_command(agent, settings.protocol))
                {
                    (Some(command), Some(SelectedAgent::Named { name }))
                } else {
                    // The name is not a configured agent: ask the registry.
                    let mut unreachable = false;
                    if settings.registry.enabled
                        && let Some(catalog) = &catalog
                    {
                        let load = catalog.load_index_blocking(&settings.registry);
                        unreachable = load.status == RegistryStatus::Unreachable;
                        let entry = load.entries.iter().find(|e| e.id == name).cloned();
                        if let Some(entry) = entry {
                            if let Some(reason) = &entry.quarantine {
                                let _ = writeln!(
                                    std::io::stderr(),
                                    "lott: agent {} is quarantined: {}",
                                    entry.id,
                                    safe_text(reason)
                                );
                                return ExitCode::from(2);
                            }
                            registry_start = Some((load, name.clone()));
                        } else {
                            registry_start = None;
                        }
                    }
                    if registry_start.is_none() {
                        // A table with only providers is not a configured agent.
                        let configured = settings
                            .agents
                            .iter()
                            .filter(|(_, agent)| {
                                agent.command.as_deref().is_some_and(|c| !c.is_empty())
                            })
                            .map(|(name, _)| name.clone());
                        let unknown = UnknownAgent::new(name, configured, unreachable);
                        let _ = writeln!(std::io::stderr(), "{unknown}");
                        return ExitCode::from(unknown.status());
                    }
                    (None, None)
                }
            }
            ResolvedTarget::Picker => (None, None),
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
    state.set_additional_directories(command_line.add_dirs.clone());
    state.set_home(home);
    state.set_start_session(
        match &command_line.session {
            cli::SessionStart::New => StartSession::New,
            cli::SessionStart::Continue => StartSession::Continue,
            cli::SessionStart::Resume(id) => StartSession::Resume(id.clone()),
        },
        command_line.prompt.clone(),
    );
    state.set_agent_words(agent_words(
        &command_line.target,
        settings.default_agent.as_deref(),
    ));
    if let Some(cmd) = &command {
        state.set_agent_command(cmd.clone());
    }
    if let Some(catalog) = &catalog {
        state.load_consents(catalog.read_consents());
    }
    match (selected_agent, registry_start) {
        (Some(selected), _) => state.set_selected_agent(selected),
        (None, Some((load, id))) => {
            state.update(Event::RegistryIndex(load));
            state.start_named_registry_agent(&id, std::time::Instant::now());
        }
        (None, None) => state.open_agent_picker(),
    }
    state.set_status_context(StatusContext {
        config: loaded
            .config
            .file()
            .map(|file| (file.path.clone(), file.path.exists())),
        ..StatusContext::default()
    });

    // 6. Take the terminal and run the UI.
    let host = Host::new(&env);
    state.load_history(host.read_history());
    state.load_session_index(host.read_session_index());
    let acp = lott_acp::Acp::with_tap(Arc::new(log_file.clone()) as Arc<dyn WireTap>);
    let mut process_host = ProcessHost {
        host,
        config: loaded.config,
        log_file,
        shell: ShellRunner::new(&env),
        env,
        catalog,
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
