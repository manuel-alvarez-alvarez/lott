//! Pure rules and data types for the `prompt-attachments` capability.
//!
//! Covers file mentions, query matching and 4-key ordering, MIME lookup,
//! RFC 3986 `file://` URIs, image format detection and size formatting,
//! bracketed paste path cleaning, prompt block assembly and user message chip
//! formatting. File system and clipboard I/O stay in `lott-host`.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use crate::composer::{self, ChipKind, Draft, Segment};
use crate::model::{ContentBlock, ResourceBody, SessionId};
use crate::settings::Embed;

/// Maximum number of entries kept by the file index.
pub const INDEX_LIMIT: usize = 100_000;

/// Minimum age of a completed file index before `@` triggers a background refresh.
pub const INDEX_REFRESH_AGE: Duration = Duration::from_secs(5);

/// Maximum wait time for a clipboard image read.
pub const CLIPBOARD_TIMEOUT: Duration = Duration::from_secs(2);

/// Maximum number of rows shown by the mention popup, including status banners.
pub const MENTION_POPUP_MAX_ROWS: usize = 8;

/// Banner shown while the first file index build is running.
pub const INDEXING_BANNER: &str = "Indexing";

/// Banner shown below the rows while the file index is at [`INDEX_LIMIT`].
pub const TOO_MANY_FILES_BANNER: &str = "Too many files · type a longer path";

/// Line shown when no entry matches and no initial build is running.
pub const NO_FILE_MATCHES: &str = "No file matches";

/// Footer message when the agent cannot take images or is not connected.
pub const AGENT_NO_IMAGES: &str = "The agent does not take images";

/// Footer message when the clipboard has no image or times out.
pub const NO_CLIPBOARD_IMAGE: &str = "No image in the clipboard";

/// Footer message on Linux when neither `wl-paste` nor `xclip` is available.
pub const INSTALL_CLIPBOARD_PROGRAM: &str = "Install wl-paste or xclip to paste images";

/// Footer message when clipboard image data is not PNG, JPEG, GIF or WebP.
pub const UNSUPPORTED_IMAGE: &str = "Not a supported image";

/// One file or directory entry in the file index.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IndexEntry {
    /// Path relative to the run directory, or absolute for an additional
    /// directory. Directory paths end with `/`.
    pub path: String,
    /// Absolute path on disk.
    pub absolute_path: PathBuf,
    /// Whether this entry is a directory.
    pub is_dir: bool,
    /// Whether the entry (or any ancestor inside its indexed root) starts with `.`.
    pub hidden: bool,
}

/// Request from [`crate::State`] to the host layer to build the file index or
/// read one directory when the index is at [`INDEX_LIMIT`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum IndexRequest {
    /// Walk `run_dir` and `additional_dirs` in the background.
    Build {
        generation: u64,
        run_dir: PathBuf,
        additional_dirs: Vec<PathBuf>,
    },
    /// Read the single directory named by `dir_prefix` (ending with `/`) while
    /// the index is at the limit.
    ReadDir {
        generation: u64,
        run_dir: PathBuf,
        additional_dirs: Vec<PathBuf>,
        dir_prefix: String,
    },
}

/// Asynchronous event from the host file index back to [`crate::State`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum IndexEvent {
    /// Incremental entries discovered during a build.
    Batch {
        generation: u64,
        entries: Vec<IndexEntry>,
    },
    /// The build completed.
    Finished {
        generation: u64,
        entries: Vec<IndexEntry>,
        at_limit: bool,
    },
    /// Entries of one directory read at the index limit.
    DirEntries {
        generation: u64,
        dir_prefix: String,
        entries: Vec<IndexEntry>,
    },
}

/// View model of the open mention popup.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MentionList {
    pub query: String,
    pub rows: Vec<IndexEntry>,
    pub selected: usize,
    /// `true` while the first index build is still running (never during refresh).
    pub indexing: bool,
    /// `true` while the index stopped at [`INDEX_LIMIT`].
    pub at_limit: bool,
}

