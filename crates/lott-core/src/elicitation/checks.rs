//! The checks of a form at submit and the value of each field.
//!
//! The `elicitation` capability owns the rules.

use crate::model::{Choice, FieldKind, FormField, FormValue};

/// The state of the value of one field.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum FieldState {
    /// A line of text. The caret counts characters.
    Text { text: String, caret: usize },
    /// A choice list. `cursor` is the entry of the cursor.
    Choice {
        cursor: usize,
        selected: Vec<bool>,
        multi: bool,
    },
}

/// The entries of a choice list: the `Yes` and `No` of a boolean field, or
/// the choices of the agent.
pub(super) fn entries(field: &FormField) -> Option<Vec<Choice>> {
    match &field.kind {
        FieldKind::Boolean => Some(vec![
            Choice {
                value: "true".to_owned(),
                title: Some("Yes".to_owned()),
            },
            Choice {
                value: "false".to_owned(),
                title: Some("No".to_owned()),
            },
        ]),
        FieldKind::Text {
            choices: Some(choices),
            ..
        }
        | FieldKind::MultiChoice { choices, .. } => Some(choices.clone()),
        _ => None,
    }
}

/// The field with the default value of its property.
pub(super) fn initial(field: &FormField) -> FieldState {
    if let Some(entries) = entries(field) {
        let multi = matches!(field.kind, FieldKind::MultiChoice { .. });
        let mut selected = vec![false; entries.len()];
        match (&field.kind, &field.default) {
            (FieldKind::Boolean, Some(FormValue::Boolean(flag))) => {
                selected[usize::from(!flag)] = true;
            }
            (FieldKind::MultiChoice { .. }, Some(FormValue::List(values))) => {
                for (index, entry) in entries.iter().enumerate() {
                    selected[index] = values.contains(&entry.value);
                }
            }
            (FieldKind::Text { .. }, Some(FormValue::Text(value))) => {
                if let Some(index) = entries.iter().position(|e| e.value == *value) {
                    selected[index] = true;
                }
            }
            _ => {}
        }
        return FieldState::Choice {
            cursor: 0,
            selected,
            multi,
        };
    }
    let text = match &field.default {
        Some(FormValue::Text(text)) if matches!(field.kind, FieldKind::Text { .. }) => text.clone(),
        Some(FormValue::Number(number)) if matches!(field.kind, FieldKind::Number { .. }) => {
            number.to_string()
        }
        _ => String::new(),
    };
    let caret = text.chars().count();
    FieldState::Text { text, caret }
}

/// The text of a limit, as a whole number when it is one.
fn limit(number: f64) -> String {
    number.to_string()
}

/// The fault of one field, or `None` when its value passes each check.
pub(super) fn fault(field: &FormField, state: &FieldState, version_one: bool) -> Option<String> {
    match state {
        FieldState::Text { text, .. } => text_fault(field, text, version_one),
        FieldState::Choice {
            selected, multi, ..
        } => {
            let count = selected.iter().filter(|s| **s).count();
            if count == 0 {
                return field.required.then(|| "Required".to_owned());
            }
            if let (
                true,
                FieldKind::MultiChoice {
                    min_items,
                    max_items,
                    ..
                },
            ) = (*multi, &field.kind)
            {
                if let Some(min) = min_items
                    && (count as u64) < *min
                {
                    return Some(format!("Select {min} or more"));
                }
                if let Some(max) = max_items
                    && (count as u64) > *max
                {
                    return Some(format!("Select {max} or fewer"));
                }
            }
            None
        }
    }
}

fn text_fault(field: &FormField, text: &str, version_one: bool) -> Option<String> {
    if text.is_empty() {
        return field.required.then(|| "Required".to_owned());
    }
    match &field.kind {
        FieldKind::Number {
            integer,
            minimum,
            maximum,
        } => {
            let number: Option<f64> = text.trim().parse().ok().filter(|n: &f64| n.is_finite());
            let Some(number) = number else {
                return Some("Not a number".to_owned());
            };
            if *integer && number.fract() != 0.0 {
                return Some("Not an integer".to_owned());
            }
            if let Some(min) = minimum
                && number < *min
            {
                return Some(format!("Too small (min {})", limit(*min)));
            }
            if let Some(max) = maximum
                && number > *max
            {
                return Some(format!("Too large (max {})", limit(*max)));
            }
            None
        }
        FieldKind::Text {
            min_length,
            max_length,
            format,
            pattern,
            ..
        } => {
            let length = text.chars().count() as u64;
            if let Some(min) = min_length
                && length < *min
            {
                return Some(format!("Too short (min {min})"));
            }
            if let Some(max) = max_length
                && length > *max
            {
                return Some(format!("Too long (max {max})"));
            }
            if let Some(format) = format {
                let fault = match format.as_str() {
                    "email" => (!is_email(text)).then_some("Not an email address"),
                    "uri" => (!is_uri(text)).then_some("Not a URI"),
                    "date" => (!is_date(text)).then_some("Not a date (YYYY-MM-DD)"),
                    "date-time" => (!is_date_time(text)).then_some("Not a date and time"),
                    _ => None,
                };
                if let Some(fault) = fault {
                    return Some(fault.to_owned());
                }
            }
            if version_one
                && let Some(pattern) = pattern
                && pattern_matches(pattern, text) == Some(false)
            {
                return Some("Does not match the pattern".to_owned());
            }
            None
        }
        _ => None,
    }
}

