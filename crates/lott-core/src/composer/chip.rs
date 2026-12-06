//! The chips of a draft.
//!
//! A chip is one character of the draft text from a private-use range. It is
//! one unit for each cursor action and each delete action. The draft keeps the
//! chip that the character stands for.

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
    /// A file mention. The `prompt-attachments` capability makes it.
    Mention,
    /// An image. The `prompt-attachments` capability makes it.
    Image,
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

    /// A mention chip that shows `label`.
    pub fn mention(label: &str) -> Self {
        Chip {
            kind: ChipKind::Mention,
            label: label.to_owned(),
        }
    }

    /// An image chip that shows `label`.
    pub fn image(label: &str) -> Self {
        Chip {
            kind: ChipKind::Image,
            label: label.to_owned(),
        }
    }

    /// The text of the chip in a prompt and in a history entry: the full text
    /// of a paste, or the label of another chip.
    pub fn entry_text(&self) -> &str {
        match &self.kind {
            ChipKind::Paste { text, .. } => text,
            ChipKind::Mention | ChipKind::Image => &self.label,
        }
    }
}

/// The line count of `text`: its number of line breaks, plus 1 when the last
/// line has no line break at its end.
pub fn count_lines(text: &str) -> usize {
    let breaks = text.matches('\n').count();
    breaks + usize::from(!text.is_empty() && !text.ends_with('\n'))
}