/// Outcome of reading an image from the system clipboard (`prompt.paste_image`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ClipboardImageOutcome {
    /// Raw bytes read from the clipboard.
    Image(Arc<[u8]>),
    /// The clipboard holds an image, but not PNG, JPEG, GIF or WebP.
    UnsupportedFormat,
    /// The clipboard has no image, or the clipboard program timed out.
    NoImage,
    /// On Linux, `wl-paste` (Wayland) or `xclip` (X11) is not installed.
    NoProgram,
}

/// Request from [`crate::State`] to inspect a bracketed paste that cleaned to
/// one absolute path.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PasteRequest {
    /// Original raw text of the bracketed paste.
    pub raw: String,
    /// Cleaned absolute path to test on disk.
    pub path: PathBuf,
    /// Maximum allowed image byte size from settings.
    pub max_image_bytes: u64,
}

/// Result of inspecting a cleaned pasted path on disk.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PastedPathOutcome {
    /// The path does not exist or cannot be inspected: insert `raw` as text.
    NotFound { raw: String },
    /// The path points to an existing supported image file.
    Image {
        mime_type: String,
        size: u64,
        /// Raw image bytes when `size <= max_image_bytes`.
        data: Option<Arc<[u8]>>,
    },
    /// The path points to an existing file or directory that is not a supported image.
    File {
        raw: String,
        path: PathBuf,
        is_dir: bool,
    },
}

/// One mention chip awaiting file-system resolution at submit time.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MentionTarget {
    /// The display path shown in the chip (without `@`).
    pub display_path: String,
    /// Absolute path on disk.
    pub absolute_path: PathBuf,
    /// Whether the chip was created for a directory.
    pub is_dir: bool,
}

/// Result of resolving one [`MentionTarget`] on disk at submit time.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MentionResolution {
    /// Regular file embedded as UTF-8 text (`resource` block).
    Embedded {
        uri: String,
        mime_type: Option<String>,
        text: String,
    },
    /// Regular file linked as a `resource_link` block.
    Link {
        name: String,
        uri: String,
        size: Option<u64>,
        mime_type: Option<String>,
    },
    /// Directory linked as a `resource_link` block without `size` or `mimeType`.
    Directory { name: String, uri: String },
    /// File or directory no longer exists on disk at submit time.
    NotFound,
}

/// Request from [`crate::State`] to resolve the mention chips of a submitted
/// draft on disk before sending `session/prompt`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PendingPrompt {
    pub session: SessionId,
    pub draft: Draft,
    pub targets: Vec<MentionTarget>,
    pub embed: Embed,
    pub embed_max_bytes: u64,
    pub can_embed: bool,
}

/// Resolved mention files for a [`PendingPrompt`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResolvedPrompt {
    pub session: SessionId,
    pub draft: Draft,
    pub resolutions: Vec<MentionResolution>,
}

/// Output of [`build_prompt_content`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BuiltPrompt {
    /// Content blocks in draft order, ready for `ModelCommand::Prompt`.
    pub blocks: Vec<ContentBlock>,
    /// History entry text (paste chips expanded, mention/image chips as labels,
    /// invisible characters removed).
    pub history_text: String,
    /// Number of invisible characters removed from text and paste chips.
    pub invisible_removed: usize,
    /// Display paths of mention chips that did not exist at submit time.
    pub missing_files: Vec<String>,
}

/// Lookup the IANA MIME type for `path` from its file extension
/// (case-insensitive), by the MIME type table of `prompt-attachments`.
pub fn mime_for_path(path: &Path) -> Option<&'static str> {
    let ext = path.extension()?.to_str()?;
    match ext.to_ascii_lowercase().as_str() {
        "txt" => Some("text/plain"),
        "md" => Some("text/markdown"),
        "html" | "htm" => Some("text/html"),
        "css" => Some("text/css"),
        "csv" => Some("text/csv"),
        "js" | "mjs" => Some("text/javascript"),
        "json" => Some("application/json"),
        "xml" => Some("application/xml"),
        "yaml" | "yml" => Some("application/yaml"),
        "toml" => Some("application/toml"),
        "pdf" => Some("application/pdf"),
        "svg" => Some("image/svg+xml"),
        "png" => Some("image/png"),
        "jpg" | "jpeg" => Some("image/jpeg"),
        "gif" => Some("image/gif"),
        "webp" => Some("image/webp"),
        _ => None,
    }
}

