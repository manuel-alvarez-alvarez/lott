//! The helpers that the scenes of each group share: the settings of a scene,
//! the fixed content and the fixed clock, and the builders of a state.

use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime};

use lott_core::icons::IconEnvironment;
use lott_core::look::ColourEnvironment;
use lott_core::model::SessionEvent;
use lott_core::settings::{Colors, Icons as IconSetting, Settings};
use lott_core::{AgentEvent, Event, State};

use super::{Depth, Icons, Look};

/// The agent of each scene.
pub const AGENT: &str = "Fake Agent";

/// The home directory of the user of each scene.
pub const HOME: &str = "/home/dev";

/// The directory of each scene. The title row shows it as `~/work/parser`.
pub const DIRECTORY: &str = "/home/dev/work/parser";

/// The id of the session of each scene.
pub const SESSION: &str = "s1";

/// The wall clock of each scene: `2026-12-08T10:24:00Z`.
const WALL: Duration = Duration::from_secs(1_796_725_440);

/// What a scene needs to build and to draw its state.
pub struct Setup {
    look: Look,
    now: Instant,
}

impl Setup {
    /// The setup of a scene with the settings `look`.
    pub fn new(look: Look) -> Self {
        Setup {
            look,
            now: super::clock(),
        }
    }

    /// The settings of the scene.
    pub fn look(&self) -> &Look {
        &self.look
    }

    /// The instant that the scene draws at, and that its events take.
    pub fn now(&self) -> Instant {
        self.now
    }

    /// The wall clock that the scene draws at: `2026-12-08T10:24:00Z`.
    pub fn wall(&self) -> SystemTime {
        SystemTime::UNIX_EPOCH + WALL
    }

    /// The settings of `lott` for the look of the scene.
    pub fn settings(&self) -> Settings {
        let mut settings = Settings::default();
        settings.ui.theme = Some(self.look.theme.clone());
        settings.ui.colors = match self.look.depth {
            Depth::Truecolor => Colors::TrueColor,
            Depth::Ansi256 => Colors::Ansi256,
            Depth::Ansi16 => Colors::Ansi16,
            Depth::None => Colors::None,
        };
        settings.ui.icons = match self.look.icons {
            Icons::Nerd => IconSetting::Nerd,
            Icons::Unicode | Icons::Ascii => IconSetting::Unicode,
        };
        settings.ui.ascii = self.look.icons == Icons::Ascii;
        // Each scene has compact detail, except where it sets a different detail.
        settings.transcript.detail = lott_core::settings::Detail::Compact;
        settings
    }

    /// A state that has the settings, the size and the clock of the scene, and
    /// the fixed content. It reads no terminal, variable or file.
    pub fn state(&self) -> State {
        self.state_with(|_| {})
    }

    /// Like [`Setup::state`], with a change to the settings first.
    pub fn state_with(&self, edit: impl FnOnce(&mut Settings)) -> State {
        let mut settings = self.settings();
        edit(&mut settings);
        let mut state = State::new(settings, Vec::new());
        state.set_colour_environment(ColourEnvironment::default());
        state.set_icon_environment(IconEnvironment::default());
        state.set_theme_files(Vec::new());
        state.set_home(Some(PathBuf::from(HOME)));
        state.set_directory(PathBuf::from(DIRECTORY));
        state.set_wall_time(self.wall());
        state.set_utc_offset(0);
        self.send(
            &mut state,
            Event::Resize {
                columns: self.look.columns,
                rows: self.look.rows,
            },
        );
        state
    }

    /// Give `event` to `state` at the instant of the scene.
    pub fn send(&self, state: &mut State, event: Event) {
        state.update_at(event, self.now);
    }

    /// A state with the agent connected.
    pub fn connected(&self) -> State {
        let mut state = self.state();
        self.connect(&mut state);
        state
    }

    /// Tell `state` that the agent is connected.
    pub fn connect(&self, state: &mut State) {
        self.send(
            state,
            Event::Agent(AgentEvent::Connected {
                name: AGENT.to_owned(),
            }),
        );
    }

    /// A state with the agent connected and an empty session open.
    pub fn session(&self) -> State {
        let mut state = self.connected();
        self.open(&mut state);
        state
    }

    /// Open the session of the scenes in `state`.
    pub fn open(&self, state: &mut State) {
        self.send(
            state,
            Event::Agent(AgentEvent::Session(SessionEvent::Opened {
                id: SESSION.into(),
                cwd: PathBuf::from(DIRECTORY),
                additional_directories: Vec::new(),
            })),
        );
    }
}
