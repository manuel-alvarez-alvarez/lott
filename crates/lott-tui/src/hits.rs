//! The places that the last frame drew for the mouse: the rows of a list, the
//! options of a dialog and the area of a viewer. The terminal loop reads them
//! to find the target of a mouse event.

use std::cell::RefCell;

use ratatui::layout::{Position, Rect};

/// The rows of a list that the frame drew.
#[derive(Clone, Debug)]
pub(crate) struct ListHit {
    pub area: Rect,
    /// The index of the first entry that shows. An entry is a row or a heading.
    pub top: usize,
    /// The index of the selected row, not counting headings.
    pub selected: usize,
    /// The number of rows, not counting headings.
    pub len: usize,
    /// The indexes of the entries that are headings, in order.
    pub headings: Vec<usize>,
}

/// The dialog that the frame drew.
#[derive(Clone, Debug)]
pub(crate) struct DialogHit {
    pub area: Rect,
    /// The first row and the count of rows of each option.
    pub options: Vec<Option<(u16, u16)>>,
}

/// The viewer that the frame drew: the area of its rows, and the size that
/// the viewer drew for.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ViewerHit {
    pub rows: Rect,
    pub width: u16,
    pub height: u16,
}

#[derive(Default)]
struct Hits {
    list: Option<ListHit>,
    dialog: Option<DialogHit>,
    viewer: Option<ViewerHit>,
}

thread_local! {
    static HITS: RefCell<Hits> = RefCell::new(Hits::default());
}

pub(crate) fn clear() {
    HITS.with_borrow_mut(|hits| *hits = Hits::default());
}

pub(crate) fn set_list(hit: ListHit) {
    HITS.with_borrow_mut(|hits| hits.list = Some(hit));
}

pub(crate) fn set_dialog(hit: DialogHit) {
    HITS.with_borrow_mut(|hits| hits.dialog = Some(hit));
}

pub(crate) fn set_viewer(hit: ViewerHit) {
    HITS.with_borrow_mut(|hits| hits.viewer = Some(hit));
}

/// The list row at `at`, as the number of rows from the selected row.
pub(crate) fn list_delta(at: Position) -> Option<i32> {
    let hit = HITS.with_borrow(|hits| hits.list.clone())?;
    if !hit.area.contains(at) {
        return None;
    }
    let entry = hit.top + usize::from(at.y - hit.area.y);
    if hit.headings.contains(&entry) {
        return None;
    }
    let index = entry
        - hit
            .headings
            .iter()
            .filter(|heading| **heading < entry)
            .count();
    if index >= hit.len {
        return None;
    }
    let delta = i64::try_from(index).ok()? - i64::try_from(hit.selected).ok()?;
    i32::try_from(delta).ok()
}

pub(crate) fn list_contains(at: Position) -> bool {
    HITS.with_borrow(|hits| hits.list.as_ref().is_some_and(|hit| hit.area.contains(at)))
}

pub(crate) fn dialog_contains(at: Position) -> bool {
    HITS.with_borrow(|hits| {
        hits.dialog
            .as_ref()
            .is_some_and(|hit| hit.area.contains(at))
    })
}

/// The option of the dialog at `at`.
pub(crate) fn dialog_option(at: Position) -> Option<usize> {
    let hit = HITS.with_borrow(|hits| hits.dialog.clone())?;
    if !hit.area.contains(at) {
        return None;
    }
    hit.options.iter().position(|option| {
        option.is_some_and(|(first, count)| at.y >= first && at.y < first + count)
    })
}

pub(crate) fn viewer() -> Option<ViewerHit> {
    HITS.with_borrow(|hits| hits.viewer)
}