/// Build an RFC 3986 `file://` URI for an absolute `path`.
///
/// Percent-encodes every byte not permitted in an RFC 3986 path segment (`/`
/// and `pchar`). When `is_dir` is `true`, ensures the URI ends with `/`.
pub fn file_uri(path: &Path, is_dir: bool) -> String {
    let raw = path_bytes(path);
    let mut uri = String::with_capacity(7 + raw.len() + 1);
    uri.push_str("file://");
    for &byte in raw {
        if is_rfc3986_path_byte(byte) {
            uri.push(byte as char);
        } else {
            let _ = write!(uri, "%{byte:02X}");
        }
    }
    if is_dir && !uri.ends_with('/') {
        uri.push('/');
    }
    uri
}

#[cfg(unix)]
fn path_bytes(path: &Path) -> &[u8] {
    use std::os::unix::ffi::OsStrExt;
    path.as_os_str().as_bytes()
}

#[cfg(not(unix))]
fn path_bytes(path: &Path) -> &[u8] {
    path.to_str().map_or(&[], str::as_bytes)
}

/// Whether `byte` is allowed unencoded in an RFC 3986 path (`/` or `pchar`).
fn is_rfc3986_path_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric()
        || matches!(
            byte,
            b'/' | b'-'
                | b'.'
                | b'_'
                | b'~'
                | b'!'
                | b'$'
                | b'&'
                | b'\''
                | b'('
                | b')'
                | b'*'
                | b'+'
                | b','
                | b';'
                | b'='
                | b':'
                | b'@'
        )
}

/// Detect one of the four supported image formats from the leading bytes.
pub fn detect_image_mime(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("image/png")
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some("image/jpeg")
    } else if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        Some("image/gif")
    } else if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        Some("image/webp")
    } else {
        None
    }
}

/// Format a byte count as MiB (divided by 1 048 576), rounded up to one decimal
/// place, omitting `.0` when the tenth is zero.
pub fn format_image_mb(bytes: u64) -> String {
    const MIB: u128 = 1_048_576;
    let tenths = (u128::from(bytes) * 10).div_ceil(MIB);
    let whole = tenths / 10;
    let frac = tenths % 10;
    if frac == 0 {
        whole.to_string()
    } else {
        format!("{whole}.{frac}")
    }
}

/// Format the footer message for an image exceeding `attachments.image_max_bytes`.
pub fn image_too_large_message(bytes: u64, limit: u64) -> String {
    format!(
        "Image too large ({} MB, limit {} MB)",
        format_image_mb(bytes),
        format_image_mb(limit)
    )
}

/// Format the footer message for one or more missing mentioned files at submit.
pub fn missing_files_message(missing: &[String]) -> Option<String> {
    match missing {
        [] => None,
        [only] => Some(format!("File not found: {only}")),
        [first, rest @ ..] => Some(format!("File not found: {first} and {} more", rest.len())),
    }
}

/// Clean a bracketed paste according to the path cleaning table of
/// `prompt-attachments`. Returns `Some(path)` only when the cleaned text is an
/// absolute path with no line break.
pub fn clean_pasted_path(raw: &str) -> Option<PathBuf> {
    let trimmed = raw.trim_matches(|c: char| c.is_whitespace() && !matches!(c, '\n' | '\r'));
    if trimmed.is_empty() || trimmed.contains(['\n', '\r']) {
        return None;
    }
    let cleaned = if let Some(inner) =
        strip_single_quote_pair(trimmed, '\'').or_else(|| strip_single_quote_pair(trimmed, '"'))
    {
        inner.to_owned()
    } else if let Some(rest) = trimmed.strip_prefix("file://") {
        percent_decode_utf8(rest)?
    } else {
        unescape_backslashes(trimmed)
    };
    if cleaned.is_empty() || cleaned.contains(['\n', '\r']) {
        return None;
    }
    let path = PathBuf::from(&cleaned);
    path.is_absolute().then_some(path)
}

fn strip_single_quote_pair(text: &str, quote: char) -> Option<&str> {
    let inner = text.strip_prefix(quote)?.strip_suffix(quote)?;
    (!inner.contains(quote)).then_some(inner)
}

