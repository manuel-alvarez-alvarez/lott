//! Core layer of lott. It depends on no other workspace crate.
//!
//! It holds the state of the user interface, the events that change it and
//! the port to an agent.

pub mod action;
mod agent;
pub mod composer;
mod key;
mod keymap;
pub mod model;
pub mod safety;
pub mod settings;
pub mod shell;

pub use action::{Action, Context};
pub use agent::{
    Abilities, AgentCommand, AgentEvent, AgentFailure, AgentLink, AgentPort, AuthKind, AuthMethod,
    Connection, FailureKind, ModelCommand, OptionValue, ProcessEnd, QuestionAnswer, StoredSession,
    safe_text,
};
pub use composer::Draft;
pub use key::{InvalidKeyName, Key, KeyCode, Modifiers};
pub use keymap::{Dispatch, Keymap};
pub use model::FormValue;
use model::{Activity, PendingRequest, Session, Sessions};
pub use settings::{Note, NoteLevel, Settings};
use shell::{Dialog, Focus, Overlay, SECOND_CTRL_C, Views};
use std::time::Instant;

/// A signal that asks `lott` to end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Signal {
    Interrupt,
    Terminate,
    Hangup,
}

impl Signal {
    /// The number of the signal. It is the same on Linux and macOS.
    pub fn number(self) -> u8 {
        match self {
            Signal::Hangup => 1,
            Signal::Interrupt => 2,
            Signal::Terminate => 15,
        }
    }
}

/// An input that can change the state.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Key(Key),
    /// Bracketed paste text from the terminal.
    Paste(String),
    /// The terminal size, in columns and rows.
    Resize {
        columns: u16,
        rows: u16,
    },
    /// A focus report from the terminal: `true` for focus gained, `false` for lost.
    Focus(bool),
    Signal(Signal),
    Agent(AgentEvent),
    /// The user runs an action without a key: from the palette or a slash
    /// command.
    Run(&'static Action),
    /// Time passed. A timed part of the state can end.
    Tick,
}

/// The terminal dimensions known to [`State`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ScreenSize {
    columns: u16,
    rows: u16,
}

impl Default for ScreenSize {
    fn default() -> Self {
        ScreenSize {
            columns: 80,
            rows: 24,
        }
    }
}

/// The cause of the end of a run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Exit {
    /// The user quit `lott`.
    Quit,
    Signal(Signal),
}

impl Exit {
    /// The exit status of the process.
    pub fn status(self) -> u8 {
        match self {
            Exit::Quit => 0,
            Exit::Signal(signal) => 128 + signal.number(),
        }
    }
}

/// The state of the user interface. Only an event changes it.
#[derive(Debug, Default)]
pub struct State {
    exit: Option<Exit>,
    connection: Connection,
    sessions: Sessions,
    settings: Settings,
    notes: Vec<Note>,
    keymap: Keymap,
    views: Views,
    /// The draft kept before the first live session opens.
    draft: Draft,
    /// The last terminal size reported to the state.
    screen: ScreenSize,
    /// The draft handed to `prompt.submit`, until task 3.3 sends or queues it.
    submitted: Option<String>,
    /// Whether the last focus report was a loss of focus.
    unfocused: bool,
    /// Whether `app.suspend` asked the terminal loop to stop `lott`.
    suspend: bool,
    /// The time of the step `Ctrl+C again to quit` of the cancel table.
    quit_armed: Option<Instant>,
    /// The count of the requests to draw each cell again.
    redraws: u64,
    abilities: Abilities,
    auth_methods: Vec<AuthMethod>,
    /// The requests of the connection that wait for the user.
    requests: Vec<PendingRequest>,
    login_needed: bool,
    error: Option<String>,
    message: Option<String>,
    stored_sessions: Vec<StoredSession>,
}

