//! Semantic row and span types of the transcript view.

use crate::safety::{DisplayOptions, TerminalColor};

/// Background role of a transcript row.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RowBg {
    #[default]
    None,
    /// `user_background` on each row of a user message.
    User,
    /// `code_background` on each code row of a code block.
    Code,
}

/// Semantic colour role of a span, matching the role table of `themes`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SpanRole {
    #[default]
    Text,
    TextDim,
    Accent,
    User,
    Agent,
    Thought,
    Success,
    Warning,
    Error,
    Info,
    Border,
    Link,
    SyntaxKeyword,
    SyntaxString,
    SyntaxComment,
    SyntaxNumber,
    SyntaxType,
    SyntaxFunction,
    SyntaxConstant,
    SyntaxOperator,
    SyntaxPunctuation,
    /// A shell command of the user and its mark (`shell`).
    Shell,
}

/// Inline style attributes of one span.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SpanStyle {
    pub role: SpanRole,
    /// Inline code background (`code_background`).
    pub code_bg: bool,
    pub bold: bool,
    pub dim: bool,
    pub italic: bool,
    pub underline: bool,
    pub strike: bool,
    /// Colours of command output. They override the colour of the role.
    pub fg: Option<TerminalColor>,
    pub bg: Option<TerminalColor>,
    pub reverse: bool,
    /// The span is the spinner of a command that runs. The terminal layer
    /// draws the frame of the time in place of its text.
    pub spinner: bool,
}

impl SpanStyle {
    pub const fn role(role: SpanRole) -> Self {
        SpanStyle {
            role,
            code_bg: false,
            bold: false,
            dim: false,
            italic: false,
            underline: false,
            strike: false,
            fg: None,
            bg: None,
            reverse: false,
            spinner: false,
        }
    }

    pub const fn dim() -> Self {
        SpanStyle {
            role: SpanRole::TextDim,
            code_bg: false,
            bold: false,
            dim: true,
            italic: false,
            underline: false,
            strike: false,
            fg: None,
            bg: None,
            reverse: false,
            spinner: false,
        }
    }

    pub const fn with_bold(mut self) -> Self {
        self.bold = true;
        self
    }

    pub const fn with_dim(mut self) -> Self {
        self.dim = true;
        self
    }

    pub const fn with_italic(mut self) -> Self {
        self.italic = true;
        self
    }
}

/// One styled run of text on a transcript row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TranscriptSpan {
    pub text: String,
    pub style: SpanStyle,
}

impl TranscriptSpan {
    pub fn new(text: impl Into<String>, style: SpanStyle) -> Self {
        TranscriptSpan {
            text: text.into(),
            style,
        }
    }

    pub fn plain(text: impl Into<String>) -> Self {
        TranscriptSpan::new(text, SpanStyle::default())
    }
}

/// One visual row of the transcript, already wrapped to the text width.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TranscriptRow {
    pub spans: Vec<TranscriptSpan>,
    pub bg: RowBg,
    /// True when the item belongs to a refused v1 turn that the agent dropped.
    pub dimmed: bool,
    /// Character offset within the owning item where this visual row begins.
    pub(crate) source_offset: usize,
}

impl TranscriptRow {
    pub fn empty() -> Self {
        TranscriptRow::default()
    }

    pub fn from_spans(spans: Vec<TranscriptSpan>, bg: RowBg, source_offset: usize) -> Self {
        TranscriptRow {
            spans,
            bg,
            dimmed: false,
            source_offset,
        }
    }

    /// Concatenated text of all spans on this row.
    pub fn plain_text(&self) -> String {
        let mut out = String::new();
        for span in &self.spans {
            out.push_str(&span.text);
        }
        out
    }
}

/// The visible rows of the transcript region for one frame.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TranscriptFrame {
    /// Up to `height` rows ready to draw in the transcript region.
    pub rows: Vec<TranscriptRow>,
    /// Effective text width after applying `ui.max_width`.
    pub text_width: usize,
}

/// Settings that govern how transcript items render.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct RenderOptions {
    pub width: usize,
    pub ascii: bool,
    pub syntax_highlight: bool,
    /// The lines of command output that compact detail shows.
    pub tool_output_lines: usize,
}

impl RenderOptions {
    pub fn display(self) -> DisplayOptions {
        if self.ascii {
            DisplayOptions::ascii()
        } else {
            DisplayOptions::unicode()
        }
    }
}
