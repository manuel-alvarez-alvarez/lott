//! Rendering of tool calls: the row, the facts, the groups and the content
//! in compact and in full detail.

use std::path::Path;
use std::time::Duration;

use crate::icons::{Icon, IconForm};
use crate::model::{ContentBlock, Terminal, ToolCall, ToolContent, ToolKind, ToolStatus};
use crate::safety::{
    TextPlace, clean_multiline_with, clean_single_line_with, display_width,
    truncate_to_width_ellipsis,
};
use crate::settings::Detail;

use super::blocks::{ItemContext, render_non_text_block, terminal_span};
use super::diff::{self, DiffRows, DiffStyle};
use super::markdown::render_markdown;
use super::style::{RenderOptions, RowBg, SpanRole, SpanStyle, TranscriptRow, TranscriptSpan};
use super::wrap::{wrap_code_line, wrap_words_prefixed};

/// The lines of a raw input or a raw output that show.
const RAW_LINES: usize = 100;

/// The place of a tool call in a group of reads and searches.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum GroupRole {
    /// The tool call shows its own row.
    #[default]
    Single,
    /// The first tool call of a group shows the row of the group.
    Leader { reads: usize, searches: usize },
    /// A later tool call of a group shows no row.
    Member,
}

/// Whether a tool call of this kind and status can be in a group.
pub(crate) fn can_group(call: &ToolCall) -> bool {
    call.status == ToolStatus::Completed && matches!(call.kind, ToolKind::Read | ToolKind::Search)
}

/// The status icon and its colour role. An in-progress icon is a frame of
/// the spinner when `spinner` has a step.
fn mark(status: ToolStatus, icons: IconForm, spinner: Option<usize>) -> (&'static str, SpanRole) {
    let role = match status {
        ToolStatus::Pending | ToolStatus::Cancelled | ToolStatus::Stopped => SpanRole::TextDim,
        ToolStatus::InProgress => SpanRole::Accent,
        ToolStatus::Completed => SpanRole::Success,
        ToolStatus::Failed => SpanRole::Error,
        ToolStatus::Paused => SpanRole::Warning,
    };
    if status == ToolStatus::InProgress {
        return (crate::spinner_glyph(spinner, icons), role);
    }
    (Icon::of_status(status).glyph(icons), role)
}

/// A duration as a fact: tenths of a second under a minute, then minutes and hours.
pub(crate) fn format_duration(duration: Duration) -> Option<String> {
    if duration < Duration::from_secs(1) {
        return None;
    }
    let tenths = duration.as_millis() / 100;
    let seconds = duration.as_secs();
    Some(if seconds < 60 {
        format!("{}.{}s", tenths / 10, tenths % 10)
    } else if seconds < 3600 {
        format!("{}m {:02}s", seconds / 60, seconds % 60)
    } else {
        format!(
            "{}h {:02}m {:02}s",
            seconds / 3600,
            seconds % 3600 / 60,
            seconds % 60
        )
    })
}

/// A fact after the title of a tool row.
enum Fact {
    /// The counts of the diffs: added lines and removed lines.
    Diff(usize, usize),
    /// A text, such as the exit status.
    Text(String),
}

/// The facts after the title, in order: the diff counts and the exit status.
fn facts(call: &ToolCall, ctx: ItemContext<'_>) -> Vec<Fact> {
    let mut facts = Vec::new();
    let mut added = 0;
    let mut removed = 0;
    let mut counted = false;
    for item in &call.content {
        let counts = match item {
            ToolContent::Diff(diff) => diff::counts(diff),
            ToolContent::Patch(patch) => diff::patch_counts(patch),
            _ => None,
        };
        if let Some((a, r)) = counts {
            added += a;
            removed += r;
            counted = true;
        }
    }
    if counted {
        facts.push(Fact::Diff(added, removed));
    }
    let last_terminal = call
        .content
        .iter()
        .rev()
        .find_map(|item| match item {
            ToolContent::Terminal(id) => Some(id),
            _ => None,
        })
        .and_then(|id| ctx.terminals.get(id))
        .and_then(|terminal| terminal.exit.as_ref());
    if let Some(exit) = last_terminal {
        match (exit.code, &exit.signal) {
            (Some(0), _) | (None, None) => {}
            (Some(code), _) => facts.push(Fact::Text(format!("exit {code}"))),
            (None, Some(signal)) => facts.push(Fact::Text(format!("signal {signal}"))),
        }
    }
    facts
}

