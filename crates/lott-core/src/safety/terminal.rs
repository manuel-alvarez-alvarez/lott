//! Safe parsing and line-buffer rendering of terminal and shell output.

use super::{
    DisplayOptions, MAX_DISPLAY_LINE_CHARS, TAB_STOP, char_display_width, is_invisible, is_joiner,
};

/// The maximum number of bytes consumed by an unterminated string escape sequence.
pub const MAX_TERMINAL_STRING_BYTES: usize = 4096;

/// One of the 16 ANSI colours.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AnsiColor {
    Black,
    Red,
    Green,
    Yellow,
    Blue,
    Magenta,
    Cyan,
    White,
    BrightBlack,
    BrightRed,
    BrightGreen,
    BrightYellow,
    BrightBlue,
    BrightMagenta,
    BrightCyan,
    BrightWhite,
}

/// A foreground or background colour in terminal output.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TerminalColor {
    #[default]
    Default,
    Ansi(AnsiColor),
    Indexed(u8),
    Rgb(u8, u8, u8),
}

/// The colour and text style of a span of terminal output.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TerminalStyle {
    pub fg: TerminalColor,
    pub bg: TerminalColor,
    pub bold: bool,
    pub dim: bool,
    pub italic: bool,
    pub underline: bool,
    pub reverse: bool,
    pub strike_through: bool,
}

/// A contiguous run of text sharing one [`TerminalStyle`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StyledSpan {
    pub text: String,
    pub style: TerminalStyle,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Cell {
    Char {
        text: String,
        width: u8,
        style: TerminalStyle,
    },
    /// The trailing column of a width-2 character.
    Continuation,
}

/// One rendered line of terminal output.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TerminalLine {
    cells: Vec<Cell>,
}

impl TerminalLine {
    /// The full styled spans of this line.
    pub fn spans(&self) -> Vec<StyledSpan> {
        let mut spans: Vec<StyledSpan> = Vec::new();
        for cell in &self.cells {
            let Cell::Char { text, style, .. } = cell else {
                continue;
            };
            if let Some(last) = spans.last_mut()
                && last.style == *style
            {
                last.text.push_str(text);
            } else {
                spans.push(StyledSpan {
                    text: text.clone(),
                    style: *style,
                });
            }
        }
        spans
    }

    /// The styled spans cut to [`MAX_DISPLAY_LINE_CHARS`] for display.
    pub fn display_spans(&self, options: DisplayOptions) -> Vec<StyledSpan> {
        let mut out: Vec<StyledSpan> = Vec::new();
        let mut emitted = 0usize;
        let mut omitted = 0usize;

        for span in self.spans() {
            if emitted >= MAX_DISPLAY_LINE_CHARS {
                omitted += span.text.chars().count();
                continue;
            }
            let remaining = MAX_DISPLAY_LINE_CHARS - emitted;
            let count = span.text.chars().count();
            if count <= remaining {
                emitted += count;
                out.push(span);
            } else {
                let prefix: String = span.text.chars().take(remaining).collect();
                emitted += remaining;
                omitted += count - remaining;
                out.push(StyledSpan {
                    text: prefix,
                    style: span.style,
                });
            }
        }

        if omitted > 0 {
            let ellipsis = if options.ascii { "..." } else { "\u{2026}" };
            out.push(StyledSpan {
                text: format!("{ellipsis} +{omitted} characters"),
                style: TerminalStyle::default(),
            });
        }
        out
    }

    /// The plain text of this line, with no escape sequences.
    pub fn plain_text(&self) -> String {
        let mut text = String::new();
        for cell in &self.cells {
            if let Cell::Char { text: chunk, .. } = cell {
                text.push_str(chunk);
            }
        }
        text
    }

    fn write_char(&mut self, col: &mut usize, c: char, style: TerminalStyle) {
        let char_width = char_display_width(c);
        if is_joiner(c) || char_width == 0 {
            if let Some(prev) = self.prev_char_mut(*col) {
                prev.push(c);
            }
            return;
        }
        if let Some(prev) = self.prev_char_mut(*col)
            && prev.ends_with('\u{200D}')
        {
            prev.push(c);
            return;
        }

        let width = char_width.clamp(1, 2) as u8;
        let needed = *col + usize::from(width);
        if self.cells.len() < needed {
            self.cells.resize(
                needed,
                Cell::Char {
                    text: " ".into(),
                    width: 1,
                    style: TerminalStyle::default(),
                },
            );
        }

        // Clear any wide character split by this write.
        self.clear_split_wide(*col);
        if width == 2 {
            self.clear_split_wide(*col + 1);
        }

        self.cells[*col] = Cell::Char {
            text: c.to_string(),
            width,
            style,
        };
        if width == 2 {
            self.cells[*col + 1] = Cell::Continuation;
        }
        *col += usize::from(width);
    }

