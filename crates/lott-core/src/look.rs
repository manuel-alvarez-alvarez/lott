//! The look of the screen: the theme in effect, the colour depth, the icon
//! form, and the state of the theme picker. The `themes` capability and the
//! `icons` capability own the rules.

use crate::icons::{IconEnvironment, IconForm, find_form};
use crate::settings::Settings;
use crate::theme::{
    Catalog, Depth, Theme, ThemeFile, Tone, default_name, find_background, find_depth,
};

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
    /// The latest light or dark report of the terminal during the run.
    pub(crate) palette: Option<Tone>,
    pub(crate) icon_environment: IconEnvironment,
    /// The icon form that the settings and the variables give.
    pub(crate) icons: IconForm,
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
            palette: None,
            icon_environment: IconEnvironment::default(),
            icons: IconForm::default(),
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
    /// The name of the theme that the user or the settings gave, else the
    /// default theme.
    pub(crate) fn wanted<'a>(&'a self, settings: &'a Settings) -> &'a str {
        self.chosen
            .as_deref()
            .or(settings.ui.theme.as_deref())
            .unwrap_or(default_name())
    }

    /// Build the theme again from `settings`.
    pub(crate) fn refresh(&mut self, settings: &Settings) -> Refreshed {
        let tone = find_background(
            settings.ui.background,
            self.palette,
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
        let theme = match self.catalog.theme_at(&name, tone, depth) {
            Some(theme) => theme,
            None => {
                let fallback = default_name();
                if self.files_read && !self.catalog.is_broken(&name) {
                    notes.push(format!("Unknown theme {name}. Using {fallback}."));
                }
                Theme::builtin_at(fallback, tone, depth).unwrap_or_else(|| unreachable!())
            }
        };
        let icons = find_form(settings.ui.icons, settings.ui.ascii, &self.icon_environment);
        let changed = theme != self.theme || depth != self.depth || icons != self.icons;
        self.theme = theme;
        self.depth = depth;
        self.icons = icons;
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
