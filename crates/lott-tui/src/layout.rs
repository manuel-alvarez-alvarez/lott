//! The regions of the main screen and the rows of the live area.

use ratatui::layout::Rect;

/// The most rows of the live area.
pub const LIVE_ROWS: u16 = 8;

/// The rows of the rule of the composer.
const COMPOSER_RULE: u16 = 1;

/// The rows that the capabilities give to the live area, before the fit.
///
/// Each later task fills the rows of its capability.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LiveArea {
    pub status: Option<String>,
    /// The spinner frame of the status row.
    pub spinner: Option<String>,
    pub subagents: Option<String>,
    pub background: Option<String>,
    pub plan: Vec<String>,
    /// The styled rows of `plan`. A row of `plan` shows as a styled row when
    /// it has a styled row at the same index.
    pub plan_styled: Vec<lott_core::transcript::TranscriptRow>,
    pub queue: Vec<String>,
    /// The rows of `queue`, each with its kind and its fact. A row of `queue`
    /// shows with its fact when it has a row at the same index.
    pub queue_rows: Vec<lott_core::LiveRow>,
}

/// The place of a row of the live area.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LiveKind {
    Status,
    Subagents,
    Background,
    /// A row of the plan, with its index in `plan`.
    Plan(usize),
    /// A row of the queue, with its index in `queue`.
    Queue(usize),
}

impl LiveArea {
    /// The rows in their order, after the removal of rows until they fit in
    /// `room` rows.
    pub fn fit(&self, room: u16) -> Vec<&str> {
        self.fit_rows(room)
            .into_iter()
            .map(|(row, _)| row)
            .collect()
    }

    /// The rows of [`LiveArea::fit`], each with its place.
    pub fn fit_rows(&self, room: u16) -> Vec<(&str, LiveKind)> {
        let room = usize::from(room.min(LIVE_ROWS));
        let mut plan = self.plan.len();
        let mut queue = self.queue.len();
        let mut background = self.background.is_some();
        let mut subagents = self.subagents.is_some();
        let status = usize::from(self.status.is_some());
        let count = |plan, queue, background: bool, subagents: bool| {
            status + usize::from(subagents) + usize::from(background) + plan + queue
        };
        // The order of the removal.
        if count(plan, queue, background, subagents) > room {
            plan = plan.min(1);
        }
        if count(plan, queue, background, subagents) > room {
            queue = queue.min(1);
        }
        if count(plan, queue, background, subagents) > room {
            background = false;
        }
        if count(plan, queue, background, subagents) > room {
            subagents = false;
        }
        if count(plan, queue, background, subagents) > room {
            plan = 0;
        }
        if count(plan, queue, background, subagents) > room {
            queue = 0;
        }
        let rows = self
            .status
            .iter()
            .map(|row| (row.as_str(), LiveKind::Status))
            .chain(
                self.subagents
                    .iter()
                    .filter(|_| subagents)
                    .map(|row| (row.as_str(), LiveKind::Subagents)),
            )
            .chain(
                self.background
                    .iter()
                    .filter(|_| background)
                    .map(|row| (row.as_str(), LiveKind::Background)),
            )
            .chain(
                self.plan
                    .iter()
                    .enumerate()
                    .take(plan)
                    .map(|(index, row)| (row.as_str(), LiveKind::Plan(index))),
            )
            .chain(
                self.queue
                    .iter()
                    .enumerate()
                    .take(queue)
                    .map(|(index, row)| (row.as_str(), LiveKind::Queue(index))),
            );
        rows.take(room).collect()
    }
}

/// The five regions of the main screen, from the top.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Regions {
    pub transcript: Rect,
    pub live: Rect,
    pub composer: Rect,
    /// The rule between the composer and the footer.
    pub footer_rule: Rect,
    pub footer: Rect,
    /// The whole screen.
    pub screen: Rect,
}

impl Regions {
    /// The regions of `area` for a composer with `text_rows` rows of text and
    /// a live area that asks for `live_rows` rows.
    ///
    /// The live area gets at most [`LIVE_ROWS`] rows, and leaves the
    /// transcript one row or more.
    pub fn new(area: Rect, text_rows: u16, live_rows: u16) -> Regions {
        Regions::with_composer(
            area,
            text_rows.max(1).saturating_add(COMPOSER_RULE),
            live_rows,
        )
    }

    /// The regions of `area` for a composer region of `composer_rows` rows in
    /// all, and a live area that asks for `live_rows` rows.
    pub fn with_composer(area: Rect, composer_rows: u16, live_rows: u16) -> Regions {
        let footer = 1.min(area.height);
        let footer_rule = 1.min(area.height - footer);
        // The transcript keeps one row.
        let composer = composer_rows.min(area.height.saturating_sub(footer + footer_rule + 1));
        let left = area.height - footer - footer_rule - composer;
        let live = live_rows.min(Regions::live_room(left));
        let transcript = left - live;
        let mut y = area.y;
        let mut take = |height: u16| {
            let rect = Rect::new(area.x, y, area.width, height);
            y += height;
            rect
        };
        Regions {
            transcript: take(transcript),
            live: take(live),
            composer: take(composer),
            footer_rule: take(footer_rule),
            footer: take(footer),
            screen: area,
        }
    }

    /// The most rows of the live area when `left` rows are free above the
    /// composer.
    pub fn live_room(left: u16) -> u16 {
        left.saturating_sub(1).min(LIVE_ROWS)
    }

    /// Whether the screen is the smallest screen. An overlay and a dialog
    /// then use the full screen.
    pub fn is_smallest(&self) -> bool {
        lott_core::is_smallest_screen(self.screen.width, self.screen.height)
    }

    /// The area of an overlay: the transcript and the live area.
    pub fn overlay(&self) -> Rect {
        if self.is_smallest() {
            return self.screen;
        }
        self.transcript.union(self.live)
    }

    /// The area of a dialog of `rows` rows. It replaces the composer and takes
    /// more rows from the transcript and the live area when it needs them.
    pub fn dialog(&self, rows: u16) -> Rect {
        if self.is_smallest() {
            return self.screen;
        }
        self.dialog_in_place(rows)
    }

    /// The area of a dialog of `rows` rows over the composer, also on the
    /// smallest screen. A dialog that scrolls by its own height uses it.
    pub fn dialog_in_place(&self, rows: u16) -> Rect {
        let bottom = self.composer.bottom();
        // The transcript keeps one row.
        let top = self.transcript.y + 1.min(self.transcript.height);
        let height = rows.max(self.composer.height).min(bottom - top);
        Rect::new(
            self.composer.x,
            bottom - height,
            self.composer.width,
            height,
        )
    }
}
