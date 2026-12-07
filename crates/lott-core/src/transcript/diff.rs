//! Diffs of tool calls: the line diff of two texts, the hunks, the word
//! changes, the changes and the patch of a v2 diff, and the counts.

use std::path::Path;

use similar::{Algorithm, DiffOp, TextDiff};

use crate::model::{Diff, FileChange, PatchDiff};
use crate::safety::{TextPlace, clean_single_line_with};

use super::blocks::format_binary_size;
use super::style::WordBg;
use super::style::{RenderOptions, RowBg, SpanRole, SpanStyle, TranscriptRow, TranscriptSpan};
use super::syntax::{Language, highlight_code};
use super::wrap::wrap_code_line;

/// The old text and the new text together must not be larger than this.
pub(crate) const DIFF_LIMIT: usize = 1024 * 1024;

/// The lines of the context around a change.
const CONTEXT: usize = 3;

/// One line of a computed line diff.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Line<'a> {
    /// A line of both texts, with its number in the new text and in the old text.
    Context {
        number: usize,
        old: usize,
        text: &'a str,
    },
    Removed {
        number: usize,
        text: &'a str,
    },
    Added {
        number: usize,
        text: &'a str,
    },
}

impl Line<'_> {
    fn is_change(&self) -> bool {
        !matches!(self, Line::Context { .. })
    }
}

/// The lines of a text, without their line ends.
fn split_lines(text: &str) -> Vec<&str> {
    text.lines().collect()
}

/// Whether the two texts of a diff are too large to compare.
fn too_large(diff: &Diff) -> Option<usize> {
    let total = diff.old_text.as_ref().map_or(0, String::len) + diff.new_text.len();
    (total > DIFF_LIMIT).then_some(total)
}

