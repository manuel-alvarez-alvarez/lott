//! Rendering of timeline items and non-text content blocks.

use std::collections::HashMap;
use std::path::Path;
use std::time::{Duration, Instant};

use crate::icons::Icon;
use crate::model::{
    AnchorPosition, ChildSummary, Compaction, CompactionStatus, ContentBlock, DROPPED_LINE, Item,
    Message, MessageKind, Note, NoteKind, Notice, ResourceBody, Session, SessionId, SessionMark,
    SessionMessage, Severity, ShellCommand, Terminal, TerminalId, ToolCall, ToolCallId,
    ToolContent, ToolKind,
};
use crate::safety::{
    DisplayOptions, TextPlace, clean_multiline_with, clean_single_line_with,
    is_safe_hyperlink_target, truncate_to_width_ellipsis,
};
use crate::settings::{Detail, Thoughts};
use crate::spinner_glyph;

use super::markdown::render_markdown;
use super::style::{
    HalfRow, LinkId, RenderOptions, RowBg, SpanRole, SpanStyle, TranscriptRow, TranscriptSpan,
    WordBg,
};
use super::syntax::{Language, highlight_code};
use super::tool::{ExploreRole, render_tool_call};
use super::wrap::{wrap_code_line, wrap_words, wrap_words_prefixed};
use crate::safety::{StyledSpan, TerminalStyle};

/// Format a byte count with binary units: `512 B`, `2.0 KiB`, `4.5 MiB`.
pub fn format_binary_size(bytes: u64) -> String {
    const KIB: f64 = 1024.0;
    const MIB: f64 = 1024.0 * 1024.0;
    const GIB: f64 = 1024.0 * 1024.0 * 1024.0;
    if bytes < 1024 {
        format!("{bytes} B")
    } else if (bytes as f64) < MIB {
        format!("{:.1} KiB", (bytes as f64) / KIB)
    } else if (bytes as f64) < GIB {
        format!("{:.1} MiB", (bytes as f64) / MIB)
    } else {
        format!("{:.1} GiB", (bytes as f64) / GIB)
    }
}

/// Per-item rendering inputs: the frame, the view of the item and its place in a group.
#[derive(Clone, Copy)]
pub(crate) struct ItemContext<'a> {
    /// The session of the item: the timeline of an Explored row, and its requests.
    pub session: &'a Session,
    pub session_cwd: Option<&'a Path>,
    pub terminals: &'a HashMap<TerminalId, Terminal>,
    /// The title of a child session.
    pub child_title: &'a dyn Fn(&SessionId) -> Option<String>,
    /// What the Subagent item of each child session of the session shows.
    pub children: &'a HashMap<SessionId, ChildSummary>,
    /// The label of a session message: the names of the sender and the
    /// recipient that are not the session of the timeline.
    pub message_label: &'a dyn Fn(&SessionMessage) -> String,
    pub thoughts: Thoughts,
    pub detail: Detail,
    /// The place of a tool call in its run.
    pub role: ExploreRole,
    /// The tool call whose diff the band shows. Its rows show no diff line.
    pub band_diff: Option<&'a ToolCallId>,
    /// The time of the frame. A row that works shows the time since its start.
    pub now: Option<Instant>,
    /// The item is a thought that still streams.
    pub thought_streams: bool,
    /// The agent dropped the item from its context.
    pub dimmed: bool,
    pub spinner_step: Option<usize>,
    /// The position of the fork fact of the item. The viewer sets it.
    pub fork: Option<AnchorPosition>,
    pub options: RenderOptions,
}

/// Render one timeline item into wrapped `TranscriptRow`s.
///
/// An empty returned vector means the item shows no row (e.g. a hidden thought).
pub(crate) fn render_item(item: &Item, ctx: ItemContext<'_>) -> Vec<TranscriptRow> {
    let mut rows = match item {
        Item::Message(msg) => match msg.kind {
            MessageKind::User => render_user_message(msg, ctx.session_cwd, ctx.detail, ctx.options),
            MessageKind::Agent => render_rich_message(
                &msg.content,
                SpanStyle::role(SpanRole::Agent),
                ctx.detail,
                ctx.options,
            ),
            MessageKind::Thought => render_thought(
                msg,
                ctx.thoughts,
                ctx.detail,
                ctx.thought_streams,
                ctx.now,
                ctx.options,
            ),
        },
        Item::Note(note) => render_note(note, ctx.options),
        Item::Notice(notice) => render_notice(notice, ctx.options),
        Item::Compaction(compaction) => {
            render_compaction(compaction, ctx.detail, ctx.spinner_step, ctx.options)
        }
        Item::ToolCall(call) => render_tool_call(call, ctx, ctx.detail, ctx.role, ctx.options),
        Item::ShellCommand(command) => render_shell_command(command, ctx.detail, ctx.options),
        Item::Subagent(child) => render_subagent(ctx.children.get(child), ctx),
        Item::SessionMessage(message) => render_session_message(message, ctx),
    };
    if ctx.dimmed {
        for row in &mut rows {
            row.dimmed = true;
        }
    }
    if let Some(first) = rows.first_mut() {
        first.gutter = item_gutter(item, ctx);
        if let Item::Message(msg) = item
            && msg.kind == MessageKind::User
        {
            first.fact = time_fact(msg, ctx.options);
        }
    }
    if let Item::Message(msg) = item
        && msg.kind == MessageKind::User
        && !rows.is_empty()
    {
        rows.insert(0, half_row(HalfRow::Lower));
        rows.push(half_row(HalfRow::Upper));
    }
    if let Some(position) = ctx.fork
        && !rows.is_empty()
        && !matches!(ctx.role, ExploreRole::Lead { open: false, .. })
    {
        let at = rows
            .iter()
            .rposition(|row| row.half.is_none())
            .map_or(rows.len(), |last| last + 1);
        rows.insert(at, fork_fact_row(position, ctx.options));
    }
    rows
}

