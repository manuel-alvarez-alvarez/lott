//! The rows of a question dialog.

use super::checks::{self, FieldState};
use super::{FormState, OPEN_BY_HAND, QuestionState, host, url_buttons};
use crate::PermissionLayout;
use crate::action::Context;
use crate::model::{FormSchema, Item, ItemKey, Question, QuestionMode, SessionId};
use crate::safety::{
    TextPlace, clean_multiline_with, clean_single_line_with, display_width,
    truncate_to_width_ellipsis,
};
use crate::transcript::style::{RowBg, SpanRole, SpanStyle, TranscriptRow, TranscriptSpan};
use crate::transcript::wrap::{wrap_code_line, wrap_words_prefixed};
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
        let ascii = self.settings.ui.ascii;
        let screen_rows = usize::from(self.screen.rows);
        let width = usize::from(self.screen.columns.saturating_sub(2)).max(1);
        let render = crate::transcript::style::RenderOptions {
            width,
            ..self.transcript_render_options(self.screen.columns)
        };
        let display = render.display();
        let sep = if ascii { " - " } else { " · " };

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
        let from = cut;
        header.push(row(vec![span(&from, SpanStyle::role(SpanRole::Accent))]));
        let head_len = header.len();

        let message = clean_multiline_with(&question.message, TextPlace::Plain, display);
        let plain = SpanStyle::default();
        let mut body: Vec<TranscriptRow> = Vec::new();
        let mut buttons: Vec<(String, bool)> = Vec::new();
        let mut focus_range = None;
        let mut caret_cell = None;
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
                let (rows, range, caret) = self.form_rows(schema, form, width, display);
                body = rows;
                focus_range = Some(range);
                caret_cell = caret;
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
        for (index, (name, focused)) in buttons.iter().enumerate() {
            if index > 0 {
                button_spans.push(span("  ", plain));
            }
            let style = if *focused {
                SpanStyle {
                    reverse: true,
                    ..SpanStyle::role(SpanRole::Accent).with_bold()
                }
            } else {
                plain
            };
            button_spans.push(span(&format!("[ {name} ]"), style));
        }
        let button_row = row(button_spans);

        let make_hint = |scroll: bool| {
            let key = |id: &str| {
                self.keymap
                    .keys(Context::Form, id)
                    .first()
                    .map_or_else(String::new, |k| k.hint_label())
            };
            let mut hint = format!(
                "{}: next{sep}{}: cancel",
                key("form.next"),
                key("form.cancel")
            );
            if scroll
                && let (Some(up), Some(down)) = (self.scroll_key(false), self.scroll_key(true))
            {
                hint = format!(
                    "{hint}{sep}{}/{}: scroll",
                    up.hint_label(),
                    down.hint_label()
                );
            }
            let queued = self.permission_queue().len();
            if queued >= 2 {
                hint = format!("{hint}{sep}1 of {queued}");
            }
            wrap_words_prefixed(
                &[span(&hint, SpanStyle::dim())],
                width,
                &[],
                &[],
                RowBg::None,
                0,
                false,
            )
            .0
        };

        // The dialog has no more rows than the screen without the footer.
        // The line `Question from`, the buttons and the focused field always
        // show. The rest of the heading (the title, the message, the
        // description, the URL and the host) scrolls with PageUp and PageDown,
        // so that the user can read all of it.
        let inside = screen_rows.saturating_sub(4);
        let mut head = header;
        let mut tail = full_names;
        tail.extend(head.split_off(head_len));
        let range_height = focus_range.map_or(1, |(from, to)| to.saturating_sub(from).max(1));
        let min_body = body.len().min(range_height.min(2));
        let controls = head.len() + 1;
        let mut hint = make_hint(false);
        let (mut max_scroll, mut viewport) = (0, 0);
        if controls + min_body + tail.len() + hint.len() > inside {
            hint = make_hint(true);
            if controls + min_body + 1 + hint.len() > inside {
                hint.clear();
            }
            let budget = inside
                .saturating_sub(controls + min_body + hint.len())
                .max(1);
            viewport = budget;
            max_scroll = tail.len().saturating_sub(budget);
            tail = tail
                .into_iter()
                .skip(scroll.min(max_scroll))
                .take(budget)
                .collect();
        }
        let room = inside
            .saturating_sub(controls + tail.len() + hint.len())
            .max(1);
        let mut first_body = 0;
        if body.len() > room {
            // The last row of the focus always shows.
            let end = focus_range.map_or(0, |(_, to)| to).min(body.len());
            let start = end.saturating_sub(room);
            first_body = start;
            body = body.into_iter().skip(start).take(room).collect();
        }
        let body_top = head.len() + tail.len();
        let caret = caret_cell
            .filter(|(at, _)| *at >= first_body && at - first_body < body.len())
            .map(|(at, column)| (body_top + at - first_body, column));
        let mut out = head;
        out.extend(tail);
        out.extend(body);
        out.push(button_row);
        out.extend(hint);
        let mut layout = PermissionLayout::of_rows(out);
        layout.set_scroll(max_scroll, viewport);
        layout.caret = caret;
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
    ) -> (Vec<TranscriptRow>, RowRange, Option<Cell>) {
        let marker = if self.settings.ui.ascii { ">" } else { "❯" };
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
            let style = if focused {
                SpanStyle::role(SpanRole::Accent).with_bold()
            } else {
                SpanStyle::default().with_bold()
            };
            let lead = if focused { marker } else { " " };
            let start = rows.len();
            rows.extend(
                wrap_words_prefixed(
                    &[span(&label, style)],
                    width,
                    &[span(&format!("{lead} "), style)],
                    &[span("  ", style)],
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
                    for (at, entry) in entries.iter().enumerate() {
                        let mark = match (multi, selected[at]) {
                            (false, false) => "( )",
                            (false, true) => "(x)",
                            (true, false) => "[ ]",
                            (true, true) => "[x]",
                        };
                        let lead = if focused && *cursor == at {
                            marker
                        } else {
                            " "
                        };
                        let title = entry.title.as_deref().unwrap_or(&entry.value);
                        let title = clean_single_line_with(title, TextPlace::Plain, display);
                        if focused && *cursor == at {
                            cursor_row = Some(rows.len());
                        }
                        rows.push(row(vec![span(
                            &format!("  {lead} {mark} {title}"),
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
        (rows, range, caret_cell)
    }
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
