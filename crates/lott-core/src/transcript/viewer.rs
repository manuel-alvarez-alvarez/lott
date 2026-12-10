//! The layout, the scroll, the search and the frame of the transcript viewer.

use std::sync::{Arc, Mutex};

use crate::model::{Item, MessageKind, Session};
use crate::settings::{Detail, Thoughts};

use super::blocks::{ItemContext, render_item};
use super::layout::{LayoutCache, Pass, RowAnchor, Scene};
use super::source::{CodeBlock, search_lines};
use super::style::RenderOptions;
use super::{
    ExploreRole, Stop, TranscriptRow, item_has_detail, open_group_of, role_at, set_stop,
    viewer_stop, viewer_stops,
};

/// A place where a line of an item contains the search text.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Match {
    pub item: usize,
    pub line: usize,
    pub col: usize,
}

/// The search of the viewer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Search {
    pub text: String,
    pub current: Option<Match>,
}

/// The list of the code blocks of an item.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct CodeList {
    pub blocks: Vec<CodeBlock>,
    pub selected: usize,
}

/// One image or audio block of the item of the cursor, in the list `Media`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct MediaChoice {
    pub audio: bool,
    pub mime_type: String,
    pub size: u64,
    pub data: Option<Arc<[u8]>>,
}

/// The list of the media blocks of an item.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct MediaList {
    pub choices: Vec<MediaChoice>,
    pub selected: usize,
}

type FoundKey = (String, usize, u64, Thoughts, Detail, String);

/// The state of the viewer that is not in the transcript view of a session.
#[derive(Debug, Default)]
pub struct ViewerState {
    /// The first row of the view.
    top: Option<RowAnchor>,
    /// The text of the search input, while it is open.
    pub(crate) input: Option<String>,
    pub(crate) search: Option<Search>,
    pub(crate) list: Option<CodeList>,
    pub(crate) media: Option<MediaList>,
    cache: Mutex<LayoutCache>,
    found: Mutex<Option<(FoundKey, Arc<Vec<Match>>)>>,
}

/// The range of the matches of `needle` in `line`, as character offsets.
pub(crate) fn find_all(line: &str, needle: &str, ignore_case: bool) -> Vec<(usize, usize)> {
    let fold = |c: char| {
        if ignore_case {
            c.to_lowercase().next().unwrap_or(c)
        } else {
            c
        }
    };
    let hay: Vec<char> = line.chars().map(fold).collect();
    let pat: Vec<char> = needle.chars().map(fold).collect();
    let mut found = Vec::new();
    if pat.is_empty() || pat.len() > hay.len() {
        return found;
    }
    let mut at = 0;
    while at + pat.len() <= hay.len() {
        if hay[at..at + pat.len()] == pat[..] {
            found.push((at, at + pat.len()));
            at += pat.len();
        } else {
            at += 1;
        }
    }
    found
}

/// Whether the search ignores the case: the text has no upper case letter.
pub(crate) fn ignores_case(text: &str) -> bool {
    !text.chars().any(char::is_uppercase)
}