fn percent_decode_utf8(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let hi = hex_value(bytes[i + 1])?;
            let lo = hex_value(bytes[i + 2])?;
            out.push((hi << 4) | lo);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

fn hex_value(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

fn unescape_backslashes(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            if let Some(next) = chars.next() {
                out.push(next);
            } else {
                out.push('\\');
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// Whether `path` is hidden (any segment starts with `.`).
pub fn is_hidden_path(path: &str) -> bool {
    path.split('/').any(|seg| seg.starts_with('.'))
}

/// Whether `query` explicitly requests hidden entries (any segment starts with `.`).
pub fn query_shows_hidden(query: &str) -> bool {
    query.split('/').any(|seg| seg.starts_with('.'))
}

/// Filter and order `entries` for `query`, applying the hidden-file rule,
/// case-insensitive subsequence matching, and the four-key ordering rule:
/// 1. Match starting at the first character of a path segment.
/// 2. Match fully inside the last path segment.
/// 3. Shorter path.
/// 4. Path order by character code.
pub fn match_and_sort_entries<'a>(entries: &'a [IndexEntry], query: &str) -> Vec<&'a IndexEntry> {
    let show_hidden = query_shows_hidden(query);
    if query.is_empty() {
        let mut matched: Vec<&IndexEntry> = entries
            .iter()
            .filter(|entry| show_hidden || !entry.hidden)
            .collect();
        matched.sort_by(|a, b| {
            a.path
                .len()
                .cmp(&b.path.len())
                .then_with(|| a.path.cmp(&b.path))
        });
        return matched;
    }

    let ascii_query: Option<Vec<u8>> = query
        .is_ascii()
        .then(|| query.bytes().map(|b| b.to_ascii_lowercase()).collect());
    let unicode_query: Vec<char> = if ascii_query.is_some() {
        Vec::new()
    } else {
        query.chars().flat_map(char::to_lowercase).collect()
    };

    let mut ranked: Vec<(bool, bool, usize, &IndexEntry)> = Vec::new();
    for entry in entries {
        if !show_hidden && entry.hidden {
            continue;
        }
        let path = entry.path.as_str();
        let matched = match &ascii_query {
            Some(q) if path.is_ascii() => score_ascii(path.as_bytes(), q),
            _ => {
                let q = if !unicode_query.is_empty() {
                    &unicode_query
                } else {
                    // ASCII query against non-ASCII path.
                    return match_and_sort_unicode(entries, query, show_hidden);
                };
                score_unicode(path, q)
            }
        };
        if let Some((seg_start, last_seg)) = matched {
            ranked.push((!seg_start, !last_seg, path.chars().count(), entry));
        }
    }
    ranked.sort_by(|a, b| {
        a.0.cmp(&b.0)
            .then_with(|| a.1.cmp(&b.1))
            .then_with(|| a.2.cmp(&b.2))
            .then_with(|| a.3.path.cmp(&b.3.path))
    });
    ranked.into_iter().map(|(_, _, _, entry)| entry).collect()
}

fn match_and_sort_unicode<'a>(
    entries: &'a [IndexEntry],
    query: &str,
    show_hidden: bool,
) -> Vec<&'a IndexEntry> {
    let q: Vec<char> = query.chars().flat_map(char::to_lowercase).collect();
    let mut ranked: Vec<(bool, bool, usize, &IndexEntry)> = Vec::new();
    for entry in entries {
        if !show_hidden && entry.hidden {
            continue;
        }
        if let Some((seg_start, last_seg)) = score_unicode(&entry.path, &q) {
            ranked.push((!seg_start, !last_seg, entry.path.chars().count(), entry));
        }
    }
    ranked.sort_by(|a, b| {
        a.0.cmp(&b.0)
            .then_with(|| a.1.cmp(&b.1))
            .then_with(|| a.2.cmp(&b.2))
            .then_with(|| a.3.path.cmp(&b.3.path))
    });
    ranked.into_iter().map(|(_, _, _, entry)| entry).collect()
}

fn subseq_ascii(haystack: &[u8], needle: &[u8]) -> bool {
    if needle.is_empty() {
        return true;
    }
    let mut ni = 0;
    for &b in haystack {
        if b.to_ascii_lowercase() == needle[ni] {
            ni += 1;
            if ni == needle.len() {
                return true;
            }
        }
    }
    false
}

