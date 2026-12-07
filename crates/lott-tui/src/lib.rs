//! Terminal user interface layer of lott: the view and the terminal loop.
//!
//! The data flows in one direction. An event changes the [`State`], and
//! [`view`] draws the state.

mod decoder;
mod footer;
mod input;
mod keys;
mod layout;
mod probe;
mod screen;
mod terminal;
mod transcript;

use std::io;
use std::path::Path;
use std::sync::Arc;
use std::sync::mpsc::Sender;

use input::{Events, InputControl};
use lott_core::settings::{Clipboard, Embed};
use lott_core::{
    AgentCommand, AgentLink, AgentPort, CatalogPort, ClipboardImageOutcome, Event, Exit, HostPort,
    IndexEvent, IndexRequest, InstallHandle, MentionResolution, MentionTarget, ModelCommand, Note,
    PastedPathOutcome, ResolvedPrompt, Settings, ShellEvent, ShellRequest, State,
};
use lott_core::{EditorOutcome, StatusContext};
use ratatui::backend::{Backend, ClearType};
use ratatui::{DefaultTerminal, Terminal};

pub use decoder::{Decoded, Decoder, ESC_TIMEOUT};
pub use keys::key_of;
pub use layout::{LIVE_ROWS, LiveArea, Regions};
pub use probe::{PROBE_TIMEOUT, ProbeAnswer, ProbeResults, Rgb, write_probe_queries};
pub use screen::{QUIT_HINT, regions, view, view_at, view_at_time};
pub use terminal::{CursorShaper, enable_modes, require_terminal, with_terminal};

/// Result of a host clipboard write attempt.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CopyOutcome {
    /// Text was written to the named native clipboard program.
    Native(&'static str),
    /// Use the terminal OSC 52 clipboard sequence.
    UseOsc52,
    /// Clipboard write failed; show this footer message instead of `Copied ...`.
    Error(String),
}

/// The host work of the terminal loop: the external editor and the history
/// file of [`HostPort`], and the reload of the configuration file.
pub trait Host: HostPort {
    /// Reload the configuration file and update the host resources, such as
    /// the log file. Return `None` when the host cannot reload.
    fn reload_config(&mut self) -> Option<(Settings, Vec<Note>, Option<String>)> {
        None
    }

    /// Write `text` to the clipboard according to `mode`, or ask the terminal loop to emit OSC 52.
    fn copy_to_clipboard(&mut self, _mode: Clipboard, _text: &str) -> CopyOutcome {
        CopyOutcome::UseOsc52
    }

    /// The port to the registry, when the host has one.
    fn catalog(&self) -> Option<Arc<dyn CatalogPort>> {
        None
    }

    /// Whether `lott` is running inside tmux (for OSC 52 passthrough).
    fn in_tmux(&self) -> bool {
        false
    }

    /// Start a background file index build or single-directory read, sending
    /// events through `emit`.
    fn request_index(&self, _request: IndexRequest, _emit: Box<dyn Fn(IndexEvent) + Send>) {}

    /// Read an image from the system clipboard within 2 seconds, delivering
    /// the outcome through `emit`.
    fn read_clipboard_image(&self, emit: Box<dyn FnOnce(ClipboardImageOutcome) + Send>) {
        emit(ClipboardImageOutcome::NoImage);
    }

    /// Inspect a cleaned bracketed paste path on disk.
    fn inspect_pasted_path(
        &self,
        raw: &str,
        _path: &Path,
        _max_image_bytes: u64,
    ) -> PastedPathOutcome {
        PastedPathOutcome::NotFound {
            raw: raw.to_owned(),
        }
    }

    /// Start the `!` command `id` in `directory`, as `<shell> -c <command>`.
    /// Report its output and its end through `emit`. The default host has no
    /// shell, so the command does not start.
    fn start_shell(
        &self,
        id: u64,
        _command: &str,
        _directory: &Path,
        emit: Box<dyn Fn(ShellEvent) + Send + Sync>,
    ) {
        emit(ShellEvent::NotStarted {
            id,
            error: "No shell".to_owned(),
        });
    }

    /// Send `SIGINT` to the process group of the command `id`.
    fn interrupt_shell(&self, _id: u64) {}

