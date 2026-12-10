//! Terminal user interface layer of lott: the view and the terminal loop.
//!
//! The data flows in one direction. An event changes the [`State`], and
//! [`view`] draws the state.

mod announce;
mod decoder;
mod footer;
pub mod gallery;
mod hits;
mod input;
mod keys;
mod layout;
mod links;
mod palette;
mod probe;
mod reader;
mod screen;
mod sgr;
mod terminal;
mod transcript;

use std::io::{self, Write};
use std::os::unix::process::ExitStatusExt;
use std::path::Path;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::Arc;
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};

use announce::Announcer;
use input::{Events, InputControl};
use lott_core::icons::IconEnvironment;
use lott_core::look::ColourEnvironment;
use lott_core::mouse::{Click, Phase, Select, SelectView, WheelView};
use lott_core::settings::{Clipboard, Embed, Mouse};
use lott_core::shell::{Focus, Overlay};
use lott_core::theme::ThemeFile;
use lott_core::{
    AgentCommand, AgentLink, AgentPort, CatalogPort, ClipboardImageOutcome, Event, Exit, HostPort,
    IndexEvent, IndexRequest, InstallHandle, LoginCommandOutcome, LoginCommandRequest,
    MentionResolution, MentionTarget, ModelCommand, Note, OpenOutcome, PastedPathOutcome,
    ResolvedPrompt, Settings, ShellEvent, ShellRequest, Signal, State,
};
use lott_core::{EditorOutcome, ExportRequest, MouseEvent, MouseKind, StatusContext};
use ratatui::Terminal;
use ratatui::backend::{Backend, ClearType};
use ratatui::layout::{Position, Rect};

pub use links::LinkBackend;
pub use reader::Printer as ReaderPrinter;

/// The terminal of `lott`.
pub type DefaultTerminal = Terminal<LinkBackend>;
use rustix::event::{PollFd, PollFlags, Timespec, poll};
use rustix::io::Errno;
use signal_hook::iterator::Signals;

pub use decoder::{Decoded, Decoder, ESC_TIMEOUT};
pub use keys::key_of;
pub use layout::{LIVE_ROWS, LiveArea, LiveKind, Regions};
pub use probe::{PROBE_TIMEOUT, ProbeAnswer, ProbeResults, Rgb, write_probe_queries};
pub use screen::{
    Band, BandKind, GutterRow, QUIT_HINT, TEXT_COLUMN, band_lines, gutter_line, list_columns,
    note_lines, regions, selected_line, title_rule, view, view_at, view_at_time,
};
pub use sgr::encode_buffer;
pub use terminal::{CursorShaper, enable_modes, enable_mouse, require_terminal, with_terminal};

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

    /// The value of the variable `TERM_PROGRAM`.
    fn term_program(&self) -> Option<String> {
        None
    }

    /// The value of the environment variable `name`.
    fn variable(&self, _name: &str) -> Option<String> {
        None
    }

    /// The offset of the local time from UTC, in seconds.
    fn utc_offset(&self) -> i32 {
        0
    }

    /// Read the files `themes/<name>.toml` beside the configuration file.
    fn theme_files(&self) -> Vec<ThemeFile> {
        Vec::new()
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

    /// Open `url` with the system opener, with no shell, no terminal input
    /// and no terminal output. Report through `emit` when the opener starts
    /// and does not fail in 2 seconds, or when it fails. The default host has
    /// no opener.
    fn open_url(&self, _url: &str, emit: Box<dyn FnOnce(OpenOutcome) + Send>) {
        emit(OpenOutcome::Failed);
    }

    /// Write `data` to a file with `extension` in `media/` of the cache
    /// directory, and open the file with the system opener. Report as
    /// `open_url` does. The default host has no opener.
    fn open_media(
        &self,
        _data: std::sync::Arc<[u8]>,
        _extension: &str,
        emit: Box<dyn FnOnce(OpenOutcome) + Send>,
    ) {
        emit(OpenOutcome::Failed);
    }

    /// Send `SIGINT` to the process group of the command `id`.
    fn interrupt_shell(&self, _id: u64) {}

    /// Send `SIGKILL` to the process group of the command `id`.
    fn kill_shell(&self, _id: u64) {}

    /// Send `SIGKILL` to the process group of each command that runs.
    fn kill_shells(&self) {}

    /// Write the export text of a transcript to its file. Return the footer
    /// message. The default host writes nothing.
    fn write_export(&self, _request: &ExportRequest) -> String {
        "Cannot write: no file system".to_owned()
    }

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
    let result = if state.screen_reader() {
        reader::run(&mut state, agent, command, host, signals, &mut connection)
    } else {
        full_screen(
            &mut state,
            agent,
            command,
            host,
            signals,
            &mut connection,
            program_status,
        )
    };
    // The terminal is back. A quit prints the transcript when the setting is on.
    // A signal and a crash print none.
    if matches!(result, Ok(Exit::Quit))
        && state.settings().exit.print_transcript
        && let Some(text) = state.export_text()
    {
        let mut out = io::stdout().lock();
        let _ = out.write_all(text.as_bytes());
        let _ = out.flush();
    }
    // Each command that runs ends with the program. This applies to each exit
    // that restored the terminal.
    host.kill_shells();
    // The terminal is back. An exit with status 0 writes its lines now.
    if matches!(result, Ok(Exit::Quit)) {
        let mut stdout = io::stdout().lock();
        for line in state.exit_lines() {
            let _ = writeln!(stdout, "{line}");
        }
        let _ = stdout.flush();
    }
    // The stop of the agent can take some time.
    if let Some(connection) = connection {
        connection.stop();
    }
    result
}

