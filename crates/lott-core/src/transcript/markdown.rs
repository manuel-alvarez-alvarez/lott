//! Streaming-aware Markdown parser and renderer for agent messages and thoughts.

use crate::safety::{
    DisplayOptions, TextPlace, clean_multiline_with, clean_single_line_with,
    is_safe_hyperlink_target,
};

use super::style::{
    LinkId, RenderOptions, RowBg, SpanRole, SpanStyle, TranscriptRow, TranscriptSpan,
};
use super::syntax::{Language, highlight_code};
use super::table::render_table;
use super::wrap::{wrap_code_line, wrap_words, wrap_words_prefixed};

/// Render Markdown text into wrapped `TranscriptRow`s.
///
/// `base_style` is `SpanStyle::role(SpanRole::Agent)` for an agent message, and
/// `SpanStyle::role(SpanRole::Thought).with_dim().with_italic()` for a shown thought.
pub(crate) fn render_markdown(
    raw: &str,
    base_style: SpanStyle,
    options: RenderOptions,
    base_offset: usize,
) -> (Vec<TranscriptRow>, usize) {
    if options.width == 0 {
        return (Vec::new(), base_offset);
    }

    // Normalize `\r\n` -> `\n` and remove lone `\r`, matching `content-safety`,
    // while keeping raw URLs intact until `clean_single_line_with(Url)` sees them.
    let normalized = normalize_cr(raw);
    let blocks = parse_blocks(&normalized);

    let mut out: Vec<TranscriptRow> = Vec::new();
    let mut cursor = base_offset;

    for block in blocks {
        match block {
            Block::BlankGap => {
                if !out.is_empty()
                    && !out
                        .last()
                        .is_some_and(|r| r.spans.is_empty() && r.bg == RowBg::None)
                {
                    out.push(TranscriptRow::from_spans(Vec::new(), RowBg::None, cursor));
                }
            }
            Block::Heading(text) => {
                let heading_base = base_style.with_bold();
                let spans = parse_inline(&text, heading_base, options.display());
                let (rows, next) = wrap_words(&spans, options.width, RowBg::None, cursor);
                cursor = next;
                out.extend(rows);
            }
            Block::HorizontalRule => {
                let ch = if options.ascii { "-" } else { "─" };
                let line = ch.repeat(options.width);
                let mut rule_style = base_style;
                rule_style.role = SpanRole::Border;
                rule_style.dim = true;
                out.push(TranscriptRow::from_spans(
                    vec![TranscriptSpan::new(line, rule_style)],
                    RowBg::None,
                    cursor,
                ));
                cursor += 3;
            }
            Block::Code { label, code } => {
                let display = options.display();
                if let Some(raw_label) = label.as_deref().filter(|l| !l.is_empty()) {
                    let clean_label = clean_single_line_with(raw_label, TextPlace::Plain, display);
                    let mut label_style = SpanStyle::dim();
                    if base_style.italic {
                        label_style.italic = true;
                    }
                    let (label_rows, next) = wrap_words(
                        &[TranscriptSpan::new(clean_label, label_style)],
                        options.width,
                        RowBg::None,
                        cursor,
                    );
                    cursor = next;
                    out.extend(label_rows);
                }

                if let Some(code_text) = code {
                    let clean_code = clean_multiline_with(&code_text, TextPlace::Plain, display);
                    let lang = if options.syntax_highlight {
                        label.as_deref().and_then(Language::from_label)
                    } else {
                        None
                    };
                    let mut code_base = SpanStyle::role(SpanRole::Text);
                    code_base.dim = base_style.dim;
                    code_base.italic = base_style.italic;
                    for span_line in highlight_code(&clean_code, lang, code_base) {
                        let (wrapped, next) = wrap_code_line(&span_line, options.width, cursor);
                        cursor = next + 1;
                        out.extend(wrapped);
                    }
                }
            }
            Block::Quote(lines) => {
                let mark = if options.ascii { "> " } else { "│ " };
                let mut quote_style = base_style.with_dim();
                if quote_style.role == SpanRole::Agent {
                    quote_style.role = SpanRole::TextDim;
                }
                let prefix = [TranscriptSpan::new(mark, quote_style)];
                let segments = join_paragraph_lines(&lines);
                for segment in segments {
                    let spans = parse_inline(&segment, quote_style, options.display());
                    let (rows, next) = wrap_words_prefixed(
                        &spans,
                        options.width,
                        &prefix,
                        &prefix,
                        RowBg::None,
                        cursor,
                        false,
                    );
                    cursor = next + 1;
                    out.extend(rows);
                }
            }
            Block::List(items) => {
                let mut ordered_counters: Vec<Option<u64>> = Vec::new();
                for item in items {
                    if item.blank_before
                        && !out.is_empty()
                        && !out
                            .last()
                            .is_some_and(|r| r.spans.is_empty() && r.bg == RowBg::None)
                    {
                        out.push(TranscriptRow::from_spans(Vec::new(), RowBg::None, cursor));
                    }
                    let indent = "  ".repeat(item.level);
                    let marker = match item.kind {
                        ListKind::Unordered => {
                            ordered_counters.truncate(item.level + 1);
                            if ordered_counters.len() <= item.level {
                                ordered_counters.resize(item.level + 1, None);
                            }
                            ordered_counters[item.level] = None;
                            if options.ascii {
                                format!("{indent}- ")
                            } else {
                                format!("{indent}• ")
                            }
                        }
                        ListKind::Task(checked) => {
                            ordered_counters.truncate(item.level + 1);
                            if ordered_counters.len() <= item.level {
                                ordered_counters.resize(item.level + 1, None);
                            }
                            ordered_counters[item.level] = None;
                            if checked {
                                format!("{indent}[x] ")
                            } else {
                                format!("{indent}[ ] ")
                            }
                        }
                        ListKind::Ordered(start_num) => {
                            ordered_counters.truncate(item.level + 1);
                            if ordered_counters.len() <= item.level {
                                ordered_counters.resize(item.level + 1, None);
                            }
                            let num = match ordered_counters[item.level] {
                                Some(n) => {
                                    ordered_counters[item.level] = Some(n + 1);
                                    n
                                }
                                None => {
                                    ordered_counters[item.level] = Some(start_num + 1);
                                    start_num
                                }
                            };
                            format!("{indent}{num}. ")
                        }
                    };
                    let rest_indent = " ".repeat(marker.len());
                    let first_prefix = [TranscriptSpan::new(marker, base_style)];
                    let rest_prefix = [TranscriptSpan::new(rest_indent, base_style)];

                    let segments = join_paragraph_lines(&item.lines);
                    for (seg_idx, segment) in segments.into_iter().enumerate() {
                        let spans = parse_inline(&segment, base_style, options.display());
                        let fp: &[TranscriptSpan] = if seg_idx == 0 {
                            &first_prefix
                        } else {
                            &rest_prefix
                        };
                        let (rows, next) = wrap_words_prefixed(
                            &spans,
                            options.width,
                            fp,
                            &rest_prefix,
                            RowBg::None,
                            cursor,
                            false,
                        );
                        cursor = next + 1;
                        out.extend(rows);
                    }
                }
            }
            Block::Table { headers, rows } => {
                let display = options.display();
                let parsed_headers: Vec<Vec<TranscriptSpan>> = headers
                    .into_iter()
                    .map(|cell| parse_inline(&cell, base_style, display))
                    .collect();
                let parsed_rows: Vec<Vec<Vec<TranscriptSpan>>> = rows
                    .into_iter()
                    .map(|row| {
                        row.into_iter()
                            .map(|cell| parse_inline(&cell, base_style, display))
                            .collect()
                    })
                    .collect();
                let (table_rows, next) = render_table(parsed_headers, parsed_rows, options, cursor);
                cursor = next;
                out.extend(table_rows);
            }
            Block::Paragraph(lines) => {
                let segments = join_paragraph_lines(&lines);
                for segment in segments {
                    let spans = parse_inline(&segment, base_style, options.display());
                    let (rows, next) = wrap_words(&spans, options.width, RowBg::None, cursor);
                    cursor = next + 1;
                    out.extend(rows);
                }
            }
        }
    }

    if out.is_empty() && !normalized.is_empty() {
        out.push(TranscriptRow::from_spans(
            Vec::new(),
            RowBg::None,
            base_offset,
        ));
    }

    (out, cursor)
}

