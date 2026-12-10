//! Semantic row and span types of the transcript view.

use crate::icons::IconForm;
use crate::safety::{DisplayOptions, TerminalColor};

/// Background role of a transcript row.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RowBg {
    #[default]
    None,
    /// `user_background` on each row of a user message, from column 1 to the
    /// column before the last.
    User,
    /// `thought_background` on the card of a thought: as wide as its widest
    /// row, and one cell before and after it.
    Thought,
    /// `code_background` on each code row of a code block.
    Code,
    /// `diff_added_background` on an added line of a diff.
    DiffAdded,
    /// `diff_removed_background` on a removed line of a diff.
    DiffRemoved,
}

/// A half row of a user message: the half of a row of the plane.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HalfRow {
    /// The row above the message, drawn as `▄`: the lower half of a row.
    Lower,
    /// The row below the message, drawn as `▀`: the upper half of a row.
    Upper,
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
    /// The agent icon (`avatar`).
    Avatar,
    /// A gutter icon that has no role of its own (`gutter`).
    Gutter,
    /// The words of a tool row (`tool_text`).
    ToolText,
    /// A row that waits for the user (`attention`).
    Attention,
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
    /// The text of an added line of a diff.
    DiffAdded,
    /// The text of a removed line of a diff.
    DiffRemoved,
    /// The text of a diff line without a change.
    DiffContext,
}

/// The word background of a changed word in a changed line of a diff.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WordBg {
    #[default]
    None,
    /// `diff_added_word_background`.
    Added,
    /// `diff_removed_word_background`.
    Removed,
}

/// The identifier of a hyperlink target. The same target has the same
/// identifier, and `0` is not an identifier.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LinkId(std::num::NonZeroU32);

impl LinkId {
    /// The number of the link, for the `id` of an OSC 8 sequence.
    pub fn number(self) -> u32 {
        self.0.get()
    }

    /// The identifier of `target`. A target that the content safety did not
    /// permit must not come here.
    pub fn of(target: &str) -> LinkId {
        let mut targets = TARGETS.lock().unwrap_or_else(|error| error.into_inner());
        let index = targets
            .iter()
            .position(|known| known == target)
            .unwrap_or_else(|| {
                targets.push(target.to_owned());
                targets.len() - 1
            });
        let number = u32::try_from(index + 1).unwrap_or(u32::MAX);
        LinkId(std::num::NonZeroU32::new(number).expect("the number is not 0"))
    }

    /// The address of the link.
    pub fn target(self) -> String {
        let targets = TARGETS.lock().unwrap_or_else(|error| error.into_inner());
        targets
            .get(self.0.get() as usize - 1)
            .cloned()
            .unwrap_or_default()
    }
}

/// The targets of the links that the transcript showed in this run.
static TARGETS: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());

/// Inline style attributes of one span.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SpanStyle {
    pub role: SpanRole,
    /// Inline code background (`code_background`).
    pub code_bg: bool,
    pub bold: bool,
    /// The text has less weight: it takes the role `text_dim`.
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
    /// The background of a changed word of a diff.
    pub word_bg: WordBg,
    /// The hyperlink of the span, when the content safety permits its target.
    pub link: Option<LinkId>,
    /// The span is not content: a border, a status mark, a line number or a
    /// fold mark. The copy of a selection leaves it out.
    pub chrome: bool,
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
            word_bg: WordBg::None,
            link: None,
            chrome: false,
        }
    }

    /// The style of text of less weight: the role `text_dim` gives its look.
    pub const fn dim() -> Self {
        SpanStyle {
            role: SpanRole::TextDim,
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
            word_bg: WordBg::None,
            link: None,
            chrome: false,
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

    /// The style of a span that is not content.
    pub const fn as_chrome(mut self) -> Self {
        self.chrome = true;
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
    /// The row continues the row before it: `lott` wrapped one line.
    pub wrapped: bool,
    /// The count of the spaces that the wrap took between two words. The copy
    /// of the two rows has them again. A wrap inside a word or a code line
    /// takes none.
    pub wrapped_spaces: usize,
    /// The index of the timeline item that owns the row.
    pub item: Option<usize>,
    /// The row is the mark `↓ N new`.
    pub new_mark: bool,
    /// The icon in column 1 of the row. Only the first row of an item has it.
    pub gutter: Option<TranscriptSpan>,
    /// The fact that ends at the right edge: a time, a status.
    pub fact: Vec<TranscriptSpan>,
    /// The row has no gutter and no text column: it starts in column 0. Only
    /// the hint of an empty session uses it.
    pub bare: bool,
    /// The width of the text that the plane of the row covers. `0`: the
    /// width of the text of the row. A card covers the widest of its rows.
    pub plane_width: usize,
    /// The bar in column 0 of the row, such as the bar of a row that waits for the user.
    pub bar: Option<TranscriptSpan>,
    /// The row is a run row.
    pub run: bool,
    /// The row is a half row of a user message. It has no span.
    pub half: Option<HalfRow>,
    /// The row is a row of the body of a tool call.
    pub body: bool,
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
            wrapped: false,
            wrapped_spaces: 0,
            item: None,
            new_mark: false,
            gutter: None,
            fact: Vec::new(),
            bare: false,
            plane_width: 0,
            bar: None,
            run: false,
            half: None,
            body: false,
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
    /// Width of the text column after applying `ui.max_width`.
    pub text_width: usize,
}

/// Settings that govern how transcript items render.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct RenderOptions {
    pub width: usize,
    pub ascii: bool,
    /// The form of the icons. `ascii` is true when it is `Ascii`.
    pub icons: IconForm,
    /// A user message shows the time of its send at the right edge.
    pub show_time: bool,
    /// The offset of the local time from UTC, in seconds.
    pub utc_offset: i32,
    pub syntax_highlight: bool,
    /// `transcript.diff_lines`. The diff lines of a failed tool call in compact detail.
    pub diff_lines: usize,
    /// `transcript.tool_output_lines`. The output lines of a tool call in compact detail.
    pub tool_output_lines: usize,
    /// `transcript.failed_output_lines`. The output lines of a failed tool call.
    pub failed_output_lines: usize,
    /// `shell.output_lines`. The output lines of a `!` command in compact detail.
    pub shell_output_lines: usize,
    /// The key of `diff.review`, which the row under a cut diff names.
    pub review_key: Option<crate::Key>,
    /// The step of the spinner of an in-progress tool call. `None`: no motion.
    pub spinner: Option<usize>,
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
