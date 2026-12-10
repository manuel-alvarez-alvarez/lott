//! The source text of items: what the copy actions, the export and the
//! search read. The capability `transcript` owns the export table.

use std::path::Path;

use crate::model::{
    CompactionStatus, ContentBlock, Diff, Item, Message, MessageKind, NoteKind, Session, SessionId,
    Severity, ToolCall, ToolContent, ToolStatus,
};
use crate::safety::DisplayOptions;
use crate::settings::{Detail, Thoughts};

use super::blocks::{
    ItemContext, Segment, format_file_chip, group_blocks, is_file_uri, render_item,
    render_non_text_block,
};
use super::diff::display_path;
use super::markdown::code_blocks_of;
use super::style::RenderOptions;
use super::tool::{ExploreRole, output_lines};

/// The width that a line of source gets: the lines do not wrap.
const SOURCE_WIDTH: usize = 4096;

/// The title and the description of a child session.
pub(crate) type ChildInfo<'a> = &'a dyn Fn(&SessionId) -> Option<(Option<String>, Option<String>)>;

/// One item in the export: its heading and its content.
pub(crate) struct Exported {
    /// The heading line, or none.
    pub heading: Option<String>,
    pub content: String,
}

fn options() -> RenderOptions {
    RenderOptions {
        width: SOURCE_WIDTH,
        ascii: false,
        icons: crate::icons::IconForm::Unicode,
        show_time: false,
        utc_offset: 0,
        syntax_highlight: false,
        diff_lines: usize::MAX,
        tool_output_lines: usize::MAX,
        failed_output_lines: usize::MAX,
        shell_output_lines: usize::MAX,
        review_key: None,
        spinner: None,
    }
}

/// Remove the characters that a terminal would act on. A line break and a tab stay.
pub(crate) fn sanitize(text: &str) -> String {
    text.chars()
        .filter(|c| !c.is_control() || *c == '\n' || *c == '\t')
        .collect()
}

/// The longest run of the character `fence` in `body`, for a fence that is longer.
fn fenced(info: &str, body: &str) -> String {
    let mut longest = 0usize;
    let mut run = 0usize;
    for c in body.chars() {
        if c == '`' {
            run += 1;
            longest = longest.max(run);
        } else {
            run = 0;
        }
    }
    let fence = "`".repeat((longest + 1).max(3));
    format!("{fence}{info}\n{body}\n{fence}")
}

/// The display line of a block that is not text.
fn block_line(block: &ContentBlock) -> String {
    render_non_text_block(block, Detail::Compact, options(), 0)
        .0
        .iter()
        .map(|row| row.plain_text())
        .collect::<Vec<_>>()
        .join("\n")
}

/// The Markdown source of blocks: the text, and the display line of each block that is not text.
pub(crate) fn blocks_source(blocks: &[ContentBlock]) -> String {
    let mut parts: Vec<String> = Vec::new();
    for segment in group_blocks(blocks) {
        match segment {
            Segment::Text(text) => parts.push(text),
            Segment::Block(block) => parts.push(block_line(block)),
        }
    }
    join_lines(parts)
}

/// Join the parts, one on each line.
fn join_lines(parts: Vec<String>) -> String {
    let mut out = String::new();
    for part in parts {
        if !out.is_empty() && !out.ends_with('\n') {
            out.push('\n');
        }
        out.push_str(&part);
    }
    out
}

pub(crate) fn user_source(message: &Message, cwd: Option<&Path>) -> String {
    let mut parts = Vec::new();
    let mut images = 0usize;
    for segment in group_blocks(&message.content) {
        match segment {
            Segment::Text(text) => parts.push(text),
            Segment::Block(ContentBlock::Image { .. }) => {
                images += 1;
                parts.push(format!("[Image #{images}]"));
            }
            Segment::Block(
                ContentBlock::ResourceLink { uri, .. } | ContentBlock::Resource { uri, .. },
            ) if is_file_uri(uri) => {
                parts.push(format_file_chip(uri, cwd, DisplayOptions::unicode()));
            }
            Segment::Block(block) => parts.push(block_line(block)),
        }
    }
    join_lines(parts)
}

fn status_word(status: ToolStatus) -> &'static str {
    match status {
        ToolStatus::Pending => "pending",
        ToolStatus::InProgress => "in progress",
        ToolStatus::Paused => "paused",
        ToolStatus::Completed => "completed",
        ToolStatus::Failed => "failed",
        ToolStatus::Cancelled => "cancelled",
        ToolStatus::Stopped => "stopped",
    }
}

fn diff_text(diff: &Diff, cwd: Option<&Path>) -> String {
    let path = display_path(&diff.path, cwd);
    let old_name = if diff.old_text.is_some() {
        format!("a/{path}")
    } else {
        "/dev/null".to_owned()
    };
    let new_name = format!("b/{path}");
    let old = diff.old_text.as_deref().unwrap_or_default();
    let unified = similar::TextDiff::from_lines(old, diff.new_text.as_str())
        .unified_diff()
        .context_radius(3)
        .header(&old_name, &new_name)
        .to_string();
    fenced("diff", unified.trim_end_matches('\n'))
}