/// The spans of the facts: ` · ` before each fact. The counts have the roles
/// `diff_added` and `diff_removed`, and the other text the role `tool_text`.
fn fact_spans(facts: &[Fact], options: RenderOptions) -> Vec<TranscriptSpan> {
    let dot = if options.ascii { " - " } else { " · " };
    let minus = if options.ascii { "-" } else { "−" };
    let text = SpanStyle::role(SpanRole::ToolText);
    let mut spans = Vec::new();
    for fact in facts {
        spans.push(TranscriptSpan::new(dot, text));
        match fact {
            Fact::Diff(added, removed) => {
                spans.push(TranscriptSpan::new(
                    format!("+{added}"),
                    SpanStyle::role(SpanRole::DiffAdded),
                ));
                spans.push(TranscriptSpan::new(" ", text));
                spans.push(TranscriptSpan::new(
                    format!("{minus}{removed}"),
                    SpanStyle::role(SpanRole::DiffRemoved),
                ));
            }
            Fact::Text(fact) => spans.push(TranscriptSpan::new(fact.clone(), text)),
        }
    }
    spans
}

fn spans_width(spans: &[TranscriptSpan]) -> usize {
    spans.iter().map(|span| display_width(&span.text)).sum()
}

/// The fact at the right edge: the status icon and the duration.
fn status_fact(call: &ToolCall, options: RenderOptions) -> Vec<TranscriptSpan> {
    let (symbol, role) = mark(call.status, options.icons, options.spinner);
    let mut spans = vec![TranscriptSpan::new(symbol, SpanStyle::role(role))];
    if let Some(duration) = call.duration().and_then(format_duration) {
        spans.push(TranscriptSpan::new(
            format!(" {duration}"),
            SpanStyle::role(SpanRole::TextDim),
        ));
    }
    spans
}

/// The columns between the text and the fact at the right edge.
const FACT_GAP: usize = 2;

/// The columns of the text column that the fact at the right edge takes.
fn fact_room(fact: &[TranscriptSpan]) -> usize {
    match spans_width(fact) {
        0 => 0,
        width => width + FACT_GAP,
    }
}

/// Render the row of a group: `Explored · 3 reads · 1 search`.
fn render_group(reads: usize, searches: usize, options: RenderOptions) -> Vec<TranscriptRow> {
    let (symbol, role) = mark(ToolStatus::Completed, options.icons, None);
    let dot = if options.ascii { "-" } else { "·" };
    let count =
        |n: usize, word: &str| format!(" {dot} {n} {word}{}", if n == 1 { "" } else { "s" });
    let mut text = String::from("Explored");
    if reads > 0 {
        text.push_str(&count(reads, "read"));
    }
    if searches > 0 {
        text.push_str(&count(searches, "search"));
    }
    let fact = vec![TranscriptSpan::new(symbol, SpanStyle::role(role))];
    let room = options.width.saturating_sub(fact_room(&fact));
    let cut = truncate_to_width_ellipsis(&text, room, options.display());
    let mut row = TranscriptRow::from_spans(
        vec![TranscriptSpan::new(
            cut,
            SpanStyle::role(SpanRole::ToolText),
        )],
        RowBg::None,
        0,
    );
    row.fact = fact;
    vec![row]
}

