//! The footer: the hints or the message on the left, the items of the
//! session on screen on the right.

use lott_core::model::{Activity, ConfigOption, ConfigValue, Session, token_count};
use lott_core::safety::{DisplayOptions, display_width, truncate_to_width_ellipsis};
use lott_core::settings::{Colors, footer_names};
use lott_core::{Connection, Context, State};
use ratatui::style::Style;
use ratatui::text::{Line, Span};

use crate::QUIT_HINT;

/// The text between two parts of a side.
const SEPARATOR: &str = " · ";
/// The columns between the two sides.
const GAP: usize = 2;
/// The columns of the agent name.
const AGENT_WIDTH: usize = 20;
/// The columns of a value name, a session title and a directory name.
const NAME_WIDTH: usize = 24;
/// The use of the context at which the warning starts.
const WARN_PERCENT: u64 = 80;
/// The use of the context at which the error starts.
const ERROR_PERCENT: u64 = 95;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Level {
    Normal,
    Warning,
    Error,
}

struct Item {
    /// The mode item stays while the others leave.
    is_mode: bool,
    text: String,
    level: Level,
}

/// The footer of `state` as one line of `width` columns.
pub fn line(state: &State, width: u16) -> Line<'static> {
    let width = usize::from(width);
    let options = if state.settings().ui.ascii {
        DisplayOptions::ascii()
    } else {
        DisplayOptions::unicode()
    };
    let mut items = items(state, options);
    let (left, left_is_message) = match state.footer_message() {
        _ if state.quit_hint() => (hint_parts(state), false),
        Some(message) => (vec![message.to_owned()], true),
        None => (hint_parts(state), false),
    };
    let mut left = left;
    let fits = |left: &[String], items: &[Item]| {
        let left_width = joined_width(left.iter().map(String::as_str));
        let right = joined_width(items.iter().map(|item| item.text.as_str()));
        left_width + right + if left_width > 0 && right > 0 { GAP } else { 0 } <= width
    };
    // Items leave from the end. The mode stays.
    while !fits(&left, &items) {
        match items.iter().rposition(|item| !item.is_mode) {
            Some(index) => {
                items.remove(index);
            }
            None => break,
        }
    }
    if left_is_message {
        let right = joined_width(items.iter().map(|item| item.text.as_str()));
        let room = width.saturating_sub(right + if right > 0 { GAP } else { 0 });
        if display_width(&left[0]) > room {
            left[0] = truncate_to_width_ellipsis(&left[0], room, options);
        }
    } else {
        while !fits(&left, &items) && !left.is_empty() {
            left.pop();
        }
    }
    // The mode alone does not fit.
    if !fits(&left, &items)
        && let Some(item) = items.first_mut()
    {
        item.text = truncate_to_width_ellipsis(&item.text, width, options);
        left.clear();
    }

    let left_text = left.join(SEPARATOR);
    let right_width = joined_width(items.iter().map(|item| item.text.as_str()));
    let pad = width.saturating_sub(display_width(&left_text) + right_width);
    let mut spans = vec![Span::raw(left_text), Span::raw(" ".repeat(pad))];
    let colour = state.settings().ui.colors != Colors::None;
    for (index, item) in items.into_iter().enumerate() {
        if index > 0 {
            spans.push(Span::raw(SEPARATOR));
        }
        let style = match item.level {
            Level::Warning if colour => Style::new().yellow(),
            Level::Error if colour => Style::new().red(),
            _ => Style::new(),
        };
        spans.push(Span::styled(item.text, style));
    }
    Line::from(spans)
}

fn joined_width<'a>(parts: impl Iterator<Item = &'a str>) -> usize {
    let (count, sum) = parts.fold((0, 0), |(count, sum), part| {
        (count + 1, sum + display_width(part))
    });
    sum + SEPARATOR.chars().count() * usize::max(count, 1).saturating_sub(1)
}

/// The key of `id` for a hint: the last key of its list.
fn key(state: &State, context: Context, id: &str) -> Option<String> {
    state
        .keymap()
        .keys(context, id)
        .last()
        .map(lott_core::Key::hint_label)
}