/// The row of the fork fact: `<icon> fork after` or `<icon> fork before`, dim.
fn fork_fact_row(position: AnchorPosition, options: RenderOptions) -> TranscriptRow {
    let side = match position {
        AnchorPosition::Before => "before",
        _ => "after",
    };
    let text = format!("{} fork {side}", Icon::Fork.glyph(options.icons));
    let mut row = TranscriptRow::from_spans(
        vec![TranscriptSpan::new(
            text,
            SpanStyle::role(SpanRole::TextDim),
        )],
        RowBg::None,
        usize::MAX - 1,
    );
    row.body = false;
    row
}

/// A half row above or below a user message.
///
/// The offset keeps the order of the rows of the item: the upper half row
/// is after each row of the text, so that an anchor never skips to it.
fn half_row(half: HalfRow) -> TranscriptRow {
    TranscriptRow {
        half: Some(half),
        source_offset: match half {
            HalfRow::Lower => 0,
            HalfRow::Upper => usize::MAX,
        },
        ..TranscriptRow::empty()
    }
}

/// The icon in column 1 of the first row of an item. `None`: the gutter is
/// empty and the rows start in column 4.
fn item_gutter(item: &Item, ctx: ItemContext<'_>) -> Option<TranscriptSpan> {
    let options = ctx.options;
    match item {
        Item::Message(msg) => Some(match msg.kind {
            MessageKind::User => gutter_icon(Icon::User, SpanRole::User, options),
            MessageKind::Agent => gutter_icon(Icon::Agent, SpanRole::Avatar, options),
            MessageKind::Thought => gutter_icon(Icon::Thought, SpanRole::Thought, options),
        }),
        Item::Note(note) => Some(match note.kind {
            NoteKind::Question => gutter_icon(Icon::Question, SpanRole::TextDim, options),
            NoteKind::Information | NoteKind::Summary => mark_span(Mark::Information, options),
            NoteKind::Warning => mark_span(Mark::Warning, options),
            NoteKind::Error => mark_span(Mark::Error, options),
        }),
        Item::Notice(notice) => Some(mark_span(
            match notice.severity {
                Severity::Info | Severity::Unknown(_) => Mark::Information,
                Severity::Warning => Mark::Warning,
                Severity::Error => Mark::Error,
            },
            options,
        )),
        Item::ToolCall(call) if call.kind == ToolKind::Think && !ctx.role.in_run() => {
            Some(gutter_icon(Icon::Thought, SpanRole::Thought, options))
        }
        Item::ToolCall(call) => match ctx.role {
            ExploreRole::Lead { open: true, .. } => {
                Some(gutter_icon(Icon::Open, SpanRole::Accent, options))
            }
            ExploreRole::Lead {
                open: false,
                run: true,
                ..
            } => Some(gutter_icon(Icon::Folded, SpanRole::Gutter, options)),
            ExploreRole::Lead { open: false, .. } => {
                Some(gutter_icon(Icon::EXPLORED, SpanRole::Gutter, options))
            }
            ExploreRole::Member { .. } => None,
            ExploreRole::Outside => Some(gutter_icon(
                Icon::of_kind(&call.kind),
                SpanRole::Gutter,
                options,
            )),
        },
        Item::Subagent(_) => Some(gutter_icon(Icon::Subagent, SpanRole::Gutter, options)),
        Item::Compaction(_) | Item::ShellCommand(_) | Item::SessionMessage(_) => None,
    }
}

/// An icon of the gutter, with the role of its row.
pub(super) fn gutter_icon(icon: Icon, role: SpanRole, options: RenderOptions) -> TranscriptSpan {
    TranscriptSpan::new(icon.glyph(options.icons), SpanStyle::role(role))
}

/// The kind of a note or of a notice, for its mark.
#[derive(Clone, Copy)]
enum Mark {
    Information,
    Warning,
    Error,
}

/// The mark of a note or of a notice, with the role of its kind.
fn mark_span(mark: Mark, options: RenderOptions) -> TranscriptSpan {
    let (text, role) = match mark {
        Mark::Information => (if options.ascii { "-" } else { "·" }, SpanRole::Info),
        Mark::Warning => ("!", SpanRole::Warning),
        Mark::Error => (if options.ascii { "x" } else { "✗" }, SpanRole::Error),
    };
    TranscriptSpan::new(text, SpanStyle::role(role))
}

/// The time of the send of a user message as `HH:MM`, at the right edge.
fn time_fact(msg: &Message, options: RenderOptions) -> Vec<TranscriptSpan> {
    let Some(sent) = msg.sent_at.filter(|_| options.show_time) else {
        return Vec::new();
    };
    let seconds = sent
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| i64::try_from(elapsed.as_secs()).unwrap_or(0));
    let local = (seconds + i64::from(options.utc_offset)).rem_euclid(86_400);
    vec![TranscriptSpan::new(
        format!("{:02}:{:02}", local / 3600, local % 3600 / 60),
        SpanStyle::role(SpanRole::TextDim),
    )]
}

/// Whether `item` shows at least one row under `thoughts_mode` and `detail`.
/// A tool call of a folded run row counts: its run row shows.
pub(crate) fn item_shows_row(item: &Item, thoughts_mode: Thoughts, detail: Detail) -> bool {
    match item {
        Item::Message(msg) if msg.kind == MessageKind::Thought => thoughts_mode != Thoughts::Hidden,
        // A `think` tool call shows as a thought, and in quiet detail in a run row.
        Item::ToolCall(call) if call.kind == ToolKind::Think => {
            detail == Detail::Quiet || thoughts_mode != Thoughts::Hidden
        }
        Item::Message(_)
        | Item::Note(_)
        | Item::Notice(_)
        | Item::Compaction(_)
        | Item::ToolCall(_)
        | Item::ShellCommand(_)
        | Item::Subagent(_)
        | Item::SessionMessage(_) => true,
    }
}

