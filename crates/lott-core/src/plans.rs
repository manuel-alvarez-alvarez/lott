//! The plans of a session: the plan row of the live area and the plan view.
//!
//! A plan is not a timeline item. The functions here only read the plans
//! that the session holds.

use crate::State;
use crate::diagnostics::CopyRequest;
use crate::model::{EntryStatus, Plan, PlanEntry, PlanId, Priority, Session};
use crate::safety::{DisplayOptions, TextPlace, clean_path, clean_single_line_with, display_width};
use crate::shell::Overlay;
use crate::transcript::markdown::{parse_inline, render_markdown};
use crate::transcript::style::{RenderOptions, RowBg, SpanStyle, TranscriptRow, TranscriptSpan};
use crate::transcript::wrap::{truncate_spans_in_place, wrap_words_prefixed};

/// The most rows of the open form of a plan row.
const OPEN_ROWS: usize = 6;
/// The most entries or content rows below the head row of an open plan.
const OPEN_BODY: usize = OPEN_ROWS - 1;

/// The footer message and the text of the plan view when there is no plan.
pub const NO_PLAN: &str = "The agent sent no plan";
/// The footer message when the plan row went away and the plan view has the plan.
pub const PLAN_IN_VIEW: &str = "The plan view shows the plan";

/// Whether the plan shows in the live area.
fn shows_in_live_area(plan: &Plan) -> bool {
    match plan {
        Plan::Items(entries) => !entries.is_empty(),
        Plan::Markdown { .. } => true,
        Plan::Unknown { .. } => false,
    }
}

/// Whether the plan shows in the plan view.
pub(crate) fn shows_in_view(plan: &Plan) -> bool {
    match plan {
        Plan::Items(entries) => !entries.is_empty(),
        Plan::Markdown { .. } | Plan::Unknown { .. } => true,
    }
}

/// Whether the session has a plan that can show in the live area, with or
/// without its row.
pub(crate) fn has_live_plan(session: &Session) -> bool {
    session
        .plans
        .iter()
        .any(|(_, plan)| shows_in_live_area(plan))
}

/// The plans that have a row in the live area, with the plan of the row
/// last: the plan that changed last.
fn live_plans(session: &Session) -> Vec<(&PlanId, &Plan)> {
    session
        .plan_recent
        .iter()
        .filter(|id| !session.plan_gone.contains(id))
        .filter_map(|id| session.plan(id).map(|plan| (id, plan)))
        .filter(|(_, plan)| shows_in_live_area(plan))
        .collect()
}

/// Whether the session has a plan row, in any form.
pub(crate) fn has_row(session: &Session) -> bool {
    !live_plans(session).is_empty()
}

fn display(options: RenderOptions) -> DisplayOptions {
    options.display()
}

fn counts(entries: &[PlanEntry]) -> (usize, usize) {
    let done = entries
        .iter()
        .filter(|e| e.status == EntryStatus::Completed)
        .count();
    let total = entries
        .iter()
        .filter(|e| e.status != EntryStatus::Cancelled)
        .count();
    (done, total)
}

/// The index of the first entry in progress, or with none of the first
/// entry that is pending.
fn focus(entries: &[PlanEntry]) -> Option<usize> {
    entries
        .iter()
        .position(|e| e.status == EntryStatus::InProgress)
        .or_else(|| {
            entries
                .iter()
                .position(|e| matches!(e.status, EntryStatus::Pending | EntryStatus::Unknown(_)))
        })
}

fn mark(status: &EntryStatus, ascii: bool) -> &'static str {
    match (status, ascii) {
        (EntryStatus::InProgress, false) => "▸",
        (EntryStatus::InProgress, true) => "[>]",
        (EntryStatus::Completed, false) => "✓",
        (EntryStatus::Completed, true) => "[x]",
        (EntryStatus::Cancelled, false) => "⊘",
        (EntryStatus::Cancelled, true) => "[-]",
        (_, false) => "□",
        (_, true) => "[ ]",
    }
}