    /// Send `SIGKILL` to the process group of the command `id`.
    fn kill_shell(&self, _id: u64) {}

    /// Send `SIGKILL` to the process group of each command that runs.
    fn kill_shells(&self) {}

    /// Resolve one mention chip on disk at submit time.
    fn resolve_mention(
        &self,
        _target: &MentionTarget,
        _embed: Embed,
        _embed_max_bytes: u64,
        _can_embed: bool,
    ) -> MentionResolution {
        MentionResolution::NotFound
    }
}

/// Take the terminal, probe its features, connect to the agent and run the
/// user interface until an event ends it. Stop the agent before the return.
///
/// # Errors
///
/// Fails when standard input or standard output is not a terminal, and when
/// the terminal gives an error.
pub fn run(
    mut state: State,
    agent: &dyn AgentPort,
    command: Option<AgentCommand>,
    host: &mut dyn Host,
) -> io::Result<Exit> {
    // Without a terminal, no agent starts.
    terminal::require_terminal()?;
    // Listen for the signals before the terminal changes.
    let signals = input::signals()?;
    let program_status = state.settings().terminal.program_status;
    let mut connection = None;
    let result = with_terminal(|terminal| {
        let (probes, early, decoder) = input::probe(program_status)?;
        terminal::enable_modes(&probes)?;
        state.set_status_context(status_context(&state, &command, &probes));
        let (events, sender, control) = input::start(signals, decoder, early)?;
        // The connection does not wait for the agent, and starts none when the
        // agent picker opens first.
        let connection = connection.insert(AgentConnection::new(agent, command, sender));
        drive(
            terminal, &mut state, &events, &control, &probes, host, connection,
        )
        .or_else(|error| {
            // A closed terminal gives an error and `SIGHUP` in any order.
            // The signal is then the cause of the end.
            state.update(events.late_signal().ok_or(error)?);
            state
                .exit()
                .ok_or_else(|| io::Error::other("the signal did not end the run"))
        })
    });
    // Each command that runs ends with the program. This applies to each exit
    // that restored the terminal.
    host.kill_shells();
    // The terminal is back. The stop of the agent can take some time.
    if let Some(connection) = connection {
        connection.stop();
    }
    result
}

/// The link to the one agent process of the run, and what starts it again.
struct AgentConnection<'a> {
    agent: &'a dyn AgentPort,
    command: Option<AgentCommand>,
    sender: Sender<input::Message>,
    link: Box<dyn AgentLink>,
    install: Option<Box<dyn InstallHandle>>,
}

impl<'a> AgentConnection<'a> {
    fn new(
        agent: &'a dyn AgentPort,
        command: Option<AgentCommand>,
        sender: Sender<input::Message>,
    ) -> Self {
        let link = match &command {
            Some(cmd) => agent.connect(cmd.clone(), input::agent_events(sender.clone())),
            None => Box::new(Stopped),
        };
        AgentConnection {
            agent,
            command,
            sender,
            link,
            install: None,
        }
    }

    /// Start an agent chosen from the agent picker.
    fn start_selected(&mut self, command: AgentCommand) {
        self.command = Some(command.clone());
        self.link = self
            .agent
            .connect(command, input::agent_events(self.sender.clone()));
    }

    /// Stop the agent process, then start the same command again. At most
    /// one agent process runs at a time.
    fn restart(&mut self) {
        let Some(command) = self.command.clone() else {
            return;
        };
        let stopped = Box::new(Stopped);
        std::mem::replace(&mut self.link, stopped).stop();
        // The old link sent each of its events before its stop returned.
        // Each agent event after this one comes from the new process.
        let _ = self.sender.send(Ok(Some(Event::AgentStarting)));
        self.link = self
            .agent
            .connect(command, input::agent_events(self.sender.clone()));
    }

    fn stop(self) {
        if let Some(install) = &self.install {
            install.cancel();
        }
        self.link.stop();
    }