/// One block of a Markdown text as plain lines, for the screen reader mode.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlainBlock {
    pub lines: Vec<String>,
    /// More text came after the block: an empty line or the start of a
    /// different block. A block that is not closed can still grow.
    pub closed: bool,
}

/// The blocks of Markdown `raw` as plain text, with the forms of the plain
/// text table of the capability `accessibility`. An empty line and a rule
/// give no block.
pub(crate) fn plain_blocks(raw: &str, display: DisplayOptions) -> Vec<PlainBlock> {
    let normalized = normalize_cr(raw);
    let plain = |text: &str| -> String {
        parse_inline(text, SpanStyle::default(), display)
            .into_iter()
            .map(|span| span.text)
            .collect()
    };
    let parsed = parse_blocks(&normalized);
    let count = parsed.len();
    let mut out = Vec::new();
    for (index, block) in parsed.into_iter().enumerate() {
        let lines = match block {
            Block::BlankGap | Block::HorizontalRule => Vec::new(),
            Block::Heading(text) => vec![plain(&text)],
            Block::Code { code, .. } => {
                let mut lines = vec!["code:".to_owned()];
                if let Some(code) = code {
                    let clean = clean_multiline_with(&code, TextPlace::Plain, display);
                    lines.extend(clean.split('\n').map(str::to_owned));
                }
                lines.push("end code".to_owned());
                lines
            }
            Block::Quote(lines) => join_paragraph_lines(&lines)
                .iter()
                .map(|segment| format!("Quote: {}", plain(segment)))
                .collect(),
            Block::List(items) => plain_list(&items, &plain),
            Block::Table { headers, rows } => std::iter::once(headers)
                .chain(rows)
                .map(|cells| {
                    cells
                        .iter()
                        .map(|cell| plain(cell))
                        .collect::<Vec<_>>()
                        .join(" | ")
                })
                .collect(),
            Block::Paragraph(lines) => join_paragraph_lines(&lines)
                .iter()
                .map(|segment| plain(segment))
                .collect(),
        };
        let closed = index + 1 < count;
        if lines.is_empty() {
            // An empty line closes the block before it.
            if let Some(last) = out.last_mut() {
                let last: &mut PlainBlock = last;
                last.closed = true;
            }
            continue;
        }
        out.push(PlainBlock { lines, closed });
    }
    out
}

