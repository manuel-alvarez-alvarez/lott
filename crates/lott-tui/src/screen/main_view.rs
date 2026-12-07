use super::*;

/// Draw the row that replaces the composer in a child view.
pub(super) fn draw_child_row(state: &State, row: &str, area: Rect, frame: &mut Frame) {
    let pal = Palette::of(state);
    if area.width == 0 || area.height == 0 {
        return;
    }
    let cut = truncate_to_width_ellipsis(row, usize::from(area.width), display_options(state));
    // The row sits at the bottom of the region of the composer.
    let rect = Rect::new(area.x, area.y + area.height - 1, area.width, 1);
    frame.render_widget(Line::from(cut).style(pal.dim()), rect);
}

/// Draw the composer box, its placeholder or wrapped visible rows, and place
/// the terminal cursor at the caret when the composer has the focus.
/// The area of the text of the draft inside the composer box at `area`.
pub(crate) fn composer_text_area(state: &State, area: Rect) -> Rect {
    let inner = bordered(state).inner(area);
    let chips = state.shell_chips().len();
    let chip_height =
        u16::try_from(chips.min(usize::from(inner.height).saturating_sub(1))).unwrap_or(0);
    Rect::new(
        inner.x,
        inner.y + chip_height,
        inner.width,
        inner.height.saturating_sub(chip_height),
    )
}

pub(super) fn draw_composer(state: &State, area: Rect, frame: &mut Frame) {
    let pal = Palette::of(state);
    let mut block = bordered(state);
    let labels = state.border_labels();
    for label in &labels {
        block = block.title(format!(" {label} "));
    }
    // The role `mode_other` shows while a mode name shows. The label gives the
    // state without the colour.
    let mode_shown = state.visible().and_then(composer::mode_label).is_some();
    if state.composer().shell_mode() {
        block = block.border_style(pal.text(Role::Shell));
    } else if mode_shown {
        block = block.border_style(pal.text(Role::ModeOther));
    } else if state.focus() == Focus::Composer {
        block = block.border_style(pal.text(Role::BorderFocus));
    } else {
        block = block.border_style(pal.text(Role::Border));
    }
    let inner = block.inner(area);
    frame.render_widget(block, area);
    if inner.width == 0 || inner.height == 0 {
        return;
    }
    // The shell chips are rows of their own above the text of the draft.
    let chips = state.shell_chips();
    let chip_rows = chips.len().min(usize::from(inner.height) - 1);
    let first_chip = chips.len() - chip_rows;
    let chip_lines: Vec<Line> = chips[first_chip..]
        .iter()
        .map(|chip| Line::from(chip.clone()).style(pal.text(Role::Shell)))
        .collect();
    let chip_height = u16::try_from(chip_rows).unwrap_or(0);
    frame.render_widget(
        Text::from(chip_lines),
        Rect::new(inner.x, inner.y, inner.width, chip_height),
    );
    let inner = Rect::new(
        inner.x,
        inner.y + chip_height,
        inner.width,
        inner.height - chip_height,
    );

    let text_width = usize::from(inner.width);
    let visible_rows = usize::from(inner.height);
    let draft = state.composer();
    let options = display_options(state);

    if draft.is_empty() {
        if let Some(placeholder) = state.placeholder() {
            let placeholder = ascii_form(&placeholder, state.settings().ui.ascii);
            let first_line = placeholder.lines().next().unwrap_or_default();
            let cut = truncate_to_width_ellipsis(first_line, text_width, options);
            let line = Line::from(cut).style(pal.dim());
            frame.render_widget(line, Rect::new(inner.x, inner.y, inner.width, 1));
        }
        if state.focus() == Focus::Composer {
            frame.set_cursor_position(Position::new(inner.x, inner.y));
        }
        return;
    }

    let layout = draft.layout(text_width);
    let top = draft.view_top(&layout, visible_rows);
    let end = (top + visible_rows).min(layout.rows.len());
    let selection = state.vim_selection();
    let lines: Vec<Line> = (top..end)
        .map(|row| composer_row(&pal, &layout, draft, row, selection, options))
        .collect();
    frame.render_widget(Text::from(lines), inner);

    // The input hint of an agent command shows after the draft.
    if let Some(hint) = state.input_hint()
        && layout.rows.len() == 1
        && layout.cursor_col < text_width
    {
        let x = inner.x + u16::try_from(layout.cursor_col).unwrap_or(0);
        let room = text_width - layout.cursor_col;
        let cut = truncate_to_width_ellipsis(&hint, room, options);
        let area = Rect::new(x, inner.y, u16::try_from(room).unwrap_or(0), 1);
        frame.render_widget(Line::from(cut).style(pal.dim()), area);
    }

    // After a scroll with the wheel, the caret can be out of view: no cursor.
    if state.focus() == Focus::Composer && (top..top + visible_rows).contains(&layout.cursor_row) {
        let rel_y = layout.cursor_row - top;
        let rel_x = layout.cursor_col.min(text_width.saturating_sub(1));
        let x = inner.x + u16::try_from(rel_x).unwrap_or(0);
        let y = inner.y + u16::try_from(rel_y).unwrap_or(0);
        frame.set_cursor_position(Position::new(x, y));
    }
}

