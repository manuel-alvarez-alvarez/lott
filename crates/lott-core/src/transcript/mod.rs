//! Transcript view model: item formatting, Markdown, syntax colour, tables,
//! thoughts, notes, follow, scroll and resize anchoring.

mod blocks;
pub(crate) mod markdown;
pub(crate) mod style;
mod syntax;
mod table;
pub(crate) mod wrap;

use std::collections::HashMap;
use std::sync::Mutex;

use crate::model::{Activity, Item, MessageKind, Session};
use crate::settings::{Detail, Settings, Thoughts};

pub use blocks::format_binary_size;
pub use style::{RowBg, SpanRole, SpanStyle, TranscriptFrame, TranscriptRow, TranscriptSpan};
pub use syntax::Language;
pub use wrap::effective_text_width;

use blocks::{ItemContext, item_shows_row, render_item, render_sticky_prompt};
use style::RenderOptions;

/// Hint shown in the transcript while the visible session has no items.
pub const EMPTY_SESSION_HINT: &str = "Type a prompt. ? for help.";

/// Per-session transcript view state: thoughts mode, detail mode, per-item
/// detail overrides, scroll state and incremental row-layout cache.
#[derive(Debug)]
pub struct TranscriptView {
    pub thoughts: Thoughts,
    pub detail: Detail,
    pub item_detail: HashMap<usize, Detail>,
    scroll: ScrollState,
    cache: Mutex<LayoutCache>,
}

impl Default for TranscriptView {
    fn default() -> Self {
        TranscriptView {
            thoughts: Thoughts::Folded,
            detail: Detail::Compact,
            item_detail: HashMap::new(),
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
        Item::ToolCall(_) => SpacingKind::ToolCall,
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
    fn refresh(&mut self, session: &Session, view: &TranscriptView, options: RenderOptions) {
        let params = CacheParams {
            options,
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

        let cwd = session.cwd.as_deref();
        let running = session.activity() == Activity::Running;
        let newest = session.newest_item();

        for (idx, item) in timeline_items.iter().enumerate() {
            let rev = session.timeline.revision_of(idx);
            let streaming = running
                && newest == Some(idx)
                && matches!(item, Item::Message(m) if m.kind == MessageKind::Thought);
            let dimmed = session.is_dimmed(idx);
            let override_detail = view.item_detail.get(&idx).copied();

            let up_to_date = self.items.get(idx).is_some_and(|cached| {
                cached.revision == rev
                    && cached.streaming == streaming
                    && cached.dimmed == dimmed
                    && cached.override_detail == override_detail
            });

            if !up_to_date {
                let eff_detail = override_detail.unwrap_or(view.detail);
                let rows = render_item(
                    item,
                    ItemContext {
                        session_cwd: cwd,
                        thoughts: view.thoughts,
                        detail: eff_detail,
                        thought_streams: streaming,
                        dimmed,
                        spinner_step: 0,
                        options,
                    },
                );
                let spacing = spacing_kind(item, rows.len());
                let row_offsets = rows.iter().map(|r| r.source_offset).collect();
                let entry = CachedItem {
                    revision: rev,
                    streaming,
                    dimmed,
                    override_detail,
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
    let viewport = viewport_height.max(1);
    let view_snapshot = session.transcript.clone();
    let mut cache = session.transcript.cache.lock().unwrap();
    cache.refresh(session, &view_snapshot, options);
    let total = cache.total_rows;
    let max_top = total.saturating_sub(viewport);
    let cur_top = match view_snapshot.scroll {
        ScrollState::Follow => max_top,
        ScrollState::At { top, .. } => top.min(max_top),
    };
    if cur_top == 0 {
        return;
    }
    let step = (viewport / 2).max(1);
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
    let ScrollState::At {
        top, seen_items, ..
    } = session.transcript.scroll
    else {
        return;
    };
    let viewport = viewport_height.max(1);
    let view_snapshot = session.transcript.clone();
    let mut cache = session.transcript.cache.lock().unwrap();
    cache.refresh(session, &view_snapshot, options);
    let max_top = cache.total_rows.saturating_sub(viewport);
    let step = (viewport / 2).max(1);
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
    cache.refresh(session, &view_snapshot, options);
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
    cache.refresh(session, &view_snapshot, options);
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
    width: u16,
    height: u16,
    spinner_step: usize,
) -> TranscriptFrame {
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
        syntax_highlight: settings.transcript.syntax_highlight,
        tool_output_lines: usize::try_from(settings.transcript.tool_output_lines).unwrap_or(5),
    };

    let items = session.timeline.items();
    if items.is_empty() {
        let cut = crate::safety::truncate_to_width_ellipsis(
            EMPTY_SESSION_HINT,
            text_width,
            options.display(),
        );
        return TranscriptFrame {
            rows: vec![TranscriptRow::from_spans(
                vec![TranscriptSpan::new(cut, SpanStyle::dim())],
                RowBg::None,
                0,
            )],
            text_width,
        };
    }

    match session.transcript.scroll {
        ScrollState::Follow => {
            render_following(session, viewport, spinner_step, options, text_width)
        }
        ScrollState::At {
            top, seen_items, ..
        } => render_scrolled(
            session,
            top,
            seen_items,
            viewport,
            spinner_step,
            options,
            text_width,
        ),
    }
}

/// Fast `O(viewport)` backward render when following the end of the timeline:
/// renders only the last items needed to fill `viewport` rows, even on a
/// 10 000-item timeline.
fn render_following(
    session: &Session,
    viewport: usize,
    spinner_step: usize,
    options: RenderOptions,
    text_width: usize,
) -> TranscriptFrame {
    let items = session.timeline.items();
    let cwd = session.cwd.as_deref();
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
        let item_rows = render_item(
            item,
            ItemContext {
                session_cwd: cwd,
                thoughts: view.thoughts,
                detail: eff_detail,
                thought_streams: streaming,
                dimmed: session.is_dimmed(idx),
                spinner_step,
                options,
            },
        );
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

    let mut rows: Vec<TranscriptRow> = visible_slice.iter().map(|(_, _, r)| r.clone()).collect();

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
    top: usize,
    seen_items: usize,
    viewport: usize,
    spinner_step: usize,
    options: RenderOptions,
    text_width: usize,
) -> TranscriptFrame {
    let items = session.timeline.items();
    let cwd = session.cwd.as_deref();
    let running = session.activity() == Activity::Running;
    let newest = session.newest_item();
    let view = &session.transcript;

    let mut cache = view.cache.lock().unwrap();
    cache.refresh(session, view, options);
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
        let rendered = render_item(
            item,
            ItemContext {
                session_cwd: cwd,
                thoughts: view.thoughts,
                detail: eff_detail,
                thought_streams: streaming,
                dimmed: session.is_dimmed(idx),
                spinner_step,
                options,
            },
        );
        for (r_i, row) in rendered.into_iter().enumerate() {
            let global_row = item_start + r_i;
            if global_row < effective_top {
                continue;
            }
            if rows.is_empty() {
                top_item_idx = idx;
            }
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
            let new_row = TranscriptRow::from_spans(
                vec![TranscriptSpan::new(
                    text,
                    SpanStyle::role(SpanRole::Accent).with_bold(),
                )],
                RowBg::None,
                0,
            );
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