/// Run the full screen UI on the alternate screen until an event ends it.
fn full_screen<'a>(
    state: &mut State,
    agent: &'a dyn AgentPort,
    command: Option<AgentCommand>,
    host: &mut dyn Host,
    signals: Signals,
    connection: &mut Option<AgentConnection<'a>>,
    program_status: bool,
) -> io::Result<Exit> {
    with_terminal(|terminal| {
        let (probes, early, decoder) = input::probe(program_status)?;
        terminal::enable_modes(&probes)?;
        terminal::enable_mouse(state.settings().ui.mouse)?;
        state.set_terminal_answered(probes.answered_any);
        state.set_colour_environment(colour_environment(&*host, &probes));
        state.set_icon_environment(icon_environment(&*host));
        state.set_utc_offset(host.utc_offset());
        state.set_theme_files(host.theme_files());
        state.set_status_context(status_context(state, &command, &probes));
        // Paint the first frame right after the probes settle, before spawning
        // the input threads and the agent process, so process-spawn latency
        // never stalls the first screen behind the start probe window.
        let size = terminal.size()?;
        state.update(Event::Resize {
            columns: size.width,
            rows: size.height,
        });
        let mut renderer = Renderer::new(
            terminal,
            probes.synchronized_output,
            Announcer::new(&probes, host.in_tmux(), host.term_program()),
        );
        renderer.draw(state)?;

        let (events, sender, control) = input::start(signals, decoder, early)?;
        // The connection does not wait for the agent, and starts none when the
        // agent picker opens first.
        let connection = connection.insert(AgentConnection::new(agent, command, sender));
        drive(
            &mut renderer,
            state,
            &events,
            &control,
            &probes,
            host,
            connection,
        )
        .or_else(|error| {
            // A closed terminal gives an error and `SIGHUP` in any order.
            // The signal is then the cause of the end.
            state.update(events.late_signal().ok_or(error)?);
            state
                .exit()
                .ok_or_else(|| io::Error::other("the signal did not end the run"))
        })
    })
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

/// The terminal handle paired with its frame painter and cursor shaper.
struct Renderer<'a> {
    terminal: &'a mut DefaultTerminal,
    painter: Painter,
    shaper: CursorShaper,
    announcer: Announcer,
    sync_output: bool,
}

impl<'a> Renderer<'a> {
    fn new(terminal: &'a mut DefaultTerminal, sync_output: bool, announcer: Announcer) -> Self {
        Renderer {
            terminal,
            painter: Painter::default(),
            shaper: CursorShaper::default(),
            announcer,
            sync_output,
        }
    }

