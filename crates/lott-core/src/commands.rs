//! The palette, the slash list and the help of the `commands` capability.
//!
//! The view types below are what the screen draws. The state in
//! [`State`](crate::State) holds the filter and the selection.

use crate::action::{self, Action, Context};
use crate::keymap::Keymap;
use crate::model::AdvertisedCommand;

/// The source of a client command in the slash list.
pub const CLIENT_SOURCE: &str = "lott";
/// The source of a skill in the slash list.
pub const SKILL_SOURCE: &str = "skill";

/// The prefix of a client command whose name an agent command has.
const CLIENT_PREFIX: &str = "/lott:";

/// The rows that a page key moves.
pub(crate) const PAGE: usize = 10;

/// One row of the slash list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SlashRow {
    /// The slash name, with the `/`.
    pub name: String,
    pub description: String,
    /// The agent name, or `lott` for a client command.
    pub source: String,
    /// The action of a client command.
    pub action: Option<&'static Action>,
}

/// The slash list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SlashList {
    pub rows: Vec<SlashRow>,
    pub selected: usize,
}

/// One row of the palette.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PaletteRow {
    pub action: &'static Action,
    /// The heading of the group of the action.
    pub group: &'static str,
    /// The last key of the action in its home context, as a hint spells it.
    pub key: Option<String>,
    /// The reason of an action that is not available.
    pub unavailable: Option<&'static str>,
}

/// The palette.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PaletteView {
    pub filter: String,
    pub rows: Vec<PaletteRow>,
    pub selected: usize,
}

/// One row of the help.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HelpRow {
    pub context: Context,
    /// The heading of the group of the action.
    pub group: &'static str,
    pub id: &'static str,
    pub description: &'static str,
    /// The keys in effect, the first key first.
    pub keys: Vec<String>,
}

/// The help.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HelpView {
    pub rows: Vec<HelpRow>,
    pub selected: usize,
    /// The line below the rows, such as the hint about the selection with the
    /// terminal.
    pub hint: Option<&'static str>,
}

/// The groups of the palette and the help: the heading and the areas of
/// the action IDs, in the order that the sheets show them.
pub const GROUPS: [(&str, &[&str]); 5] = [
    ("Prompt", &["prompt", "edit", "queue", "mention", "popup"]),
    (
        "Transcript",
        &["transcript", "view", "plan", "diff", "review"],
    ),
    ("Sessions", &["session", "sessions", "subagent"]),
    (
        "Dialogs and lists",
        &["list", "confirm", "permission", "form"],
    ),
    ("App", &["app", "config", "theme", "agent", "providers"]),
];

/// The index in [`GROUPS`] of the group of the action `id`. An area that
/// the table does not name goes with the last group.
pub fn group_index(id: &str) -> usize {
    let area = id.split('.').next().unwrap_or_default();
    GROUPS
        .iter()
        .position(|(_, areas)| areas.contains(&area))
        .unwrap_or(GROUPS.len() - 1)
}

/// The heading of the group of the action `id`.
pub fn group_of(id: &str) -> &'static str {
    GROUPS[group_index(id)].0
}

/// The line of the help that tells how to select text while `lott` has the mouse.
pub const SHIFT_SELECT_HINT: &str = "Hold Shift to select text with the terminal";

/// The slash name of a client command in the slash list.
pub(crate) fn client_name(action: &Action, agent: &[AdvertisedCommand]) -> Option<String> {
    let slash = action.slash?;
    let plain = &slash[1..];
    if agent.iter().any(|command| command.name == plain) {
        Some(format!("{CLIENT_PREFIX}{plain}"))
    } else {
        Some(slash.to_owned())
    }
}

