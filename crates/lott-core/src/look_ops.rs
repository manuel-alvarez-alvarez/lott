//! The part of the state that holds the look: the theme, the colour depth
//! and the theme picker of the `themes` capability.

use crate::icons::{IconEnvironment, IconForm};
use crate::look::{ColourEnvironment, Picker};
use crate::settings::Note;
use crate::shell::Overlay;
use crate::theme::{Depth, Theme, ThemeFile, Tone};
use crate::{State, commands, safe_text};

/// The rows of the theme picker.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ThemePickerView {
    /// The built-in themes, then the custom themes.
    pub names: Vec<String>,
    pub selected: usize,
}

impl State {
    /// The theme in effect.
    pub fn theme(&self) -> &Theme {
        &self.look.theme
    }

    /// The colour depth of the output. It is `none` when no colour may show.
    pub fn colour_depth(&self) -> Depth {
        self.look.output_depth()
    }

    /// The icon form in effect: the `icons` capability selects it.
    pub fn icon_form(&self) -> IconForm {
        self.look.icons
    }

    /// Tell the state what the variables say about the icons.
    pub fn set_icon_environment(&mut self, environment: IconEnvironment) {
        self.look.icon_environment = environment;
        self.refresh_theme();
    }

    /// Tell the state what the terminal and the variables say about colour.
    pub fn set_colour_environment(&mut self, environment: ColourEnvironment) {
        self.look.environment = environment;
        self.refresh_theme();
    }

    /// Take a light or dark report of the terminal. The report is the
    /// background of the next frame when `ui.background` is `auto`.
    pub(crate) fn palette_report(&mut self, tone: Tone) {
        self.look.palette = Some(tone);
        self.refresh_theme();
    }

    /// Take the files `themes/<name>.toml` that the host read.
    pub fn set_theme_files(&mut self, files: Vec<ThemeFile>) {
        let notes = self.look.read_files(files);
        for note in notes {
            self.add_look_note(note);
        }
        self.look.scan_wanted = false;
        self.refresh_theme();
    }

    /// Whether the host must read the theme files again. The theme picker
    /// asks for it each time it opens.
    pub fn take_theme_scan(&mut self) -> bool {
        std::mem::take(&mut self.look.scan_wanted)
    }

    /// The theme picker view, while its overlay is open.
    pub fn theme_picker(&self) -> Option<ThemePickerView> {
        if self.views.overlay() != Some(Overlay::ThemePicker) {
            return None;
        }
        let names = self.look.catalog.names();
        let selected = self.picker_index(&names);
        Some(ThemePickerView { names, selected })
    }

    fn picker_index(&self, names: &[String]) -> usize {
        self.look
            .picker
            .as_ref()
            .and_then(|picker| names.iter().position(|known| *known == picker.selected))
            .unwrap_or(0)
    }

    /// Build the theme again, and write the notes and the redraw request.
    pub(crate) fn refresh_theme(&mut self) {
        let refreshed = self.look.refresh(&self.settings);
        for note in refreshed.notes {
            self.add_look_note(note);
        }
        if refreshed.changed {
            self.redraws += 1;
        }
    }

    fn add_look_note(&mut self, text: String) {
        let text = safe_text(&text);
        if !self.notes.iter().any(|note| note.text == text) {
            self.notes.push(Note::warning(text));
        }
    }

    /// `theme.pick`: open the picker, or set the theme `argument`.
    pub(crate) fn theme_action(&mut self, argument: &str) {
        if argument.is_empty() {
            self.look.scan_wanted = true;
            self.look.picker = Some(Picker {
                selected: self.look.theme.name().to_owned(),
                before: self.look.chosen.clone(),
            });
            self.views.open_overlay(Overlay::ThemePicker);
            return;
        }
        let name = argument.trim();
        if !self.look.catalog.names().iter().any(|known| known == name) {
            self.say(format!("Unknown theme {name}"));
            return;
        }
        self.set_theme(name);
    }

    fn set_theme(&mut self, name: &str) {
        self.look.chosen = Some(name.to_owned());
        self.refresh_theme();
        self.say(format!(
            "Set ui.theme = \"{name}\" in the configuration to keep it"
        ));
    }

    /// The action of the theme picker.
    pub(crate) fn run_theme_picker(&mut self, id: &str) {
        let names = self.look.catalog.names();
        let last = names.len().saturating_sub(1);
        let at = self.picker_index(&names);
        let target = match id {
            "list.up" => at.saturating_sub(1),
            "list.down" => (at + 1).min(last),
            "list.page_up" => at.saturating_sub(commands::PAGE),
            "list.page_down" => (at + commands::PAGE).min(last),
            "list.first" => 0,
            "list.last" => last,
            "list.cancel" => {
                if let Some(picker) = self.look.picker.take() {
                    self.look.chosen = picker.before;
                }
                self.refresh_theme();
                self.close_overlay();
                return;
            }
            "list.accept" => {
                self.look.picker = None;
                self.close_overlay();
                if let Some(name) = names.get(at).cloned() {
                    self.set_theme(&name);
                }
                return;
            }
            _ => return,
        };
        if let Some(name) = names.get(target).cloned() {
            if let Some(picker) = self.look.picker.as_mut() {
                picker.selected.clone_from(&name);
            }
            self.look.chosen = Some(name);
            self.refresh_theme();
        }
    }
}
