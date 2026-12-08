//! The `icons` capability: the icon table, the icon form and the detection
//! of the terminals that bundle the Nerd Font symbols. It holds no terminal
//! type: `lott-tui` reads the environment and draws.

use crate::model::{ToolKind, ToolStatus};
use crate::settings::Icons;

/// The form of the icons: one column of the icon table.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum IconForm {
    Nerd,
    #[default]
    Unicode,
    Ascii,
}

impl IconForm {
    /// The form of a part of the screen that knows only `ui.ascii`.
    pub const fn plain(ascii: bool) -> IconForm {
        if ascii {
            IconForm::Ascii
        } else {
            IconForm::Unicode
        }
    }
}

macro_rules! icons {
    ($($variant:ident => $nerd:literal, $unicode:literal, $ascii:literal;)+) => {
        /// An icon: one meaning of the icon table.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum Icon {
            $($variant),+
        }

        impl Icon {
            /// Each icon, in the order of the icon table.
            pub const ALL: &'static [Icon] = &[$(Icon::$variant),+];

            /// The character of the icon in `form`. Each is one column wide.
            pub const fn glyph(self, form: IconForm) -> &'static str {
                match (self, form) {
                    $(
                        (Icon::$variant, IconForm::Nerd) => $nerd,
                        (Icon::$variant, IconForm::Unicode) => $unicode,
                        (Icon::$variant, IconForm::Ascii) => $ascii,
                    )+
                }
            }
        }
    };
}

icons! {
    User => "\u{F0013}", "»", ">";
    Agent => "\u{F167A}", "◇", "~";
    Thought => "\u{F1345}", "∴", ":";
    Question => "\u{F1739}", "?", "?";
    Permission => "\u{F0BC5}", "⚑", "!";
    ToolRead => "\u{F09EE}", "≡", "r";
    ToolEdit => "\u{F0CB6}", "✎", "e";
    ToolDelete => "\u{F09E7}", "⌫", "d";
    ToolMove => "\u{F1031}", "⇄", "m";
    ToolSearch => "\u{F0349}", "⌕", "s";
    ToolExecute => "\u{F07B7}", "▷", "$";
    ToolFetch => "\u{F059F}", "⇣", "f";
    ModeSwitch => "\u{F1396}", "◐", "%";
    ToolOther => "\u{F0BE0}", "•", "t";
    Subagent => "\u{F14DD}", "◈", "&";
    Image => "\u{F0976}", "▣", "i";
    Audio => "\u{F057E}", "♪", "a";
    ResourceLink => "\u{F03CC}", "↗", "^";
    Folded => "\u{F0142}", "▸", ">";
    Open => "\u{F0140}", "▾", "v";
    Send => "\u{F1165}", "⏎", "<";
    Pending => "\u{F0766}", "○", "o";
    InProgress => "\u{F0772}", "●", "*";
    Completed => "\u{F05E1}", "✓", "+";
    Failed => "\u{F015A}", "✗", "x";
    Cancelled => "\u{F073A}", "⊘", "-";
    Stopped => "\u{F0667}", "◌", ".";
    Paused => "\u{F03E6}", "‖", "=";
    Fork => "\u{F0617}", "⑂", "Y";
}

impl Icon {
    /// The icon of a tool kind.
    pub fn of_kind(kind: &ToolKind) -> Icon {
        match kind {
            ToolKind::Read => Icon::ToolRead,
            ToolKind::Edit => Icon::ToolEdit,
            ToolKind::Delete => Icon::ToolDelete,
            ToolKind::Move => Icon::ToolMove,
            ToolKind::Search => Icon::ToolSearch,
            ToolKind::Execute => Icon::ToolExecute,
            ToolKind::Fetch => Icon::ToolFetch,
            ToolKind::SwitchMode => Icon::ModeSwitch,
            _ => Icon::ToolOther,
        }
    }

    /// The icon of an Explored row: the icon of the kind `search`.
    pub const EXPLORED: Icon = Icon::ToolSearch;

    /// The icon of a status of a tool call or of an Explored row.
    pub const fn of_status(status: ToolStatus) -> Icon {
        match status {
            ToolStatus::Pending => Icon::Pending,
            ToolStatus::InProgress => Icon::InProgress,
            ToolStatus::Completed => Icon::Completed,
            ToolStatus::Failed => Icon::Failed,
            ToolStatus::Cancelled => Icon::Cancelled,
            ToolStatus::Stopped => Icon::Stopped,
            ToolStatus::Paused => Icon::Paused,
        }
    }
}

/// The variables of the environment that the icon detection reads.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct IconEnvironment {
    /// The variable `TERM_PROGRAM`.
    pub term_program: Option<String>,
    /// The variable `TERM`.
    pub term: Option<String>,
    /// The variable `KITTY_WINDOW_ID`.
    pub kitty_window_id: Option<String>,
    /// The variable `TMUX`.
    pub tmux: Option<String>,
}

impl IconEnvironment {
    /// Whether the environment names a terminal that bundles the Nerd Font
    /// symbols: Ghostty, kitty or WezTerm.
    fn bundles_nerd_font(&self) -> bool {
        let program = self.term_program.as_deref();
        let term = self.term.as_deref();
        matches!(program, Some("ghostty" | "WezTerm"))
            || matches!(term, Some("xterm-ghostty" | "xterm-kitty"))
            || self.kitty_window_id.is_some()
    }

    /// Whether `lott` runs inside tmux.
    fn in_tmux(&self) -> bool {
        self.tmux.is_some() || self.term_program.as_deref() == Some("tmux")
    }
}

/// The icon form of the settings `ui.icons` and `ui.ascii` in `environment`.
pub fn find_form(setting: Icons, ascii: bool, environment: &IconEnvironment) -> IconForm {
    if ascii {
        return IconForm::Ascii;
    }
    match setting {
        Icons::Nerd => IconForm::Nerd,
        Icons::Unicode => IconForm::Unicode,
        Icons::Auto if !environment.in_tmux() && environment.bundles_nerd_font() => IconForm::Nerd,
        Icons::Auto => IconForm::Unicode,
    }
}
