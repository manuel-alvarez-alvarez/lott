//! View models, option helpers and inline Markdown parsing for the
//! `session-config` capability.

use std::collections::BTreeMap;

use crate::agent::{OptionValue, safe_text};
use crate::model::{ConfigOption, ConfigValue, Session};
use crate::safety::{
    DisplayOptions, TextPlace, clean_single_line_with, format_link, format_markdown_image,
};

/// Inline text style for one span of an option or value description.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct InlineStyle {
    pub bold: bool,
    pub italic: bool,
    pub code: bool,
    pub strikethrough: bool,
}

/// One styled run of an inline Markdown description.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InlineSpan {
    pub text: String,
    pub style: InlineStyle,
}

/// One row of the `session.config` overlay.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConfigListRow {
    pub id: String,
    pub name: String,
    pub value_name: String,
    pub pending: bool,
    pub is_boolean: bool,
    pub description: Option<String>,
}

/// The `session.config` overlay state, read by `lott-tui`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConfigListView {
    pub filter: String,
    pub rows: Vec<ConfigListRow>,
    pub selected: usize,
    /// `true` in a child view: `list.accept` and `Space` change nothing.
    pub read_only: bool,
    /// Whether the session has at least one supported option before filtering.
    pub has_any_option: bool,
}

impl ConfigListView {
    /// The empty-state text shown when `rows` is empty, if any.
    pub fn empty_message(&self) -> Option<&'static str> {
        if !self.rows.is_empty() {
            return None;
        }
        if !self.has_any_option {
            Some("The agent has no options")
        } else {
            Some("No match")
        }
    }
}

/// One row of a value picker overlay.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ValuePickerRow {
    /// A group heading row. The selection never stops on it.
    Heading(String),
    /// A selectable value row.
    Value {
        id: String,
        name: String,
        /// The current thought level name, shown after ` · ` on the current
        /// model row in the model picker.
        thought_level: Option<String>,
        description: Option<String>,
        is_current: bool,
        is_selected: bool,
    },
}

/// A value picker overlay state, read by `lott-tui`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ValuePickerView {
    pub title: String,
    pub filter: String,
    pub rows: Vec<ValuePickerRow>,
    /// Index in `rows` of the selected value row, for scrolling.
    pub selected_row: Option<usize>,
}

/// One normalized choice of a select or boolean config option.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ChoiceItem {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    pub group_id: Option<String>,
    pub group_name: Option<String>,
    pub value: OptionValue,
}

/// The result of raising or lowering the thought level.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ThoughtStep {
    Set(OptionValue),
    AtHighest,
    AtLowest,
    Nothing,
}

/// The first supported option of `category` in `options`.
pub(crate) fn option_by_category<'a>(
    options: &'a [ConfigOption],
    category: &str,
) -> Option<&'a ConfigOption> {
    options
        .iter()
        .find(|option| option.is_supported() && option.category.as_deref() == Some(category))
}

/// The current value of `option`, or `None` for an unknown option type.
pub(crate) fn current_value(option: &ConfigOption) -> Option<OptionValue> {
    match &option.value {
        ConfigValue::Select { current, .. } => Some(OptionValue::Select(current.clone())),
        ConfigValue::Boolean(on) => Some(OptionValue::Boolean(*on)),
        ConfigValue::Unknown { .. } => None,
    }
}

/// The effective value of `option`: `pending` when present and of matching
/// type, otherwise the current value of `option`.
pub(crate) fn effective_value(
    option: &ConfigOption,
    pending: Option<&OptionValue>,
) -> Option<OptionValue> {
    if let Some(pending) = pending {
        match (&option.value, pending) {
            (ConfigValue::Select { .. }, OptionValue::Select(_))
            | (ConfigValue::Boolean(_), OptionValue::Boolean(_)) => return Some(pending.clone()),
            _ => {}
        }
    }
    current_value(option)
}