impl ViewerState {
    /// Make the layout of the timeline current and read it.
    fn layout<R>(
        &self,
        session: &Session,
        scene: &Scene<'_>,
        read: impl FnOnce(&mut LayoutCache, &Pass<'_>) -> R,
    ) -> R {
        // The rows have the gutter and the text column of the transcript. The
        // bar of the cursor is in column 0.
        let pass = Pass::new(session, scene, scene.options(session), true);
        let mut cache = self.cache.lock().unwrap();
        cache.refresh(&pass);
        read(&mut cache, &pass)
    }

    /// The matches of the search text in the timeline.
    pub(crate) fn matches(&self, session: &Session, text: &str) -> Arc<Vec<Match>> {
        let thoughts = session.transcript.thoughts;
        let detail = session.transcript.detail;
        let key: FoundKey = (
            session.id.0.clone(),
            session.timeline.items().len(),
            session.timeline.version(),
            thoughts,
            detail,
            text.to_owned(),
        );
        let mut found = self.found.lock().unwrap();
        if let Some((cached, matches)) = found.as_ref()
            && *cached == key
        {
            return Arc::clone(matches);
        }
        let ignore = ignores_case(text);
        let mut matches = Vec::new();
        for (item, content) in session.timeline.items().iter().enumerate() {
            for (line, text_line) in search_lines(content, session, thoughts, detail)
                .iter()
                .enumerate()
            {
                for (col, _) in find_all(text_line, text, ignore) {
                    matches.push(Match { item, line, col });
                }
            }
        }
        let matches = Arc::new(matches);
        *found = Some((key, Arc::clone(&matches)));
        matches
    }
}

/// The first row of the view, kept in range.
fn top_row(top: Option<RowAnchor>, cache: &LayoutCache, rows: usize) -> usize {
    let max_top = cache.total_rows().saturating_sub(rows);
    top.map_or(max_top, |anchor| cache.row_for_anchor(anchor).min(max_top))
}

fn anchor_for(cache: &LayoutCache, row: usize, rows: usize) -> RowAnchor {
    cache.anchor_at(row.min(cache.total_rows().saturating_sub(rows)))
}

impl ViewerState {
    /// Put the view at the end of the timeline.
    pub(crate) fn go_to_end(&mut self, session: &Session, scene: &Scene<'_>, rows: usize) {
        let anchor = self.layout(session, scene, |cache, _| {
            anchor_for(cache, cache.total_rows(), rows)
        });
        self.top = Some(anchor);
    }

    /// Scroll so that `row` is in view.
    pub(crate) fn reveal_row(
        &mut self,
        session: &Session,
        scene: &Scene<'_>,
        rows: usize,
        row: usize,
    ) {
        let top = self.top;
        let next = self.layout(session, scene, |cache, _| {
            let current = top_row(top, cache, rows);
            if row < current {
                Some(anchor_for(cache, row, rows))
            } else if row >= current + rows {
                Some(anchor_for(cache, row + 1 - rows, rows))
            } else {
                None
            }
        });
        if next.is_some() {
            self.top = next;
        }
    }

    /// Scroll so that the first row of `item` is in view, and its last row too when it fits.
    pub(crate) fn reveal_item(
        &mut self,
        session: &Session,
        scene: &Scene<'_>,
        rows: usize,
        item: usize,
    ) {
        let top = self.top;
        let next = self.layout(session, scene, |cache, _| {
            let (start, count) = cache.span(item)?;
            let current = top_row(top, cache, rows);
            if start < current {
                Some(anchor_for(cache, start, rows))
            } else if start + count > current + rows {
                let row = if count >= rows {
                    start
                } else {
                    start + count - rows
                };
                Some(anchor_for(cache, row, rows))
            } else {
                None
            }
        });
        if next.is_some() {
            self.top = next;
        }
    }

    /// Scroll by `rows_down` rows (negative: up). The place of the cursor when
    /// it must move to an item that has a row in view.
    pub(crate) fn scroll(
        &mut self,
        session: &Session,
        scene: &Scene<'_>,
        rows: usize,
        by: isize,
    ) -> Option<Stop> {
        let top = self.top;
        let (anchor, in_view) = self.layout(session, scene, |cache, _| {
            let current = top_row(top, cache, rows);
            let max_top = cache.total_rows().saturating_sub(rows);
            let next = if by >= 0 {
                current.saturating_add(by.unsigned_abs()).min(max_top)
            } else {
                current.saturating_sub(by.unsigned_abs())
            };
            let in_view: Vec<usize> = (cache.first_item_at(next)..cache.len())
                .map_while(|idx| cache.span(idx).map(|span| (idx, span)))
                .take_while(|&(_, (start, _))| start < next + rows)
                .filter(|&(_, (_, count))| count > 0)
                .map(|(idx, _)| idx)
                .collect();
            (anchor_for(cache, next, rows), in_view)
        });
        self.top = Some(anchor);
        let visible: Vec<Stop> = viewer_stops(session)
            .into_iter()
            .filter(|stop| in_view.binary_search(&stop.item).is_ok())
            .collect();
        let cursor = viewer_stop(session)?;
        if visible.contains(&cursor) {
            return None;
        }
        if by >= 0 {
            visible.first().copied()
        } else {
            visible.last().copied()
        }
    }
}

/// A highlighted run of a row, as character offsets of the text of the row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Highlight {
    pub start: usize,
    pub end: usize,
    /// The run is the current match.
    pub current: bool,
}