    /// Do the work that the state asked for: the index, the install, the
    /// start of an agent and the removal of old versions.
    fn service(&mut self, state: &mut State, host: &dyn Host) {
        if let Some(registry) = state.take_index_request()
            && let Some(catalog) = host.catalog()
        {
            let sender = self.sender.clone();
            catalog.load_index(
                registry,
                Box::new(move |load| {
                    let _ = sender.send(Ok(Some(Event::RegistryIndex(load))));
                }),
            );
        }
        if let Some(approvals) = state.take_consents() {
            let stored = host
                .catalog()
                .is_some_and(|catalog| catalog.save_consents(&approvals));
            state.consent_saved(stored);
        }
        if state.take_install_cancel()
            && let Some(install) = self.install.take()
        {
            install.cancel();
        }
        if let Some((run, request)) = state.take_install_request()
            && let Some(catalog) = host.catalog()
        {
            let sender = self.sender.clone();
            self.install = Some(catalog.install(
                request,
                Box::new(move |event| {
                    let _ = sender.send(Ok(Some(Event::Install { run, event })));
                }),
            ));
        }
        if let Some(command) = state.take_start_agent() {
            self.start_selected(command);
        }
        if let Some((id, keep)) = state.take_prune()
            && let Some(catalog) = host.catalog()
        {
            catalog.prune(&id, &keep);
        }
    }
}

/// The link while no agent process runs.
struct Stopped;

impl AgentLink for Stopped {
    fn send(&self, _command: ModelCommand) {}

    fn stop(self: Box<Self>) {}
}

/// Draw the state and apply the events, until an event ends the run.
fn drive(
    terminal: &mut DefaultTerminal,
    state: &mut State,
    events: &Events,
    control: &InputControl,
    probes: &ProbeResults,
    host: &mut dyn Host,
    connection: &mut AgentConnection<'_>,
) -> io::Result<Exit> {
    let size = terminal.size()?;
    state.update(Event::Resize {
        columns: size.width,
        rows: size.height,
    });
    let mut painter = Painter::default();
    let mut shaper = CursorShaper::default();
    connection.service(state, host);
    loop {
        draw_frame(&mut painter, terminal, state, probes.synchronized_output)?;
        shaper.update(&mut io::stdout().lock(), state.cursor_shape())?;
        match events.next(state.deadline())? {
            Some(Some(event)) => state.update(event),
            Some(None) => {}
            None => state.update(Event::Tick),
        }
        if state.take_reload()
            && let Some((settings, notes, log_fault)) = host.reload_config()
        {
            state.apply_reload(settings, notes, log_fault);
        }
        if let Some(copy) = state.take_copy() {
            let mode = state.settings().terminal.clipboard;
            let message = match host.copy_to_clipboard(mode, &copy.text) {
                CopyOutcome::Native(program) => format!("{} ({program})", copy.label),
                CopyOutcome::UseOsc52 => {
                    match terminal::write_osc52(
                        &mut io::stdout().lock(),
                        &copy.text,
                        host.in_tmux(),
                    ) {
                        Ok(()) => format!("{} (osc52)", copy.label),
                        Err(terminal::Osc52Error::TooLarge) => {
                            "Too large for the terminal clipboard · use /export".to_owned()
                        }
                        Err(terminal::Osc52Error::Io) => "Could not copy: osc52 failed".to_owned(),
                    }
                }
                CopyOutcome::Error(err) => err,
            };
            state.set_footer_message(message);
        }
        if state.take_suspend() {
            terminal::suspend(terminal, probes, || control.pause(), || control.resume())?;
            shaper.forget();
        }
        if let Some(draft) = state.take_editor_request() {
            let outcome = run_editor(terminal, control, probes, host, &draft)?;
            shaper.forget();
            state.update(Event::Editor(outcome));
        }
        if let Some(paste) = state.take_paste_request() {
            let outcome = host.inspect_pasted_path(&paste.raw, &paste.path, paste.max_image_bytes);
            state.update(Event::PastedPath(outcome));
        }
        if let Some(pending) = state.take_pending_prompt() {
            let resolutions = pending
                .targets
                .iter()
                .map(|target| {
                    host.resolve_mention(
                        target,
                        pending.embed,
                        pending.embed_max_bytes,
                        pending.can_embed,
                    )
                })
                .collect();
            state.update(Event::PromptResolved(Box::new(ResolvedPrompt {
                session: pending.session,
                draft: pending.draft,
                resolutions,
            })));
        }
        for request in state.take_index_requests() {
            let tx = connection.sender.clone();
            host.request_index(
                request,
                Box::new(move |event| {
                    let _ = tx.send(Ok(Some(Event::Index(event))));
                }),
            );
        }
        if state.take_clipboard_image_request() {
            let tx = connection.sender.clone();
            host.read_clipboard_image(Box::new(move |outcome| {
                let _ = tx.send(Ok(Some(Event::ClipboardImage(outcome))));
            }));
        }
        for request in state.take_shell_requests() {
            match request {
                ShellRequest::Start {
                    id,
                    command,
                    directory,
                } => {
                    let tx = connection.sender.clone();
                    host.start_shell(
                        id,
                        &command,
                        &directory,
                        Box::new(move |event| {
                            let _ = tx.send(Ok(Some(Event::Shell(event))));
                        }),
                    );
                }
                ShellRequest::Interrupt(id) => host.interrupt_shell(id),
                ShellRequest::Kill(id) => host.kill_shell(id),
            }
        }
        if state.take_history_dirty() {
            host.save_history(state.history().entries());
        }
        if let Some(exit) = state.exit() {
            return Ok(exit);
        }
        connection.service(state, host);
        for command in state.take_commands() {
            connection.link.send(command);
        }
        if state.take_restart() {
            // The screen shows `Connecting` while the old agent stops.
            draw_frame(&mut painter, terminal, state, probes.synchronized_output)?;
            connection.restart();
        }
    }
}

