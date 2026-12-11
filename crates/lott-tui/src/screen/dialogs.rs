use super::*;
use lott_core::Hint;
use lott_core::action::Context;
use lott_core::catalog::wrap_words;
use lott_core::icons::Icon;
use ratatui::style::Modifier;

/// A dialog, drawn as a band, with what the screen needs around it.
pub(super) struct DialogDraw {
    /// The rows of the band: the title row first, the empty row last.
    pub lines: Vec<Line<'static>>,
    /// The hints of the footer while the dialog has the keys.
    pub hints: Vec<Hint>,
    /// The row of the band and the column of the cursor of the terminal.
    pub cursor: Option<(usize, u16)>,
    /// The first row of the band and the count of the rows of each option.
    pub options: Vec<Option<(usize, usize)>>,
    /// The band takes each row above the footer.
    pub covers: bool,
    /// The text of the composer row.
    pub composer_note: &'static str,
}

/// The text of the composer row under a permission request.
const NOTE_REQUEST: &str = "Answer the request above";
/// The text of the composer row under a question.
const NOTE_QUESTION: &str = "Answer the question above";
/// The text of the composer row under each other dialog.
const NOTE_OTHER: &str = "Answer above";

/// The style of the selection plane. Without colour it is reverse video.
fn plane(pal: &Palette) -> Style {
    if pal.colours() {
        pal.fill(Role::SelectionBackground)
    } else {
        Style::new().add_modifier(Modifier::REVERSED)
    }
}

/// `line` with each cell mapped: `f` gets the column and the text of the
/// cell with its style, and gives the text and the style that replace it.
fn map_cells(
    line: Line<'static>,
    f: impl Fn(usize, &str, Style) -> (String, Style),
) -> Line<'static> {
    let mut spans: Vec<Span<'static>> = Vec::new();
    let mut column = 0;
    for span in line.spans {
        for ch in span.content.chars() {
            let text = ch.to_string();
            let width = display_width(&text);
            let (text, style) = f(column, &text, span.style);
            column += width;
            match spans.last_mut() {
                Some(last) if last.style == style => last.content.to_mut().push_str(&text),
                _ => spans.push(Span::styled(text, style)),
            }
        }
    }
    Line::from(spans)
}

/// The key hints of `ids` in the context `context`, with their verbs.
fn hints_of(state: &State, context: Context, parts: &[(&str, &str)]) -> Vec<Hint> {
    parts
        .iter()
        .filter_map(|(id, verb)| state.keymap().hint(context, id, verb, |_| false))
        .collect()
}

/// The band of the dialog that has the keys, or `None` when no dialog shows.
pub(super) fn build_dialog(state: &State, regions: Regions) -> Option<DialogDraw> {
    let permission = state
        .permission_layout()
        .filter(|_| state.views().dialog().is_none());
    if let Some(layout) = permission {
        return Some(permission_band(state, layout, regions));
    }
    let Focus::Dialog(dialog) = state.focus() else {
        return None;
    };
    match dialog {
        Dialog::Permission | Dialog::Question => None,
        Dialog::LoginCommand => login_band(state, regions),
        Dialog::UpdateChoice => update_band(state, regions),
        _ => Some(plain_band(state, dialog, regions)),
    }
}