/// The normalized choices of `option`, in the order of the agent.
pub(crate) fn choices(option: &ConfigOption) -> Vec<ChoiceItem> {
    match &option.value {
        ConfigValue::Select { values, .. } => values
            .iter()
            .map(|value| ChoiceItem {
                id: value.id.clone(),
                name: value.display_name().to_owned(),
                description: value.description.clone(),
                group_id: value.group.as_ref().map(|g| g.id.clone()),
                group_name: value.group.as_ref().map(|g| g.name.clone()),
                value: OptionValue::Select(value.id.clone()),
            })
            .collect(),
        ConfigValue::Boolean(_) => vec![
            ChoiceItem {
                id: "off".to_owned(),
                name: "off".to_owned(),
                description: None,
                group_id: None,
                group_name: None,
                value: OptionValue::Boolean(false),
            },
            ChoiceItem {
                id: "on".to_owned(),
                name: "on".to_owned(),
                description: None,
                group_id: None,
                group_name: None,
                value: OptionValue::Boolean(true),
            },
        ],
        ConfigValue::Unknown { .. } => Vec::new(),
    }
}

/// The safe display name of `value` for `option`.
pub(crate) fn value_display_name(option: &ConfigOption, value: &OptionValue) -> String {
    match (&option.value, value) {
        (ConfigValue::Select { values, .. }, OptionValue::Select(id)) => {
            let raw = values
                .iter()
                .find(|v| v.id == *id)
                .map_or(id.as_str(), |v| v.display_name());
            safe_text(raw)
        }
        (ConfigValue::Boolean(_), OptionValue::Boolean(on)) => {
            if *on { "on" } else { "off" }.to_owned()
        }
        _ => String::new(),
    }
}

/// The display name of the current value of `option`.
pub(crate) fn current_display_name(option: &ConfigOption) -> Option<String> {
    let value = current_value(option)?;
    Some(value_display_name(option, &value))
}

/// The text and pending flag of a footer option item (`mode`, `model`,
/// `thought_level`).
pub(crate) fn footer_option(
    session: &Session,
    category: &str,
    pending: Option<&OptionValue>,
) -> Option<(String, bool)> {
    let option = option_by_category(&session.config_options, category)?;
    let is_pending = pending.is_some_and(|p| {
        matches!(
            (&option.value, p),
            (ConfigValue::Select { .. }, OptionValue::Select(_))
                | (ConfigValue::Boolean(_), OptionValue::Boolean(_))
        )
    });
    let value = effective_value(option, pending)?;
    let text = match (&option.value, &value) {
        (ConfigValue::Select { .. }, OptionValue::Select(_)) => value_display_name(option, &value),
        (ConfigValue::Boolean(_), OptionValue::Boolean(on)) => {
            format!(
                "{}: {}",
                safe_text(&option.name),
                if *on { "on" } else { "off" }
            )
        }
        _ => return None,
    };
    Some((text, is_pending))
}

/// Find the first choice of `option` whose ID or name equals `arg`
/// (case-insensitive).
pub(crate) fn find_value_by_arg(option: &ConfigOption, arg: &str) -> Option<OptionValue> {
    let needle = arg.to_lowercase();
    choices(option)
        .into_iter()
        .find(|choice| choice.id.to_lowercase() == needle || choice.name.to_lowercase() == needle)
        .map(|choice| choice.value)
}

/// The next value for `session.mode_cycle`, starting from `effective`.
/// Returns `None` when the option has fewer than two values.
pub(crate) fn step_mode_cycle(
    option: &ConfigOption,
    effective: &OptionValue,
) -> Option<OptionValue> {
    let items = choices(option);
    if items.len() <= 1 {
        return None;
    }
    let next = match items.iter().position(|c| c.value == *effective) {
        Some(index) => (index + 1) % items.len(),
        // Unknown current value sets the first value.
        None => 0,
    };
    Some(items[next].value.clone())
}

