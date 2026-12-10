//! The row layout of a timeline and the built rows of the items in view.
//!
//! [`LayoutCache`] holds the row count of each item, so that a scroll does not
//! build the rows again. It also holds the rows of the items in view. Each of
//! them has a [`RowKey`] with all that its rows depend on.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ops::{Range, RangeInclusive};
use std::path::PathBuf;
use std::sync::Arc;

use crate::model::{
    Activity, AnchorPosition, Cursor, Item, MessageKind, RequestKind, Session, SessionId,
    SessionMark, SessionMessage, ToolCall, ToolCallId, ToolContent, ToolKind, ToolStatus,
};
use crate::settings::{Detail, Settings, Thoughts};

use super::blocks::{ItemContext, child_elapsed, render_item, think_elapsed};
use super::style::{RenderOptions, TranscriptRow};
use super::tool::{ExploreRole, group_calls, open_seconds};
use super::{Face, TIME_COLUMNS, TranscriptView, all_roles, effective_text_width};

thread_local! {
    static BUILT: RefCell<Option<Vec<usize>>> = const { RefCell::new(None) };
    static SCANS: Cell<usize> = const { Cell::new(0) };
}

/// The count of the layouts of a whole timeline on this thread since the last
/// call. A test uses it to see that a scroll with no change does none.
#[doc(hidden)]
pub fn take_layout_scans() -> usize {
    SCANS.take()
}

/// Start to record the places of the items whose rows this thread builds. A
/// test uses it to see what a scroll builds.
#[doc(hidden)]
pub fn watch_built_items() {
    BUILT.set(Some(Vec::new()));
}

/// The places of the items whose rows this thread built since the last call.
#[doc(hidden)]
pub fn take_built_items() -> Vec<usize> {
    BUILT.with_borrow_mut(|built| built.as_mut().map(std::mem::take).unwrap_or_default())
}

/// All that the rows of a timeline need and that its session does not hold. A
/// scroll and a frame use the same scene, so that they build the same rows.
pub(crate) struct Scene<'a> {
    pub settings: &'a Settings,
    pub width: u16,
    pub child_title: &'a dyn Fn(&SessionId) -> Option<String>,
    pub message_label: &'a dyn Fn(&SessionMessage) -> String,
    pub face: Face<'a>,
}

/// The options of a render on a screen of `width` columns, with no spinner of
/// a tool call.
pub(crate) fn render_options(settings: &Settings, width: u16, face: &Face<'_>) -> RenderOptions {
    RenderOptions {
        width: effective_text_width(width, settings.ui.max_width),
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
        spinner: None,
    }
}