impl State {
    /// The state at the start, with the settings in effect and the notes of
    /// the configuration.
    pub fn new(settings: Settings, notes: Vec<Note>) -> Self {
        // A key of the configuration file can hold a control character.
        let (keymap, key_notes) = Keymap::new(&settings.keys);
        let notes = notes
            .into_iter()
            .chain(key_notes)
            .map(|note| Note {
                text: safe_text(&note.text),
                ..note
            })
            .collect();
        State {
            settings,
            notes,
            keymap,
            ..State::default()
        }
    }

    /// Change the state as `event` tells, at the time of now.
    pub fn update(&mut self, event: Event) {
        self.update_at(event, Instant::now());
    }

    /// Change the state as `event` tells, at the time `now`.
    pub fn update_at(&mut self, event: Event, now: Instant) {
        match event {
            Event::Key(key) => match self.keymap.dispatch(self.focus().context(), key) {
                Dispatch::Action(action) => self.run(action, now),
                Dispatch::Text(text) => {
                    self.quit_armed = None;
                    if self.focus() == Focus::Composer {
                        self.edit_composer(|draft, _| draft.insert_char(text));
                    }
                }
                Dispatch::Unbound => {}
            },
            Event::Paste(text) => {
                if self.focus() == Focus::Composer {
                    self.quit_armed = None;
                    self.edit_composer(|draft, _| draft.paste(&text));
                }
            }
            Event::Resize { columns, rows } => {
                self.screen = ScreenSize { columns, rows };
                self.keep_composer_cursor_in_view();
            }
            Event::Focus(focused) => self.unfocused = !focused,
            Event::Run(action) => self.run(action, now),
            Event::Tick => {
                if self.deadline().is_some_and(|deadline| now >= deadline) {
                    self.quit_armed = None;
                }
            }
            Event::Signal(signal) => self.end(Exit::Signal(signal)),
            Event::Agent(event) => self.agent(event),
        }
    }

    /// Change the state as an event of the agent tells.
    fn agent(&mut self, event: AgentEvent) {
        match event {
            AgentEvent::Session(event) => {
                let had_live = self.visible().is_some();
                self.sessions.apply(event);
                if !had_live && let Some(session) = self.sessions.visible_mut() {
                    session.draft = std::mem::take(&mut self.draft);
                }
            }
            AgentEvent::Abilities {
                abilities,
                auth_methods,
            } => {
                self.abilities = abilities;
                self.auth_methods = auth_methods;
            }
            AgentEvent::RequestWaiting(request) => self.requests.push(request),
            AgentEvent::RequestEnded(id) => self.requests.retain(|request| request.id != id),
            AgentEvent::QuestionComplete(id) => model::complete_question(&mut self.requests, &id),
            AgentEvent::LoginNeeded => self.login_needed = true,
            AgentEvent::Error(text) => self.error = Some(text),
            AgentEvent::Message(text) => self.message = Some(text),
            AgentEvent::SessionList { sessions, .. } => self.stored_sessions = sessions,
            event @ (AgentEvent::Connected { .. } | AgentEvent::Failed(_)) => {
                self.connection.update(event);
            }
        }
    }

    /// Run the action. An action that a later task implements does nothing.
    fn run(&mut self, action: &'static Action, now: Instant) {
        let armed = self.quit_armed.take();
        match action.id {
            action::CANCEL_OR_QUIT => self.cancel_or_quit(armed, now),
            action::QUIT => self.quit(),
            action::REDRAW => {
                // A redraw is not a step of the cancel table.
                self.quit_armed = armed;
                self.redraws += 1;
            }
            action::SUSPEND => {
                self.quit_armed = armed;
                self.suspend = true;
            }
            "session.list" => self.views.open_overlay(Overlay::SessionList),
            "transcript.view" => self.views.open_overlay(Overlay::TranscriptViewer),
            "view.close" if matches!(self.focus(), Focus::Overlay(Overlay::TranscriptViewer)) => {
                self.views.close_focus();
            }
            "list.cancel" if matches!(self.focus(), Focus::Overlay(Overlay::SessionList)) => {
                self.views.close_focus();
            }
            "app.interrupt" => {
                self.views.close_focus();
            }
            "confirm.yes" if matches!(self.focus(), Focus::Dialog(Dialog::Quit { .. })) => {
                self.end(Exit::Quit);
            }
            "confirm.no" if matches!(self.focus(), Focus::Dialog(_)) => {
                self.views.close_focus();
            }
            id if self.focus() == Focus::Composer => self.run_composer(id),
            _ => {}
        }
    }

