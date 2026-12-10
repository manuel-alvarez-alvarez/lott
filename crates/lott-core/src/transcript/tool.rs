//! Rendering of tool calls: the run row, the Explored row, the tool row, the
//! facts and the body in quiet, compact and full detail.

use std::path::Path;
use std::time::{Duration, Instant};

use crate::icons::{Icon, IconForm};
use crate::model::{
    ContentBlock, OptionKind, PermissionOutcome, RequestKind, Session, Terminal, ToolCall,
    ToolCallId, ToolContent, ToolKind, ToolStatus,
};
use crate::safety::{
    DisplayOptions, TextPlace, clean_multiline_with, clean_single_line_with, display_width,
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

/// The output lines of a tool call that is open while
/// `transcript.tool_output_lines` is 0: the default of the setting.
const OPEN_OUTPUT_LINES: usize = 5;

/// The place of a tool call in an Explored row or in a run row.
///
/// `run` tells that the row is a run row of quiet detail. If not, it is an
/// Explored row.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum ExploreRole {
    /// The tool call is in no Explored row: it shows its own tool row.
    #[default]
    Outside,
    /// The first tool call of an Explored row. It shows the Explored row.
    /// `first` is its own place in the timeline, and `last` is the place of
    /// the last tool call of the row.
    Lead {
        first: usize,
        last: usize,
        open: bool,
        run: bool,
    },
    /// A later tool call of an Explored row, with the places of the first
    /// and the last tool call of the row.
    Member {
        first: usize,
        last: usize,
        open: bool,
        run: bool,
    },
}

impl ExploreRole {
    /// Whether the tool call is in a run row of quiet detail.
    pub(crate) fn in_run(self) -> bool {
        matches!(
            self,
            ExploreRole::Lead { run: true, .. } | ExploreRole::Member { run: true, .. }
        )
    }
}

/// Whether a tool call of `kind` shows in an Explored row.
pub(crate) fn explores(kind: &ToolKind) -> bool {
    matches!(kind, ToolKind::Read | ToolKind::Search | ToolKind::Fetch)
}

