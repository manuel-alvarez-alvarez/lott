//! The action registry: each thing that the user can do, with one ID.
//!
//! The `commands` capability owns the registry. The palette, the slash list,
//! the key map and the help read it.

mod table;

use table::ACTIONS;

/// The context of a view that has the focus. The `keymap` capability owns
/// the contexts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Context {
    Global,
    Composer,
    List,
    Popup,
    Sessions,
    Providers,
    Dialog,
    Confirm,
    Form,
    Viewer,
    Review,
}

impl Context {
    /// Each context, the `global` context first.
    pub const ALL: [Context; 11] = [
        Context::Global,
        Context::Composer,
        Context::List,
        Context::Popup,
        Context::Sessions,
        Context::Providers,
        Context::Dialog,
        Context::Confirm,
        Context::Form,
        Context::Viewer,
        Context::Review,
    ];

    /// The name in the table `[keys.<context>]` of the configuration file.
    pub fn name(self) -> &'static str {
        match self {
            Context::Global => "global",
            Context::Composer => "composer",
            Context::List => "list",
            Context::Popup => "popup",
            Context::Sessions => "sessions",
            Context::Providers => "providers",
            Context::Dialog => "dialog",
            Context::Confirm => "confirm",
            Context::Form => "form",
            Context::Viewer => "viewer",
            Context::Review => "review",
        }
    }

    pub fn from_name(name: &str) -> Option<Context> {
        Context::ALL.into_iter().find(|c| c.name() == name)
    }

    /// Whether a key that makes a character puts it in a text.
    pub(crate) fn takes_text(self) -> bool {
        matches!(
            self,
            Context::Composer | Context::List | Context::Popup | Context::Sessions
        )
    }
}

/// One action.
#[derive(Debug, PartialEq, Eq)]
pub struct Action {
    /// A stable ID of the form `<area>.<verb>`.
    pub id: &'static str,
    /// One line.
    pub description: &'static str,
    /// The slash name of a client command, with the `/`.
    pub slash: Option<&'static str>,
    /// What the client command takes after its slash name.
    pub argument: Option<&'static str>,
    /// Whether the action is a row of the client command table. The palette
    /// lists these actions.
    pub command: bool,
    /// The default keys of the action in each context.
    pub defaults: &'static [(Context, &'static [&'static str])],
}

impl Action {
    /// The context whose keys the palette and the help show for the action.
    pub fn home(&self) -> Context {
        self.defaults
            .first()
            .map_or(Context::Global, |(context, _)| *context)
    }
}

/// The ID of the action that clears, interrupts or quits.
pub const CANCEL_OR_QUIT: &str = "app.cancel_or_quit";

/// The ID of the action that quits `lott`.
pub const QUIT: &str = "app.quit";

/// The ID of the action that closes the top view or interrupts the turn.
pub const INTERRUPT: &str = "app.interrupt";

/// The ID of the action that draws each cell of the screen again.
pub const REDRAW: &str = "app.redraw";

/// The ID of the action that stops `lott` as a job of the shell.
pub const SUSPEND: &str = "app.suspend";

/// Each action, in the order of the tables of the specs.
pub fn actions() -> &'static [Action] {
    ACTIONS
}

/// The action with `id`.
pub fn action(id: &str) -> Option<&'static Action> {
    ACTIONS.iter().find(|action| action.id == id)
}
