//! The rows of a question dialog.

use super::checks::{self, FieldState};
use super::{FormState, OPEN_BY_HAND, QuestionState, host, url_buttons};
use crate::PermissionLayout;
use crate::action::Context;
use crate::icons::Icon;
use crate::model::{FormSchema, Item, ItemKey, Question, QuestionMode, SessionId};
use crate::safety::{
    TextPlace, clean_multiline_with, clean_single_line_with, display_width,
    truncate_to_width_ellipsis,
};
use crate::transcript::style::{RowBg, SpanRole, SpanStyle, TranscriptRow, TranscriptSpan};
use crate::transcript::wrap::{wrap_code_line, wrap_words_prefixed};
use crate::{Key, KeyCode};
use crate::{PendingRequest, State};

fn span(text: &str, style: SpanStyle) -> TranscriptSpan {
    TranscriptSpan::new(text, style)
}

/// The rows of `text`, wrapped at words, with a line break as a break of a row.
fn wrap_text(text: &str, style: SpanStyle, width: usize) -> Vec<TranscriptRow> {
    let mut rows = Vec::new();
    for line in text.split('\n') {
        let wrapped =
            wrap_words_prefixed(&[span(line, style)], width, &[], &[], RowBg::None, 0, false).0;
        if wrapped.is_empty() {
            rows.push(TranscriptRow::empty());
        } else {
            rows.extend(wrapped);
        }
    }
    rows
}

fn plain_style() -> SpanStyle {
    SpanStyle::default()
}

fn row(spans: Vec<TranscriptSpan>) -> TranscriptRow {
    TranscriptRow::from_spans(spans, RowBg::None, 0)
}

