//! The footer: the hints or the message on the left, the items of the
//! session on screen on the right.

use lott_core::composer;
use lott_core::model::{Activity, MessageKind, Session, token_count};
use lott_core::safety::{DisplayOptions, display_width, truncate_to_width_ellipsis};
use lott_core::settings::footer_names;
use lott_core::shell::{Focus, Overlay};
use lott_core::theme::Role;
use lott_core::{Connection, Context, Hint, State};
use ratatui::text::{Line, Span};

use crate::QUIT_HINT;
use crate::palette::Palette;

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
    /// `true` while a set request for this option is pending.
    dim: bool,
    /// The colour role of an item that has its own.
    role: Option<Role>,
}

/// The columns between two hints.
const HINT_GAP: &str = "  ";

/// The footer of `state` as one line of `width` columns. Column 0 and the
/// last column stay empty.
pub fn line(state: &State, width: u16) -> Line<'static> {
    let width = usize::from(width).saturating_sub(2);
    let options = if state.settings().ui.ascii {
        DisplayOptions::ascii()
    } else {
        DisplayOptions::unicode()
    };
    let mut items = items(state, options);
    let (mut hints, mut message) = match state.footer_message() {
        _ if state.quit_hint() => (hint_parts(state), None),
        Some(message) => (
            Vec::new(),
            Some(lott_core::safety::ascii_form(
                message,
                state.settings().ui.ascii,
            )),
        ),
        None => (hint_parts(state), None),
    };
    // The ASCII separator has the same width.
    let separator = if state.settings().ui.ascii {
        " - "
    } else {
        SEPARATOR
    };
    let items_width = |items: &[Item]| {
        let texts: Vec<usize> = items.iter().map(|item| display_width(&item.text)).collect();
        texts.iter().sum::<usize>() + separator.len() * texts.len().saturating_sub(1)
    };
    let left_width = |hints: &[Hint], message: &Option<String>| match message {
        Some(message) => display_width(message),
        None => hints_width(hints),
    };
    let fits = |hints: &[Hint], message: &Option<String>, items: &[Item]| {
        let (left, right) = (left_width(hints, message), items_width(items));
        left + right + if left > 0 && right > 0 { GAP } else { 0 } <= width
    };
    // Items leave from the end. The mode stays.
    while !fits(&hints, &message, &items) {
        match items.iter().rposition(|item| !item.is_mode) {
            Some(index) => {
                items.remove(index);
            }
            None => break,
        }
    }
    if let Some(text) = message.as_mut() {
        let right = items_width(&items);
        let room = width.saturating_sub(right + if right > 0 { GAP } else { 0 });
        if display_width(text) > room {
            *text = truncate_to_width_ellipsis(text, room, options);
        }
    } else {
        // Hint parts leave from the end.
        while !fits(&hints, &message, &items) && !hints.is_empty() {
            hints.pop();
        }
    }
    // The mode alone does not fit.
    if !fits(&hints, &message, &items)
        && let Some(item) = items.first_mut()
    {
        item.text = truncate_to_width_ellipsis(&item.text, width, options);
        hints.clear();
    }

    let pal = Palette::of(state);
    let mut spans = vec![Span::raw(" ")];
    let used = left_width(&hints, &message) + items_width(&items);
    match &message {
        Some(text) => spans.push(Span::styled(text.clone(), pal.text(Role::Text))),
        None => {
            for (index, hint) in hints.iter().enumerate() {
                if index > 0 {
                    spans.push(Span::raw(HINT_GAP));
                }
                spans.push(Span::styled(hint.key.clone(), pal.text(Role::User)));
                spans.push(Span::styled(format!(" {}", hint.verb), pal.dim()));
            }
        }
    }
    spans.push(Span::raw(" ".repeat(width.saturating_sub(used))));
    for (index, item) in items.into_iter().enumerate() {
        if index > 0 {
            spans.push(Span::styled(separator, pal.dim()));
        }
        let mut style = match (item.level, item.role) {
            (Level::Warning, _) => pal.text(Role::Warning),
            (Level::Error, _) => pal.text(Role::Error),
            (Level::Normal, Some(role)) => pal.text(role),
            (Level::Normal, None) => pal.dim(),
        };
        if item.dim {
            style = style.patch(pal.dim());
        }
        spans.push(Span::styled(item.text, style));
    }
    Line::from(spans)
}

/// The columns of `hints` with two spaces between two hints.
fn hints_width(hints: &[Hint]) -> usize {
    hints
        .iter()
        .map(|hint| display_width(&hint.key) + 1 + display_width(&hint.verb))
        .sum::<usize>()
        + HINT_GAP.len() * hints.len().saturating_sub(1)
}

/// The hint of the action `id` with `verb`, from the key map.
fn hint(state: &State, context: Context, id: &str, verb: &str) -> Option<Hint> {
    state.keymap().hint(context, id, verb, |_| false)
}

/// A hint of a character that is not a key of the key map.
fn character(key: &str, verb: &str) -> Hint {
    Hint {
        key: key.to_owned(),
        verb: verb.to_owned(),
    }
}