fn is_email(text: &str) -> bool {
    if text.chars().any(char::is_whitespace) || text.matches('@').count() != 1 {
        return false;
    }
    text.split_once('@')
        .is_some_and(|(local, domain)| !local.is_empty() && !domain.is_empty())
}

fn is_uri(text: &str) -> bool {
    if text.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return false;
    }
    let Some((scheme, rest)) = text.split_once(':') else {
        return false;
    };
    let mut chars = scheme.chars();
    chars.next().is_some_and(|c| c.is_ascii_alphabetic())
        && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
        && !rest.is_empty()
}

fn digits(text: &str, count: usize) -> Option<u32> {
    (text.len() == count && text.bytes().all(|b| b.is_ascii_digit()))
        .then(|| text.parse().ok())
        .flatten()
}

fn is_date(text: &str) -> bool {
    let mut parts = text.split('-');
    let (Some(year), Some(month), Some(day), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return false;
    };
    let (Some(year), Some(month), Some(day)) = (digits(year, 4), digits(month, 2), digits(day, 2))
    else {
        return false;
    };
    let leap = (year % 4 == 0 && year % 100 != 0) || year % 400 == 0;
    let last = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => 28 + u32::from(leap),
        _ => return false,
    };
    (1..=last).contains(&day)
}

fn is_date_time(text: &str) -> bool {
    let Some((date, time)) = text.split_once(['T', 't']) else {
        return false;
    };
    if !is_date(date) {
        return false;
    }
    let (clock, zone) = if let Some(clock) = time.strip_suffix(['Z', 'z']) {
        (clock, None)
    } else if let Some(at) = time.rfind(['+', '-']) {
        (&time[..at], Some(&time[at + 1..]))
    } else {
        return false;
    };
    if let Some(zone) = zone {
        let Some((hours, minutes)) = zone.split_once(':') else {
            return false;
        };
        match (digits(hours, 2), digits(minutes, 2)) {
            (Some(h), Some(m)) if h < 24 && m < 60 => {}
            _ => return false,
        }
    }
    let (whole, fraction) = match clock.split_once('.') {
        Some((whole, fraction)) => (whole, Some(fraction)),
        None => (clock, None),
    };
    if fraction.is_some_and(|f| f.is_empty() || !f.bytes().all(|b| b.is_ascii_digit())) {
        return false;
    }
    let mut parts = whole.split(':');
    let (Some(h), Some(m), Some(s), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return false;
    };
    matches!(
        (digits(h, 2), digits(m, 2), digits(s, 2)),
        (Some(h), Some(m), Some(s)) if h < 24 && m < 60 && s <= 60
    )
}

/// The value of a field for the answer, or `None` when the field has none.
pub(super) fn value(field: &FormField, state: &FieldState) -> Option<FormValue> {
    match state {
        FieldState::Text { text, .. } => {
            if text.is_empty() {
                return None;
            }
            match field.kind {
                FieldKind::Number { .. } => text.trim().parse().ok().map(FormValue::Number),
                _ => Some(FormValue::Text(text.clone())),
            }
        }
        FieldState::Choice {
            selected, multi, ..
        } => {
            let entries = entries(field)?;
            let chosen: Vec<&Choice> = entries
                .iter()
                .zip(selected)
                .filter_map(|(entry, on)| on.then_some(entry))
                .collect();
            if *multi {
                return (!chosen.is_empty())
                    .then(|| FormValue::List(chosen.iter().map(|c| c.value.clone()).collect()));
            }
            let entry = chosen.first()?;
            Some(match field.kind {
                FieldKind::Boolean => FormValue::Boolean(entry.value == "true"),
                _ => FormValue::Text(entry.value.clone()),
            })
        }
    }
}

/// Whether `text` matches `pattern`, a regular expression of ECMA 262. The
/// engine first reads the pattern with the `u` flag. A pattern that only the
/// older Annex B syntax allows is read without it. `None`: the pattern does
/// not compile.
fn pattern_matches(pattern: &str, text: &str) -> Option<bool> {
    let regex = regress::Regex::with_flags(pattern, "u")
        .or_else(|_| regress::Regex::new(pattern))
        .ok()?;
    Some(regex.find(text).is_some())
}