fn score_ascii(path: &[u8], query: &[u8]) -> Option<(bool, bool)> {
    if !subseq_ascii(path, query) {
        return None;
    }
    let first = query[0];
    let mut seg_start = false;
    let mut at_start = true;
    for (i, &b) in path.iter().enumerate() {
        if b == b'/' {
            at_start = true;
            continue;
        }
        if at_start {
            at_start = false;
            if b.to_ascii_lowercase() == first && subseq_ascii(&path[i + 1..], &query[1..]) {
                seg_start = true;
                break;
            }
        }
    }
    let trimmed = path.strip_suffix(b"/").unwrap_or(path);
    let last_segment = match trimmed.iter().rposition(|&b| b == b'/') {
        Some(pos) => &trimmed[pos + 1..],
        None => trimmed,
    };
    let in_last = subseq_ascii(last_segment, query);
    Some((seg_start, in_last))
}

fn subseq_unicode(haystack: &str, needle: &[char]) -> bool {
    if needle.is_empty() {
        return true;
    }
    let mut ni = 0;
    for c in haystack.chars().flat_map(char::to_lowercase) {
        if c == needle[ni] {
            ni += 1;
            if ni == needle.len() {
                return true;
            }
        }
    }
    false
}

fn score_unicode(path: &str, query: &[char]) -> Option<(bool, bool)> {
    if !subseq_unicode(path, query) {
        return None;
    }
    let first = query[0];
    let mut seg_start = false;
    let mut at_start = true;
    for (byte_idx, c) in path.char_indices() {
        if c == '/' {
            at_start = true;
            continue;
        }
        if at_start {
            at_start = false;
            let mut lower = c.to_lowercase();
            if lower.next() == Some(first)
                && lower.next().is_none()
                && subseq_unicode(&path[byte_idx + c.len_utf8()..], &query[1..])
            {
                seg_start = true;
                break;
            }
        }
    }
    let trimmed = path.strip_suffix('/').unwrap_or(path);
    let last_segment = trimmed.rsplit('/').next().unwrap_or(trimmed);
    let in_last = subseq_unicode(last_segment, query);
    Some((seg_start, in_last))
}

/// Assemble the prompt [`ContentBlock`] list, history text, invisible character
/// count, and missing-file paths from `draft` and its resolved mention files.
///
/// `resolutions` must match the order of [`ChipKind::Mention`] chips in `draft`.
pub fn build_prompt_content(draft: &Draft, resolutions: &[MentionResolution]) -> BuiltPrompt {
    let mut blocks = Vec::new();
    let mut current_text = String::new();
    let mut history_text = String::new();
    let mut invisible_removed = 0usize;
    let mut missing_files = Vec::new();
    let mut mention_idx = 0usize;

    let flush_text = |blocks: &mut Vec<ContentBlock>, text: &mut String| {
        if !text.trim().is_empty() {
            blocks.push(ContentBlock::Text(std::mem::take(text)));
        } else {
            text.clear();
        }
    };

    for segment in draft.segments() {
        match segment {
            Segment::Text(text) => {
                let (cleaned, removed) = composer::remove_invisible(text);
                invisible_removed += removed;
                current_text.push_str(&cleaned);
                history_text.push_str(&cleaned);
            }
            Segment::Chip(chip) => match &chip.kind {
                ChipKind::Paste { text, .. } => {
                    let (cleaned, removed) = composer::remove_invisible(text);
                    invisible_removed += removed;
                    current_text.push_str(&cleaned);
                    history_text.push_str(&cleaned);
                }
                ChipKind::Mention { display_path, .. } => {
                    history_text.push_str(&chip.label);
                    let resolution = resolutions
                        .get(mention_idx)
                        .unwrap_or(&MentionResolution::NotFound);
                    mention_idx += 1;
                    match resolution {
                        MentionResolution::Embedded {
                            uri,
                            mime_type,
                            text,
                        } => {
                            flush_text(&mut blocks, &mut current_text);
                            blocks.push(ContentBlock::Resource {
                                uri: uri.clone(),
                                mime_type: mime_type.clone(),
                                body: ResourceBody::Text(text.clone()),
                            });
                        }
                        MentionResolution::Link {
                            name,
                            uri,
                            size,
                            mime_type,
                        } => {
                            flush_text(&mut blocks, &mut current_text);
                            blocks.push(ContentBlock::ResourceLink {
                                name: name.clone(),
                                title: None,
                                description: None,
                                uri: uri.clone(),
                                size: *size,
                                mime_type: mime_type.clone(),
                            });
                        }
                        MentionResolution::Directory { name, uri } => {
                            flush_text(&mut blocks, &mut current_text);
                            blocks.push(ContentBlock::ResourceLink {
                                name: name.clone(),
                                title: None,
                                description: None,
                                uri: uri.clone(),
                                size: None,
                                mime_type: None,
                            });
                        }
                        MentionResolution::NotFound => {
                            missing_files.push(display_path.clone());
                            current_text.push_str(&chip.label);
                        }
                    }
                }
                ChipKind::Image {
                    mime_type, data, ..
                } => {
                    history_text.push_str(&chip.label);
                    flush_text(&mut blocks, &mut current_text);
                    blocks.push(ContentBlock::Image {
                        mime_type: mime_type.clone(),
                        size: data.len() as u64,
                        data: Some(Arc::clone(data)),
                    });
                }
            },
        }
    }
    flush_text(&mut blocks, &mut current_text);

    BuiltPrompt {
        blocks,
        history_text,
        invisible_removed,
        missing_files,
    }
}

