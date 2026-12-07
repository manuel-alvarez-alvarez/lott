//! Rendering of tool calls: the row, the facts, the groups and the content
//! in compact and in full detail.

use std::path::Path;
use std::time::{Duration, Instant};

use crate::icons::{Icon, IconForm};
use crate::model::{
    ContentBlock, Item, RequestKind, Terminal, ToolCall, ToolContent, ToolKind, ToolStatus,
};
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

/// The place of an item in a run of tool calls.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum RunRole {
    /// The item is in no run: it is not a tool call, or the tool call shows
    /// its own rows for the search or the copy.
    #[default]
    Outside,
    /// The first tool call of a run. It shows the run row. `first` is its own
    /// place in the timeline, and `last` is the place of the last tool call of the run.
    Lead {
        first: usize,
        last: usize,
        open: bool,
    },
    /// A later tool call of a run.
    Member { open: bool },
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
    if let Some((added, removed)) = call_counts(call) {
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

/// The kind of a phrase of a run row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phrase {
    Explore,
    Edit,
    Delete,
    Move,
    Run,
    Fetch,
    Use,
}

impl Phrase {
    fn of(kind: &ToolKind) -> Phrase {
        match kind {
            ToolKind::Read | ToolKind::Search => Phrase::Explore,
            ToolKind::Edit => Phrase::Edit,
            ToolKind::Delete => Phrase::Delete,
            ToolKind::Move => Phrase::Move,
            ToolKind::Execute => Phrase::Run,
            ToolKind::Fetch => Phrase::Fetch,
            _ => Phrase::Use,
        }
    }

    /// The verb: the past form when each tool call of the phrase is done.
    fn verb(self, done: bool) -> &'static str {
        match (self, done) {
            (Phrase::Explore, true) => "explored",
            (Phrase::Explore, false) => "explores",
            (Phrase::Edit, true) => "edited",
            (Phrase::Edit, false) => "edits",
            (Phrase::Delete, true) => "deleted",
            (Phrase::Delete, false) => "deletes",
            (Phrase::Move, true) => "moved",
            (Phrase::Move, false) => "moves",
            (Phrase::Run, true) => "ran",
            (Phrase::Run, false) => "runs",
            (Phrase::Fetch, true) => "fetched",
            (Phrase::Fetch, false) => "fetches",
            (Phrase::Use, true) => "used",
            (Phrase::Use, false) => "uses",
        }
    }

    /// The words that count several tool calls of the phrase.
    fn many(self, count: usize) -> String {
        match self {
            Phrase::Explore | Phrase::Edit | Phrase::Delete | Phrase::Move => match count {
                1 => "1 file".to_owned(),
                _ => format!("{count} files"),
            },
            Phrase::Run => format!("{count} commands"),
            Phrase::Fetch => format!("{count} pages"),
            Phrase::Use => format!("{count} tools"),
        }
    }
}

/// The last part of a path.
fn last_part(path: &Path) -> String {
    path.file_name()
        .unwrap_or(path.as_os_str())
        .to_string_lossy()
        .into_owned()
}