    /// Forget what the terminal has, after the terminal was given back.
    fn forget(&mut self) {
        self.shaper.forget();
        self.announcer.forget();
    }

    fn draw(&mut self, state: &mut State) -> io::Result<Instant> {
        self.announcer.sync(state, Instant::now())?;
        let started = Instant::now();
        draw_frame(&mut self.painter, self.terminal, state, self.sync_output)?;
        self.shaper
            .update(&mut io::stdout().lock(), state.cursor_shape())?;
        Ok(started)
    }
}

/// The minimum time between the starts of two frames.
const FRAME_INTERVAL: Duration = Duration::from_millis(16);

/// Draw the state and apply the events, until an event ends the run.
fn drive(
    renderer: &mut Renderer<'_>,
    state: &mut State,
    events: &Events,
    control: &InputControl,
    probes: &ProbeResults,
    host: &mut dyn Host,
    connection: &mut AgentConnection<'_>,
) -> io::Result<Exit> {
    connection.service(state, host);
    let mut frame_start = renderer.draw(state)?;
    let mut drag = None;
    let mut queued = None;
    loop {
        let deadline = [state.deadline(), renderer.announcer.deadline()]
            .into_iter()
            .flatten()
            .min();
        let mut message = match queued.take() {
            Some(message) => message?,
            None => events.next(deadline)?.unwrap_or(Some(Event::Tick)),
        };
        let draw_at = frame_start + FRAME_INTERVAL;
        // Bound the drain even when producers keep the queue nonempty.
        let drain_until = Instant::now() + FRAME_INTERVAL;
        let mut first = true;
        loop {
            apply_input(
                state,
                renderer.terminal,
                &mut drag,
                message,
                events,
                (&mut queued, drain_until),
                !first,
            );
            first = false;
            match serve_event(renderer, state, events, control, probes, host, connection)? {
                AfterEvent::Exit(exit) => return Ok(exit),
                AfterEvent::Draw => break,
                AfterEvent::Drain if Instant::now() >= drain_until => break,
                AfterEvent::Drain => {}
            }
            if let Some(next) = queued.take().or_else(|| events.try_next()) {
                message = next?;
            } else if Instant::now() < draw_at {
                let Some(next) = events.next(Some(draw_at))? else {
                    break;
                };
                message = next;
            } else {
                break;
            }
        }
        frame_start = renderer.draw(state)?;
    }
}

enum AfterEvent {
    Drain,
    Draw,
    Exit(Exit),
}