/// Render one tool call into rows.
pub(crate) fn render_tool_call(
    call: &ToolCall,
    ctx: ItemContext<'_>,
    detail: Detail,
    role: GroupRole,
    options: RenderOptions,
) -> Vec<TranscriptRow> {
    if options.width == 0 {
        return Vec::new();
    }
    match role {
        GroupRole::Member => return Vec::new(),
        GroupRole::Leader { reads, searches } => return render_group(reads, searches, options),
        GroupRole::Single => {}
    }
    let facts = facts(call, ctx);
    let mut rows = if detail == Detail::Full {
        full_row(call, &facts, options)
    } else {
        vec![compact_row(call, &facts, options)]
    };
    rows.extend(render_content(call, ctx, detail, options));
    rows
}

/// The icon of the kind of a tool call and a space.
fn kind_spans(call: &ToolCall, options: RenderOptions) -> Vec<TranscriptSpan> {
    vec![
        TranscriptSpan::new(
            Icon::of_kind(&call.kind).glyph(options.icons),
            SpanStyle::role(SpanRole::ToolText),
        ),
        TranscriptSpan::new(" ", SpanStyle::role(SpanRole::ToolText)),
    ]
}

/// The tool row in one line: the kind icon, the title and the facts. A title
/// that does not fit ends with `…`, and the facts stay. The status and the
/// duration are at the right edge.
fn compact_row(call: &ToolCall, facts: &[Fact], options: RenderOptions) -> TranscriptRow {
    let display = options.display();
    let title = clean_single_line_with(
        call.label(),
        TextPlace::for_tool_call_title(&call.kind),
        display,
    );
    let fact = status_fact(call, options);
    let facts = fact_spans(facts, options);
    let taken = 2 + spans_width(&facts) + fact_room(&fact);
    let title =
        truncate_to_width_ellipsis(&title, options.width.saturating_sub(taken).max(1), display);
    let mut spans = kind_spans(call, options);
    spans.push(TranscriptSpan::new(
        title,
        SpanStyle::role(SpanRole::ToolText),
    ));
    spans.extend(facts);
    let mut row = TranscriptRow::from_spans(spans, RowBg::None, 0);
    row.fact = fact;
    row
}

/// The tool row in full detail: the full title, wrapped, and the facts after
/// its last line.
fn full_row(call: &ToolCall, facts: &[Fact], options: RenderOptions) -> Vec<TranscriptRow> {
    let display = options.display();
    let title = clean_multiline_with(
        call.label(),
        TextPlace::for_tool_call_title(&call.kind),
        display,
    );
    let fact = status_fact(call, options);
    let width = options.width.saturating_sub(fact_room(&fact)).max(1);
    let text = SpanStyle::role(SpanRole::ToolText);
    let mut lines: Vec<&str> = title.split('\n').collect();
    let last = lines.pop().unwrap_or("");
    let rest_prefix = [TranscriptSpan::new("  ", text)];
    let mut rows = Vec::new();
    let mut cursor = 0;
    let first_prefix = kind_spans(call, options);
    let fact_spans = fact_spans(facts, options);
    let mut push_line = |line: &str, extra: Vec<TranscriptSpan>, first: bool| {
        let mut spans = vec![TranscriptSpan::new(line, text)];
        spans.extend(extra);
        let prefix: &[TranscriptSpan] = if first { &first_prefix } else { &rest_prefix };
        let (wrapped, next) = wrap_words_prefixed(
            &spans,
            width,
            prefix,
            &rest_prefix,
            RowBg::None,
            cursor,
            true,
        );
        cursor = next + 1;
        rows.extend(wrapped);
    };
    let count = lines.len();
    for (index, line) in lines.into_iter().enumerate() {
        push_line(line, Vec::new(), index == 0);
    }
    push_line(last, fact_spans, count == 0);
    if let Some(first) = rows.first_mut() {
        first.fact = fact;
    }
    rows
}