/// The hints of the sheet `overlay`, from the key map. A sheet with no hints
/// of its own shows none.
fn sheet_hints(state: &State, overlay: Overlay) -> Vec<Hint> {
    let context = overlay.context();
    let keymap = state.keymap();
    let taken = |_| false;
    let hints = match overlay {
        Overlay::Palette
        | Overlay::SessionList
        | Overlay::AgentPicker
        | Overlay::ConfigList
        | Overlay::ValuePicker
        | Overlay::Queue
        | Overlay::Login
        | Overlay::ThemePicker
        | Overlay::SubagentList
        | Overlay::HistorySearch => {
            let accept = if overlay == Overlay::Palette {
                "run"
            } else {
                "select"
            };
            vec![
                keymap.hint(context, "list.accept", accept, taken),
                keymap.pair_hint(context, ("list.up", "list.down"), "move", taken),
                keymap.hint(context, "list.cancel", "close", taken),
            ]
        }
        Overlay::Providers => vec![
            keymap.hint(context, "providers.disable", "disable", taken),
            keymap.pair_hint(context, ("list.up", "list.down"), "move", taken),
            keymap.hint(context, "list.cancel", "close", taken),
        ],
        Overlay::Help => vec![
            keymap.pair_hint(context, ("list.up", "list.down"), "scroll", taken),
            keymap.hint(context, "list.cancel", "close", taken),
        ],
        Overlay::Status | Overlay::ProtocolLog | Overlay::PlanView => {
            vec![keymap.hint(context, "view.close", "close", taken)]
        }
        Overlay::Review => vec![
            keymap.pair_hint(context, ("review.up", "review.down"), "line", taken),
            keymap.pair_hint(
                context,
                ("review.previous_hunk", "review.next_hunk"),
                "hunk",
                taken,
            ),
            keymap.hint(context, "review.comment", "comment", taken),
            keymap.hint(context, "review.submit", "submit", taken),
            keymap.hint(context, "review.close", "close", taken),
        ],
        // The viewer draws its own hints on its status row.
        Overlay::TranscriptViewer => Vec::new(),
    };
    hints.into_iter().flatten().collect()
}

/// The hints of the first row of the hint table that is true.
fn hint_parts(state: &State) -> Vec<Hint> {
    if state.quit_hint() {
        return state
            .keymap()
            .hint_key(Context::Global, "app.cancel_or_quit", |_| false)
            .map(|key| Hint {
                key: key.hint_label(),
                verb: QUIT_HINT.replacen("Ctrl+C ", "", 1),
            })
            .into_iter()
            .collect();
    }
    // The capabilities of the views give the hints of a dialog or an overlay.
    match state.views().focus() {
        Focus::Dialog(_) => return Vec::new(),
        Focus::Overlay(overlay) => return sheet_hints(state, overlay),
        Focus::Composer => {}
    }
    if state.views().dialog().is_some() {
        return Vec::new();
    }
    if state.child_view_row().is_some() {
        return Vec::new();
    }
    // The popup of the slash list or of the mentions gives no hints.
    if state.slash_list().is_some() || state.mention_list().is_some() {
        return Vec::new();
    }
    let busy = state
        .visible()
        .is_some_and(|session| session.activity() != Activity::Idle);
    let submit = |verb| hint(state, Context::Composer, "prompt.submit", verb);
    let parts: Vec<Option<Hint>> = if busy {
        vec![
            submit("queue"),
            state.send_now_hint(),
            hint(state, Context::Global, "app.interrupt", "interrupt"),
        ]
    } else if !state.composer().is_empty() {
        vec![
            submit("send"),
            hint(state, Context::Composer, "prompt.newline", "new line"),
        ]
    } else if let Some(session) = state.on_screen().filter(|s| !s.timeline.items().is_empty()) {
        let thought = session.timeline.items().iter().any(|item| {
            matches!(item, lott_core::model::Item::Message(message) if message.kind == MessageKind::Thought)
        });
        vec![
            submit("send"),
            hint(state, Context::Global, "transcript.view", "select"),
            thought
                .then(|| {
                    hint(
                        state,
                        Context::Global,
                        "transcript.thoughts_toggle",
                        "thoughts",
                    )
                })
                .flatten(),
            Some(character("?", "keys")),
        ]
    } else {
        vec![
            submit("send"),
            Some(character("?", "keys")),
            Some(character("/", "commands")),
        ]
    };
    parts.into_iter().flatten().collect()
}

/// The items of the footer that show, in the order of the setting.
fn items(state: &State, options: DisplayOptions) -> Vec<Item> {
    let session = state.on_screen();
    let cut = |text: &str, width: usize| truncate_to_width_ellipsis(text, width, options);
    let connected = match state.connection() {
        Connection::Connected { name } => Some(name.as_str()),
        _ => None,
    };
    footer_names(&state.settings().footer)
        .into_iter()
        .filter_map(|name| {
            let mut level = Level::Normal;
            let mut dim = false;
            let mut role = None;
            let text = match name {
                "agent" => connected.map(|name| cut(name, AGENT_WIDTH)),
                "mode" | "model" | "thought_level" => {
                    if name == "mode" {
                        // The mode name has the first value of the option while it is the default.
                        role = Some(if session.and_then(composer::mode_label).is_some() {
                            Role::ModeOther
                        } else {
                            Role::ModeDefault
                        });
                    }
                    state.footer_option(name).map(|(text, pending)| {
                        dim = pending;
                        cut(&text, NAME_WIDTH)
                    })
                }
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
                    .and_then(|usage| {
                        Some(format!(
                            "{} in / {} out",
                            token_count(usage.input?),
                            token_count(usage.output?)
                        ))
                    }),
                "cwd" => session
                    .and_then(|session| session.cwd.as_ref())
                    .and_then(|cwd| cwd.file_name())
                    .map(|name| cut(&name.to_string_lossy(), NAME_WIDTH)),
                "session" => session
                    .and_then(|session| session.title.as_deref())
                    .map(|title| cut(title, NAME_WIDTH)),
                "protocol" => connected
                    .and(state.protocol_version())
                    .map(|version| format!("ACP v{version}")),
                _ => None,
            }?;
            Some(Item {
                is_mode: name == "mode",
                text,
                level,
                dim,
                role,
            })
        })
        .collect()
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
