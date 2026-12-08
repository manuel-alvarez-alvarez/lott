//! A custom theme with an RGB value for each role, for the tests of the
//! planes, the canvas and the bands. Its values are the dark values of the
//! former theme `duet`.

use lott_core::theme::{ThemeEntry, ThemeFile, ThemeSource};

/// The name of the custom theme.
pub const NAME: &str = "rgb";

/// The value of each role.
const COLOURS: [(&str, &str); 45] = [
    ("text", "#e4e6e9"),
    ("text_dim", "#90959d"),
    ("accent", "#3fd6a0 bold"),
    ("user", "#ffffff"),
    ("user_background", "#1f2227"),
    ("agent", "#e4e6e9"),
    ("thought", "#bcc1c8 italic"),
    ("success", "#7fd896"),
    ("warning", "#ffb02e"),
    ("error", "#f58a84"),
    ("info", "#8fc0ef"),
    ("border", "#90959d"),
    ("border_focus", "#3fd6a0 bold"),
    ("selection_background", "#24272c"),
    ("selection_text", "#ffffff"),
    ("match_background", "#4f4318"),
    ("match_current_background", "#15573f"),
    ("diff_added", "#9ae0ad"),
    ("diff_removed", "#f5a3a3"),
    ("diff_added_background", "#15281d"),
    ("diff_removed_background", "#2f1a1c"),
    ("diff_added_word_background", "#234a32"),
    ("diff_removed_word_background", "#552a2d"),
    ("diff_context", "#90959d"),
    ("mode_default", "#90959d"),
    ("mode_other", "#ffb02e"),
    ("shell", "#c9b2f5"),
    ("code_background", "#18191c"),
    ("link", "#8fc0ef underline"),
    ("syntax_keyword", "#c9b2f5"),
    ("syntax_string", "#a9d6a0"),
    ("syntax_comment", "#90959d"),
    ("syntax_number", "#e9c48a"),
    ("syntax_type", "#8fd9c4"),
    ("syntax_function", "#8fc0ef"),
    ("syntax_constant", "#e9c48a"),
    ("syntax_operator", "#e4e6e9"),
    ("syntax_punctuation", "#90959d"),
    ("canvas_background", "#111214"),
    ("thought_background", "#18191c"),
    ("attention", "#ffb02e bold"),
    ("attention_background", "#201a10"),
    ("avatar", "#3fd6a0 bold"),
    ("gutter", "#90959d"),
    ("tool_text", "#90959d"),
];

/// The file `themes/rgb.toml`.
pub fn file() -> ThemeFile {
    ThemeFile {
        name: NAME.into(),
        source: Ok(ThemeSource {
            base: Some("dark".into()),
            colours: COLOURS
                .iter()
                .map(|(role, value)| ((*role).to_owned(), ThemeEntry::Text((*value).to_owned())))
                .collect(),
        }),
    }
}