/// The rows that match `query`, the text after `/`: the names that start
/// with it first, then the names that contain it. Each group keeps the order
/// of the agent and then of the client command table.
pub(crate) fn slash_rows(
    query: &str,
    agent_name: &str,
    agent: &[AdvertisedCommand],
) -> Vec<SlashRow> {
    let query = query.to_lowercase();
    let all = agent
        .iter()
        .map(|command| SlashRow {
            name: format!("/{}", command.name),
            description: command.description.clone(),
            source: if command.skill {
                SKILL_SOURCE.to_owned()
            } else {
                agent_name.to_owned()
            },
            action: None,
        })
        .chain(
            action::actions()
                .iter()
                .filter(|a| a.command)
                .filter_map(|a| {
                    Some(SlashRow {
                        name: client_name(a, agent)?,
                        description: a.description.to_owned(),
                        source: CLIENT_SOURCE.to_owned(),
                        action: Some(a),
                    })
                }),
        );
    let (mut first, mut later) = (Vec::new(), Vec::new());
    for row in all {
        let name = row.name[1..].to_lowercase();
        if name.starts_with(&query) {
            first.push(row);
        } else if name.contains(&query) {
            later.push(row);
        }
    }
    first.extend(later);
    first
}

/// What a draft that starts with `/` names.
pub(crate) enum Slash<'a> {
    /// An agent command: the draft goes to the agent as it is.
    Agent,
    /// A client command, with the text after its name.
    Client(&'static Action, &'a str),
    /// A name that nobody advertised.
    Unknown,
}

/// The command that `draft` names.
pub(crate) fn resolve<'a>(draft: &'a str, agent: &[AdvertisedCommand]) -> Slash<'a> {
    let Some(rest) = draft.strip_prefix('/') else {
        return Slash::Unknown;
    };
    let end = rest.find(char::is_whitespace).unwrap_or(rest.len());
    let (name, argument) = (&rest[..end], rest[end..].trim());
    if agent.iter().any(|command| command.name == name) {
        return Slash::Agent;
    }
    let client = action::actions()
        .iter()
        .filter(|a| a.command)
        .find(|a| client_name(a, agent).is_some_and(|slash| slash[1..] == *name));
    match client {
        Some(action) if argument.is_empty() || action.argument.is_some() => {
            Slash::Client(action, argument)
        }
        _ => Slash::Unknown,
    }
}

/// The rows of the palette for `filter`, in the order of the groups. A row
/// matches when each word of the filter is in the description, in the slash
/// name or in the ID, with no case.
pub(crate) fn palette_rows(
    filter: &str,
    keymap: &Keymap,
    unavailable: impl Fn(&Action) -> Option<&'static str>,
) -> Vec<PaletteRow> {
    let words: Vec<String> = filter.split_whitespace().map(str::to_lowercase).collect();
    let mut rows: Vec<PaletteRow> = action::actions()
        .iter()
        .filter(|a| a.command)
        .filter(|a| {
            let description = a.description.to_lowercase();
            let slash = a.slash.unwrap_or_default().to_lowercase();
            words.iter().all(|word| {
                description.contains(word) || slash.contains(word) || a.id.contains(word)
            })
        })
        .map(|a| PaletteRow {
            action: a,
            group: group_of(a.id),
            key: keymap
                .hint_key(a.home(), a.id, |_| false)
                .map(|key| key.hint_label()),
            unavailable: unavailable(a),
        })
        .collect();
    rows.sort_by_key(|row| group_index(row.action.id));
    rows
}

/// The rows of the help, in the order of the groups. The groups that have
/// an action of `context` come first. Inside a group, the actions of
/// `context` come before the actions of the `global` context.
pub(crate) fn help_rows(context: Context, keymap: &Keymap) -> Vec<HelpRow> {
    let contexts: &[Context] = if context == Context::Global {
        &[Context::Global]
    } else {
        &[context, Context::Global]
    };
    let mut rows: Vec<HelpRow> = Vec::new();
    for &context in contexts {
        for a in action::actions() {
            let keys: Vec<String> = keymap
                .keys(context, a.id)
                .iter()
                .map(|key| key.hint_label())
                .collect();
            if keys.is_empty() || rows.iter().any(|row| row.id == a.id) {
                continue;
            }
            rows.push(HelpRow {
                context,
                group: group_of(a.id),
                id: a.id,
                description: a.description,
                keys,
            });
        }
    }
    let has_first = |group: usize| {
        rows.iter()
            .any(|row| row.context == context && group_index(row.id) == group)
    };
    let mut order: Vec<usize> = (0..GROUPS.len()).collect();
    order.sort_by_key(|group| !has_first(*group));
    rows.sort_by_key(|row| order.iter().position(|group| *group == group_index(row.id)));
    rows
}
