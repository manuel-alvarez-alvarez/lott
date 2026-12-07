//! The colour roles of the `themes` capability.

macro_rules! roles {
    ($($variant:ident => $name:literal),+ $(,)?) => {
        /// A colour role: one meaning of a colour on the screen.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum Role {
            $($variant),+
        }

        impl Role {
            /// Each role, in the order of the role table.
            pub const ALL: &'static [Role] = &[$(Role::$variant),+];

            /// The name of the role in a theme file.
            pub const fn name(self) -> &'static str {
                match self {
                    $(Role::$variant => $name),+
                }
            }

            /// The role that has `name`.
            pub fn from_name(name: &str) -> Option<Role> {
                match name {
                    $($name => Some(Role::$variant),)+
                    _ => None,
                }
            }
        }
    };
}

roles! {
    Text => "text",
    TextDim => "text_dim",
    Accent => "accent",
    User => "user",
    UserBackground => "user_background",
    Agent => "agent",
    Thought => "thought",
    Success => "success",
    Warning => "warning",
    Error => "error",
    Info => "info",
    Border => "border",
    BorderFocus => "border_focus",
    SelectionBackground => "selection_background",
    SelectionText => "selection_text",
    MatchBackground => "match_background",
    MatchCurrentBackground => "match_current_background",
    DiffAdded => "diff_added",
    DiffRemoved => "diff_removed",
    DiffAddedBackground => "diff_added_background",
    DiffRemovedBackground => "diff_removed_background",
    DiffAddedWordBackground => "diff_added_word_background",
    DiffRemovedWordBackground => "diff_removed_word_background",
    DiffContext => "diff_context",
    ModeDefault => "mode_default",
    ModeOther => "mode_other",
    Shell => "shell",
    CodeBackground => "code_background",
    Link => "link",
    SyntaxKeyword => "syntax_keyword",
    SyntaxString => "syntax_string",
    SyntaxComment => "syntax_comment",
    SyntaxNumber => "syntax_number",
    SyntaxType => "syntax_type",
    SyntaxFunction => "syntax_function",
    SyntaxConstant => "syntax_constant",
    SyntaxOperator => "syntax_operator",
    SyntaxPunctuation => "syntax_punctuation",
    CanvasBackground => "canvas_background",
    ThoughtBackground => "thought_background",
    Attention => "attention",
    AttentionBackground => "attention_background",
    Avatar => "avatar",
    Gutter => "gutter",
    ToolText => "tool_text",
}

impl Role {
    /// The number of roles.
    pub const COUNT: usize = Role::ALL.len();

    /// The position of the role in [`Role::ALL`].
    pub const fn index(self) -> usize {
        self as usize
    }

    /// Whether the colour of the role is a background colour.
    pub const fn is_background(self) -> bool {
        matches!(
            self,
            Role::UserBackground
                | Role::SelectionBackground
                | Role::MatchBackground
                | Role::MatchCurrentBackground
                | Role::DiffAddedBackground
                | Role::DiffRemovedBackground
                | Role::DiffAddedWordBackground
                | Role::DiffRemovedWordBackground
                | Role::CodeBackground
                | Role::CanvasBackground
                | Role::ThoughtBackground
                | Role::AttentionBackground
        )
    }
}
