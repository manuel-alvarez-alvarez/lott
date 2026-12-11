//! The menus of the screen reader mode: each picker, list and dialog of the
//! full screen UI as numbered choices.
//!
//! A menu reads the view that has the focus, and a choice runs the actions of
//! that view: `list.first`, `list.down` and `list.accept` for a list,
//! `confirm.yes` and `confirm.no` for a dialog. So the two front ends send
//! the same messages to the agent.

use std::time::Instant;

use crate::session_list::SessionListRow;
use crate::shell::{Dialog, Focus, Overlay};
use crate::{Event, Key, KeyCode, State};

use super::NOT_AVAILABLE;

/// The count of the choices that a menu prints at a time.
pub const MENU_PAGE: usize = 20;

/// The text of a list with no choice after a filter.
pub const NO_MATCH: &str = "No match.";

/// The actions of a row of the queue, with their names.
const QUEUE_ACTIONS: [(&str, &str); 4] = [
    ("Edit", "list.accept"),
    ("Remove", "queue.remove"),
    ("Move up", "queue.move_up"),
    ("Move down", "queue.move_down"),
];

/// What a menu selects.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuKind {
    /// The list of an overlay.
    Overlay(Overlay),
    /// The answers of a dialog.
    Dialog(Dialog),
    /// The actions of the row with this place in the queue list.
    RowActions(usize),
}

/// A menu as the mode prints it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Menu {
    pub kind: MenuKind,
    /// The text lines before the choices.
    pub lines: Vec<String>,
    /// The choices, with numbers from 1.
    pub choices: Vec<String>,
    /// The place of the first choice that the page shows.
    pub first: usize,
    /// The filter of the list.
    pub filter: String,
    /// The count of `list.down` steps from the first row to each choice.
    steps: Vec<usize>,
}

impl State {
    /// The menu of the view that has the focus. A permission request and a
    /// question have their own forms.
    pub fn reader_menu(&self) -> Option<Menu> {
        if !self.screen_reader() {
            return None;
        }
        let (kind, lines, choices, steps, filter) = match self.focus() {
            Focus::Overlay(Overlay::Queue) if self.reader_row.is_some() => {
                let row = self.reader_row.unwrap_or_default();
                let text = self
                    .queue_view()
                    .and_then(|view| view.rows.get(row).map(|r| r.text.clone()))
                    .unwrap_or_default();
                let choices: Vec<String> = QUEUE_ACTIONS
                    .iter()
                    .map(|(name, _)| (*name).to_owned())
                    .collect();
                let steps = (0..choices.len()).collect();
                (
                    MenuKind::RowActions(row),
                    vec![format!("Actions of: {text}")],
                    choices,
                    steps,
                    String::new(),
                )
            }
            Focus::Overlay(overlay) => {
                let (lines, choices, steps, filter) = self.overlay_choices(overlay)?;
                (MenuKind::Overlay(overlay), lines, choices, steps, filter)
            }
            Focus::Dialog(dialog) => {
                let (lines, choices) = self.dialog_choices(dialog)?;
                let steps = (0..choices.len()).collect();
                (
                    MenuKind::Dialog(dialog),
                    lines,
                    choices,
                    steps,
                    String::new(),
                )
            }
            Focus::Composer => return None,
        };
        let last_page = choices.len().saturating_sub(1) / MENU_PAGE;
        let first = self.reader_page.min(last_page) * MENU_PAGE;
        Some(Menu {
            kind,
            lines,
            choices,
            first,
            filter,
            steps,
        })
    }

