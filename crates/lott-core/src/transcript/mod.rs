//! Transcript view model: item formatting, Markdown, syntax colour, tables,
//! thoughts, notes, follow, scroll and resize anchoring.

mod blocks;
pub(crate) mod diff;
pub(crate) mod markdown;
pub(crate) mod source;
pub(crate) mod style;
mod syntax;
mod table;
pub(crate) mod tool;
pub(crate) mod viewer;
pub(crate) mod wrap;

use std::collections::{HashMap, HashSet};
use std::sync::Mutex;

use crate::icons::IconForm;
use crate::model::{Activity, Item, MessageKind, Session, SessionId, ToolKind, ToolStatus};
use crate::settings::{Detail, Settings, Thoughts};

pub use blocks::format_binary_size;
pub use style::{
    LinkId, RowBg, SpanRole, SpanStyle, TranscriptFrame, TranscriptRow, TranscriptSpan, WordBg,
};
pub use syntax::Language;
pub use viewer::{Highlight, ViewerFrame, ViewerList, ViewerRow, ViewerState};
pub use wrap::{TEXT_COLUMN, effective_text_width};

use blocks::{ItemContext, item_shows_row, render_item, render_sticky_prompt};
use style::RenderOptions;
use tool::{GroupRole, can_group};

/// The fewest screen columns at which a user message shows its time.
pub const TIME_COLUMNS: u16 = 60;

/// What the user's screen decides about the look of the rows: the form of the
/// icons, the local time and the step of the spinner.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Face {
    pub icons: IconForm,
    /// The offset of the local time from UTC, in seconds.
    pub utc_offset: i32,
    /// The step of the one spinner clock. `None`: no motion.
    pub spinner_step: Option<usize>,
}

/// Hint shown in the transcript while the visible session has no items.
pub const EMPTY_SESSION_HINT: &str = "Type a prompt. ? for help.";

/// Per-session transcript view state: thoughts mode, detail mode, per-item
/// detail overrides, scroll state and incremental row-layout cache.
#[derive(Debug)]
pub struct TranscriptView {
    pub thoughts: Thoughts,
    pub detail: Detail,
    pub item_detail: HashMap<usize, Detail>,
    /// The tool calls of the groups that the viewer opened. They show their own rows.
    pub(crate) ungrouped: HashSet<usize>,
    /// The item of the cursor of the viewer.
    pub(crate) viewer_cursor: usize,
    scroll: ScrollState,
    cache: Mutex<LayoutCache>,
}

impl Default for TranscriptView {
    fn default() -> Self {
        TranscriptView {
            thoughts: Thoughts::Folded,
            detail: Detail::Compact,
            item_detail: HashMap::new(),
            ungrouped: HashSet::new(),
            viewer_cursor: 0,
            scroll: ScrollState::Follow,
            cache: Mutex::new(LayoutCache::default()),
        }
    }
}

impl Clone for TranscriptView {
    fn clone(&self) -> Self {
        TranscriptView {
            thoughts: self.thoughts,
            detail: self.detail,
            item_detail: self.item_detail.clone(),
            ungrouped: self.ungrouped.clone(),
            viewer_cursor: self.viewer_cursor,
            scroll: self.scroll.clone(),
            cache: Mutex::new(LayoutCache::default()),
        }
    }
}

impl PartialEq for TranscriptView {
    fn eq(&self, other: &Self) -> bool {
        self.thoughts == other.thoughts
            && self.detail == other.detail
            && self.item_detail == other.item_detail
            && self.ungrouped == other.ungrouped
            && self.viewer_cursor == other.viewer_cursor
            && self.scroll == other.scroll
    }
}