/// One row of the viewer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ViewerRow {
    pub row: TranscriptRow,
    /// The row belongs to the item of the cursor: it has the mark.
    pub marked: bool,
    pub highlights: Vec<Highlight>,
}

/// The list of code blocks that the viewer shows over its rows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ViewerList {
    pub rows: Vec<String>,
    /// The icon of each row, for column 1. Empty: the rows have no icon.
    pub icons: Vec<String>,
    pub selected: usize,
    /// The list is a sheet with a title rule: its title and its fact.
    pub sheet: Option<(String, String)>,
}

/// The frame of the viewer: its rows, its status row and its list.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ViewerFrame {
    pub rows: Vec<ViewerRow>,
    /// The width that an item may use, with one column kept for the mark.
    pub text_width: usize,
    /// The fact of the title rule: `item <n> of <total>`.
    pub fact: String,
    /// The text of the status row: the search and its count, or nothing.
    pub status: String,
    /// The timeline has no item to show.
    pub empty: bool,
    /// The search input is open: the status row shows it.
    pub input: Option<String>,
    pub list: Option<ViewerList>,
    /// The verb of the hint of `view.toggle_item` for the item of the cursor:
    /// `open` or `fold`. An item with no detail has none.
    pub toggle: Option<&'static str>,
}

/// The fact of the title rule of the viewer: `item <n> of <total>`.
pub(crate) fn fact_line(session: &Session) -> String {
    let stops = viewer_stops(session);
    let place = viewer_stop(session)
        .and_then(|cursor| stops.iter().position(|&stop| stop == cursor))
        .map_or(0, |at| at + 1);
    format!("item {place} of {}", stops.len())
}

/// The text of the status row of the viewer, without the search input: the
/// search and its count. It is empty while no search shows.
pub(crate) fn status_line(search: Option<&Search>, matches: &[Match]) -> String {
    let Some(search) = search else {
        return String::new();
    };
    let mut text = format!("/{}", search.text);
    match (&search.current, matches.is_empty()) {
        (_, true) => text.push_str(" No match"),
        (Some(current), false) => {
            let at = matches
                .iter()
                .position(|found| found >= current)
                .unwrap_or(matches.len() - 1)
                + 1;
            text.push_str(&format!(" {at}/{}", matches.len()));
        }
        (None, false) => text.push_str(&format!(" {}", matches.len())),
    }
    text
}

