//! Word wrapping, code line wrapping and width rules for the transcript.

use unicode_segmentation::UnicodeSegmentation;

use crate::safety::{display_width, grapheme_display_width};

use super::style::{RowBg, SpanStyle, TranscriptRow, TranscriptSpan};

/// The columns before the text column: the gutter, and one empty column.
pub const TEXT_COLUMN: u16 = 4;

/// The width of the text column of a screen of `screen_width` columns: from
/// column 4 to the column before the last.
///
/// The text wraps at that width, or at `ui.max_width` when it is not 0 and is
/// smaller. A non-zero `max_width` from 1 to 39 counts as 40.
pub fn effective_text_width(screen_width: u16, max_width: u32) -> usize {
    let column = usize::from(screen_width).saturating_sub(usize::from(TEXT_COLUMN) + 1);
    if max_width == 0 {
        column
    } else {
        let limit = usize::try_from(max_width).unwrap_or(usize::MAX).max(40);
        column.min(limit)
    }
}

#[derive(Clone)]
struct Grapheme<'a> {
    text: &'a str,
    style: SpanStyle,
    width: usize,
    char_offset: usize,
}

enum Token<'a> {
    Spaces(Vec<Grapheme<'a>>, usize),
    Word(Vec<Grapheme<'a>>, usize),
}

fn push_grapheme(spans: &mut Vec<TranscriptSpan>, text: &str, style: SpanStyle) {
    if text.is_empty() {
        return;
    }
    if let Some(last) = spans.last_mut()
        && last.style == style
    {
        last.text.push_str(text);
        return;
    }
    spans.push(TranscriptSpan {
        text: text.to_owned(),
        style,
    });
}

fn spans_width(spans: &[TranscriptSpan]) -> usize {
    spans.iter().map(|s| display_width(&s.text)).sum()
}

/// Word-wrap `spans` into visual rows, prepending `first_prefix` on the first
/// row and `rest_prefix` on each wrapped continuation row.
///
/// Wraps between words, breaking any single word wider than the available width
/// at grapheme boundaries without splitting wide or combining characters.
pub(crate) fn wrap_words_prefixed(
    spans: &[TranscriptSpan],
    max_width: usize,
    first_prefix: &[TranscriptSpan],
    rest_prefix: &[TranscriptSpan],
    bg: RowBg,
    base_offset: usize,
    keep_initial_spaces: bool,
) -> (Vec<TranscriptRow>, usize) {
    if max_width == 0 {
        return (Vec::new(), base_offset);
    }

    let chrome = |prefix: &[TranscriptSpan]| -> Vec<TranscriptSpan> {
        prefix
            .iter()
            .map(|span| TranscriptSpan::new(span.text.clone(), span.style.as_chrome()))
            .collect()
    };
    let first_prefix = &chrome(first_prefix)[..];
    let rest_prefix = &chrome(rest_prefix)[..];
    let (mut rows, cursor) = wrap_prefixed(
        spans,
        max_width,
        first_prefix,
        rest_prefix,
        bg,
        base_offset,
        keep_initial_spaces,
    );
    for row in rows.iter_mut().skip(1) {
        row.wrapped = true;
    }
    (rows, cursor)
}

fn wrap_prefixed(
    spans: &[TranscriptSpan],
    max_width: usize,
    first_prefix: &[TranscriptSpan],
    rest_prefix: &[TranscriptSpan],
    bg: RowBg,
    base_offset: usize,
    keep_initial_spaces: bool,
) -> (Vec<TranscriptRow>, usize) {
    let mut graphemes = Vec::new();
    let mut cursor = base_offset;
    for span in spans {
        for g in span.text.graphemes(true) {
            let w = grapheme_display_width(g);
            graphemes.push(Grapheme {
                text: g,
                style: span.style,
                width: w,
                char_offset: cursor,
            });
            cursor += g.chars().count();
        }
    }

    if graphemes.is_empty() {
        let mut row_spans = first_prefix.to_vec();
        truncate_spans_in_place(&mut row_spans, max_width);
        return (
            vec![TranscriptRow::from_spans(row_spans, bg, base_offset)],
            cursor,
        );
    }

    // Group graphemes into space runs and word runs.
    let mut tokens = Vec::new();
    let mut idx = 0;
    while idx < graphemes.len() {
        let is_space = graphemes[idx].text == " ";
        let start = idx;
        let mut w = 0;
        while idx < graphemes.len() && (graphemes[idx].text == " ") == is_space {
            w += graphemes[idx].width;
            idx += 1;
        }
        let slice = graphemes[start..idx].to_vec();
        if is_space {
            tokens.push(Token::Spaces(slice, w));
        } else {
            tokens.push(Token::Word(slice, w));
        }
    }

    let first_pw = spans_width(first_prefix);
    let rest_pw = spans_width(rest_prefix);

    let mut rows: Vec<TranscriptRow> = Vec::new();
    let mut cur_spans: Vec<TranscriptSpan> = first_prefix.to_vec();
    truncate_spans_in_place(&mut cur_spans, max_width);
    let mut avail = max_width.saturating_sub(first_pw).max(1);
    let mut col = 0usize;
    let mut row_offset = graphemes[0].char_offset;
    let mut has_content = false;
    let mut pending_spaces: Vec<Grapheme<'_>> = Vec::new();
    let mut pending_width = 0usize;
    // The rows that start after the wrap took the space between two words.
    let mut space_rows: Vec<(usize, usize)> = Vec::new();

    let finish_row = |rows: &mut Vec<TranscriptRow>,
                      cur_spans: &mut Vec<TranscriptSpan>,
                      row_offset: usize,
                      next_offset: usize| {
        rows.push(TranscriptRow::from_spans(
            std::mem::take(cur_spans),
            bg,
            row_offset,
        ));
        *cur_spans = rest_prefix.to_vec();
        truncate_spans_in_place(cur_spans, max_width);
        next_offset
    };

    for (t_idx, token) in tokens.into_iter().enumerate() {
        match token {
            Token::Spaces(gs, w) => {
                if !has_content && t_idx == 0 && keep_initial_spaces {
                    // Preserve intentional leading indentation on the logical line.
                    for g in gs {
                        if col + g.width > avail && col > 0 {
                            row_offset =
                                finish_row(&mut rows, &mut cur_spans, row_offset, g.char_offset);
                            avail = max_width.saturating_sub(rest_pw).max(1);
                            col = 0;
                        }
                        if col + g.width <= avail {
                            push_grapheme(&mut cur_spans, g.text, g.style);
                            col += g.width;
                            has_content = true;
                        }
                    }
                } else if has_content {
                    pending_spaces.extend(gs);
                    pending_width += w;
                }
            }
            Token::Word(gs, word_width) => {
                if has_content && col + pending_width + word_width <= avail {
                    for s in pending_spaces.drain(..) {
                        push_grapheme(&mut cur_spans, s.text, s.style);
                    }
                    col += pending_width;
                    pending_width = 0;
                    for g in gs {
                        push_grapheme(&mut cur_spans, g.text, g.style);
                    }
                    col += word_width;
                    continue;
                }

                // Needs a new row if something is already on this row.
                let taken = pending_spaces.len();
                pending_spaces.clear();
                pending_width = 0;
                if has_content {
                    row_offset =
                        finish_row(&mut rows, &mut cur_spans, row_offset, gs[0].char_offset);
                    space_rows.push((rows.len(), taken));
                    avail = max_width.saturating_sub(rest_pw).max(1);
                    col = 0;
                    has_content = false;
                } else {
                    row_offset = gs[0].char_offset;
                }

                if word_width <= avail {
                    for g in gs {
                        push_grapheme(&mut cur_spans, g.text, g.style);
                    }
                    col = word_width;
                    has_content = true;
                } else {
                    // Break oversized word at `avail` without splitting wide chars.
                    for g in gs {
                        if g.width > avail {
                            if col > 0 {
                                row_offset = finish_row(
                                    &mut rows,
                                    &mut cur_spans,
                                    row_offset,
                                    g.char_offset,
                                );
                                avail = max_width.saturating_sub(rest_pw).max(1);
                                col = 0;
                            }
                            push_grapheme(&mut cur_spans, "\u{FFFD}", g.style);
                            col += 1;
                            has_content = true;
                            continue;
                        }
                        if col + g.width > avail && col > 0 {
                            row_offset =
                                finish_row(&mut rows, &mut cur_spans, row_offset, g.char_offset);
                            avail = max_width.saturating_sub(rest_pw).max(1);
                            col = 0;
                        }
                        push_grapheme(&mut cur_spans, g.text, g.style);
                        col += g.width;
                        has_content = true;
                    }
                }
            }
        }
    }

    rows.push(TranscriptRow::from_spans(cur_spans, bg, row_offset));
    for (index, taken) in space_rows {
        if let Some(row) = rows.get_mut(index) {
            row.wrapped_spaces = taken;
        }
    }
    (rows, cursor)
}

/// Convenience wrapper with no row prefix.
pub(crate) fn wrap_words(
    spans: &[TranscriptSpan],
    max_width: usize,
    bg: RowBg,
    base_offset: usize,
) -> (Vec<TranscriptRow>, usize) {
    wrap_words_prefixed(spans, max_width, &[], &[], bg, base_offset, false)
}

/// Wrap a single code line at `max_width` columns, keeping all spaces intact.
pub(crate) fn wrap_code_line(
    spans: &[TranscriptSpan],
    max_width: usize,
    base_offset: usize,
) -> (Vec<TranscriptRow>, usize) {
    if max_width == 0 {
        return (Vec::new(), base_offset);
    }

    let mut rows = Vec::new();
    let mut cur_spans = Vec::new();
    let mut col = 0usize;
    let mut cursor = base_offset;
    let mut row_offset = base_offset;
    let mut pushed = false;

    for span in spans {
        for g in span.text.graphemes(true) {
            let w = grapheme_display_width(g);
            let g_offset = cursor;
            cursor += g.chars().count();

            if w > max_width {
                if !cur_spans.is_empty() {
                    rows.push(TranscriptRow::from_spans(
                        std::mem::take(&mut cur_spans),
                        RowBg::Code,
                        row_offset,
                    ));
                    col = 0;
                }
                rows.push(TranscriptRow::from_spans(
                    vec![TranscriptSpan::new("\u{FFFD}", span.style)],
                    RowBg::Code,
                    g_offset,
                ));
                row_offset = cursor;
                pushed = true;
                continue;
            }

            if col + w > max_width && col > 0 {
                rows.push(TranscriptRow::from_spans(
                    std::mem::take(&mut cur_spans),
                    RowBg::Code,
                    row_offset,
                ));
                col = 0;
                row_offset = g_offset;
                pushed = true;
            }
            push_grapheme(&mut cur_spans, g, span.style);
            col += w;
        }
    }

    if !cur_spans.is_empty() || !pushed {
        rows.push(TranscriptRow::from_spans(
            cur_spans,
            RowBg::Code,
            row_offset,
        ));
    }
    for row in rows.iter_mut().skip(1) {
        row.wrapped = true;
    }
    (rows, cursor)
}

/// Truncate `spans` in place to at most `max_width` columns.
pub(crate) fn truncate_spans_in_place(spans: &mut Vec<TranscriptSpan>, max_width: usize) {
    let mut out = Vec::new();
    let mut used = 0usize;
    'outer: for span in spans.drain(..) {
        for g in span.text.graphemes(true) {
            let w = grapheme_display_width(g);
            if used + w > max_width {
                break 'outer;
            }
            push_grapheme(&mut out, g, span.style);
            used += w;
        }
    }
    *spans = out;
}