/// The lines of a list: `- ` and the text, or the number of a numbered item.
fn plain_list(items: &[ListItem], plain: &dyn Fn(&str) -> String) -> Vec<String> {
    let mut out = Vec::new();
    let mut counters: Vec<Option<u64>> = Vec::new();
    for item in items {
        counters.resize(item.level + 1, None);
        let indent = "  ".repeat(item.level);
        let marker = match item.kind {
            ListKind::Unordered => {
                counters[item.level] = None;
                "- ".to_owned()
            }
            ListKind::Task(checked) => {
                counters[item.level] = None;
                if checked { "- [x] " } else { "- [ ] " }.to_owned()
            }
            ListKind::Ordered(start) => {
                let number = counters[item.level].unwrap_or(start);
                counters[item.level] = Some(number + 1);
                format!("{number}. ")
            }
        };
        for (index, segment) in join_paragraph_lines(&item.lines).iter().enumerate() {
            if index == 0 {
                out.push(format!("{indent}{marker}{}", plain(segment)));
            } else {
                out.push(format!("{indent}{}", plain(segment)));
            }
        }
    }
    out
}

fn normalize_cr(text: &str) -> String {
    if !text.contains('\r') {
        return text.to_owned();
    }
    text.chars().filter(|&c| c != '\r').collect()
}

enum Block {
    BlankGap,
    Heading(String),
    HorizontalRule,
    Code {
        label: Option<String>,
        /// `None` when only the opening fence line has arrived with no newline yet.
        code: Option<String>,
    },
    Quote(Vec<String>),
    List(Vec<ListItem>),
    Table {
        headers: Vec<String>,
        rows: Vec<Vec<String>>,
    },
    Paragraph(Vec<String>),
}

#[derive(Clone, Copy)]
enum ListKind {
    Unordered,
    Ordered(u64),
    Task(bool),
}

struct ListItem {
    level: usize,
    kind: ListKind,
    lines: Vec<String>,
    blank_before: bool,
}