/// The style of the text of an entry: dim when completed, dim and struck
/// through when cancelled.
fn entry_style(status: &EntryStatus) -> SpanStyle {
    let mut style = SpanStyle::default();
    match status {
        EntryStatus::Completed => style.dim = true,
        EntryStatus::Cancelled => {
            style.dim = true;
            style.strike = true;
        }
        _ => {}
    }
    style
}

/// The priority mark and the content of an entry, as inline Markdown.
fn content_spans(entry: &PlanEntry, options: RenderOptions) -> Vec<TranscriptSpan> {
    let style = entry_style(&entry.status);
    let mut spans = Vec::new();
    let priority_mark = match entry.priority {
        Priority::High => Some("!"),
        Priority::Low if options.ascii => Some("v"),
        Priority::Low => Some("↓"),
        _ => None,
    };
    if let Some(priority_mark) = priority_mark {
        let mut mark_style = style;
        mark_style.strike = false;
        spans.push(TranscriptSpan::new(format!("{priority_mark} "), mark_style));
    }
    spans.extend(parse_inline(&entry.content, style, display(options)));
    spans
}

/// The mark of an entry and a space.
fn mark_span(entry: &PlanEntry, options: RenderOptions) -> TranscriptSpan {
    let mut style = entry_style(&entry.status);
    style.strike = false;
    TranscriptSpan::new(format!("{} ", mark(&entry.status, options.ascii)), style)
}

fn ellipsis(options: RenderOptions) -> &'static str {
    if options.ascii { "..." } else { "…" }
}

/// One row of `spans` that ends with an ellipsis when it is wider than `width`.
fn one_row(mut spans: Vec<TranscriptSpan>, options: RenderOptions) -> TranscriptRow {
    let width: usize = spans.iter().map(|s| display_width(&s.text)).sum();
    if width > options.width {
        let dots = ellipsis(options);
        let style = spans.last().map(|s| s.style).unwrap_or_default();
        let dots_width = if options.ascii { 3 } else { 1 };
        truncate_spans_in_place(&mut spans, options.width.saturating_sub(dots_width));
        spans.push(TranscriptSpan::new(dots, style));
    }
    TranscriptRow::from_spans(spans, RowBg::None, 0)
}

fn plain(text: impl Into<String>) -> TranscriptSpan {
    TranscriptSpan::plain(text)
}

fn others(count: usize) -> Option<TranscriptSpan> {
    match count {
        0 => None,
        1 => Some(plain(" (+1 plan)")),
        n => Some(plain(format!(" (+{n} plans)"))),
    }
}

/// The first line of a Markdown plan that is not empty, without its `#` marks.
fn first_line(content: &str, options: RenderOptions) -> Option<String> {
    let line = content.lines().find(|line| !line.trim().is_empty())?;
    let line = line.trim_start().trim_start_matches('#').trim_start();
    Some(clean_single_line_with(
        line,
        TextPlace::Plain,
        display(options),
    ))
}

/// The folded plan row.
fn folded(plan: &Plan, more: usize, options: RenderOptions) -> TranscriptRow {
    let mut spans = Vec::new();
    match plan {
        Plan::Items(entries) => {
            let (done, total) = counts(entries);
            spans.push(plain(format!("Plan {done}/{total}")));
            if let Some(entry) = focus(entries).map(|i| &entries[i]) {
                spans.push(plain(if options.ascii { " > " } else { " ▸ " }));
                spans.extend(content_spans(entry, options));
            }
        }
        Plan::Markdown { content, .. } => match first_line(content, options) {
            Some(line) => spans.push(plain(format!("Plan: {line}"))),
            None => spans.push(plain("Plan")),
        },
        Plan::Unknown { .. } => {}
    }
    spans.extend(others(more));
    one_row(spans, options)
}

/// The window of the entries of an open items plan.
fn window(entries: &[PlanEntry]) -> std::ops::Range<usize> {
    if entries.len() <= OPEN_BODY {
        return 0..entries.len();
    }
    let start = match focus(entries) {
        Some(index) => index.saturating_sub(1).min(entries.len() - OPEN_BODY),
        None => entries.len() - OPEN_BODY,
    };
    start..start + OPEN_BODY
}

