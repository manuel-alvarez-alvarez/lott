//! The view. It reads the state and does not change it.

use lott_core::State;
use ratatui::Frame;
use ratatui::layout::{Constraint, Layout};
use ratatui::style::Stylize;
use ratatui::text::Line;

/// Draw `state` on the full frame.
pub fn view(_state: &State, frame: &mut Frame) {
    let [title, _body, hint] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Min(0),
        Constraint::Length(1),
    ])
    .areas(frame.area());
    frame.render_widget(Line::from("lott").bold(), title);
    frame.render_widget(Line::from("Ctrl+C: quit").dim(), hint);
}
