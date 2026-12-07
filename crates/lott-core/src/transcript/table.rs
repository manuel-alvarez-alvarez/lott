//! Markdown table layout and stacked-record fallback.

use crate::safety::display_width;

use super::style::{RenderOptions, RowBg, SpanRole, SpanStyle, TranscriptRow, TranscriptSpan};
use super::wrap::wrap_words;

const MIN_SHRUNK_COLUMN_WIDTH: usize = 6;

/// Render a Markdown table according to the `Tables` and `Tables as stacked records`
/// requirements.
pub(crate) fn render_table(
    headers: Vec<Vec<TranscriptSpan>>,
    mut body: Vec<Vec<Vec<TranscriptSpan>>>,
    options: RenderOptions,
    base_offset: usize,
) -> (Vec<TranscriptRow>, usize) {
    let num_cols = body
        .iter()
        .map(Vec::len)
        .max()
        .unwrap_or(0)
        .max(headers.len());
    if num_cols == 0 || options.width == 0 {
        return (Vec::new(), base_offset);
    }

    let mut headers = headers;
    headers.resize(num_cols, Vec::new());
    for row in &mut body {
        row.resize(num_cols, Vec::new());
    }

    let mut widths: Vec<usize> = (0..num_cols)
        .map(|col| {
            let hw = spans_width(&headers[col]);
            let bw = body
                .iter()
                .map(|row| spans_width(&row[col]))
                .max()
                .unwrap_or(0);
            hw.max(bw).max(1)
        })
        .collect();

    let sep_width = 3 * num_cols.saturating_sub(1);
    let mut total: usize = widths.iter().sum::<usize>() + sep_width;
    let mut stacked = false;

    while total > options.width {
        // Pick the widest column; of equal columns, pick the rightmost.
        let mut widest_idx = 0;
        for col in 1..num_cols {
            if widths[col] >= widths[widest_idx] {
                widest_idx = col;
            }
        }
        if widths[widest_idx] <= MIN_SHRUNK_COLUMN_WIDTH {
            stacked = true;
            break;
        }
        widths[widest_idx] -= 1;
        total -= 1;
    }

    if stacked {
        return render_stacked(&headers, &body, options.width, base_offset);
    }

    let sep_text = if options.ascii { " | " } else { " │ " };
    let rule_char = if options.ascii { "-" } else { "─" };
    let rule_cross = if options.ascii { "-+-" } else { "─┼─" };
    let border_style = SpanStyle::role(SpanRole::Border).with_dim().as_chrome();

    let mut out = Vec::new();
    let mut cursor = base_offset;

    // Header row(s) in bold.
    let bold_headers: Vec<Vec<TranscriptSpan>> = headers
        .iter()
        .map(|cell| {
            cell.iter()
                .map(|span| TranscriptSpan {
                    text: span.text.clone(),
                    style: span.style.with_bold(),
                })
                .collect()
        })
        .collect();
    let (header_rows, next_cursor) =
        render_table_row(&bold_headers, &widths, sep_text, border_style, cursor);
    cursor = next_cursor;
    out.extend(header_rows);

    // Header rule.
    let rule_text = widths
        .iter()
        .map(|&w| rule_char.repeat(w))
        .collect::<Vec<_>>()
        .join(rule_cross);
    out.push(TranscriptRow::from_spans(
        vec![TranscriptSpan::new(rule_text, border_style)],
        RowBg::None,
        cursor,
    ));

    // Body rows.
    for row in &body {
        let (rendered, next) = render_table_row(row, &widths, sep_text, border_style, cursor);
        cursor = next;
        out.extend(rendered);
    }

    (out, cursor)
}

fn render_table_row(
    cells: &[Vec<TranscriptSpan>],
    widths: &[usize],
    sep_text: &str,
    sep_style: SpanStyle,
    base_offset: usize,
) -> (Vec<TranscriptRow>, usize) {
    let mut wrapped_cells: Vec<Vec<TranscriptRow>> = Vec::with_capacity(cells.len());
    let mut cursor = base_offset;
    for (cell, &col_width) in cells.iter().zip(widths.iter()) {
        let (rows, next) = wrap_words(cell, col_width, RowBg::None, cursor);
        cursor = next;
        wrapped_cells.push(rows);
    }

    let height = wrapped_cells.iter().map(Vec::len).max().unwrap_or(1).max(1);
    let mut out = Vec::with_capacity(height);

    for line_idx in 0..height {
        let mut row_spans: Vec<TranscriptSpan> = Vec::new();
        for (col_idx, (col_rows, &col_width)) in wrapped_cells.iter().zip(widths.iter()).enumerate()
        {
            if col_idx > 0 {
                row_spans.push(TranscriptSpan::new(sep_text, sep_style));
            }
            if let Some(cell_row) = col_rows.get(line_idx) {
                let used = spans_width(&cell_row.spans);
                row_spans.extend(cell_row.spans.iter().cloned());
                if used < col_width {
                    row_spans.push(TranscriptSpan::plain(" ".repeat(col_width - used)));
                }
            } else {
                row_spans.push(TranscriptSpan::plain(" ".repeat(col_width)));
            }
        }
        out.push(TranscriptRow::from_spans(
            row_spans,
            RowBg::None,
            base_offset,
        ));
    }

    (out, cursor)
}

fn render_stacked(
    headers: &[Vec<TranscriptSpan>],
    body: &[Vec<Vec<TranscriptSpan>>],
    max_width: usize,
    base_offset: usize,
) -> (Vec<TranscriptRow>, usize) {
    let header_names: Vec<String> = headers
        .iter()
        .enumerate()
        .map(|(idx, h)| {
            let text: String = h.iter().map(|s| s.text.as_str()).collect();
            let trimmed = text.trim();
            if trimmed.is_empty() {
                (idx + 1).to_string()
            } else {
                trimmed.to_owned()
            }
        })
        .collect();

    let mut out = Vec::new();
    let mut cursor = base_offset;

    for (r_idx, record) in body.iter().enumerate() {
        if r_idx > 0 {
            out.push(TranscriptRow::from_spans(Vec::new(), RowBg::None, cursor));
        }
        for (c_idx, cell) in record.iter().enumerate() {
            let mut spans = vec![TranscriptSpan::plain(format!("{}: ", header_names[c_idx]))];
            spans.extend(cell.iter().cloned());
            let (rows, next) = wrap_words(&spans, max_width, RowBg::None, cursor);
            cursor = next;
            out.extend(rows);
        }
    }

    (out, cursor)
}

fn spans_width(spans: &[TranscriptSpan]) -> usize {
    spans.iter().map(|s| display_width(&s.text)).sum()
}