/// The open form of a plan row.
fn open(plan: &Plan, more: usize, options: RenderOptions) -> Vec<TranscriptRow> {
    let mut rows = Vec::new();
    match plan {
        Plan::Items(entries) => {
            let (done, total) = counts(entries);
            let mut head = vec![plain(format!("Plan {done}/{total}"))];
            head.extend(others(more));
            rows.push(one_row(head, options));
            for entry in &entries[window(entries)] {
                let mut spans = vec![mark_span(entry, options)];
                spans.extend(content_spans(entry, options));
                rows.push(one_row(spans, options));
            }
        }
        Plan::Markdown { content, .. } => {
            let mut head = vec![plain("Plan")];
            head.extend(others(more));
            rows.push(one_row(head, options));
            let (body, _) = render_markdown(content, SpanStyle::default(), options, 0);
            if body.len() > OPEN_BODY {
                let hidden = body.len() - (OPEN_BODY - 1);
                rows.extend(body.into_iter().take(OPEN_BODY - 1));
                rows.push(one_row(
                    vec![plain(format!("{} +{hidden} lines", ellipsis(options)))],
                    options,
                ));
            } else {
                rows.extend(body);
            }
        }
        Plan::Unknown { .. } => {}
    }
    rows
}

/// The rows of the plans in the live area. Empty: no plan row.
pub(crate) fn live_rows(session: &Session, options: RenderOptions) -> Vec<TranscriptRow> {
    let plans = live_plans(session);
    let Some((_, plan)) = plans.last() else {
        return Vec::new();
    };
    let more = plans.len() - 1;
    if session.plan_open {
        open(plan, more, options)
    } else {
        vec![folded(plan, more, options)]
    }
}

/// One plan of the plan view.
pub(crate) struct ViewPlan {
    pub id: PlanId,
    pub rows: Vec<TranscriptRow>,
}

/// The plans of the plan view, in the order of their first update.
pub(crate) fn view_plans(session: &Session, options: RenderOptions) -> Vec<ViewPlan> {
    session
        .plans
        .iter()
        .filter(|(_, plan)| shows_in_view(plan))
        .map(|(id, plan)| ViewPlan {
            id: id.clone(),
            rows: view_rows(session, plan, options),
        })
        .collect()
}

fn view_rows(session: &Session, plan: &Plan, options: RenderOptions) -> Vec<TranscriptRow> {
    let width = options.width;
    match plan {
        Plan::Items(entries) => {
            let (done, total) = counts(entries);
            let separator = if options.ascii { "-" } else { "·" };
            let mut rows = vec![one_row(
                vec![plain(format!("Plan {separator} {done}/{total} done"))],
                options,
            )];
            for entry in entries {
                let first = {
                    let mut spans = vec![mark_span(entry, options)];
                    spans.extend(content_spans(entry, options));
                    spans
                };
                // The mark is the prefix. The content wraps under itself.
                let indent = display_width(&first[0].text);
                let rest = [plain(" ".repeat(indent))];
                let (wrapped, _) = wrap_words_prefixed(
                    &first[1..],
                    width,
                    &first[..1],
                    &rest,
                    RowBg::None,
                    0,
                    false,
                );
                rows.extend(wrapped);
            }
            rows
        }
        Plan::Markdown { content, path } => {
            let mut rows = vec![one_row(vec![plain("Plan")], options)];
            if let Some(path) = path {
                let shown = match &session.cwd {
                    Some(cwd) => path.strip_prefix(cwd).unwrap_or(path),
                    None => path,
                };
                rows.push(one_row(vec![plain(clean_path(shown))], options));
            }
            let (body, _) = render_markdown(content, SpanStyle::default(), options, 0);
            rows.extend(body);
            rows
        }
        Plan::Unknown { type_name } => {
            let text = clean_single_line_with(type_name, TextPlace::Plain, display(options));
            vec![one_row(
                vec![plain(format!("Plan of type {text} is not shown"))],
                options,
            )]
        }
    }
}

