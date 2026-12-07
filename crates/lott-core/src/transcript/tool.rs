//! Rendering of tool calls: the row, the facts, the groups and the content
//! in compact and in full detail.

use std::path::Path;
use std::time::Duration;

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

/// The frames of the spinner of an in-progress tool call.
const SPINNER: [&str; 10] = ["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];
/// The frames of the spinner with `ui.ascii`.
const SPINNER_ASCII: [&str; 4] = ["|", "/", "-", "\\"];

/// The status mark and its colour role. An in-progress mark is a frame of
/// the spinner when `spinner` has a step.
fn mark(status: ToolStatus, ascii: bool, spinner: Option<usize>) -> (&'static str, SpanRole) {
    if let (ToolStatus::InProgress, Some(step)) = (status, spinner) {
        let frame = if ascii {
            SPINNER_ASCII[step % SPINNER_ASCII.len()]
        } else {
            SPINNER[step % SPINNER.len()]
        };
        return (frame, SpanRole::Accent);
    }
    match status {
        ToolStatus::Pending => (if ascii { "o" } else { "○" }, SpanRole::TextDim),
        ToolStatus::InProgress => (if ascii { "*" } else { "●" }, SpanRole::Accent),
        ToolStatus::Completed => (if ascii { "+" } else { "✓" }, SpanRole::Success),
        ToolStatus::Failed => (if ascii { "x" } else { "✗" }, SpanRole::Error),
        ToolStatus::Cancelled => (if ascii { "-" } else { "⊘" }, SpanRole::TextDim),
        ToolStatus::Stopped => (if ascii { "." } else { "◌" }, SpanRole::TextDim),
        ToolStatus::Paused => (if ascii { "=" } else { "‖" }, SpanRole::Warning),
    }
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

/// The facts of the row, in order: the diff counts, the exit status, the duration.
fn facts(call: &ToolCall, ctx: ItemContext<'_>) -> Vec<String> {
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
        facts.push(format!("+{added} -{removed}"));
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
            (Some(code), _) => facts.push(format!("exit {code}")),
            (None, Some(signal)) => facts.push(format!("signal {signal}")),
        }
    }
    if let Some(duration) = call.duration().and_then(format_duration) {
        facts.push(duration);
    }
    facts
}

fn facts_text(facts: &[String], ascii: bool) -> String {
    let dot = if ascii { "-" } else { "·" };
    facts.iter().map(|fact| format!(" {dot} {fact}")).collect()
}

/// Render the row of a group: `✓ Explored · 3 reads · 1 search`.
fn render_group(reads: usize, searches: usize, options: RenderOptions) -> Vec<TranscriptRow> {
    let (symbol, role) = mark(ToolStatus::Completed, options.ascii, None);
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
    let cut = truncate_to_width_ellipsis(&text, options.width.saturating_sub(2), options.display());
    vec![TranscriptRow::from_spans(
        vec![
            TranscriptSpan::new(symbol, SpanStyle::role(role)),
            TranscriptSpan::plain(format!(" {cut}")),
        ],
        RowBg::None,
        0,
    )]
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

fn mark_spans(call: &ToolCall, options: RenderOptions) -> Vec<TranscriptSpan> {
    let (symbol, role) = mark(call.status, options.ascii, options.spinner);
    vec![TranscriptSpan::new(
        symbol,
        SpanStyle::role(role).as_chrome(),
    )]
}

fn compact_row(call: &ToolCall, facts: &[String], options: RenderOptions) -> TranscriptRow {
    let display = options.display();
    let title = clean_single_line_with(
        call.label(),
        TextPlace::for_tool_call_title(&call.kind),
        display,
    );
    let facts = facts_text(facts, options.ascii);
    let taken = 2 + display_width(&facts);
    let title =
        truncate_to_width_ellipsis(&title, options.width.saturating_sub(taken).max(1), display);
    let mut spans = mark_spans(call, options);
    spans.push(TranscriptSpan::plain(format!(" {title}")));
    if !facts.is_empty() {
        spans.push(TranscriptSpan::new(facts, SpanStyle::dim()));
    }
    TranscriptRow::from_spans(spans, RowBg::None, 0)
}

fn full_row(call: &ToolCall, facts: &[String], options: RenderOptions) -> Vec<TranscriptRow> {
    let display = options.display();
    let title = clean_multiline_with(
        call.label(),
        TextPlace::for_tool_call_title(&call.kind),
        display,
    );
    let mut lines: Vec<&str> = title.split('\n').collect();
    let last = lines.pop().unwrap_or("");
    let rest_prefix = [TranscriptSpan::plain("  ")];
    let mut rows = Vec::new();
    let mut cursor = 0;
    let mut first = true;
    let first_prefix = {
        let mut prefix = mark_spans(call, options);
        prefix.push(TranscriptSpan::plain(" "));
        prefix
    };
    let mut push_line = |text: &str, extra: Option<TranscriptSpan>, first: &mut bool| {
        let mut spans = vec![TranscriptSpan::plain(text)];
        spans.extend(extra);
        let prefix: &[TranscriptSpan] = if *first { &first_prefix } else { &rest_prefix };
        let (wrapped, next) = wrap_words_prefixed(
            &spans,
            options.width,
            prefix,
            &rest_prefix,
            RowBg::None,
            cursor,
            true,
        );
        cursor = next + 1;
        *first = false;
        rows.extend(wrapped);
    };
    for line in lines {
        push_line(line, None, &mut first);
    }
    let fact_span = (!facts.is_empty())
        .then(|| TranscriptSpan::new(facts_text(facts, options.ascii), SpanStyle::dim()));
    push_line(last, fact_span, &mut first);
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