/// The step for `session.thought_raise` (`raise == true`) or
/// `session.thought_lower` (`raise == false`), starting from `effective`.
pub(crate) fn step_thought(
    option: &ConfigOption,
    effective: &OptionValue,
    raise: bool,
) -> ThoughtStep {
    let items = choices(option);
    if items.is_empty() {
        return ThoughtStep::Nothing;
    }
    match items.iter().position(|c| c.value == *effective) {
        Some(index) if raise => {
            if index + 1 < items.len() {
                ThoughtStep::Set(items[index + 1].value.clone())
            } else {
                ThoughtStep::AtHighest
            }
        }
        Some(index) => {
            if index > 0 {
                ThoughtStep::Set(items[index - 1].value.clone())
            } else {
                ThoughtStep::AtLowest
            }
        }
        // Current value not in list: raise sets first value, lower sends nothing.
        None if raise => ThoughtStep::Set(items[0].value.clone()),
        None => ThoughtStep::Nothing,
    }
}

/// The entries of `session_defaults` in specification order: `mode`, `model`,
/// `thought_level`, then each other category in alphabetical order.
pub(crate) fn ordered_defaults(defaults: &BTreeMap<String, String>) -> Vec<(String, String)> {
    const PRIORITY: [&str; 3] = ["mode", "model", "thought_level"];
    let mut ordered = Vec::with_capacity(defaults.len());
    for key in PRIORITY {
        if let Some(value) = defaults.get(key) {
            ordered.push((key.to_owned(), value.clone()));
        }
    }
    for (key, value) in defaults {
        if !PRIORITY.contains(&key.as_str()) {
            ordered.push((key.clone(), value.clone()));
        }
    }
    ordered
}

/// Build the rows of the `session.config` overlay for `options` and `filter`.
pub(crate) fn config_list_rows<'a>(
    options: &'a [ConfigOption],
    filter: &str,
    pending_for: impl Fn(&str) -> Option<&'a OptionValue>,
) -> (Vec<ConfigListRow>, bool) {
    let query = filter.to_lowercase();
    let supported: Vec<&ConfigOption> = options.iter().filter(|o| o.is_supported()).collect();
    let has_any = !supported.is_empty();
    let rows = supported
        .into_iter()
        .filter(|option| {
            query.is_empty()
                || option.name.to_lowercase().contains(&query)
                || option.id.to_lowercase().contains(&query)
        })
        .filter_map(|option| {
            let pending = pending_for(&option.id);
            let effective = effective_value(option, pending)?;
            let is_pending = pending.is_some();
            Some(ConfigListRow {
                id: option.id.clone(),
                name: safe_text(&option.name),
                value_name: value_display_name(option, &effective),
                pending: is_pending,
                is_boolean: matches!(option.value, ConfigValue::Boolean(_)),
                description: option.description.clone().filter(|d| !d.trim().is_empty()),
            })
        })
        .collect();
    (rows, has_any)
}

/// The selectable choices of `option` matching `filter` by name or ID
/// (case-insensitive).
pub(crate) fn filtered_choices(option: &ConfigOption, filter: &str) -> Vec<ChoiceItem> {
    let query = filter.to_lowercase();
    choices(option)
        .into_iter()
        .filter(|choice| {
            query.is_empty()
                || choice.name.to_lowercase().contains(&query)
                || choice.id.to_lowercase().contains(&query)
        })
        .collect()
}

/// The index of the current value in `choices(option)`, or `0` if absent.
pub(crate) fn current_choice_index(option: &ConfigOption, effective: &OptionValue) -> usize {
    choices(option)
        .iter()
        .position(|choice| choice.value == *effective)
        .unwrap_or(0)
}

/// Build the display rows (including group headings) of a value picker.
pub(crate) fn value_picker_view(
    option: &ConfigOption,
    effective: &OptionValue,
    thought_level: Option<String>,
    filter: &str,
    selected_choice: usize,
) -> ValuePickerView {
    let items = filtered_choices(option, filter);
    let selected_choice = if items.is_empty() {
        None
    } else {
        Some(selected_choice.min(items.len() - 1))
    };
    let mut rows = Vec::with_capacity(items.len());
    let mut selected_row = None;
    let mut last_group: Option<String> = None;

    for (index, item) in items.into_iter().enumerate() {
        if let Some(group_id) = &item.group_id {
            if last_group.as_deref() != Some(group_id.as_str()) {
                let heading = item
                    .group_name
                    .as_deref()
                    .filter(|name| !name.is_empty())
                    .unwrap_or(group_id);
                rows.push(ValuePickerRow::Heading(safe_text(heading)));
                last_group = Some(group_id.clone());
            }
        } else {
            last_group = None;
        }
        let is_current = item.value == *effective;
        let is_selected = selected_choice == Some(index);
        if is_selected {
            selected_row = Some(rows.len());
        }
        rows.push(ValuePickerRow::Value {
            id: item.id,
            name: safe_text(&item.name),
            thought_level: is_current.then(|| thought_level.clone()).flatten(),
            description: item.description.filter(|d| !d.trim().is_empty()),
            is_current,
            is_selected,
        });
    }

    ValuePickerView {
        title: safe_text(&option.name),
        filter: filter.to_owned(),
        rows,
        selected_row,
    }
}