/// The text that `view.copy_item` copies for a plan, with its line count.
pub(crate) fn copy_text(plan: &Plan) -> Option<(String, usize)> {
    let text = match plan {
        Plan::Markdown { content, .. } => content.clone(),
        Plan::Items(entries) => entries
            .iter()
            .map(|entry| {
                let content = clean_single_line_with(
                    &entry.content,
                    TextPlace::Plain,
                    DisplayOptions::unicode(),
                );
                match entry.status {
                    EntryStatus::Completed => format!("- [x] {content}"),
                    EntryStatus::InProgress => format!("- [ ] {content} (in progress)"),
                    EntryStatus::Cancelled => format!("- [ ] {content} (cancelled)"),
                    _ => format!("- [ ] {content}"),
                }
            })
            .collect::<Vec<_>>()
            .join("\n"),
        Plan::Unknown { .. } => return None,
    };
    let lines = text.lines().count().max(1);
    Some((text, lines))
}

/// The cursor and the scroll of the plan view.
#[derive(Debug, Default)]
pub(crate) struct PlanViewState {
    /// The plan of the item cursor.
    cursor: Option<PlanId>,
    /// The position of that plan in the view at the last change.
    index: usize,
    /// The rows that the view scrolled past the cursor plan.
    scroll: usize,
}

/// What the plan view shows at a size.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PlanView {
    /// The rows that show. Empty with a `message`.
    pub rows: Vec<TranscriptRow>,
    /// The rows of the plan of the item cursor, among `rows`.
    pub cursor: Option<std::ops::Range<usize>>,
    /// The text that the view shows when the session has no plan.
    pub message: Option<&'static str>,
}

impl State {
    fn plan_options(&self, width: u16) -> RenderOptions {
        RenderOptions {
            width: usize::from(width),
            ascii: self.settings.ui.ascii,
            icons: self.icon_form(),
            show_time: false,
            utc_offset: 0,
            syntax_highlight: self.settings.transcript.syntax_highlight,
            diff_lines: usize::try_from(self.settings.transcript.diff_lines).unwrap_or(40),
            tool_output_lines: usize::try_from(self.settings.transcript.tool_output_lines)
                .unwrap_or(5),
            failed_output_lines: usize::try_from(self.settings.transcript.failed_output_lines)
                .unwrap_or(20),
            shell_output_lines: usize::try_from(self.settings.shell.output_lines).unwrap_or(5),
            review_key: None,
            spinner: None,
        }
    }

    /// The width of the plan view.
    fn plan_view_width(&self) -> u16 {
        self.screen.columns.max(1)
    }

    /// The rows of the plan view.
    fn plan_view_height(&self) -> usize {
        usize::from(self.screen.rows.saturating_sub(2)).max(1)
    }

    /// The rows of the plan row of the session on the main screen, for a
    /// live area of `width` columns. Empty: no plan row.
    pub fn plan_rows(&self, width: u16) -> Vec<TranscriptRow> {
        let Some(session) = self.on_screen() else {
            return Vec::new();
        };
        live_rows(session, self.plan_options(width))
    }

    /// `plan.toggle`.
    pub(crate) fn toggle_plan(&mut self) {
        let Some(session) = self.on_screen() else {
            return;
        };
        if has_row(session) {
            if let Some(session) = self.on_screen_mut() {
                session.plan_open = !session.plan_open;
            }
        } else if has_live_plan(session) {
            self.say(PLAN_IN_VIEW.to_owned());
        } else {
            self.say(NO_PLAN.to_owned());
        }
    }

    /// The IDs of the plans that the plan view shows.
    fn plan_view_ids(&self) -> Vec<PlanId> {
        self.on_screen()
            .map(|session| {
                session
                    .plans
                    .iter()
                    .filter(|(_, plan)| shows_in_view(plan))
                    .map(|(id, _)| id.clone())
                    .collect()
            })
            .unwrap_or_default()
    }

    /// `plan.view`.
    pub(crate) fn open_plan_view(&mut self) {
        let ids = self.plan_view_ids();
        let Some(first) = ids.first() else {
            self.say(NO_PLAN.to_owned());
            return;
        };
        self.plan_view = PlanViewState {
            cursor: Some(first.clone()),
            index: 0,
            scroll: 0,
        };
        self.views.open_overlay(Overlay::PlanView);
    }

