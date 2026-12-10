//! Transcript view model: item formatting, Markdown, syntax colour, tables,
//! thoughts, notes, follow, scroll and resize anchoring.

mod blocks;
pub(crate) mod diff;
mod layout;
pub(crate) mod markdown;
pub(crate) mod source;
pub(crate) mod style;
mod syntax;
mod table;
pub(crate) mod tool;
pub(crate) mod viewer;
pub(crate) mod wrap;

use std::collections::HashMap;
use std::ops::Range;
use std::sync::{Arc, Mutex};

use crate::icons::IconForm;
use crate::model::{Item, MessageKind, Session, ToolKind};
use crate::settings::{Detail, Thoughts};

pub use blocks::format_binary_size;
pub(crate) use layout::{Scene, render_options};
pub use layout::{take_built_items, take_layout_scans, watch_built_items};
pub use style::{
    HalfRow, LinkId, RowBg, SpanRole, SpanStyle, TranscriptFrame, TranscriptRow, TranscriptSpan,
    WordBg,
};
pub use syntax::Language;
pub use viewer::{Highlight, ViewerFrame, ViewerList, ViewerRow, ViewerState};
pub use wrap::{TEXT_COLUMN, effective_text_width};

use blocks::{item_shows_row, render_sticky_prompt};
use layout::{LayoutCache, Pass, RowAnchor, SpacingKind, needs_separator, spacing_kind};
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
pub(crate) enum ScrollState {
    #[default]
    Follow,
    At {
        top: usize,
        anchor: RowAnchor,
        seen_items: usize,
    },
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