impl Scene<'_> {
    /// The options of a render of the rows of `session`.
    pub(super) fn options(&self, session: &Session) -> RenderOptions {
        RenderOptions {
            // A session that loads shows no motion.
            spinner: self.face.spinner_step.filter(|_| !session.is_loading()),
            ..render_options(self.settings, self.width, &self.face)
        }
    }

    /// The part of the context of a render that all items share.
    pub(super) fn context<'s>(
        &'s self,
        session: &'s Session,
        options: RenderOptions,
    ) -> ItemContext<'s> {
        ItemContext {
            session,
            session_cwd: session.cwd.as_deref(),
            terminals: &session.terminals,
            child_title: self.child_title,
            children: &session.child_summaries,
            message_label: self.message_label,
            thoughts: session.transcript.thoughts,
            detail: session.transcript.detail,
            role: ExploreRole::Outside,
            band_diff: self.face.band_diff,
            now: self.face.now,
            thought_streams: false,
            dimmed: false,
            spinner_step: self.face.spinner_step,
            fork: None,
            options,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct RowAnchor {
    item: usize,
    offset: usize,
    separator_before: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum SpacingKind {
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

pub(super) fn spacing_kind(item: &Item, rows: &[TranscriptRow], role: ExploreRole) -> SpacingKind {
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

pub(super) fn needs_separator(prev: SpacingKind, curr: SpacingKind) -> bool {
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

/// What changes each row of a layout. A change of it drops the whole cache.
#[derive(Debug, PartialEq, Eq)]
struct CacheParams {
    session: SessionId,
    cwd: Option<PathBuf>,
    /// With no spinner: [`Clock::spinner`] holds the step of a row.
    options: RenderOptions,
    thoughts: Thoughts,
    detail: Detail,
    /// The viewer shows the fork facts.
    fork_facts: bool,
}

/// The part of the rows of an item that comes from outside its timeline: the
/// names of other sessions. A change of a child summary gives its Subagent
/// item a new revision, so it is not here.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Outside {
    None,
    Label(String),
    Titles(Vec<Option<String>>),
}

/// What the rows of an item take from the spinner clock and from the time.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Clock {
    /// The step of the spinner of the rows.
    spinner: Option<usize>,
    /// The elapsed time of the rows, in whole seconds.
    seconds: Option<u64>,
}

/// A permission request that waits: its tool call, and the command that a row
/// of the tool call can name.
type Waiting = (ToolCallId, Option<String>);

/// All that the rows of one item depend on, apart from [`CacheParams`].
#[derive(Clone, Debug, PartialEq, Eq)]
struct RowKey {
    /// The revision of the item. A row of a group has the newest revision of
    /// the group.
    revision: u64,
    role: ExploreRole,
    override_detail: Option<Detail>,
    /// The item is a thought that still streams.
    streaming: bool,
    dimmed: bool,
    /// The band shows the diff of the tool call, so its rows show no diff.
    diff_hidden: bool,
    /// The position of the fork fact row of the item.
    fork: Option<AnchorPosition>,
    /// `None`: the rows do not change with the time.
    clock: Option<Clock>,
    /// The requests that wait for the tool calls of the rows.
    waiting: Vec<Waiting>,
    outside: Outside,
}

impl RowKey {
    /// Whether the key can change while the [`Stamp`] does not.
    fn is_watched(&self) -> bool {
        self.clock.is_some() || self.outside != Outside::None
    }
}

/// The permission requests of `session` that wait for a tool call.
fn waiting(session: &Session) -> impl Iterator<Item = (&ToolCallId, Option<&String>)> {
    session
        .requests
        .iter()
        .filter_map(|request| match &request.kind {
            RequestKind::Permission {
                tool_call: Some(call),
                details,
                ..
            } => {
                let command = details.as_ref().and_then(|d| d.command.as_ref());
                Some((call, command.map(|(text, _)| text)))
            }
            _ => None,
        })
}

/// The state that the keys of the items come from. While it does not change,
/// only a watched item can change.
#[derive(Debug, PartialEq, Eq)]
struct Stamp {
    version: u64,
    streaming: Option<usize>,
    item_detail: HashMap<usize, Detail>,
    explored_open: HashMap<usize, bool>,
    dimmed: Vec<Range<usize>>,
    waiting: Vec<Waiting>,
    band_diff: Option<ToolCallId>,
    cursors: Vec<Cursor>,
}

impl Stamp {
    fn new(
        session: &Session,
        view: &TranscriptView,
        streaming: Option<usize>,
        band_diff: Option<&ToolCallId>,
        fork_facts: bool,
    ) -> Self {
        Stamp {
            version: session.timeline.version(),
            streaming,
            item_detail: view.item_detail.clone(),
            explored_open: view.explored_open.clone(),
            dimmed: session.dimmed_ranges().to_vec(),
            waiting: waiting(session)
                .map(|(call, command)| (call.clone(), command.cloned()))
                .collect(),
            band_diff: band_diff.cloned(),
            cursors: if fork_facts {
                session.cursors.clone()
            } else {
                Vec::new()
            },
        }
    }
}

/// The thought that still streams.
fn streaming_item(session: &Session) -> Option<usize> {
    let newest = session.newest_item()?;
    let thought = matches!(
        session.timeline.items().get(newest),
        Some(Item::Message(message)) if message.kind == MessageKind::Thought
    );
    (thought && session.activity() == Activity::Running).then_some(newest)
}

/// The items whose tool calls show in the rows of the item `idx`: its group
/// for the first row of the group, and for the last row of an opened one.
fn group_range(role: ExploreRole, idx: usize) -> Option<RangeInclusive<usize>> {
    match role {
        ExploreRole::Lead { first, last, .. } => Some(first..=last),
        ExploreRole::Member {
            first,
            last,
            open: true,
            ..
        } if idx == last => Some(first..=last),
        _ => None,
    }
}

fn outside(scene: &Scene<'_>, item: &Item) -> Outside {
    match item {
        Item::SessionMessage(message) => Outside::Label((scene.message_label)(message)),
        Item::ToolCall(call) => {
            let titles: Vec<Option<String>> = call
                .content
                .iter()
                .filter_map(|content| match content {
                    ToolContent::Session(id) => Some((scene.child_title)(id)),
                    _ => None,
                })
                .collect();
            if titles.is_empty() {
                Outside::None
            } else {
                Outside::Titles(titles)
            }
        }
        _ => Outside::None,
    }
}

/// The layout of the timeline of one session at one time.
pub(super) struct Pass<'a> {
    session: &'a Session,
    /// The thought that still streams.
    streaming: Option<usize>,
    scene: &'a Scene<'a>,
    ctx: ItemContext<'a>,
    fork_facts: bool,
}

impl<'a> Pass<'a> {
    /// A pass with the `options` of the transcript view or of the viewer.
    pub(super) fn new(
        session: &'a Session,
        scene: &'a Scene<'a>,
        options: RenderOptions,
        fork_facts: bool,
    ) -> Self {
        Pass {
            session,
            streaming: streaming_item(session),
            scene,
            ctx: scene.context(session, options),
            fork_facts,
        }
    }

    /// The values that the rows of `item` take from the time. They are the
    /// values that [`render_item`] reads, so that a scroll and a frame at one
    /// time share the rows.
    fn clock(&self, item: &Item, role: ExploreRole, streaming: bool) -> Option<Clock> {
        let now = self.ctx.now;
        match item {
            Item::ToolCall(call) => self.tool_clock(call, role),
            Item::Compaction(compaction) => compaction.status.is_active().then_some(Clock {
                spinner: self.ctx.spinner_step,
                seconds: None,
            }),
            // A child that works shows its elapsed time.
            Item::Subagent(child) => {
                let summary = self.session.child_summaries.get(child)?;
                let works = matches!(summary.mark, SessionMark::Working | SessionMark::NeedsUser);
                (works && summary.ended.is_none()).then(|| Clock {
                    spinner: None,
                    seconds: child_elapsed(summary, now).map(|time| time.as_secs()),
                })
            }
            Item::Message(message) if streaming => Some(Clock {
                spinner: None,
                seconds: message
                    .thought_clock
                    .elapsed(now)
                    .map(|time| time.as_secs()),
            }),
            _ => None,
        }
    }

    fn tool_clock(&self, call: &ToolCall, role: ExploreRole) -> Option<Clock> {
        let calls = match role {
            ExploreRole::Lead {
                first, last, run, ..
            } => group_calls(self.session, first, last, run),
            // A member of a folded group shows no status.
            ExploreRole::Member { open: false, .. } => return None,
            _ => vec![call],
        };
        if !calls.iter().any(|call| call.status.is_open()) {
            return None;
        }
        // A `think` tool call shows as a thought, with its time and no spinner.
        if call.kind == ToolKind::Think && !role.in_run() {
            return Some(Clock {
                spinner: None,
                seconds: think_elapsed(call, self.ctx.now).map(|time| time.as_secs()),
            });
        }
        let moves = calls.iter().any(|c| c.status == ToolStatus::InProgress);
        Some(Clock {
            spinner: self.ctx.options.spinner.filter(|_| moves),
            // The row of one tool call shows no elapsed time while it works.
            seconds: matches!(role, ExploreRole::Lead { .. })
                .then(|| open_seconds(&calls, self.ctx.now))
                .flatten(),
        })
    }

    fn key(&self, idx: usize, role: ExploreRole) -> RowKey {
        let session = self.session;
        let item = &session.timeline.items()[idx];
        let group = group_range(role, idx);
        let revision = group
            .clone()
            .and_then(|group| group.map(|at| session.timeline.revision_of(at)).max())
            .unwrap_or_else(|| session.timeline.revision_of(idx));
        let streaming = self.streaming == Some(idx);
        let diff_hidden =
            matches!(item, Item::ToolCall(call) if self.ctx.band_diff == Some(&call.id));
        let waiting = match item {
            Item::ToolCall(call) if !session.requests.is_empty() => {
                let items = session.timeline.items();
                let calls: Vec<&ToolCallId> = match group {
                    Some(group) => items[group]
                        .iter()
                        .filter_map(|item| match item {
                            Item::ToolCall(call) => Some(&call.id),
                            _ => None,
                        })
                        .collect(),
                    None => vec![&call.id],
                };
                waiting(session)
                    .filter(|(call, _)| calls.contains(call))
                    .map(|(call, command)| (call.clone(), command.cloned()))
                    .collect()
            }
            _ => Vec::new(),
        };
        RowKey {
            revision,
            role,
            override_detail: session.transcript.item_detail.get(&idx).copied(),
            streaming,
            dimmed: session.is_dimmed(idx),
            diff_hidden,
            fork: self
                .fork_facts
                .then(|| session.fork_point(idx).map(|point| point.position))
                .flatten(),
            clock: self.clock(item, role, streaming),
            waiting,
            outside: outside(self.scene, item),
        }
    }
}

/// The layout of one item in the full timeline.
#[derive(Debug)]
struct CachedItem {
    key: RowKey,
    spacing: SpacingKind,
    /// `source_offset` of each rendered row of this item.
    row_offsets: Vec<usize>,
}

/// The built rows of one item.
#[derive(Debug)]
struct Built {
    key: RowKey,
    rows: Arc<Vec<TranscriptRow>>,
}

#[derive(Debug, Default)]
pub(super) struct LayoutCache {
    params: Option<CacheParams>,
    stamp: Option<Stamp>,
    items: Vec<CachedItem>,
    /// The items that can change while the stamp does not.
    watched: Vec<usize>,
    /// The rows of the items in view, and of the items that changed since.
    built: HashMap<usize, Built>,
    /// Start row of each item in the full timeline (excluding any separator row before it).
    item_starts: Vec<usize>,
    /// The row after the last row of each item.
    item_ends: Vec<usize>,
    /// Whether a 1-row blank separator immediately precedes item `i`.
    has_sep_before: Vec<bool>,
    total_rows: usize,
}

impl LayoutCache {
    /// Begin a frame or a scroll, and drop all that other params made.
    pub(super) fn begin(&mut self, pass: &Pass<'_>) {
        let view = &pass.session.transcript;
        let params = CacheParams {
            session: pass.session.id.clone(),
            cwd: pass.session.cwd.clone(),
            options: RenderOptions {
                spinner: None,
                ..pass.ctx.options
            },
            thoughts: view.thoughts,
            detail: view.detail,
            fork_facts: pass.fork_facts,
        };
        if self.params.as_ref() != Some(&params) {
            *self = LayoutCache {
                params: Some(params),
                ..LayoutCache::default()
            };
        }
    }

    /// Make the layout of the whole timeline current.
    pub(super) fn refresh(&mut self, pass: &Pass<'_>) {
        self.begin(pass);
        let session = pass.session;
        let view = &session.transcript;
        let stamp = Stamp::new(
            session,
            view,
            pass.streaming,
            pass.ctx.band_diff,
            pass.fork_facts,
        );
        // A first layout counts the rows only: no frame showed them.
        let keep = !self.items.is_empty();
        if self.stamp.as_ref() == Some(&stamp) {
            let mut moved = false;
            for idx in self.watched.clone() {
                let key = pass.key(idx, self.items[idx].key.role);
                moved |= self.lay(pass, idx, key, keep);
            }
            if moved {
                self.stack();
            }
            return;
        }

        SCANS.set(SCANS.get() + 1);
        let items = session.timeline.items();
        self.items.truncate(items.len());
        self.built.retain(|&idx, _| idx < items.len());
        self.watched.clear();
        for (idx, role) in all_roles(items, view).into_iter().enumerate() {
            let key = pass.key(idx, role);
            if key.is_watched() {
                self.watched.push(idx);
            }
            self.lay(pass, idx, key, keep);
        }
        self.stack();
        self.stamp = Some(stamp);
    }

    /// Lay out the item `idx` again when its key tells so. Whether the rows of
    /// the items after it move.
    fn lay(&mut self, pass: &Pass<'_>, idx: usize, key: RowKey, keep: bool) -> bool {
        if let Some(cached) = self.items.get(idx)
            && cached.key == key
        {
            return false;
        }
        let role = key.role;
        let rows = self.build(pass, idx, key.clone(), keep);
        let entry = CachedItem {
            key,
            spacing: spacing_kind(&pass.session.timeline.items()[idx], &rows, role),
            row_offsets: rows.iter().map(|row| row.source_offset).collect(),
        };
        match self.items.get_mut(idx) {
            Some(cached) => {
                let moved = cached.spacing != entry.spacing
                    || cached.row_offsets.len() != entry.row_offsets.len();
                *cached = entry;
                moved
            }
            None => {
                self.items.push(entry);
                true
            }
        }
    }

    /// The rows of the item `idx`: the cached ones when they still apply.
    fn build(
        &mut self,
        pass: &Pass<'_>,
        idx: usize,
        key: RowKey,
        keep: bool,
    ) -> Arc<Vec<TranscriptRow>> {
        if let Some(built) = self.built.get(&idx)
            && built.key == key
        {
            return Arc::clone(&built.rows);
        }
        BUILT.with_borrow_mut(|built| {
            if let Some(built) = built {
                built.push(idx);
            }
        });
        let view = &pass.session.transcript;
        let ctx = ItemContext {
            detail: key.override_detail.unwrap_or(view.detail),
            role: key.role,
            thought_streams: key.streaming,
            dimmed: key.dimmed,
            fork: key.fork,
            ..pass.ctx
        };
        let rows = Arc::new(render_item(&pass.session.timeline.items()[idx], ctx));
        if keep {
            let built = Built {
                key,
                rows: Arc::clone(&rows),
            };
            self.built.insert(idx, built);
        }
        rows
    }

    /// The rows of the item `idx` of a current layout.
    pub(super) fn rows(&mut self, pass: &Pass<'_>, idx: usize) -> Arc<Vec<TranscriptRow>> {
        let key = self.items[idx].key.clone();
        self.build(pass, idx, key, true)
    }

    /// The rows of the item `idx` with the role `role`, with no layout of the
    /// timeline. [`LayoutCache::begin`] comes first.
    pub(super) fn rows_with_role(
        &mut self,
        pass: &Pass<'_>,
        idx: usize,
        role: ExploreRole,
    ) -> Arc<Vec<TranscriptRow>> {
        let key = pass.key(idx, role);
        self.build(pass, idx, key, true)
    }

    /// Drop the rows of the items that are not in `view`.
    pub(super) fn keep(&mut self, view: Range<usize>) {
        self.built.retain(|idx, _| view.contains(idx));
    }

    /// Compute the cumulative row starts across the items (`O(N)` integer
    /// addition: ~3us for 10k items).
    fn stack(&mut self) {
        self.item_starts.clear();
        self.item_ends.clear();
        self.has_sep_before.clear();

        let mut total = 0usize;
        let mut prev_visible = SpacingKind::Hidden;
        for entry in &self.items {
            let sep = needs_separator(prev_visible, entry.spacing);
            if sep {
                total += 1;
            }
            self.has_sep_before.push(sep);
            self.item_starts.push(total);
            total += entry.row_offsets.len();
            self.item_ends.push(total);
            if entry.spacing != SpacingKind::Hidden {
                prev_visible = entry.spacing;
            }
        }
        self.total_rows = total;
    }

    pub(super) fn total_rows(&self) -> usize {
        self.total_rows
    }

    pub(super) fn len(&self) -> usize {
        self.items.len()
    }

    /// The start row of the item `idx` and the count of its rows.
    pub(super) fn span(&self, idx: usize) -> Option<(usize, usize)> {
        let item = self.items.get(idx)?;
        Some((self.item_starts[idx], item.row_offsets.len()))
    }

    pub(super) fn has_separator(&self, idx: usize) -> bool {
        self.has_sep_before[idx]
    }

    pub(super) fn role(&self, idx: usize) -> ExploreRole {
        self.items[idx].key.role
    }

    /// The first item with a row at `row` or after it. [`LayoutCache::len`]
    /// when there is none.
    pub(super) fn first_item_at(&self, row: usize) -> usize {
        // An item with no row ends where the item before it ends, so the
        // search never stops on it.
        self.item_ends.partition_point(|&end| end <= row)
    }

    pub(super) fn anchor_at(&self, target_row: usize) -> RowAnchor {
        if self.total_rows == 0 {
            return RowAnchor::default();
        }
        let clamped = target_row.min(self.total_rows - 1);
        let idx = self.first_item_at(clamped);
        let start = self.item_starts[idx];
        // A row before the start of its item is the separator.
        if clamped < start {
            return RowAnchor {
                item: idx,
                offset: 0,
                separator_before: true,
            };
        }
        RowAnchor {
            item: idx,
            offset: self.items[idx].row_offsets[clamped - start],
            separator_before: false,
        }
    }

    pub(super) fn row_for_anchor(&self, anchor: RowAnchor) -> usize {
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