    /// Keep the item cursor on its plan after an update. When the plan is
    /// gone, the cursor goes to the plan before it, or to the first plan.
    pub(crate) fn sync_plan_view(&mut self) {
        if self.views.overlay() != Some(Overlay::PlanView) {
            return;
        }
        let ids = self.plan_view_ids();
        let found = self
            .plan_view
            .cursor
            .as_ref()
            .and_then(|cursor| ids.iter().position(|id| id == cursor));
        let index = match found {
            Some(index) => index,
            None if ids.is_empty() => 0,
            None => self.plan_view.index.saturating_sub(1).min(ids.len() - 1),
        };
        if found.is_none() {
            self.plan_view.scroll = 0;
        }
        self.plan_view.cursor = ids.get(index).cloned();
        self.plan_view.index = index;
    }

    fn plan_view_rows(&self) -> Vec<ViewPlan> {
        let options = self.plan_options(self.plan_view_width());
        self.on_screen()
            .map(|session| view_plans(session, options))
            .unwrap_or_default()
    }

    /// The plan view at a size of `width` columns and `height` rows.
    pub fn plan_view(&self, width: u16, height: u16) -> PlanView {
        let options = self.plan_options(width.max(1));
        let plans = self
            .on_screen()
            .map(|session| view_plans(session, options))
            .unwrap_or_default();
        if plans.is_empty() {
            return PlanView {
                message: Some(NO_PLAN),
                ..PlanView::default()
            };
        }
        let mut rows = Vec::new();
        let mut span = 0..0;
        for (index, plan) in plans.into_iter().enumerate() {
            if index > 0 {
                rows.push(TranscriptRow::empty());
            }
            let start = rows.len();
            let is_cursor = self.plan_view.cursor.as_ref() == Some(&plan.id);
            rows.extend(plan.rows);
            if is_cursor {
                span = start..rows.len();
            }
        }
        let height = usize::from(height);
        let base = span.end.saturating_sub(height).min(span.start);
        let top = (base + self.plan_view.scroll).min(rows.len().saturating_sub(height));
        let end = (top + height).min(rows.len());
        let cursor = (span.start < end && span.end > top)
            .then(|| span.start.max(top) - top..span.end.min(end) - top);
        PlanView {
            rows: rows[top..end].to_vec(),
            cursor,
            message: None,
        }
    }

    /// A key of the plan view. Only the movement, the copy and the close
    /// actions have an effect.
    pub(crate) fn run_plan_view(&mut self, id: &str) {
        let ids = self.plan_view_ids();
        let Some(last) = ids.len().checked_sub(1) else {
            return;
        };
        let index = self.plan_view.index.min(last);
        let height = self.plan_view_height();
        let half = (height / 2).max(1);
        let moved = match id {
            "view.up" => Some(index.saturating_sub(1)),
            "view.down" => Some((index + 1).min(last)),
            "view.top" => Some(0),
            "view.bottom" => Some(last),
            _ => None,
        };
        if let Some(next) = moved {
            self.plan_view.cursor = ids.get(next).cloned();
            self.plan_view.index = next;
            self.plan_view.scroll = 0;
            return;
        }
        match id {
            "view.half_up" => {
                self.plan_view.scroll = self.plan_view.scroll.saturating_sub(half);
            }
            "view.half_down" => {
                let total: usize = self
                    .plan_view_rows()
                    .iter()
                    .map(|plan| plan.rows.len() + 1)
                    .sum();
                let room = total.saturating_sub(height);
                self.plan_view.scroll = (self.plan_view.scroll + half).min(room);
            }
            "view.copy_item" => {
                let copy = self.on_screen().and_then(|session| {
                    let cursor = self.plan_view.cursor.as_ref()?;
                    copy_text(session.plan(cursor)?)
                });
                if let Some((text, lines)) = copy {
                    let noun = if lines == 1 { "line" } else { "lines" };
                    self.pending_copy = Some(CopyRequest {
                        text,
                        label: format!("Copied {lines} {noun}"),
                    });
                }
            }
            _ => {}
        }
    }
}