pub(super) enum Segment<'a> {
    Text(String),
    Block(&'a ContentBlock),
}

/// Join adjacent `ContentBlock::Text` blocks with no separator, keeping each
/// non-text block at its position between text runs.
pub(super) fn group_blocks(blocks: &[ContentBlock]) -> Vec<Segment<'_>> {
    let mut segments = Vec::new();
    let mut current_text = String::new();
    let mut has_text = false;

    for block in blocks {
        match block {
            ContentBlock::Text(text) => {
                current_text.push_str(text);
                has_text = true;
            }
            other => {
                if has_text {
                    segments.push(Segment::Text(std::mem::take(&mut current_text)));
                    has_text = false;
                }
                segments.push(Segment::Block(other));
            }
        }
    }
    if has_text {
        segments.push(Segment::Text(current_text));
    }
    segments
}

/// Render a user message: plain text (never Markdown), `user_background` on
/// the text of each row, and user attachment chips (`@<path>`, `[Image #N]`).
fn render_user_message(
    msg: &Message,
    session_cwd: Option<&Path>,
    detail: Detail,
    options: RenderOptions,
) -> Vec<TranscriptRow> {
    if options.width == 0 {
        return Vec::new();
    }
    let display = options.display();
    let user_style = SpanStyle::role(SpanRole::User);

    let segments = group_blocks(&msg.content);
    let mut logical_lines: Vec<Vec<TranscriptSpan>> = Vec::new();
    let mut image_counter = 0usize;

    for segment in segments {
        match segment {
            Segment::Text(text) => {
                let clean = clean_multiline_with(&text, TextPlace::Plain, display);
                for line in clean.split('\n') {
                    logical_lines.push(vec![TranscriptSpan::new(line, user_style)]);
                }
            }
            Segment::Block(block) => match block {
                ContentBlock::Image { .. } => {
                    image_counter += 1;
                    logical_lines.push(vec![TranscriptSpan::new(
                        format!("[Image #{image_counter}]"),
                        user_style,
                    )]);
                }
                // A file shows as a chip. An embedded file with text opens to
                // its text in full detail.
                ContentBlock::ResourceLink { uri, .. } | ContentBlock::Resource { uri, .. }
                    if is_file_uri(uri)
                        && (detail != Detail::Full
                            || !matches!(
                                block,
                                ContentBlock::Resource {
                                    body: ResourceBody::Text(_),
                                    ..
                                }
                            )) =>
                {
                    let chip = format_file_chip(uri, session_cwd, display);
                    logical_lines.push(vec![TranscriptSpan::new(chip, user_style)]);
                }
                other => {
                    // An embedded text resource opens in full detail.
                    for row in render_non_text_block(other, detail, options, 0).0 {
                        let spans = row
                            .spans
                            .into_iter()
                            .map(|mut s| {
                                if s.style.role == SpanRole::Text {
                                    s.style = user_style;
                                }
                                s
                            })
                            .collect();
                        logical_lines.push(spans);
                    }
                }
            },
        }
    }

    if logical_lines.is_empty() {
        logical_lines.push(vec![TranscriptSpan::new("", user_style)]);
    }
    // A prompt that the agent did not take (v2) shows the mark and its cause.
    if let Some(cause) = &msg.not_sent {
        let mark = clean_multiline_with(&format!("not sent: {cause}"), TextPlace::Plain, display);
        logical_lines.push(vec![TranscriptSpan::new(
            mark.replace('\n', " "),
            SpanStyle::role(SpanRole::Warning),
        )]);
    }

    // The time of the send is at the right edge of the first row. The first
    // line leaves room for it and for the gap, so that no text is lost.
    let time_room = time_fact(msg, options)
        .iter()
        .map(|span| crate::safety::display_width(&span.text))
        .sum::<usize>();
    let time_room = if time_room > 0 { time_room + 2 } else { 0 };
    let mut out = Vec::new();
    let mut cursor = 0usize;
    for (index, line_spans) in logical_lines.into_iter().enumerate() {
        let width = if index == 0 {
            options.width.saturating_sub(time_room).max(1)
        } else {
            options.width
        };
        let (rows, next) =
            wrap_words_prefixed(&line_spans, width, &[], &[], RowBg::User, cursor, true);
        cursor = next + 1;
        out.extend(rows);
    }
    out
}

/// First-line sticky prompt row for `msg`: the user icon, and the first line, dim, cut with `…`.
pub(crate) fn render_sticky_prompt(msg: &Message, options: RenderOptions) -> TranscriptRow {
    let display = options.display();
    let mut first_line = String::new();
    let mut image_count = 0usize;
    for segment in group_blocks(&msg.content) {
        match segment {
            Segment::Text(text) => {
                let clean = clean_multiline_with(&text, TextPlace::Plain, display);
                if let Some(line) = clean.split('\n').find(|l| !l.is_empty()) {
                    first_line = line.to_owned();
                    break;
                }
            }
            Segment::Block(ContentBlock::Image { .. }) => {
                image_count += 1;
                if first_line.is_empty() {
                    first_line = format!("[Image #{image_count}]");
                    break;
                }
            }
            Segment::Block(ContentBlock::ResourceLink { uri, .. })
            | Segment::Block(ContentBlock::Resource { uri, .. })
                if is_file_uri(uri) =>
            {
                if first_line.is_empty() {
                    first_line = format_file_chip(uri, None, display);
                    break;
                }
            }
            Segment::Block(_) => {}
        }
    }
    let cut = truncate_to_width_ellipsis(&first_line, options.width, display);
    let mut row = TranscriptRow::from_spans(
        vec![TranscriptSpan::new(cut, SpanStyle::dim())],
        RowBg::User,
        0,
    );
    row.gutter = Some(gutter_icon(Icon::User, SpanRole::User, options));
    row
}