/// The content items of a tool call, as the export writes them.
fn tool_content(call: &ToolCall, session: &Session, child: ChildInfo<'_>) -> Vec<String> {
    let cwd = session.cwd.as_deref();
    let mut parts = Vec::new();
    for content in &call.content {
        match content {
            ToolContent::Content(block) => parts.push(blocks_source(std::slice::from_ref(block))),
            ToolContent::Diff(diff) => parts.push(diff_text(diff, cwd)),
            ToolContent::Terminal(id) => {
                let mut text = String::new();
                if let Some(terminal) = session.terminals.get(id) {
                    if let Some(command) = &terminal.command {
                        text.push_str(&format!("$ {command}\n"));
                    }
                    text.push_str(&fenced("", &output_lines(terminal).join("\n")));
                }
                parts.push(text);
            }
            ToolContent::Session(id) => {
                let title = child(id).and_then(|(title, _)| title);
                parts.push(format!(
                    "[Subagent: {}]",
                    title.unwrap_or_else(|| id.0.clone())
                ));
            }
            ToolContent::Patch(patch) => {
                if let Some(text) = &patch.patch {
                    parts.push(fenced("diff", text.text.trim_end_matches('\n')));
                } else {
                    for change in &patch.changes {
                        parts.push(format!(
                            "{} {}",
                            change.operation,
                            display_path(&change.path, cwd)
                        ));
                    }
                }
            }
            ToolContent::Unsupported { type_name } => {
                parts.push(format!("[Unsupported content: {type_name}]"));
            }
        }
    }
    parts
}

/// The output of a tool call as plain lines: the text of its content and
/// the output of its terminals, or else its raw output.
pub(crate) fn output_text(call: &ToolCall, session: &Session) -> Vec<String> {
    let mut lines = Vec::new();
    for content in &call.content {
        match content {
            ToolContent::Content(block) => {
                let text = sanitize(&blocks_source(std::slice::from_ref(block)));
                lines.extend(text.split('\n').map(str::to_owned));
            }
            ToolContent::Terminal(id) => {
                if let Some(terminal) = session.terminals.get(id) {
                    lines.extend(output_lines(terminal));
                }
            }
            _ => {}
        }
    }
    if lines.is_empty()
        && let Some(raw) = &call.raw_output
    {
        lines.extend(sanitize(raw).lines().map(str::to_owned));
    }
    lines
}

fn severity_word(severity: &Severity) -> &str {
    match severity {
        Severity::Info => "info",
        Severity::Warning => "warning",
        Severity::Error => "error",
        Severity::Unknown(text) => text,
    }
}

/// The heading and the content of `item` in the export. An item that never
/// shows has none.
pub(crate) fn export_item(
    item: &Item,
    session: &Session,
    child: ChildInfo<'_>,
) -> Option<Exported> {
    let some = |heading: String, content: String| {
        Some(Exported {
            heading: Some(heading),
            content,
        })
    };
    match item {
        Item::Message(message) => match message.kind {
            MessageKind::User => some(
                "## You".into(),
                user_source(message, session.cwd.as_deref()),
            ),
            MessageKind::Agent => some("## Agent".into(), blocks_source(&message.content)),
            MessageKind::Thought => some("## Thought".into(), blocks_source(&message.content)),
        },
        Item::ToolCall(call) => {
            let mut parts = vec![format!("Status: {}", status_word(call.status))];
            parts.extend(tool_content(call, session, child));
            some(format!("## Tool: {}", call.label()), join_lines(parts))
        }
        Item::Subagent(id) => {
            let (title, description) = child(id).unwrap_or_default();
            some(
                format!("## Subagent: {}", title.unwrap_or_else(|| id.0.clone())),
                description.unwrap_or_default(),
            )
        }
        Item::SessionMessage(message) => {
            let name = |id: &Option<SessionId>| {
                id.as_ref().map_or_else(
                    || "unknown".to_owned(),
                    |id| {
                        child(id)
                            .and_then(|(title, _)| title)
                            .unwrap_or_else(|| id.0.clone())
                    },
                )
            };
            let line = format!(
                "From {} to {}",
                name(&message.sender),
                name(&message.recipient)
            );
            some(
                "## Message".into(),
                join_lines(vec![line, blocks_source(&message.content)]),
            )
        }
        Item::Compaction(compaction) => {
            let status = match &compaction.status {
                CompactionStatus::InProgress | CompactionStatus::Unknown(_) => {
                    "Compacting context".to_owned()
                }
                CompactionStatus::Completed => "Context compacted".to_owned(),
                CompactionStatus::Failed => {
                    match compaction.error.as_deref().filter(|e| !e.is_empty()) {
                        Some(error) => format!("Compaction failed: {error}"),
                        None => "Compaction failed".to_owned(),
                    }
                }
                CompactionStatus::Cancelled => "Compaction cancelled".to_owned(),
            };
            some(
                "## Compaction".into(),
                join_lines(vec![status, blocks_source(&compaction.summary)]),
            )
        }
        Item::Notice(notice) => {
            let mut parts = vec![format!(
                "{}: {}",
                severity_word(&notice.severity),
                notice.title
            )];
            if let Some(description) = &notice.description {
                parts.push(description.clone());
            }
            some("## Notice".into(), join_lines(parts))
        }
        Item::ShellCommand(command) => {
            let first = command.command.lines().next().unwrap_or_default();
            let output: Vec<String> = command
                .output
                .lines()
                .iter()
                .map(|line| line.plain_text())
                .collect();
            some(format!("## Shell: {first}"), fenced("", &output.join("\n")))
        }
        Item::Note(note) => {
            let _ = matches!(note.kind, NoteKind::Information);
            some("## Note".into(), note.text.clone())
        }
    }
}