    fn run_composer(&mut self, id: &str) {
        match id {
            "edit.char_left" => self.edit_composer(|d, _| d.char_left()),
            "edit.char_right" => self.edit_composer(|d, _| d.char_right()),
            "edit.word_left" => self.edit_composer(|d, _| d.word_left()),
            "edit.word_right" => self.edit_composer(|d, _| d.word_right()),
            "edit.line_start" => self.edit_composer(|d, _| d.line_start()),
            "edit.line_end" => self.edit_composer(|d, _| d.line_end()),
            "edit.up" => self.edit_composer(|d, width| d.move_up(width)),
            "edit.down" => self.edit_composer(|d, width| d.move_down(width)),
            "edit.delete_back" => self.edit_composer(|d, _| d.delete_back()),
            "edit.delete_forward" => self.edit_composer(|d, _| d.delete_forward()),
            "edit.delete_forward_or_quit" => {
                if self.composer().is_empty() {
                    self.quit();
                } else {
                    self.edit_composer(|d, _| d.delete_forward());
                }
            }
            "edit.delete_word_back" => self.edit_composer(|d, _| d.delete_word_back()),
            "edit.delete_word_forward" => self.edit_composer(|d, _| d.delete_word_forward()),
            "edit.kill_line_end" => self.edit_composer(|d, _| d.kill_line_end()),
            "edit.kill_line_start" => self.edit_composer(|d, _| d.kill_line_start()),
            "prompt.newline" => self.edit_composer(|d, _| d.insert_newline()),
            "prompt.submit" => {
                let continued = self.edit_composer(|d, _| d.continue_backslash());
                if !continued {
                    self.submitted = Some(self.composer().text().to_owned());
                }
            }
            _ => {}
        }
    }

    fn composer_text_width(&self) -> usize {
        usize::from(self.screen.columns.saturating_sub(2)).max(1)
    }

    fn composer_visible_rows(&self) -> usize {
        composer::row_limit(self.settings.composer.max_rows, self.screen.rows)
    }

    fn edit_composer<R>(&mut self, edit: impl FnOnce(&mut Draft, usize) -> R) -> R {
        let width = self.composer_text_width();
        let visible_rows = self.composer_visible_rows();
        let draft = self.composer_mut();
        let result = edit(draft, width);
        draft.keep_cursor_in_view(width, visible_rows);
        result
    }

    fn keep_composer_cursor_in_view(&mut self) {
        let width = self.composer_text_width();
        let visible_rows = self.composer_visible_rows();
        self.composer_mut().keep_cursor_in_view(width, visible_rows);
    }

    fn composer_mut(&mut self) -> &mut Draft {
        if let Some(session) = self.sessions.visible_mut() {
            &mut session.draft
        } else {
            &mut self.draft
        }
    }

    /// Do the first step of the cancel table that applies.
    ///
    /// The rows of the `!` command, the shell mode and the turn come with
    /// the tasks of `shell-commands` and `prompt-turn`.
    fn cancel_or_quit(&mut self, armed: Option<Instant>, now: Instant) {
        if armed.is_some_and(|armed| now.saturating_duration_since(armed) < SECOND_CTRL_C) {
            self.quit();
            return;
        }
        if self.views.close_focus() {
            return;
        }
        if self.composer().is_empty() {
            self.quit_armed = Some(now);
        } else {
            self.composer_mut().clear();
        }
    }