/// Render the frame of the viewer.
pub(crate) fn frame(
    viewer: &ViewerState,
    session: &Session,
    scene: &Scene<'_>,
    height: u16,
) -> ViewerFrame {
    let settings = scene.settings;
    let face = scene.face;
    let rows_room = usize::from(height).saturating_sub(2);
    let options = scene.options(session);
    let search = viewer.search.as_ref();
    let matches = search
        .filter(|s| !s.text.is_empty())
        .map(|s| viewer.matches(session, &s.text))
        .unwrap_or_default();
    let mut out = ViewerFrame {
        text_width: options.width,
        fact: fact_line(session),
        status: crate::safety::ascii_form(&status_line(search, &matches), settings.ui.ascii),
        input: viewer.input.clone(),
        list: viewer
            .list
            .as_ref()
            .map(|list| ViewerList {
                rows: list
                    .blocks
                    .iter()
                    .map(|block| {
                        format!(
                            "{}  {}",
                            block.label,
                            block.code.lines().next().unwrap_or_default()
                        )
                    })
                    .collect(),
                icons: Vec::new(),
                selected: list.selected,
                sheet: Some(("Code blocks".to_owned(), list.blocks.len().to_string())),
            })
            .or_else(|| {
                viewer.media.as_ref().map(|media| ViewerList {
                    rows: media.choices.iter().map(media_label).collect(),
                    icons: media
                        .choices
                        .iter()
                        .map(|choice| media_icon(choice).glyph(face.icons).to_owned())
                        .collect(),
                    selected: media.selected,
                    sheet: Some(("Media".to_owned(), media.choices.len().to_string())),
                })
            }),
        ..ViewerFrame::default()
    };
    let view = &session.transcript;
    let items = session.timeline.items();
    let stops = viewer_stops(session);
    if stops.is_empty() || options.width == 0 {
        out.empty = true;
        return out;
    }
    let cursor = viewer_stop(session);
    let needle = search
        .filter(|s| !s.text.is_empty())
        .map(|s| s.text.as_str());
    let current = search.and_then(|s| s.current);

    let pass = Pass::new(session, scene, options, true);
    let mut cache = viewer.cache.lock().unwrap();
    cache.refresh(&pass);
    let top = top_row(viewer.top, &cache, rows_room);
    let bottom = top + rows_room;
    out.toggle = cursor.and_then(|stop| {
        let role = cache.role(stop.item);
        let has_detail = item_has_detail(session, stop.item, role);
        let open = match role {
            ExploreRole::Lead { open, .. } if stop.explored => open,
            _ if has_detail => {
                view.item_detail
                    .get(&stop.item)
                    .copied()
                    .unwrap_or(view.detail)
                    == Detail::Full
            }
            _ => return None,
        };
        Some(if open { "fold" } else { "open" })
    });
    let marked_group =
        cursor
            .filter(|stop| stop.explored)
            .and_then(|stop| match cache.role(stop.item) {
                ExploreRole::Lead { first, last, .. } => Some((first, last)),
                _ => None,
            });
    let first_item = cache.first_item_at(top);
    let mut shown = first_item..first_item;
    for (idx, item) in items.iter().enumerate().skip(first_item) {
        let Some((start, count)) = cache.span(idx) else {
            break;
        };
        if count == 0 {
            continue;
        }
        let sep = cache.has_separator(idx);
        let block_start = if sep { start - 1 } else { start };
        if block_start >= bottom {
            break;
        }
        if sep && start > top && out.rows.len() < rows_room {
            out.rows.push(ViewerRow {
                row: TranscriptRow::empty(),
                // An empty row inside the selected Explored row keeps the bar.
                marked: marked_group.is_some_and(|(first, last)| idx > first && idx <= last),
                highlights: Vec::new(),
            });
        }
        if out.rows.len() >= rows_room {
            break;
        }
        let rendered = cache.rows(&pass, idx);
        let role = cache.role(idx);
        shown.end = idx + 1;
        let lights = match needle {
            Some(needle) => {
                let item_matches: Vec<Match> =
                    matches.iter().filter(|m| m.item == idx).copied().collect();
                row_highlights(
                    &search_lines(item, session, view.thoughts, view.detail),
                    &rendered
                        .iter()
                        .map(TranscriptRow::plain_text)
                        .collect::<Vec<_>>(),
                    &item_matches,
                    needle,
                    current,
                )
            }
            None => vec![Vec::new(); rendered.len()],
        };
        for (r, (row, highlights)) in rendered.iter().zip(lights).enumerate() {
            let at = start + r;
            if at < top || at >= bottom {
                continue;
            }
            // A half row has no bar.
            let marked = row.half.is_none() && is_marked(cursor, marked_group, role, idx, r);
            out.rows.push(ViewerRow {
                row: row.clone(),
                marked,
                highlights,
            });
        }
        if out.rows.len() >= rows_room {
            break;
        }
    }
    cache.keep(shown);
    out
}

/// Whether the row `r` of the item `idx` has the mark of the cursor. The cursor
/// on an Explored row marks each of its rows, `group` being its first and its
/// last item. The cursor on a child row marks the rows of that tool call, and
/// not the Explored row above them.
fn is_marked(
    cursor: Option<Stop>,
    group: Option<(usize, usize)>,
    role: ExploreRole,
    idx: usize,
    r: usize,
) -> bool {
    let Some(cursor) = cursor else {
        return false;
    };
    if let Some((first, last)) = group {
        return (first..=last).contains(&idx);
    }
    cursor.item == idx && !(r == 0 && matches!(role, ExploreRole::Lead { open: true, .. }))
}