/// Give the terminal to the external editor and take it again. The keys stay
/// unread while the editor runs. The agent messages wait in the queue of the
/// events, and the loop applies them after the editor.
fn run_editor(
    terminal: &mut DefaultTerminal,
    control: &InputControl,
    probes: &ProbeResults,
    host: &dyn HostPort,
    draft: &str,
) -> io::Result<EditorOutcome> {
    let mut released = false;
    let outcome = host.edit(
        draft,
        &mut || {
            released = true;
            terminal::release(|| control.pause());
        },
        &mut || {},
    );
    if released {
        terminal::retake(terminal, probes, || control.resume())?;
    }
    Ok(outcome)
}

fn draw_frame(
    painter: &mut Painter,
    terminal: &mut DefaultTerminal,
    state: &State,
    synchronized_output: bool,
) -> io::Result<()> {
    if synchronized_output {
        terminal::begin_sync(&mut io::stdout().lock())?;
    }
    let drawn = painter.draw(terminal, state);
    if synchronized_output {
        let ended = terminal::end_sync(&mut io::stdout().lock());
        drawn?;
        ended?;
    } else {
        drawn?;
    }
    Ok(())
}

/// The drawer of the screen. It draws each cell again after `app.redraw`.
#[derive(Debug, Default)]
pub struct Painter {
    redraws: u64,
}

impl Painter {
    /// Draw `state`. After a new `app.redraw`, clear the terminal first, so
    /// that the draw writes each cell.
    ///
    /// # Errors
    ///
    /// Fails when the terminal gives an error.
    pub fn draw<B: Backend>(
        &mut self,
        terminal: &mut Terminal<B>,
        state: &State,
    ) -> Result<(), B::Error> {
        if state.redraws() != self.redraws {
            self.redraws = state.redraws();
            clear_for_redraw(terminal)?;
        }
        terminal.draw(|frame| view(state, frame))?;
        Ok(())
    }
}

/// Clear the screen and reset the previous buffer so the next `draw` writes
/// every cell, without calling `Terminal::clear` (which queries `CSI 6 n`).
pub(crate) fn clear_for_redraw<B: Backend>(terminal: &mut Terminal<B>) -> Result<(), B::Error> {
    terminal.backend_mut().clear_region(ClearType::All)?;
    terminal.swap_buffers();
    Ok(())
}

/// The facts of the status view that the terminal layer knows.
fn status_context(
    state: &State,
    command: &Option<AgentCommand>,
    probes: &ProbeResults,
) -> StatusContext {
    let mut context = state.status_context().clone();
    context.command = command.clone();
    context.terminal = [
        (probes.extended_keyboard, "extended keyboard"),
        (probes.synchronized_output, "synchronized output"),
        (probes.program_status, "program status"),
    ]
    .into_iter()
    .filter(|(found, _)| *found)
    .map(|(_, name)| name.to_owned())
    .collect();
    context
}