/// The line diff of an old text and a new text.
fn line_diff<'a>(old: &'a [&'a str], new: &'a [&'a str]) -> Vec<Line<'a>> {
    let diff = TextDiff::configure()
        .algorithm(Algorithm::Myers)
        .diff_slices(old, new);
    let mut lines = Vec::new();
    for op in diff.ops() {
        match *op {
            DiffOp::Equal {
                old_index,
                new_index,
                len,
            } => {
                for offset in 0..len {
                    lines.push(Line::Context {
                        number: new_index + offset + 1,
                        old: old_index + offset + 1,
                        text: new[new_index + offset],
                    });
                }
            }
            DiffOp::Delete {
                old_index, old_len, ..
            } => {
                for offset in 0..old_len {
                    lines.push(Line::Removed {
                        number: old_index + offset + 1,
                        text: old[old_index + offset],
                    });
                }
            }
            DiffOp::Insert {
                new_index, new_len, ..
            } => {
                for offset in 0..new_len {
                    lines.push(Line::Added {
                        number: new_index + offset + 1,
                        text: new[new_index + offset],
                    });
                }
            }
            DiffOp::Replace {
                old_index,
                old_len,
                new_index,
                new_len,
            } => {
                for offset in 0..old_len {
                    lines.push(Line::Removed {
                        number: old_index + offset + 1,
                        text: old[old_index + offset],
                    });
                }
                for offset in 0..new_len {
                    lines.push(Line::Added {
                        number: new_index + offset + 1,
                        text: new[new_index + offset],
                    });
                }
            }
        }
    }
    lines
}

/// The number of added lines and removed lines of a diff. `None`: the diff
/// is too large to count.
pub(crate) fn counts(diff: &Diff) -> Option<(usize, usize)> {
    if too_large(diff).is_some() {
        return None;
    }
    let new = split_lines(&diff.new_text);
    let old = diff
        .old_text
        .as_deref()
        .map(split_lines)
        .unwrap_or_default();
    if diff.old_text.is_none() {
        return Some((new.len(), 0));
    }
    let lines = line_diff(&old, &new);
    let added = lines
        .iter()
        .filter(|line| matches!(line, Line::Added { .. }))
        .count();
    let removed = lines
        .iter()
        .filter(|line| matches!(line, Line::Removed { .. }))
        .count();
    Some((added, removed))
}

/// The counts of a v2 diff: the lines of its `git_patch` text that start with
/// `+` or `-`, but not `+++` or `---`. `None`: no such patch.
pub(crate) fn patch_counts(diff: &PatchDiff) -> Option<(usize, usize)> {
    let patch = diff.patch.as_ref().filter(|p| p.format == "git_patch")?;
    let mut added = 0;
    let mut removed = 0;
    for line in patch.text.lines() {
        if line.starts_with("+++") || line.starts_with("---") {
            continue;
        }
        if line.starts_with('+') {
            added += 1;
        } else if line.starts_with('-') {
            removed += 1;
        }
    }
    Some((added, removed))
}

/// How a path shows: relative to the session directory when it is inside it.
pub(crate) fn display_path(path: &Path, cwd: Option<&Path>) -> String {
    match cwd.and_then(|cwd| path.strip_prefix(cwd).ok()) {
        Some(relative) if relative.as_os_str().is_empty() => ".".to_owned(),
        Some(relative) => relative.to_string_lossy().into_owned(),
        None => path.to_string_lossy().into_owned(),
    }
}

/// What the body of a rendered diff shows.
pub(crate) struct DiffRows {
    /// The header lines, which the limit of lines does not count.
    pub header: Vec<TranscriptRow>,
    /// The body lines, each one logical line that can wrap into rows.
    pub body: Vec<Vec<TranscriptRow>>,
}

/// How a diff renders.
#[derive(Clone, Copy)]
pub(crate) struct DiffStyle<'a> {
    pub options: RenderOptions,
    pub cwd: Option<&'a Path>,
    /// The diff of a change that did not happen.
    pub dim: bool,
}

fn row(
    spans: Vec<TranscriptSpan>,
    bg: RowBg,
    options: RenderOptions,
    dim: bool,
) -> Vec<TranscriptRow> {
    let (mut rows, _) = wrap_code_line(&spans, options.width, 0);
    for row in &mut rows {
        row.bg = bg;
        row.dimmed = dim;
    }
    if rows.is_empty() {
        rows.push(TranscriptRow {
            bg,
            dimmed: dim,
            ..TranscriptRow::default()
        });
    }
    rows
}

fn header_row(text: &str, style: DiffStyle<'_>) -> TranscriptRow {
    let clean = clean_single_line_with(text, TextPlace::Path, style.options.display());
    let spans = vec![TranscriptSpan::new(clean, SpanStyle::default().with_bold())];
    let mut rows = row(spans, RowBg::None, style.options, style.dim);
    rows.remove(0)
}

/// The syntax colour of the text of one line.
fn code_spans(
    text: &str,
    language: Option<Language>,
    base: SpanStyle,
    options: RenderOptions,
) -> Vec<TranscriptSpan> {
    let text = clean_single_line_with(text, TextPlace::Diff, options.display());
    match language {
        Some(language) => highlight_code(&text, Some(language), base)
            .into_iter()
            .next()
            .unwrap_or_default(),
        None => vec![TranscriptSpan::new(text, base)],
    }
}

/// Byte ranges of the changed words of a line.
type Marks = Vec<(usize, usize)>;

/// The words of a line: runs of letters and digits, runs of spaces, and each
/// other character alone. Each word has its byte range.
fn words(text: &str) -> Vec<(usize, usize)> {
    #[derive(PartialEq, Clone, Copy)]
    enum Class {
        Word,
        Space,
        Other,
    }
    let class = |c: char| {
        if c.is_alphanumeric() || c == '_' {
            Class::Word
        } else if c.is_whitespace() {
            Class::Space
        } else {
            Class::Other
        }
    };
    let mut out: Vec<(usize, usize)> = Vec::new();
    let mut last: Option<Class> = None;
    for (at, c) in text.char_indices() {
        let now = class(c);
        match out.last_mut() {
            Some(range) if last == Some(now) && now != Class::Other => {
                range.1 = at + c.len_utf8();
            }
            _ => out.push((at, at + c.len_utf8())),
        }
        last = Some(now);
    }
    out
}

/// Mark the changed words of a removed line and an added line.
fn word_marks(old: &str, new: &str) -> (Marks, Marks) {
    let old_words = words(old);
    let new_words = words(new);
    let old_tokens: Vec<&str> = old_words.iter().map(|&(a, b)| &old[a..b]).collect();
    let new_tokens: Vec<&str> = new_words.iter().map(|&(a, b)| &new[a..b]).collect();
    let mut old_marks = Vec::new();
    let mut new_marks = Vec::new();
    for op in similar::capture_diff_slices(Algorithm::Myers, &old_tokens, &new_tokens) {
        let (removed, added) = match op {
            DiffOp::Equal { .. } => continue,
            DiffOp::Delete {
                old_index, old_len, ..
            } => (old_index..old_index + old_len, 0..0),
            DiffOp::Insert {
                new_index, new_len, ..
            } => (0..0, new_index..new_index + new_len),
            DiffOp::Replace {
                old_index,
                old_len,
                new_index,
                new_len,
            } => (
                old_index..old_index + old_len,
                new_index..new_index + new_len,
            ),
        };
        old_marks.extend(removed.map(|index| old_words[index]));
        new_marks.extend(added.map(|index| new_words[index]));
    }
    (old_marks, new_marks)
}

/// Split the spans of a line at the marked byte ranges, and give the marked
/// parts the word background.
fn mark_words(
    spans: Vec<TranscriptSpan>,
    marks: &[(usize, usize)],
    word: WordBg,
) -> Vec<TranscriptSpan> {
    if marks.is_empty() {
        return spans;
    }
    let mut out: Vec<TranscriptSpan> = Vec::new();
    let mut at = 0usize;
    for span in spans {
        let mut piece_start = 0usize;
        let end = at + span.text.len();
        let mut boundaries: Vec<usize> = Vec::new();
        for &(from, to) in marks {
            for edge in [from, to] {
                if edge > at && edge < end {
                    boundaries.push(edge - at);
                }
            }
        }
        boundaries.sort_unstable();
        boundaries.dedup();
        boundaries.push(span.text.len());
        for cut in boundaries {
            if !span.text.is_char_boundary(cut) || cut <= piece_start {
                continue;
            }
            let piece = &span.text[piece_start..cut];
            let middle = at + piece_start;
            let marked = marks
                .iter()
                .any(|&(from, to)| middle >= from && middle < to);
            let mut style = span.style;
            if marked {
                style.word_bg = word;
            }
            out.push(TranscriptSpan::new(piece, style));
            piece_start = cut;
        }
        at = end;
    }
    out
}

fn number_width(lines: &[Line<'_>], old_numbers: bool, pair: bool) -> usize {
    lines
        .iter()
        .filter_map(|line| match line {
            Line::Context { number, old, .. } if pair => Some((*number).max(*old)),
            Line::Context { number, .. } | Line::Added { number, .. } => Some(*number),
            Line::Removed { number, .. } if old_numbers || pair => Some(*number),
            Line::Removed { .. } => None,
        })
        .max()
        .map_or(1, |max| max.to_string().len())
}

/// The body rows of lines that all show: a new file, or the lines of the hunks.
fn line_rows(
    lines: &[Line<'_>],
    language: Option<Language>,
    style: DiffStyle<'_>,
) -> Vec<Vec<TranscriptRow>> {
    indexed_rows(lines, language, style, Numbers::Pair)
        .into_iter()
        .map(|(_, rows)| rows)
        .collect()
}

/// The line numbers that a diff row shows.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Numbers {
    /// One column: the number in the new text, and for a removed line the
    /// number in the old text. The review of a diff uses it.
    NewAndRemoved,
    /// Two columns: the number in the old text and the number in the new
    /// text. A missing number shows as spaces.
    Pair,
}

/// The rows of [`line_rows`], each with the index of its line in `lines`. A
/// gap row between two hunks has no index.
fn indexed_rows(
    lines: &[Line<'_>],
    language: Option<Language>,
    style: DiffStyle<'_>,
    numbers: Numbers,
) -> Vec<(Option<usize>, Vec<TranscriptRow>)> {
    let options = style.options;
    let old_numbers = numbers == Numbers::NewAndRemoved;
    let pair = numbers == Numbers::Pair;
    let pairs = word_pairs(lines);
    let mut rows = Vec::new();
    let mut last_shown: Option<usize> = None;
    let shown = shown_lines(lines);
    // Two columns are as wide as the widest number that shows.
    let width = if pair {
        let visible: Vec<Line<'_>> = lines
            .iter()
            .zip(&shown)
            .filter(|(_, shown)| **shown)
            .map(|(line, _)| line.clone())
            .collect();
        number_width(&visible, old_numbers, pair)
    } else {
        number_width(lines, old_numbers, pair)
    };
    for (index, line) in lines.iter().enumerate() {
        if !shown[index] {
            continue;
        }
        if let Some(last) = last_shown
            && last + 1 != index
        {
            let gap = if options.ascii { "..." } else { "⋮" };
            rows.push((
                None,
                row(
                    vec![TranscriptSpan::new(gap, SpanStyle::dim())],
                    RowBg::None,
                    options,
                    style.dim,
                ),
            ));
        }
        last_shown = Some(index);
        let marks = pairs.get(&index);
        let (number, old_number, sign, text, role, bg, word) = match line {
            Line::Context { number, old, text } => (
                Some(*number),
                Some(*old),
                ' ',
                *text,
                SpanRole::DiffContext,
                RowBg::None,
                WordBg::None,
            ),
            Line::Removed { number, text } => (
                (numbers == Numbers::NewAndRemoved).then_some(*number),
                Some(*number),
                '-',
                *text,
                SpanRole::DiffRemoved,
                RowBg::DiffRemoved,
                WordBg::Removed,
            ),
            Line::Added { number, text } => (
                Some(*number),
                None,
                '+',
                *text,
                SpanRole::DiffAdded,
                RowBg::DiffAdded,
                WordBg::Added,
            ),
        };
        let base = SpanStyle::role(role);
        let mut body = code_spans(text, language, base, options);
        if let Some(marks) = marks {
            body = mark_words(body, marks, word);
        }
        let (label, sign) = if pair {
            let cell = |number: Option<usize>| match number {
                Some(number) => format!("{number:>width$}"),
                None => " ".repeat(width),
            };
            (
                format!("{} {} ", cell(old_number), cell(number)),
                format!("{sign} "),
            )
        } else {
            let label = match number {
                Some(number) => format!("{number:>width$} "),
                None => format!("{:>width$} ", ""),
            };
            (label, sign.to_string())
        };
        let mut spans = vec![
            TranscriptSpan::new(label, SpanStyle::dim().as_chrome()),
            TranscriptSpan::new(sign, SpanStyle::role(role)),
        ];
        spans.extend(body);
        rows.push((Some(index), row(spans, bg, options, style.dim)));
    }
    rows
}

/// For each line index of a pair of runs, the changed byte ranges of its text.
fn word_pairs(lines: &[Line<'_>]) -> std::collections::HashMap<usize, Vec<(usize, usize)>> {
    let mut marks = std::collections::HashMap::new();
    let mut index = 0;
    while index < lines.len() {
        let removed_start = index;
        while index < lines.len() && matches!(lines[index], Line::Removed { .. }) {
            index += 1;
        }
        let added_start = index;
        while index < lines.len() && matches!(lines[index], Line::Added { .. }) {
            index += 1;
        }
        let removed = added_start - removed_start;
        let added = index - added_start;
        if removed > 0 && removed == added {
            for offset in 0..removed {
                if let (Line::Removed { text: old, .. }, Line::Added { text: new, .. }) =
                    (&lines[removed_start + offset], &lines[added_start + offset])
                {
                    let (old_marks, new_marks) = word_marks(old, new);
                    marks.insert(removed_start + offset, old_marks);
                    marks.insert(added_start + offset, new_marks);
                }
            }
        }
        if removed == 0 && added == 0 {
            index += 1;
        }
    }
    marks
}

/// Which lines show: each change and its context.
fn shown_lines(lines: &[Line<'_>]) -> Vec<bool> {
    let mut shown = vec![false; lines.len()];
    if lines.iter().all(|line| !line.is_change()) {
        return shown;
    }
    let mut last_change: Option<usize> = None;
    for (index, line) in lines.iter().enumerate() {
        if line.is_change() {
            let from = index.saturating_sub(CONTEXT);
            for slot in &mut shown[from..=index] {
                *slot = true;
            }
            last_change = Some(index);
        } else if last_change.is_some_and(|change| index - change <= CONTEXT) {
            shown[index] = true;
        }
    }
    shown
}

/// Render a diff of an old text and a new text.
pub(crate) fn render_diff(diff: &Diff, style: DiffStyle<'_>) -> DiffRows {
    let options = style.options;
    let path = display_path(&diff.path, style.cwd);
    let language = options
        .syntax_highlight
        .then(|| Language::from_uri_or_path(&diff.path.to_string_lossy()))
        .flatten();
    if let Some(total) = too_large(diff) {
        return DiffRows {
            header: vec![header_row(&path, style)],
            body: vec![row(
                vec![TranscriptSpan::new(
                    format!(
                        "Diff too large to show ({})",
                        format_binary_size(total as u64)
                    ),
                    SpanStyle::dim(),
                )],
                RowBg::None,
                options,
                style.dim,
            )],
        };
    }
    let new = split_lines(&diff.new_text);
    match &diff.old_text {
        None => {
            let lines: Vec<Line<'_>> = new
                .iter()
                .enumerate()
                .map(|(at, text)| Line::Added {
                    number: at + 1,
                    text,
                })
                .collect();
            let body = line_rows(&lines, language, style);
            DiffRows {
                header: vec![header_row(&format!("{path} (new file)"), style)],
                body,
            }
        }
        Some(old_text) => {
            let old = split_lines(old_text);
            let lines = line_diff(&old, &new);
            let header = vec![header_row(&path, style)];
            if lines.iter().all(|line| !line.is_change()) {
                return DiffRows {
                    header,
                    body: vec![no_change(style)],
                };
            }
            DiffRows {
                header,
                body: line_rows(&lines, language, style),
            }
        }
    }
}

fn no_change(style: DiffStyle<'_>) -> Vec<TranscriptRow> {
    row(
        vec![TranscriptSpan::new("No change", SpanStyle::dim())],
        RowBg::None,
        style.options,
        style.dim,
    )
}

/// The header line of one change of a v2 diff.
fn change_header(change: &FileChange, cwd: Option<&Path>) -> String {
    let path = display_path(&change.path, cwd);
    let mut text = match (&change.old_path, change.operation.as_str()) {
        (Some(old), "move" | "copy") => {
            let arrow = "→";
            format!(
                "{} {} {arrow} {path}",
                change.operation,
                display_path(old, cwd)
            )
        }
        _ => format!("{} {path}", change.operation),
    };
    if let Some(kind) = change
        .file_type
        .as_deref()
        .filter(|kind| matches!(*kind, "binary" | "directory" | "symlink"))
    {
        text.push_str(&format!(" ({kind})"));
    }
    text
}

/// Render a v2 diff: one header line for each change and the lines of its patch.
pub(crate) fn render_patch(diff: &PatchDiff, style: DiffStyle<'_>) -> DiffRows {
    let options = style.options;
    if diff.changes.is_empty() && diff.patch.is_none() {
        return DiffRows {
            header: Vec::new(),
            body: vec![no_change(style)],
        };
    }
    let header = diff
        .changes
        .iter()
        .map(|change| {
            let mut text = change_header(change, style.cwd);
            if options.ascii {
                text = text.replace('→', "->");
            }
            header_row(&text, style)
        })
        .collect();
    let mut body = Vec::new();
    if let Some(patch) = &diff.patch {
        if patch.format == "git_patch" {
            for line in patch.text.lines() {
                let clean = clean_single_line_with(line, TextPlace::Diff, options.display());
                let dim_line = ["diff", "index", "---", "+++", "@@"]
                    .iter()
                    .any(|prefix| line.starts_with(prefix));
                let (role, bg) = if dim_line {
                    (SpanRole::DiffContext, RowBg::None)
                } else if line.starts_with('+') {
                    (SpanRole::DiffAdded, RowBg::DiffAdded)
                } else if line.starts_with('-') {
                    (SpanRole::DiffRemoved, RowBg::DiffRemoved)
                } else {
                    (SpanRole::DiffContext, RowBg::None)
                };
                let text_style = SpanStyle::role(role);
                body.push(row(
                    vec![TranscriptSpan::new(clean, text_style)],
                    bg,
                    options,
                    style.dim,
                ));
            }
        } else {
            let name = clean_single_line_with(&patch.format, TextPlace::Plain, options.display());
            body.push(row(
                vec![TranscriptSpan::new(
                    format!("Patch format {name} is not shown"),
                    SpanStyle::dim(),
                )],
                RowBg::None,
                options,
                style.dim,
            ));
        }
    }
    DiffRows { header, body }
}

/// The side of a diff that a line belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Side {
    /// The base text: a removed line.
    Base,
    /// The current text: an added line or a context line.
    Current,
}

/// A line that the review cursor can reach.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Anchor {
    pub side: Side,
    pub number: usize,
    pub text: String,
    /// The line is an added line or a removed line.
    pub changed: bool,
}

/// One logical line of a diff of the review: its rows, and its anchor when
/// the cursor can reach it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ReviewLine {
    pub rows: Vec<TranscriptRow>,
    pub anchor: Option<Anchor>,
    /// The hunk of the line, counted from 0.
    pub hunk: usize,
}

fn clean_anchor_text(text: &str, options: RenderOptions) -> String {
    clean_single_line_with(text, TextPlace::Diff, options.display())
}

/// The lines of the diff from a base text to a current text, for the review.
/// `None` for the base text: the file did not exist.
pub(crate) fn review_text_diff(
    base: Option<&str>,
    current: &str,
    path: &Path,
    style: DiffStyle<'_>,
) -> Vec<ReviewLine> {
    let options = style.options;
    let total = base.map_or(0, str::len) + current.len();
    if total > DIFF_LIMIT {
        return vec![ReviewLine {
            rows: row(
                vec![TranscriptSpan::new(
                    format!(
                        "Diff too large to show ({})",
                        format_binary_size(total as u64)
                    ),
                    SpanStyle::dim(),
                )],
                RowBg::None,
                options,
                style.dim,
            ),
            anchor: None,
            hunk: 0,
        }];
    }
    let language = options
        .syntax_highlight
        .then(|| Language::from_uri_or_path(&path.to_string_lossy()))
        .flatten();
    let new = split_lines(current);
    let old = base.map(split_lines).unwrap_or_default();
    let lines = if base.is_none() {
        new.iter()
            .enumerate()
            .map(|(at, text)| Line::Added {
                number: at + 1,
                text,
            })
            .collect()
    } else {
        line_diff(&old, &new)
    };
    let mut hunk = 0;
    let mut out: Vec<ReviewLine> = Vec::new();
    for (index, rows) in indexed_rows(&lines, language, style, Numbers::NewAndRemoved) {
        let Some(index) = index else {
            // A gap starts the next hunk.
            if !out.is_empty() {
                hunk += 1;
            }
            out.push(ReviewLine {
                rows,
                anchor: None,
                hunk,
            });
            continue;
        };
        let anchor = match &lines[index] {
            Line::Context { number, text, .. } => Anchor {
                side: Side::Current,
                number: *number,
                text: clean_anchor_text(text, options),
                changed: false,
            },
            Line::Added { number, text } => Anchor {
                side: Side::Current,
                number: *number,
                text: clean_anchor_text(text, options),
                changed: true,
            },
            Line::Removed { number, text } => Anchor {
                side: Side::Base,
                number: *number,
                text: clean_anchor_text(text, options),
                changed: true,
            },
        };
        out.push(ReviewLine {
            rows,
            anchor: Some(anchor),
            hunk,
        });
    }
    out
}

/// A section of a patch: its lines and the paths that its `diff --git` line
/// names.
type Section<'a> = (Option<(String, String)>, Vec<&'a str>);

fn patch_sections(text: &str) -> Vec<Section<'_>> {
    let mut sections: Vec<Section<'_>> = Vec::new();
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("diff --git ") {
            let names = rest
                .split_once(" b/")
                .map(|(a, b)| (a.strip_prefix("a/").unwrap_or(a).to_owned(), b.to_owned()));
            sections.push((names, vec![line]));
        } else if let Some(last) = sections.last_mut() {
            last.1.push(line);
        } else {
            sections.push((None, vec![line]));
        }
    }
    sections
}