    /// The text lines, the choices, the steps and the filter of a list.
    #[allow(clippy::type_complexity)]
    fn overlay_choices(
        &self,
        overlay: Overlay,
    ) -> Option<(Vec<String>, Vec<String>, Vec<usize>, String)> {
        let ascii = self.settings.ui.ascii;
        let mut lines = Vec::new();
        let mut choices = Vec::new();
        let mut steps = Vec::new();
        let filter;
        match overlay {
            Overlay::SessionList => {
                let view = self.session_list()?;
                lines.push(view.header.clone());
                filter = view.filter.clone();
                for (step, row) in view.rows.iter().enumerate() {
                    let parts = match row {
                        SessionListRow::Live {
                            title,
                            directory,
                            time,
                            ..
                        }
                        | SessionListRow::Stored {
                            title,
                            directory,
                            time,
                            ..
                        } => [Some(title), directory.as_ref(), time.as_ref()],
                        SessionListRow::Loading => {
                            lines.push("Loading".to_owned());
                            continue;
                        }
                        SessionListRow::Error(text) => {
                            choices.push(format!("Try again: {text}"));
                            steps.push(step);
                            continue;
                        }
                        SessionListRow::Disconnected => {
                            lines.push("The agent is not connected".to_owned());
                            continue;
                        }
                        SessionListRow::Empty => continue,
                    };
                    let text: Vec<&str> = parts.into_iter().flatten().map(String::as_str).collect();
                    choices.push(text.join(super::separator(ascii)));
                    steps.push(step);
                }
            }
            Overlay::ValuePicker => {
                let view = self.value_picker()?;
                lines.push(view.title.clone());
                filter = view.filter.clone();
                for row in &view.rows {
                    if let crate::config_ui::ValuePickerRow::Value {
                        name, is_current, ..
                    } = row
                    {
                        steps.push(choices.len());
                        if *is_current {
                            lines.push(format!("Current: {name}"));
                        }
                        choices.push(name.clone());
                    }
                }
            }
            Overlay::ConfigList => {
                let view = self.config_list()?;
                lines.push("Config options".to_owned());
                filter = view.filter.clone();
                for row in &view.rows {
                    steps.push(choices.len());
                    choices.push(format!("{}: {}", row.name, row.value_name));
                }
            }
            Overlay::Queue => {
                let view = self.queue_view()?;
                lines.push("Queue".to_owned());
                filter = view.filter.clone();
                for row in &view.rows {
                    steps.push(choices.len());
                    choices.push(row.text.clone());
                }
            }
            Overlay::AgentPicker => {
                let view = self.agent_picker()?;
                lines.push("Agents".to_owned());
                filter = view.filter.clone();
                for row in &view.rows {
                    steps.push(choices.len());
                    let separator = super::separator(ascii);
                    let installed = matches!(
                        row.kind,
                        crate::catalog::AgentRowKind::Registry {
                            installed: Some(_),
                            ..
                        }
                    );
                    let mut cells = vec![row.name.as_str()];
                    let version = row
                        .kind
                        .version_cell(self.icon_form() == crate::icons::IconForm::Ascii);
                    cells.extend(version.as_deref());
                    cells.push(&row.readiness);
                    let mut choice = cells.join(separator);
                    if installed {
                        choice.insert_str(0, "installed ");
                    }
                    choices.push(choice);
                }
            }
            Overlay::SubagentList => {
                let view = self.subagent_list()?;
                lines.push("Subagents".to_owned());
                filter = view.filter.clone();
                for row in &view.rows {
                    steps.push(choices.len());
                    choices.push(row.text(ascii));
                }
            }
            Overlay::Login => {
                let view = self.login_view()?;
                lines.push(format!("Log in to {}", view.agent_name));
                lines.extend(
                    view.waiting
                        .iter()
                        .map(|name| format!("Waiting for {name}")),
                );
                lines.extend(view.error.iter().cloned());
                filter = view.filter.clone();
                for row in &view.rows {
                    steps.push(choices.len());
                    choices.push(row.name.clone());
                }
            }
            _ => return None,
        }
        Some((lines, choices, steps, filter))
    }

    /// The text lines and the answers of a dialog. The first answer is
    /// `confirm.yes` and the second is `confirm.no`, but for the update choice,
    /// whose answers are its rows.
    fn dialog_choices(&self, dialog: Dialog) -> Option<(Vec<String>, Vec<String>)> {
        let yes_no = || vec!["Yes".to_owned(), "No".to_owned()];
        Some(match dialog {
            Dialog::Quit { working } => (
                vec![format!("Quit? Sessions that still work: {working}")],
                yes_no(),
            ),
            Dialog::Restart { working } => (
                vec![format!(
                    "Restart the agent? Sessions that still work: {working}"
                )],
                yes_no(),
            ),
            Dialog::Logout => (vec![format!("Log out of {}?", self.agent_name())], yes_no()),
            Dialog::Confirm => (
                vec![self.confirmation_text().unwrap_or_default().to_owned()],
                yes_no(),
            ),
            Dialog::UpdateChoice => {
                let choice = self.update_choice()?;
                (choice.lines(), choice.rows().to_vec())
            }
            Dialog::Consent => (self.consent_lines().unwrap_or_default(), yes_no()),
            Dialog::LoginCommand => (
                self.login_confirm()
                    .map(|confirm| {
                        vec![format!(
                            "Run this command to log in? {}",
                            confirm.command_line
                        )]
                    })
                    .unwrap_or_default(),
                yes_no(),
            ),
            Dialog::Rename | Dialog::Permission | Dialog::Question => return None,
        })
    }

    /// Whether the mode can show the view that has the focus.
    pub(crate) fn reader_can_show(&self) -> bool {
        self.reader_menu().is_some()
            || matches!(
                self.focus(),
                Focus::Composer
                    | Focus::Dialog(Dialog::Permission | Dialog::Question | Dialog::Rename)
            )
    }

    /// Run a key in the view that has the focus, as the full screen UI does.
    pub(crate) fn full_key(&mut self, key: Key, now: Instant) {
        self.reader_passthrough = true;
        self.update_at(Event::Key(key), now);
        self.reader_passthrough = false;
    }