/// The line of the visual `row` of the draft, with the part in the vim
/// selection in the style of the roles `selection_background` and
/// `selection_text`.
pub(super) fn composer_row(
    pal: &Palette,
    layout: &composer::DraftLayout,
    draft: &lott_core::Draft,
    row: usize,
    selection: Option<(usize, usize)>,
    options: DisplayOptions,
) -> Line<'static> {
    let Some(visual) = layout.rows.get(row).copied() else {
        return Line::default();
    };
    let Some((start, end)) = selection.filter(|(s, e)| *s <= visual.end && *e > visual.start)
    else {
        return Line::from(layout.display_row(draft, row, options));
    };
    let selected = pal.selected();
    let (a, b) = (start.max(visual.start), end.min(visual.end));
    let mut spans = vec![Span::raw(layout.display_slice(
        draft,
        visual.start,
        a,
        options,
    ))];
    if a < b {
        spans.push(Span::styled(
            layout.display_slice(draft, a, b, options),
            selected,
        ));
    } else if visual.is_logical_end && end > visual.end {
        // The selection holds the line break of this row.
        spans.push(Span::styled(" ", selected));
    }
    spans.push(Span::raw(layout.display_slice(
        draft,
        b.max(a),
        visual.end,
        options,
    )));
    Line::from(spans)
}

/// Draw the slash list above the composer.
pub(super) fn draw_slash_list(state: &State, list: &SlashList, composer: Rect, frame: &mut Frame) {
    let pal = Palette::of(state);
    let height = u16::try_from(list.rows.len())
        .unwrap_or(u16::MAX)
        .min(composer.y)
        .min(8);
    if height == 0 || composer.width == 0 {
        return;
    }
    let area = Rect::new(composer.x, composer.y - height, composer.width, height);
    frame.render_widget(Clear, area);
    let width = usize::from(area.width);
    let options = display_options(state);
    let lines = list
        .rows
        .iter()
        .map(|row| {
            let text = format!("{}  {}  {}", row.name, row.description, row.source);
            Line::from(truncate_to_width_ellipsis(&text, width, options))
        })
        .collect();
    draw_rows(&pal, lines, list.selected, area, frame);
}

