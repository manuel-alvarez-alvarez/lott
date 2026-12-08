//! The key map: the action that each key runs in each context.
//!
//! The `keymap` capability owns the rules. The map starts from the default
//! keys of the [registry](crate::action) and applies the entries of the
//! configuration file.

use std::collections::{BTreeMap, HashMap, HashSet};

use crate::action::{self, Action, CANCEL_OR_QUIT, Context};
use crate::key::Key;
use crate::settings::{KeyEntries, Note};

/// What a key does in a context.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dispatch {
    /// The key runs the action.
    Action(&'static Action),
    /// The key puts the character in the text of the view.
    Text(char),
    /// The key has no effect.
    Unbound,
}

#[derive(Debug, Default)]
struct ContextMap {
    by_key: HashMap<Key, &'static Action>,
    by_action: HashMap<&'static str, Vec<Key>>,
}

/// The key map of all contexts.
#[derive(Debug)]
pub struct Keymap {
    contexts: HashMap<Context, ContextMap>,
}

impl Default for Keymap {
    /// The map of the default keys.
    fn default() -> Self {
        Keymap::new(&BTreeMap::new()).0
    }
}

type Bindings = Vec<(&'static Action, Vec<Key>)>;

impl Keymap {
    /// The map for the entries of the configuration file, with a warning
    /// note for each entry that it ignores.
    pub fn new(entries: &BTreeMap<String, KeyEntries>) -> (Keymap, Vec<Note>) {
        let mut notes = Vec::new();
        for name in entries.keys() {
            if Context::from_name(name).is_none() {
                notes.push(Note::warning(format!("keys.{name}: unknown context")));
            }
        }
        let empty = KeyEntries::new();
        let contexts = Context::ALL
            .into_iter()
            .map(|context| {
                let user = entries.get(context.name()).unwrap_or(&empty);
                let mut bindings = bindings(context, user, &mut notes);
                if context == Context::Global {
                    keep_quit_key(&mut bindings, &mut notes);
                }
                (context, ContextMap::from(bindings))
            })
            .collect();
        (Keymap { contexts }, notes)
    }

    /// What `key` does when the view of `context` has the focus.
    pub fn dispatch(&self, context: Context, key: Key) -> Dispatch {
        let lookup = |context: Context| self.contexts[&context].by_key.get(&key).copied();
        // A key that the popup does not bind goes to the composer.
        let own: &[Context] = match context {
            Context::Popup => &[Context::Popup, Context::Composer],
            Context::Global => &[],
            other => &[other],
        };
        if let Some(action) = own.iter().find_map(|context| lookup(*context)) {
            return Dispatch::Action(action);
        }
        // A key that makes a character never runs a global action while the
        // view takes text.
        if let Some(text) = key.text().filter(|_| context.takes_text()) {
            return Dispatch::Text(text);
        }
        lookup(Context::Global).map_or(Dispatch::Unbound, Dispatch::Action)
    }

    /// The action that `key` has in `context` itself, without the text and
    /// the global keys. The vim mode uses it for its key order.
    pub fn action_in(&self, context: Context, key: Key) -> Option<&'static Action> {
        self.contexts[&context].by_key.get(&key).copied()
    }

    /// The keys of the action `id` in `context`, the first key first.
    pub fn keys(&self, context: Context, id: &str) -> &[Key] {
        self.contexts[&context]
            .by_action
            .get(id)
            .map_or(&[], Vec::as_slice)
    }

    /// The first key of the action in its home context. The palette and the
    /// help show this key.
    pub fn first_key(&self, id: &str) -> Option<Key> {
        let home = action::action(id)?.home();
        self.keys(home, id).first().copied()
    }
}

/// A hint: the key of an action and its verb, such as `Enter send`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hint {
    /// The key name as [`Key::hint_label`] spells it. A pair of actions has
    /// two keys with one space between them.
    pub key: String,
    pub verb: String,
}

impl std::fmt::Display for Hint {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} {}", self.key, self.verb)
    }
}

/// The text of `hints` in one row, with two spaces between two hints.
pub fn join_hints(hints: &[Hint]) -> String {
    hints
        .iter()
        .map(Hint::to_string)
        .collect::<Vec<_>>()
        .join("  ")
}

impl Keymap {
    /// The key that a hint of the action `id` names while the view of
    /// `view` has the keys: the last key of its list that runs the action
    /// there. `taken` gives each key that the view uses for a different
    /// effect, such as `Down` in a text field. `None`: no key runs it.
    pub fn hint_key(&self, view: Context, id: &str, taken: impl Fn(Key) -> bool) -> Option<Key> {
        let mut lists = vec![self.keys(view, id)];
        if view == Context::Popup {
            lists.push(self.keys(Context::Composer, id));
        }
        lists.push(self.keys(Context::Global, id));
        let runs = |key: &Key| {
            !taken(*key)
                && matches!(self.dispatch(view, *key), Dispatch::Action(action) if action.id == id)
        };
        lists
            .into_iter()
            .find_map(|keys| keys.iter().rev().find(|key| runs(key)).copied())
    }

