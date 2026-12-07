//! Content safety rules for agent text and terminal output.
//!
//! Agent text is every string from the agent or the agent registry. Views and
//! export paths call the functions here before writing text to the terminal or
//! to the clipboard.

mod terminal;
mod width;

use std::fmt::Write as _;
use std::path::Path;

use unicode_width::UnicodeWidthChar;

use crate::model::{ToolCall, ToolKind, TurnError};

pub use terminal::{
    AnsiColor, MAX_TERMINAL_STRING_BYTES, StyledSpan, TerminalColor, TerminalLine, TerminalOutput,
    TerminalStyle,
};
pub use width::{
    char_display_width, display_width, grapheme_display_width, truncate_start_ellipsis,
    truncate_to_width, truncate_to_width_ellipsis, wrap_to_width,
};

/// The ASCII form of the symbols that `lott` draws: `·`, `—`, `─` and `−`
/// are `-`, `▌` and `│` are `|`, `❯` is `>`, `…` is `...`, and `→` is `->`. It is for text that `lott` writes, not for agent
/// text.
pub fn ascii_form(text: &str, ascii: bool) -> String {
    if !ascii {
        return text.to_owned();
    }
    text.replace(['·', '—', '─', '−'], "-")
        .replace(['▌', '│'], "|")
        .replace('❯', ">")
        .replace('…', "...")
        .replace('→', "->")
}

/// The maximum number of characters shown for one line of agent text.
pub const MAX_DISPLAY_LINE_CHARS: usize = 10_000;

/// The column spacing of tab stops in agent text.
pub const TAB_STOP: usize = 8;

/// How invisible characters are handled in cleaned agent text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InvisibleMode {
    /// Remove invisible characters, keeping U+200C and U+200D for scripts and emoji.
    Remove,
    /// Show each invisible character as `<U+XXXX>`.
    Reveal,
}

/// The place where agent text appears.
///
/// Security-sensitive places reveal invisible characters as `<U+XXXX>` so
/// misleading text cannot hide in commands, paths, URLs, diffs, permission
/// dialogs or login confirmations.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextPlace {
    /// General agent text: messages, thoughts, non-execute titles, descriptions.
    Plain,
    /// A command: display terminal command, permission command, or `execute` tool call title.
    Command,
    /// A file or directory path: location, diff path, plan path, or session directory.
    Path,
    /// A URL or URI: link target, content block `uri`, or question URL.
    Url,
    /// A line of a diff.
    Diff,
    /// Any agent text in a permission dialog.
    PermissionDialog,
    /// A login confirmation command line or environment variable name.
    LoginConfirmation,
}

impl TextPlace {
    /// The invisible character rule of this place.
    pub fn invisible_mode(self) -> InvisibleMode {
        match self {
            TextPlace::Plain => InvisibleMode::Remove,
            TextPlace::Command
            | TextPlace::Path
            | TextPlace::Url
            | TextPlace::Diff
            | TextPlace::PermissionDialog
            | TextPlace::LoginConfirmation => InvisibleMode::Reveal,
        }
    }

    /// The place of the title of a tool call of `kind`.
    pub fn for_tool_call_title(kind: &ToolKind) -> Self {
        match kind {
            ToolKind::Execute => TextPlace::Command,
            _ => TextPlace::Plain,
        }
    }
}

/// Display options that affect safety markers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DisplayOptions {
    /// Use ASCII symbols (`... +N characters`) in place of Unicode (`… +N characters`).
    pub ascii: bool,
}

impl DisplayOptions {
    pub const fn unicode() -> Self {
        DisplayOptions { ascii: false }
    }

    pub const fn ascii() -> Self {
        DisplayOptions { ascii: true }
    }
}

/// Whether `c` is a control character replaced with U+FFFD in non-terminal agent text.
///
/// Covers U+0000..=U+001F (excluding tab, line feed and carriage return),
/// U+007F and U+0080..=U+009F.
pub fn is_replaced_control(c: char) -> bool {
    c.is_control() && !matches!(c, '\t' | '\n' | '\r')
}