/// Draw the mention list above the composer: at most 8 rows including the
/// `Indexing` and `Too many files · type a longer path` banners. Long paths
/// are cut from the start with `…` (ASCII `...`).
pub(super) fn draw_mention_list(
    state: &State,
    list: &MentionList,
    composer: Rect,
    frame: &mut Frame,
) {
    let pal = Palette::of(state);
    let max_height = u16::try_from(attachments::MENTION_POPUP_MAX_ROWS)
        .unwrap_or(8)
        .min(composer.y);
    if max_height == 0 || composer.width == 0 {
        return;
    }
    let width = usize::from(composer.width);
    let options = display_options(state);
    let banners = usize::from(list.indexing) + usize::from(list.at_limit);
    let room = usize::from(max_height).saturating_sub(banners);

    let mut lines: Vec<Line<'static>> = Vec::with_capacity(usize::from(max_height));
    if list.indexing {
        lines.push(
            Line::from(truncate_to_width(attachments::INDEXING_BANNER, width)).style(pal.dim()),
        );
    }
    if list.rows.is_empty() {
        if !list.indexing && room > 0 {
            lines.push(
                Line::from(truncate_to_width(attachments::NO_FILE_MATCHES, width)).style(pal.dim()),
            );
        }
    } else if room > 0 {
        let top = (list.selected + 1).saturating_sub(room);
        for (index, entry) in list.rows.iter().enumerate().skip(top).take(room) {
            let text = truncate_start_ellipsis(&entry.path, width, options);
            let line = Line::from(text);
            let line = if index == list.selected {
                line.style(pal.selected())
            } else {
                line
            };
            lines.push(mark_row(&pal, line, index == list.selected));
        }
    }
    if list.at_limit {
        lines.push(
            Line::from(truncate_to_width(
                &ascii_form(
                    attachments::TOO_MANY_FILES_BANNER,
                    state.settings().ui.ascii,
                ),
                width,
            ))
            .style(pal.dim()),
        );
    }

    let height = u16::try_from(lines.len())
        .unwrap_or(u16::MAX)
        .min(max_height);
    if height == 0 {
        return;
    }
    let area = Rect::new(composer.x, composer.y - height, composer.width, height);
    frame.render_widget(Clear, area);
    frame.render_widget(Text::from(lines), area);
}

/// The rows of text of the composer.
pub(super) fn text_rows(state: &State, area: Rect) -> u16 {
    let limit = composer::row_limit(state.settings().composer.max_rows, area.height);
    let draft_rows = if state.composer().is_empty() {
        1
    } else {
        let width = usize::from(area.width.saturating_sub(2)).max(1);
        state.composer().layout(width).rows.len()
    };
    // The rows of the shell chips count as text rows.
    let rows = (draft_rows + state.shell_chips().len()).clamp(1, limit);
    u16::try_from(rows).unwrap_or(u16::MAX)
}

/// The text of the status row at `now`, with its spinner frame.
pub(super) fn status_text(state: &State, now: Instant) -> Option<String> {
    let row = state.status_row(now)?;
    if !row.spinner {
        return Some(row.text);
    }
    Some(format!(
        "{} {}",
        lott_core::spinner_glyph(state.spinner_step(now), state.icon_form()),
        row.text
    ))
}

/// The rows of the live area of the visible session. The task of each
/// capability gives the final text of its rows.
pub(super) fn live_area(state: &State, now: Instant, width: u16) -> LiveArea {
    if state.visible().is_none() {
        return LiveArea::default();
    }
    let status = status_text(state, now);
    let plan_styled = state.plan_rows(width);
    let plan = plan_styled.iter().map(|row| row.plain_text()).collect();
    let queue = state.queue_rows();
    LiveArea {
        subagents: state.subagents_row(),
        background: state.background_row(),
        status,
        plan,
        plan_styled,
        queue,
    }
}

/// The start view text for an agent that offers no sessions.
pub(super) const NO_SESSIONS: &str = "The agent offers no sessions";