/// The band of a permission request or of a question.
fn permission_band(
    state: &State,
    layout: lott_core::PermissionLayout,
    regions: Regions,
) -> DialogDraw {
    let pal = Palette::of(state);
    let width = regions.screen.width;
    let mut rows = styled_lines(state, layout.rows.clone());
    for &(row, at, button) in &layout.attention {
        if let Some(span) = rows.get_mut(row).and_then(|line| line.spans.get_mut(at)) {
            let mut style = pal.text(Role::Attention);
            if button {
                style = style.add_modifier(Modifier::BOLD);
                if !pal.colours() {
                    style = style.add_modifier(Modifier::UNDERLINED);
                }
            }
            span.style = style;
        }
    }
    let question = layout.icon == Icon::Question;
    let band = Band {
        kind: BandKind::Request(layout.icon),
        title: layout.title.clone(),
        fact: layout.fact.clone(),
        rows,
    };
    let mut lines = band_lines(state, &band, width);
    // The rows of the band start under the title row.
    let plane_style = plane(&pal);
    for &row in &layout.planes {
        if let Some(line) = lines.get_mut(row + 1) {
            let taken = std::mem::take(line);
            *line = map_cells(taken, |column, text, style| {
                (
                    text.to_owned(),
                    if column >= 3 {
                        style.patch(plane_style)
                    } else {
                        style
                    },
                )
            });
        }
    }
    let marker = if state.settings().ui.ascii {
        ">"
    } else {
        "❯"
    };
    let mark_style = pal
        .on(Role::Text, Role::AttentionBackground)
        .add_modifier(Modifier::BOLD);
    for &row in &layout.marks {
        if let Some(line) = lines.get_mut(row + 1) {
            let taken = std::mem::take(line);
            *line = map_cells(taken, |column, text, style| {
                if column == 2 {
                    (marker.to_owned(), mark_style)
                } else {
                    (text.to_owned(), style)
                }
            });
        }
    }
    let options = layout
        .options
        .iter()
        .map(|option| option.map(|(first, count)| (first + 1, count)))
        .collect();
    let cursor = layout.caret.map(|(row, column)| {
        (
            row + 1,
            u16::try_from(usize::from(TEXT_COLUMN) + column).unwrap_or(u16::MAX),
        )
    });
    DialogDraw {
        lines,
        hints: layout.hints,
        cursor,
        options,
        covers: layout.full,
        composer_note: if question {
            NOTE_QUESTION
        } else {
            NOTE_REQUEST
        },
    }
}

/// The band of a confirmation, the consent, the rename input and the logout.
fn plain_band(state: &State, dialog: Dialog, regions: Regions) -> DialogDraw {
    let width = regions.screen.width;
    let text_width = usize::from(width.saturating_sub(5)).max(1);
    let (title, texts, hints) = dialog_content(state, dialog);
    let mut rows: Vec<String> = texts
        .iter()
        .flat_map(|text| wrap_words(text, text_width))
        .collect();
    let room = state.band_room(false).saturating_sub(2).max(1);
    let mut hints = hints;
    let mut fact = None;
    if rows.len() > room {
        // A dialog that is taller than the screen scrolls.
        let top = if dialog == Dialog::Consent {
            state.consent_scroll().min(rows.len() - room)
        } else {
            0
        };
        fact = Some(format!("{}-{}/{}", top + 1, top + room, rows.len()));
        rows = rows.into_iter().skip(top).take(room).collect();
        hints.extend(state.keymap().pair_hint(
            Context::Confirm,
            ("list.up", "list.down"),
            "scroll",
            |_| false,
        ));
    }
    let band = Band {
        kind: BandKind::Other,
        title: title.to_owned(),
        fact,
        rows: rows.into_iter().map(Line::from).collect(),
    };
    let cursor = (dialog == Dialog::Rename)
        .then(|| {
            let draft = state.rename_input()?;
            let before = draft.text().get(..draft.cursor()).unwrap_or_default();
            let room = usize::from(width.saturating_sub(6));
            let column = usize::from(TEXT_COLUMN) + display_width(before).min(room);
            Some((1, u16::try_from(column).unwrap_or(0)))
        })
        .flatten();
    DialogDraw {
        lines: band_lines(state, &band, width),
        hints,
        cursor,
        options: Vec::new(),
        covers: false,
        composer_note: NOTE_OTHER,
    }
}

/// The title, the paragraphs and the hints of a dialog that has no layout of its own.
fn dialog_content(state: &State, dialog: Dialog) -> (&'static str, Vec<String>, Vec<Hint>) {
    let confirm = |yes: &str, no: &str| {
        hints_of(
            state,
            Context::Confirm,
            &[("confirm.yes", yes), ("confirm.no", no)],
        )
    };
    match dialog {
        Dialog::Consent => (
            "Registry agent",
            state.consent_lines().unwrap_or_default(),
            confirm("start", "back"),
        ),
        Dialog::Confirm => (
            state.confirmation_title().unwrap_or("Confirm"),
            vec![state.confirmation_text().unwrap_or_default().to_owned()],
            confirm("yes", "no"),
        ),
        Dialog::Rename => (
            "Rename session",
            vec![
                state
                    .rename_input()
                    .map(|draft| draft.text().to_owned())
                    .unwrap_or_default(),
            ],
            hints_of(
                state,
                Context::Composer,
                &[("prompt.submit", "save"), ("app.interrupt", "cancel")],
            ),
        ),
        Dialog::Quit { working } => (
            "Quit",
            vec![format!("Sessions that still work: {working}")],
            confirm("quit", "stay"),
        ),
        Dialog::Restart { working } => (
            "Restart",
            vec![format!(
                "Restart the agent? Sessions that still work: {working}"
            )],
            confirm("restart", "keep the agent"),
        ),
        Dialog::Logout => (
            "Log out",
            vec![format!("Log out of {}?", state.agent_name())],
            confirm("yes", "no"),
        ),
        Dialog::UpdateChoice => ("Update available", Vec::new(), Vec::new()),
        Dialog::Permission => ("Permission", Vec::new(), Vec::new()),
        Dialog::Question => ("Question", Vec::new(), Vec::new()),
        Dialog::LoginCommand => ("Run this command to log in?", Vec::new(), Vec::new()),
    }
}

