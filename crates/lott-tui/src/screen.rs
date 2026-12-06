//! The view. It reads the state and does not change it.

use lott_core::model::{Activity, Plan, Session};
use lott_core::shell::{Dialog, Overlay};
use lott_core::{AgentFailure, Connection, FailureKind, Note, NoteLevel, State};
use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::Stylize;
use ratatui::text::{Line, Text};
use ratatui::widgets::{Block, Clear, Paragraph, Wrap};

use crate::layout::{LiveArea, Regions};

/// The version of `lott`.
const VERSION: &str = env!("CARGO_PKG_VERSION");

/// The text of the footer after one `Ctrl+C`.
pub const QUIT_HINT: &str = "Ctrl+C again to quit";

/// The regions of the main screen of `state` on `area`.
pub fn regions(state: &State, area: Rect) -> Regions {
    layout(state, &live_area(state.visible()), area)
}

/// The regions for the rows of `live` that fit.
fn layout(state: &State, live: &LiveArea, area: Rect) -> Regions {
    let probe = Regions::new(area, text_rows(state), 0);
    let room = Regions::live_room(probe.transcript.height);
    let rows = u16::try_from(live.fit(room).len()).unwrap_or(u16::MAX);
    Regions::new(area, text_rows(state), rows)
}

/// Draw `state` on the full frame.
pub fn view(state: &State, frame: &mut Frame) {
    let live = live_area(state.visible());
    let regions = layout(state, &live, frame.area());
    let room = regions.live.height;

    let transcript = match state.visible() {
        // The transcript task draws the timeline here.
        Some(_) => Text::default(),
        None => start_view(state),
    };
    frame.render_widget(
        Paragraph::new(transcript).wrap(Wrap { trim: false }),
        regions.transcript,
    );
    let rows: Vec<Line> = live.fit(room).into_iter().map(Line::from).collect();
    frame.render_widget(Text::from(rows), regions.live);
    frame.render_widget(
        Paragraph::new(state.draft()).block(Block::bordered()),
        regions.composer,
    );
    if let Some(overlay) = state.views().overlay() {
        let area = regions.overlay();
        frame.render_widget(Clear, area);
        frame.render_widget(Block::bordered().title(overlay_title(overlay)), area);
    } else if let Some(dialog) = state.views().dialog() {
        // A dialog waits under an open overlay.
        let (title, lines) = dialog_text(dialog);
        let height = u16::try_from(lines.len()).unwrap_or(u16::MAX) + 2;
        let area = regions.dialog(height);
        frame.render_widget(Clear, area);
        frame.render_widget(
            Paragraph::new(lines)
                .wrap(Wrap { trim: false })
                .block(Block::bordered().title(title)),
            area,
        );
    }
    // The status line task draws the rest of the footer.
    if state.quit_hint() {
        frame.render_widget(Line::from(QUIT_HINT), regions.footer);
    }
}

/// The rows of text of the composer.
fn text_rows(state: &State) -> u16 {
    u16::try_from(state.draft().lines().count().clamp(1, 10)).unwrap_or(1)
}

/// The rows of the live area of the visible session. The task of each
/// capability gives the final text of its rows.
fn live_area(session: Option<&Session>) -> LiveArea {
    let Some(session) = session else {
        return LiveArea::default();
    };
    let status = (session.activity() != Activity::Idle).then(|| "Working".to_owned());
    let plan = session
        .plans
        .iter()
        .flat_map(|(_, plan)| match plan {
            Plan::Items(entries) => entries.iter().map(|e| e.content.clone()).collect(),
            _ => Vec::new(),
        })
        .collect();
    let queue = (1..=session.queue.len())
        .map(|n| format!("Queued {n}"))
        .collect();
    LiveArea {
        status,
        plan,
        queue,
        ..LiveArea::default()
    }
}

fn overlay_title(overlay: Overlay) -> &'static str {
    match overlay {
        Overlay::SessionList => "Sessions",
        Overlay::TranscriptViewer => "Transcript",
    }
}

fn dialog_text(dialog: Dialog) -> (&'static str, Vec<Line<'static>>) {
    match dialog {
        Dialog::Quit { working } => (
            "Quit",
            vec![
                Line::from(format!("Quit? Sessions that still work: {working}")),
                Line::from("y: quit  n: stay").dim(),
            ],
        ),
    }
}

/// The name and the version, the connection state, then each note.
fn start_view(state: &State) -> Text<'_> {
    let mut text = Text::from(Line::from(format!("lott {VERSION}")).bold());
    text.lines.extend(connection(state.connection()).lines);
    if let Connection::Connected { .. } = state.connection() {
        text.lines.push(Line::from("Starting session"));
    }
    if !state.notes().is_empty() {
        text.lines.push(Line::default());
    }
    text.lines.extend(state.notes().iter().map(note));
    text
}

fn note(note: &Note) -> Line<'_> {
    match note.level {
        NoteLevel::Warning => Line::from(format!("Warning: {}", note.text)).yellow(),
    }
}

/// The text of the connection state. The state holds only safe agent text.
fn connection(connection: &Connection) -> Text<'_> {
    match connection {
        Connection::Connecting => Text::from("Connecting"),
        Connection::Connected { name } => Text::from(format!("Connected: {name}")),
        Connection::Failed(failure) => failed(failure),
    }
}

fn failed(failure: &AgentFailure) -> Text<'_> {
    let summary = match &failure.kind {
        FailureKind::Start { program, error } => {
            format!("Agent failed to start: {program}: {error}")
        }
        FailureKind::Handshake { cause } => format!("Handshake failed: {cause}"),
        FailureKind::Exit(end) => format!("Agent exited: {end}"),
    };
    let mut lines = vec![Line::from(summary).red()];
    if !failure.error_output.is_empty() {
        lines.push(Line::default());
        lines.push(Line::from("Agent error output:").dim());
        lines.extend(
            failure
                .error_output
                .iter()
                .map(|line| Line::from(line.as_str())),
        );
    }
    Text::from(lines)
}
