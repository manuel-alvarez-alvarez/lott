//! Terminal column width measurement, grapheme-safe wrapping and truncation.

use unicode_segmentation::UnicodeSegmentation;
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

use super::DisplayOptions;

/// The display width of one Unicode scalar value in terminal columns.
///
/// Wide characters take 2 columns, combining characters take 0, and every
/// other character (including characters with unknown width) takes 1.
pub fn char_display_width(c: char) -> usize {
    c.width().unwrap_or(1)
}

/// The display width of one extended grapheme cluster in terminal columns.
pub fn grapheme_display_width(grapheme: &str) -> usize {
    if grapheme.is_empty() {
        return 0;
    }
    if grapheme.chars().all(|c| c.width().is_none()) {
        return 1;
    }
    grapheme.width()
}

/// The display width of `text` in terminal columns.
pub fn display_width(text: &str) -> usize {
    text.graphemes(true).map(grapheme_display_width).sum()
}

/// Wrap `text` to rows of at most `max_width` terminal columns.
///
/// Never splits a wide character or separates a character from its combining
/// characters.
pub fn wrap_to_width(text: &str, max_width: usize) -> Vec<String> {
    if max_width == 0 {
        return Vec::new();
    }
    let mut rows = Vec::new();
    for line in text.split('\n') {
        let mut row = String::new();
        let mut row_width = 0;
        let mut pushed_for_line = false;
        for grapheme in line.graphemes(true) {
            let width = grapheme_display_width(grapheme);
            if width > max_width {
                if !row.is_empty() {
                    rows.push(std::mem::take(&mut row));
                    row_width = 0;
                }
                rows.push("\u{FFFD}".to_owned());
                pushed_for_line = true;
                continue;
            }
            if row_width + width > max_width && !row.is_empty() {
                rows.push(std::mem::take(&mut row));
                row_width = 0;
                pushed_for_line = true;
            }
            row.push_str(grapheme);
            row_width += width;
        }
        if !row.is_empty() || !pushed_for_line {
            rows.push(row);
        }
    }
    rows
}

/// Truncate `text` to at most `max_width` terminal columns without splitting
/// a wide character or parting a character from its combining characters.
pub fn truncate_to_width(text: &str, max_width: usize) -> String {
    let mut out = String::new();
    let mut width = 0;
    for grapheme in text.graphemes(true) {
        let grapheme_width = grapheme_display_width(grapheme);
        if width + grapheme_width > max_width {
            break;
        }
        out.push_str(grapheme);
        width += grapheme_width;
    }
    out
}

/// Truncate `text` to at most `max_width` columns, appending an ellipsis when cut.
pub fn truncate_to_width_ellipsis(text: &str, max_width: usize, options: DisplayOptions) -> String {
    if display_width(text) <= max_width {
        return text.to_owned();
    }
    let (ellipsis, ellipsis_width) = if options.ascii {
        ("...", 3)
    } else {
        ("\u{2026}", 1)
    };
    if max_width < ellipsis_width {
        return truncate_to_width(text, max_width);
    }
    let mut out = truncate_to_width(text, max_width - ellipsis_width);
    out.push_str(ellipsis);
    out
}

/// Truncate `text` from its start to at most `max_width` columns, prepending an
/// ellipsis (`…` or ASCII `...`) when cut.
pub fn truncate_start_ellipsis(text: &str, max_width: usize, options: DisplayOptions) -> String {
    if display_width(text) <= max_width {
        return text.to_owned();
    }
    let (ellipsis, ellipsis_width) = if options.ascii {
        ("...", 3)
    } else {
        ("\u{2026}", 1)
    };
    let budget = if max_width < ellipsis_width {
        max_width
    } else {
        max_width - ellipsis_width
    };
    let mut kept: Vec<&str> = Vec::new();
    let mut width = 0;
    for grapheme in text.graphemes(true).rev() {
        let grapheme_width = grapheme_display_width(grapheme);
        if width + grapheme_width > budget {
            break;
        }
        kept.push(grapheme);
        width += grapheme_width;
    }
    kept.reverse();
    let mut out = String::new();
    if max_width >= ellipsis_width {
        out.push_str(ellipsis);
    }
    for grapheme in kept {
        out.push_str(grapheme);
    }
    out
}