/// The name and the version, the connection state, then each note.
pub(super) fn start_view(state: &State) -> Text<'_> {
    let pal = Palette::of(state);
    let mut text = Text::from(Line::from(format!("lott {VERSION}")).style(pal.text(Role::Accent)));
    text.lines.extend(connection(state).lines);
    text.lines
        .extend(state.registry_start_lines().into_iter().map(Line::from));
    if let Some(error) = state.setup_failure() {
        text.lines
            .push(Line::from("Session failed").style(pal.text(Role::Error)));
        text.lines.push(Line::from(error));
    } else if state.abilities().no_sessions
        && matches!(state.connection(), Connection::Connected { .. })
    {
        text.lines.push(Line::from(NO_SESSIONS));
    } else if let Some(notice) = state.start_login_notice() {
        text.lines
            .push(Line::from(notice).style(pal.text(Role::Warning)));
    } else if state.visible().is_some_and(|session| session.is_starting()) {
        text.lines.push(Line::from("Starting session"));
    }
    if !state.notes().is_empty() || !state.pending_session_notes().is_empty() {
        text.lines.push(Line::default());
    }
    text.lines
        .extend(state.notes().iter().map(|n| note(&pal, n)));
    text.lines.extend(
        state
            .pending_session_notes()
            .iter()
            .map(|n| Line::from(format!("Warning: {}", n.text)).style(pal.text(Role::Warning))),
    );
    text
}

pub(super) fn note<'a>(pal: &Palette, note: &'a Note) -> Line<'a> {
    match note.level {
        NoteLevel::Warning => {
            Line::from(format!("Warning: {}", note.text)).style(pal.text(Role::Warning))
        }
    }
}

/// The text of the connection state. The state holds only safe agent text.
pub(super) fn connection(state: &State) -> Text<'_> {
    match state.connection() {
        Connection::Unselected => Text::default(),
        Connection::Connecting if state.package_start_text().is_some() => {
            Text::from(state.package_start_text().unwrap_or_default())
        }
        Connection::Connecting => {
            match state.selected_agent().and_then(SelectedAgent::display_name) {
                Some(name) => Text::from(format!("Connecting: {name}")),
                None => Text::from("Connecting"),
            }
        }
        Connection::Connected { name } => Text::from(format!("Connected: {name}")),
        Connection::Failed(failure) => failed(&Palette::of(state), failure, &state.failure_hints()),
    }
}

pub(super) fn failed<'a>(pal: &Palette, failure: &'a AgentFailure, hints: &[String]) -> Text<'a> {
    let summary = failure.kind.to_string();
    let mut lines = vec![Line::from(summary).style(pal.text(Role::Error))];
    for hint in hints {
        lines.push(Line::from(hint.clone()));
    }
    if !failure.error_output.is_empty() {
        lines.push(Line::default());
        lines.push(Line::from("Agent error output:").style(pal.dim()));
        lines.extend(
            failure
                .error_output
                .iter()
                .map(|line| Line::from(line.as_str())),
        );
    }
    Text::from(lines)
}

/// The rows of a note outside the transcript: the mark of its kind in
/// column 1 with the role of the kind, and its text from column 4. The
/// marks are information `·` (ASCII `-`), warning `!` and error `✗` (ASCII
/// `x`). The text of an information note is dim. A long text wraps.
pub fn note_lines(
    state: &State,
    kind: lott_core::model::NoteKind,
    text: &str,
    width: u16,
) -> Vec<Line<'static>> {
    use lott_core::model::NoteKind;
    let pal = Palette::of(state);
    let ascii = state.settings().ui.ascii;
    let (mark, role, text_style) = match kind {
        NoteKind::Warning => ("!", Role::Warning, pal.text(Role::Text)),
        NoteKind::Error => (
            if ascii { "x" } else { "✗" },
            Role::Error,
            pal.text(Role::Text),
        ),
        _ => (if ascii { "-" } else { "·" }, Role::Info, pal.dim()),
    };
    let room = usize::from(width)
        .saturating_sub(1)
        .saturating_sub(usize::from(TEXT_COLUMN));
    lott_core::safety::wrap_to_width(text, room)
        .into_iter()
        .enumerate()
        .map(|(index, row)| {
            gutter_line(
                state,
                GutterRow {
                    icon: (index == 0).then(|| Span::styled(mark, pal.text(role))),
                    text: vec![Span::styled(row, text_style)],
                    ..GutterRow::default()
                },
                width,
            )
        })
        .collect()
}