/// Whether a tool call of `kind` is in a row of a group: in a run row of
/// quiet detail each kind is, and in an Explored row only the kinds that explore.
pub(crate) fn groups(kind: &ToolKind, run: bool) -> bool {
    run || explores(kind)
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

/// An elapsed time in whole seconds, as a fact. Under 1 second: none.
fn elapsed_fact(seconds: u64) -> Option<String> {
    match seconds {
        0 => None,
        1..=59 => Some(format!("{seconds}s")),
        seconds => format_duration(Duration::from_secs(seconds)),
    }
}

/// A fact after the title of a tool row.
enum Fact {
    /// The counts of the diffs: added lines and removed lines.
    Diff(usize, usize),
    /// A text, such as the exit status.
    Text(String),
}

/// The words of the permission fact of an outcome.
fn permission_fact(outcome: &PermissionOutcome, display: DisplayOptions) -> String {
    match outcome {
        PermissionOutcome::Selected { kind, name } => match kind {
            OptionKind::AllowOnce => "allowed once".to_owned(),
            OptionKind::AllowAlways => "allowed always".to_owned(),
            OptionKind::RejectOnce => "rejected".to_owned(),
            OptionKind::RejectAlways => "rejected always".to_owned(),
            OptionKind::Unknown(_) => clean_single_line_with(name, TextPlace::Plain, display),
        },
        PermissionOutcome::Cancelled => "cancelled".to_owned(),
    }
}

/// Whether `title` has `path` as a whole word: with the start of the title or
/// a space before it, and a space or the end after it.
fn names_path(title: &str, path: &str) -> bool {
    !path.is_empty()
        && title.match_indices(path).any(|(at, _)| {
            let end = at + path.len();
            (at == 0 || title[..at].ends_with(' '))
                && (end == title.len() || title[end..].starts_with(' '))
        })
}

/// Whether the path row of `diff` does not show: the title of its tool call
/// names its path.
fn path_row_hidden(call: &ToolCall, diff: &crate::model::Diff, cwd: Option<&Path>) -> bool {
    names_path(call.label(), &diff::display_path(&diff.path, cwd))
}

/// The facts after the title, in order: the diff counts, the new file fact,
/// the exit status and the permission fact.
fn facts(call: &ToolCall, ctx: ItemContext<'_>, options: RenderOptions) -> Vec<Fact> {
    let mut facts = Vec::new();
    if let Some((added, removed)) = call_counts(call) {
        facts.push(Fact::Diff(added, removed));
    }
    let new_file = call.content.iter().any(|item| {
        matches!(item, ToolContent::Diff(diff)
            if diff.old_text.is_none() && path_row_hidden(call, diff, ctx.session_cwd))
    });
    if new_file {
        facts.push(Fact::Text("new file".to_owned()));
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
    if let Some(outcome) = &call.permission {
        facts.push(Fact::Text(permission_fact(outcome, options.display())));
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

/// The fact at the right edge of a row that waits for the user: the
/// `pending` icon and `waits for you`, with the role `attention`.
fn waiting_fact(options: RenderOptions) -> Vec<TranscriptSpan> {
    let attention = SpanStyle::role(SpanRole::Attention);
    vec![
        TranscriptSpan::new(Icon::Pending.glyph(options.icons), attention),
        TranscriptSpan::new(" waits for you", attention),
    ]
}

/// The fact at the right edge: the status icon and the duration.
fn status_fact(
    status: ToolStatus,
    duration: Option<String>,
    options: RenderOptions,
) -> Vec<TranscriptSpan> {
    let (symbol, role) = mark(status, options.icons, options.spinner);
    let mut spans = vec![TranscriptSpan::new(symbol, SpanStyle::role(role))];
    if let Some(duration) = duration {
        spans.push(TranscriptSpan::new(
            format!(" {duration}"),
            SpanStyle::role(SpanRole::TextDim),
        ));
    }
    spans
}

/// The bar of attention in column 0 of a row that waits for the user.
fn attention_bar(options: RenderOptions) -> TranscriptSpan {
    let bar = if options.ascii { "|" } else { "\u{258c}" };
    TranscriptSpan::new(bar, SpanStyle::role(SpanRole::Attention).as_chrome())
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

/// The last part of a path.
fn last_part(path: &Path) -> String {
    path.file_name()
        .unwrap_or(path.as_os_str())
        .to_string_lossy()
        .into_owned()
}

/// The name of a tool call: the last part of the path of its first diff, or
/// of its first location. An `execute` tool call has its command. With none
/// of them, the title. `lott` does not read the raw input.
pub(crate) fn call_name(call: &ToolCall, session: &Session, display: DisplayOptions) -> String {
    let command = || {
        let terminal = call.content.iter().find_map(|item| match item {
            ToolContent::Terminal(id) => session.terminals.get(id).and_then(|t| t.command.clone()),
            _ => None,
        });
        terminal.or_else(|| {
            session
                .requests
                .iter()
                .find_map(|request| match &request.kind {
                    RequestKind::Permission {
                        tool_call: Some(id),
                        details: Some(details),
                        ..
                    } if *id == call.id => details.command.as_ref().map(|(text, _)| text.clone()),
                    _ => None,
                })
        })
    };
    let from_diff = call.content.iter().find_map(|item| match item {
        ToolContent::Diff(diff) => Some(last_part(&diff.path)),
        ToolContent::Patch(patch) => patch.changes.first().map(|change| last_part(&change.path)),
        _ => None,
    });
    let text = if call.kind == ToolKind::Execute {
        command()
    } else {
        from_diff.or_else(|| call.locations.first().map(|place| last_part(&place.path)))
    };
    match text {
        Some(text) => clean_single_line_with(&text, TextPlace::Plain, display),
        None => clean_single_line_with(
            call.label(),
            TextPlace::for_tool_call_title(&call.kind),
            display,
        ),
    }
}

/// The tool calls of the Explored row or of the run row from the item
/// `first` to the item `last`.
pub(super) fn group_calls(
    session: &Session,
    first: usize,
    last: usize,
    run: bool,
) -> Vec<&ToolCall> {
    let items = session.timeline.items();
    items[first.min(items.len())..=last.min(items.len().saturating_sub(1))]
        .iter()
        .filter_map(|item| match item {
            // A hidden `think` tool call between two reads is not in the row.
            crate::model::Item::ToolCall(call) if groups(&call.kind, run) => Some(call),
            _ => None,
        })
        .collect()
}

/// The counts of the diffs of a tool call.
fn call_counts(call: &ToolCall) -> Option<(usize, usize)> {
    let mut total = None;
    for item in &call.content {
        let counts = match item {
            ToolContent::Diff(diff) => diff::counts(diff),
            ToolContent::Patch(patch) => diff::patch_counts(patch),
            _ => None,
        };
        if let Some((added, removed)) = counts {
            let (a, r) = total.unwrap_or((0, 0));
            total = Some((a + added, r + removed));
        }
    }
    total
}

/// The count of `n` things, such as `1 file` or `2 files`.
fn count_words(count: usize, one: &str, many: &str) -> String {
    match count {
        1 => format!("1 {one}"),
        count => format!("{count} {many}"),
    }
}

/// The words of an Explored row, cut to `room` columns: `Explored` and the
/// counts, or `Exploring` and the name of the newest open tool call.
fn explored_words(
    calls: &[&ToolCall],
    session: &Session,
    room: usize,
    options: RenderOptions,
) -> TranscriptSpan {
    let display = options.display();
    let (text, role) = match calls.iter().rev().find(|call| call.status.is_open()) {
        Some(open) => (
            format!("Exploring {}", call_name(open, session, display)),
            SpanRole::Text,
        ),
        None => {
            let count = |kind: ToolKind| calls.iter().filter(|call| call.kind == kind).count();
            let counts: Vec<String> = [
                (count(ToolKind::Read), "file", "files"),
                (count(ToolKind::Search), "search", "searches"),
                (count(ToolKind::Fetch), "page", "pages"),
            ]
            .into_iter()
            .filter(|(count, _, _)| *count > 0)
            .map(|(count, one, many)| count_words(count, one, many))
            .collect();
            (
                format!("Explored {}", counts.join(", ")),
                SpanRole::ToolText,
            )
        }
    };
    TranscriptSpan::new(
        truncate_to_width_ellipsis(&text, room.max(1), display),
        SpanStyle::role(role),
    )
}

/// The words of a run row as spans: the segments that count 1 or more, with
/// `, ` between them. `N running` has the role `accent`, `N failed` the role
/// `error`, and each other character the role `tool_text`. Words that do not
/// fit in `room` columns end with `…`.
fn run_words(calls: &[&ToolCall], room: usize, options: RenderOptions) -> Vec<TranscriptSpan> {
    let count = |test: &dyn Fn(&ToolCall) -> bool| calls.iter().filter(|call| test(call)).count();
    let kind = |kind: ToolKind| count(&|call: &ToolCall| call.kind == kind);
    let other = count(&|call: &ToolCall| {
        matches!(
            call.kind,
            ToolKind::Other | ToolKind::SwitchMode | ToolKind::Think | ToolKind::Unknown(_)
        )
    });
    let explored: Vec<String> = [
        (kind(ToolKind::Read), "file", "files"),
        (kind(ToolKind::Search), "search", "searches"),
        (kind(ToolKind::Fetch), "page", "pages"),
    ]
    .into_iter()
    .filter(|(count, _, _)| *count > 0)
    .map(|(count, one, many)| count_words(count, one, many))
    .collect();
    let mut segments: Vec<(String, SpanRole)> = [
        (kind(ToolKind::Edit), "edited", "file", "files"),
        (kind(ToolKind::Delete), "deleted", "file", "files"),
        (kind(ToolKind::Move), "moved", "file", "files"),
        (kind(ToolKind::Execute), "ran", "command", "commands"),
        (other, "used", "tool", "tools"),
    ]
    .into_iter()
    .filter(|(count, ..)| *count > 0)
    .map(|(count, verb, one, many)| {
        (
            format!("{verb} {}", count_words(count, one, many)),
            SpanRole::ToolText,
        )
    })
    .collect();
    if !explored.is_empty() {
        segments.push((
            format!("explored {}", explored.join(", ")),
            SpanRole::ToolText,
        ));
    }
    let running = count(&|call: &ToolCall| call.status.is_open());
    if running > 0 {
        segments.push((format!("{running} running"), SpanRole::Accent));
    }
    let failed = count(&|call: &ToolCall| call.status == ToolStatus::Failed);
    if failed > 0 {
        segments.push((format!("{failed} failed"), SpanRole::Error));
    }
    if let Some((first, _)) = segments.first_mut() {
        let mut chars = first.chars();
        if let Some(letter) = chars.next() {
            *first = letter.to_uppercase().chain(chars).collect();
        }
    }
    let mut parts: Vec<(String, SpanRole)> = Vec::new();
    for (at, segment) in segments.into_iter().enumerate() {
        if at > 0 {
            parts.push((", ".to_owned(), SpanRole::ToolText));
        }
        parts.push(segment);
    }
    cut_spans(parts, room.max(1), options)
}

/// The spans of `parts`, cut to `room` columns with `…` at the end. The `…`
/// has the role of the part where the cut is.
fn cut_spans(
    parts: Vec<(String, SpanRole)>,
    room: usize,
    options: RenderOptions,
) -> Vec<TranscriptSpan> {
    let display = options.display();
    let whole: String = parts.iter().map(|(text, _)| text.as_str()).collect();
    let cut = truncate_to_width_ellipsis(&whole, room, display);
    let mut kept = cut.chars().count();
    let mut tail = String::new();
    if cut != whole {
        // The cut text is a start of the text and then the ellipsis.
        let ellipsis = if display.ascii { "..." } else { "\u{2026}" };
        let start = cut.strip_suffix(ellipsis).unwrap_or(&cut);
        kept = start.chars().count();
        tail = cut[start.len()..].to_owned();
    }
    let mut spans = Vec::new();
    for (text, role) in parts {
        if kept == 0 {
            if !tail.is_empty() {
                spans.push(TranscriptSpan::new(
                    std::mem::take(&mut tail),
                    SpanStyle::role(role),
                ));
            }
            break;
        }
        let length = text.chars().count();
        if length <= kept {
            kept -= length;
            spans.push(TranscriptSpan::new(text, SpanStyle::role(role)));
            continue;
        }
        let mut part: String = text.chars().take(kept).collect();
        part.push_str(&std::mem::take(&mut tail));
        spans.push(TranscriptSpan::new(part, SpanStyle::role(role)));
        break;
    }
    if !tail.is_empty() {
        let role = spans
            .last()
            .map_or(SpanRole::ToolText, |span| span.style.role);
        spans.push(TranscriptSpan::new(tail, SpanStyle::role(role)));
    }
    spans
}

/// The start of the work of a tool call.
fn started(call: &ToolCall) -> Option<Instant> {
    call.timing.started.or(call.timing.first)
}

/// The duration of the tool calls of an Explored row. It is the time from
/// the first start to the last final status, less the time that the user
/// took to answer. While a tool call works it is the time since the first
/// start, in whole seconds.
fn group_duration(calls: &[&ToolCall], now: Option<Instant>) -> Option<String> {
    let start = calls.iter().filter_map(|call| started(call)).min()?;
    let waited: Duration = calls.iter().map(|call| call.timing.waited).sum();
    // A tool call that `lott` stopped has no duration, and a tool call from a
    // replay has none. So has their row.
    if calls
        .iter()
        .any(|call| call.status == ToolStatus::Stopped || call.timing.replayed)
    {
        return None;
    }
    let open = calls.iter().any(|call| !call.status.is_final());
    if open {
        return elapsed_fact(open_seconds(calls, now)?);
    }
    let mut end = start;
    for call in calls {
        let duration = call.timing.duration?;
        end = end.max(started(call)? + duration + call.timing.waited);
    }
    format_duration(end.saturating_duration_since(start).saturating_sub(waited))
}

/// The time in whole seconds since the first start of the tool calls, less the
/// time that the user took to answer.
pub(super) fn open_seconds(calls: &[&ToolCall], now: Option<Instant>) -> Option<u64> {
    let start = calls.iter().filter_map(|call| started(call)).min()?;
    let waited: Duration = calls.iter().map(|call| call.timing.waited).sum();
    let elapsed = now?.saturating_duration_since(start);
    Some(elapsed.saturating_sub(waited).as_secs())
}

/// The status of an Explored row: the first row of the status table that applies.
fn group_status(calls: &[&ToolCall]) -> ToolStatus {
    let has = |status: ToolStatus| calls.iter().any(|call| call.status == status);
    [
        ToolStatus::InProgress,
        ToolStatus::Pending,
        ToolStatus::Paused,
        ToolStatus::Failed,
        ToolStatus::Cancelled,
        ToolStatus::Stopped,
    ]
    .into_iter()
    .find(|status| has(*status))
    .unwrap_or(ToolStatus::Completed)
}

/// Whether a permission request of the tool call `id` waits for the user.
pub(crate) fn waits_for_user(session: &Session, id: &ToolCallId) -> bool {
    session.requests.iter().any(|request| {
        matches!(&request.kind, RequestKind::Permission { tool_call: Some(call), .. } if call == id)
    })
}

/// The Explored row or the run row: the words, and the status and the
/// duration at the right edge. A row that waits for the user has the bar of
/// attention.
fn explored_row(
    ctx: ItemContext<'_>,
    first: usize,
    last: usize,
    run: bool,
    options: RenderOptions,
) -> TranscriptRow {
    let calls = group_calls(ctx.session, first, last, run);
    let waits = calls
        .iter()
        .any(|call| waits_for_user(ctx.session, &call.id));
    let fact = if waits {
        waiting_fact(options)
    } else {
        status_fact(
            group_status(&calls),
            group_duration(&calls, ctx.now),
            options,
        )
    };
    let room = options.width.saturating_sub(fact_room(&fact));
    let words = if run {
        run_words(&calls, room, options)
    } else {
        vec![explored_words(&calls, ctx.session, room, options)]
    };
    let mut row = TranscriptRow::from_spans(words, RowBg::None, 0);
    row.fact = fact;
    row.explored = true;
    if waits {
        row.bar = Some(attention_bar(options));
    }
    row
}

/// Render one tool call into rows.
pub(crate) fn render_tool_call(
    call: &ToolCall,
    ctx: ItemContext<'_>,
    detail: Detail,
    role: ExploreRole,
    options: RenderOptions,
) -> Vec<TranscriptRow> {
    if options.width == 0 {
        return Vec::new();
    }
    if call.kind == ToolKind::Think && !role.in_run() {
        return super::blocks::render_think_call(call, ctx);
    }
    let mut rows = Vec::new();
    let mut body = Vec::new();
    match role {
        ExploreRole::Lead {
            first,
            last,
            open,
            run: true,
        }
        | ExploreRole::Member {
            first,
            last,
            open,
            run: true,
        } => {
            if matches!(role, ExploreRole::Lead { .. }) {
                rows.push(explored_row(ctx, first, last, true, options));
            }
            // A folded run row shows no child row and no body. A child row
            // that the user showed has the full detail of its tool call.
            if open {
                if detail == Detail::Full {
                    rows.extend(shown_child_rows(call, ctx, options));
                    body = render_body(call, ctx, Detail::Full, false, options);
                } else {
                    rows.push(child_row(call, ctx, options));
                }
            }
        }
        ExploreRole::Lead {
            first, last, open, ..
        }
        | ExploreRole::Member {
            first, last, open, ..
        } => {
            if matches!(role, ExploreRole::Lead { .. }) {
                rows.push(explored_row(ctx, first, last, false, options));
            }
            if open {
                // The child rows touch. The failed content of the row follows
                // its last child row.
                rows.push(child_row(call, ctx, options));
                let calls = group_calls(ctx.session, first, last, false);
                if calls.last().is_some_and(|newest| newest.id == call.id) {
                    for failed in calls {
                        body.extend(render_body(failed, ctx, Detail::Compact, true, options));
                    }
                }
            } else {
                body = render_body(call, ctx, Detail::Compact, true, options);
            }
        }
        ExploreRole::Outside => {
            let facts = facts(call, ctx, options);
            if detail == Detail::Full {
                rows.extend(full_row(call, ctx, &facts, options));
            } else {
                rows.push(compact_row(call, ctx, &facts, options));
            }
            body = render_body(call, ctx, detail, false, options);
        }
    }
    for row in &mut body {
        row.body = true;
    }
    // One empty row is above a body. A body with no row before it in this item
    // gets it from the space between the items.
    if !rows.is_empty() && !body.is_empty() {
        rows.push(TranscriptRow::empty());
    }
    rows.extend(body);
    rows
}

/// The fact at the right edge of the row of one tool call: `waits for you`
/// while its permission request waits, else its status and its duration.
fn call_fact(call: &ToolCall, ctx: ItemContext<'_>, options: RenderOptions) -> Vec<TranscriptSpan> {
    if waits_for_user(ctx.session, &call.id) {
        return waiting_fact(options);
    }
    status_fact(
        call.status,
        call.duration().and_then(format_duration),
        options,
    )
}

/// The icon of the child row of a tool call: the icon of its kind, and the
/// thought icon for a `think` tool call. It has the role `gutter`.
fn child_icon(call: &ToolCall, options: RenderOptions) -> TranscriptSpan {
    let icon = match call.kind {
        ToolKind::Think => Icon::Thought,
        _ => Icon::of_kind(&call.kind),
    };
    TranscriptSpan::new(icon.glyph(options.icons), SpanStyle::role(SpanRole::Gutter))
}

/// The child row of a tool call of an opened Explored row or run row: the
/// kind icon, the title and the facts, and the status and the duration at
/// the right edge.
fn child_row(call: &ToolCall, ctx: ItemContext<'_>, options: RenderOptions) -> TranscriptRow {
    let display = options.display();
    let text = SpanStyle::role(SpanRole::ToolText);
    let fact = status_fact(
        call.status,
        call.duration().and_then(format_duration),
        options,
    );
    let facts = fact_spans(&facts(call, ctx, options), options);
    let mut spans = vec![child_icon(call, options), TranscriptSpan::new(" ", text)];
    let taken = spans_width(&spans) + spans_width(&facts) + fact_room(&fact);
    let title = row_title(call, display);
    let title =
        truncate_to_width_ellipsis(&title, options.width.saturating_sub(taken).max(1), display);
    spans.push(TranscriptSpan::new(title, text));
    spans.extend(facts);
    let mut row = TranscriptRow::from_spans(spans, RowBg::None, 0);
    row.fact = fact;
    row
}

/// The rows of a shown child row of a run row: the kind icon, and the full
/// title, wrapped, with the facts after its last line. The status and the
/// duration are at the right edge of the first row.
fn shown_child_rows(
    call: &ToolCall,
    ctx: ItemContext<'_>,
    options: RenderOptions,
) -> Vec<TranscriptRow> {
    let display = options.display();
    let text = SpanStyle::role(SpanRole::ToolText);
    let fact = status_fact(
        call.status,
        call.duration().and_then(format_duration),
        options,
    );
    let title = if call.kind == ToolKind::SwitchMode && call.mode_from.is_some() {
        row_title(call, display)
    } else {
        // A line break of the title shows as a space: the title is one line
        // that wraps.
        clean_multiline_with(
            call.label(),
            TextPlace::for_tool_call_title(&call.kind),
            display,
        )
        .replace('\n', " ")
    };
    let mut spans = vec![TranscriptSpan::new(title, text)];
    spans.extend(fact_spans(&facts(call, ctx, options), options));
    let first = [child_icon(call, options), TranscriptSpan::new(" ", text)];
    let rest = indent_spans(2);
    let width = options.width.saturating_sub(fact_room(&fact)).max(1);
    let (mut rows, _) = wrap_words_prefixed(&spans, width, &first, &rest, RowBg::None, 0, true);
    if let Some(row) = rows.first_mut() {
        // The icon is not chrome: it has the role of the gutter.
        if let Some(icon) = row.spans.first_mut() {
            icon.style.chrome = false;
        }
        row.fact = fact;
    }
    rows
}

/// The title of a tool row in one line. A `switch_mode` tool call has the
/// names of the two modes, or the old name and the arrow until the update.
fn row_title(call: &ToolCall, display: DisplayOptions) -> String {
    if call.kind == ToolKind::SwitchMode
        && let Some(from) = &call.mode_from
    {
        let arrow = if display.ascii { "->" } else { "→" };
        let from = clean_single_line_with(from, TextPlace::Plain, display);
        return match &call.mode_to {
            Some(to) => {
                let to = clean_single_line_with(to, TextPlace::Plain, display);
                format!("{from} {arrow} {to}")
            }
            None => format!("{from} {arrow}"),
        };
    }
    clean_single_line_with(
        call.label(),
        TextPlace::for_tool_call_title(&call.kind),
        display,
    )
}

/// The tool row in one line: the title and the facts. A title that does not
/// fit ends with `…`, and the facts stay. The status and the duration are at
/// the right edge. The kind icon is in the gutter.
fn compact_row(
    call: &ToolCall,
    ctx: ItemContext<'_>,
    facts: &[Fact],
    options: RenderOptions,
) -> TranscriptRow {
    let display = options.display();
    let title = row_title(call, display);
    let fact = call_fact(call, ctx, options);
    let facts = fact_spans(facts, options);
    let taken = spans_width(&facts) + fact_room(&fact);
    let title =
        truncate_to_width_ellipsis(&title, options.width.saturating_sub(taken).max(1), display);
    let mut spans = vec![TranscriptSpan::new(
        title,
        SpanStyle::role(SpanRole::ToolText),
    )];
    spans.extend(facts);
    let mut row = TranscriptRow::from_spans(spans, RowBg::None, 0);
    row.fact = fact;
    if waits_for_user(ctx.session, &call.id) {
        row.bar = Some(attention_bar(options));
    }
    row
}

/// The tool row in full detail: the full title, wrapped, and the facts after
/// its last line.
fn full_row(
    call: &ToolCall,
    ctx: ItemContext<'_>,
    facts: &[Fact],
    options: RenderOptions,
) -> Vec<TranscriptRow> {
    let display = options.display();
    let title = if call.kind == ToolKind::SwitchMode && call.mode_from.is_some() {
        row_title(call, display)
    } else {
        clean_multiline_with(
            call.label(),
            TextPlace::for_tool_call_title(&call.kind),
            display,
        )
    };
    let fact = call_fact(call, ctx, options);
    let width = options.width.saturating_sub(fact_room(&fact)).max(1);
    let text = SpanStyle::role(SpanRole::ToolText);
    let mut lines: Vec<&str> = title.split('\n').collect();
    let last = lines.pop().unwrap_or("");
    let mut rows = Vec::new();
    let mut cursor = 0;
    let fact_spans = fact_spans(facts, options);
    let mut push_line = |line: &str, extra: Vec<TranscriptSpan>| {
        let mut spans = vec![TranscriptSpan::new(line, text)];
        spans.extend(extra);
        let (wrapped, next) =
            wrap_words_prefixed(&spans, width, &[], &[], RowBg::None, cursor, true);
        cursor = next + 1;
        rows.extend(wrapped);
    };
    for line in lines {
        push_line(line, Vec::new());
    }
    push_line(last, fact_spans);
    if let Some(first) = rows.first_mut() {
        first.fact = fact;
        if waits_for_user(ctx.session, &call.id) {
            first.bar = Some(attention_bar(options));
        }
    }
    rows
}

/// The rows of the body of a tool call, from column 6.
///
/// A tool row shows its output, its diffs and its `session` line, and full
/// detail adds the rest. A tool call of an Explored row shows only the
/// content of a failure.
fn render_body(
    call: &ToolCall,
    ctx: ItemContext<'_>,
    detail: Detail,
    in_group: bool,
    options: RenderOptions,
) -> Vec<TranscriptRow> {
    let failed = call.status == ToolStatus::Failed;
    if in_group && !failed {
        return Vec::new();
    }
    let inner = RenderOptions {
        width: options.width.saturating_sub(2).max(1),
        ..options
    };
    let rejected = call
        .permission
        .as_ref()
        .is_some_and(PermissionOutcome::is_rejection);
    let dim_diff = matches!(call.status, ToolStatus::Failed | ToolStatus::Cancelled) || rejected;
    let style = DiffStyle {
        options: inner,
        cwd: ctx.session_cwd,
        dim: dim_diff,
    };
    let full = detail == Detail::Full;
    // The output lines that show. `None`: each line.
    let limit = if full {
        None
    } else if failed {
        Some(options.failed_output_lines)
    } else if options.tool_output_lines == 0 {
        Some(if call.status.is_open() {
            OPEN_OUTPUT_LINES
        } else {
            0
        })
    } else {
        Some(options.tool_output_lines)
    };
    let shows_output = limit != Some(0);
    // The band shows the diff of its tool call, and the transcript shows it once.
    let show_diff = !in_group && ctx.band_diff != Some(&call.id);
    let mut out = Vec::new();
    for item in &call.content {
        match item {
            ToolContent::Diff(diff) if show_diff => {
                let mut rows = diff::render_diff(diff, style);
                if path_row_hidden(call, diff, ctx.session_cwd) {
                    rows.header.clear();
                }
                out.extend(diff_rows(rows, full, inner));
            }
            ToolContent::Patch(patch) if show_diff => {
                out.extend(diff_rows(diff::render_patch(patch, style), full, inner))
            }
            ToolContent::Diff(_) | ToolContent::Patch(_) => {}
            ToolContent::Terminal(id) if shows_output => out.extend(terminal_rows(
                ctx.terminals.get(id),
                ctx.session_cwd,
                limit,
                true,
                inner,
            )),
            ToolContent::Session(_) if in_group => {}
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
            ToolContent::Content(block) if shows_output => {
                out.extend(compact_block(block, limit.unwrap_or(usize::MAX), inner))
            }
            ToolContent::Unsupported { type_name } if shows_output => {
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
            ToolContent::Terminal(_)
            | ToolContent::Content(_)
            | ToolContent::Unsupported { .. } => {}
        }
    }
    if full && !in_group {
        out.extend(full_extras(call, ctx, inner));
    }
    let lead = indent_spans(2);
    for row in &mut out {
        row.spans.splice(0..0, lead.iter().cloned());
    }
    out
}

/// The start of a row of a body: `indent` spaces.
fn indent_spans(indent: usize) -> Vec<TranscriptSpan> {
    vec![TranscriptSpan::new(
        " ".repeat(indent),
        SpanStyle::default().as_chrome(),
    )]
}

/// Rows of a diff: the header, and the body with the limit of compact detail.
/// The row under a cut diff names the key of the review.
fn diff_rows(rows: DiffRows, full: bool, options: RenderOptions) -> Vec<TranscriptRow> {
    let mut out = rows.header;
    let total = rows.body.len();
    let limit = if full { total } else { options.diff_lines };
    for lines in rows.body.into_iter().take(limit) {
        out.extend(lines);
    }
    if total > limit {
        let mut more = more_row(total - limit, options);
        if let Some(key) = options.review_key {
            let dot = if options.ascii { " - " } else { " · " };
            more.spans.push(TranscriptSpan::new(
                format!("{dot}{} review", key.hint_label()),
                SpanStyle::dim().as_chrome(),
            ));
        }
        out.push(more);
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

/// A content block in compact detail: the last `limit` lines of a text, with
/// the row `… +N lines` above them, or the one display line of another block.
fn compact_block(block: &ContentBlock, limit: usize, options: RenderOptions) -> Vec<TranscriptRow> {
    match block {
        ContentBlock::Text(text) => {
            // The limit counts source lines. Each line has its own Markdown styling.
            let clean = clean_multiline_with(text, TextPlace::Plain, options.display());
            let lines: Vec<&str> = clean.lines().collect();
            let hidden = lines.len().saturating_sub(limit);
            let mut rows = Vec::new();
            if hidden > 0 {
                rows.push(more_row(hidden, options));
            }
            for line in &lines[hidden..] {
                let line_rows =
                    render_markdown(line, SpanStyle::role(SpanRole::Text), options, 0).0;
                // An empty source line keeps its row.
                if line_rows.is_empty() {
                    rows.push(TranscriptRow::empty());
                } else {
                    rows.extend(line_rows);
                }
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

/// The rows of a display terminal. With a `limit`, its last output lines
/// with the row `… +N lines` above them. With none, the command, the
/// directory, each output line and the exit line.
fn terminal_rows(
    terminal: Option<&Terminal>,
    cwd: Option<&Path>,
    limit: Option<usize>,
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
    let Some(limit) = limit else {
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
    };
    let lines = output_styled(terminal, options);
    let hidden = lines.len().saturating_sub(limit);
    if hidden > 0 {
        rows.push(more_row(hidden, options));
    }
    rows.extend(styled_rows(&lines[hidden..], options));
    rows
}

/// The locations and the raw data of full detail.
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
    rows.extend(raw_sections(call, options));
    rows
}

/// The raw input under the heading `Input` and the raw output under `Output`.
fn raw_sections(call: &ToolCall, options: RenderOptions) -> Vec<TranscriptRow> {
    let mut rows = Vec::new();
    if let Some(raw) = &call.raw_input {
        rows.extend(plain_rows(
            &["Input".to_owned()],
            SpanStyle::default().with_bold(),
            options,
        ));
        rows.extend(cut_rows(input_lines(raw), options));
    }
    if let Some(raw) = &call.raw_output {
        rows.extend(plain_rows(
            &["Output".to_owned()],
            SpanStyle::default().with_bold(),
            options,
        ));
        rows.extend(cut_rows(json_lines(raw), options));
    }
    rows
}

/// Raw JSON with 2 spaces of indent.
fn json_lines(raw: &str) -> Vec<String> {
    serde_json::from_str::<serde_json::Value>(raw)
        .ok()
        .and_then(|value| serde_json::to_string_pretty(&value).ok())
        .unwrap_or_else(|| raw.to_owned())
        .lines()
        .map(str::to_owned)
        .collect()
}

/// The lines of a raw input: one `<key>: <value>` line for each member of an
/// object. An object or a list as a value shows as indented JSON under
/// `<key>:`. Another raw value shows as JSON.
fn input_lines(raw: &str) -> Vec<String> {
    let Ok(serde_json::Value::Object(members)) = serde_json::from_str::<serde_json::Value>(raw)
    else {
        return json_lines(raw);
    };
    let mut lines = Vec::new();
    for (key, value) in members {
        match value {
            serde_json::Value::Object(_) | serde_json::Value::Array(_) => {
                lines.push(format!("{key}:"));
                let pretty = serde_json::to_string_pretty(&value).unwrap_or_default();
                lines.extend(pretty.lines().map(str::to_owned));
            }
            serde_json::Value::String(text) => lines.push(format!("{key}: {text}")),
            other => lines.push(format!("{key}: {other}")),
        }
    }
    lines
}

/// The rows of raw lines, cut at 100 lines with `… +N lines`.
fn cut_rows(lines: Vec<String>, options: RenderOptions) -> Vec<TranscriptRow> {
    let text = clean_multiline_with(&lines.join("\n"), TextPlace::Plain, options.display());
    let lines: Vec<String> = text.lines().map(str::to_owned).collect();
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
                None,
                !shown_as_subject,
                options,
            ));
        }
    }
    if let Some(call) = call {
        detail.extend(raw_sections(call, options));
    }
    RequestRows { subject, detail }
}