fn parse_blocks(text: &str) -> Vec<Block> {
    if text.is_empty() {
        return Vec::new();
    }
    let raw_lines: Vec<&str> = text.split('\n').collect();
    let has_trailing_newline = text.ends_with('\n');
    let mut blocks = Vec::new();
    let mut i = 0;

    while i < raw_lines.len() {
        let line = raw_lines[i];

        // Blank line.
        if line.trim().is_empty() {
            // Skip trailing empty element produced by a final `\n`.
            if i + 1 == raw_lines.len() && has_trailing_newline {
                break;
            }
            blocks.push(Block::BlankGap);
            while i < raw_lines.len() && raw_lines[i].trim().is_empty() {
                i += 1;
            }
            continue;
        }

        // Fenced code block (` ``` ` or `~~~`, up to 3 leading spaces).
        if let Some((fence_char, fence_len, label)) = parse_fence_open(line) {
            i += 1;
            if i >= raw_lines.len() {
                blocks.push(Block::Code { label, code: None });
                break;
            }
            let mut code_lines = Vec::new();
            let mut closed = false;
            while i < raw_lines.len() {
                if is_fence_close(raw_lines[i], fence_char, fence_len) {
                    closed = true;
                    i += 1;
                    break;
                }
                code_lines.push(raw_lines[i]);
                i += 1;
            }
            if !closed && has_trailing_newline && code_lines.last() == Some(&"") {
                code_lines.pop();
            }
            let code = if code_lines.is_empty() && !closed {
                None
            } else {
                Some(code_lines.join("\n"))
            };
            blocks.push(Block::Code { label, code });
            continue;
        }

        // Indented code block (4+ spaces or leading tab at top level).
        if let Some(stripped) = strip_four_space_indent(line) {
            let mut code_lines = vec![stripped];
            i += 1;
            while i < raw_lines.len() {
                if let Some(s) = strip_four_space_indent(raw_lines[i]) {
                    code_lines.push(s);
                    i += 1;
                } else if raw_lines[i].trim().is_empty() {
                    // Look ahead to see if another indented line follows.
                    let mut j = i + 1;
                    while j < raw_lines.len() && raw_lines[j].trim().is_empty() {
                        j += 1;
                    }
                    if j < raw_lines.len() && strip_four_space_indent(raw_lines[j]).is_some() {
                        while i < j {
                            code_lines.push(String::new());
                            i += 1;
                        }
                    } else {
                        break;
                    }
                } else {
                    break;
                }
            }
            blocks.push(Block::Code {
                label: None,
                code: Some(code_lines.join("\n")),
            });
            continue;
        }

        // Horizontal rule (`---`, `***`, `___`).
        if is_horizontal_rule(line) {
            blocks.push(Block::HorizontalRule);
            i += 1;
            continue;
        }

        // ATX Heading (`#` to `######`).
        if let Some(heading) = parse_heading(line) {
            blocks.push(Block::Heading(heading));
            i += 1;
            continue;
        }

        // Block quote (`> ...`).
        if let Some(first_q) = parse_blockquote_line(line) {
            let mut q_lines = vec![first_q];
            i += 1;
            while i < raw_lines.len() {
                if let Some(q) = parse_blockquote_line(raw_lines[i]) {
                    q_lines.push(q);
                    i += 1;
                } else {
                    break;
                }
            }
            blocks.push(Block::Quote(q_lines));
            continue;
        }

        // List item (unordered, ordered, task).
        if let Some((level, kind, rest)) = parse_list_item(line, false) {
            let mut items = vec![ListItem {
                level,
                kind,
                lines: vec![rest],
                blank_before: false,
            }];
            i += 1;
            while i < raw_lines.len() {
                if raw_lines[i].trim().is_empty() {
                    let mut j = i + 1;
                    while j < raw_lines.len() && raw_lines[j].trim().is_empty() {
                        j += 1;
                    }
                    if j < raw_lines.len()
                        && let Some((nl, nk, nr)) = parse_list_item(raw_lines[j], true)
                    {
                        items.push(ListItem {
                            level: nl,
                            kind: nk,
                            lines: vec![nr],
                            blank_before: true,
                        });
                        i = j + 1;
                        continue;
                    }
                    break;
                }
                if is_horizontal_rule(raw_lines[i]) || parse_fence_open(raw_lines[i]).is_some() {
                    break;
                }
                if let Some((nl, nk, nr)) = parse_list_item(raw_lines[i], true) {
                    items.push(ListItem {
                        level: nl,
                        kind: nk,
                        lines: vec![nr],
                        blank_before: false,
                    });
                    i += 1;
                } else if leading_indent_cols(raw_lines[i]) >= 2 {
                    if let Some(last) = items.last_mut() {
                        last.lines.push(raw_lines[i].trim_start().to_owned());
                    }
                    i += 1;
                } else {
                    break;
                }
            }
            blocks.push(Block::List(items));
            continue;
        }

        // GFM pipe table: header row with `|` followed by delimiter row with `|`.
        if i + 1 < raw_lines.len() && is_table_header_and_delimiter(raw_lines[i], raw_lines[i + 1])
        {
            let headers = split_table_cells(raw_lines[i]);
            i += 2;
            let mut rows = Vec::new();
            while i < raw_lines.len() {
                let row_line = raw_lines[i];
                if row_line.trim().is_empty()
                    || !contains_unescaped_pipe(row_line)
                    || parse_fence_open(row_line).is_some()
                {
                    break;
                }
                rows.push(split_table_cells(row_line));
                i += 1;
            }
            blocks.push(Block::Table { headers, rows });
            continue;
        }

        // Paragraph: collect lines until blank line or block starter.
        let mut p_lines = vec![line.to_owned()];
        i += 1;
        while i < raw_lines.len() {
            let next = raw_lines[i];
            if next.trim().is_empty()
                || parse_fence_open(next).is_some()
                || is_horizontal_rule(next)
                || parse_heading(next).is_some()
                || parse_blockquote_line(next).is_some()
                || parse_list_item(next, false).is_some()
                || (i + 1 < raw_lines.len()
                    && is_table_header_and_delimiter(next, raw_lines[i + 1]))
            {
                break;
            }
            p_lines.push(next.to_owned());
            i += 1;
        }
        blocks.push(Block::Paragraph(p_lines));
    }

    blocks
}

/// The code blocks of Markdown `text`, as the display reads them: the label and the code
/// of each fenced block and each indented block.
pub(super) fn code_blocks_of(text: &str) -> Vec<(String, String)> {
    parse_blocks(text)
        .into_iter()
        .filter_map(|block| match block {
            Block::Code { label, code } => Some((
                label
                    .unwrap_or_default()
                    .split_whitespace()
                    .next()
                    .unwrap_or_default()
                    .to_owned(),
                code.unwrap_or_default(),
            )),
            _ => None,
        })
        .collect()
}

fn leading_indent_cols(line: &str) -> usize {
    let mut cols = 0;
    for c in line.chars() {
        match c {
            ' ' => cols += 1,
            '\t' => cols += 8 - (cols % 8),
            _ => break,
        }
    }
    cols
}