/// The band of the update choice: its lines, then the rows `Update` and
/// `Keep`, with the selected row marked.
fn update_band(state: &State, regions: Regions) -> Option<DialogDraw> {
    let pal = Palette::of(state);
    let choice = state.update_choice()?;
    let width = regions.screen.width;
    let text_width = usize::from(width.saturating_sub(5)).max(1);
    let mut rows: Vec<Line<'static>> = choice
        .lines()
        .iter()
        .flat_map(|text| wrap_words(text, text_width))
        .map(Line::from)
        .collect();
    let first_row = rows.len();
    for (index, text) in choice.rows().into_iter().enumerate() {
        let selected = (index == 1) == choice.keep_selected;
        let line = if selected {
            Line::from(Span::styled(text, pal.selected()))
        } else {
            Line::from(text)
        };
        rows.push(mark_row(&pal, line, selected));
    }
    let selected_at = first_row + usize::from(choice.keep_selected);
    let band = Band {
        kind: BandKind::Other,
        title: "Update available".to_owned(),
        fact: None,
        rows,
    };
    let mut hints = hints_of(state, Context::Confirm, &[("confirm.yes", "choose")]);
    hints.extend(state.keymap().pair_hint(
        Context::Confirm,
        ("list.up", "list.down"),
        "select",
        |_| false,
    ));
    hints.extend(hints_of(state, Context::Confirm, &[("confirm.no", "back")]));
    Some(DialogDraw {
        lines: band_lines(state, &band, width),
        hints,
        cursor: Some((selected_at + 1, TEXT_COLUMN)),
        options: Vec::new(),
        covers: false,
        composer_note: NOTE_OTHER,
    })
}

/// The band of the terminal login command confirmation. It scrolls, so that
/// each wrapped command character and environment row is reachable before
/// the user confirms, even on a narrow or short screen.
fn login_band(state: &State, regions: Regions) -> Option<DialogDraw> {
    let pal = Palette::of(state);
    let confirm = state.login_confirm()?;
    let ascii = state.settings().ui.ascii;
    let width = regions.screen.width;
    let layout = confirm.layout(usize::from(width.saturating_sub(5)).max(1), ascii);
    let body_height = state.band_room(false).saturating_sub(2).max(1);
    let total = layout.lines.len();
    let scroll_top = confirm.scroll.min(total.saturating_sub(body_height));
    let selected_at = layout
        .lines
        .iter()
        .skip(scroll_top)
        .take(body_height)
        .position(|row| matches!(row.kind, LoginConfirmLineKind::Env { selected: true, .. }));
    let rows: Vec<Line<'static>> = layout
        .lines
        .into_iter()
        .skip(scroll_top)
        .take(body_height)
        .map(|row| {
            // The style sits on the span: the band keeps the spans of a row.
            let styled = |style: Style| Line::from(Span::styled(row.text.clone(), style));
            match row.kind {
                LoginConfirmLineKind::Command => Line::from(row.text.clone()),
                LoginConfirmLineKind::Warning => styled(pal.text(Role::Warning)),
                LoginConfirmLineKind::Env {
                    risky, selected, ..
                } => {
                    let line = if selected {
                        styled(pal.selected())
                    } else if risky {
                        styled(pal.text(Role::Warning))
                    } else {
                        Line::from(row.text.clone())
                    };
                    mark_row(&pal, line, selected)
                }
            }
        })
        .collect();
    let fact = (total > body_height).then(|| {
        format!(
            "{}-{}/{}",
            scroll_top + 1,
            (scroll_top + body_height).min(total),
            total
        )
    });
    let band = Band {
        kind: BandKind::Other,
        title: "Run this command to log in?".to_owned(),
        fact,
        rows,
    };
    let mut parts: Vec<(&str, &str)> = Vec::new();
    if !confirm.env.is_empty() {
        parts.push(("confirm.toggle", "toggle"));
    }
    parts.extend([("confirm.yes", "run"), ("confirm.no", "back")]);
    Some(DialogDraw {
        lines: band_lines(state, &band, width),
        hints: hints_of(state, Context::Confirm, &parts),
        cursor: selected_at.map(|index| (index + 1, TEXT_COLUMN)),
        options: Vec::new(),
        covers: false,
        composer_note: NOTE_OTHER,
    })
}