    /// Take the scroll that a scroll function gave.
    pub(crate) fn set_scroll(&mut self, scroll: ScrollState) {
        self.scroll = scroll;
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

/// Read the current layout of the transcript view of `session`.
fn with_layout<R>(session: &Session, scene: &Scene<'_>, read: impl FnOnce(&LayoutCache) -> R) -> R {
    let pass = Pass::new(session, scene, scene.options(session), false);
    let mut cache = session.transcript.cache.lock().unwrap();
    cache.refresh(&pass);
    read(&cache)
}

/// The scroll with the view at the row `top`.
fn scroll_at(session: &Session, cache: &LayoutCache, top: usize) -> ScrollState {
    let seen_items = match session.transcript.scroll {
        ScrollState::Follow => session.timeline.items().len(),
        ScrollState::At { seen_items, .. } => seen_items,
    };
    ScrollState::At {
        top,
        anchor: cache.anchor_at(top),
        seen_items,
    }
}

/// The first row of the view.
fn current_top(session: &Session, max_top: usize) -> usize {
    match session.transcript.scroll {
        ScrollState::Follow => max_top,
        ScrollState::At { top, .. } => top.min(max_top),
    }
}

/// The scroll after the view moved up by half of its height.
pub(crate) fn scroll_up(
    session: &Session,
    scene: &Scene<'_>,
    viewport_height: usize,
) -> Option<ScrollState> {
    let step = (viewport_height.max(1) / 2).max(1);
    scroll_up_by(session, scene, viewport_height, step)
}

/// The scroll after the view moved up by `step` rows. `None`: no change.
pub(crate) fn scroll_up_by(
    session: &Session,
    scene: &Scene<'_>,
    viewport_height: usize,
    step: usize,
) -> Option<ScrollState> {
    let viewport = viewport_height.max(1);
    with_layout(session, scene, |cache| {
        let max_top = cache.total_rows().saturating_sub(viewport);
        let cur_top = current_top(session, max_top);
        (cur_top > 0).then(|| scroll_at(session, cache, cur_top.saturating_sub(step)))
    })
}

/// The scroll after the view moved down by half of its height.
pub(crate) fn scroll_down(
    session: &Session,
    scene: &Scene<'_>,
    viewport_height: usize,
) -> Option<ScrollState> {
    let step = (viewport_height.max(1) / 2).max(1);
    scroll_down_by(session, scene, viewport_height, step)
}

/// The scroll after the view moved down by `step` rows. `None`: no change.
pub(crate) fn scroll_down_by(
    session: &Session,
    scene: &Scene<'_>,
    viewport_height: usize,
    step: usize,
) -> Option<ScrollState> {
    let ScrollState::At { top, .. } = session.transcript.scroll else {
        return None;
    };
    let viewport = viewport_height.max(1);
    with_layout(session, scene, |cache| {
        let max_top = cache.total_rows().saturating_sub(viewport);
        let new_top = top.saturating_add(step);
        Some(if new_top >= max_top {
            ScrollState::Follow
        } else {
            scroll_at(session, cache, new_top)
        })
    })
}

/// The scroll with the view at the first row. `None`: no change.
pub(crate) fn scroll_top(
    session: &Session,
    scene: &Scene<'_>,
    viewport_height: usize,
) -> Option<ScrollState> {
    scroll_up_by(session, scene, viewport_height, usize::MAX)
}

pub(crate) fn scroll_bottom(session: &mut Session) {
    session.transcript.scroll = ScrollState::Follow;
}

/// The scroll that keeps the anchor after a change of the layout. `None`: the
/// view follows.
pub(crate) fn reanchor_on_resize(
    session: &Session,
    scene: &Scene<'_>,
    viewport_height: usize,
) -> Option<ScrollState> {
    let ScrollState::At { anchor, .. } = session.transcript.scroll else {
        return None;
    };
    let viewport = viewport_height.max(1);
    with_layout(session, scene, |cache| {
        let max_top = cache.total_rows().saturating_sub(viewport);
        let new_top = cache.row_for_anchor(anchor).min(max_top);
        Some(scroll_at(session, cache, new_top))
    })
}

/// Render the visible frame of `session`'s transcript for the height `height`.
pub(crate) fn render_session_frame(
    session: &Session,
    scene: &Scene<'_>,
    height: u16,
) -> TranscriptFrame {
    let width = scene.width;
    let options = scene.options(session);
    let text_width = options.width;
    let viewport = usize::from(height);
    if viewport == 0 || text_width == 0 {
        return TranscriptFrame {
            rows: Vec::new(),
            text_width,
        };
    }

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

    let pass = Pass::new(session, scene, options, false);
    match session.transcript.scroll {
        ScrollState::Follow => render_following(session, &pass, viewport, options),
        ScrollState::At {
            top, seen_items, ..
        } => render_scrolled(session, &pass, top, seen_items, viewport, options),
    }
}

/// Fast `O(viewport)` backward render when following the end of the timeline:
/// renders only the last items needed to fill `viewport` rows, even on a
/// 10 000-item timeline.
fn render_following(
    session: &Session,
    pass: &Pass<'_>,
    viewport: usize,
    options: RenderOptions,
) -> TranscriptFrame {
    let items = session.timeline.items();
    let view = &session.transcript;
    let mut cache = view.cache.lock().unwrap();
    cache.begin(pass);

    // Collect rendered chunks backwards from the last item. `None` is a separator.
    let mut chunks_rev: Vec<(usize, Option<Arc<Vec<TranscriptRow>>>)> = Vec::new();
    let mut next_spacing = SpacingKind::Hidden;
    let mut accumulated = 0usize;
    let mut group = None;

    for idx in (0..items.len()).rev() {
        let role = role_with(items, idx, view, &mut group);
        let item_rows = cache.rows_with_role(pass, idx, role);
        if item_rows.is_empty() {
            continue;
        }
        let sp = spacing_kind(&items[idx], &item_rows, role);
        if needs_separator(sp, next_spacing) {
            chunks_rev.push((idx, None));
            accumulated += 1;
        }
        accumulated += item_rows.len();
        chunks_rev.push((idx, Some(item_rows)));
        next_spacing = sp;

        if accumulated > viewport {
            break;
        }
    }

    // The earliest item that the walk reached.
    let earliest_idx = chunks_rev.last().map_or(0, |(idx, _)| *idx);
    cache.keep(earliest_idx..items.len());
    drop(cache);

    // Check whether there is any earlier visible item above `earliest_idx` (meaning a separator
    // or earlier row exists above what we rendered when `accumulated == viewport`).
    let has_rows_above_rendered = if accumulated > viewport {
        true
    } else {
        (0..earliest_idx).any(|i| item_shows_row(&items[i], view.thoughts, view.detail))
    };

    // Take the last `viewport` rows in forward order.
    let skip = accumulated.saturating_sub(viewport);
    let mut rows: Vec<TranscriptRow> = Vec::with_capacity(accumulated - skip);
    // The first row in view: its item and its place in the item. A separator
    // is the place 0.
    let mut first_in_view = None;
    let mut before = 0usize;
    for (idx, chunk) in chunks_rev.into_iter().rev() {
        let Some(chunk) = chunk else {
            if before >= skip {
                first_in_view.get_or_insert((idx, 0));
                rows.push(TranscriptRow::empty());
            }
            before += 1;
            continue;
        };
        let from = skip.saturating_sub(before).min(chunk.len());
        if from < chunk.len() {
            first_in_view.get_or_insert((idx, from + 1));
        }
        for row in &chunk[from..] {
            let mut row = row.clone();
            // A separator has no spans and no item. A half row has an item.
            row.item = (!row.spans.is_empty() || row.half.is_some()).then_some(idx);
            rows.push(row);
        }
        before += chunk.len();
    }

    // Sticky prompt check when `viewport >= 3`.
    if viewport >= 3
        && let Some((top_item_idx, top_place)) = first_in_view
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

    TranscriptFrame {
        rows,
        text_width: options.width,
    }
}

/// Render `viewport` rows starting at `top` using the incremental layout cache.
fn render_scrolled(
    session: &Session,
    pass: &Pass<'_>,
    top: usize,
    seen_items: usize,
    viewport: usize,
    options: RenderOptions,
) -> TranscriptFrame {
    let items = session.timeline.items();
    let view = &session.transcript;
    let text_width = options.width;

    let mut cache = view.cache.lock().unwrap();
    cache.refresh(pass);
    let max_top = cache.total_rows().saturating_sub(viewport);
    let effective_top = top.min(max_top);
    let first_item = cache.first_item_at(effective_top);
    let mut shown: Range<usize> = first_item..first_item;

    let mut rows: Vec<TranscriptRow> = Vec::with_capacity(viewport);
    let mut top_item_idx = first_item;
    let mut user_first_row_lookup: Option<usize> = None;

    for idx in first_item..cache.len() {
        let Some((item_start, count)) = cache.span(idx) else {
            break;
        };
        if count == 0 {
            continue;
        }
        let sep_before = cache.has_separator(idx);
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
        if rows.len() >= viewport {
            break;
        }

        let rendered = cache.rows(pass, idx);
        shown.end = idx + 1;
        let from = effective_top.saturating_sub(item_start).min(rendered.len());
        for row in &rendered[from..] {
            if rows.is_empty() {
                top_item_idx = idx;
            }
            let mut row = row.clone();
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
    cache.keep(shown);

    if viewport >= 3
        && let Some((u_idx, _)) = newest_user_message_at_or_before(items, top_item_idx)
    {
        user_first_row_lookup = cache.span(u_idx).map(|(start, _)| start);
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