/// Rows of the content of a tool call, indented under its row.
fn render_content(
    call: &ToolCall,
    ctx: ItemContext<'_>,
    detail: Detail,
    options: RenderOptions,
) -> Vec<TranscriptRow> {
    let inner = RenderOptions {
        width: options.width.saturating_sub(2).max(1),
        ..options
    };
    let mut out = Vec::new();
    let rejected = call
        .permission
        .as_ref()
        .is_some_and(crate::model::PermissionOutcome::is_rejection);
    let dim_diff = matches!(call.status, ToolStatus::Failed | ToolStatus::Cancelled) || rejected;
    let style = DiffStyle {
        options: inner,
        cwd: ctx.session_cwd,
        dim: dim_diff,
    };
    let full = detail == Detail::Full;
    let failed = call.status == ToolStatus::Failed;
    for item in &call.content {
        match item {
            ToolContent::Diff(diff) => {
                out.extend(diff_rows(diff::render_diff(diff, style), full, inner))
            }
            ToolContent::Patch(patch) => {
                out.extend(diff_rows(diff::render_patch(patch, style), full, inner))
            }
            ToolContent::Terminal(id) => out.extend(terminal_rows(
                ctx.terminals.get(id),
                ctx.session_cwd,
                full,
                failed,
                true,
                inner,
            )),
            ToolContent::Session(id) => {
                let arrow = if options.ascii { "->" } else { "→" };
                let title = (ctx.child_title)(id)
                    .map(|title| {
                        clean_single_line_with(&title, TextPlace::Plain, options.display())
                    })
                    .filter(|title| !title.is_empty());
                let text = match title {
                    Some(title) => format!("{arrow} Subagent {title}"),
                    None => format!("{arrow} Subagent"),
                };
                let cut = truncate_to_width_ellipsis(&text, inner.width, options.display());
                out.push(TranscriptRow::from_spans(
                    vec![TranscriptSpan::new(cut, SpanStyle::role(SpanRole::Accent))],
                    RowBg::None,
                    0,
                ));
            }
            ToolContent::Content(block) if full => out.extend(full_block(block, inner)),
            ToolContent::Content(block) if failed => out.extend(failed_block(block, inner)),
            ToolContent::Unsupported { type_name } if full || failed => {
                let name = clean_single_line_with(type_name, TextPlace::Plain, options.display());
                out.push(TranscriptRow::from_spans(
                    vec![TranscriptSpan::new(
                        format!("[Unsupported content: {name}]"),
                        SpanStyle::dim(),
                    )],
                    RowBg::None,
                    0,
                ));
            }
            ToolContent::Content(_) | ToolContent::Unsupported { .. } => {}
        }
    }
    if full {
        out.extend(full_extras(call, ctx, inner));
    }
    // The unsupported item shows its line in a failed tool call too.
    for row in &mut out {
        row.spans.insert(
            0,
            TranscriptSpan::new("  ", SpanStyle::default().as_chrome()),
        );
    }
    out
}

/// Rows of a diff: the header, and the body with the limit of compact detail.
fn diff_rows(rows: DiffRows, full: bool, options: RenderOptions) -> Vec<TranscriptRow> {
    let mut out = rows.header;
    let total = rows.body.len();
    let limit = if full { total } else { options.diff_lines };
    for lines in rows.body.into_iter().take(limit) {
        out.extend(lines);
    }
    if total > limit {
        out.push(more_row(total - limit, options));
    }
    out
}

fn more_row(count: usize, options: RenderOptions) -> TranscriptRow {
    let ellipsis = if options.ascii { "..." } else { "…" };
    TranscriptRow::from_spans(
        vec![TranscriptSpan::new(
            format!("{ellipsis} +{count} lines"),
            SpanStyle::dim().as_chrome(),
        )],
        RowBg::None,
        0,
    )
}

fn plain_rows(lines: &[String], style: SpanStyle, options: RenderOptions) -> Vec<TranscriptRow> {
    let mut rows = Vec::new();
    for line in lines {
        let (wrapped, _) = wrap_code_line(
            &[TranscriptSpan::new(line.as_str(), style)],
            options.width,
            0,
        );
        if wrapped.is_empty() {
            rows.push(TranscriptRow::empty());
        }
        rows.extend(wrapped);
    }
    rows
}