/// Whether the line of a match shows in the rows of the compact detail of `item`.
pub(crate) fn shows_when_folded(
    item: &Item,
    session: &Session,
    line_text: &str,
    options: RenderOptions,
    ctx_thoughts: Thoughts,
) -> bool {
    let ctx = ItemContext {
        session,
        session_cwd: session.cwd.as_deref(),
        terminals: &session.terminals,
        child_title: &|_| None,
        children: &session.child_summaries,
        message_label: &|_| "Session message".to_owned(),
        thoughts: ctx_thoughts,
        detail: Detail::Compact,
        role: ExploreRole::Outside,
        band_diff: None,
        now: None,
        thought_streams: false,
        dimmed: false,
        spinner_step: None,
        fork: None,
        options: RenderOptions {
            width: 4096,
            ..options
        },
    };
    render_item(item, ctx)
        .iter()
        .any(|row| row.plain_text().contains(line_text))
}

/// Which items a jump looks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Jump {
    Prompt,
    Tool,
}

/// Move the cursor to the nearest place of the kind before or after it. An
/// Explored row and a run row count as one tool call, and a child row of an
/// opened one too.
pub(crate) fn jump(session: &mut Session, kind: Jump, forward: bool) {
    let stops = viewer_stops(session);
    let Some(cursor) = viewer_stop(session) else {
        return;
    };
    let Some(place) = stops.iter().position(|&stop| stop == cursor) else {
        return;
    };
    let items = session.timeline.items();
    let view = &session.transcript;
    let wanted = |stop: Stop| match (&items[stop.item], kind) {
        (Item::Message(message), Jump::Prompt) => message.kind == MessageKind::User,
        // A `think` tool call shows as a thought, except in a run row.
        (Item::ToolCall(call), Jump::Tool) => {
            stop.explored
                || call.kind != crate::model::ToolKind::Think
                || role_at(items, stop.item, view).in_run()
        }
        _ => false,
    };
    let found = if forward {
        stops[place + 1..]
            .iter()
            .copied()
            .find(|&stop| wanted(stop))
    } else {
        stops[..place]
            .iter()
            .rev()
            .copied()
            .find(|&stop| wanted(stop))
    };
    if let Some(stop) = found {
        set_stop(session, stop);
    }
}

/// Make the item of a match show the match: in its own row, and open when the match is in folded detail.
pub(crate) fn open_for_match(session: &mut Session, found: Match) {
    let thoughts = session.transcript.thoughts;
    let items = session.timeline.items();
    let Some(item) = items.get(found.item) else {
        return;
    };
    let line = search_lines(item, session, thoughts, session.transcript.detail)
        .get(found.line)
        .cloned()
        .unwrap_or_default();
    let options = RenderOptions {
        width: 4096,
        ascii: false,
        icons: crate::icons::IconForm::Unicode,
        show_time: false,
        utc_offset: 0,
        syntax_highlight: false,
        diff_lines: 40,
        tool_output_lines: 5,
        failed_output_lines: 20,
        shell_output_lines: 5,
        review_key: None,
        spinner: None,
    };
    // A child row of a run row shows its detail for each match.
    let in_run = role_at(items, found.item, &session.transcript).in_run();
    let folded = in_run || !shows_when_folded(item, session, &line, options, thoughts);
    open_group_of(session, found.item);
    let view = &mut session.transcript;
    let current = view
        .item_detail
        .get(&found.item)
        .copied()
        .unwrap_or(view.detail);
    if folded && current != Detail::Full {
        view.item_detail.insert(found.item, Detail::Full);
    }
}

/// The row of the layout where the match shows, when the item shows it.
pub(crate) fn match_row(
    viewer: &ViewerState,
    session: &Session,
    scene: &Scene<'_>,
    found: Match,
    matches: &[Match],
    text: &str,
) -> Option<usize> {
    let view = &session.transcript;
    let item = session.timeline.items().get(found.item)?;
    let (start, rows) = viewer.layout(session, scene, |cache, pass| {
        let (start, _) = cache.span(found.item)?;
        Some((start, cache.rows(pass, found.item)))
    })?;
    let item_matches: Vec<Match> = matches
        .iter()
        .filter(|m| m.item == found.item)
        .copied()
        .collect();
    let lights = row_highlights(
        &search_lines(item, session, view.thoughts, view.detail),
        &rows
            .iter()
            .map(TranscriptRow::plain_text)
            .collect::<Vec<_>>(),
        &item_matches,
        text,
        Some(found),
    );
    if let Some(r) = lights
        .iter()
        .position(|row| row.iter().any(|light| light.current))
    {
        return Some(start + r);
    }
    Some(start)
}