pub(super) fn is_file_uri(uri: &str) -> bool {
    uri.len() >= 5 && uri[..5].eq_ignore_ascii_case("file:")
}

/// Decode a `file:` URI into a display `@<path>` chip without touching the disk.
pub(super) fn format_file_chip(
    uri: &str,
    session_cwd: Option<&Path>,
    display: DisplayOptions,
) -> String {
    let after_scheme = &uri[5..];
    let raw_path = if let Some(after_slashes) = after_scheme.strip_prefix("//") {
        if let Some(local) = after_slashes.strip_prefix("localhost/") {
            format!("/{local}")
        } else if after_slashes.starts_with('/') {
            after_slashes.to_owned()
        } else if let Some(slash) = after_slashes.find('/') {
            after_slashes[slash..].to_owned()
        } else {
            after_slashes.to_owned()
        }
    } else {
        after_scheme.to_owned()
    };

    let decoded = percent_decode(&raw_path);
    let shown_path = match session_cwd
        .and_then(|cwd| Path::new(&decoded).strip_prefix(cwd).ok())
        .filter(|rel| !rel.as_os_str().is_empty())
    {
        Some(rel) => rel.to_string_lossy().into_owned(),
        None => decoded,
    };
    let clean = clean_single_line_with(&shown_path, TextPlace::Path, display);
    format!("@{clean}")
}