/// A content block in full detail: text as Markdown, other blocks as one line.
fn full_block(block: &ContentBlock, options: RenderOptions) -> Vec<TranscriptRow> {
    match block {
        ContentBlock::Text(text) => {
            render_markdown(text, SpanStyle::role(SpanRole::Text), options, 0).0
        }
        other => render_non_text_block(other, Detail::Full, options, 0).0,
    }
}

/// A content block of a failed tool call in compact detail.
fn failed_block(block: &ContentBlock, options: RenderOptions) -> Vec<TranscriptRow> {
    match block {
        ContentBlock::Text(text) => {
            // The limit counts source lines. Each line has its own Markdown styling.
            let clean = clean_multiline_with(text, TextPlace::Plain, options.display());
            let lines: Vec<&str> = clean.lines().collect();
            let shown = lines.len().min(options.tool_output_lines);
            let mut rows: Vec<TranscriptRow> = lines[..shown]
                .iter()
                .flat_map(|line| {
                    let rows = render_markdown(line, SpanStyle::role(SpanRole::Text), options, 0).0;
                    // An empty source line keeps its row.
                    if rows.is_empty() {
                        vec![TranscriptRow::empty()]
                    } else {
                        rows
                    }
                })
                .collect();
            if lines.len() > shown {
                rows.push(more_row(lines.len() - shown, options));
            }
            rows
        }
        other => render_non_text_block(other, Detail::Compact, options, 0).0,
    }
}

/// The lines of the output of a display terminal.
pub(super) fn output_lines(terminal: &Terminal) -> Vec<String> {
    if terminal.output.is_empty() {
        return Vec::new();
    }
    terminal
        .safe_output()
        .lines()
        .map(|line| line.plain_text())
        .collect()
}

/// The lines of the output of a display terminal, with the colours and the
/// styles that its sequences gave.
fn output_styled(terminal: &Terminal, options: RenderOptions) -> Vec<Vec<TranscriptSpan>> {
    if terminal.output.is_empty() {
        return Vec::new();
    }
    let display = options.display();
    terminal
        .safe_output()
        .lines()
        .map(|line| {
            line.display_spans(display)
                .iter()
                .map(terminal_span)
                .collect()
        })
        .collect()
}

/// The rows of styled lines, each wrapped to the width.
fn styled_rows(lines: &[Vec<TranscriptSpan>], options: RenderOptions) -> Vec<TranscriptRow> {
    let mut rows = Vec::new();
    for spans in lines {
        let (wrapped, _) = wrap_code_line(spans, options.width, 0);
        if wrapped.is_empty() {
            rows.push(TranscriptRow::empty());
        }
        rows.extend(wrapped);
    }
    rows
}

fn terminal_rows(
    terminal: Option<&Terminal>,
    cwd: Option<&Path>,
    full: bool,
    failed: bool,
    show_command: bool,
    options: RenderOptions,
) -> Vec<TranscriptRow> {
    // A terminal that the agent did not report shows as a terminal that runs
    // with no output.
    let Some(terminal) = terminal else {
        return Vec::new();
    };
    let display = options.display();
    let mut rows = Vec::new();
    if full {
        if show_command && let Some(command) = &terminal.command {
            let clean = clean_single_line_with(command, TextPlace::Plain, display);
            rows.extend(plain_rows(
                &[format!("$ {clean}")],
                SpanStyle::default().with_bold(),
                options,
            ));
        }
        if show_command && let Some(dir) = &terminal.cwd {
            let shown = diff::display_path(dir, cwd);
            let clean = clean_single_line_with(&shown, TextPlace::Path, display);
            rows.extend(plain_rows(
                &[format!("in {clean}")],
                SpanStyle::dim(),
                options,
            ));
        }
        let lines = output_styled(terminal, options);
        if terminal.dropped {
            let ellipsis = if options.ascii { "..." } else { "…" };
            rows.extend(plain_rows(
                &[format!("{ellipsis} earlier output dropped")],
                SpanStyle::dim(),
                options,
            ));
        }
        if lines.is_empty() && terminal.exit.is_some() {
            rows.extend(plain_rows(
                &["(no output)".to_owned()],
                SpanStyle::dim(),
                options,
            ));
        }
        rows.extend(styled_rows(&lines, options));
        if let Some(exit) = &terminal.exit {
            let text = match (exit.code, &exit.signal) {
                (Some(code), _) => format!("exit {code}"),
                (None, Some(signal)) => format!("signal {signal}"),
                (None, None) => "ended".to_owned(),
            };
            rows.extend(plain_rows(&[text], SpanStyle::dim(), options));
        }
        return rows;
    }
    let running = terminal.exit.is_none();
    if !running && !failed {
        return rows;
    }
    let lines = output_styled(terminal, options);
    let limit = options.tool_output_lines;
    let hidden = lines.len().saturating_sub(limit);
    if hidden > 0 && failed {
        rows.push(more_row(hidden, options));
    }
    rows.extend(styled_rows(&lines[hidden..], options));
    rows
}

