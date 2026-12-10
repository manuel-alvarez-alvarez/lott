//! The transcript viewer, its search, the copy actions, the export and the
//! actions that read the transcript. The capability `transcript` owns the rules.

use std::path::PathBuf;
use std::time::Instant;

use crate::model::{ContentBlock, Item, Session, SessionId, ToolContent};
use crate::shell::Overlay;
use crate::transcript::source::{self, ChildInfo};
use crate::transcript::viewer::{CodeList, Jump, MediaChoice, MediaList, Search};
use crate::transcript::{self, CursorMove, ViewerFrame, ViewerState};
use crate::{CopyRequest, Key, KeyCode, ModelCommand, State};

const NO_CODE_BLOCK: &str = "No code block here";
const NO_AGENT_MESSAGE: &str = "No agent message to copy";

/// A request to write the export text to a file. The host does the write.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExportRequest {
    pub text: String,
    /// The path that the user gave. With none, the file has the default name.
    pub path: Option<String>,
    pub session_id: String,
    /// The directory of the run.
    pub directory: PathBuf,
    pub home: Option<PathBuf>,
}

const NOTHING_TO_STOP: &str = "Nothing to stop here";
const CANNOT_STOP: &str = "The agent does not let you stop this";
const NO_SUBAGENT: &str = "No subagent here";
const NO_MEDIA: &str = "No media here";
const MEDIA_GONE: &str = "The data of this item is gone";
const MEDIA_TYPE: &str = "lott cannot open this type";
const MEDIA_FAILED: &str = "The system viewer did not open the file";

/// The extension of the file of a media type, or `None` for a type that
/// `lott` does not open.
fn media_extension(mime_type: &str) -> Option<&'static str> {
    let mime = mime_type.split(';').next().unwrap_or_default().trim();
    Some(match mime.to_ascii_lowercase().as_str() {
        "image/png" => "png",
        "image/jpeg" => "jpg",
        "image/gif" => "gif",
        "image/webp" => "webp",
        "audio/wav" => "wav",
        "audio/mpeg" => "mp3",
        "audio/ogg" => "ogg",
        _ => return None,
    })
}

/// The bytes of a media item that the host writes to a file in `media/` of
/// the cache directory, and opens with the system viewer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MediaRequest {
    pub data: std::sync::Arc<[u8]>,
    /// The extension of the file, from the media table.
    pub extension: &'static str,
}

/// The footer message of a copy of `text`.
fn copied(text: &str) -> String {
    match text.lines().count() {
        1 => "Copied 1 line".to_owned(),
        count => format!("Copied {count} lines"),
    }
}

impl State {
    /// The height of the area that an overlay takes: the screen less the
    /// composer, the footer rule and the footer.
    fn overlay_height(&self) -> u16 {
        let total = self.screen.rows;
        let footer = 2.min(total);
        let limit = crate::composer::row_limit(self.settings.composer.max_rows, total);
        let text_rows = if self.composer().is_empty() {
            1
        } else {
            let width = usize::from(self.screen.columns.saturating_sub(8)).max(1);
            self.composer().layout(width).rows.len().clamp(1, limit)
        };
        let composer_box = u16::try_from(text_rows)
            .unwrap_or(u16::MAX)
            .saturating_add(1)
            .min(total.saturating_sub(footer + 1));
        total.saturating_sub(footer + composer_box)
    }

    /// The rows of the viewer for items: its height less the title rule and
    /// the status row.
    pub(crate) fn viewer_rows(&self) -> usize {
        usize::from(self.overlay_height()).saturating_sub(2).max(1)
    }