/// Whether `c` is an invisible character governed by `content-safety`.
pub fn is_invisible(c: char) -> bool {
    matches!(
        c,
        '\u{200B}'..='\u{200F}'
            | '\u{202A}'..='\u{202E}'
            | '\u{2060}'
            | '\u{2066}'..='\u{2069}'
            | '\u{FEFF}'
            | '\u{E0000}'..='\u{E007F}'
    )
}

/// Whether `c` is a joiner kept in plain text (U+200C or U+200D).
pub fn is_joiner(c: char) -> bool {
    matches!(c, '\u{200C}' | '\u{200D}')
}

/// Clean agent text that shows on one line.
pub fn clean_single_line(text: &str, place: TextPlace) -> String {
    clean_single_line_with(text, place, DisplayOptions::unicode())
}

/// Clean agent text that shows on one line, with display options.
pub fn clean_single_line_with(text: &str, place: TextPlace, options: DisplayOptions) -> String {
    clean_text(
        text,
        CleanConfig {
            place,
            single_line: true,
            expand_tabs: true,
            limit_lines: true,
            ascii: options.ascii,
        },
    )
}

/// Clean multi-line agent text for display.
pub fn clean_multiline(text: &str, place: TextPlace) -> String {
    clean_multiline_with(text, place, DisplayOptions::unicode())
}

/// Clean multi-line agent text for display, with display options.
pub fn clean_multiline_with(text: &str, place: TextPlace, options: DisplayOptions) -> String {
    clean_text(
        text,
        CleanConfig {
            place,
            single_line: false,
            expand_tabs: true,
            limit_lines: true,
            ascii: options.ascii,
        },
    )
}

/// Clean agent text for copy or export: keeps tabs and full line length.
pub fn clean_for_copy(text: &str, place: TextPlace) -> String {
    clean_text(
        text,
        CleanConfig {
            place,
            single_line: false,
            expand_tabs: false,
            limit_lines: false,
            ascii: false,
        },
    )
}

/// Clean a path from agent text for single-line display.
pub fn clean_path(path: &Path) -> String {
    clean_single_line(&path.to_string_lossy(), TextPlace::Path)
}

/// Clean a URL or URI from agent text for single-line display.
pub fn clean_url(url: &str) -> String {
    clean_single_line(url, TextPlace::Url)
}

/// Clean one line of a diff for display.
pub fn clean_diff_line(line: &str) -> String {
    clean_single_line(line, TextPlace::Diff)
}

/// Clean the label of a tool call for single-line display.
pub fn clean_tool_call_label(call: &ToolCall) -> String {
    clean_single_line(call.label(), TextPlace::for_tool_call_title(&call.kind))
}

/// Format a turn error note with safe agent text.
pub fn format_turn_error(error: &TurnError) -> String {
    format!(
        "Error {}: {}",
        error.code,
        clean_single_line(&error.message, TextPlace::Plain)
    )
}

/// A link prepared for terminal display and optional OSC 8 hyperlink emission.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SafeLink {
    /// The visible text: `<text> (<target>)`, or `<target>` when equal or text is empty.
    pub display: String,
    /// The validated hyperlink target when permitted, or `None` for plain text only.
    pub hyperlink: Option<String>,
}

/// Whether `target` is permitted as a terminal hyperlink (OSC 8).
///
/// Permits only `http`, `https` and `file` schemes (case-insensitive), and
/// rejects any target containing a control character, an invisible character
/// or whitespace.
pub fn is_safe_hyperlink_target(target: &str) -> bool {
    if target.is_empty()
        || target
            .chars()
            .any(|c| c.is_control() || is_invisible(c) || c.is_whitespace())
    {
        return false;
    }
    let Some((scheme, rest)) = target.split_once(':') else {
        return false;
    };
    !rest.is_empty()
        && (scheme.eq_ignore_ascii_case("http")
            || scheme.eq_ignore_ascii_case("https")
            || scheme.eq_ignore_ascii_case("file"))
}