impl Eq for TranscriptView {}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
enum ScrollState {
    #[default]
    Follow,
    At {
        top: usize,
        anchor: RowAnchor,
        seen_items: usize,
    },
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct RowAnchor {
    item: usize,
    offset: usize,
    separator_before: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SpacingKind {
    Hidden,
    ToolCall,
    Note,
    Other,
}

fn spacing_kind(item: &Item, row_count: usize) -> SpacingKind {
    if row_count == 0 {
        return SpacingKind::Hidden;
    }
    match item {
        Item::ToolCall(_) | Item::Subagent(_) => SpacingKind::ToolCall,
        Item::Note(_) => SpacingKind::Note,
        _ => SpacingKind::Other,
    }
}

fn needs_separator(prev: SpacingKind, curr: SpacingKind) -> bool {
    if prev == SpacingKind::Hidden || curr == SpacingKind::Hidden {
        return false;
    }
    !matches!(
        (prev, curr),
        (SpacingKind::ToolCall, SpacingKind::ToolCall) | (SpacingKind::Note, SpacingKind::Note)
    )
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct CacheParams {
    options: RenderOptions,
    thoughts: Thoughts,
    detail: Detail,
}

#[derive(Clone, Debug)]
struct CachedItem {
    revision: u64,
    streaming: bool,
    dimmed: bool,
    override_detail: Option<Detail>,
    role: GroupRole,
    /// The spinner step of an in-progress tool call.
    spinner: Option<usize>,
    spacing: SpacingKind,
    /// `source_offset` of each rendered row of this item.
    row_offsets: Vec<usize>,
}

#[derive(Debug, Default)]
struct LayoutCache {
    params: Option<CacheParams>,
    items: Vec<CachedItem>,
    /// Start row of each item in the full timeline (excluding any separator row before it).
    item_starts: Vec<usize>,
    /// Whether a 1-row blank separator immediately precedes item `i`.
    has_sep_before: Vec<bool>,
    total_rows: usize,
}

impl LayoutCache {
    fn refresh(
        &mut self,
        session: &Session,
        view: &TranscriptView,
        ctx: &ItemContext<'_>,
        options: RenderOptions,
    ) {
        let params = CacheParams {
            // The step, the icons and the offset of the time change no row count.
            // `show_time` does: the first row of a user message leaves room for it.
            options: RenderOptions {
                spinner: None,
                icons: IconForm::default(),
                utc_offset: 0,
                ..options
            },
            thoughts: view.thoughts,
            detail: view.detail,
        };
        let params_changed = self.params != Some(params);
        if params_changed {
            self.items.clear();
            self.params = Some(params);
        }

        let timeline_items = session.timeline.items();
        if self.items.len() > timeline_items.len() {
            self.items.truncate(timeline_items.len());
        }

        let running = session.activity() == Activity::Running;
        let newest = session.newest_item();
        let roles = all_roles(timeline_items, view);

        for (idx, item) in timeline_items.iter().enumerate() {
            let rev = session.timeline.revision_of(idx);
            let streaming = running
                && newest == Some(idx)
                && matches!(item, Item::Message(m) if m.kind == MessageKind::Thought);
            let dimmed = session.is_dimmed(idx);
            let override_detail = view.item_detail.get(&idx).copied();
            let role = roles[idx];
            let spinner = options.spinner.filter(
                |_| matches!(item, Item::ToolCall(call) if call.status == ToolStatus::InProgress),
            );

            let up_to_date = self.items.get(idx).is_some_and(|cached| {
                cached.revision == rev
                    && cached.streaming == streaming
                    && cached.dimmed == dimmed
                    && cached.override_detail == override_detail
                    && cached.role == role
                    && cached.spinner == spinner
            });

            if !up_to_date {
                let eff_detail = override_detail.unwrap_or(view.detail);
                let item_ctx = ItemContext {
                    thoughts: view.thoughts,
                    detail: eff_detail,
                    role,
                    thought_streams: streaming,
                    dimmed,
                    ..*ctx
                };
                let rows = render_item(item, item_ctx);
                let spacing = spacing_kind(item, rows.len());
                let row_offsets = rows.iter().map(|r| r.source_offset).collect();
                let entry = CachedItem {
                    revision: rev,
                    streaming,
                    dimmed,
                    override_detail,
                    role,
                    spinner,
                    spacing,
                    row_offsets,
                };
                if idx < self.items.len() {
                    self.items[idx] = entry;
                } else {
                    self.items.push(entry);
                }
            }
        }

        // Recompute cumulative row starts across items (`O(N)` integer addition: ~3us for 10k items).
        self.item_starts.clear();
        self.has_sep_before.clear();
        self.item_starts.reserve(self.items.len());
        self.has_sep_before.reserve(self.items.len());

        let mut total = 0usize;
        let mut prev_visible = SpacingKind::Hidden;
        for entry in &self.items {
            let count = entry.row_offsets.len();
            let sep = needs_separator(prev_visible, entry.spacing);
            if sep {
                total += 1;
            }
            self.has_sep_before.push(sep);
            self.item_starts.push(total);
            total += count;
            if entry.spacing != SpacingKind::Hidden {
                prev_visible = entry.spacing;
            }
        }
        self.total_rows = total;
    }

    fn anchor_at(&self, target_row: usize) -> RowAnchor {
        if self.items.is_empty() || self.total_rows == 0 {
            return RowAnchor::default();
        }
        let clamped = target_row.min(self.total_rows.saturating_sub(1));
        for idx in 0..self.items.len() {
            let count = self.items[idx].row_offsets.len();
            if count == 0 {
                continue;
            }
            let start = self.item_starts[idx];
            if self.has_sep_before[idx] && clamped + 1 == start {
                return RowAnchor {
                    item: idx,
                    offset: 0,
                    separator_before: true,
                };
            }
            if clamped >= start && clamped < start + count {
                return RowAnchor {
                    item: idx,
                    offset: self.items[idx].row_offsets[clamped - start],
                    separator_before: false,
                };
            }
        }
        RowAnchor::default()
    }

    fn row_for_anchor(&self, anchor: RowAnchor) -> usize {
        if self.items.is_empty() || self.total_rows == 0 {
            return 0;
        }
        let idx = anchor.item.min(self.items.len() - 1);
        let start = self.item_starts[idx];
        if anchor.separator_before && self.has_sep_before[idx] {
            return start.saturating_sub(1);
        }
        let offsets = &self.items[idx].row_offsets;
        if offsets.is_empty() {
            return start.min(self.total_rows.saturating_sub(1));
        }
        // Find the last row in `idx` whose `source_offset <= anchor.offset`.
        let mut chosen = 0usize;
        for (r_idx, &off) in offsets.iter().enumerate() {
            if off <= anchor.offset {
                chosen = r_idx;
            } else {
                break;
            }
        }
        start + chosen
    }
}

impl TranscriptView {
    pub(crate) fn new(thoughts: Thoughts, detail: Detail) -> Self {
        TranscriptView {
            thoughts,
            detail,
            ..TranscriptView::default()
        }
    }

    pub fn is_following(&self) -> bool {
        matches!(self.scroll, ScrollState::Follow)
    }

    pub(crate) fn follow(&mut self) {
        self.scroll = ScrollState::Follow;
    }

    pub(crate) fn on_item_removed(&mut self, removed_index: usize) {
        if let ScrollState::At { seen_items, .. } = &mut self.scroll
            && removed_index < *seen_items
        {
            *seen_items = seen_items.saturating_sub(1);
        }
    }
}

pub(crate) fn scroll_up(session: &mut Session, viewport_height: usize, options: RenderOptions) {
    let step = (viewport_height.max(1) / 2).max(1);
    scroll_up_by(session, viewport_height, options, step);
}

/// Scroll the view up by `step` rows.
pub(crate) fn scroll_up_by(
    session: &mut Session,
    viewport_height: usize,
    options: RenderOptions,
    step: usize,
) {
    let viewport = viewport_height.max(1);
    let view_snapshot = session.transcript.clone();
    let mut cache = session.transcript.cache.lock().unwrap();
    let ctx = layout_context(session, options);
    cache.refresh(session, &view_snapshot, &ctx, options);
    let total = cache.total_rows;
    let max_top = total.saturating_sub(viewport);
    let cur_top = match view_snapshot.scroll {
        ScrollState::Follow => max_top,
        ScrollState::At { top, .. } => top.min(max_top),
    };
    if cur_top == 0 {
        return;
    }
    let new_top = cur_top.saturating_sub(step);
    let seen_items = match view_snapshot.scroll {
        ScrollState::Follow => session.timeline.items().len(),
        ScrollState::At { seen_items, .. } => seen_items,
    };
    let anchor = cache.anchor_at(new_top);
    drop(cache);
    session.transcript.scroll = ScrollState::At {
        top: new_top,
        anchor,
        seen_items,
    };
}

pub(crate) fn scroll_down(session: &mut Session, viewport_height: usize, options: RenderOptions) {
    let step = (viewport_height.max(1) / 2).max(1);
    scroll_down_by(session, viewport_height, options, step);
}

/// Scroll the view down by `step` rows.
pub(crate) fn scroll_down_by(
    session: &mut Session,
    viewport_height: usize,
    options: RenderOptions,
    step: usize,
) {
    let ScrollState::At {
        top, seen_items, ..
    } = session.transcript.scroll
    else {
        return;
    };
    let viewport = viewport_height.max(1);
    let view_snapshot = session.transcript.clone();
    let mut cache = session.transcript.cache.lock().unwrap();
    let ctx = layout_context(session, options);
    cache.refresh(session, &view_snapshot, &ctx, options);
    let max_top = cache.total_rows.saturating_sub(viewport);
    let new_top = top.saturating_add(step);
    if new_top >= max_top {
        drop(cache);
        session.transcript.scroll = ScrollState::Follow;
    } else {
        let anchor = cache.anchor_at(new_top);
        drop(cache);
        session.transcript.scroll = ScrollState::At {
            top: new_top,
            anchor,
            seen_items,
        };
    }
}

pub(crate) fn scroll_top(session: &mut Session, viewport_height: usize, options: RenderOptions) {
    let viewport = viewport_height.max(1);
    let view_snapshot = session.transcript.clone();
    let mut cache = session.transcript.cache.lock().unwrap();
    let ctx = layout_context(session, options);
    cache.refresh(session, &view_snapshot, &ctx, options);
    let max_top = cache.total_rows.saturating_sub(viewport);
    let cur_top = match view_snapshot.scroll {
        ScrollState::Follow => max_top,
        ScrollState::At { top, .. } => top.min(max_top),
    };
    if cur_top == 0 {
        return;
    }
    let seen_items = match view_snapshot.scroll {
        ScrollState::Follow => session.timeline.items().len(),
        ScrollState::At { seen_items, .. } => seen_items,
    };
    let anchor = cache.anchor_at(0);
    drop(cache);
    session.transcript.scroll = ScrollState::At {
        top: 0,
        anchor,
        seen_items,
    };
}

pub(crate) fn scroll_bottom(session: &mut Session) {
    session.transcript.scroll = ScrollState::Follow;
}

pub(crate) fn reanchor_on_resize(
    session: &mut Session,
    viewport_height: usize,
    options: RenderOptions,
) {
    let ScrollState::At {
        anchor, seen_items, ..
    } = session.transcript.scroll
    else {
        return;
    };
    let viewport = viewport_height.max(1);
    let view_snapshot = session.transcript.clone();
    let mut cache = session.transcript.cache.lock().unwrap();
    let ctx = layout_context(session, options);
    cache.refresh(session, &view_snapshot, &ctx, options);
    let max_top = cache.total_rows.saturating_sub(viewport);
    let new_top = cache.row_for_anchor(anchor).min(max_top);
    let refreshed_anchor = cache.anchor_at(new_top);
    drop(cache);
    session.transcript.scroll = ScrollState::At {
        top: new_top,
        anchor: refreshed_anchor,
        seen_items,
    };
}

/// Render the visible frame of `session`'s transcript for `(width, height)`.
pub(crate) fn render_session_frame(
    session: &Session,
    settings: &Settings,
    child_title: &dyn Fn(&SessionId) -> Option<String>,
    message_label: &dyn Fn(&crate::model::SessionMessage) -> String,
    width: u16,
    height: u16,
    face: Face,
) -> TranscriptFrame {
    let spinner_step = face.spinner_step;
    let text_width = effective_text_width(width, settings.ui.max_width);
    let viewport = usize::from(height);
    if viewport == 0 || text_width == 0 {
        return TranscriptFrame {
            rows: Vec::new(),
            text_width,
        };
    }

    let options = RenderOptions {
        width: text_width,
        ascii: settings.ui.ascii,
        icons: face.icons,
        show_time: width >= TIME_COLUMNS,
        utc_offset: face.utc_offset,
        syntax_highlight: settings.transcript.syntax_highlight,
        diff_lines: usize::try_from(settings.transcript.diff_lines).unwrap_or(40),
        tool_output_lines: usize::try_from(settings.transcript.tool_output_lines).unwrap_or(5),
        // A session that loads shows no motion.
        spinner: spinner_step.filter(|_| !session.is_loading()),
    };

    let ctx = ItemContext {
        session_cwd: session.cwd.as_deref(),
        terminals: &session.terminals,
        child_title,
        children: &session.child_summaries,
        message_label,
        thoughts: session.transcript.thoughts,
        detail: session.transcript.detail,
        role: GroupRole::Single,
        thought_streams: false,
        dimmed: false,
        spinner_step,
        options,
    };
    let items = session.timeline.items();
    if items.is_empty() {
        let cut = crate::safety::truncate_to_width_ellipsis(
            EMPTY_SESSION_HINT,
            usize::from(width),
            options.display(),
        );
        let mut row = TranscriptRow::from_spans(
            vec![TranscriptSpan::new(cut, SpanStyle::dim())],
            RowBg::None,
            0,
        );
        row.bare = true;
        return TranscriptFrame {
            rows: vec![row],
            text_width,
        };
    }

    match session.transcript.scroll {
        ScrollState::Follow => render_following(session, &ctx, viewport, options, text_width),
        ScrollState::At {
            top, seen_items, ..
        } => render_scrolled(
            session, &ctx, top, seen_items, viewport, options, text_width,
        ),
    }
}

/// Fast `O(viewport)` backward render when following the end of the timeline:
/// renders only the last items needed to fill `viewport` rows, even on a
/// 10 000-item timeline.
fn render_following(
    session: &Session,
    ctx: &ItemContext<'_>,
    viewport: usize,
    options: RenderOptions,
    text_width: usize,
) -> TranscriptFrame {
    let items = session.timeline.items();
    let running = session.activity() == Activity::Running;
    let newest = session.newest_item();
    let view = &session.transcript;

    // Collect rendered chunks backwards from the last item.
    let mut chunks_rev: Vec<(usize, Vec<TranscriptRow>)> = Vec::new();
    let mut next_spacing = SpacingKind::Hidden;
    let mut accumulated = 0usize;

    for idx in (0..items.len()).rev() {
        let item = &items[idx];
        let streaming = running
            && newest == Some(idx)
            && matches!(item, Item::Message(m) if m.kind == MessageKind::Thought);
        let eff_detail = view.item_detail.get(&idx).copied().unwrap_or(view.detail);
        let item_ctx = ItemContext {
            thoughts: view.thoughts,
            detail: eff_detail,
            role: role_at(items, idx, view),
            thought_streams: streaming,
            dimmed: session.is_dimmed(idx),
            ..*ctx
        };
        let item_rows = render_item(item, item_ctx);
        if item_rows.is_empty() {
            continue;
        }
        let sp = spacing_kind(item, item_rows.len());
        let sep_after = needs_separator(sp, next_spacing);
        if sep_after {
            chunks_rev.push((idx, vec![TranscriptRow::empty()]));
            accumulated += 1;
        }
        accumulated += item_rows.len();
        chunks_rev.push((idx, item_rows));
        next_spacing = sp;

        if accumulated > viewport {
            break;
        }
    }

    // Check whether there is any earlier visible item above `earliest_idx` (meaning a separator
    // or earlier row exists above what we rendered when `accumulated == viewport`).
    let earliest_idx = chunks_rev.last().map_or(0, |(idx, _)| *idx);
    let has_rows_above_rendered = if accumulated > viewport {
        true
    } else {
        (0..earliest_idx).any(|i| item_shows_row(&items[i], view.thoughts))
    };

    // Assemble rows in forward order with `(item_idx, is_first_row_of_item)`.
    let mut tagged: Vec<(usize, bool, TranscriptRow)> = Vec::with_capacity(accumulated);
    for (idx, chunk) in chunks_rev.into_iter().rev() {
        let is_sep = chunk.len() == 1 && chunk[0].spans.is_empty() && chunk[0].bg == RowBg::None;
        for (r_i, row) in chunk.into_iter().enumerate() {
            tagged.push((idx, !is_sep && r_i == 0, row));
        }
    }

    let skip = tagged.len().saturating_sub(viewport);
    let visible_slice = &tagged[skip..];

    let mut rows: Vec<TranscriptRow> = visible_slice
        .iter()
        .map(|(idx, _, row)| {
            let mut row = row.clone();
            // A separator has no spans and no item.
            row.item = (!row.spans.is_empty()).then_some(*idx);
            row
        })
        .collect();

    // Sticky prompt check when `viewport >= 3`.
    if viewport >= 3
        && let Some(&(top_item_idx, is_first_row_of_top_item, _)) = visible_slice.first()
        && (skip > 0 || has_rows_above_rendered)
        && let Some((u_idx, user_msg)) = newest_user_message_at_or_before(items, top_item_idx)
    {
        let prompt_above = u_idx < top_item_idx || !is_first_row_of_top_item;
        if prompt_above {
            rows[0] = render_sticky_prompt(user_msg, options);
        }
    }

    TranscriptFrame { rows, text_width }
}

/// Render `viewport` rows starting at `top` using the incremental layout cache.
fn render_scrolled(
    session: &Session,
    ctx: &ItemContext<'_>,
    top: usize,
    seen_items: usize,
    viewport: usize,
    options: RenderOptions,
    text_width: usize,
) -> TranscriptFrame {
    let items = session.timeline.items();
    let running = session.activity() == Activity::Running;
    let newest = session.newest_item();
    let view = &session.transcript;

    let mut cache = view.cache.lock().unwrap();
    cache.refresh(session, view, ctx, options);
    let total = cache.total_rows;
    let max_top = total.saturating_sub(viewport);
    let effective_top = top.min(max_top);

    // Find the first item whose rendered span (including any separator before it) reaches `effective_top`.
    let first_item = cache
        .items
        .iter()
        .enumerate()
        .find_map(|(idx, entry)| {
            let count = entry.row_offsets.len();
            if count == 0 {
                return None;
            }
            let end = cache.item_starts[idx] + count;
            (end > effective_top).then_some(idx)
        })
        .unwrap_or(0);

    let mut rows: Vec<TranscriptRow> = Vec::with_capacity(viewport);
    let mut top_item_idx = first_item;
    let mut user_first_row_lookup: Option<usize> = None;

    for (idx, item) in items.iter().enumerate().skip(first_item) {
        let count = cache.items[idx].row_offsets.len();
        if count == 0 {
            continue;
        }
        let item_start = cache.item_starts[idx];
        let sep_before = cache.has_sep_before[idx];
        let block_start = if sep_before {
            item_start - 1
        } else {
            item_start
        };
        if block_start >= effective_top + viewport {
            break;
        }

        if sep_before && item_start > effective_top && rows.len() < viewport {
            if rows.is_empty() {
                top_item_idx = idx.saturating_sub(1);
            }
            rows.push(TranscriptRow::empty());
        }

        let streaming = running
            && newest == Some(idx)
            && matches!(item, Item::Message(m) if m.kind == MessageKind::Thought);
        let eff_detail = view.item_detail.get(&idx).copied().unwrap_or(view.detail);
        let item_ctx = ItemContext {
            thoughts: view.thoughts,
            detail: eff_detail,
            role: cache.items[idx].role,
            thought_streams: streaming,
            dimmed: session.is_dimmed(idx),
            ..*ctx
        };
        let rendered = render_item(item, item_ctx);
        for (r_i, row) in rendered.into_iter().enumerate() {
            let global_row = item_start + r_i;
            if global_row < effective_top {
                continue;
            }
            if rows.is_empty() {
                top_item_idx = idx;
            }
            let mut row = row;
            row.item = Some(idx);
            rows.push(row);
            if rows.len() >= viewport {
                break;
            }
        }
        if rows.len() >= viewport {
            break;
        }
    }

    if viewport >= 3
        && let Some((u_idx, _)) = newest_user_message_at_or_before(items, top_item_idx)
    {
        user_first_row_lookup = Some(cache.item_starts[u_idx]);
    }
    drop(cache);

    // Sticky prompt on row 0 when the user message's first row is above `effective_top`.
    if viewport >= 3
        && let Some(user_first_row) = user_first_row_lookup
        && user_first_row < effective_top
        && let Some((_, user_msg)) = newest_user_message_at_or_before(items, top_item_idx)
        && !rows.is_empty()
    {
        rows[0] = render_sticky_prompt(user_msg, options);
    }

    // `↓ N new` row on the last transcript row while not loading and `N >= 1`.
    if !session.is_loading() && seen_items < items.len() {
        let new_count = items[seen_items..]
            .iter()
            .filter(|item| item_shows_row(item, view.thoughts))
            .count();
        if new_count >= 1 {
            let arrow = if options.ascii { "v" } else { "↓" };
            let text = crate::safety::truncate_to_width_ellipsis(
                &format!("{arrow} {new_count} new"),
                text_width,
                options.display(),
            );
            let mut new_row = TranscriptRow::from_spans(
                vec![TranscriptSpan::new(
                    text,
                    SpanStyle::role(SpanRole::Accent).with_bold().as_chrome(),
                )],
                RowBg::None,
                0,
            );
            new_row.new_mark = true;
            while rows.len() < viewport.saturating_sub(1) {
                rows.push(TranscriptRow::empty());
            }
            if rows.len() < viewport {
                rows.push(new_row);
            } else {
                rows[viewport - 1] = new_row;
            }
        }
    }

    TranscriptFrame { rows, text_width }
}

fn newest_user_message_at_or_before(
    items: &[Item],
    top_item: usize,
) -> Option<(usize, &crate::model::Message)> {
    let end = top_item.min(items.len().saturating_sub(1));
    for idx in (0..=end).rev() {
        if let Item::Message(msg) = &items[idx]
            && msg.kind == MessageKind::User
        {
            return Some((idx, msg));
        }
    }
    None
}

/// The last line of the newest agent message of `session`.
pub fn last_agent_line(session: &Session) -> Option<String> {
    let message = session
        .timeline
        .items()
        .iter()
        .rev()
        .find_map(|item| match item {
            Item::Message(message) if message.kind == MessageKind::Agent => Some(message),
            _ => None,
        })?;
    let text: String = message
        .content
        .iter()
        .filter_map(|block| match block {
            crate::model::ContentBlock::Text(text) => Some(text.as_str()),
            _ => None,
        })
        .collect();
    text.lines()
        .rev()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .map(str::to_owned)
}

/// The context of a layout that counts rows only. The row count of an item
/// does not depend on the title of a child session.
fn layout_context(session: &Session, options: RenderOptions) -> ItemContext<'_> {
    ItemContext {
        session_cwd: session.cwd.as_deref(),
        terminals: &session.terminals,
        child_title: &|_| None,
        children: &session.child_summaries,
        message_label: &|_| "Session message".to_owned(),
        thoughts: session.transcript.thoughts,
        detail: session.transcript.detail,
        role: GroupRole::Single,
        thought_streams: false,
        dimmed: false,
        spinner_step: None,
        options,
    }
}

/// Whether the item at `idx` is a tool call that a group can hold.
fn is_member(items: &[Item], idx: usize, view: &TranscriptView) -> bool {
    matches!(&items[idx], Item::ToolCall(call) if can_group(call))
        && view.item_detail.get(&idx).copied().unwrap_or(view.detail) == Detail::Compact
        && !view.ungrouped.contains(&idx)
}

/// The members of the group that starts at the member `first`: the members
/// after it up to an item that shows a row and is not a member.
fn run_from(items: &[Item], first: usize, view: &TranscriptView) -> Vec<usize> {
    let mut run = vec![first];
    for idx in first + 1..items.len() {
        if is_member(items, idx, view) {
            run.push(idx);
        } else if item_shows_row(&items[idx], view.thoughts) {
            break;
        }
    }
    run
}

fn group_counts(items: &[Item], run: &[usize]) -> GroupRole {
    let kind = |idx: usize| match &items[idx] {
        Item::ToolCall(call) => call.kind.clone(),
        _ => ToolKind::Other,
    };
    GroupRole::Leader {
        reads: run
            .iter()
            .filter(|&&idx| kind(idx) == ToolKind::Read)
            .count(),
        searches: run
            .iter()
            .filter(|&&idx| kind(idx) == ToolKind::Search)
            .count(),
    }
}

/// The place of the item `idx` in a group.
fn role_at(items: &[Item], idx: usize, view: &TranscriptView) -> GroupRole {
    if !is_member(items, idx, view) {
        return GroupRole::Single;
    }
    let mut first = idx;
    let mut back = idx;
    while back > 0 {
        back -= 1;
        if is_member(items, back, view) {
            first = back;
        } else if item_shows_row(&items[back], view.thoughts) {
            break;
        }
    }
    let run = run_from(items, first, view);
    if run.len() < 2 {
        GroupRole::Single
    } else if idx == first {
        group_counts(items, &run)
    } else {
        GroupRole::Member
    }
}

/// The place of each item in a group.
fn all_roles(items: &[Item], view: &TranscriptView) -> Vec<GroupRole> {
    let mut roles = vec![GroupRole::Single; items.len()];
    let mut idx = 0;
    while idx < items.len() {
        if !is_member(items, idx, view) {
            idx += 1;
            continue;
        }
        let run = run_from(items, idx, view);
        if run.len() >= 2 {
            roles[idx] = group_counts(items, &run);
            for &member in &run[1..] {
                roles[member] = GroupRole::Member;
            }
        }
        idx = run.last().map_or(idx + 1, |last| last + 1);
    }
    roles
}

/// Where the cursor of the viewer goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CursorMove {
    Up(usize),
    Down(usize),
    Top,
    Bottom,
}

/// The items that the cursor of the viewer can stand on: the items with a
/// row, but not the members of a group. A group stands for its members.
fn viewer_stops(session: &Session) -> Vec<usize> {
    let view = &session.transcript;
    let items = session.timeline.items();
    let roles = all_roles(items, view);
    (0..items.len())
        .filter(|&idx| {
            roles[idx] != GroupRole::Member && item_shows_row(&items[idx], view.thoughts)
        })
        .collect()
}

/// The item of the cursor of the viewer. It is always an item that shows a row.
pub(crate) fn viewer_cursor(session: &Session) -> Option<usize> {
    let stops = viewer_stops(session);
    let at = session.transcript.viewer_cursor;
    stops
        .iter()
        .copied()
        .rev()
        .find(|&idx| idx <= at)
        .or_else(|| stops.first().copied())
}

/// Move the cursor of the viewer.
pub(crate) fn viewer_move(session: &mut Session, movement: CursorMove) {
    let stops = viewer_stops(session);
    let Some(current) = viewer_cursor(session) else {
        return;
    };
    let place = stops.iter().position(|&idx| idx == current).unwrap_or(0);
    let target = match movement {
        CursorMove::Up(count) => place.saturating_sub(count),
        CursorMove::Down(count) => (place + count).min(stops.len() - 1),
        CursorMove::Top => 0,
        CursorMove::Bottom => stops.len() - 1,
    };
    session.transcript.viewer_cursor = stops[target];
}

/// `view.toggle_item`: on a group row, show the rows of its tool calls. On
/// another row, open or fold that item.
pub(crate) fn viewer_toggle_item(session: &mut Session) {
    let Some(cursor) = viewer_cursor(session) else {
        return;
    };
    toggle_item_at(session, cursor);
}

/// Open the item `cursor` when it shows folded detail, and fold it when it
/// shows open. A group of tool calls shows its calls.
pub(crate) fn toggle_item_at(session: &mut Session, cursor: usize) {
    let view = &session.transcript;
    let items = session.timeline.items();
    if matches!(role_at(items, cursor, view), GroupRole::Leader { .. }) {
        let run = run_from(items, cursor, view);
        session.transcript.ungrouped.extend(run);
        return;
    }
    let view = &mut session.transcript;
    let current = view
        .item_detail
        .get(&cursor)
        .copied()
        .unwrap_or(view.detail);
    let next = match current {
        Detail::Compact => Detail::Full,
        Detail::Full => Detail::Compact,
    };
    view.item_detail.insert(cursor, next);
}

/// `view.toggle_all`: open each tool call when one shows folded detail. If
/// not, fold each tool call, and the groups show again.
pub(crate) fn viewer_toggle_all(session: &mut Session) {
    let calls: Vec<usize> = session
        .timeline
        .items()
        .iter()
        .enumerate()
        .filter(|(_, item)| matches!(item, Item::ToolCall(_)))
        .map(|(idx, _)| idx)
        .collect();
    let view = &mut session.transcript;
    let folded = calls
        .iter()
        .any(|idx| view.item_detail.get(idx).copied().unwrap_or(view.detail) == Detail::Compact);
    view.ungrouped.clear();
    let next = if folded {
        Detail::Full
    } else {
        Detail::Compact
    };
    for idx in calls {
        view.item_detail.insert(idx, next);
    }
}

/// Put the cursor of the viewer on the last item that shows a row.
pub(crate) fn viewer_open(session: &mut Session) {
    if let Some(&last) = viewer_stops(session).last() {
        session.transcript.viewer_cursor = last;
    }
}