    fn child_info(&self) -> impl Fn(&SessionId) -> Option<(Option<String>, Option<String>)> + '_ {
        |id| {
            self.sessions
                .get(id)
                .map(|child| (child.title.clone(), child.description.clone()))
        }
    }

    /// Whether the item of the cursor is a Subagent item. With `or_call`, a
    /// tool call that holds a child session counts too.
    fn cursor_is_subagent(&self, or_call: bool) -> bool {
        let Some(session) = self.on_screen() else {
            return false;
        };
        let Some(index) = transcript::viewer_cursor(session) else {
            return false;
        };
        if let Item::Subagent(_) = &session.timeline.items()[index] {
            return true;
        }
        or_call
            && transcript::viewer_calls(session).into_iter().any(|index| {
                match &session.timeline.items()[index] {
                    Item::ToolCall(call) => call
                        .content
                        .iter()
                        .any(|content| matches!(content, ToolContent::Session(_))),
                    _ => false,
                }
            })
    }

    /// Whether the item under the item cursor has a forkable cursor.
    pub(crate) fn viewer_has_fork_point(&self) -> bool {
        self.on_screen()
            .is_some_and(|session| transcript::viewer_fork_point(session).is_some())
    }

    /// The stop of the tool call at the cursor: `None` when the cursor is not
    /// on a tool call, and `Some(None)` when the agent lets `lott` stop neither
    /// the tool call nor one of its display terminals.
    ///
    /// The tool call goes first. Then the first display terminal of the tool
    /// call that runs and that the agent lets `lott` stop.
    fn cursor_tool_call_stop(&self) -> Option<Option<ModelCommand>> {
        let session = self.on_screen()?;
        // An Explored row and a run row stand for their tool calls. On a run
        // row the open tool calls go first. On an Explored row the tool calls
        // that are not final go first.
        let mut ordered: Vec<&crate::model::ToolCall> =
            transcript::viewer_calls_open_first(session)
                .into_iter()
                .filter_map(|index| match &session.timeline.items()[index] {
                    Item::ToolCall(call) => Some(call),
                    _ => None,
                })
                .collect();
        if ordered.is_empty() {
            return None;
        }
        if !transcript::viewer_on_run(session) {
            ordered.sort_by_key(|call| call.status.is_final());
        }
        let stop = ordered.into_iter().find_map(|call| {
            if call.can_cancel {
                return Some(ModelCommand::CancelToolCall {
                    session: session.id.clone(),
                    tool_call: call.id.clone(),
                });
            }
            call.content.iter().find_map(|content| match content {
                ToolContent::Terminal(id) => session
                    .terminals
                    .get(id)
                    .filter(|terminal| terminal.can_cancel && terminal.exit.is_none())
                    .map(|_| ModelCommand::CancelTerminal {
                        session: session.id.clone(),
                        terminal: id.clone(),
                    }),
                _ => None,
            })
        });
        Some(stop)
    }

    /// The session on screen, the viewer state and the settings, as borrows that do not clash.
    pub(crate) fn viewer_parts(
        &mut self,
    ) -> Option<(&mut Session, &mut ViewerState, &crate::Settings)> {
        let child = self
            .child_view
            .clone()
            .filter(|id| self.sessions.get(id).is_some());
        let session = match child {
            Some(id) => self.sessions.get_mut(&id),
            None => self.sessions.visible_mut(),
        }?;
        Some((session, &mut self.viewer, &self.settings))
    }

    /// The export text of the visible session, or none when no session is visible.
    pub fn export_text(&self) -> Option<String> {
        let session = self.on_screen()?;
        let info = self.child_info();
        let child: ChildInfo<'_> = &info;
        Some(source::export_text(
            session,
            session.transcript.thoughts,
            child,
        ))
    }

    /// Open the viewer. With `search`, run it.
    pub(crate) fn open_viewer(&mut self, search: Option<&str>) {
        let rows = self.viewer_rows();
        let width = self.screen.columns;
        self.viewer = ViewerState::default();
        if let Some(session) = self.on_screen_mut() {
            transcript::viewer_open(session);
        }
        let mut viewer = std::mem::take(&mut self.viewer);
        if let Some(session) = self.on_screen() {
            viewer.go_to_end(session, &self.settings, width, rows);
        }
        self.viewer = viewer;
        self.views.open_overlay(Overlay::TranscriptViewer);
        if let Some(text) = search {
            self.run_search(text);
        }
    }

    /// `transcript.find`: with text, open the viewer with that search. With none, open the search input.
    pub(crate) fn find(&mut self, argument: &str) {
        let text = argument.trim();
        if text.is_empty() {
            self.open_viewer(None);
            self.viewer.input = Some(String::new());
        } else {
            self.open_viewer(Some(text));
        }
    }

    /// The frame of the viewer in an area of `width` by `height`.
    pub fn viewer_frame(&self, width: u16, height: u16) -> Option<ViewerFrame> {
        let Some(session) = self.on_screen() else {
            return Some(ViewerFrame {
                empty: true,
                fact: "item 0 of 0".to_owned(),
                ..ViewerFrame::default()
            });
        };
        let step = self.spinner_step(self.clock());
        let child_title =
            |id: &SessionId| self.sessions.get(id).and_then(|child| child.title.clone());
        Some(transcript::viewer::frame(
            &self.viewer,
            session,
            &self.settings,
            &child_title,
            self.face(step, self.clock()),
            width,
            height,
        ))
    }

    /// Whether the search input of the viewer is open.
    pub(crate) fn viewer_input_open(&self) -> bool {
        self.viewer.input.is_some()
    }

    /// Whether the list of code blocks of the viewer is open.
    pub(crate) fn viewer_list_open(&self) -> bool {
        self.viewer.list.is_some()
    }

    /// Whether the list of the media blocks of the viewer is open.
    pub(crate) fn viewer_media_open(&self) -> bool {
        self.viewer.media.is_some()
    }

    /// A key of the viewer, by the ID of its action.
    pub(crate) fn run_viewer(&mut self, id: &str) {
        let rows = self.viewer_rows();
        let width = self.screen.columns;
        let half = isize::try_from((rows / 2).max(1)).unwrap_or(1);
        let viewport = usize::from(self.transcript_height());
        let opts = self.transcript_render_options(self.screen.columns);
        if self.on_screen().is_none() {
            return;
        }
        match id {
            "view.up"
            | "view.down"
            | "view.top"
            | "view.bottom"
            | "view.previous_prompt"
            | "view.next_prompt"
            | "view.previous_tool"
            | "view.next_tool"
            | "view.toggle_item"
            | "view.toggle_all" => {
                let Some((session, viewer, settings)) = self.viewer_parts() else {
                    return;
                };
                match id {
                    "view.up" => transcript::viewer_move(session, CursorMove::Up(1)),
                    "view.down" => transcript::viewer_move(session, CursorMove::Down(1)),
                    "view.top" => transcript::viewer_move(session, CursorMove::Top),
                    "view.bottom" => transcript::viewer_move(session, CursorMove::Bottom),
                    "view.previous_prompt" => {
                        transcript::viewer::jump(session, Jump::Prompt, false)
                    }
                    "view.next_prompt" => transcript::viewer::jump(session, Jump::Prompt, true),
                    "view.previous_tool" => transcript::viewer::jump(session, Jump::Tool, false),
                    "view.next_tool" => transcript::viewer::jump(session, Jump::Tool, true),
                    "view.toggle_item" => transcript::viewer_toggle_item(session),
                    _ => transcript::viewer_toggle_all(session),
                }
                transcript::reanchor_on_resize(session, viewport, opts);
                if id == "view.bottom" {
                    viewer.go_to_end(session, settings, width, rows);
                }
                if let Some(cursor) = transcript::viewer_cursor(session) {
                    viewer.reveal_item(session, settings, width, rows, cursor);
                }
            }
            "view.half_up" | "view.half_down" => {
                let by = if id == "view.half_up" { -half } else { half };
                if let Some((session, viewer, settings)) = self.viewer_parts() {
                    viewer.scroll(session, settings, width, rows, by);
                }
            }
            "view.search" => self.viewer.input = Some(String::new()),
            "view.search_next" => self.step_match(true),
            "view.search_previous" => self.step_match(false),
            "view.copy_item" => self.copy_cursor_item(),
            "view.copy_code" => self.copy_code(),
            "view.open_editor" => {
                if let Some(text) = self.export_text() {
                    self.editor_request = Some(text);
                    self.editor_is_viewer = true;
                }
            }
            "view.cancel_item" => {
                if self.cursor_is_subagent(false) {
                    self.viewer_cancel_subagent();
                } else if let Some(stop) = self.cursor_tool_call_stop() {
                    match stop {
                        Some(command) => self.commands.push(command),
                        None => self.say(CANNOT_STOP.to_owned()),
                    }
                } else {
                    self.say(NOTHING_TO_STOP.to_owned());
                }
            }
            "view.open_media" => self.open_media(),
            "view.open_subagent" => {
                if self.cursor_is_subagent(true) {
                    self.viewer_open_subagent();
                } else {
                    self.say(NO_SUBAGENT.to_owned());
                }
            }
            _ => {}
        }
    }

    /// Run the search with `text`. An empty text removes the search.
    pub(crate) fn run_search(&mut self, text: &str) {
        if text.is_empty() {
            self.viewer.search = None;
            return;
        }
        let Some(session) = self.on_screen() else {
            return;
        };
        let matches = self.viewer.matches(session, text);
        let cursor = transcript::viewer_cursor(session).unwrap_or(0);
        let current = matches
            .iter()
            .copied()
            .find(|found| found.item >= cursor)
            .or_else(|| matches.first().copied());
        self.viewer.search = Some(Search {
            text: text.to_owned(),
            current,
        });
        if let Some(found) = current {
            self.go_to_match(found);
        }
    }

    /// Move the cursor to the item of `found` and bring the match in view.
    fn go_to_match(&mut self, found: transcript::viewer::Match) {
        let rows = self.viewer_rows();
        let width = self.screen.columns;
        let viewport = usize::from(self.transcript_height());
        let opts = self.transcript_render_options(self.screen.columns);
        let text = self
            .viewer
            .search
            .as_ref()
            .map(|search| search.text.clone())
            .unwrap_or_default();
        let Some((session, viewer, settings)) = self.viewer_parts() else {
            return;
        };
        transcript::viewer::open_for_match(session, found);
        transcript::set_stop(
            session,
            transcript::Stop {
                item: found.item,
                explored: false,
            },
        );
        transcript::reanchor_on_resize(session, viewport, opts);
        let matches = viewer.matches(session, &text);
        let row =
            transcript::viewer::match_row(viewer, session, settings, width, found, &matches, &text);
        match row {
            Some(row) => viewer.reveal_row(session, settings, width, rows, row),
            None => viewer.reveal_item(session, settings, width, rows, found.item),
        }
    }

    /// `view.search_next` and `view.search_previous`.
    fn step_match(&mut self, forward: bool) {
        let Some(search) = self.viewer.search.clone() else {
            return;
        };
        let Some(session) = self.on_screen() else {
            return;
        };
        let matches = self.viewer.matches(session, &search.text);
        let (Some(current), false) = (search.current, matches.is_empty()) else {
            return;
        };
        let at = matches
            .iter()
            .position(|found| *found >= current)
            .unwrap_or(matches.len() - 1);
        let exact = matches.get(at) == Some(&current);
        let next = if forward {
            if exact { (at + 1) % matches.len() } else { at }
        } else {
            (at + matches.len() - 1) % matches.len()
        };
        let found = matches[next];
        if let Some(search) = self.viewer.search.as_mut() {
            search.current = Some(found);
        }
        self.go_to_match(found);
    }

    /// A key while the search input is open.
    pub(crate) fn viewer_input_key(&mut self, key: Key, now: Instant) {
        if key == Key::ctrl('c') {
            self.viewer.input = None;
            let armed = self.quit_armed.take();
            self.cancel_or_quit(armed, now);
            return;
        }
        match key.code {
            KeyCode::Esc => self.viewer.input = None,
            KeyCode::Backspace => {
                if let Some(input) = self.viewer.input.as_mut() {
                    input.pop();
                }
            }
            KeyCode::Enter => {
                let text = self.viewer.input.take().unwrap_or_default();
                self.run_search(&text);
            }
            KeyCode::Char(_) | KeyCode::Space => {
                if let (Some(ch), Some(input)) = (key.text(), self.viewer.input.as_mut()) {
                    input.push(ch);
                }
            }
            _ => {}
        }
    }

    /// A key while the list of code blocks is open.
    pub(crate) fn viewer_list_key(&mut self, key: Key, now: Instant) {
        if key == Key::ctrl('c') {
            self.viewer.list = None;
            let armed = self.quit_armed.take();
            self.cancel_or_quit(armed, now);
            return;
        }
        let Some(list) = self.viewer.list.as_mut() else {
            return;
        };
        match key.code {
            KeyCode::Esc => self.viewer.list = None,
            KeyCode::Up | KeyCode::Char('k') => list.selected = list.selected.saturating_sub(1),
            KeyCode::Down | KeyCode::Char('j') => {
                list.selected = (list.selected + 1).min(list.blocks.len().saturating_sub(1));
            }
            KeyCode::Enter => {
                if let Some(list) = self.viewer.list.take()
                    && let Some(block) = list.blocks.get(list.selected)
                {
                    self.copy_text(block.code.clone());
                }
            }
            _ => {}
        }
    }

    fn copy_text(&mut self, text: String) {
        self.pending_copy = Some(CopyRequest {
            label: copied(&text),
            text,
        });
    }

    /// The source text of the item of the cursor. A folded run row has the
    /// content of each of its tool calls, in order.
    fn cursor_source(&self) -> Option<String> {
        let session = self.on_screen()?;
        let info = self.child_info();
        let child: ChildInfo<'_> = &info;
        if transcript::viewer_on_run(session) {
            let texts: Vec<String> = transcript::viewer_calls(session)
                .into_iter()
                .filter_map(|index| session.timeline.items().get(index))
                .filter_map(|item| source::copy_item(item, session, child))
                .filter(|text| !text.is_empty())
                .collect();
            return Some(texts.join("\n"));
        }
        let cursor = transcript::viewer_cursor(session)?;
        let item = session.timeline.items().get(cursor)?;
        source::copy_item(item, session, child)
    }

    /// `view.copy_item`.
    fn copy_cursor_item(&mut self) {
        if let Some(text) = self.cursor_source() {
            self.copy_text(text);
        }
    }

    /// The media blocks of the item of the cursor.
    fn cursor_media(&self) -> Vec<MediaChoice> {
        let Some(session) = self.on_screen() else {
            return Vec::new();
        };
        // A folded run row has no media of its own.
        if transcript::viewer_on_run(session) {
            return Vec::new();
        }
        let Some(item) = transcript::viewer_cursor(session)
            .and_then(|index| session.timeline.items().get(index))
        else {
            return Vec::new();
        };
        let mut blocks: Vec<&ContentBlock> = Vec::new();
        match item {
            Item::Message(message) => blocks.extend(&message.content),
            Item::ToolCall(call) => {
                blocks.extend(call.content.iter().filter_map(|content| match content {
                    ToolContent::Content(block) => Some(block),
                    _ => None,
                }));
            }
            _ => {}
        }
        blocks
            .into_iter()
            .filter_map(|block| match block {
                ContentBlock::Image {
                    mime_type,
                    size,
                    data,
                } => Some((false, mime_type, size, data)),
                ContentBlock::Audio {
                    mime_type,
                    size,
                    data,
                } => Some((true, mime_type, size, data)),
                _ => None,
            })
            .map(|(audio, mime_type, size, data)| MediaChoice {
                audio,
                mime_type: mime_type.clone(),
                size: *size,
                data: data.clone(),
            })
            .collect()
    }

    /// `view.open_media`.
    fn open_media(&mut self) {
        let mut choices = self.cursor_media();
        match choices.len() {
            0 => self.say(NO_MEDIA.to_owned()),
            1 => self.open_choice(&choices.remove(0)),
            _ => {
                self.viewer.media = Some(MediaList {
                    choices,
                    selected: 0,
                });
            }
        }
    }

    /// Ask the host to open one media block with the system viewer.
    fn open_choice(&mut self, choice: &MediaChoice) {
        let Some(extension) = media_extension(&choice.mime_type) else {
            self.say(MEDIA_TYPE.to_owned());
            return;
        };
        match &choice.data {
            Some(data) => {
                self.media_request = Some(MediaRequest {
                    data: data.clone(),
                    extension,
                });
            }
            None => self.say(MEDIA_GONE.to_owned()),
        }
    }

    /// A key while the list of media blocks is open.
    pub(crate) fn viewer_media_key(&mut self, key: Key, now: Instant) {
        if key == Key::ctrl('c') {
            self.viewer.media = None;
            let armed = self.quit_armed.take();
            self.cancel_or_quit(armed, now);
            return;
        }
        let Some(list) = self.viewer.media.as_mut() else {
            return;
        };
        match key.code {
            KeyCode::Esc => self.viewer.media = None,
            KeyCode::Up | KeyCode::Char('k') => list.selected = list.selected.saturating_sub(1),
            KeyCode::Down | KeyCode::Char('j') => {
                list.selected = (list.selected + 1).min(list.choices.len().saturating_sub(1));
            }
            KeyCode::Enter => {
                if let Some(list) = self.viewer.media.take()
                    && let Some(choice) = list.choices.get(list.selected)
                {
                    self.open_choice(choice);
                }
            }
            _ => {}
        }
    }

    /// Take the media item that the host must open with the system viewer.
    pub fn take_media_request(&mut self) -> Option<MediaRequest> {
        self.media_request.take()
    }

    /// The system viewer started or failed.
    pub(crate) fn media_opened(&mut self, outcome: crate::OpenOutcome) {
        if outcome == crate::OpenOutcome::Failed {
            self.say(MEDIA_FAILED.to_owned());
        }
    }

    /// `view.copy_code`.
    fn copy_code(&mut self) {
        let blocks = self
            .cursor_source()
            .map(|text| source::code_blocks(&text))
            .unwrap_or_default();
        match blocks.len() {
            0 => self.say(NO_CODE_BLOCK.to_owned()),
            1 => self.copy_text(blocks[0].code.clone()),
            _ => {
                self.viewer.list = Some(CodeList {
                    blocks,
                    selected: 0,
                })
            }
        }
    }

    /// `transcript.copy_last`.
    pub(crate) fn copy_last(&mut self) {
        match self.on_screen().and_then(source::last_agent_message) {
            Some(text) => self.copy_text(text),
            None => self.say(NO_AGENT_MESSAGE.to_owned()),
        }
    }

    /// `transcript.export`: ask the host to write the export text.
    pub(crate) fn export(&mut self, argument: &str) {
        let Some(text) = self.export_text() else {
            return;
        };
        let Some(session) = self.on_screen() else {
            return;
        };
        let path = argument.trim();
        self.export_request = Some(ExportRequest {
            text,
            path: (!path.is_empty()).then(|| path.to_owned()),
            session_id: session.id.0.clone(),
            directory: self.directory.clone(),
            home: self.home.clone(),
        });
    }

    /// Take the request to write the export text to a file.
    pub fn take_export_request(&mut self) -> Option<ExportRequest> {
        self.export_request.take()
    }
}