    /// Run a slash command while a menu or a form waits. Return `false` for
    /// a text that is no command.
    pub(crate) fn reader_menu_slash(&mut self, text: &str, now: Instant) -> bool {
        let Some(rest) = text.strip_prefix('/') else {
            return false;
        };
        if self.reader_command(rest, now) {
            return true;
        }
        let commands = self.agent_commands();
        if matches!(
            crate::commands::resolve(text, commands),
            crate::commands::Slash::Client(..)
        ) {
            self.submit(now);
            return true;
        }
        false
    }

    /// The answer of the input line to a menu: a number selects, `0`
    /// cancels, an empty answer shows the next page, a slash command runs and
    /// a different text filters the list.
    pub(crate) fn reader_choose(&mut self, menu: &Menu, text: &str, now: Instant) {
        let trimmed = text.trim();
        if self.reader_menu_slash(trimmed, now) {
            return;
        }
        self.composer_mut().clear();
        let count = menu.choices.len();
        if trimmed.is_empty() {
            self.reader_page = if menu.first + MENU_PAGE < count {
                self.reader_page + 1
            } else {
                0
            };
            return;
        }
        match trimmed.parse::<usize>() {
            Ok(0) => self.reader_cancel_menu(menu, now),
            Ok(number) if number <= count => self.reader_select(menu, number - 1, now),
            Ok(_) => self.say(format!("Enter a number from 0 to {count}.")),
            Err(_) => match menu.kind {
                MenuKind::Overlay(_) => self.reader_filter(menu, trimmed, now),
                _ => self.say(format!("Enter a number from 0 to {count}.")),
            },
        }
    }

    /// `0`: the effect of `Esc` in the full screen UI.
    fn reader_cancel_menu(&mut self, menu: &Menu, now: Instant) {
        self.reader_page = 0;
        match menu.kind {
            MenuKind::RowActions(_) => self.reader_row = None,
            MenuKind::Overlay(_) | MenuKind::Dialog(_) => {
                self.full_key(Key::plain(KeyCode::Esc), now);
            }
        }
    }

    fn reader_select(&mut self, menu: &Menu, index: usize, now: Instant) {
        self.reader_page = 0;
        match menu.kind {
            MenuKind::Overlay(overlay) => {
                self.run_id("list.first", now);
                for _ in 0..menu.steps[index] {
                    self.run_id("list.down", now);
                }
                if overlay == Overlay::Queue {
                    // A row with more than one action gets a second menu.
                    self.reader_row = Some(index);
                } else {
                    self.run_id("list.accept", now);
                }
            }
            MenuKind::Dialog(Dialog::UpdateChoice) => {
                // The choices are the rows of the dialog.
                self.run_id("list.up", now);
                for _ in 0..index {
                    self.run_id("list.down", now);
                }
                self.run_id("confirm.yes", now);
            }
            MenuKind::Dialog(_) => {
                self.run_id(
                    if index == 0 {
                        "confirm.yes"
                    } else {
                        "confirm.no"
                    },
                    now,
                );
            }
            MenuKind::RowActions(_) => {
                self.reader_row = None;
                self.run_id(QUEUE_ACTIONS[index].1, now);
            }
        }
    }

    /// A text that is no number: the new filter of the list.
    fn reader_filter(&mut self, menu: &Menu, text: &str, now: Instant) {
        self.reader_page = 0;
        for _ in menu.filter.chars() {
            self.full_key(Key::plain(KeyCode::Backspace), now);
        }
        for c in text.chars() {
            let key = if c == ' ' {
                Key::plain(KeyCode::Space)
            } else {
                Key::plain(KeyCode::Char(c))
            };
            self.full_key(key, now);
        }
    }

    /// The answer to the title input of `session.rename`: the new title. An
    /// empty answer cancels.
    pub(crate) fn reader_rename(&mut self, text: &str, now: Instant) {
        let title = text.trim().to_owned();
        if self.reader_menu_slash(&title, now) {
            return;
        }
        self.composer_mut().clear();
        self.views.close_dialog(Dialog::Rename);
        if !title.is_empty() {
            self.rename_action(&title);
        }
    }

    /// After an action: a new view starts its menu at the first page. A view
    /// that the mode cannot show closes, and the user gets told.
    pub(crate) fn reader_close_view(&mut self, before: (Option<Overlay>, Option<Dialog>)) {
        let (overlay, dialog) = self.reader_views();
        if (overlay, dialog) == before {
            return;
        }
        self.reader_page = 0;
        self.reader_row = None;
        if self.reader_can_show() {
            return;
        }
        if let Some(dialog) = dialog
            && Some(dialog) != before.1
        {
            self.views.close_dialog(dialog);
        }
        if overlay.is_some() && overlay != before.0 {
            self.views.close_overlay();
        }
        self.say(NOT_AVAILABLE.to_owned());
    }
}