/// The lines of a `git_patch` text that belong to the file at `paths`. A patch
/// with no `diff --git` line is shown whole.
pub(crate) fn patch_text_lines<'a>(text: &'a str, paths: &[&Path]) -> Vec<&'a str> {
    patch_lines_for(text, paths)
}

fn patch_lines_for<'a>(text: &'a str, paths: &[&Path]) -> Vec<&'a str> {
    let sections = patch_sections(text);
    if sections.iter().all(|(names, _)| names.is_none()) {
        return sections.into_iter().flat_map(|(_, lines)| lines).collect();
    }
    sections
        .into_iter()
        .filter(|(names, _)| {
            names.as_ref().is_some_and(|(a, b)| {
                paths
                    .iter()
                    .any(|path| path.ends_with(b.as_str()) || path.ends_with(a.as_str()))
            })
        })
        .flat_map(|(_, lines)| lines)
        .collect()
}

/// The numbers of a hunk header `@@ -a,b +c,d @@`: the first old line and the
/// first new line.
fn hunk_start(line: &str) -> Option<(usize, usize)> {
    let rest = line.strip_prefix("@@ -")?;
    let (old, rest) = rest.split_once(' ')?;
    let new = rest.strip_prefix('+')?.split(' ').next()?;
    let first = |part: &str| part.split(',').next()?.parse::<usize>().ok();
    Some((first(old)?, first(new)?))
}