/// The locations, the permission outcome and the raw data of full detail.
fn full_extras(
    call: &ToolCall,
    ctx: ItemContext<'_>,
    options: RenderOptions,
) -> Vec<TranscriptRow> {
    let display = options.display();
    let mut rows = Vec::new();
    for location in &call.locations {
        let path = diff::display_path(&location.path, ctx.session_cwd);
        let clean = clean_single_line_with(&path, TextPlace::Path, display);
        let text = match location.line {
            Some(line) => format!("{clean}:{line}"),
            None => clean,
        };
        rows.extend(plain_rows(
            &[text],
            SpanStyle::role(SpanRole::Link),
            options,
        ));
    }
    if let Some(outcome) = &call.permission {
        let text = match outcome {
            crate::model::PermissionOutcome::Selected { name, .. } => {
                let clean = clean_single_line_with(name, TextPlace::Plain, display);
                format!("Permission: {clean}")
            }
            crate::model::PermissionOutcome::Cancelled => "Permission: cancelled".to_owned(),
        };
        rows.extend(plain_rows(&[text], SpanStyle::dim(), options));
    }
    for (heading, raw) in [("Input", &call.raw_input), ("Output", &call.raw_output)] {
        if let Some(raw) = raw {
            rows.extend(plain_rows(
                &[heading.to_owned()],
                SpanStyle::default().with_bold(),
                options,
            ));
            rows.extend(raw_rows(raw, options));
        }
    }
    rows
}

/// Raw JSON with 2 spaces of indent, cut at 100 lines.
fn raw_rows(raw: &str, options: RenderOptions) -> Vec<TranscriptRow> {
    let text = serde_json::from_str::<serde_json::Value>(raw)
        .ok()
        .and_then(|value| serde_json::to_string_pretty(&value).ok())
        .unwrap_or_else(|| raw.to_owned());
    let clean = clean_multiline_with(&text, TextPlace::Plain, options.display());
    let lines: Vec<String> = clean.lines().map(str::to_owned).collect();
    let shown = lines.len().min(RAW_LINES);
    let mut rows = plain_rows(&lines[..shown], SpanStyle::default(), options);
    if lines.len() > shown {
        rows.push(more_row(lines.len() - shown, options));
    }
    rows
}

/// The rows that a permission dialog shows for a request.
pub(crate) struct RequestRows {
    /// The subject: the diffs, the command, or the text. The locations come
    /// first when the subject is not a diff.
    pub subject: Vec<TranscriptRow>,
    /// The rest of the full detail: the raw data, and the locations that the
    /// subject did not show.
    pub detail: Vec<TranscriptRow>,
}

