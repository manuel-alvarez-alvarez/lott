//! The vim mode in the state: the key order outside insert mode, the paste,
//! the label, the cursor shape and the register.
//!
//! The `vim-mode` capability owns the rules. [`crate::composer`] holds the
//! modes, the motions and the operators.

use std::time::Instant;

use crate::State;
use crate::action::{self, Context};
use crate::composer::{CursorShape, VimMode, VimReply};
use crate::key::{Key, KeyCode};
use crate::shell::Focus;

/// The newest entry of the kill ring, as the vim mode reads it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Register {
    /// The text, with each chip as its label.
    pub text: String,
    /// Whether the text is full lines.
    pub linewise: bool,
}

impl State {
    /// Whether the vim mode reads the keys of the composer now.
    fn vim_active(&self) -> bool {
        self.settings.composer.vim && self.focus() == Focus::Composer
    }

    /// Give `key` to the vim mode. Return `false` when the key takes the path
    /// of a key without the vim mode.
    pub(crate) fn vim_key(&mut self, key: Key, now: Instant) -> bool {
        if !self.vim_active() {
            return false;
        }
        if self.composer().vim_mode() == VimMode::Insert {
            // An open popup takes each key first. Its `Esc` keeps insert mode.
            if self.input_context() == Context::Popup {
                self.composer_mut().vim_open_stay();
                return false;
            }
            if key == Key::plain(KeyCode::Esc) {
                self.quit_armed = None;
                self.edit_composer(|draft, _| draft.vim_escape());
                return true;
            }
            self.composer_mut().vim_open_stay();
            return false;
        }
        let mut ring = std::mem::take(&mut self.kill_ring);
        let history = std::mem::take(&mut self.history);
        let reply = self
            .edit_composer(|draft, width| draft.vim_key(key, &mut ring, &history.prompts(), width));
        self.kill_ring = ring;
        self.history = history;
        match reply {
            VimReply::Done => self.quit_armed = None,
            VimReply::Interrupt => self.run_id(action::INTERRUPT, now),
            VimReply::Pass => self.vim_pass(key, now),
        }
        self.composer_mut().vim_settle();
        true
    }

    /// The second and the third step of the key order outside insert mode:
    /// the `prompt.` and `queue.` actions of the composer, then the global
    /// keys.
    fn vim_pass(&mut self, key: Key, now: Instant) {
        if let Some(action) = self.keymap.action_in(Context::Composer, key) {
            let id = action.id;
            if id == "edit.delete_forward_or_quit" {
                if self.composer().is_empty() {
                    self.run_id(action::QUIT, now);
                }
                return;
            }
            if (id.starts_with("prompt.") || id.starts_with("queue.")) && id != "prompt.newline" {
                self.run(action, now);
                return;
            }
        }
        // A key that makes a character never runs a global action.
        if key.text().is_some() {
            self.quit_armed = None;
            return;
        }
        if let Some(action) = self.keymap.action_in(Context::Global, key) {
            self.run(action, now);
        }
    }

    pub(crate) fn run_id(&mut self, id: &str, now: Instant) {
        if let Some(action) = action::action(id) {
            self.run(action, now);
        }
    }

    /// A bracketed paste with the vim mode. Return `false` when the paste
    /// takes the path of a paste without the vim mode.
    pub(crate) fn vim_paste(&mut self, text: &str) -> bool {
        if !self.vim_active() {
            return false;
        }
        if self.composer().vim_mode() == VimMode::Insert {
            self.composer_mut().vim_open_stay();
            return false;
        }
        self.quit_armed = None;
        let lines = self.settings.composer.paste_chip_lines;
        let chars = self.settings.composer.paste_chip_chars;
        self.edit_composer(|draft, _| draft.vim_paste(text, lines, chars));
        true
    }

    /// The mode of the vim mode of the active draft, or `None` without the
    /// vim mode.
    pub fn vim_mode(&self) -> Option<VimMode> {
        self.settings
            .composer
            .vim
            .then(|| self.composer().vim_mode())
    }

    /// The shape of the terminal cursor, or `None` when `lott` must not
    /// change it.
    pub fn cursor_shape(&self) -> Option<CursorShape> {
        self.vim_mode().map(VimMode::cursor_shape)
    }

    /// The byte range of the selection of a visual mode in the active draft.
    pub fn vim_selection(&self) -> Option<(usize, usize)> {
        self.vim_mode()?;
        self.composer().vim_selection()
    }

    /// The register of the vim mode: the newest entry of the kill ring.
    pub fn register(&self) -> Option<Register> {
        let entry = self.kill_ring.get(0)?;
        Some(Register {
            text: entry.display_text(),
            linewise: entry.is_linewise(),
        })
    }
}

/// The vim mode label for the border, or `None` without the vim mode.
pub(crate) fn label(state: &State) -> Option<String> {
    state.vim_mode().map(|mode| mode.label().to_owned())
}