/// The lines of the text of a `git_patch` for the review. `paths` are the paths
/// of the change, which pick its section.
pub(crate) fn review_patch(text: &str, paths: &[&Path], style: DiffStyle<'_>) -> Vec<ReviewLine> {
    let options = style.options;
    let mut out = Vec::new();
    let mut hunk = 0;
    let mut in_hunk = false;
    let mut old = 0;
    let mut new = 0;
    for line in patch_lines_for(text, paths) {
        let clean = clean_single_line_with(line, TextPlace::Diff, options.display());
        let header = ["diff ", "index ", "--- ", "+++ ", "@@"]
            .iter()
            .any(|prefix| line.starts_with(prefix));
        if line.starts_with("diff ") {
            in_hunk = false;
        }
        if line.starts_with("@@") {
            if in_hunk || out.iter().any(|l: &ReviewLine| l.anchor.is_some()) {
                hunk += 1;
            }
            in_hunk = true;
            let (o, n) = hunk_start(line).unwrap_or((1, 1));
            old = o;
            new = n;
        }
        let dim = !in_hunk || header || line.starts_with('\\');
        let (role, bg, side) = if dim {
            (SpanRole::DiffContext, RowBg::None, None)
        } else if line.starts_with('+') {
            (SpanRole::DiffAdded, RowBg::DiffAdded, Some(Side::Current))
        } else if line.starts_with('-') {
            (SpanRole::DiffRemoved, RowBg::DiffRemoved, Some(Side::Base))
        } else {
            (SpanRole::DiffContext, RowBg::None, Some(Side::Current))
        };
        let text_style = if dim {
            SpanStyle::role(role).with_dim()
        } else {
            SpanStyle::role(role)
        };
        let rows = row(
            vec![TranscriptSpan::new(clean, text_style)],
            bg,
            options,
            style.dim,
        );
        let anchor = side.map(|side| {
            let body: String = line.chars().skip(1).collect();
            let number = match side {
                Side::Base => {
                    old += 1;
                    old - 1
                }
                Side::Current => {
                    let number = new;
                    new += 1;
                    if !line.starts_with('+') {
                        old += 1;
                    }
                    number
                }
            };
            Anchor {
                side,
                number,
                text: clean_anchor_text(&body, options),
                changed: !line.starts_with(' ') && !line.is_empty(),
            }
        });
        out.push(ReviewLine { rows, anchor, hunk });
    }
    out
}

/// The counts of added and removed lines of a base text and a current text.
pub(crate) fn text_counts(base: Option<&str>, current: &str) -> Option<(usize, usize)> {
    let total = base.map_or(0, str::len) + current.len();
    if total > DIFF_LIMIT {
        return None;
    }
    let new = split_lines(current);
    let Some(base) = base else {
        return Some((new.len(), 0));
    };
    let old = split_lines(base);
    let lines = line_diff(&old, &new);
    let added = lines
        .iter()
        .filter(|line| matches!(line, Line::Added { .. }))
        .count();
    let removed = lines
        .iter()
        .filter(|line| matches!(line, Line::Removed { .. }))
        .count();
    Some((added, removed))
}