/// Where a displayed row is in the unwrapped lines: the line, the offset of the
/// text of the row in the line and its length, and the offset of the text in the row.
#[derive(Clone, Copy)]
struct Placed {
    line: usize,
    start: usize,
    len: usize,
    lead: usize,
}

fn find_sub(hay: &[char], needle: &[char], from: usize) -> Option<usize> {
    if needle.is_empty() || needle.len() > hay.len() {
        return None;
    }
    (from..=hay.len() - needle.len()).find(|&at| hay[at..at + needle.len()] == *needle)
}

/// Put each displayed row in the unwrapped `lines` of its item. A wrapped line
/// shows as several rows, and the rows follow the line in order.
fn place_rows(lines: &[Vec<char>], rows: &[Vec<char>]) -> Vec<Option<Placed>> {
    let (mut line, mut pos) = (0usize, 0usize);
    let mut placed = Vec::with_capacity(rows.len());
    for row in rows {
        let lead = row.iter().take_while(|c| c.is_whitespace()).count();
        let end = row
            .iter()
            .rposition(|c| !c.is_whitespace())
            .map_or(0, |at| at + 1);
        if end <= lead {
            placed.push(None);
            continue;
        }
        let body = &row[lead..end];
        let (mut at_line, mut from) = (line, pos);
        let mut found = None;
        while at_line < lines.len() {
            if let Some(at) = find_sub(&lines[at_line], body, from) {
                found = Some((at_line, at));
                break;
            }
            at_line += 1;
            from = 0;
        }
        match found {
            Some((at_line, at)) => {
                line = at_line;
                pos = at + body.len();
                placed.push(Some(Placed {
                    line: at_line,
                    start: at,
                    len: body.len(),
                    lead,
                }));
            }
            None => placed.push(None),
        }
    }
    placed
}

/// The highlights of each displayed row of an item. A match is in the unwrapped
/// lines of the item, so a match that crosses a wrapped row has a part in each row.
fn row_highlights(
    lines: &[String],
    rows: &[String],
    matches: &[Match],
    needle: &str,
    current: Option<Match>,
) -> Vec<Vec<Highlight>> {
    let length = needle.chars().count();
    let ignore = ignores_case(needle);
    let line_chars: Vec<Vec<char>> = lines.iter().map(|l| l.chars().collect()).collect();
    let row_chars: Vec<Vec<char>> = rows.iter().map(|row| row.chars().collect()).collect();
    place_rows(&line_chars, &row_chars)
        .into_iter()
        .zip(rows)
        .map(|(placed, row)| match placed {
            Some(place) => matches
                .iter()
                .filter(|m| m.line == place.line)
                .filter_map(|m| {
                    let from = m.col.max(place.start);
                    let to = (m.col + length).min(place.start + place.len);
                    (from < to).then(|| Highlight {
                        start: place.lead + from - place.start,
                        end: place.lead + to - place.start,
                        current: Some(*m) == current,
                    })
                })
                .collect(),
            // A row that is not in the lines, such as a cut row: search the row itself.
            None => find_all(row, needle, ignore)
                .into_iter()
                .map(|(start, end)| Highlight {
                    start,
                    end,
                    current: false,
                })
                .collect(),
        })
        .collect()
}

/// The icon of a media block.
fn media_icon(choice: &MediaChoice) -> crate::icons::Icon {
    if choice.audio {
        crate::icons::Icon::Audio
    } else {
        crate::icons::Icon::Image
    }
}

/// The text of a media block in the sheet: the word, the type and the size.
fn media_label(choice: &MediaChoice) -> String {
    let word = if choice.audio { "Audio" } else { "Image" };
    format!(
        "{word} · {} · {}",
        crate::safety::clean_single_line(&choice.mime_type, crate::safety::TextPlace::Plain),
        super::blocks::format_binary_size(choice.size)
    )
}
