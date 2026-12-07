//! The look of the screen: the theme in effect, the colour depth, and the
//! state of the theme picker. The `themes` capability owns the rules.

use crate::settings::Settings;
use crate::theme::{Catalog, Depth, Theme, ThemeFile, Tone, find_background, find_depth};

/// What the terminal and the environment say about colour.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ColourEnvironment {
    /// The background colour that the terminal reported.
    pub reported_background: Option<(u8, u8, u8)>,
    /// The variable `COLORFGBG`.
    pub colorfgbg: Option<String>,
    /// The variable `COLORTERM`.
    pub colorterm: Option<String>,
    /// The variable `TERM`.
    pub term: Option<String>,
}

/// The theme in effect, with what it needs.
#[derive(Debug)]
pub(crate) struct Look {
    pub(crate) catalog: Catalog,
    pub(crate) environment: ColourEnvironment,
    /// The theme that the user set with `theme.pick`.
    pub(crate) chosen: Option<String>,
    pub(crate) theme: Theme,
    /// The depth that the settings and the variables give.
    pub(crate) depth: Depth,
    /// The theme files must be read again.
    pub(crate) scan_wanted: bool,
    /// The host gave the theme files at least once. Until then, a theme
    /// name that is not built in can still be a file.
    pub(crate) files_read: bool,
    /// The theme picker, while it is open.
    pub(crate) picker: Option<Picker>,
}

/// The state of the theme picker.
#[derive(Debug)]
pub(crate) struct Picker {
    /// The name of the selected row.
    pub(crate) selected: String,
    /// The choice of the user from before the picker opened.
    pub(crate) before: Option<String>,
}

impl Default for Look {
    fn default() -> Self {
        Look {
            catalog: Catalog::default(),
            environment: ColourEnvironment::default(),
            chosen: None,
            theme: Theme::builtin("terminal", Tone::Dark).unwrap_or_else(|| unreachable!()),
            depth: Depth::Ansi16,
            scan_wanted: false,
            files_read: false,
            picker: None,
        }
    }
}

/// What a refresh found.
pub(crate) struct Refreshed {
    /// The theme, the background or the depth changed.
    pub changed: bool,
    /// The notes of the new theme.
    pub notes: Vec<String>,
}

impl Look {
    /// The name of the theme in effect that the settings or the user gave.
    pub(crate) fn wanted<'a>(&'a self, settings: &'a Settings) -> &'a str {
        self.chosen.as_deref().unwrap_or(&settings.ui.theme)
    }

    /// Build the theme again from `settings`.
    pub(crate) fn refresh(&mut self, settings: &Settings) -> Refreshed {
        let tone = find_background(
            settings.ui.background,
            self.environment.reported_background,
            self.environment.colorfgbg.as_deref(),
        );
        let depth = find_depth(
            settings.ui.colors,
            self.environment.colorterm.as_deref(),
            self.environment.term.as_deref(),
        );
        let name = self.wanted(settings).to_owned();
        let mut notes = Vec::new();
        let theme = match self.catalog.theme(&name, tone) {
            Some(theme) => theme,
            None => {
                if self.files_read && !self.catalog.is_broken(&name) {
                    notes.push(format!("Unknown theme {name}. Using terminal."));
                }
                Theme::builtin("terminal", tone).unwrap_or_else(|| unreachable!())
            }
        };
        let changed = theme != self.theme || depth != self.depth;
        self.theme = theme;
        self.depth = depth;
        Refreshed { changed, notes }
    }

    /// The colour depth of the output. The theme `terminal` writes no
    /// colour above the 16 ANSI colours, at each depth.
    pub(crate) fn output_depth(&self) -> Depth {
        match self.depth {
            Depth::None => Depth::None,
            _ if self.theme.name() == "terminal" => Depth::Ansi16,
            depth => depth,
        }
    }

    /// Read the theme files.
    pub(crate) fn read_files(&mut self, files: Vec<ThemeFile>) -> Vec<String> {
        let (catalog, notes) = Catalog::from_files(files);
        self.catalog = catalog;
        self.files_read = true;
        notes
    }
}