    /// Quit, or ask first when a live session still works.
    fn quit(&mut self) {
        let working = self.sessions.live().filter(|s| works(s)).count();
        if working == 0 {
            self.end(Exit::Quit);
        } else {
            // The overlay closes, so that the confirmation has the focus.
            self.views.close_overlay();
            self.views.open_dialog(Dialog::Quit { working });
        }
    }

    fn end(&mut self, exit: Exit) {
        // The first cause of the end stays.
        self.exit = self.exit.or(Some(exit));
    }

    /// The cause of the end, after an event ends the run.
    pub fn exit(&self) -> Option<Exit> {
        self.exit
    }

    /// The time at which a timed part of the state ends. The loop sends
    /// [`Event::Tick`] at that time.
    pub fn deadline(&self) -> Option<Instant> {
        self.quit_armed.map(|armed| armed + SECOND_CTRL_C)
    }

    /// Whether the footer shows `Ctrl+C again to quit`.
    pub fn quit_hint(&self) -> bool {
        self.quit_armed.is_some()
    }

    /// The count of the requests to draw each cell of the screen again.
    pub fn redraws(&self) -> u64 {
        self.redraws
    }

    /// The overlay and the dialogs.
    pub fn views(&self) -> &Views {
        &self.views
    }

    /// The view that has the focus.
    pub fn focus(&self) -> Focus {
        self.views.focus()
    }

    /// The active draft of the composer: the draft of the visible session, or
    /// the pre-session draft while no session is live.
    pub fn composer(&self) -> &Draft {
        match self.visible() {
            Some(session) => &session.draft,
            None => &self.draft,
        }
    }

    /// The text of the active draft of the composer.
    pub fn draft(&self) -> &str {
        self.composer().text()
    }

    /// The placeholder text of the composer, or `None` while the draft is not
    /// empty.
    pub fn placeholder(&self) -> Option<String> {
        self.composer()
            .is_empty()
            .then(|| composer::placeholder(&self.connection))
    }

    /// Take the draft passed to `prompt.submit`, if one is pending.
    pub fn take_submitted(&mut self) -> Option<String> {
        self.submitted.take()
    }

    /// Whether the terminal has the focus. A terminal that sent no focus
    /// report counts as focused.
    pub fn focused(&self) -> bool {
        !self.unfocused
    }

    /// Take and clear a pending `app.suspend` request.
    pub fn take_suspend(&mut self) -> bool {
        std::mem::take(&mut self.suspend)
    }

    /// The session that the main screen shows: the first live session.
    pub fn visible(&self) -> Option<&Session> {
        self.sessions.live().next()
    }

    /// The state of the connection to the agent.
    pub fn connection(&self) -> &Connection {
        &self.connection
    }

    /// The sessions of the run.
    pub fn sessions(&self) -> &Sessions {
        &self.sessions
    }

    /// The settings in effect.
    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    /// The key map in effect.
    pub fn keymap(&self) -> &Keymap {
        &self.keymap
    }

    /// The notes that `lott` wrote, the oldest first.
    pub fn notes(&self) -> &[Note] {
        &self.notes
    }

    /// What the agent can do.
    pub fn abilities(&self) -> &Abilities {
        &self.abilities
    }

    /// The ways to log in to the agent, in the order of the agent.
    pub fn auth_methods(&self) -> &[AuthMethod] {
        &self.auth_methods
    }

    /// The requests of the connection, not of a session, that wait for the user.
    pub fn requests(&self) -> &[PendingRequest] {
        &self.requests
    }

    /// The agent asked for a login.
    pub fn login_needed(&self) -> bool {
        self.login_needed
    }

    /// The text of the last failed request of `lott`.
    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    /// The last short message for the user.
    pub fn message(&self) -> Option<&str> {
        self.message.as_deref()
    }

    /// The stored sessions that the agent listed last.
    pub fn stored_sessions(&self) -> &[StoredSession] {
        &self.stored_sessions
    }
}

/// Whether a live session still works: it is not idle, or it has a queued
/// prompt.
fn works(session: &Session) -> bool {
    session.activity() != Activity::Idle || !session.queue.is_empty()
}