impl State {
    /// The layout of the question dialog.
    pub(crate) fn question_layout(
        &self,
        session: Option<&SessionId>,
        request: &PendingRequest,
        question: &Question,
    ) -> Option<PermissionLayout> {
        let state = self.questions.get(&request.id)?;
        let width = self.band_width();
        let render = crate::transcript::style::RenderOptions {
            width,
            ..self.transcript_render_options(self.screen.columns)
        };
        let display = render.display();

        let mut header: Vec<TranscriptRow> = Vec::new();
        // The full text of a name that the heading cuts, for the scrolling part.
        let mut full_names: Vec<TranscriptRow> = Vec::new();
        let live = session.and_then(|id| self.sessions.get(id));
        if let Some(live) = live.filter(|s| s.parent.is_some()) {
            let title = live
                .title
                .as_deref()
                .map(|t| clean_single_line_with(t, TextPlace::Plain, display))
                .filter(|t| !t.is_empty());
            let text = title.map_or_else(|| "Subagent".to_owned(), |t| format!("Subagent {t}"));
            // Each line of the heading is one row: a long name ends in `…`.
            let cut = truncate_to_width_ellipsis(&text, width, display);
            if cut != text {
                full_names.push(row(vec![span("Subagent title:", SpanStyle::dim())]));
                full_names.extend(wrap_code_line(&[span(&text, plain_style())], width, 0).0);
            }
            let text = cut;
            header.push(row(vec![span(&text, SpanStyle::role(SpanRole::Accent))]));
        }
        let from = format!("Question from {}", self.agent_name());
        let from = clean_single_line_with(&from, TextPlace::Plain, display);
        let cut = truncate_to_width_ellipsis(&from, width, display);
        if cut != from {
            full_names.push(row(vec![span("Agent:", SpanStyle::dim())]));
            full_names.extend(wrap_code_line(&[span(&from, plain_style())], width, 0).0);
        }
        let title = cut;
        let head_len = header.len();

        let message = clean_multiline_with(&question.message, TextPlace::Plain, display);
        let plain = SpanStyle::default();
        let mut body: Vec<TranscriptRow> = Vec::new();
        let mut buttons: Vec<(String, bool)> = Vec::new();
        let mut focus_range = None;
        let mut caret_cell = None;
        let mut body_marks: Vec<usize> = Vec::new();
        let mut body_planes: Vec<usize> = Vec::new();
        let mut on_choice = false;
        let scroll = match state {
            QuestionState::Form(form) => form.scroll,
            QuestionState::Url(url) => url.scroll,
        };
        match (&question.mode, state) {
            (QuestionMode::Form(schema), QuestionState::Form(form)) => {
                if let Some(title) = schema.title.as_deref() {
                    let title = clean_single_line_with(title, TextPlace::Plain, display);
                    header.extend(wrap_text(&title, plain.with_bold(), width));
                }
                header.extend(wrap_text(&message, plain, width));
                let call = question.tool_call.as_ref().and_then(|id| {
                    let place = live?.timeline.place_of(&ItemKey::ToolCall(id.clone()))?;
                    match &live?.timeline.items()[place] {
                        Item::ToolCall(call) => Some(call),
                        _ => None,
                    }
                });
                if let Some(call) = call {
                    let title = clean_single_line_with(call.label(), TextPlace::Plain, display);
                    header.extend(wrap_text(&format!("For: {title}"), plain, width));
                }
                if let Some(description) = schema.description.as_deref() {
                    let text = clean_multiline_with(description, TextPlace::Plain, display);
                    header.extend(wrap_text(&text, SpanStyle::dim(), width));
                }
                let form_rows = self.form_rows(schema, form, width, display);
                body = form_rows.rows;
                focus_range = Some(form_rows.range);
                caret_cell = form_rows.caret;
                body_marks = form_rows.marks;
                body_planes = form_rows.planes;
                on_choice = form_rows.on_choice;
                for (name, at) in [
                    ("Submit", schema.fields.len()),
                    ("Decline", schema.fields.len() + 1),
                ] {
                    buttons.push((name.to_owned(), form.focus == at));
                }
            }
            (QuestionMode::Url { url, .. }, QuestionState::Url(url_state)) => {
                header.extend(wrap_text(&message, plain, width));
                let clean = clean_single_line_with(url, TextPlace::Url, display);
                header.extend(wrap_code_line(&[span(&clean, plain)], width, 0).0);
                let lines = host::host_lines(url);
                for (index, line) in lines.iter().enumerate() {
                    let style = if index == 0 {
                        plain
                    } else {
                        SpanStyle::role(SpanRole::Warning)
                    };
                    header.extend(wrap_text(
                        &clean_single_line_with(line, TextPlace::Plain, display),
                        style,
                        width,
                    ));
                }
                if url_state.by_hand {
                    header.push(row(vec![span(
                        OPEN_BY_HAND,
                        SpanStyle::default().with_bold(),
                    )]));
                }
                for (index, name) in url_buttons(url, url_state.by_hand).into_iter().enumerate() {
                    buttons.push((name.to_owned(), url_state.focus == index));
                }
            }
            _ => return None,
        }

        let mut button_spans = Vec::new();
        let mut focused_button = None;
        for (index, (name, focused)) in buttons.iter().enumerate() {
            if index > 0 {
                button_spans.push(span("  ", plain));
            }
            if *focused {
                focused_button = Some(button_spans.len());
                button_spans.push(span(name, plain.with_bold()));
            } else {
                button_spans.push(span(name, SpanStyle::role(SpanRole::TextDim)));
            }
        }
        let button_row = row(button_spans);
        let focused_name = buttons
            .iter()
            .find(|(_, focused)| *focused)
            .map(|(name, _)| name.to_lowercase());

        // The dialog has no more rows than the screen without the footer.
        // The buttons and the focused field always show. The rest of the
        // heading (the title, the message, the description, the URL and the
        // host) scrolls with the keys of the scroll, so that the user can
        // read all of it.
        let inside = self.band_room(false).saturating_sub(2);
        let mut head = header;
        let mut tail = full_names;
        tail.extend(head.split_off(head_len));
        let range_height = focus_range.map_or(1, |(from, to)| to.saturating_sub(from).max(1));
        let min_body = body.len().min(range_height.min(2));
        let controls = head.len() + 1;
        let (mut max_scroll, mut viewport) = (0, 0);
        let mut scrolls = false;
        if controls + min_body + tail.len() > inside {
            scrolls = true;
            let budget = inside.saturating_sub(controls + min_body).max(1);
            viewport = budget;
            max_scroll = tail.len().saturating_sub(budget);
            tail = tail
                .into_iter()
                .skip(scroll.min(max_scroll))
                .take(budget)
                .collect();
        }
        let room = inside.saturating_sub(controls + tail.len()).max(1);
        let mut first_body = 0;
        if body.len() > room {
            // The last row of the focus always shows.
            let end = focus_range.map_or(0, |(_, to)| to).min(body.len());
            let start = end.saturating_sub(room);
            first_body = start;
            body = body.into_iter().skip(start).take(room).collect();
        }
        let body_top = head.len() + tail.len();
        let in_body = |at: usize| {
            (at >= first_body && at - first_body < body.len()).then(|| body_top + at - first_body)
        };
        let caret = caret_cell.and_then(|(at, column)| in_body(at).map(|row| (row, column)));
        let marks = body_marks.iter().filter_map(|&at| in_body(at)).collect();
        let planes = body_planes.iter().filter_map(|&at| in_body(at)).collect();
        let button_at = body_top + body.len();
        let mut out = head;
        out.extend(tail);
        out.extend(body);
        out.push(button_row);

        // The hints of the footer.
        let taken = |key: Key| key == Key::plain(KeyCode::Down) || key == Key::plain(KeyCode::Up);
        let mut hints = Vec::new();
        let mut add = |id: &str, verb: &str| {
            if let Some(hint) = self.keymap.hint(Context::Form, id, verb, taken) {
                hints.push(hint);
            }
        };
        if on_choice {
            add("form.toggle", "choose");
        }
        add("form.next", "next");
        add("form.accept", focused_name.as_deref().unwrap_or("next"));
        add("form.cancel", "cancel");
        if scrolls
            && let Some(hint) = self.keymap.pair_hint(
                Context::Form,
                ("form.scroll_up", "form.scroll_down"),
                "scroll",
                taken,
            )
        {
            hints.push(hint);
        }
        let queued = self.permission_queue().len();
        let mut layout = PermissionLayout::of_rows(out);
        layout.set_scroll(max_scroll, viewport);
        layout.caret = caret;
        layout.title = title;
        layout.fact = Some(format!("1 of {}", queued.max(1)));
        layout.icon = Icon::Question;
        layout.hints = hints;
        layout.marks = marks;
        layout.planes = planes;
        if let Some(span) = focused_button {
            layout.attention = vec![(button_at, span, true)];
        }
        Some(layout)
    }