fn strip_four_space_indent(line: &str) -> Option<String> {
    let mut cols: usize = 0;
    for (byte_idx, c) in line.char_indices() {
        match c {
            ' ' => {
                cols += 1;
                if cols == 4 {
                    return Some(line[byte_idx + 1..].to_owned());
                }
            }
            '\t' => {
                let tab_cols = 8 - (cols % 8);
                cols += tab_cols;
                let extra = cols.saturating_sub(4);
                return Some(format!("{}{}", " ".repeat(extra), &line[byte_idx + 1..]));
            }
            _ => return None,
        }
    }
    None
}

fn parse_fence_open(line: &str) -> Option<(char, usize, Option<String>)> {
    if leading_indent_cols(line) >= 4 {
        return None;
    }
    let trimmed = line.trim_start_matches(' ');
    let first = trimmed.chars().next()?;
    if first != '`' && first != '~' {
        return None;
    }
    let fence_len = trimmed.chars().take_while(|&c| c == first).count();
    if fence_len < 3 {
        return None;
    }
    let info = trimmed[fence_len..].trim();
    if first == '`' && info.contains('`') {
        return None;
    }
    let label = info
        .split_whitespace()
        .next()
        .filter(|s| !s.is_empty())
        .map(str::to_owned);
    Some((first, fence_len, label))
}

fn is_fence_close(line: &str, fence_char: char, min_len: usize) -> bool {
    if leading_indent_cols(line) >= 4 {
        return false;
    }
    let trimmed = line.trim_start_matches(' ').trim_end();
    let count = trimmed.chars().take_while(|&c| c == fence_char).count();
    count >= min_len && count == trimmed.len()
}

fn is_horizontal_rule(line: &str) -> bool {
    if leading_indent_cols(line) >= 4 {
        return false;
    }
    let trimmed = line.trim();
    let Some(first) = trimmed.chars().next() else {
        return false;
    };
    if !matches!(first, '-' | '*' | '_') {
        return false;
    }
    let mut count = 0;
    for c in trimmed.chars() {
        if c == first {
            count += 1;
        } else if c != ' ' && c != '\t' {
            return false;
        }
    }
    count >= 3
}

fn parse_heading(line: &str) -> Option<String> {
    if leading_indent_cols(line) >= 4 {
        return None;
    }
    let trimmed = line.trim_start_matches(' ');
    let hashes = trimmed.chars().take_while(|&c| c == '#').count();
    if !(1..=6).contains(&hashes) {
        return None;
    }
    let rest = &trimmed[hashes..];
    if !rest.is_empty() && !rest.starts_with([' ', '\t']) {
        return None;
    }
    let content = rest.trim();
    // Strip optional closing ` ###` sequence preceded by space.
    let stripped = strip_closing_hashes(content);
    Some(stripped.to_owned())
}

fn strip_closing_hashes(content: &str) -> &str {
    let without = content.trim_end_matches('#');
    if without.len() < content.len() && (without.is_empty() || without.ends_with([' ', '\t'])) {
        without.trim_end()
    } else {
        content
    }
}

fn parse_blockquote_line(line: &str) -> Option<String> {
    if leading_indent_cols(line) >= 4 {
        return None;
    }
    let trimmed = line.trim_start_matches(' ');
    let after = trimmed.strip_prefix('>')?;
    let after = after.strip_prefix(' ').unwrap_or(after);
    Some(after.to_owned())
}

fn parse_list_item(line: &str, inside_list: bool) -> Option<(usize, ListKind, String)> {
    let indent = leading_indent_cols(line);
    if !inside_list && indent >= 4 {
        return None;
    }
    let level = indent / 2;
    let trimmed = line.trim_start_matches([' ', '\t']);

    // Unordered (`- `, `* `, `+ `) and Task list (`- [ ] `, `- [x] `).
    for bullet in ["- ", "* ", "+ "] {
        if let Some(after) = trimmed.strip_prefix(bullet) {
            if let Some(task_rest) = after.strip_prefix("[ ] ") {
                return Some((level, ListKind::Task(false), task_rest.to_owned()));
            }
            if let Some(task_rest) = after
                .strip_prefix("[x] ")
                .or_else(|| after.strip_prefix("[X] "))
            {
                return Some((level, ListKind::Task(true), task_rest.to_owned()));
            }
            if after == "[ ]" {
                return Some((level, ListKind::Task(false), String::new()));
            }
            if after == "[x]" || after == "[X]" {
                return Some((level, ListKind::Task(true), String::new()));
            }
            return Some((level, ListKind::Unordered, after.to_owned()));
        }
    }

    // Ordered (`3. a` or `3) a`, up to 9 digits).
    let digits = trimmed.chars().take_while(|c| c.is_ascii_digit()).count();
    if (1..=9).contains(&digits) {
        let after_digits = &trimmed[digits..];
        if let Some(after_punct) = after_digits
            .strip_prefix(". ")
            .or_else(|| after_digits.strip_prefix(") "))
        {
            let num = trimmed[..digits].parse::<u64>().ok()?;
            return Some((level, ListKind::Ordered(num), after_punct.to_owned()));
        }
    }

    None
}