fn percent_decode(input: &str) -> String {
    if !input.contains('%') {
        return input.to_owned();
    }
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let (Some(hi), Some(lo)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2]))
        {
            out.push((hi << 4) | lo);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

fn render_rich_message(
    blocks: &[ContentBlock],
    base_style: SpanStyle,
    detail: Detail,
    options: RenderOptions,
) -> Vec<TranscriptRow> {
    let (mut out, _) = render_rich_message_at(blocks, base_style, detail, options, 0);
    if out.is_empty() {
        out.push(TranscriptRow::from_spans(Vec::new(), RowBg::None, 0));
    }
    out
}

fn render_rich_message_at(
    blocks: &[ContentBlock],
    base_style: SpanStyle,
    detail: Detail,
    options: RenderOptions,
    base_offset: usize,
) -> (Vec<TranscriptRow>, usize) {
    let mut out = Vec::new();
    let mut cursor = base_offset;
    for segment in group_blocks(blocks) {
        match segment {
            Segment::Text(text) => {
                let (rows, next) = render_markdown(&text, base_style, options, cursor);
                cursor = next;
                out.extend(rows);
            }
            Segment::Block(block) => {
                let (rows, next) = render_non_text_block(block, detail, options, cursor);
                cursor = next;
                out.extend(rows);
            }
        }
    }
    (out, cursor)
}

pub(super) fn render_non_text_block(
    block: &ContentBlock,
    detail: Detail,
    options: RenderOptions,
    base_offset: usize,
) -> (Vec<TranscriptRow>, usize) {
    let display = options.display();
    match block {
        ContentBlock::Text(_) => (Vec::new(), base_offset),
        ContentBlock::Image {
            mime_type, size, ..
        } => media_label(Icon::Image, "Image", mime_type, *size, options, base_offset),
        ContentBlock::Audio {
            mime_type, size, ..
        } => media_label(Icon::Audio, "Audio", mime_type, *size, options, base_offset),
        ContentBlock::ResourceLink {
            name,
            title,
            description,
            uri,
            size,
            ..
        } => {
            let shown = title
                .as_deref()
                .filter(|title| !title.is_empty())
                .unwrap_or(name);
            let mut text = format!(
                "{} {}",
                Icon::ResourceLink.glyph(options.icons),
                clean_single_line_with(shown, TextPlace::Plain, display)
            );
            if let Some(size) = size {
                text.push_str(&format!(" · {}", format_binary_size(*size)));
            }
            let mut style = SpanStyle::role(SpanRole::Link);
            style.underline = true;
            if is_safe_hyperlink_target(uri) {
                style.link = Some(LinkId::of(uri));
            }
            let (mut rows, mut cursor) = wrap_words(
                &[TranscriptSpan::new(text, style)],
                options.width,
                RowBg::None,
                base_offset,
            );
            // The full detail also shows the URI and the description.
            if detail == Detail::Full {
                let mut lines = vec![clean_single_line_with(uri, TextPlace::Url, display)];
                if let Some(description) = description.as_deref().filter(|d| !d.is_empty()) {
                    lines.extend(
                        clean_multiline_with(description, TextPlace::Plain, display)
                            .split('\n')
                            .map(str::to_owned),
                    );
                }
                for line in lines {
                    let (more, next) = wrap_words(
                        &[TranscriptSpan::new(line, SpanStyle::dim())],
                        options.width,
                        RowBg::None,
                        cursor + 1,
                    );
                    rows.extend(more);
                    cursor = next;
                }
            }
            (rows, cursor)
        }
        ContentBlock::Resource {
            uri,
            mime_type,
            body,
        } => {
            let clean_uri = clean_single_line_with(uri, TextPlace::Url, display);
            match body {
                ResourceBody::Blob { size } => {
                    let size_str = format_binary_size(*size);
                    let label = match mime_type.as_deref().filter(|m| !m.is_empty()) {
                        Some(mime) => {
                            let clean_mime =
                                clean_single_line_with(mime, TextPlace::Plain, display);
                            format!("[File: {clean_uri}, {clean_mime}, {size_str}]")
                        }
                        None => format!("[File: {clean_uri}, {size_str}]"),
                    };
                    wrap_words(
                        &[TranscriptSpan::plain(label)],
                        options.width,
                        RowBg::None,
                        base_offset,
                    )
                }
                ResourceBody::Text(text) => {
                    let line_count = text.lines().count();
                    let lines_word = if line_count == 1 {
                        "1 line".to_owned()
                    } else {
                        format!("{line_count} lines")
                    };
                    if detail != Detail::Full {
                        let arrow = Icon::Folded.glyph(options.icons);
                        let header = format!("{arrow} {clean_uri} ({lines_word})");
                        wrap_words(
                            &[TranscriptSpan::new(header, SpanStyle::dim())],
                            options.width,
                            RowBg::None,
                            base_offset,
                        )
                    } else {
                        let arrow = Icon::Open.glyph(options.icons);
                        let header = format!("{arrow} {clean_uri} ({lines_word})");
                        let (mut rows, mut cursor) = wrap_words(
                            &[TranscriptSpan::new(header, SpanStyle::dim())],
                            options.width,
                            RowBg::None,
                            base_offset,
                        );
                        let clean_code = clean_multiline_with(text, TextPlace::Plain, display);
                        let lang = if options.syntax_highlight {
                            Language::from_uri_or_path(uri)
                        } else {
                            None
                        };
                        let code_base = SpanStyle::role(SpanRole::Text);
                        for span_line in highlight_code(&clean_code, lang, code_base) {
                            let (code_rows, next) =
                                wrap_code_line(&span_line, options.width, cursor);
                            cursor = next + 1;
                            rows.extend(code_rows);
                        }
                        (rows, cursor)
                    }
                }
            }
        }
        ContentBlock::Unsupported { type_name } => {
            let clean_type = clean_single_line_with(type_name, TextPlace::Plain, display);
            let label = format!("[Unsupported content: {clean_type}]");
            wrap_words(
                &[TranscriptSpan::new(label, SpanStyle::dim())],
                options.width,
                RowBg::None,
                base_offset,
            )
        }
    }
}

/// The label of an image or an audio block: the icon, the word, the type and
/// the size.
fn media_label(
    icon: Icon,
    word: &str,
    mime_type: &str,
    size: u64,
    options: RenderOptions,
    base_offset: usize,
) -> (Vec<TranscriptRow>, usize) {
    let mime = clean_single_line_with(mime_type, TextPlace::Plain, options.display());
    let label = format!(
        "{} {word} · {mime} · {}",
        icon.glyph(options.icons),
        format_binary_size(size)
    );
    wrap_words(
        &[TranscriptSpan::plain(label)],
        options.width,
        RowBg::None,
        base_offset,
    )
}

fn render_thought(
    msg: &Message,
    thoughts_mode: Thoughts,
    detail: Detail,
    streaming: bool,
    now: Option<Instant>,
    options: RenderOptions,
) -> Vec<TranscriptRow> {
    if thoughts_mode == Thoughts::Hidden || options.width == 0 {
        return Vec::new();
    }
    if thoughts_mode == Thoughts::Shown || detail == Detail::Full {
        return thought_card(&msg.content, detail, options);
    }

    // Folded thought: one row `Thought 8s · <line>`, with the role `thought`.
    let display = options.display();
    let mut full_text = String::new();
    for block in &msg.content {
        if let ContentBlock::Text(t) = block {
            full_text.push_str(t);
        }
    }
    let clean = clean_multiline_with(&full_text, TextPlace::Plain, display);
    let chosen_line = if streaming {
        clean
            .split('\n')
            .rev()
            .find(|line| !line.trim().is_empty())
            .unwrap_or("")
    } else {
        clean
            .split('\n')
            .find(|line| !line.trim().is_empty())
            .unwrap_or("")
    };
    // The duration is in whole seconds. Under 1 second it does not show.
    let seconds = msg
        .thought_clock
        .elapsed(streaming.then_some(now).flatten())
        .filter(|elapsed| elapsed.as_secs() > 0)
        .map(crate::turn::format_elapsed);
    let word = if streaming { "Thinking" } else { "Thought" };
    vec![folded_thought_row(word, seconds, chosen_line, options)]
}

/// The card of a thought: the plane `thought_background` as wide as its
/// widest row. The role `thought` gives the colour and the styles.
fn thought_card(
    blocks: &[ContentBlock],
    detail: Detail,
    options: RenderOptions,
) -> Vec<TranscriptRow> {
    let mut rows = render_rich_message(blocks, SpanStyle::role(SpanRole::Thought), detail, options);
    let widest = rows
        .iter()
        .filter(|row| row.bg == RowBg::None)
        .map(|row| crate::safety::display_width(&row.plain_text()))
        .max()
        .unwrap_or(0);
    for row in rows.iter_mut().filter(|row| row.bg == RowBg::None) {
        row.bg = RowBg::Thought;
        row.plane_width = widest;
    }
    rows
}

/// The folded thought row: the word, the duration, ` · ` and one line cut
/// with `…`, in the role `thought`. With no line, ` · ` does not show.
fn folded_thought_row(
    word: &str,
    duration: Option<String>,
    line: &str,
    options: RenderOptions,
) -> TranscriptRow {
    let dot = if options.ascii { "-" } else { "·" };
    let mut text = word.to_owned();
    if let Some(duration) = duration {
        text.push(' ');
        text.push_str(&duration);
    }
    if !line.is_empty() {
        text.push_str(&format!(" {dot} {line}"));
    }
    let cut = truncate_to_width_ellipsis(&text, options.width, options.display());
    TranscriptRow::from_spans(
        vec![TranscriptSpan::new(cut, SpanStyle::role(SpanRole::Thought))],
        RowBg::None,
        0,
    )
}

/// A tool call of kind `think`, as a thought. Its first line is the title,
/// and its full text is the title and then the text content items. While it
/// is open it streams: `Thinking`, the time since its start and its newest
/// line. After it: `Thought`, its duration and the title.
pub(super) fn render_think_call(call: &ToolCall, ctx: ItemContext<'_>) -> Vec<TranscriptRow> {
    let options = ctx.options;
    if ctx.thoughts == Thoughts::Hidden || options.width == 0 {
        return Vec::new();
    }
    let mut blocks = vec![ContentBlock::Text(call.label().to_owned())];
    for item in &call.content {
        if let ToolContent::Content(ContentBlock::Text(text)) = item {
            blocks.push(ContentBlock::Text(format!("\n\n{text}")));
        }
    }
    if ctx.thoughts == Thoughts::Shown || ctx.detail == Detail::Full {
        return thought_card(&blocks, ctx.detail, options);
    }
    let text: String = blocks
        .iter()
        .filter_map(|block| match block {
            ContentBlock::Text(text) => Some(text.as_str()),
            _ => None,
        })
        .collect();
    let clean = clean_multiline_with(&text, TextPlace::Plain, options.display());
    let mut lines = clean.split('\n').filter(|line| !line.trim().is_empty());
    let whole = |duration: std::time::Duration| {
        (duration.as_secs() > 0).then(|| crate::turn::format_elapsed(duration))
    };
    let row = if call.status.is_open() {
        let elapsed = think_elapsed(call, ctx.now).and_then(whole);
        folded_thought_row(
            "Thinking",
            elapsed,
            lines.next_back().unwrap_or(""),
            options,
        )
    } else {
        let duration = call.duration().and_then(whole);
        folded_thought_row("Thought", duration, lines.next().unwrap_or(""), options)
    };
    vec![row]
}

/// The time that the row of an open `think` tool call shows: since its start,
/// with the waits for the user. A call from a replay has none. The cache of the
/// rows takes the time from here too.
pub(super) fn think_elapsed(call: &ToolCall, now: Option<Instant>) -> Option<Duration> {
    let start = call.timing.started.or(call.timing.first)?;
    let now = now.filter(|_| !call.timing.replayed)?;
    Some(now.saturating_duration_since(start))
}

fn render_note(note: &Note, options: RenderOptions) -> Vec<TranscriptRow> {
    if options.width == 0 {
        return Vec::new();
    }
    let display = options.display();
    let clean = clean_single_line_with(&note.text, TextPlace::Plain, display);
    // A note is the text of `lott`, and the turn end row has the ` · ` marks.
    let clean = crate::safety::ascii_form(&clean, options.ascii);
    // The mark is in the gutter. The text of an information note is dim.
    let text_style = match note.kind {
        NoteKind::Information | NoteKind::Summary | NoteKind::Question => SpanStyle::dim(),
        NoteKind::Warning => SpanStyle::role(SpanRole::Warning),
        NoteKind::Error => SpanStyle::role(SpanRole::Error),
    };
    // A question note is one row, cut with `…`.
    if note.kind == NoteKind::Question {
        let cut = truncate_to_width_ellipsis(&clean, options.width, display);
        return vec![TranscriptRow::from_spans(
            vec![TranscriptSpan::new(cut, text_style)],
            RowBg::None,
            0,
        )];
    }
    wrap_words(
        &[TranscriptSpan::new(clean, text_style)],
        options.width,
        RowBg::None,
        0,
    )
    .0
}

fn render_notice(notice: &Notice, options: RenderOptions) -> Vec<TranscriptRow> {
    if options.width == 0 {
        return Vec::new();
    }
    let display = options.display();
    let role = match notice.severity {
        Severity::Info | Severity::Unknown(_) => SpanRole::Info,
        Severity::Warning => SpanRole::Warning,
        Severity::Error => SpanRole::Error,
    };
    let clean_title = clean_single_line_with(&notice.title, TextPlace::Plain, display);
    let title_spans = [TranscriptSpan::new(
        clean_title,
        SpanStyle::role(role).with_bold(),
    )];
    let (mut rows, mut cursor) =
        wrap_words_prefixed(&title_spans, options.width, &[], &[], RowBg::None, 0, false);
    cursor += 1;

    if let Some(desc) = notice.description.as_deref().filter(|d| !d.is_empty()) {
        let clean_desc = clean_multiline_with(desc, TextPlace::Plain, display);
        for line in clean_desc.split('\n') {
            if line.is_empty() {
                rows.push(TranscriptRow::from_spans(Vec::new(), RowBg::None, cursor));
                cursor += 1;
            } else {
                let (desc_rows, next) = wrap_words_prefixed(
                    &[TranscriptSpan::plain(line)],
                    options.width,
                    &[],
                    &[],
                    RowBg::None,
                    cursor,
                    true,
                );
                cursor = next + 1;
                rows.extend(desc_rows);
            }
        }
    }
    rows
}

/// The row of a Subagent item: the title, the description and the count of
/// the tool calls, and the state mark and the duration at the right edge.
/// While the child works, the act row follows. Full detail adds the last line
/// of the newest agent message of the child.
fn render_subagent(summary: Option<&ChildSummary>, ctx: ItemContext<'_>) -> Vec<TranscriptRow> {
    let options = ctx.options;
    if options.width == 0 {
        return Vec::new();
    }
    let display = options.display();
    let dot = if display.ascii { " - " } else { " · " };
    let one_line = |text: &str| clean_single_line_with(text, TextPlace::Plain, display);
    let mark = summary.map_or(SessionMark::Unknown, |summary| summary.mark);
    let mark_style = match mark {
        SessionMark::Working => SpanStyle::role(SpanRole::Accent),
        SessionMark::NeedsUser => SpanStyle::role(SpanRole::Warning),
        SessionMark::Failed => SpanStyle::role(SpanRole::Error),
        SessionMark::Idle | SessionMark::Unread | SessionMark::Unknown => SpanStyle::dim(),
    };
    let working = matches!(mark, SessionMark::Working | SessionMark::NeedsUser);
    let mut fact = vec![TranscriptSpan::new(mark.symbol(options.ascii), mark_style)];
    if let Some(duration) = summary.and_then(|summary| child_duration(summary, working, ctx.now)) {
        fact.push(TranscriptSpan::new(
            format!(" {duration}"),
            SpanStyle::role(SpanRole::TextDim),
        ));
    }
    let title = summary
        .and_then(|summary| summary.title.as_deref())
        .map(one_line)
        .filter(|title| !title.is_empty())
        .unwrap_or_else(|| "Subagent".to_owned());
    let mut spans = vec![TranscriptSpan::new(title, SpanStyle::default().with_bold())];
    if summary.is_some_and(|summary| summary.stopping) {
        spans.push(TranscriptSpan::new(" stopping", SpanStyle::dim()));
    }
    if let Some(description) = summary
        .and_then(|summary| summary.description.as_deref())
        .map(one_line)
        .filter(|description| !description.is_empty())
    {
        spans.push(TranscriptSpan::plain(dot));
        spans.extend(super::markdown::parse_inline(
            &description,
            SpanStyle::default(),
            display,
        ));
    }
    if let Some(count) = summary.and_then(|summary| summary.tool_calls) {
        let words = match count {
            1 => "1 tool call".to_owned(),
            count => format!("{count} tool calls"),
        };
        spans.push(TranscriptSpan::new(
            format!("{dot}{words}"),
            SpanStyle::dim(),
        ));
    }
    let fact_width: usize = fact
        .iter()
        .map(|span| crate::safety::display_width(&span.text))
        .sum();
    let width = options.width.saturating_sub(fact_width + 2).max(1);
    let (mut rows, cursor) = wrap_words(&spans, width, RowBg::None, 0);
    if let Some(first) = rows.first_mut() {
        first.fact = fact;
    }
    if let Some(act) = summary
        .and_then(|summary| summary.act.as_deref())
        .filter(|_| working)
    {
        let act = truncate_to_width_ellipsis(&one_line(act), options.width, display);
        rows.push(TranscriptRow::from_spans(
            vec![TranscriptSpan::new(act, SpanStyle::dim())],
            RowBg::None,
            cursor + 1,
        ));
    }
    if ctx.detail == Detail::Full
        && let Some(preview) = summary.and_then(|summary| summary.preview.as_deref())
    {
        let preview = one_line(preview);
        if !preview.is_empty() {
            let prefix = [TranscriptSpan::plain("  ")];
            let text = [TranscriptSpan::new(preview, SpanStyle::dim())];
            rows.extend(
                wrap_words_prefixed(
                    &text,
                    options.width,
                    &prefix,
                    &prefix,
                    RowBg::None,
                    cursor + 2,
                    true,
                )
                .0,
            );
        }
    }
    rows
}

/// The duration of a child session: from its first announcement to its
/// first `idle` state. While it works, the elapsed time in whole seconds.
fn child_duration(summary: &ChildSummary, working: bool, now: Option<Instant>) -> Option<String> {
    let started = summary.started?;
    match summary.ended {
        Some(ended) => super::tool::format_duration(ended.saturating_duration_since(started)),
        None if working => {
            let seconds = child_elapsed(summary, now)?.as_secs();
            match seconds {
                0 => None,
                1..=59 => Some(format!("{seconds}s")),
                seconds => super::tool::format_duration(std::time::Duration::from_secs(seconds)),
            }
        }
        None => None,
    }
}

/// The time since the first announcement of a child. The cache of the rows
/// takes the time of a child that works from here too.
pub(super) fn child_elapsed(summary: &ChildSummary, now: Option<Instant>) -> Option<Duration> {
    Some(now?.saturating_duration_since(summary.started?))
}

/// A message between sessions: its label, then its content as Markdown.
fn render_session_message(message: &SessionMessage, ctx: ItemContext<'_>) -> Vec<TranscriptRow> {
    if ctx.options.width == 0 {
        return Vec::new();
    }
    let label = clean_single_line_with(
        &(ctx.message_label)(message),
        TextPlace::Plain,
        ctx.options.display(),
    );
    let mut rows = wrap_words(
        &[TranscriptSpan::new(
            label,
            SpanStyle::role(SpanRole::Info).with_bold(),
        )],
        ctx.options.width,
        RowBg::None,
        0,
    )
    .0;
    let (body, _) = render_rich_message_at(
        &message.content,
        SpanStyle::default(),
        ctx.detail,
        ctx.options,
        0,
    );
    rows.extend(body);
    rows
}

pub(super) fn summary_line_count(blocks: &[ContentBlock]) -> usize {
    let mut count = 0usize;
    for segment in group_blocks(blocks) {
        match segment {
            Segment::Text(text) => count += text.lines().count(),
            Segment::Block(_) => count += 1,
        }
    }
    count
}

fn render_compaction(
    compaction: &Compaction,
    detail: Detail,
    spinner_step: Option<usize>,
    options: RenderOptions,
) -> Vec<TranscriptRow> {
    if options.width == 0 {
        return Vec::new();
    }
    let display = options.display();
    let status_spans = match &compaction.status {
        CompactionStatus::InProgress | CompactionStatus::Unknown(_) => vec![
            TranscriptSpan::new(
                format!("{} ", spinner_glyph(spinner_step, options.icons)),
                SpanStyle::role(SpanRole::Accent),
            ),
            TranscriptSpan::new("Compacting context", SpanStyle::dim()),
        ],
        CompactionStatus::Completed => {
            vec![TranscriptSpan::new("Context compacted", SpanStyle::dim())]
        }
        CompactionStatus::Failed => {
            let text = match compaction.error.as_deref().filter(|e| !e.is_empty()) {
                Some(error) => {
                    let clean = clean_single_line_with(error, TextPlace::Plain, display);
                    format!("Compaction failed: {clean}")
                }
                None => "Compaction failed".to_owned(),
            };
            vec![TranscriptSpan::new(text, SpanStyle::role(SpanRole::Error))]
        }
        CompactionStatus::Cancelled => {
            vec![TranscriptSpan::new(
                "Compaction cancelled",
                SpanStyle::dim(),
            )]
        }
    };

    let (mut rows, mut cursor) = wrap_words(&status_spans, options.width, RowBg::None, 0);
    cursor += 1;

    if compaction.status == CompactionStatus::Completed {
        let line_count = summary_line_count(&compaction.summary);
        if line_count > 0 {
            let lines_word = if line_count == 1 {
                "1 line".to_owned()
            } else {
                format!("{line_count} lines")
            };
            if detail != Detail::Full {
                let arrow = Icon::Folded.glyph(options.icons);
                let header = format!("{arrow} Summary ({lines_word})");
                let (header_rows, _) = wrap_words(
                    &[TranscriptSpan::new(header, SpanStyle::dim())],
                    options.width,
                    RowBg::None,
                    cursor,
                );
                rows.extend(header_rows);
            } else {
                let arrow = Icon::Open.glyph(options.icons);
                let header = format!("{arrow} Summary ({lines_word})");
                let (header_rows, next) = wrap_words(
                    &[TranscriptSpan::new(header, SpanStyle::dim())],
                    options.width,
                    RowBg::None,
                    cursor,
                );
                cursor = next + 1;
                rows.extend(header_rows);
                let (summary_rows, _) = render_rich_message_at(
                    &compaction.summary,
                    SpanStyle::role(SpanRole::Agent),
                    detail,
                    options,
                    cursor,
                );
                rows.extend(summary_rows);
            }
        }
    }

    rows
}

/// The rows of a Shell command item: the command with its state, then the
/// output. The `shell-commands` capability owns the rules.
fn render_shell_command(
    command: &ShellCommand,
    detail: Detail,
    options: RenderOptions,
) -> Vec<TranscriptRow> {
    if options.width == 0 {
        return Vec::new();
    }
    let display = options.display();
    let full = detail == Detail::Full;
    let ellipsis = if options.ascii { "..." } else { "\u{2026}" };
    let user = SpanStyle::role(SpanRole::User);
    let shell = SpanStyle::role(SpanRole::Shell);
    let mut rows = Vec::new();

    // The first row: `$ ` and the command, then the state.
    let mut lines = command.command.lines();
    let first = clean_single_line_with(lines.next().unwrap_or_default(), TextPlace::Plain, display);
    let more = lines.clone().next().is_some();
    let mut head = format!("$ {first}");
    if more && !full {
        head.push_str(ellipsis);
    }
    let mut spans = vec![TranscriptSpan::new(head, user)];
    match command.state_text(options.ascii) {
        Some(text) => {
            let text = clean_single_line_with(&text, TextPlace::Plain, display);
            spans.push(TranscriptSpan::new(format!("  {text}"), shell));
        }
        None => {
            spans.push(TranscriptSpan::new("  ", shell));
            // The frame of the spinner comes at the draw.
            let mut spinner = shell;
            spinner.spinner = true;
            spans.push(TranscriptSpan::new(" ", spinner));
        }
    }
    if let Some(duration) = command.duration_text() {
        spans.push(TranscriptSpan::new(
            format!("  {duration}"),
            SpanStyle::dim(),
        ));
    }
    rows.extend(wrap_plain(&spans, options.width));
    if full {
        for rest in lines {
            let line = clean_single_line_with(rest, TextPlace::Plain, display);
            rows.extend(wrap_plain(
                &[TranscriptSpan::new(format!("  {line}"), user)],
                options.width,
            ));
        }
    }

    // The output.
    let mut output: Vec<Vec<TranscriptSpan>> = Vec::new();
    if command.output.dropped() {
        output.push(vec![TranscriptSpan::new(
            format!("  {DROPPED_LINE}"),
            SpanStyle::dim(),
        )]);
    }
    for line in command.output.lines() {
        let mut spans = vec![TranscriptSpan::plain("  ")];
        spans.extend(line.display_spans(display).iter().map(terminal_span));
        output.push(spans);
    }
    if !full && output.len() > options.shell_output_lines {
        let earlier = output.len() - options.shell_output_lines;
        output.drain(..earlier);
        rows.extend(wrap_plain(
            &[TranscriptSpan::new(
                format!("  {ellipsis} +{earlier} lines"),
                SpanStyle::dim(),
            )],
            options.width,
        ));
    }
    for spans in &output {
        rows.extend(wrap_plain(spans, options.width));
    }
    let ended = matches!(
        command.state,
        crate::model::ShellState::Exited(_) | crate::model::ShellState::Signaled(_)
    );
    if command.output.is_empty() && ended {
        rows.push(TranscriptRow::from_spans(
            vec![TranscriptSpan::new("  (no output)", SpanStyle::dim())],
            RowBg::None,
            0,
        ));
    }
    rows
}

/// Cut `spans` into rows of at most `width` columns, with no background.
fn wrap_plain(spans: &[TranscriptSpan], width: usize) -> Vec<TranscriptRow> {
    let mut rows = wrap_code_line(spans, width, 0).0;
    for row in &mut rows {
        row.bg = RowBg::None;
    }
    if rows.is_empty() {
        rows.push(TranscriptRow::empty());
    }
    rows
}

pub(super) fn terminal_span(span: &StyledSpan) -> TranscriptSpan {
    let TerminalStyle {
        fg,
        bg,
        bold,
        dim,
        italic,
        underline,
        reverse,
        strike_through,
    } = span.style;
    let colour = |colour| match colour {
        crate::safety::TerminalColor::Default => None,
        other => Some(other),
    };
    TranscriptSpan::new(
        span.text.clone(),
        SpanStyle {
            role: SpanRole::Text,
            code_bg: false,
            bold,
            dim,
            italic,
            underline,
            strike: strike_through,
            fg: colour(fg),
            bg: colour(bg),
            reverse,
            spinner: false,
            word_bg: WordBg::None,
            link: None,
            chrome: false,
        },
    )
}
