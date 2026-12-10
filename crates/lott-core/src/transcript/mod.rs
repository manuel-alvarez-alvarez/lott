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

use std::collections::HashMap;
use std::sync::Mutex;

use crate::icons::IconForm;
use crate::model::{
    Activity, AnchorPosition, Item, MessageKind, Session, SessionId, ToolKind, ToolStatus,
};
use crate::settings::{Detail, Settings, Thoughts};

pub use blocks::format_binary_size;
pub use style::{
    HalfRow, LinkId, RowBg, SpanRole, SpanStyle, TranscriptFrame, TranscriptRow, TranscriptSpan,
    WordBg,
};
pub use syntax::Language;
pub use viewer::{Highlight, ViewerFrame, ViewerList, ViewerRow, ViewerState};
pub use wrap::{TEXT_COLUMN, effective_text_width};

use blocks::{ItemContext, item_shows_row, render_item, render_sticky_prompt};
use style::RenderOptions;
use tool::ExploreRole;

/// The fewest screen columns at which a user message shows its time.
pub const TIME_COLUMNS: u16 = 60;

/// What the user's screen decides about the look of the rows: the form of the
/// icons, the local time and the step of the spinner.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Face<'a> {
    pub icons: IconForm,
    /// The offset of the local time from UTC, in seconds.
    pub utc_offset: i32,
    /// The step of the one spinner clock. `None`: no motion.
    pub spinner_step: Option<usize>,
    /// The time of the frame. A row that works shows the time since its start.
    pub now: Option<std::time::Instant>,
    /// The tool call whose diff the band shows. Its rows show no diff line.
    pub band_diff: Option<&'a crate::model::ToolCallId>,
    /// The key of `diff.review`.
    pub review_key: Option<crate::Key>,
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
    /// The Explored rows and the run rows that the user opened or folded, by
    /// the item of their first tool call. A row with no entry follows the
    /// detail: open in full detail.
    pub(crate) explored_open: HashMap<usize, bool>,
    /// The item of the cursor of the viewer.
    pub(crate) viewer_cursor: usize,
    /// The cursor stands on the Explored row that starts at its item.
    pub(crate) viewer_on_explored: bool,
    scroll: ScrollState,
    cache: Mutex<LayoutCache>,
}