fn contains_unescaped_pipe(line: &str) -> bool {
    let bytes = line.as_bytes();
    let mut i = 0;
    let mut in_code = false;
    while i < bytes.len() {
        match bytes[i] {
            b'\\' => i += 2,
            b'`' => {
                in_code = !in_code;
                i += 1;
            }
            b'|' if !in_code => return true,
            _ => i += 1,
        }
    }
    false
}

fn split_table_cells(line: &str) -> Vec<String> {
    let trimmed = line.trim();
    let mut cells = Vec::new();
    let mut cur = String::new();
    let chars: Vec<char> = trimmed.chars().collect();
    let mut i = 0;
    let mut in_code = false;

    // Strip leading outer `|`.
    if chars.first() == Some(&'|') {
        i = 1;
    }

    while i < chars.len() {
        if chars[i] == '\\' && i + 1 < chars.len() && chars[i + 1] == '|' && !in_code {
            cur.push('|');
            i += 2;
            continue;
        }
        if chars[i] == '`' {
            in_code = !in_code;
            cur.push('`');
            i += 1;
            continue;
        }
        if chars[i] == '|' && !in_code {
            // Trailing outer `|`.
            if i + 1 == chars.len() {
                break;
            }
            cells.push(cur.trim().to_owned());
            cur.clear();
            i += 1;
            continue;
        }
        cur.push(chars[i]);
        i += 1;
    }
    cells.push(cur.trim().to_owned());
    cells
}

fn is_table_header_and_delimiter(header: &str, delimiter: &str) -> bool {
    if !contains_unescaped_pipe(header) || !contains_unescaped_pipe(delimiter) {
        return false;
    }
    let delim_cells = split_table_cells(delimiter);
    if delim_cells.is_empty() {
        return false;
    }
    delim_cells.iter().all(|cell| {
        let s = cell.trim();
        let s = s.strip_prefix(':').unwrap_or(s);
        let s = s.strip_suffix(':').unwrap_or(s);
        !s.is_empty() && s.chars().all(|c| c == '-')
    })
}

/// Join lines of a paragraph into hard-break segments:
/// - Two or more trailing spaces OR a trailing unescaped `\` produces a new segment (hard break).
/// - A normal single line break joins with one space (`' '`) (soft break).
fn join_paragraph_lines(lines: &[String]) -> Vec<String> {
    if lines.is_empty() {
        return Vec::new();
    }
    let mut segments = Vec::new();
    let mut current = String::new();

    for (idx, line) in lines.iter().enumerate() {
        let is_last = idx + 1 == lines.len();
        if is_last {
            if !current.is_empty() {
                current.push(' ');
            }
            current.push_str(line.trim_start());
            segments.push(std::mem::take(&mut current));
            break;
        }

        let part = if !current.is_empty() {
            line.trim_start()
        } else {
            line.as_str()
        };

        if let Some(stripped) = strip_hard_break_backslash(part) {
            if !current.is_empty() {
                current.push(' ');
            }
            current.push_str(stripped);
            segments.push(std::mem::take(&mut current));
        } else if part.ends_with("  ") {
            if !current.is_empty() {
                current.push(' ');
            }
            current.push_str(part.trim_end_matches(' '));
            segments.push(std::mem::take(&mut current));
        } else {
            if !current.is_empty() {
                current.push(' ');
            }
            current.push_str(part.trim_end());
        }
    }

    if !current.is_empty() {
        segments.push(current);
    }
    segments
}

fn strip_hard_break_backslash(line: &str) -> Option<&str> {
    if !line.ends_with('\\') {
        return None;
    }
    let backslashes = line.chars().rev().take_while(|&c| c == '\\').count();
    // An odd number of trailing backslashes means the final `\` is unescaped.
    if backslashes % 2 == 1 {
        Some(&line[..line.len() - 1])
    } else {
        None
    }
}

