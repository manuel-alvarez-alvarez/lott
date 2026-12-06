//! The chips of a draft.
//!
//! A chip is one character of the draft text from a private-use range. It is
//! one unit for each cursor action and each delete action. The draft keeps the
//! chip that the character stands for.

use std::path::PathBuf;
use std::sync::Arc;

/// The first character of the range that stands for chips.
pub(super) const CHIP_BASE: u32 = 0xF0000;
/// The last character of the range that stands for chips.
const CHIP_LAST: u32 = 0xFFFFD;

/// Whether `c` stands for a chip in the text of a draft.
pub fn is_chip_char(c: char) -> bool {
    (CHIP_BASE..=CHIP_LAST).contains(&(c as u32))
}

/// The kind of a chip.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ChipKind {
    /// A large paste. It keeps the number and the full text of the paste.
    Paste { number: u32, text: String },
    /// A file or directory mention. The `prompt-attachments` capability makes it.
    Mention {
        /// The display path (relative to the run directory, or absolute for an
        /// additional directory). Directories end with `/`.
        display_path: String,
        /// The absolute path on disk when known.
        absolute_path: Option<PathBuf>,
        /// Whether the entry is a directory.
        is_dir: bool,
    },
    /// An image. The `prompt-attachments` capability makes it.
    Image {
        /// The 1-based image chip number in the draft.
        number: u32,
        /// The detected MIME type (`image/png`, `image/jpeg`, `image/gif`, `image/webp`).
        mime_type: String,
        /// The raw bytes of the image, read at attach time.
        data: Arc<[u8]>,
    },
}

/// A chip in a draft.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chip {
    pub kind: ChipKind,
    /// The text that the chip shows, and that a history entry holds for it
    /// when it is not a paste.
    pub label: String,
}

impl Chip {
    /// The chip of a paste of `text`, with the number `number`.
    pub fn paste(number: u32, text: &str) -> Self {
        let lines = count_lines(text);
        let label = if lines >= 2 {
            format!("[Pasted #{number} +{lines} lines]")
        } else {
            format!("[Pasted #{number} {} chars]", text.chars().count())
        };
        Chip {
            kind: ChipKind::Paste {
                number,
                text: text.to_owned(),
            },
            label,
        }
    }

    /// A mention chip that shows `label` (such as `@src/main.rs`).
    pub fn mention(label: &str) -> Self {
        let display_path = label.strip_prefix('@').unwrap_or(label).to_owned();
        let is_dir = display_path.ends_with('/');
        Chip {
            kind: ChipKind::Mention {
                display_path,
                absolute_path: None,
                is_dir,
            },
            label: label.to_owned(),
        }
    }

    /// A mention chip for a resolved entry of the file index or a dropped path.
    pub fn mention_entry(display_path: &str, absolute_path: PathBuf, is_dir: bool) -> Self {
        let display_path = if is_dir && !display_path.ends_with('/') {
            format!("{display_path}/")
        } else {
            display_path.to_owned()
        };
        let label = format!("@{display_path}");
        Chip {
            kind: ChipKind::Mention {
                display_path,
                absolute_path: Some(absolute_path),
                is_dir,
            },
            label,
        }
    }

    /// An image chip that shows `label` (such as `[Image #1]`), with no bytes.
    pub fn image(label: &str) -> Self {
        let number = label
            .strip_prefix("[Image #")
            .and_then(|s| s.strip_suffix(']'))
            .and_then(|s| s.parse().ok())
            .unwrap_or(1);
        Chip {
            kind: ChipKind::Image {
                number,
                mime_type: String::new(),
                data: Arc::from([]),
            },
            label: label.to_owned(),
        }
    }

    /// An image chip carrying its detected MIME type and raw image bytes.
    pub fn image_data(number: u32, mime_type: &str, data: Arc<[u8]>) -> Self {
        Chip {
            kind: ChipKind::Image {
                number,
                mime_type: mime_type.to_owned(),
                data,
            },
            label: format!("[Image #{number}]"),
        }
    }

    /// The text of the chip in a prompt and in a history entry: the full text
    /// of a paste, or the label of another chip.
    pub fn entry_text(&self) -> &str {
        match &self.kind {
            ChipKind::Paste { text, .. } => text,
            ChipKind::Mention { .. } | ChipKind::Image { .. } => &self.label,
        }
    }
}

/// The line count of `text`: its number of line breaks, plus 1 when the last
/// line has no line break at its end.
pub fn count_lines(text: &str) -> usize {
    let breaks = text.matches('\n').count();
    breaks + usize::from(!text.is_empty() && !text.ends_with('\n'))
}