/// Collect the [`MentionTarget`]s of `draft`, in order, resolving relative paths
/// against `run_dir`.
pub fn mention_targets(draft: &Draft, run_dir: &Path) -> Vec<MentionTarget> {
    draft
        .chips()
        .into_iter()
        .filter_map(|chip| match &chip.kind {
            ChipKind::Mention {
                display_path,
                absolute_path,
                is_dir,
            } => {
                let abs = absolute_path.clone().unwrap_or_else(|| {
                    let trimmed = display_path.strip_suffix('/').unwrap_or(display_path);
                    let candidate = Path::new(trimmed);
                    if candidate.is_absolute() {
                        candidate.to_path_buf()
                    } else {
                        run_dir.join(candidate)
                    }
                });
                Some(MentionTarget {
                    display_path: display_path.clone(),
                    absolute_path: abs,
                    is_dir: *is_dir,
                })
            }
            _ => None,
        })
        .collect()
}

/// Render the chips and text of a user message from its content blocks, never
/// exposing embedded file text or raw image bytes.
pub fn user_message_text(content: &[ContentBlock], session_cwd: Option<&Path>) -> String {
    let mut out = String::new();
    let mut image_count = 0u32;
    for block in content {
        match block {
            ContentBlock::Text(text) => out.push_str(text),
            ContentBlock::ResourceLink { name, uri, .. } => {
                if let Some(chip) = file_uri_chip(uri, session_cwd) {
                    out.push_str(&chip);
                } else {
                    out.push_str(&format!("@{name}"));
                }
            }
            ContentBlock::Resource { uri, .. } => {
                if let Some(chip) = file_uri_chip(uri, session_cwd) {
                    out.push_str(&chip);
                }
            }
            ContentBlock::Image { .. } => {
                image_count += 1;
                let _ = write!(out, "[Image #{image_count}]");
            }
            ContentBlock::Audio { .. } | ContentBlock::Unsupported { .. } => {}
        }
    }
    out
}

fn file_uri_chip(uri: &str, session_cwd: Option<&Path>) -> Option<String> {
    let rest = uri.strip_prefix("file://")?;
    let decoded = percent_decode_utf8(rest)?;
    let is_dir = decoded.ends_with('/');
    let trimmed = decoded.strip_suffix('/').unwrap_or(&decoded);
    let path = Path::new(trimmed);
    let display = if let Some(cwd) = session_cwd
        && let Ok(rel) = path.strip_prefix(cwd)
    {
        let mut s = rel.to_string_lossy().into_owned();
        if is_dir && !s.ends_with('/') {
            s.push('/');
        }
        s
    } else {
        decoded
    };
    Some(format!("@{display}"))
}