/// Parse inline Markdown constructs (bold, italic, strike, inline code, links,
/// images, autolinks, raw HTML, escapes), closing open constructs at EOF.
pub(crate) fn parse_inline(
    text: &str,
    base: SpanStyle,
    display: DisplayOptions,
) -> Vec<TranscriptSpan> {
    let mut out = Vec::new();
    let mut cur_text = String::new();
    let mut style = base;

    let mut bold_star = false;
    let mut bold_under = false;
    let mut italic_star = false;
    let mut italic_under = false;
    let mut strike = false;

    let flush = |out: &mut Vec<TranscriptSpan>, cur_text: &mut String, style: SpanStyle| {
        if cur_text.is_empty() {
            return;
        }
        let cleaned = clean_single_line_with(cur_text, TextPlace::Plain, display);
        cur_text.clear();
        if cleaned.is_empty() {
            return;
        }
        if let Some(last) = out.last_mut()
            && last.style == style
        {
            last.text.push_str(&cleaned);
        } else {
            out.push(TranscriptSpan::new(cleaned, style));
        }
    };

    let sync_style = |base: SpanStyle,
                      bold_star: bool,
                      bold_under: bool,
                      italic_star: bool,
                      italic_under: bool,
                      strike: bool| {
        let mut s = base;
        s.bold = base.bold || bold_star || bold_under;
        s.italic = base.italic || italic_star || italic_under;
        s.strike = base.strike || strike;
        s
    };

    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;

    while i < chars.len() {
        // Backslash escape before ASCII punctuation.
        if chars[i] == '\\' && i + 1 < chars.len() && chars[i + 1].is_ascii_punctuation() {
            cur_text.push(chars[i + 1]);
            i += 2;
            continue;
        }

        // Inline code span (`` ` `` or multi-backtick). Open code span at EOF closes at EOF.
        if chars[i] == '`' {
            flush(&mut out, &mut cur_text, style);
            let ticks = chars[i..].iter().take_while(|&&c| c == '`').count();
            i += ticks;
            let content_start = i;
            let mut content_end = chars.len();
            let mut next_i = chars.len();
            let mut j = i;
            while j < chars.len() {
                if chars[j] == '`' {
                    let run = chars[j..].iter().take_while(|&&c| c == '`').count();
                    if run == ticks {
                        content_end = j;
                        next_i = j + run;
                        break;
                    }
                    j += run;
                } else {
                    j += 1;
                }
            }
            let raw_code: String = chars[content_start..content_end].iter().collect();
            // CommonMark strips one leading and one trailing space when non-space exists.
            let stripped = if raw_code.len() >= 2
                && raw_code.starts_with(' ')
                && raw_code.ends_with(' ')
                && raw_code.chars().any(|c| c != ' ')
            {
                &raw_code[1..raw_code.len() - 1]
            } else {
                raw_code.as_str()
            };
            let cleaned = clean_single_line_with(stripped, TextPlace::Plain, display);
            if !cleaned.is_empty() {
                let mut code_style = style;
                code_style.code_bg = true;
                out.push(TranscriptSpan::new(cleaned, code_style));
            }
            i = next_i;
            continue;
        }

        // Image `![alt](target)` or Link `[label](target)`.
        if chars[i] == '!'
            && i + 1 < chars.len()
            && chars[i + 1] == '['
            && let Some((alt, target, next_pos)) = parse_bracket_link(&chars, i + 1)
        {
            flush(&mut out, &mut cur_text, style);
            emit_link(&mut out, &alt, &target, style, display);
            i = next_pos;
            continue;
        }
        if chars[i] == '['
            && let Some((label, target, next_pos)) = parse_bracket_link(&chars, i)
        {
            flush(&mut out, &mut cur_text, style);
            emit_link(&mut out, &label, &target, style, display);
            i = next_pos;
            continue;
        }

        // Autolink `<https://...>` vs Raw HTML `<tag...>`.
        if chars[i] == '<'
            && let Some(close_offset) = chars[i + 1..].iter().position(|&c| c == '>')
        {
            let close = i + 1 + close_offset;
            let inner: String = chars[i + 1..close].iter().collect();
            if is_autolink(&inner) {
                flush(&mut out, &mut cur_text, style);
                emit_link(&mut out, &inner, &inner, style, display);
                i = close + 1;
                continue;
            }
            if looks_like_html_tag(&inner) {
                let raw_tag: String = chars[i..=close].iter().collect();
                cur_text.push_str(&raw_tag);
                i = close + 1;
                continue;
            }
        }

        // Strikethrough `~~` (exact pair; single `~` stays literal for e.g. `H~2~O`).
        if chars[i] == '~' && i + 1 < chars.len() && chars[i + 1] == '~' {
            let tilde_run = chars[i..].iter().take_while(|&&c| c == '~').count();
            if tilde_run == 2 {
                let prev_non_space = i > 0 && !chars[i - 1].is_whitespace();
                let next_non_space = i + 2 < chars.len() && !chars[i + 2].is_whitespace();
                if (strike && prev_non_space) || (!strike && next_non_space) {
                    flush(&mut out, &mut cur_text, style);
                    strike = !strike;
                    style = sync_style(
                        base,
                        bold_star,
                        bold_under,
                        italic_star,
                        italic_under,
                        strike,
                    );
                    i += 2;
                    continue;
                }
            }
            for _ in 0..tilde_run {
                cur_text.push('~');
            }
            i += tilde_run;
            continue;
        }

        // Asterisk emphasis `**` and `*`.
        if chars[i] == '*' {
            let run = chars[i..].iter().take_while(|&&c| c == '*').count();
            let prev_non_space = i > 0 && !chars[i - 1].is_whitespace();
            let next_non_space = i + run < chars.len() && !chars[i + run].is_whitespace();

            if run >= 2 && ((bold_star && prev_non_space) || (!bold_star && next_non_space)) {
                flush(&mut out, &mut cur_text, style);
                bold_star = !bold_star;
                style = sync_style(
                    base,
                    bold_star,
                    bold_under,
                    italic_star,
                    italic_under,
                    strike,
                );
                i += 2;
                continue;
            }
            if run == 1 && ((italic_star && prev_non_space) || (!italic_star && next_non_space)) {
                flush(&mut out, &mut cur_text, style);
                italic_star = !italic_star;
                style = sync_style(
                    base,
                    bold_star,
                    bold_under,
                    italic_star,
                    italic_under,
                    strike,
                );
                i += 1;
                continue;
            }
            for _ in 0..run {
                cur_text.push('*');
            }
            i += run;
            continue;
        }

        // Underscore emphasis `__` and `_` (respecting intraword rule).
        if chars[i] == '_' {
            let run = chars[i..].iter().take_while(|&&c| c == '_').count();
            let prev_alnum = i > 0 && chars[i - 1].is_alphanumeric();
            let next_alnum = i + run < chars.len() && chars[i + run].is_alphanumeric();
            let prev_non_space = i > 0 && !chars[i - 1].is_whitespace();
            let next_non_space = i + run < chars.len() && !chars[i + run].is_whitespace();
            let can_open = !prev_alnum && next_non_space;
            let can_close = prev_non_space && !next_alnum;

            if run >= 2 && ((bold_under && can_close) || (!bold_under && can_open)) {
                flush(&mut out, &mut cur_text, style);
                bold_under = !bold_under;
                style = sync_style(
                    base,
                    bold_star,
                    bold_under,
                    italic_star,
                    italic_under,
                    strike,
                );
                i += 2;
                continue;
            }
            if run == 1 && ((italic_under && can_close) || (!italic_under && can_open)) {
                flush(&mut out, &mut cur_text, style);
                italic_under = !italic_under;
                style = sync_style(
                    base,
                    bold_star,
                    bold_under,
                    italic_star,
                    italic_under,
                    strike,
                );
                i += 1;
                continue;
            }
            for _ in 0..run {
                cur_text.push('_');
            }
            i += run;
            continue;
        }

        cur_text.push(chars[i]);
        i += 1;
    }

    flush(&mut out, &mut cur_text, style);
    out
}