/// Finish the effects of the current event before applying the next one.
/// A terminal handoff ends the batch so the next input sees the restored screen.
fn serve_event(
    renderer: &mut Renderer<'_>,
    state: &mut State,
    events: &Events,
    control: &InputControl,
    probes: &ProbeResults,
    host: &mut dyn Host,
    connection: &mut AgentConnection<'_>,
) -> io::Result<AfterEvent> {
    let mut next = AfterEvent::Drain;
    serve_config(state, host);
    if let Some(copy) = state.take_copy() {
        let mode = state.settings().terminal.clipboard;
        let message = match host.copy_to_clipboard(mode, &copy.text) {
            CopyOutcome::Native(program) => format!("{} ({program})", copy.label),
            CopyOutcome::UseOsc52 => {
                match terminal::write_osc52(&mut io::stdout().lock(), &copy.text, host.in_tmux()) {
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
    if let Some(request) = state.take_export_request() {
        let message = host.write_export(&request);
        state.set_footer_message(message);
    }
    if state.take_suspend() {
        next = AfterEvent::Draw;
        terminal::suspend(
            renderer.terminal,
            probes,
            state.settings().ui.mouse,
            || control.pause(),
            || control.resume(),
        )?;
        renderer.forget();
    }
    if let Some(draft) = state.take_editor_request() {
        next = AfterEvent::Draw;
        let outcome = run_editor(
            renderer.terminal,
            control,
            (probes, state.settings().ui.mouse),
            host,
            &draft,
        )?;
        renderer.forget();
        state.update(Event::Editor(outcome));
    }
    serve_background(state, host, connection);
    if let Some(request) = state.take_login_command() {
        next = AfterEvent::Draw;
        let exited = run_login_command(
            renderer.terminal,
            state,
            events,
            control,
            probes,
            connection,
            request,
        )?;
        renderer.forget();
        if let Some(exit) = exited {
            return Ok(AfterEvent::Exit(exit));
        }
    }
    save_files(state, host);
    if let Some(exit) = state.exit() {
        return Ok(AfterEvent::Exit(exit));
    }
    connection.service(state, host);
    for command in state.take_commands() {
        connection.link.send(command);
    }
    if state.take_restart() {
        next = AfterEvent::Draw;
        // The screen shows `Connecting` while the old agent stops.
        draw_frame(
            &mut renderer.painter,
            renderer.terminal,
            state,
            probes.synchronized_output,
        )?;
        connection.restart();
    }

    Ok(next)
}

/// Reload the configuration and scan the theme files, when the state asks.
fn serve_config(state: &mut State, host: &mut dyn Host) {
    if state.take_reload()
        && let Some((settings, notes, log_fault)) = host.reload_config()
    {
        // The new files come first, so that a new `ui.theme` finds its file.
        state.set_theme_files(host.theme_files());
        state.apply_reload(settings, notes, log_fault);
    }
    if state.take_theme_scan() {
        state.set_theme_files(host.theme_files());
    }
}

/// Do the host work that needs no terminal: the pasted paths, the mentions,
/// the file index, the opener, the clipboard image and the `!` commands.
fn serve_background(state: &mut State, host: &mut dyn Host, connection: &AgentConnection<'_>) {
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
    if let Some(open) = state.take_open_request() {
        let tx = connection.sender.clone();
        let request = open.request;
        host.open_url(
            &open.url,
            Box::new(move |outcome| {
                let _ = tx.send(Ok(Some(Event::UrlOpen { request, outcome })));
            }),
        );
    }
    if let Some(media) = state.take_media_request() {
        let tx = connection.sender.clone();
        host.open_media(
            media.data,
            media.extension,
            Box::new(move |outcome| {
                let _ = tx.send(Ok(Some(Event::MediaOpen(outcome))));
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
}

/// Save the history and the session index, when they changed.
fn save_files(state: &mut State, host: &mut dyn Host) {
    if state.take_history_dirty() {
        host.save_history(state.history().entries());
    }
    if state.take_session_index_dirty() {
        host.save_session_index(state.session_index().entries());
    }
}

/// A drag with the left button that started on a view.
#[derive(Clone, Copy, Debug)]
struct Drag {
    view: SelectView,
    /// The first cell of the rows of the view.
    origin: Position,
    width: u16,
    height: u16,
    /// The cell where the button went down.
    down: (u16, u16),
}

/// Apply one input or a run of wheel reports. Keep the first event outside
/// the run for the next iteration, including terminal errors and resizes.
fn apply_input(
    state: &mut State,
    terminal: &DefaultTerminal,
    drag: &mut Option<Drag>,
    event: Option<Event>,
    events: &Events,
    (queued, drain_until): (&mut Option<input::Message>, Instant),
    hits_stale: bool,
) {
    let Some(event) = event else { return };
    let Event::Mouse(mouse) = event else {
        state.update(event);
        return;
    };
    let wheel = matches!(mouse.kind, MouseKind::WheelUp | MouseKind::WheelDown);
    match state.settings().ui.mouse {
        Mouse::Off => return,
        Mouse::Wheel if !wheel => return,
        Mouse::On | Mouse::Wheel => {}
    }
    let Ok(size) = terminal.size() else {
        return;
    };
    let area = Rect::new(0, 0, size.width, size.height);
    if hits_stale && state.focus() != Focus::Composer {
        // Lists and dialogs record their hit areas while drawing. Get the
        // areas of the current state without sending a frame to the PTY.
        links::clear();
        let backend = ratatui::backend::TestBackend::new(area.width, area.height);
        let mut buffer = Terminal::new(backend).expect("in-memory terminal");
        buffer
            .draw(|frame| view(state, frame))
            .expect("in-memory frame");
    }
    let regions = regions(state, area);
    if !wheel {
        handle_mouse(state, regions, drag, mouse);
        return;
    }

    let view = wheel_view(state.focus(), regions, mouse);
    let mut steps = 1;
    while Instant::now() < drain_until {
        let Some(next) = events.try_next() else { break };
        if let Ok(Some(Event::Mouse(next_mouse))) = &next
            && next_mouse.kind == mouse.kind
            && (next_mouse.column == mouse.column && next_mouse.row == mouse.row
                || wheel_view(state.focus(), regions, *next_mouse) == view)
        {
            steps += 1;
        } else {
            *queued = Some(next);
            break;
        }
    }
    if let Some(view) = view {
        state.update(Event::WheelSteps {
            view,
            up: mouse.kind == MouseKind::WheelUp,
            steps,
        });
    }
}

fn wheel_view(focus: Focus, regions: Regions, mouse: MouseEvent) -> Option<WheelView> {
    let at = Position::new(mouse.column, mouse.row);
    match focus {
        Focus::Composer if regions.transcript.contains(at) => Some(WheelView::Transcript),
        Focus::Composer if regions.composer.contains(at) => Some(WheelView::Composer),
        Focus::Overlay(Overlay::TranscriptViewer)
            if hits::viewer().is_some_and(|hit| hit.rows.contains(at)) =>
        {
            Some(WheelView::Viewer)
        }
        Focus::Overlay(_) if hits::list_contains(at) => Some(WheelView::List),
        Focus::Dialog(_) if hits::dialog_contains(at) => Some(WheelView::Dialog),
        _ => None,
    }
}

/// Turn a button report into a click or selection in the view under the pointer.
fn handle_mouse(state: &mut State, regions: Regions, drag: &mut Option<Drag>, mouse: MouseEvent) {
    let at = Position::new(mouse.column, mouse.row);
    match mouse.kind {
        MouseKind::WheelUp | MouseKind::WheelDown => unreachable!("button report"),
        MouseKind::Down => {
            *drag = None;
            match state.focus() {
                Focus::Composer if regions.transcript.contains(at) => {
                    let rect = regions.transcript;
                    start_drag(
                        state,
                        drag,
                        SelectView::Transcript,
                        (Position::new(rect.x, rect.y), rect.width, rect.height),
                        at,
                    );
                }
                Focus::Composer if regions.composer.contains(at) => {
                    let inner = screen::composer_text_area(state, regions.composer);
                    if inner.contains(at) {
                        state.update(Event::Click(Click::Composer {
                            row: mouse.row - inner.y,
                            column: mouse.column - inner.x,
                        }));
                    }
                }
                Focus::Overlay(Overlay::TranscriptViewer) => {
                    if let Some(hit) = hits::viewer().filter(|hit| hit.rows.contains(at)) {
                        let origin = Position::new(hit.rows.x, hit.rows.y);
                        start_drag(
                            state,
                            drag,
                            SelectView::Viewer,
                            (origin, hit.width, hit.height),
                            at,
                        );
                    }
                }
                Focus::Overlay(_) => {
                    if let Some(delta) = hits::list_delta(at) {
                        state.update(Event::Click(Click::List { delta }));
                    }
                }
                Focus::Dialog(_) => {
                    if let Some(option) = hits::dialog_option(at) {
                        state.update(Event::Click(Click::DialogOption(option)));
                    }
                }
                Focus::Composer => {}
            }
        }
        MouseKind::Drag => {
            if let Some(drag) = drag {
                state.update(Event::Select(select_at(drag, Phase::Drag, mouse)));
            }
        }
        MouseKind::Up => {
            let Some(finished) = drag.take() else {
                return;
            };
            let select = select_at(&finished, Phase::End, mouse);
            state.update(Event::Select(select));
            // A click with no move is a click on a row of the transcript.
            if (select.column, select.row) == finished.down
                && finished.view == SelectView::Transcript
            {
                state.update(Event::Click(Click::TranscriptRow {
                    row: select.row,
                    width: finished.width,
                    height: finished.height,
                }));
            }
        }
    }
}

fn start_drag(
    state: &mut State,
    drag: &mut Option<Drag>,
    view: SelectView,
    (origin, width, height): (Position, u16, u16),
    at: Position,
) {
    let down = (at.x - origin.x, at.y - origin.y);
    *drag = Some(Drag {
        view,
        origin,
        width,
        height,
        down,
    });
    state.update(Event::Select(Select {
        view,
        phase: Phase::Start,
        column: down.0,
        row: down.1,
        width,
        height,
    }));
}

/// The step of the drag at the cell of `mouse`, kept inside the view.
fn select_at(drag: &Drag, phase: Phase, mouse: MouseEvent) -> Select {
    let column = mouse.column.saturating_sub(drag.origin.x);
    let row = mouse.row.saturating_sub(drag.origin.y);
    Select {
        view: drag.view,
        phase,
        column: column.min(drag.width.saturating_sub(1)),
        row: row.min(drag.height.saturating_sub(1)),
        width: drag.width,
        height: drag.height,
    }
}

/// Give the terminal to the external editor and take it again. The keys stay
/// unread while the editor runs. The agent messages wait in the queue of the
/// events, and the loop applies them after the editor.
fn run_editor(
    terminal: &mut DefaultTerminal,
    control: &InputControl,
    (probes, mouse): (&ProbeResults, Mouse),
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
        terminal::retake(terminal, probes, mouse, || control.resume())?;
    }
    Ok(outcome)
}

/// Run a confirmed terminal login command on the primary screen (decision D15).
///
/// While the child process runs, `lott` ignores `SIGINT`, reads no keys, writes
/// nothing to the terminal, continues reading and applying agent messages, and
/// forwards `SIGTERM`/`SIGHUP` to the child before exiting.
fn run_login_command(
    terminal: &mut DefaultTerminal,
    state: &mut State,
    events: &Events,
    control: &InputControl,
    probes: &ProbeResults,
    connection: &mut AgentConnection<'_>,
    request: LoginCommandRequest,
) -> io::Result<Option<Exit>> {
    control.set_ignore_sigint(true);
    terminal::release(|| control.pause());
    {
        let mut out = io::stdout().lock();
        let _ = writeln!(out, "Running: {}", request.display_line);
        let _ = out.flush();
    }
    let spawned = Command::new(&request.program)
        .args(&request.args)
        .current_dir(&request.cwd)
        .envs(&request.env)
        .stdin(Stdio::inherit())
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit())
        .spawn();
    let outcome = match spawned {
        Err(error) => LoginCommandOutcome::Failed(error.to_string()),
        Ok(mut child) => loop {
            match child.try_wait() {
                Ok(Some(status)) => break login_outcome(status),
                Ok(None) => {}
                Err(error) => break LoginCommandOutcome::Failed(error.to_string()),
            }
            match events.next(Some(Instant::now() + Duration::from_millis(20)))? {
                Some(Some(Event::Signal(Signal::Interrupt))) => {}
                Some(Some(Event::Signal(sig @ (Signal::Terminate | Signal::Hangup)))) => {
                    forward_signal(&child, sig);
                    wait_briefly(&mut child);
                    state.update(Event::Signal(sig));
                    control.set_ignore_sigint(false);
                    return Ok(state.exit());
                }
                Some(Some(event @ Event::Agent(_))) => {
                    state.update(event);
                    for cmd in state.take_commands() {
                        connection.link.send(cmd);
                    }
                }
                Some(Some(event @ Event::Resize { .. })) => state.update(event),
                Some(Some(_)) | Some(None) | None => {}
            }
        },
    };
    if let LoginCommandOutcome::Failed(cause) = &outcome {
        {
            let mut out = io::stdout().lock();
            let _ = writeln!(out, "Login failed: {cause}");
            let _ = writeln!(out, "Press Enter to return to lott");
            let _ = out.flush();
        }
        if let Some(exit) = wait_for_enter(state, events, connection)? {
            control.set_ignore_sigint(false);
            return Ok(Some(exit));
        }
    }
    terminal::retake(terminal, probes, state.settings().ui.mouse, || {
        control.resume()
    })?;
    control.set_ignore_sigint(false);
    state.update(Event::LoginCommand(outcome));
    Ok(None)
}

fn login_outcome(status: ExitStatus) -> LoginCommandOutcome {
    if status.success() {
        LoginCommandOutcome::Succeeded
    } else if let Some(code) = status.code() {
        LoginCommandOutcome::Failed(format!("status {code}"))
    } else if let Some(signal) = status.signal() {
        LoginCommandOutcome::Failed(format!("signal {signal}"))
    } else {
        LoginCommandOutcome::Failed("status -1".to_owned())
    }
}

fn forward_signal(child: &Child, sig: Signal) {
    let pid = rustix::process::Pid::from_child(child);
    let raw = match sig {
        Signal::Terminate => rustix::process::Signal::TERM,
        Signal::Hangup => rustix::process::Signal::HUP,
        Signal::Interrupt => rustix::process::Signal::INT,
    };
    let _ = rustix::process::kill_process(pid, raw);
}

fn wait_briefly(child: &mut Child) {
    let deadline = Instant::now() + Duration::from_millis(500);
    while Instant::now() < deadline {
        if matches!(child.try_wait(), Ok(Some(_)) | Err(_)) {
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// Wait for `Enter` on standard input while still applying agent messages and
/// handling `SIGTERM`/`SIGHUP`.
fn wait_for_enter(
    state: &mut State,
    events: &Events,
    connection: &mut AgentConnection<'_>,
) -> io::Result<Option<Exit>> {
    let stdin = rustix::stdio::stdin();
    let timeout = Timespec {
        tv_sec: 0,
        tv_nsec: 20_000_000,
    };
    let mut byte = [0u8; 1];
    loop {
        // Drain any pending agent or signal events without blocking.
        while let Some(item) = events.next(Some(Instant::now()))? {
            match item {
                Some(Event::Signal(Signal::Interrupt)) => {}
                Some(Event::Signal(sig @ (Signal::Terminate | Signal::Hangup))) => {
                    state.update(Event::Signal(sig));
                    return Ok(state.exit());
                }
                Some(event @ Event::Agent(_)) => {
                    state.update(event);
                    for cmd in state.take_commands() {
                        connection.link.send(cmd);
                    }
                }
                Some(event @ Event::Resize { .. }) => state.update(event),
                Some(_) | None => {}
            }
        }
        let mut fds = [PollFd::new(&stdin, PollFlags::IN)];
        match poll(&mut fds, Some(&timeout)) {
            Ok(0) | Err(Errno::INTR) => continue,
            Ok(_) => {
                let revents = fds[0].revents();
                if revents.contains(PollFlags::IN) {
                    match rustix::io::read(stdin, &mut byte) {
                        Ok(0) => return Ok(None),
                        Ok(_) if matches!(byte[0], b'\n' | b'\r') => return Ok(None),
                        Ok(_) => {}
                        Err(Errno::INTR) => continue,
                        Err(_) => return Ok(None),
                    }
                } else if revents.intersects(PollFlags::HUP | PollFlags::ERR | PollFlags::NVAL) {
                    return Ok(None);
                }
            }
            Err(_) => return Ok(None),
        }
    }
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
        links::clear();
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
/// What the terminal and the variables say about colour.
fn colour_environment(host: &dyn Host, probes: &ProbeResults) -> ColourEnvironment {
    ColourEnvironment {
        reported_background: probes.background.map(|rgb| (rgb.r, rgb.g, rgb.b)),
        colorfgbg: host.variable("COLORFGBG"),
        colorterm: host.variable("COLORTERM"),
        term: host.variable("TERM"),
    }
}

/// The variables that the icon detection reads.
fn icon_environment(host: &dyn Host) -> IconEnvironment {
    IconEnvironment {
        term_program: host.variable("TERM_PROGRAM"),
        term: host.variable("TERM"),
        kitty_window_id: host.variable("KITTY_WINDOW_ID"),
        tmux: host.variable("TMUX"),
    }
}

fn status_context(
    state: &State,
    command: &Option<AgentCommand>,
    probes: &ProbeResults,
) -> StatusContext {
    let mut context = state.status_context().clone();
    context.command = command.clone();
    // The view names each entry that `lott` adds for the agent, never its value.
    context.environment = command
        .as_ref()
        .map(|command| command.env.keys().cloned().collect())
        .unwrap_or_default();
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