    fn prev_char_mut(&mut self, col: usize) -> Option<&mut String> {
        let mut idx = col.checked_sub(1)?;
        if idx >= self.cells.len() {
            return None;
        }
        if matches!(self.cells[idx], Cell::Continuation) {
            idx = idx.checked_sub(1)?;
        }
        match self.cells.get_mut(idx) {
            Some(Cell::Char { text, .. }) => Some(text),
            _ => None,
        }
    }

    fn clear_split_wide(&mut self, col: usize) {
        match self.cells.get(col) {
            Some(Cell::Char { width: 2, .. }) => {
                if let Some(next) = self.cells.get_mut(col + 1) {
                    *next = blank_cell();
                }
            }
            Some(Cell::Continuation) => {
                if let Some(prev) = col.checked_sub(1).and_then(|i| self.cells.get_mut(i)) {
                    *prev = blank_cell();
                }
            }
            _ => {}
        }
    }
}

fn blank_cell() -> Cell {
    Cell::Char {
        text: " ".into(),
        width: 1,
        style: TerminalStyle::default(),
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct CsiState {
    params: String,
    len: usize,
    has_private: bool,
    has_intermediate: bool,
    malformed: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
enum ParserState {
    #[default]
    Ground,
    Escape,
    EscapeIntermediate,
    Csi(CsiState),
    String {
        len: usize,
        allow_bel: bool,
        saw_esc: bool,
    },
}

/// Streaming parser and line buffer for display terminal and shell output.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TerminalOutput {
    completed: Vec<TerminalLine>,
    current: Option<TerminalLine>,
    col: usize,
    style: TerminalStyle,
    state: ParserState,
    pending_utf8: Vec<u8>,
}

impl TerminalOutput {
    /// Start an empty terminal output buffer.
    pub fn new() -> Self {
        Self::default()
    }

    /// Parse a complete byte buffer of terminal output.
    pub fn from_bytes(bytes: &[u8]) -> Self {
        let mut out = Self::new();
        out.push(bytes);
        out.finish();
        out
    }

    /// Parse a streaming byte buffer whose output has not ended yet.
    pub fn from_streaming(bytes: &[u8]) -> Self {
        let mut out = Self::new();
        out.push(bytes);
        out
    }

    /// Feed a chunk of raw terminal output bytes.
    pub fn push(&mut self, mut bytes: &[u8]) {
        if !self.pending_utf8.is_empty() {
            while !bytes.is_empty() && !self.pending_utf8.is_empty() {
                self.pending_utf8.push(bytes[0]);
                bytes = &bytes[1..];
                match std::str::from_utf8(&self.pending_utf8) {
                    Ok(valid) => {
                        let chars: Vec<char> = valid.chars().collect();
                        self.pending_utf8.clear();
                        for c in chars {
                            self.feed_char(c);
                        }
                    }
                    Err(err) => {
                        let valid_up_to = err.valid_up_to();
                        if valid_up_to > 0 {
                            let valid = std::str::from_utf8(&self.pending_utf8[..valid_up_to])
                                .expect("valid UTF-8 prefix");
                            let chars: Vec<char> = valid.chars().collect();
                            self.pending_utf8.drain(..valid_up_to);
                            for c in chars {
                                self.feed_char(c);
                            }
                        }
                        if let Some(invalid_len) = err.error_len() {
                            self.pending_utf8.drain(..invalid_len);
                            self.feed_char('\u{FFFD}');
                        }
                    }
                }
            }
        }

        while !bytes.is_empty() {
            match std::str::from_utf8(bytes) {
                Ok(valid) => {
                    for c in valid.chars() {
                        self.feed_char(c);
                    }
                    break;
                }
                Err(err) => {
                    let valid_up_to = err.valid_up_to();
                    if valid_up_to > 0 {
                        let valid =
                            std::str::from_utf8(&bytes[..valid_up_to]).expect("valid UTF-8 prefix");
                        for c in valid.chars() {
                            self.feed_char(c);
                        }
                    }
                    if let Some(invalid_len) = err.error_len() {
                        self.feed_char('\u{FFFD}');
                        bytes = &bytes[valid_up_to + invalid_len..];
                    } else {
                        self.pending_utf8.extend_from_slice(&bytes[valid_up_to..]);
                        break;
                    }
                }
            }
        }
    }

    /// Flush any incomplete trailing UTF-8 sequence when the output ends.
    pub fn finish(&mut self) {
        if !self.pending_utf8.is_empty() {
            self.pending_utf8.clear();
            self.feed_char('\u{FFFD}');
        }
    }

    /// The rendered lines of terminal output.
    pub fn lines(&self) -> impl Iterator<Item = &TerminalLine> {
        self.completed.iter().chain(self.current.iter())
    }

    /// The number of rendered lines.
    pub fn line_count(&self) -> usize {
        self.completed.len() + usize::from(self.current.is_some())
    }

    /// The plain text of all lines joined by `\n`, with no escape sequences.
    pub fn plain_text(&self) -> String {
        self.lines()
            .map(TerminalLine::plain_text)
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn feed_char(&mut self, c: char) {
        let state = std::mem::take(&mut self.state);
        match state {
            ParserState::Ground => self.feed_ground(c),
            ParserState::Escape => self.feed_escape(c),
            ParserState::EscapeIntermediate => self.feed_escape_intermediate(c),
            ParserState::Csi(csi) => self.feed_csi(csi, c),
            ParserState::String {
                len,
                allow_bel,
                saw_esc,
            } => self.feed_string(len, allow_bel, saw_esc, c),
        }
    }

    fn feed_ground(&mut self, c: char) {
        match c {
            '\x1b' => self.state = ParserState::Escape,
            '\u{009B}' => self.state = ParserState::Csi(CsiState::default()),
            '\u{009D}' => {
                self.state = ParserState::String {
                    len: 0,
                    allow_bel: true,
                    saw_esc: false,
                };
            }
            '\u{0090}' | '\u{0098}' | '\u{009E}' | '\u{009F}' => {
                self.state = ParserState::String {
                    len: 0,
                    allow_bel: false,
                    saw_esc: false,
                };
            }
            '\r' => self.col = 0,
            '\x08' => self.col = self.col.saturating_sub(1),
            '\n' => {
                let line = self.current.take().unwrap_or_default();
                self.completed.push(line);
                self.col = 0;
            }
            '\t' => {
                let spaces = TAB_STOP - (self.col % TAB_STOP);
                let line = self.current.get_or_insert_with(TerminalLine::default);
                for _ in 0..spaces {
                    line.write_char(&mut self.col, ' ', self.style);
                }
            }
            c if c.is_control() => {}
            c if is_invisible(c) && !is_joiner(c) => {}
            c => {
                let line = self.current.get_or_insert_with(TerminalLine::default);
                line.write_char(&mut self.col, c, self.style);
            }
        }
    }

    fn feed_escape(&mut self, c: char) {
        self.state = match c {
            '[' => ParserState::Csi(CsiState::default()),
            ']' => ParserState::String {
                len: 0,
                allow_bel: true,
                saw_esc: false,
            },
            'P' | '_' | '^' | 'X' => ParserState::String {
                len: 0,
                allow_bel: false,
                saw_esc: false,
            },
            '\x20'..='\x2F' => ParserState::EscapeIntermediate,
            '\x1b' => ParserState::Escape,
            // 2-byte ESC sequence (`0x30..=0x7E`), CAN/SUB, or anything else ends it.
            _ => ParserState::Ground,
        };
    }

    fn feed_escape_intermediate(&mut self, c: char) {
        self.state = match c {
            '\x20'..='\x2F' => ParserState::EscapeIntermediate,
            '\x1b' => ParserState::Escape,
            _ => ParserState::Ground,
        };
    }

    fn feed_csi(&mut self, mut csi: CsiState, c: char) {
        match c {
            '\x30'..='\x3F' => {
                csi.len += 1;
                if csi.len >= MAX_TERMINAL_STRING_BYTES {
                    self.state = ParserState::Ground;
                    return;
                }
                if csi.has_intermediate {
                    csi.malformed = true;
                } else if matches!(c, '<' | '=' | '>' | '?') {
                    csi.has_private = true;
                } else {
                    csi.params.push(c);
                }
                self.state = ParserState::Csi(csi);
            }
            '\x20'..='\x2F' => {
                csi.len += 1;
                if csi.len >= MAX_TERMINAL_STRING_BYTES {
                    self.state = ParserState::Ground;
                    return;
                }
                csi.has_intermediate = true;
                self.state = ParserState::Csi(csi);
            }
            '\x40'..='\x7E' => {
                if c == 'm' && !csi.has_private && !csi.has_intermediate && !csi.malformed {
                    self.apply_sgr(&csi.params);
                }
                self.state = ParserState::Ground;
            }
            '\x1b' => self.state = ParserState::Escape,
            '\x18' | '\x1A' => self.state = ParserState::Ground,
            c if c.is_control() => self.state = ParserState::Csi(csi),
            _ => self.state = ParserState::Ground,
        }
    }

    fn feed_string(&mut self, mut len: usize, allow_bel: bool, saw_esc: bool, c: char) {
        if saw_esc {
            if c == '\\' {
                self.state = ParserState::Ground;
                return;
            }
            // ESC followed by anything other than `\` aborts the string and starts ESC.
            self.feed_escape(c);
            return;
        }
        match c {
            '\x1b' => {
                self.state = ParserState::String {
                    len,
                    allow_bel,
                    saw_esc: true,
                };
            }
            '\x07' if allow_bel => self.state = ParserState::Ground,
            '\u{009C}' | '\x18' | '\x1A' => self.state = ParserState::Ground,
            c => {
                len += c.len_utf8();
                if len >= MAX_TERMINAL_STRING_BYTES {
                    self.state = ParserState::Ground;
                } else {
                    self.state = ParserState::String {
                        len,
                        allow_bel,
                        saw_esc: false,
                    };
                }
            }
        }
    }

    fn apply_sgr(&mut self, params: &str) {
        if params.is_empty() {
            self.style = TerminalStyle::default();
            return;
        }
        let nums: Vec<Option<u16>> = params
            .split(';')
            .map(|part| {
                if part.is_empty() {
                    Some(0)
                } else {
                    part.parse::<u16>().ok()
                }
            })
            .collect();

        let mut i = 0;
        while i < nums.len() {
            match nums[i] {
                Some(0) => self.style = TerminalStyle::default(),
                Some(1) => self.style.bold = true,
                Some(2) => self.style.dim = true,
                Some(3) => self.style.italic = true,
                Some(4) => self.style.underline = true,
                Some(7) => self.style.reverse = true,
                Some(9) => self.style.strike_through = true,
                Some(22) => {
                    self.style.bold = false;
                    self.style.dim = false;
                }
                Some(23) => self.style.italic = false,
                Some(24) => self.style.underline = false,
                Some(27) => self.style.reverse = false,
                Some(29) => self.style.strike_through = false,
                Some(code @ 30..=37) => {
                    self.style.fg = TerminalColor::Ansi(ansi_standard(code - 30));
                }
                Some(code @ 90..=97) => {
                    self.style.fg = TerminalColor::Ansi(ansi_bright(code - 90));
                }
                Some(code @ 40..=47) => {
                    self.style.bg = TerminalColor::Ansi(ansi_standard(code - 40));
                }
                Some(code @ 100..=107) => {
                    self.style.bg = TerminalColor::Ansi(ansi_bright(code - 100));
                }
                Some(39) => self.style.fg = TerminalColor::Default,
                Some(49) => self.style.bg = TerminalColor::Default,
                Some(38) => {
                    let (color, consumed) = parse_extended_color(&nums[i + 1..]);
                    if let Some(color) = color {
                        self.style.fg = color;
                    }
                    i += consumed;
                }
                Some(48) => {
                    let (color, consumed) = parse_extended_color(&nums[i + 1..]);
                    if let Some(color) = color {
                        self.style.bg = color;
                    }
                    i += consumed;
                }
                _ => {}
            }
            i += 1;
        }
    }
}

fn ansi_standard(index: u16) -> AnsiColor {
    match index {
        0 => AnsiColor::Black,
        1 => AnsiColor::Red,
        2 => AnsiColor::Green,
        3 => AnsiColor::Yellow,
        4 => AnsiColor::Blue,
        5 => AnsiColor::Magenta,
        6 => AnsiColor::Cyan,
        _ => AnsiColor::White,
    }
}

fn ansi_bright(index: u16) -> AnsiColor {
    match index {
        0 => AnsiColor::BrightBlack,
        1 => AnsiColor::BrightRed,
        2 => AnsiColor::BrightGreen,
        3 => AnsiColor::BrightYellow,
        4 => AnsiColor::BrightBlue,
        5 => AnsiColor::BrightMagenta,
        6 => AnsiColor::BrightCyan,
        _ => AnsiColor::BrightWhite,
    }
}

/// Parse `5;N` or `2;R;G;B` after `38` or `48`.
///
/// Always returns the number of following parameters consumed so malformed
/// extended colour sequences cannot leak `2` (dim) or `1` (bold) into SGR.
fn parse_extended_color(rest: &[Option<u16>]) -> (Option<TerminalColor>, usize) {
    match rest.first().copied().flatten() {
        Some(5) => {
            let color = rest
                .get(1)
                .copied()
                .flatten()
                .and_then(|n| u8::try_from(n).ok())
                .map(TerminalColor::Indexed);
            (color, rest.len().min(2))
        }
        Some(2) => {
            let color = match (
                rest.get(1)
                    .copied()
                    .flatten()
                    .and_then(|v| u8::try_from(v).ok()),
                rest.get(2)
                    .copied()
                    .flatten()
                    .and_then(|v| u8::try_from(v).ok()),
                rest.get(3)
                    .copied()
                    .flatten()
                    .and_then(|v| u8::try_from(v).ok()),
            ) {
                (Some(r), Some(g), Some(b)) => Some(TerminalColor::Rgb(r, g, b)),
                _ => None,
            };
            (color, rest.len().min(4))
        }
        _ => (None, 0),
    }
}