/// Format a Markdown or agent link with its target visible and validated.
pub fn format_link(text: &str, target: &str) -> SafeLink {
    let clean_text = clean_single_line(text, TextPlace::Plain);
    let clean_target = clean_single_line(target, TextPlace::Url);
    let display = if clean_text.is_empty() || clean_text == clean_target {
        clean_target
    } else {
        format!("{clean_text} ({clean_target})")
    };
    let hyperlink = is_safe_hyperlink_target(target).then(|| target.to_owned());
    SafeLink { display, hyperlink }
}

/// Format a Markdown image as a link using its alternative text as the link text.
pub fn format_markdown_image(alt: &str, target: &str) -> SafeLink {
    format_link(alt, target)
}

/// Clean raw HTML from Markdown so it shows literally as source text.
pub fn clean_raw_html(html: &str) -> String {
    clean_multiline(html, TextPlace::Plain)
}

struct CleanConfig {
    place: TextPlace,
    single_line: bool,
    expand_tabs: bool,
    limit_lines: bool,
    ascii: bool,
}

fn clean_text(text: &str, config: CleanConfig) -> String {
    let mut writer = LineWriter {
        out: String::with_capacity(text.len().min(MAX_DISPLAY_LINE_CHARS)),
        emitted: 0,
        omitted: 0,
        column: 0,
        prev_was_zwj: false,
        limit_lines: config.limit_lines,
        ascii: config.ascii,
    };
    let invisible_mode = config.place.invisible_mode();

    for c in text.chars() {
        match c {
            // `\r\n` shares one line end (`\n`); any other `\r` is removed.
            '\r' => {}
            '\n' => {
                if config.single_line {
                    writer.push_char(' ', 1);
                } else {
                    writer.finish_line();
                    writer.out.push('\n');
                }
            }
            '\t' => {
                if config.expand_tabs {
                    let spaces = TAB_STOP - (writer.column % TAB_STOP);
                    for _ in 0..spaces {
                        writer.push_char(' ', 1);
                    }
                } else {
                    writer.push_char('\t', 1);
                }
            }
            c if is_replaced_control(c) => writer.push_char('\u{FFFD}', 1),
            c if is_invisible(c) => match invisible_mode {
                InvisibleMode::Reveal => {
                    let code = format!("<U+{:04X}>", c as u32);
                    for ch in code.chars() {
                        writer.push_char(ch, 1);
                    }
                }
                InvisibleMode::Remove => {
                    if is_joiner(c) {
                        writer.push_char(c, 0);
                        writer.prev_was_zwj = c == '\u{200D}';
                    }
                }
            },
            c => {
                let width = if writer.prev_was_zwj {
                    0
                } else {
                    c.width().unwrap_or(1)
                };
                writer.push_char(c, width);
            }
        }
    }

    writer.finish_line();
    writer.out
}

struct LineWriter {
    out: String,
    emitted: usize,
    omitted: usize,
    column: usize,
    prev_was_zwj: bool,
    limit_lines: bool,
    ascii: bool,
}

impl LineWriter {
    fn push_char(&mut self, c: char, width: usize) {
        self.prev_was_zwj = false;
        self.column += width;
        if self.limit_lines && self.emitted >= MAX_DISPLAY_LINE_CHARS {
            self.omitted += 1;
        } else {
            self.out.push(c);
            self.emitted += 1;
        }
    }

    fn finish_line(&mut self) {
        if self.omitted > 0 {
            let ellipsis = if self.ascii { "..." } else { "\u{2026}" };
            let _ = write!(self.out, "{ellipsis} +{} characters", self.omitted);
        }
        self.emitted = 0;
        self.omitted = 0;
        self.column = 0;
        self.prev_was_zwj = false;
    }
}
