use super::*;

/// Draw the permission dialog. The full view takes the screen above the footer.
pub(super) fn draw_permission(
    state: &State,
    layout: lott_core::PermissionLayout,
    regions: Regions,
    frame: &mut Frame,
) {
    let pal = Palette::of(state);
    let area = if regions.is_smallest() {
        regions.screen
    } else if layout.full {
        let screen = frame.area();
        Rect::new(
            screen.x,
            screen.y,
            screen.width,
            screen.height.saturating_sub(1),
        )
    } else {
        let rows = u16::try_from(layout.rows.len()).unwrap_or(u16::MAX);
        regions.dialog(rows.saturating_add(2))
    };
    frame.render_widget(Clear, area);
    let block = bordered(state).border_style(pal.text(Role::BorderFocus));
    let inner = block.inner(area);
    frame.render_widget(block, area);
    // The options of the dialog are the targets of a click.
    let options = layout
        .options
        .iter()
        .map(|option| {
            option.map(|(first, count)| {
                (
                    inner.y + u16::try_from(first).unwrap_or(u16::MAX),
                    u16::try_from(count).unwrap_or(u16::MAX),
                )
            })
        })
        .collect();
    crate::hits::set_dialog(crate::hits::DialogHit { area, options });
    let caret = layout.caret;
    let lines = styled_lines(state, layout.rows);
    frame.render_widget(Text::from(lines), inner);
    // The cursor of the terminal shows on the caret of a focused text field.
    if let Some((row, column)) = caret {
        let row = u16::try_from(row).unwrap_or(u16::MAX);
        let column = u16::try_from(column).unwrap_or(u16::MAX);
        if row < inner.height && column < inner.width {
            frame.set_cursor_position(Position::new(inner.x + column, inner.y + row));
        }
    }
}

pub(super) fn dialog_content(state: &State, dialog: Dialog) -> (&'static str, Vec<Line<'static>>) {
    let pal = Palette::of(state);
    match dialog {
        Dialog::Consent => {
            let mut lines: Vec<Line> = state
                .consent_lines()
                .unwrap_or_default()
                .into_iter()
                .map(Line::from)
                .collect();
            lines.push(Line::from("Enter: start  Esc: back").style(pal.dim()));
            ("Registry agent", lines)
        }
        Dialog::Confirm => (
            "Confirm",
            vec![
                Line::from(state.confirmation_text().unwrap_or_default().to_owned()),
                Line::from(ascii_form("y: yes · n: no", state.settings().ui.ascii))
                    .style(pal.dim()),
            ],
        ),
        Dialog::Rename => (
            "Title",
            vec![Line::from(
                state
                    .rename_input()
                    .map(|draft| draft.text().to_owned())
                    .unwrap_or_default(),
            )],
        ),
        Dialog::Quit { working } => (
            "Quit",
            vec![
                Line::from(format!("Quit? Sessions that still work: {working}")),
                Line::from("y: quit  n: stay").style(pal.dim()),
            ],
        ),
        Dialog::Restart { working } => (
            "Restart",
            vec![
                Line::from(format!(
                    "Restart the agent? Sessions that still work: {working}"
                )),
                Line::from("y: restart  n: keep the agent").style(pal.dim()),
            ],
        ),
        // The permission dialog has its own rows.
        Dialog::Permission => ("Permission", Vec::new()),
        Dialog::Question => ("Question", Vec::new()),
        Dialog::LoginCommand => ("Run this command to log in?", Vec::new()),
        Dialog::Logout => (
            "Log out",
            vec![
                Line::from(format!("Log out of {}?", state.agent_name())),
                Line::from(ascii_form("y: yes · n: no", state.settings().ui.ascii))
                    .style(pal.dim()),
            ],
        ),
    }
}