impl Default for TranscriptView {
    fn default() -> Self {
        TranscriptView {
            thoughts: Thoughts::Folded,
            detail: Detail::default(),
            item_detail: HashMap::new(),
            explored_open: HashMap::new(),
            viewer_cursor: 0,
            viewer_on_explored: false,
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
            explored_open: self.explored_open.clone(),
            viewer_cursor: self.viewer_cursor,
            viewer_on_explored: self.viewer_on_explored,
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
            && self.explored_open == other.explored_open
            && self.viewer_cursor == other.viewer_cursor
            && self.viewer_on_explored == other.viewer_on_explored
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
    /// A tool row, an Explored row or a run row. Its first row or its last
    /// row can be a row of a body: the body has one empty row above it and
    /// one below it.
    ToolCall {
        starts_body: bool,
        ends_body: bool,
    },
    Note,
    /// A user message: its half rows are its space to the next item.
    User,
    Other,
}

fn spacing_kind(item: &Item, rows: &[TranscriptRow], role: ExploreRole) -> SpacingKind {
    if rows.is_empty() {
        return SpacingKind::Hidden;
    }
    match item {
        // A `think` tool call shows as a thought, except in a run row.
        Item::ToolCall(call) if call.kind == ToolKind::Think && !role.in_run() => {
            SpacingKind::Other
        }
        Item::ToolCall(_) | Item::Subagent(_) => SpacingKind::ToolCall {
            starts_body: rows.first().is_some_and(|row| row.body),
            ends_body: rows.last().is_some_and(|row| row.body),
        },
        Item::Note(_) => SpacingKind::Note,
        Item::Message(message) if message.kind == MessageKind::User => SpacingKind::User,
        _ => SpacingKind::Other,
    }
}

fn needs_separator(prev: SpacingKind, curr: SpacingKind) -> bool {
    if prev == SpacingKind::Hidden || curr == SpacingKind::Hidden {
        return false;
    }
    // The half rows of a user message take the place of the empty row.
    if prev == SpacingKind::User || curr == SpacingKind::User {
        return false;
    }
    match (prev, curr) {
        (SpacingKind::ToolCall { ends_body, .. }, SpacingKind::ToolCall { starts_body, .. }) => {
            ends_body || starts_body
        }
        (SpacingKind::Note, SpacingKind::Note) => false,
        _ => true,
    }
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
    role: ExploreRole,
    /// The band shows the diff of the tool call, so its rows show no diff.
    diff_hidden: bool,
    /// The spinner step of an in-progress tool call.
    spinner: Option<usize>,
    /// The position of the fork fact row of the item.
    fork: Option<AnchorPosition>,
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
            // The last child row of an opened Explored row shows the failed
            // content of each tool call of the row.
            let rev = match roles[idx] {
                ExploreRole::Lead {
                    first,
                    last,
                    open: true,
                    ..
                }
                | ExploreRole::Member {
                    first,
                    last,
                    open: true,
                    ..
                } if idx == last => (first..=last)
                    .map(|at| session.timeline.revision_of(at))
                    .max()
                    .unwrap_or(0),
                _ => session.timeline.revision_of(idx),
            };
            let streaming = running
                && newest == Some(idx)
                && matches!(item, Item::Message(m) if m.kind == MessageKind::Thought);
            let dimmed = session.is_dimmed(idx);
            let override_detail = view.item_detail.get(&idx).copied();
            let role = roles[idx];
            let diff_hidden =
                matches!(item, Item::ToolCall(call) if ctx.band_diff == Some(&call.id));
            let spinner = options.spinner.filter(
                |_| matches!(item, Item::ToolCall(call) if call.status == ToolStatus::InProgress),
            );

            let fork = ctx
                .fork_facts
                .then(|| session.fork_point(idx).map(|point| point.position))
                .flatten();
            let up_to_date = self.items.get(idx).is_some_and(|cached| {
                cached.revision == rev
                    && cached.streaming == streaming
                    && cached.dimmed == dimmed
                    && cached.override_detail == override_detail
                    && cached.role == role
                    && cached.diff_hidden == diff_hidden
                    && cached.spinner == spinner
                    && cached.fork == fork
            });

            if !up_to_date {
                let eff_detail = override_detail.unwrap_or(view.detail);
                let item_ctx = ItemContext {
                    thoughts: view.thoughts,
                    detail: eff_detail,
                    role,
                    thought_streams: streaming,
                    dimmed,
                    fork,
                    ..*ctx
                };
                let rows = render_item(item, item_ctx);
                let spacing = spacing_kind(item, &rows, role);
                let row_offsets = rows.iter().map(|r| r.source_offset).collect();
                let entry = CachedItem {
                    revision: rev,
                    streaming,
                    dimmed,
                    override_detail,
                    role,
                    diff_hidden,
                    spinner,
                    fork,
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
    face: Face<'_>,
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
        failed_output_lines: usize::try_from(settings.transcript.failed_output_lines).unwrap_or(20),
        shell_output_lines: usize::try_from(settings.shell.output_lines).unwrap_or(5),
        review_key: face.review_key,
        // A session that loads shows no motion.
        spinner: spinner_step.filter(|_| !session.is_loading()),
    };

    let ctx = ItemContext {
        session,
        session_cwd: session.cwd.as_deref(),
        terminals: &session.terminals,
        child_title,
        children: &session.child_summaries,
        message_label,
        thoughts: session.transcript.thoughts,
        detail: session.transcript.detail,
        role: ExploreRole::Outside,
        band_diff: face.band_diff,
        now: face.now,
        thought_streams: false,
        dimmed: false,
        spinner_step,
        fork_facts: false,
        fork: None,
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
    let mut group = None;

    for idx in (0..items.len()).rev() {
        let item = &items[idx];
        let streaming = running
            && newest == Some(idx)
            && matches!(item, Item::Message(m) if m.kind == MessageKind::Thought);
        let eff_detail = view.item_detail.get(&idx).copied().unwrap_or(view.detail);
        let role = role_with(items, idx, view, &mut group);
        let item_ctx = ItemContext {
            thoughts: view.thoughts,
            detail: eff_detail,
            role,
            thought_streams: streaming,
            dimmed: session.is_dimmed(idx),
            ..*ctx
        };
        let item_rows = render_item(item, item_ctx);
        if item_rows.is_empty() {
            continue;
        }
        let sp = spacing_kind(item, &item_rows, role);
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
        (0..earliest_idx).any(|i| item_shows_row(&items[i], view.thoughts, view.detail))
    };

    // Assemble rows in forward order with `(item_idx, is_first_row_of_item)`.
    let mut tagged: Vec<(usize, usize, TranscriptRow)> = Vec::with_capacity(accumulated);
    for (idx, chunk) in chunks_rev.into_iter().rev() {
        let is_sep = chunk.len() == 1 && chunk[0].spans.is_empty() && chunk[0].bg == RowBg::None;
        for (r_i, row) in chunk.into_iter().enumerate() {
            // The place of the row in its item. A separator is the row 0.
            tagged.push((idx, if is_sep { 0 } else { r_i + 1 }, row));
        }
    }

    let skip = tagged.len().saturating_sub(viewport);
    let visible_slice = &tagged[skip..];

    let mut rows: Vec<TranscriptRow> = visible_slice
        .iter()
        .map(|(idx, _, row)| {
            let mut row = row.clone();
            // A separator has no spans and no item. A half row has an item.
            row.item = (!row.spans.is_empty() || row.half.is_some()).then_some(*idx);
            row
        })
        .collect();

    // Sticky prompt check when `viewport >= 3`.
    if viewport >= 3
        && let Some(&(top_item_idx, top_place, _)) = visible_slice.first()
        && (skip > 0 || has_rows_above_rendered)
        && let Some((u_idx, user_msg)) = newest_user_message_at_or_before(items, top_item_idx)
    {
        // The prompt is above when the first row of its text is above the view.
        // The row of the item is the place 1 for its half row, and 2 for that text.
        let prompt_above = u_idx < top_item_idx || top_place == 0 || top_place > 2;
        if prompt_above {
            rows[0] = render_sticky_prompt(user_msg, options);
            clear_half_row_under(&mut rows, u_idx);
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
        // The first row of its text is the row after its half row.
        && user_first_row + 1 < effective_top
        && let Some((u_idx, user_msg)) = newest_user_message_at_or_before(items, top_item_idx)
        && !rows.is_empty()
    {
        rows[0] = render_sticky_prompt(user_msg, options);
        clear_half_row_under(&mut rows, u_idx);
    }

    // `↓ N new` row on the last transcript row while not loading and `N >= 1`.
    if !session.is_loading() && seen_items < items.len() {
        let new_count = new_items(items, seen_items, view);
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

/// The count of the items from `seen` that show a row. A tool call of a
/// folded run row shows none: its run row shows for it, and counts once.
fn new_items(items: &[Item], seen: usize, view: &TranscriptView) -> usize {
    let mut memo = None;
    (seen..items.len())
        .filter(|&idx| item_shows_row(&items[idx], view.thoughts, view.detail))
        .filter(|&idx| {
            !matches!(
                role_with(items, idx, view, &mut memo),
                ExploreRole::Member {
                    open: false,
                    run: true,
                    ..
                }
            )
        })
        .count()
}

/// The sticky row has no half row: the row under it, when it is the half row
/// of the user message `item`, becomes an empty row.
fn clear_half_row_under(rows: &mut [TranscriptRow], item: usize) {
    if let Some(row) = rows.get_mut(1)
        && row.half == Some(HalfRow::Upper)
        && row.item == Some(item)
    {
        row.half = None;
    }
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
        session,
        session_cwd: session.cwd.as_deref(),
        terminals: &session.terminals,
        child_title: &|_| None,
        children: &session.child_summaries,
        message_label: &|_| "Session message".to_owned(),
        thoughts: session.transcript.thoughts,
        detail: session.transcript.detail,
        role: ExploreRole::Outside,
        band_diff: None,
        now: None,
        thought_streams: false,
        dimmed: false,
        spinner_step: None,
        fork_facts: false,
        fork: None,
        options,
    }
}

/// Whether the Explored row that starts at the item `first` shows its child
/// rows. With no choice of the user, it is open in full detail.
fn group_is_open(view: &TranscriptView, first: usize) -> bool {
    view.explored_open
        .get(&first)
        .copied()
        .unwrap_or(view.detail == Detail::Full)
}

/// Whether the rows of a group of `view` are run rows: the detail is quiet.
fn runs(view: &TranscriptView) -> bool {
    view.detail == Detail::Quiet
}

/// The first and the last item of the Explored row or of the run row that
/// holds the tool call `idx`.
///
/// An Explored row holds the reads, the searches and the fetches that follow
/// each other with no item that shows a row between them. A run row of quiet
/// detail holds the tool calls of each kind by the same rule. An item that
/// shows no row, such as a hidden thought, does not end it.
fn group_around(
    items: &[Item],
    idx: usize,
    view: &TranscriptView,
    memo: &mut Option<(usize, usize)>,
) -> Option<(usize, usize)> {
    let run = runs(view);
    let explores =
        |item: &Item| matches!(item, Item::ToolCall(call) if tool::groups(&call.kind, run));
    if !items.get(idx).is_some_and(explores) {
        return None;
    }
    if let Some((first, last)) = *memo
        && (first..=last).contains(&idx)
    {
        return Some((first, last));
    }
    let mut first = idx;
    for back in (0..idx).rev() {
        match &items[back] {
            item if explores(item) => first = back,
            other if item_shows_row(other, view.thoughts, view.detail) => break,
            _ => {}
        }
    }
    let mut last = idx;
    for (next, item) in items.iter().enumerate().skip(idx + 1) {
        match item {
            item if explores(item) => last = next,
            other if item_shows_row(other, view.thoughts, view.detail) => break,
            _ => {}
        }
    }
    *memo = Some((first, last));
    Some((first, last))
}

/// The place of the item `idx` in its Explored row, with `memo` to find the
/// row of a neighbour fast.
fn role_with(
    items: &[Item],
    idx: usize,
    view: &TranscriptView,
    memo: &mut Option<(usize, usize)>,
) -> ExploreRole {
    match group_around(items, idx, view, memo) {
        None => ExploreRole::Outside,
        Some((first, last)) => {
            let open = group_is_open(view, first);
            let run = runs(view);
            if idx == first {
                ExploreRole::Lead {
                    first,
                    last,
                    open,
                    run,
                }
            } else {
                ExploreRole::Member {
                    first,
                    last,
                    open,
                    run,
                }
            }
        }
    }
}

/// The place of the item `idx` in its Explored row.
fn role_at(items: &[Item], idx: usize, view: &TranscriptView) -> ExploreRole {
    role_with(items, idx, view, &mut None)
}

/// The place of each item in its Explored row.
fn all_roles(items: &[Item], view: &TranscriptView) -> Vec<ExploreRole> {
    let mut memo = None;
    (0..items.len())
        .map(|idx| role_with(items, idx, view, &mut memo))
        .collect()
}

/// Where the cursor of the viewer goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CursorMove {
    Up(usize),
    Down(usize),
    Top,
    Bottom,
}

/// A place of the cursor of the viewer: an item, or the Explored row that
/// starts at the item.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Stop {
    pub item: usize,
    pub explored: bool,
}

/// The places that the cursor of the viewer can stand on, in order: the items
/// with a row, and the Explored rows. The child rows of an opened Explored
/// row are places too. A folded one has none, because its row stands for its
/// tool calls.
pub(crate) fn viewer_stops(session: &Session) -> Vec<Stop> {
    let view = &session.transcript;
    let items = session.timeline.items();
    let roles = all_roles(items, view);
    let mut stops = Vec::new();
    for (item, role) in roles.into_iter().enumerate() {
        if !item_shows_row(&items[item], view.thoughts, view.detail) {
            continue;
        }
        match role {
            ExploreRole::Outside => stops.push(Stop {
                item,
                explored: false,
            }),
            ExploreRole::Lead { open, .. } => {
                stops.push(Stop {
                    item,
                    explored: true,
                });
                if open {
                    stops.push(Stop {
                        item,
                        explored: false,
                    });
                }
            }
            ExploreRole::Member { open: true, .. } => stops.push(Stop {
                item,
                explored: false,
            }),
            ExploreRole::Member { open: false, .. } => {}
        }
    }
    stops
}

/// The place of the cursor of the viewer. It is always a place that exists.
/// The item under the viewer cursor and its fork point. An Explored row has
/// none: it shows no fork fact.
pub(crate) fn viewer_fork_point(session: &Session) -> Option<(usize, crate::model::ForkPoint)> {
    let stop = viewer_stop(session).filter(|stop| !stop.explored)?;
    session
        .fork_point(stop.item)
        .map(|point| (stop.item, point))
}

pub(crate) fn viewer_stop(session: &Session) -> Option<Stop> {
    let stops = viewer_stops(session);
    let at = Stop {
        item: session.transcript.viewer_cursor,
        explored: session.transcript.viewer_on_explored,
    };
    if stops.contains(&at) {
        return Some(at);
    }
    stops
        .iter()
        .copied()
        .rev()
        .find(|stop| stop.item <= at.item)
        .or_else(|| stops.first().copied())
}

/// The item of the cursor of the viewer. It is always an item that shows a row.
/// On an Explored row it is its first tool call.
pub(crate) fn viewer_cursor(session: &Session) -> Option<usize> {
    viewer_stop(session).map(|stop| stop.item)
}

/// The tool calls that the cursor of the viewer stands for: the tool calls of
/// an Explored row or of a run row, and the tool call of a tool row or of a
/// child row.
pub(crate) fn viewer_calls(session: &Session) -> Vec<usize> {
    let Some(stop) = viewer_stop(session) else {
        return Vec::new();
    };
    let items = session.timeline.items();
    match role_at(items, stop.item, &session.transcript) {
        ExploreRole::Lead {
            first, last, run, ..
        } if stop.explored => (first..=last)
            .filter(
                |&idx| matches!(&items[idx], Item::ToolCall(call) if tool::groups(&call.kind, run)),
            )
            .collect(),
        _ => vec![stop.item],
    }
}

/// The tool calls of [`viewer_calls`]. On a run row the open ones go first,
/// each part in the order of the timeline. On each other row the order is the
/// order of the timeline.
pub(crate) fn viewer_calls_open_first(session: &Session) -> Vec<usize> {
    if !viewer_on_run(session) {
        return viewer_calls(session);
    }
    let items = session.timeline.items();
    let is_open =
        |&idx: &usize| matches!(&items[idx], Item::ToolCall(call) if call.status.is_open());
    let (mut open, rest): (Vec<usize>, Vec<usize>) =
        viewer_calls(session).into_iter().partition(is_open);
    open.extend(rest);
    open
}

/// Whether the cursor of the viewer is on a run row of quiet detail.
pub(crate) fn viewer_on_run(session: &Session) -> bool {
    viewer_stop(session).is_some_and(|stop| {
        stop.explored && role_at(session.timeline.items(), stop.item, &session.transcript).in_run()
    })
}

/// Put the cursor of the viewer on `stop`.
pub(crate) fn set_stop(session: &mut Session, stop: Stop) {
    session.transcript.viewer_cursor = stop.item;
    session.transcript.viewer_on_explored = stop.explored;
}

/// Move the cursor of the viewer.
pub(crate) fn viewer_move(session: &mut Session, movement: CursorMove) {
    let stops = viewer_stops(session);
    let Some(current) = viewer_stop(session) else {
        return;
    };
    let place = stops.iter().position(|&stop| stop == current).unwrap_or(0);
    let target = match movement {
        CursorMove::Up(count) => place.saturating_sub(count),
        CursorMove::Down(count) => (place + count).min(stops.len() - 1),
        CursorMove::Top => 0,
        CursorMove::Bottom => stops.len() - 1,
    };
    set_stop(session, stops[target]);
}

/// `view.toggle_item`: on an Explored row or a run row, open it in place or
/// fold it. On a tool row, a child row or another row, open or fold the
/// detail of that item.
pub(crate) fn viewer_toggle_item(session: &mut Session) {
    let Some(stop) = viewer_stop(session) else {
        return;
    };
    toggle_item_at(session, stop.item, stop.explored);
}

/// Open or fold the item `cursor`. With `explored`, the item is the first tool
/// call of an Explored row or of a run row, and the row opens or folds. A
/// tool call of a folded row opens it. Another item shows full detail when
/// it shows folded detail, and the detail of the view when it shows full detail.
pub(crate) fn toggle_item_at(session: &mut Session, cursor: usize, explored: bool) {
    let view = &session.transcript;
    let items = session.timeline.items();
    match role_at(items, cursor, view) {
        ExploreRole::Lead { first, open, .. } if explored || !open => {
            session.transcript.explored_open.insert(first, !open);
            return;
        }
        ExploreRole::Member { open: false, .. } => {
            if let Some((first, _)) = group_around(items, cursor, view, &mut None) {
                session.transcript.explored_open.insert(first, true);
            }
            return;
        }
        _ => {}
    }
    let view = &mut session.transcript;
    let current = view
        .item_detail
        .get(&cursor)
        .copied()
        .unwrap_or(view.detail);
    let next = match (current, view.detail) {
        (Detail::Full, Detail::Full) => Detail::Compact,
        (Detail::Full, folded) => folded,
        _ => Detail::Full,
    };
    view.item_detail.insert(cursor, next);
}

/// Open the Explored row or the run row of the item `idx`, so that its child rows show.
pub(crate) fn open_group_of(session: &mut Session, idx: usize) {
    let view = &session.transcript;
    if let Some((first, _)) = group_around(session.timeline.items(), idx, view, &mut None) {
        session.transcript.explored_open.insert(first, true);
    }
}

/// `view.toggle_all`: open each Explored row, each run row and each tool call
/// when one shows folded detail. If not, fold each tool call and each row.
pub(crate) fn viewer_toggle_all(session: &mut Session) {
    let run = runs(&session.transcript);
    let roles = all_roles(session.timeline.items(), &session.transcript);
    let calls: Vec<usize> = session
        .timeline
        .items()
        .iter()
        .enumerate()
        .filter(|&(idx, item)| match item {
            // A shown `think` tool call is a card with no detail to toggle. In
            // a run row it is a child row.
            Item::ToolCall(call) if call.kind == ToolKind::Think => {
                run || session.transcript.thoughts != Thoughts::Shown
            }
            Item::ToolCall(_) => true,
            // In quiet detail, each other item with a detail opens and folds too.
            other => {
                run && item_shows_row(other, session.transcript.thoughts, Detail::Quiet)
                    && item_has_detail(session, idx, roles[idx])
            }
        })
        .map(|(idx, _)| idx)
        .collect();
    let view = &mut session.transcript;
    let folded = roles.iter().any(|role| {
        matches!(
            role,
            ExploreRole::Lead { open: false, .. } | ExploreRole::Member { open: false, .. }
        )
    }) || calls
        .iter()
        .any(|idx| view.item_detail.get(idx).copied().unwrap_or(view.detail) != Detail::Full);
    let next = if folded {
        Detail::Full
    } else if run {
        Detail::Quiet
    } else {
        Detail::Compact
    };
    for role in roles {
        if let ExploreRole::Lead { first, .. } = role {
            view.explored_open.insert(first, folded);
        }
    }
    for idx in calls {
        view.item_detail.insert(idx, next);
    }
}

/// Whether the item `idx` has a detail that `view.toggle_item` opens and folds.
pub(crate) fn item_has_detail(session: &Session, idx: usize, role: ExploreRole) -> bool {
    use crate::model::{CompactionStatus, ContentBlock, ResourceBody};
    let view = &session.transcript;
    let text_resource = |blocks: &[ContentBlock]| {
        blocks.iter().any(|block| {
            matches!(
                block,
                ContentBlock::Resource {
                    body: ResourceBody::Text(_),
                    ..
                }
            )
        })
    };
    match &session.timeline.items()[idx] {
        // A `think` tool call shows as a thought, except in a run row.
        Item::ToolCall(call) if call.kind == ToolKind::Think => {
            role.in_run() || view.thoughts != Thoughts::Shown
        }
        Item::ToolCall(_) | Item::ShellCommand(_) => true,
        Item::Message(m) if m.kind == MessageKind::Thought => {
            view.thoughts != Thoughts::Shown || text_resource(&m.content)
        }
        Item::Message(m) => text_resource(&m.content),
        Item::SessionMessage(m) => text_resource(&m.content),
        Item::Compaction(c) => {
            c.status == CompactionStatus::Completed && blocks::summary_line_count(&c.summary) > 0
        }
        Item::Subagent(child) => session
            .child_summaries
            .get(child)
            .is_some_and(|summary| summary.preview.is_some()),
        _ => false,
    }
}

/// Put the cursor of the viewer on the last item that shows a row.
pub(crate) fn viewer_open(session: &mut Session) {
    if let Some(&last) = viewer_stops(session).last() {
        set_stop(session, last);
    }
}
