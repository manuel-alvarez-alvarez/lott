//! The text of a turn: the elapsed time, the token counts and the note of the
//! stop reason.

use std::time::Duration;

use crate::agent::safe_text;
use crate::model::{ContentBlock, NoteKind, StopReason, TokenUse};

/// The first line of the prompt text that is not blank, or `(no text)` when
/// the prompt has no text.
pub fn prompt_preview(content: &[ContentBlock]) -> String {
    let mut text = String::new();
    for block in content {
        if let ContentBlock::Text(part) = block {
            text.push_str(part);
        }
    }
    text.lines()
        .find(|line| !line.trim().is_empty())
        .map(safe_text)
        .filter(|line| !line.trim().is_empty())
        .unwrap_or_else(|| "(no text)".to_owned())
}

/// The elapsed time of a turn: `12s`, `1m 02s` or `1h 01m 02s`.
pub fn format_elapsed(elapsed: Duration) -> String {
    let total = elapsed.as_secs();
    let (hours, minutes, seconds) = (total / 3600, total / 60 % 60, total % 60);
    if hours > 0 {
        format!("{hours}h {minutes:02}m {seconds:02}s")
    } else if minutes > 0 {
        format!("{minutes}m {seconds:02}s")
    } else {
        format!("{seconds}s")
    }
}

/// A token count: an integer under 1000, then thousands with `k`, then
/// millions with `M`. The decimal digit is rounded down.
pub fn format_tokens(count: u64) -> String {
    if count < 1_000 {
        count.to_string()
    } else if count < 1_000_000 {
        format!("{}.{}k", count / 1_000, count % 1_000 / 100)
    } else {
        format!("{}.{}M", count / 1_000_000, count % 1_000_000 / 100_000)
    }
}

/// The note that a turn end writes for `stop`, with its kind. `None`: no note.
pub fn stop_note(stop: Option<&StopReason>) -> Option<(NoteKind, String)> {
    let (kind, text) = match stop? {
        StopReason::EndTurn => return None,
        StopReason::MaxTokens => (NoteKind::Warning, "Stopped: token limit".to_owned()),
        StopReason::MaxTurnRequests => (NoteKind::Warning, "Stopped: request limit".to_owned()),
        StopReason::Refusal => (NoteKind::Warning, "The agent refused".to_owned()),
        StopReason::Cancelled => (NoteKind::Information, "Interrupted".to_owned()),
        StopReason::Error(Some(error)) => (
            NoteKind::Error,
            safe_text(&format!("Error {}: {}", error.code, error.message)),
        ),
        StopReason::Error(None) => (NoteKind::Error, "Error".to_owned()),
        StopReason::Other(name) => (NoteKind::Warning, safe_text(&format!("Stopped: {name}"))),
    };
    Some((kind, text))
}

/// The turn end row: the stop note, or `Done in`, then the elapsed time and
/// the tokens that the agent reported. The kind is the kind of the stop
/// reason. The kind `Summary` is an information row that has no stop note.
pub fn turn_end_row(
    stop: Option<&StopReason>,
    usage: Option<TokenUse>,
    elapsed: Duration,
) -> (NoteKind, String) {
    let time = format_elapsed(elapsed);
    let (kind, mut text) = match stop_note(stop) {
        Some((kind, note)) => (kind, format!("{note} · {time}")),
        None => (NoteKind::Summary, format!("Done in {time}")),
    };
    if let Some(usage) = usage {
        if let Some(input) = usage.input {
            text.push_str(&format!(" · {} in", format_tokens(input)));
        }
        if let Some(output) = usage.output {
            text.push_str(&format!(" · {} out", format_tokens(output)));
        }
    }
    (kind, text)
}