/// Draw the scrollable terminal login command confirmation dialog so every
/// wrapped command character and environment row is accessible before
/// confirmation, even on narrow or short screens.
pub(super) fn draw_login_confirm(state: &State, regions: Regions, frame: &mut Frame) {
    let pal = Palette::of(state);
    let Some(confirm) = state.login_confirm() else {
        return;
    };
    let ascii = state.settings().ui.ascii;
    let inner_width = usize::from(regions.composer.width.saturating_sub(2)).max(1);
    let layout = confirm.layout(inner_width, ascii);
    let requested = u16::try_from(layout.lines.len().saturating_add(1))
        .unwrap_or(u16::MAX)
        .saturating_add(2);
    let area = regions.dialog(requested);
    frame.render_widget(Clear, area);
    let block = bordered(state)
        .border_style(pal.text(Role::BorderFocus))
        .title(Line::styled(
            "Run this command to log in?",
            pal.text(Role::Accent),
        ));
    let inner = block.inner(area);
    frame.render_widget(block, area);
    if inner.width == 0 || inner.height == 0 {
        return;
    }

    let has_hint = inner.height >= 2;
    let body_height = if has_hint {
        usize::from(inner.height - 1)
    } else {
        usize::from(inner.height)
    };
    let total = layout.lines.len();
    let max_scroll = total.saturating_sub(body_height);
    let scroll_top = confirm.scroll.min(max_scroll);

    let selected_at = layout
        .lines
        .iter()
        .skip(scroll_top)
        .take(body_height)
        .position(|row| matches!(row.kind, LoginConfirmLineKind::Env { selected: true, .. }));
    let visible: Vec<Line<'static>> = layout
        .lines
        .into_iter()
        .skip(scroll_top)
        .take(body_height)
        .map(|row| {
            let line = Line::from(row.text);
            match row.kind {
                LoginConfirmLineKind::Command => line,
                LoginConfirmLineKind::Warning => line.style(pal.text(Role::Warning)),
                LoginConfirmLineKind::Env {
                    risky, selected, ..
                } => {
                    let line = if selected {
                        line.style(pal.selected())
                    } else if risky {
                        line.style(pal.text(Role::Warning))
                    } else {
                        line
                    };
                    mark_row(&pal, line, selected)
                }
            }
        })
        .collect();
    let body_area = Rect::new(
        inner.x,
        inner.y,
        inner.width,
        u16::try_from(body_height).unwrap_or(0),
    );
    frame.render_widget(Text::from(visible), body_area);
    if let Some(index) = selected_at {
        frame.set_cursor_position(Position::new(
            body_area.x,
            body_area.y + u16::try_from(index).unwrap_or(0),
        ));
    }

    if has_hint {
        let sep = if ascii { " - " } else { " · " };
        let hint = if total > body_height {
            let first = scroll_top + 1;
            let last = (scroll_top + body_height).min(total);
            let nav = if ascii {
                "Up/Down PgUp/PgDn"
            } else {
                "↑/↓ PgUp/PgDn"
            };
            if confirm.env.is_empty() {
                format!("{first}-{last}/{total}{sep}{nav}{sep}y/n")
            } else {
                format!("{first}-{last}/{total}{sep}{nav}{sep}Space{sep}y/n")
            }
        } else if confirm.env.is_empty() {
            format!("y: yes{sep}n: no")
        } else {
            format!("Space: toggle{sep}y: yes{sep}n: no")
        };
        let hint_text =
            truncate_to_width_ellipsis(&hint, usize::from(inner.width), display_options(state));
        let hint_area = Rect::new(inner.x, inner.y + inner.height - 1, inner.width, 1);
        frame.render_widget(Line::from(hint_text).style(pal.dim()), hint_area);
    }
}

/// The kind of a band: a request of the agent, or each other dialog.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BandKind {
    /// A permission request or a question, with its icon. It is amber.
    Request(lott_core::icons::Icon),
    /// A confirmation and each other dialog. It has no icon.
    Other,
}

/// A dialog band of the `app-shell` capability.
#[derive(Clone, Debug)]
pub struct Band {
    pub kind: BandKind,
    /// The title, in bold from column 4 of the title row.
    pub title: String,
    /// The position fact at the right edge of the title row, such as `1 of 1`.
    pub fact: Option<String>,
    /// The rows under the title row, from column 4.
    pub rows: Vec<Line<'static>>,
}

/// The lines of `band` on rows of `width` columns. Each row has the bar `▌`
/// (ASCII `|`) in column 0. The first row is the title row and the last row
/// is empty. A request band has the bar and the icon in the role `attention`
/// on `attention_background`. Each other band has the bar in the role
/// `border_focus` on `canvas_background`.
pub fn band_lines(state: &State, band: &Band, width: u16) -> Vec<Line<'static>> {
    let pal = Palette::of(state);
    let form = state.icon_form();
    let (mark, background, icon) = match band.kind {
        BandKind::Request(icon) => (
            Role::Attention,
            Role::AttentionBackground,
            Some(icon.glyph(form)),
        ),
        BandKind::Other => (Role::BorderFocus, Role::CanvasBackground, None),
    };
    let fill = pal.fill(background);
    let bar_glyph = if state.settings().ui.ascii {
        "|"
    } else {
        "▌"
    };
    let bar = || Some(Span::styled(bar_glyph, pal.on(mark, background)));
    let mut lines = vec![gutter_line(
        state,
        GutterRow {
            bar: bar(),
            icon: icon.map(|icon| Span::styled(icon, pal.on(mark, background))),
            text: vec![Span::styled(
                band.title.clone(),
                pal.on(Role::Text, background)
                    .add_modifier(ratatui::style::Modifier::BOLD),
            )],
            fact: band
                .fact
                .clone()
                .map(|fact| Span::styled(fact, pal.on(Role::TextDim, background))),
            fill,
        },
        width,
    )];
    for row in &band.rows {
        lines.push(gutter_line(
            state,
            GutterRow {
                bar: bar(),
                text: row.spans.clone(),
                fill,
                ..GutterRow::default()
            },
            width,
        ));
    }
    lines.push(gutter_line(
        state,
        GutterRow {
            bar: bar(),
            fill,
            ..GutterRow::default()
        },
        width,
    ));
    lines
}