    /// The rows of the fields, the rows that hold the focus, and the row and
    /// the cell of the caret of a focused text field.
    fn form_rows(
        &self,
        schema: &FormSchema,
        form: &FormState,
        width: usize,
        display: crate::safety::DisplayOptions,
    ) -> FormRows {
        let mut marks = Vec::new();
        let mut planes = Vec::new();
        let mut on_choice = false;
        let mut rows = Vec::new();
        let mut range = (0, 0);
        let mut caret_cell = None;
        for (index, (field, state)) in schema.fields.iter().zip(&form.fields).enumerate() {
            let focused = form.focus == index;
            let label = field.title.as_deref().unwrap_or(&field.name);
            let mut label = clean_single_line_with(label, TextPlace::Plain, display);
            if field.required {
                label.push_str(" *");
            }
            let style = SpanStyle::default().with_bold();
            let start = rows.len();
            if focused {
                marks.push(start);
            }
            rows.extend(
                wrap_words_prefixed(
                    &[span(&label, style)],
                    width,
                    &[],
                    &[],
                    RowBg::None,
                    0,
                    true,
                )
                .0,
            );
            if let Some(description) = field.description.as_deref() {
                let text = clean_single_line_with(description, TextPlace::Plain, display);
                rows.extend(
                    wrap_words_prefixed(
                        &[span(&text, SpanStyle::dim())],
                        width,
                        &[span("  ", SpanStyle::dim())],
                        &[span("  ", SpanStyle::dim())],
                        RowBg::None,
                        0,
                        true,
                    )
                    .0,
                );
            }
            let mut cursor_row = None;
            match state {
                FieldState::Text { text, caret } => {
                    let text = clean_single_line_with(text, TextPlace::Plain, display);
                    let input = text_row(&text, *caret, focused, width);
                    if focused {
                        // The caret is the cell after the lead and the text before it.
                        let column = input.spans[..2]
                            .iter()
                            .map(|span| display_width(&span.text))
                            .sum();
                        caret_cell = Some((rows.len(), column));
                    }
                    rows.push(input);
                }
                FieldState::Choice {
                    cursor,
                    selected,
                    multi,
                } => {
                    let entries = checks::entries(field).unwrap_or_default();
                    on_choice |= focused;
                    for (at, entry) in entries.iter().enumerate() {
                        let mark = match (multi, selected[at]) {
                            (false, false) => "( )",
                            (false, true) => "(x)",
                            (true, false) => "[ ]",
                            (true, true) => "[x]",
                        };
                        let title = entry.title.as_deref().unwrap_or(&entry.value);
                        let title = clean_single_line_with(title, TextPlace::Plain, display);
                        if focused && *cursor == at {
                            cursor_row = Some(rows.len());
                            planes.push(rows.len());
                        }
                        rows.push(row(vec![span(
                            &format!("  {mark} {title}"),
                            SpanStyle::default(),
                        )]));
                    }
                }
            }
            if let Some(fault) = form.faults.get(index).and_then(Option::as_ref) {
                rows.push(row(vec![span(
                    &format!("  {fault}"),
                    SpanStyle::role(SpanRole::Error),
                )]));
            }
            if focused {
                range = match cursor_row {
                    Some(at) => (at, at + 1),
                    None => (start, rows.len()),
                };
            }
        }
        // Buttons are outside the region, so a focus on one has no range.
        if form.focus >= schema.fields.len() {
            range = (rows.len(), rows.len());
        }
        FormRows {
            rows,
            range,
            caret: caret_cell,
            marks,
            planes,
            on_choice,
        }
    }
}