/// The source text that `view.copy_item` copies: the content of the export,
/// with no heading. For a tool call it has no status line.
pub(crate) fn copy_item(item: &Item, session: &Session, child: ChildInfo<'_>) -> Option<String> {
    let text = match item {
        Item::ToolCall(call) => join_lines(tool_content(call, session, child)),
        other => export_item(other, session, child)?.content,
    };
    Some(sanitize(&text))
}

/// Whether `item` shows as a thought: a thought, or a tool call of kind `think`.
pub(crate) fn is_thought(item: &Item) -> bool {
    match item {
        Item::Message(message) => message.kind == MessageKind::Thought,
        Item::ToolCall(call) => call.kind == crate::model::ToolKind::Think,
        _ => false,
    }
}

/// The export text of a session: the title line, then each item.
pub(crate) fn export_text(session: &Session, thoughts: Thoughts, child: ChildInfo<'_>) -> String {
    let title = match session.title.as_deref().filter(|t| !t.is_empty()) {
        Some(title) => format!("# {}", title.lines().next().unwrap_or_default()),
        None => format!("# lott session {}", session.id.0),
    };
    let mut out = title;
    out.push('\n');
    for item in session.timeline.items() {
        if thoughts == Thoughts::Hidden && is_thought(item) {
            continue;
        }
        let Some(exported) = export_item(item, session, child) else {
            continue;
        };
        out.push('\n');
        if let Some(heading) = exported.heading {
            out.push_str(&heading);
            out.push_str("\n\n");
        }
        out.push_str(exported.content.trim_end_matches('\n'));
        out.push('\n');
    }
    sanitize(&out)
}

/// The Markdown source of the last agent message of the session.
pub(crate) fn last_agent_message(session: &Session) -> Option<String> {
    session
        .timeline
        .items()
        .iter()
        .rev()
        .find_map(|item| match item {
            Item::Message(message) if message.kind == MessageKind::Agent => {
                Some(sanitize(&blocks_source(&message.content)))
            }
            _ => None,
        })
}

/// One fenced code block of an item.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct CodeBlock {
    pub label: String,
    pub code: String,
}

/// The code blocks in `text`: each fenced block and each indented block.
pub(crate) fn code_blocks(text: &str) -> Vec<CodeBlock> {
    code_blocks_of(text)
        .into_iter()
        .map(|(label, code)| CodeBlock { label, code })
        .collect()
}

/// The lines that the search reads for `item`: the lines of full detail, with
/// no wrap. It reads a folded thought and not a thought in the `hidden` mode.
/// In quiet detail a tool call is a child row of a run row: its lines are the
/// lines of a shown child row, also for a `think` tool call.
pub(crate) fn search_lines(
    item: &Item,
    session: &Session,
    thoughts: Thoughts,
    detail: Detail,
) -> Vec<String> {
    let child = detail == Detail::Quiet && matches!(item, Item::ToolCall(_));
    if thoughts == Thoughts::Hidden && is_thought(item) && !child {
        return Vec::new();
    }
    let role = if child {
        ExploreRole::Member {
            first: 0,
            last: 0,
            open: true,
            run: true,
        }
    } else {
        ExploreRole::Outside
    };
    let ctx = ItemContext {
        session,
        session_cwd: session.cwd.as_deref(),
        terminals: &session.terminals,
        child_title: &|_| None,
        children: &session.child_summaries,
        message_label: &|_| "Session message".to_owned(),
        thoughts: Thoughts::Shown,
        detail: Detail::Full,
        role,
        band_diff: None,
        now: None,
        thought_streams: false,
        dimmed: false,
        spinner_step: None,
        fork_facts: false,
        fork: None,
        options: options(),
    };
    render_item(item, ctx)
        .iter()
        .map(|row| row.plain_text())
        .collect()
}