/// The rows of the subject and of the detail of a permission request.
///
/// `command` is the command of a v2 `command` subject, and its directory.
pub(crate) fn request_rows(
    call: Option<&ToolCall>,
    command: Option<&(String, Option<std::path::PathBuf>)>,
    cwd: Option<&Path>,
    terminals: &std::collections::HashMap<crate::model::TerminalId, Terminal>,
    options: RenderOptions,
) -> RequestRows {
    let display = options.display();
    let style = DiffStyle {
        options,
        cwd,
        dim: false,
    };
    let mut diffs = Vec::new();
    let mut texts = Vec::new();
    let mut terminal_ids = Vec::new();
    let mut terminal_command = None;
    let mut subject_terminal = None;
    for item in call.iter().flat_map(|call| call.content.iter()) {
        match item {
            ToolContent::Diff(diff) => {
                diffs.extend(diff_rows(diff::render_diff(diff, style), true, options));
            }
            ToolContent::Patch(patch) => {
                diffs.extend(diff_rows(diff::render_patch(patch, style), true, options));
            }
            ToolContent::Terminal(id) => {
                terminal_ids.push(id);
                if terminal_command.is_none()
                    && let Some(terminal) = terminals.get(id)
                    && let Some(text) = &terminal.command
                {
                    terminal_command = Some((text.clone(), terminal.cwd.clone()));
                    subject_terminal = Some(id);
                }
            }
            ToolContent::Content(ContentBlock::Text(text)) => texts.push(text.as_str()),
            _ => {}
        }
    }
    let locations: Vec<TranscriptRow> = call
        .iter()
        .flat_map(|call| call.locations.iter())
        .flat_map(|location| {
            let path = diff::display_path(&location.path, cwd);
            let clean = clean_single_line_with(&path, TextPlace::Path, display);
            let text = match location.line {
                Some(line) => format!("{clean}:{line}"),
                None => clean,
            };
            plain_rows(&[text], SpanStyle::role(SpanRole::Link), options)
        })
        .collect();
    let from_v2 = command.is_some();
    let command = command.cloned().or(terminal_command);
    let has_diff = !diffs.is_empty();
    let has_command = !has_diff && command.is_some();
    let extra_texts: Vec<&str> = if has_diff || has_command {
        texts.clone()
    } else {
        Vec::new()
    };
    let body = if has_diff {
        diffs
    } else if let Some((text, dir)) = command {
        let clean = clean_single_line_with(&text, TextPlace::PermissionDialog, display);
        let mut rows = plain_rows(
            &[format!("$ {clean}")],
            SpanStyle::default().with_bold(),
            options,
        );
        if let Some(dir) = dir {
            let clean = clean_single_line_with(&dir.to_string_lossy(), TextPlace::Path, display);
            rows.extend(plain_rows(
                &[format!("in {clean}")],
                SpanStyle::dim(),
                options,
            ));
        }
        rows
    } else {
        texts
            .into_iter()
            .flat_map(|text| full_block(&ContentBlock::Text(text.to_owned()), options))
            .collect()
    };
    let mut detail = Vec::new();
    let subject = if has_diff {
        detail.extend(locations);
        body
    } else {
        let mut rows = locations;
        rows.extend(body);
        rows
    };
    // The rest of the content that the subject did not show.
    for text in extra_texts {
        detail.extend(full_block(&ContentBlock::Text(text.to_owned()), options));
    }
    for id in terminal_ids {
        if let Some(terminal) = terminals.get(id) {
            // Only the terminal whose command is the subject loses its command.
            let shown_as_subject = has_command && !from_v2 && subject_terminal == Some(id);
            detail.extend(terminal_rows(
                Some(terminal),
                cwd,
                true,
                false,
                !shown_as_subject,
                options,
            ));
        }
    }
    if let Some(call) = call {
        for (heading, raw) in [("Input", &call.raw_input), ("Output", &call.raw_output)] {
            if let Some(raw) = raw {
                detail.extend(plain_rows(
                    &[heading.to_owned()],
                    SpanStyle::default().with_bold(),
                    options,
                ));
                detail.extend(raw_rows(raw, options));
            }
        }
    }
    RequestRows { subject, detail }
}
