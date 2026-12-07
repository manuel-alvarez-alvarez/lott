//! The writer of the screen reader mode: whole lines in order, and the input
//! line, which is the only line that changes in place.
//!
//! The writer uses no escape sequence. It moves the cursor on its row only,
//! with carriage return and backspace, so `TERM=dumb` works too.

use std::io::{self, Write};

/// The prompt of the first line of the input.
pub(crate) const PROMPT: &str = "> ";
/// The prompt of each line after a line break.
const MORE_PROMPT: &str = "more> ";
/// The prompt of the input line while a menu waits.
pub(crate) const MENU_PROMPT: &str = "Number: ";
/// The prompt of the input line while a form asks a field.
pub(crate) const FORM_PROMPT: &str = "Answer: ";
const BELL: &[u8] = b"\x07";

/// What the input line shows.
#[derive(Debug, Default)]
pub(crate) struct Writer {
    /// The lines that wait for an empty input line.
    held: Vec<String>,
    /// The text of the row of the input line, with its prompt. `None`: the
    /// cursor is at the start of an empty row.
    shown: Option<String>,
    /// The cursor on the row, in characters.
    cursor: usize,
    /// The count of the input lines that ended with a line break.
    finished_rows: usize,
    /// The input text at the last update.
    text: String,
    /// The prompt of the first row: [`PROMPT`], [`MENU_PROMPT`] or
    /// [`FORM_PROMPT`].
    first: &'static str,
}

impl Writer {
    /// Write `bells`, the new `lines` and the input line of `text` with the
    /// cursor at the byte `cursor`. While the input line has text, the lines
    /// wait. `sent` tells that the user pressed `Enter`: an input line that
    /// became empty then stays on the screen. `first` is the prompt of the
    /// first row.
    pub(crate) fn update(
        &mut self,
        out: &mut impl Write,
        bells: usize,
        lines: Vec<String>,
        (text, cursor): (&str, usize),
        (sent, first): (bool, &'static str),
    ) -> io::Result<()> {
        self.first = first;
        // The bell does not wait.
        for _ in 0..bells {
            out.write_all(BELL)?;
        }
        if text.is_empty() && !self.text.is_empty() {
            if sent {
                // The sent line stays as the user typed it.
                out.write_all(b"\r\n")?;
                self.shown = None;
            }
            self.finished_rows = 0;
        }
        self.text = text.to_owned();
        self.held.extend(lines);
        if text.is_empty() && !self.held.is_empty() {
            self.erase(out)?;
            for line in self.held.drain(..) {
                out.write_all(line.as_bytes())?;
                out.write_all(b"\r\n")?;
            }
        }
        self.input_line(out, text, cursor)?;
        out.flush()
    }

    /// Write the input line of `text`: each new line break ends a row, and
    /// the last row changes in place.
    fn input_line(&mut self, out: &mut impl Write, text: &str, cursor: usize) -> io::Result<()> {
        let rows: Vec<&str> = text.split('\n').collect();
        let finished = rows.len() - 1;
        if finished < self.finished_rows {
            // A row went away: continue on a new row.
            out.write_all(b"\r\n")?;
            self.shown = None;
            self.finished_rows = finished;
        }
        while self.finished_rows < finished {
            let row = rows[self.finished_rows];
            let wanted = format!("{}{row}", self.prompt(self.finished_rows));
            let length = wanted.chars().count();
            self.show(out, wanted, length)?;
            out.write_all(b"\r\n")?;
            self.shown = None;
            self.finished_rows += 1;
        }
        let start = text.len() - rows[finished].len();
        let before = &text[start..cursor.clamp(start, text.len())];
        let wanted = format!("{}{}", self.prompt(finished), rows[finished]);
        let at = self.prompt(finished).chars().count() + before.chars().count();
        self.show(out, wanted, at)
    }

    /// Change the row to `wanted`, with the cursor at the character `at`.
    fn show(&mut self, out: &mut impl Write, wanted: String, at: usize) -> io::Result<()> {
        let length = wanted.chars().count();
        match self.shown.as_deref() {
            Some(shown) if shown == wanted && self.cursor == at => {}
            // A character at the end: write it only.
            Some(shown)
                if self.cursor == shown.chars().count()
                    && at == length
                    && wanted.starts_with(shown) =>
            {
                out.write_all(&wanted.as_bytes()[shown.len()..])?;
            }
            // A character less at the end: remove it only.
            Some(shown)
                if self.cursor == shown.chars().count()
                    && at == length
                    && shown.starts_with(wanted.as_str()) =>
            {
                let removed = shown.chars().count() - length;
                for _ in 0..removed {
                    out.write_all(b"\x08 \x08")?;
                }
            }
            shown => {
                let old = shown.map_or(0, |shown| shown.chars().count());
                let blank = old.saturating_sub(length);
                out.write_all(b"\r")?;
                out.write_all(wanted.as_bytes())?;
                out.write_all(" ".repeat(blank).as_bytes())?;
                out.write_all(b"\x08".repeat(blank + length - at).as_slice())?;
            }
        }
        self.shown = Some(wanted);
        self.cursor = at;
        Ok(())
    }

    /// Remove the input line from its row, before lines of output.
    fn erase(&mut self, out: &mut impl Write) -> io::Result<()> {
        if let Some(shown) = self.shown.take() {
            let length = shown.chars().count();
            out.write_all(b"\r")?;
            out.write_all(" ".repeat(length).as_bytes())?;
            out.write_all(b"\r")?;
        }
        Ok(())
    }

    fn prompt(&self, row: usize) -> &'static str {
        match row {
            0 if self.first.is_empty() => PROMPT,
            0 => self.first,
            _ => MORE_PROMPT,
        }
    }

    /// End the row of the input line, before the exit.
    pub(crate) fn finish(&mut self, out: &mut impl Write) -> io::Result<()> {
        if self.shown.take().is_some() {
            out.write_all(b"\r\n")?;
        }
        out.flush()
    }
}