/// Parse `text` as single-line inline Markdown after content-safety cleaning.
///
/// Line breaks become spaces. Control and invisible characters are cleaned per
/// `content-safety`. Links and images show their target safely as plain text.
pub fn parse_inline_markdown(text: &str, options: DisplayOptions) -> Vec<InlineSpan> {
    let cleaned = clean_single_line_with(text, TextPlace::Plain, options);
    let mut out = Vec::new();
    parse_inline(&cleaned, InlineStyle::default(), &mut out);
    out
}

fn push_span(out: &mut Vec<InlineSpan>, text: &str, style: InlineStyle) {
    if text.is_empty() {
        return;
    }
    if let Some(last) = out.last_mut()
        && last.style == style
    {
        last.text.push_str(text);
    } else {
        out.push(InlineSpan {
            text: text.to_owned(),
            style,
        });
    }
}

fn parse_inline(input: &str, style: InlineStyle, out: &mut Vec<InlineSpan>) {
    let bytes = input.as_bytes();
    let mut i = 0;
    let mut plain_start = 0;

    let flush = |plain_start: &mut usize, end: usize, out: &mut Vec<InlineSpan>| {
        if *plain_start < end {
            push_span(out, &input[*plain_start..end], style);
        }
    };

    while i < bytes.len() {
        match bytes[i] {
            // Backslash escape of ASCII punctuation.
            b'\\' if i + 1 < bytes.len() && bytes[i + 1].is_ascii_punctuation() => {
                flush(&mut plain_start, i, out);
                push_span(out, &input[i + 1..i + 2], style);
                i += 2;
                plain_start = i;
            }
            // Code span: one or more backticks matched by the same count.
            b'`' => {
                let ticks = bytes[i..].iter().take_while(|&&b| b == b'`').count();
                let content_start = i + ticks;
                if let Some(close) = find_closing_ticks(bytes, content_start, ticks) {
                    flush(&mut plain_start, i, out);
                    let mut inner = &input[content_start..close];
                    if inner.len() >= 2
                        && inner.starts_with(' ')
                        && inner.ends_with(' ')
                        && inner.bytes().any(|b| b != b' ')
                    {
                        inner = &inner[1..inner.len() - 1];
                    }
                    push_span(
                        out,
                        inner,
                        InlineStyle {
                            code: true,
                            ..style
                        },
                    );
                    i = close + ticks;
                    plain_start = i;
                } else {
                    i += ticks;
                }
            }
            // Image `![alt](url)`.
            b'!' if i + 1 < bytes.len() && bytes[i + 1] == b'[' => {
                if let Some((alt, target, end)) = parse_link_at(input, i + 1) {
                    flush(&mut plain_start, i, out);
                    let safe = format_markdown_image(alt, target);
                    push_span(out, &safe.display, style);
                    i = end;
                    plain_start = i;
                } else {
                    i += 1;
                }
            }
            // Link `[text](url)`.
            b'[' => {
                if let Some((label, target, end)) = parse_link_at(input, i) {
                    flush(&mut plain_start, i, out);
                    let safe = format_link(label, target);
                    push_span(out, &safe.display, style);
                    i = end;
                    plain_start = i;
                } else {
                    i += 1;
                }
            }
            // Strikethrough `~~text~~`.
            b'~' if i + 1 < bytes.len() && bytes[i + 1] == b'~' => {
                if let Some(close) = find_delim(input, i + 2, "~~", false) {
                    flush(&mut plain_start, i, out);
                    parse_inline(
                        &input[i + 2..close],
                        InlineStyle {
                            strikethrough: true,
                            ..style
                        },
                        out,
                    );
                    i = close + 2;
                    plain_start = i;
                } else {
                    i += 2;
                }
            }
            // Emphasis / strong emphasis with `*` or `_`.
            delim @ (b'*' | b'_') => {
                let count = bytes[i..].iter().take_while(|&&b| b == delim).count();
                let word_bound = delim == b'_';
                let prev_is_alnum = i > 0 && prev_char(input, i).is_some_and(char::is_alphanumeric);
                if word_bound && prev_is_alnum {
                    i += count;
                    continue;
                }
                let mut matched = false;
                for len in [3usize, 2, 1] {
                    if count < len {
                        continue;
                    }
                    let marker = &input[i..i + len];
                    if let Some(close) = find_delim(input, i + len, marker, word_bound) {
                        flush(&mut plain_start, i, out);
                        let next_style = match len {
                            3 => InlineStyle {
                                bold: true,
                                italic: true,
                                ..style
                            },
                            2 => InlineStyle {
                                bold: true,
                                ..style
                            },
                            _ => InlineStyle {
                                italic: true,
                                ..style
                            },
                        };
                        parse_inline(&input[i + len..close], next_style, out);
                        i = close + len;
                        plain_start = i;
                        matched = true;
                        break;
                    }
                }
                if !matched {
                    i += 1;
                }
            }
            _ => {
                let ch_len = input[i..].chars().next().map_or(1, char::len_utf8);
                i += ch_len;
            }
        }
    }
    flush(&mut plain_start, bytes.len(), out);
}