    /// The hint of the action `id` with `verb` in the view of `view`. An
    /// action with no key there has no hint.
    pub fn hint(
        &self,
        view: Context,
        id: &str,
        verb: &str,
        taken: impl Fn(Key) -> bool,
    ) -> Option<Hint> {
        self.hint_key(view, id, taken).map(|key| Hint {
            key: key.hint_label(),
            verb: verb.to_owned(),
        })
    }

    /// One hint for a pair of actions, such as `view.previous_tool` and
    /// `view.next_tool`: the two keys with one space between them.
    pub fn pair_hint(
        &self,
        view: Context,
        (first, second): (&str, &str),
        verb: &str,
        taken: impl Fn(Key) -> bool,
    ) -> Option<Hint> {
        let one = self.hint_key(view, first, &taken)?;
        let two = self.hint_key(view, second, &taken)?;
        Some(Hint {
            key: format!("{} {}", one.hint_label(), two.hint_label()),
            verb: verb.to_owned(),
        })
    }
}

impl From<Bindings> for ContextMap {
    fn from(bindings: Bindings) -> Self {
        let mut map = ContextMap::default();
        for (action, keys) in bindings {
            for key in &keys {
                map.by_key.insert(*key, action);
            }
            map.by_action.insert(action.id, keys);
        }
        map
    }
}

fn parse_default(names: &[&str]) -> Vec<Key> {
    names
        .iter()
        .map(|name| Key::parse(name).expect("a default key name is valid"))
        .collect()
}

fn own_defaults(context: Context) -> Bindings {
    action::actions()
        .iter()
        .filter_map(|action| {
            let (_, names) = action.defaults.iter().find(|(c, _)| *c == context)?;
            Some((action, parse_default(names)))
        })
        .collect()
}

/// The default keys of a context. The session list has the keys of the list
/// and takes each key that it binds itself.
fn default_bindings(context: Context) -> Bindings {
    let own = own_defaults(context);
    if context == Context::Providers {
        // The provider sheet has the list keys of `list.up` to `list.cancel`.
        let mut bindings: Bindings = own_defaults(Context::List)
            .into_iter()
            .filter(|(action, _)| action.id.starts_with("list."))
            .collect();
        bindings.extend(own);
        return bindings;
    }
    if context != Context::Sessions {
        return own;
    }
    let taken: HashSet<Key> = own.iter().flat_map(|(_, keys)| keys.clone()).collect();
    let mut bindings: Bindings = own_defaults(Context::List)
        .into_iter()
        .map(|(action, keys)| (action, without(keys, &taken)))
        .collect();
    bindings.extend(own);
    bindings
}

fn without(keys: Vec<Key>, taken: &HashSet<Key>) -> Vec<Key> {
    keys.into_iter()
        .filter(|key| !taken.contains(key))
        .collect()
}

/// The defaults of `context` with the entries of the user applied.
fn bindings(context: Context, user: &KeyEntries, notes: &mut Vec<Note>) -> Bindings {
    let name = context.name();
    let mut entries: Bindings = Vec::new();
    'entries: for (id, names) in user {
        let Some(action) = action::action(id) else {
            notes.push(Note::warning(format!("keys.{name}: unknown action {id}")));
            continue;
        };
        let mut keys = Vec::new();
        for text in names {
            match Key::parse(text) {
                Ok(key) if keys.contains(&key) => {}
                Ok(key) => keys.push(key),
                Err(_) => {
                    notes.push(Note::warning(format!(
                        "keys.{name}: {id}: invalid key name {text}"
                    )));
                    continue 'entries;
                }
            }
        }
        entries.push((action, keys));
    }
    // A key that the user binds loses its default action.
    let bound: HashSet<Key> = entries.iter().flat_map(|(_, keys)| keys.clone()).collect();
    // One key for two actions runs none of them.
    let mut users: BTreeMap<Key, Vec<&str>> = BTreeMap::new();
    for (action, keys) in &entries {
        for key in keys {
            users.entry(*key).or_default().push(action.id);
        }
    }
    let clashes: HashSet<Key> = users
        .iter()
        .filter(|(_, ids)| ids.len() > 1)
        .map(|(key, ids)| {
            notes.push(Note::warning(format!(
                "keys.{name}: {key} is bound to {}",
                ids.join(" and ")
            )));
            *key
        })
        .collect();
    let replaced: HashSet<&str> = entries.iter().map(|(action, _)| action.id).collect();
    let mut result: Bindings = default_bindings(context)
        .into_iter()
        .filter(|(action, _)| !replaced.contains(action.id))
        .map(|(action, keys)| (action, without(keys, &bound)))
        .collect();
    result.extend(
        entries
            .into_iter()
            .map(|(action, keys)| (action, without(keys, &clashes))),
    );
    result
}

/// `app.cancel_or_quit` always has a key.
fn keep_quit_key(bindings: &mut Bindings, notes: &mut Vec<Note>) {
    let has_key = bindings
        .iter()
        .any(|(action, keys)| action.id == CANCEL_OR_QUIT && !keys.is_empty());
    if has_key {
        return;
    }
    let key = Key::ctrl('c');
    for (action, keys) in bindings.iter_mut() {
        if action.id == CANCEL_OR_QUIT {
            keys.push(key);
        } else {
            keys.retain(|other| *other != key);
        }
    }
    notes.push(Note::warning(format!(
        "keys.global: {CANCEL_OR_QUIT} has no key: {key} stays"
    )));
}