/// The name of one tool call in a phrase: the last part of the path of its
/// first diff, or of its first location. An `execute` tool call has its
/// command first. With none of them, the title.
fn run_name(call: &ToolCall, ctx: ItemContext<'_>, options: RenderOptions) -> String {
    let command = || {
        let terminal = call.content.iter().find_map(|item| match item {
            ToolContent::Terminal(id) => ctx.terminals.get(id).and_then(|t| t.command.clone()),
            _ => None,
        });
        terminal.or_else(|| {
            ctx.session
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
    // An `execute` tool call names its command, or else its title.
    let text = if call.kind == ToolKind::Execute {
        command()
    } else {
        from_diff.or_else(|| call.locations.first().map(|place| last_part(&place.path)))
    };
    match text {
        Some(text) => clean_single_line_with(&text, TextPlace::Plain, options.display()),
        None => clean_single_line_with(
            call.label(),
            TextPlace::for_tool_call_title(&call.kind),
            options.display(),
        ),
    }
}

/// The tool calls of the run from the item `first` to the item `last`.
fn run_calls<'a>(ctx: ItemContext<'a>, first: usize, last: usize) -> Vec<&'a ToolCall> {
    ctx.session.timeline.items()[first..=last.min(ctx.session.timeline.items().len() - 1)]
        .iter()
        .filter_map(|item| match item {
            Item::ToolCall(call) => Some(call),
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

/// The sum of the counts of the diffs of tool calls. `None`: no tool call has a diff.
fn sum_counts<'a>(calls: impl Iterator<Item = &'a ToolCall>) -> Option<(usize, usize)> {
    calls.filter_map(call_counts).fold(None, |sum, (a, r)| {
        let (sa, sr) = sum.unwrap_or((0, 0));
        Some((sa + a, sr + r))
    })
}

/// The spans of the counts of a diff: ` +A −R`.
fn count_spans(
    added: usize,
    removed: usize,
    role: SpanRole,
    options: RenderOptions,
) -> Vec<TranscriptSpan> {
    let minus = if options.ascii { "-" } else { "−" };
    vec![
        TranscriptSpan::new(" ", SpanStyle::role(role)),
        TranscriptSpan::new(format!("+{added}"), SpanStyle::role(SpanRole::DiffAdded)),
        TranscriptSpan::new(" ", SpanStyle::role(role)),
        TranscriptSpan::new(
            format!("{minus}{removed}"),
            SpanStyle::role(SpanRole::DiffRemoved),
        ),
    ]
}

/// The words of a run row: one phrase for each kind, and ` · ` between them.
fn run_words(
    calls: &[&ToolCall],
    ctx: ItemContext<'_>,
    options: RenderOptions,
) -> Vec<TranscriptSpan> {
    let dot = if options.ascii { " - " } else { " · " };
    let mut order: Vec<Phrase> = Vec::new();
    for call in calls {
        let phrase = Phrase::of(&call.kind);
        if !order.contains(&phrase) {
            order.push(phrase);
        }
    }
    let mut spans = Vec::new();
    for (index, phrase) in order.into_iter().enumerate() {
        let of: Vec<&&ToolCall> = calls
            .iter()
            .filter(|call| Phrase::of(&call.kind) == phrase)
            .collect();
        let done = of
            .iter()
            .all(|call| call.status.is_final() || call.status == ToolStatus::Stopped);
        let role = if done {
            SpanRole::ToolText
        } else {
            SpanRole::Text
        };
        // Reads and searches count as files, and the others name one tool call.
        let object = match of.as_slice() {
            [one] if phrase != Phrase::Explore => run_name(one, ctx, options),
            many => phrase.many(many.len()),
        };
        if index > 0 {
            spans.push(TranscriptSpan::new(
                dot,
                SpanStyle::role(SpanRole::ToolText),
            ));
        }
        spans.push(TranscriptSpan::new(
            format!("{} {object}", phrase.verb(done)),
            SpanStyle::role(role),
        ));
        if phrase == Phrase::Edit
            && let Some((added, removed)) = sum_counts(of.iter().map(|call| **call))
        {
            spans.extend(count_spans(added, removed, role, options));
        }
    }
    spans
}

/// The words of a run row that has no room: the count of the tool calls and
/// the counts of the diffs.
fn narrow_words(calls: &[&ToolCall], room: usize, options: RenderOptions) -> Vec<TranscriptSpan> {
    let text = match calls.len() {
        1 => "1 tool call".to_owned(),
        count => format!("{count} tool calls"),
    };
    let mut spans = vec![TranscriptSpan::new(
        text,
        SpanStyle::role(SpanRole::ToolText),
    )];
    if let Some((added, removed)) = sum_counts(calls.iter().copied()) {
        spans.extend(count_spans(added, removed, SpanRole::ToolText, options));
    }
    if spans_width(&spans) > room {
        let whole: String = spans.iter().map(|span| span.text.as_str()).collect();
        let cut = truncate_to_width_ellipsis(&whole, room, options.display());
        return vec![TranscriptSpan::new(
            cut,
            SpanStyle::role(SpanRole::ToolText),
        )];
    }
    spans
}

/// The start of the work of a tool call.
fn started(call: &ToolCall) -> Option<Instant> {
    call.timing.started.or(call.timing.first)
}

/// The duration of a run. It is the time from the first start to the last final
/// status, less the time that the user took to answer. While a tool call
/// works it is the time since the first start, in whole seconds.
fn run_duration(calls: &[&ToolCall], now: Option<Instant>) -> Option<String> {
    let start = calls.iter().filter_map(|call| started(call)).min()?;
    let waited: Duration = calls.iter().map(|call| call.timing.waited).sum();
    // A tool call that `lott` stopped has no duration, and a tool call from a
    // replay has none. So has their run.
    if calls
        .iter()
        .any(|call| call.status == ToolStatus::Stopped || call.timing.replayed)
    {
        return None;
    }
    let open = calls.iter().any(|call| !call.status.is_final());
    if open {
        let seconds = now?
            .saturating_duration_since(start)
            .saturating_sub(waited)
            .as_secs();
        return match seconds {
            0 => None,
            1..=59 => Some(format!("{seconds}s")),
            seconds => format_duration(Duration::from_secs(seconds)),
        };
    }
    let mut end = start;
    for call in calls {
        let duration = call.timing.duration?;
        end = end.max(started(call)? + duration + call.timing.waited);
    }
    format_duration(end.saturating_duration_since(start).saturating_sub(waited))
}

/// The status of a run: the first row of the status table that applies.
fn run_status(calls: &[&ToolCall]) -> ToolStatus {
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

/// The tool call whose permission request is the first to wait for the user.
fn waiting_call(session: &crate::model::Session) -> Option<&crate::model::ToolCallId> {
    session
        .requests
        .iter()
        .find_map(|request| match &request.kind {
            RequestKind::Permission {
                tool_call: Some(id),
                ..
            } => Some(id),
            _ => None,
        })
}

/// The run row: the words of the run, and its status and its duration at the
/// right edge. A run that waits for the user has the bar of attention.
fn run_row(
    ctx: ItemContext<'_>,
    first: usize,
    last: usize,
    options: RenderOptions,
) -> TranscriptRow {
    let calls = run_calls(ctx, first, last);
    let waits = waiting_call(ctx.session).is_some_and(|id| calls.iter().any(|call| call.id == *id));
    let fact = if waits {
        let attention = SpanStyle::role(SpanRole::Attention);
        vec![
            TranscriptSpan::new(Icon::Pending.glyph(options.icons), attention),
            TranscriptSpan::new(" waits for you", attention),
        ]
    } else {
        let (symbol, role) = mark(run_status(&calls), options.icons, options.spinner);
        let mut spans = vec![TranscriptSpan::new(symbol, SpanStyle::role(role))];
        if let Some(duration) = run_duration(&calls, ctx.now) {
            spans.push(TranscriptSpan::new(
                format!(" {duration}"),
                SpanStyle::role(SpanRole::TextDim),
            ));
        }
        spans
    };
    let room = options.width.saturating_sub(fact_room(&fact));
    let words = run_words(&calls, ctx, options);
    let words = if spans_width(&words) <= room {
        words
    } else {
        narrow_words(&calls, room, options)
    };
    let mut row = TranscriptRow::from_spans(words, RowBg::None, 0);
    row.fact = fact;
    row.run = true;
    if waits {
        let bar = if options.ascii { "|" } else { "\u{258c}" };
        row.bar = Some(TranscriptSpan::new(
            bar,
            SpanStyle::role(SpanRole::Attention).as_chrome(),
        ));
    }
    row
}

/// Render one tool call into rows.
pub(crate) fn render_tool_call(
    call: &ToolCall,
    ctx: ItemContext<'_>,
    detail: Detail,
    role: RunRole,
    options: RenderOptions,
) -> Vec<TranscriptRow> {
    if options.width == 0 {
        return Vec::new();
    }
    let mut rows = Vec::new();
    let open = match role {
        RunRole::Lead { first, last, open } => {
            rows.push(run_row(ctx, first, last, options));
            open
        }
        RunRole::Member { open } => open,
        RunRole::Outside => true,
    };
    let hairline = open && role != RunRole::Outside;
    if open {
        let facts = facts(call, ctx);
        if detail == Detail::Full {
            rows.extend(full_row(call, &facts, hairline, options));
        } else {
            rows.push(compact_row(call, &facts, hairline, options));
        }
    }
    rows.extend(render_content(call, ctx, detail, open, hairline, options));
    rows
}

/// The hairline of an opened run, with the role `border`. It is not content.
fn hairline_span(options: RenderOptions) -> TranscriptSpan {
    TranscriptSpan::new(
        if options.ascii { "|" } else { "│" },
        SpanStyle::role(SpanRole::Border).as_chrome(),
    )
}

/// The start of a tool row: the hairline of an opened run when `hairline`,
/// the icon of the kind of the tool call and a space.
fn kind_spans(call: &ToolCall, hairline: bool, options: RenderOptions) -> Vec<TranscriptSpan> {
    let text = SpanStyle::role(SpanRole::ToolText);
    let mut spans = Vec::new();
    if hairline {
        spans.push(hairline_span(options));
        spans.push(TranscriptSpan::new(" ", text.as_chrome()));
    }
    spans.push(TranscriptSpan::new(
        Icon::of_kind(&call.kind).glyph(options.icons),
        text,
    ));
    spans.push(TranscriptSpan::new(" ", text));
    spans
}

/// The start of a later row of a tool row or of its detail: the hairline of
/// an opened run, and then `indent` spaces.
fn indent_spans(hairline: bool, indent: usize, options: RenderOptions) -> Vec<TranscriptSpan> {
    let mut spans = Vec::new();
    if hairline {
        spans.push(hairline_span(options));
        spans.push(TranscriptSpan::new(
            " ".repeat(indent.saturating_sub(1)),
            SpanStyle::default().as_chrome(),
        ));
    } else {
        spans.push(TranscriptSpan::new(
            " ".repeat(indent),
            SpanStyle::default().as_chrome(),
        ));
    }
    spans
}

/// The tool row in one line: the kind icon, the title and the facts. A title
/// that does not fit ends with `…`, and the facts stay. The status and the
/// duration are at the right edge.
fn compact_row(
    call: &ToolCall,
    facts: &[Fact],
    hairline: bool,
    options: RenderOptions,
) -> TranscriptRow {
    let display = options.display();
    let title = clean_single_line_with(
        call.label(),
        TextPlace::for_tool_call_title(&call.kind),
        display,
    );
    let fact = status_fact(call, options);
    let facts = fact_spans(facts, options);
    let mut spans = kind_spans(call, hairline, options);
    let taken = spans_width(&spans) + spans_width(&facts) + fact_room(&fact);
    let title =
        truncate_to_width_ellipsis(&title, options.width.saturating_sub(taken).max(1), display);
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
fn full_row(
    call: &ToolCall,
    facts: &[Fact],
    hairline: bool,
    options: RenderOptions,
) -> Vec<TranscriptRow> {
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
    let rest_prefix = indent_spans(hairline, if hairline { 4 } else { 2 }, options);
    let mut rows = Vec::new();
    let mut cursor = 0;
    let first_prefix = kind_spans(call, hairline, options);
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

/// Rows of the content of a tool call, behind the hairline of its tool row
/// in an opened run, or in column 6 under a folded run row.
///
/// A folded run shows only the exceptions: the content of a failed tool call,
/// the output of a terminal that runs and the line of a session. An opened
/// run adds the diffs, and full detail adds the rest.
fn render_content(
    call: &ToolCall,
    ctx: ItemContext<'_>,
    detail: Detail,
    open: bool,
    hairline: bool,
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
    let full = open && detail == Detail::Full;
    let failed = call.status == ToolStatus::Failed;
    // The band shows the diff of its tool call, and the transcript shows it once.
    let show_diff = open && ctx.band_diff != Some(&call.id);
    for item in &call.content {
        match item {
            ToolContent::Diff(diff) if show_diff => {
                out.extend(diff_rows(diff::render_diff(diff, style), full, inner))
            }
            ToolContent::Patch(patch) if show_diff => {
                out.extend(diff_rows(diff::render_patch(patch, style), full, inner))
            }
            ToolContent::Diff(_) | ToolContent::Patch(_) => {}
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
    let lead = indent_spans(hairline, 2, options);
    for row in &mut out {
        row.spans.splice(0..0, lead.iter().cloned());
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