fn prev_char(input: &str, index: usize) -> Option<char> {
    input[..index].chars().next_back()
}

fn find_closing_ticks(bytes: &[u8], start: usize, ticks: usize) -> Option<usize> {
    let mut i = start;
    while i < bytes.len() {
        if bytes[i] == b'`' {
            let run = bytes[i..].iter().take_while(|&&b| b == b'`').count();
            if run == ticks {
                return Some(i);
            }
            i += run;
        } else {
            i += 1;
        }
    }
    None
}

fn find_delim(input: &str, start: usize, marker: &str, word_bound: bool) -> Option<usize> {
    let bytes = input.as_bytes();
    let mlen = marker.len();
    // Opening delimiter cannot be followed immediately by whitespace.
    if input[start..].starts_with(char::is_whitespace) {
        return None;
    }
    let mut i = start;
    while i + mlen <= bytes.len() {
        if bytes[i] == b'\\' && i + 1 < bytes.len() {
            i += 2;
            continue;
        }
        if bytes[i] == b'`' {
            let ticks = bytes[i..].iter().take_while(|&&b| b == b'`').count();
            if let Some(close) = find_closing_ticks(bytes, i + ticks, ticks) {
                i = close + ticks;
                continue;
            }
            i += ticks;
            continue;
        }
        if &input[i..i + mlen] == marker && i > start {
            let before_ws = prev_char(input, i).is_some_and(char::is_whitespace);
            let after_alnum = word_bound
                && input[i + mlen..]
                    .chars()
                    .next()
                    .is_some_and(char::is_alphanumeric);
            if !before_ws && !after_alnum {
                return Some(i);
            }
        }
        let ch_len = input[i..].chars().next().map_or(1, char::len_utf8);
        i += ch_len;
    }
    None
}

fn parse_link_at(input: &str, start: usize) -> Option<(&str, &str, usize)> {
    let rest = &input[start + 1..];
    let close_bracket = rest.find(']')?;
    let label = &rest[..close_bracket];
    let after = &rest[close_bracket + 1..];
    let after_open = after.strip_prefix('(')?;
    let close_paren = after_open.find(')')?;
    let target = after_open[..close_paren].trim();
    if target.is_empty() {
        return None;
    }
    let end = start + 1 + close_bracket + 1 + 1 + close_paren + 1;
    Some((label, target, end))
}
