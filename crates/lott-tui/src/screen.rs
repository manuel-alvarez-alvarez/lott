//! The view. It reads the state and does not change it.

use lott_core::{AgentFailure, Connection, FailureKind, State};
use ratatui::Frame;
use ratatui::layout::{Constraint, Layout};
use ratatui::style::Stylize;
use ratatui::text::{Line, Text};
use ratatui::widgets::{Paragraph, Wrap};

/// Draw `state` on the full frame.
pub fn view(state: &State, frame: &mut Frame) {
    let [title, body, hint] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Min(0),
        Constraint::Length(1),
    ])
    .areas(frame.area());
    frame.render_widget(Line::from("lott").bold(), title);
    frame.render_widget(
        Paragraph::new(connection(state.connection())).wrap(Wrap { trim: false }),
        body,
    );
    frame.render_widget(Line::from("Ctrl+C: quit").dim(), hint);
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