fn emit_link(
    out: &mut Vec<TranscriptSpan>,
    label: &str,
    raw_target: &str,
    current_style: SpanStyle,
    display: DisplayOptions,
) {
    let clean_text = clean_single_line_with(label, TextPlace::Plain, display);
    let clean_target = clean_single_line_with(raw_target, TextPlace::Url, display);
    let shown = if clean_text.is_empty() || clean_text == clean_target {
        clean_target
    } else {
        format!("{clean_text} ({clean_target})")
    };
    let mut link_style = current_style;
    if is_safe_hyperlink_target(raw_target) || raw_target.contains("://") {
        link_style.role = SpanRole::Link;
        link_style.underline = true;
    }
    if is_safe_hyperlink_target(raw_target) {
        link_style.link = Some(LinkId::of(raw_target));
    }
    out.push(TranscriptSpan::new(shown, link_style));
}

fn parse_bracket_link(chars: &[char], bracket_idx: usize) -> Option<(String, String, usize)> {
    debug_assert_eq!(chars[bracket_idx], '[');
    let mut depth = 1usize;
    let mut i = bracket_idx + 1;
    while i < chars.len() {
        if chars[i] == '\\' && i + 1 < chars.len() {
            i += 2;
            continue;
        }
        if chars[i] == '[' {
            depth += 1;
        } else if chars[i] == ']' {
            depth -= 1;
            if depth == 0 {
                break;
            }
        }
        i += 1;
    }
    if depth != 0 || i + 1 >= chars.len() || chars[i + 1] != '(' {
        return None;
    }
    let label: String = chars[bracket_idx + 1..i].iter().collect();
    let target_start = i + 2;
    let mut j = target_start;
    let mut paren_depth = 1usize;
    while j < chars.len() {
        if chars[j] == '\\' && j + 1 < chars.len() {
            j += 2;
            continue;
        }
        if chars[j] == '(' {
            paren_depth += 1;
        } else if chars[j] == ')' {
            paren_depth -= 1;
            if paren_depth == 0 {
                break;
            }
        }
        j += 1;
    }
    // Note: if `paren_depth > 0` at EOF, treat open link construct as closed at EOF!
    let raw_inside: String = chars[target_start..j].iter().collect();
    let trimmed = raw_inside.trim();
    // Strip optional title `"..."` after whitespace.
    let target = match trimmed.find(char::is_whitespace) {
        Some(ws) => &trimmed[..ws],
        None => trimmed,
    };
    let target = target
        .strip_prefix('<')
        .and_then(|s| s.strip_suffix('>'))
        .unwrap_or(target);
    let next_pos = if j < chars.len() { j + 1 } else { chars.len() };
    Some((label, target.to_owned(), next_pos))
}

fn is_autolink(inner: &str) -> bool {
    if inner.is_empty() || inner.chars().any(char::is_whitespace) {
        return false;
    }
    let Some((scheme, rest)) = inner.split_once("://") else {
        return false;
    };
    !rest.is_empty()
        && scheme
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
}

fn looks_like_html_tag(inner: &str) -> bool {
    let s = inner.strip_prefix('/').unwrap_or(inner);
    if let Some(first) = s.chars().next() {
        first.is_ascii_alphabetic() || first == '!' || first == '?'
    } else {
        false
    }
}