/// The area of a band of `height` rows. It sits under the live area, and
/// grows upward over the transcript when it needs the rows. The full view
/// takes each row above the footer rule, and the smallest screen each row
/// above the footer.
pub(super) fn band_area(draw: &DialogDraw, regions: Regions) -> Rect {
    let screen = regions.screen;
    let covers = draw.covers || regions.is_smallest();
    let limit = if regions.is_smallest() {
        regions.footer.y
    } else if covers {
        regions.footer_rule.y
    } else {
        // The composer row stays under the band.
        regions.composer.bottom().saturating_sub(1)
    };
    let room = limit.saturating_sub(screen.y + u16::from(!covers));
    let height = u16::try_from(draw.lines.len())
        .unwrap_or(u16::MAX)
        .min(room);
    Rect::new(screen.x, limit - height, screen.width, height)
}

/// Draw the band of `draw` in `area`, and fill the hit targets and the cursor.
pub(super) fn draw_band(draw: &DialogDraw, area: Rect, frame: &mut Frame) {
    // The empty row before the band belongs to it.
    let with_gap = Rect::new(
        area.x,
        area.y.saturating_sub(1),
        area.width,
        area.height + u16::from(area.y > 0),
    );
    frame.render_widget(Clear, with_gap);
    let shown: Vec<Line> = draw
        .lines
        .iter()
        .take(usize::from(area.height))
        .cloned()
        .collect();
    frame.render_widget(Text::from(shown), area);
    let options = draw
        .options
        .iter()
        .map(|option| {
            option.map(|(first, count)| {
                (
                    area.y + u16::try_from(first).unwrap_or(u16::MAX),
                    u16::try_from(count).unwrap_or(u16::MAX),
                )
            })
        })
        .collect();
    crate::hits::set_dialog(crate::hits::DialogHit { area, options });
    if let Some((row, column)) = draw.cursor {
        let row = u16::try_from(row).unwrap_or(u16::MAX);
        if row < area.height && column < area.width {
            frame.set_cursor_position(Position::new(area.x + column, area.y + row));
        }
    }
}

/// Draw the one text row of the composer under a dialog, with the dim `text`.
pub(super) fn draw_composer_note(state: &State, text: &str, regions: Regions, frame: &mut Frame) {
    let pal = Palette::of(state);
    let area = regions.composer;
    if area.height == 0 {
        return;
    }
    let row = Rect::new(area.x, area.bottom() - 1, area.width, 1);
    let icon = Icon::User.glyph(state.icon_form());
    let line = gutter_line(
        state,
        GutterRow {
            icon: Some(Span::styled(icon, pal.dim())),
            text: vec![Span::styled(text.to_owned(), pal.dim())],
            ..GutterRow::default()
        },
        area.width,
    );
    frame.render_widget(line, row);
}

/// The footer row of the dialog: each hint is a key in the role `user` and a
/// verb in the role `text_dim`, with two spaces between two hints. A hint
/// that does not fit leaves, from the end.
pub(crate) fn hints_line(state: &State, hints: &[Hint], width: u16) -> Line<'static> {
    let pal = Palette::of(state);
    let mut shown = hints.to_vec();
    // The hints start in column 1, the column of the hints of the footer.
    while display_width(&lott_core::join_hints(&shown)) + 1 > usize::from(width)
        && !shown.is_empty()
    {
        shown.pop();
    }
    let mut spans = vec![Span::raw(" ")];
    for (index, hint) in shown.into_iter().enumerate() {
        if index > 0 {
            spans.push(Span::styled("  ", pal.dim()));
        }
        spans.push(Span::styled(hint.key, pal.text(Role::User)));
        spans.push(Span::styled(format!(" {}", hint.verb), pal.dim()));
    }
    Line::from(spans)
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