/// The rows of the fields of a form, with their marks.
struct FormRows {
    rows: Vec<TranscriptRow>,
    /// The rows that hold the focus.
    range: RowRange,
    /// The row and the cell of the caret of a focused text field.
    caret: Option<Cell>,
    /// The first rows of the label that has the focus.
    marks: Vec<usize>,
    /// The cursor row of a choice list that has the focus.
    planes: Vec<usize>,
    /// The focus is on a choice list.
    on_choice: bool,
}

/// The first row and the row after the last row of a part of the dialog.
type RowRange = (usize, usize);

/// A row of the dialog and a cell of that row.
type Cell = (usize, usize);

/// The width of a character in terminal cells.
fn cells(c: char) -> usize {
    display_width(&c.to_string())
}

/// The input row of a text field. The focused field shows its caret as a
/// reversed cell, and scrolls with the caret. All widths are in terminal
/// cells, so a wide character takes two.
fn text_row(text: &str, caret: usize, focused: bool, width: usize) -> TranscriptRow {
    let chars: Vec<char> = text.chars().collect();
    let room = width.saturating_sub(2).max(2);
    let plain = SpanStyle::default();
    let join = |part: &[char]| part.iter().collect::<String>();
    if !focused {
        let mut used = 0;
        let end = chars
            .iter()
            .take_while(|c| {
                used += cells(**c);
                used <= room
            })
            .count();
        return row(vec![span(&format!("  {}", join(&chars[..end])), plain)]);
    }
    let at = caret.min(chars.len());
    let under = chars.get(at).copied();
    let caret_cells = under.map_or(1, cells).max(1);
    // The first character that shows: the caret cell fits at the end of the
    // text before it.
    let mut start = at;
    let mut used = caret_cells;
    while start > 0 && used + cells(chars[start - 1]) <= room {
        start -= 1;
        used += cells(chars[start]);
    }
    // The characters after the caret fill the cells that are left.
    let mut end = (at + 1).min(chars.len());
    let mut after = used;
    while end < chars.len() && after + cells(chars[end]) <= room {
        after += cells(chars[end]);
        end += 1;
    }
    let caret_style = SpanStyle {
        reverse: true,
        ..plain
    };
    row(vec![
        span("  ", plain),
        span(&join(&chars[start..at]), plain),
        span(
            &under.map_or_else(|| " ".to_owned(), String::from),
            caret_style,
        ),
        span(&join(&chars[(at + 1).min(chars.len())..end]), plain),
    ])
}