/// The parts of the hints of the first row of the hint table that is true.
fn hint_parts(state: &State) -> Vec<String> {
    if state.quit_hint() {
        return key(state, Context::Global, "app.cancel_or_quit")
            .map(|key| QUIT_HINT.replacen("Ctrl+C", &key, 1))
            .into_iter()
            .collect();
    }
    // The capabilities of the views give the hints of a dialog or an overlay.
    if state.views().overlay().is_some() || state.views().dialog().is_some() {
        return Vec::new();
    }
    let busy = state
        .visible()
        .is_some_and(|session| session.activity() != Activity::Idle);
    let parts: Vec<Option<String>> = if busy {
        vec![
            key(state, Context::Composer, "prompt.submit").map(|key| format!("{key} queue")),
            key(state, Context::Composer, "prompt.send_now")
                .map(|key| format!("{key}: interrupt and send")),
        ]
    } else if !state.composer().is_empty() {
        vec![
            key(state, Context::Composer, "prompt.submit").map(|key| format!("{key} send")),
            key(state, Context::Composer, "prompt.newline").map(|key| format!("{key} new line")),
        ]
    } else {
        ["? help", "/ commands", "@ files"]
            .map(|part| Some(part.to_owned()))
            .to_vec()
    };
    parts.into_iter().flatten().collect()
}

/// The items of the footer that show, in the order of the setting.
fn items(state: &State, options: DisplayOptions) -> Vec<Item> {
    let session = state.visible();
    let cut = |text: &str, width: usize| truncate_to_width_ellipsis(text, width, options);
    let connected = match state.connection() {
        Connection::Connected { name } => Some(name.as_str()),
        _ => None,
    };
    footer_names(&state.settings().footer)
        .into_iter()
        .filter_map(|name| {
            let mut level = Level::Normal;
            let text = match name {
                "agent" => connected.map(|name| cut(name, AGENT_WIDTH)),
                "mode" | "model" | "thought_level" => session
                    .and_then(|session| option(session, name))
                    .map(|text| cut(&text, NAME_WIDTH)),
                "context" => session
                    .and_then(|session| session.context)
                    .filter(|context| context.size > 0)
                    .map(|context| {
                        let percent = u64::try_from(
                            u128::from(context.used) * 100 / u128::from(context.size),
                        )
                        .unwrap_or(u64::MAX);
                        let mark = match percent {
                            ERROR_PERCENT.. => {
                                level = Level::Error;
                                " !!"
                            }
                            WARN_PERCENT.. => {
                                level = Level::Warning;
                                " !"
                            }
                            _ => "",
                        };
                        format!("ctx {percent}%{mark}")
                    }),
                "cost" => session
                    .and_then(|session| session.cost.as_ref())
                    .map(|cost| {
                        if cost.currency == "USD" {
                            format!("${:.2}", cost.amount)
                        } else {
                            format!("{:.2} {}", cost.amount, cost.currency)
                        }
                    }),
                "sessions" => sessions(state),
                "tokens" => session
                    .and_then(|session| session.last_usage.as_ref())
                    .map(|usage| {
                        format!(
                            "{} in / {} out",
                            token_count(usage.input),
                            token_count(usage.output)
                        )
                    }),
                "cwd" => session
                    .and_then(|session| session.cwd.as_ref())
                    .and_then(|cwd| cwd.file_name())
                    .map(|name| cut(&name.to_string_lossy(), NAME_WIDTH)),
                "session" => session
                    .and_then(|session| session.title.as_deref())
                    .map(|title| cut(title, NAME_WIDTH)),
                // Only the adapter of ACP v1 exists.
                "protocol" => connected.map(|_| "ACP v1".to_owned()),
                _ => None,
            }?;
            Some(Item {
                is_mode: name == "mode",
                text,
                level,
            })
        })
        .collect()
}

/// The text of the option of the category `category`.
fn option(session: &Session, category: &str) -> Option<String> {
    let option: &ConfigOption = session
        .config_options
        .iter()
        .find(|option| option.category.as_deref() == Some(category))?;
    match &option.value {
        ConfigValue::Select { current, values } => Some(
            values
                .iter()
                .find(|value| value.id == *current)
                .map_or_else(|| current.clone(), |value| value.name.clone()),
        ),
        ConfigValue::Boolean(on) => Some(format!(
            "{}: {}",
            option.name,
            if *on { "on" } else { "off" }
        )),
        ConfigValue::Unknown { .. } => None,
    }
}

/// `<N> sessions`, with `, <M> wait` when sessions need the user.
fn sessions(state: &State) -> Option<String> {
    let live: Vec<&Session> = state
        .sessions()
        .live()
        .filter(|session| !session.is_starting())
        .collect();
    if live.len() < 2 {
        return None;
    }
    let waiting = live
        .iter()
        .filter(|session| session.activity() == Activity::RequiresAction)
        .count();
    let mut text = format!("{} sessions", live.len());
    if waiting > 0 {
        text.push_str(&format!(", {waiting} wait"));
    }
    Some(text)
}
