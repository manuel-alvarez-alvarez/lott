use super::*;

/// Draw the theme picker: one row for each theme. The selected row shows the
/// theme on the whole screen, so the rows stay plain.
pub(super) fn draw_theme_picker(
    state: &State,
    picker: &lott_core::look_ops::ThemePickerView,
    area: Rect,
    frame: &mut Frame,
) {
    let pal = Palette::of(state);
    let lines: Vec<Line<'static>> = picker
        .names
        .iter()
        .map(|name| Line::from(name.clone()))
        .collect();
    draw_rows(&pal, lines, picker.selected, area, frame);
}

/// Draw the subagent list: the title row, then one row for each child.
pub(super) fn draw_subagent_list(state: &State, area: Rect, frame: &mut Frame) {
    let pal = Palette::of(state);
    if area.width == 0 || area.height == 0 {
        return;
    }
    let Some(list) = state.subagent_list() else {
        return;
    };
    let width = usize::from(area.width);
    let title = if list.filter.is_empty() {
        "Subagents".to_owned()
    } else {
        format!("Subagents: {}", list.filter)
    };
    frame.render_widget(
        Line::from(title).style(pal.text(Role::Accent)),
        Rect::new(area.x, area.y, area.width, 1),
    );
    if area.height < 2 {
        return;
    }
    let ascii = state.settings().ui.ascii;
    let options = display_options(state);
    let lines: Vec<Line<'static>> = list
        .rows
        .iter()
        .map(|row| Line::from(truncate_to_width_ellipsis(&row.text(ascii), width, options)))
        .collect();
    let body = Rect::new(area.x, area.y + 1, area.width, area.height - 1);
    draw_rows(&pal, lines, list.selected, body, frame);
}

/// Draw the query and the rows of the history search.
pub(super) fn draw_history_search(
    state: &State,
    search: &HistorySearchView,
    area: Rect,
    frame: &mut Frame,
) {
    let pal = Palette::of(state);
    if area.width == 0 || area.height == 0 {
        return;
    }
    let width = usize::from(area.width);
    let options = display_options(state);
    let mut lines = vec![Line::from(truncate_to_width(
        &format!("> {}", search.query),
        width,
    ))];
    if let Some(message) = search.empty_message(state.has_prompt_history()) {
        lines.push(Line::from(message).style(pal.dim()));
    }
    let room = usize::from(area.height).saturating_sub(lines.len());
    let rows = search.rows();
    let top = (search.selected + 1).saturating_sub(room);
    let first_row = lines.len();
    lines.extend(
        rows.iter()
            .enumerate()
            .skip(top)
            .take(room)
            .map(|(index, row)| {
                let line = Line::from(truncate_to_width_ellipsis(row, width, options));
                let line = if index == search.selected {
                    line.style(pal.selected())
                } else {
                    line
                };
                mark_row(&pal, line, index == search.selected)
            }),
    );
    frame.render_widget(Text::from(lines), area);
    if rows.is_empty() {
        set_filter_cursor(frame, area, &search.query);
    } else if search.selected >= top && search.selected - top < room {
        let y = area.y + u16::try_from(first_row + search.selected - top).unwrap_or(0);
        frame.set_cursor_position(Position::new(area.x, y));
    }
}

/// Draw the filter and the rows of the command palette.
pub(super) fn draw_palette(state: &State, palette: &PaletteView, area: Rect, frame: &mut Frame) {
    let pal = Palette::of(state);
    if area.width == 0 || area.height < 2 {
        return;
    }
    let width = usize::from(area.width);
    let options = display_options(state);
    let query = truncate_to_width(&format!("> {}", palette.filter), width);
    frame.render_widget(Line::from(query), Rect::new(area.x, area.y, area.width, 1));
    let lines = palette
        .rows
        .iter()
        .map(|row| {
            let tail = match (row.unavailable, &row.key) {
                (Some(reason), _) => format!("  {reason}"),
                (None, Some(key)) => format!("  {key}"),
                (None, None) => String::new(),
            };
            let text = format!("{}  {}{tail}", row.action.description, row.action.id);
            let line = Line::from(truncate_to_width_ellipsis(&text, width, options));
            if row.unavailable.is_some() {
                line.style(pal.dim())
            } else {
                line
            }
        })
        .collect();
    let rows = Rect::new(area.x, area.y + 1, area.width, area.height - 1);
    if palette.rows.is_empty() {
        // No row has the focus: the cursor is at the end of the filter text.
        set_filter_cursor(frame, area, &palette.filter);
    }
    draw_rows(&pal, lines, palette.selected, rows, frame);
}

/// Draw the keys and the description of each row of the help.
pub(super) fn draw_help(state: &State, help: &HelpView, area: Rect, frame: &mut Frame) {
    let pal = Palette::of(state);
    if area.width == 0 || area.height == 0 {
        return;
    }
    let width = usize::from(area.width);
    let options = display_options(state);
    let lines = help
        .rows
        .iter()
        .map(|row| {
            let text = format!("{}  {}", row.keys.join(", "), row.description);
            Line::from(truncate_to_width_ellipsis(&text, width, options))
        })
        .collect();
    let Some(hint) = help.hint.filter(|_| area.height > 1) else {
        draw_rows(&pal, lines, help.selected, area, frame);
        return;
    };
    let rows = Rect::new(area.x, area.y, area.width, area.height - 1);
    draw_rows(&pal, lines, help.selected, rows, frame);
    let line = Line::from(truncate_to_width_ellipsis(hint, width, options)).style(pal.dim());
    frame.render_widget(
        line,
        Rect::new(area.x, area.y + area.height - 1, area.width, 1),
    );
}

/// Draw the filter, status, rows and configuration notes of the agent picker.
pub(super) fn draw_agent_picker(
    state: &State,
    picker: &AgentPickerView,
    area: Rect,
    frame: &mut Frame,
) {
    let pal = Palette::of(state);
    if area.width == 0 || area.height == 0 {
        return;
    }
    let width = usize::from(area.width);
    let options = display_options(state);
    let mut y = area.y;
    let bottom = area.y + area.height;

    let query = truncate_to_width(&format!("> {}", picker.filter), width);
    frame.render_widget(Line::from(query), Rect::new(area.x, y, area.width, 1));
    y += 1;

    if y < bottom
        && let Some(status) = picker.status.line()
    {
        let text = truncate_to_width_ellipsis(&status, width, options);
        frame.render_widget(
            Line::from(text).style(pal.dim()),
            Rect::new(area.x, y, area.width, 1),
        );
        y += 1;
    }

    // Reserve rows at the bottom for configuration notes when there is room
    // beyond at least one body row.
    let available = bottom.saturating_sub(y);
    let notes_count = if available > 1 && !state.notes().is_empty() {
        u16::try_from(state.notes().len())
            .unwrap_or(u16::MAX)
            .min(available - 1)
    } else {
        0
    };
    let body_height = available.saturating_sub(notes_count);

    if body_height > 0 {
        let body_area = Rect::new(area.x, y, area.width, body_height);
        if let Some(message) = picker.empty_message() {
            frame.render_widget(
                Paragraph::new(Line::from(message).style(pal.dim())).wrap(Wrap { trim: false }),
                body_area,
            );
        } else {
            let lines = picker
                .rows
                .iter()
                .map(|row| {
                    let text = match &row.kind {
                        AgentRowKind::Named { command } => {
                            format!("{}  {}  {}", row.name, command, row.readiness)
                        }
                        AgentRowKind::Registry {
                            version,
                            description,
                        } => {
                            let base = format!("{}  {}  {}", row.name, version, row.readiness);
                            match description {
                                Some(desc) if !desc.is_empty() => format!("{base}  {desc}"),
                                _ => base,
                            }
                        }
                    };
                    Line::from(truncate_to_width_ellipsis(&text, width, options))
                })
                .collect();
            draw_rows(&pal, lines, picker.selected, body_area, frame);
        }
    }

    if notes_count > 0 {
        let notes_y = y + body_height;
        let lines: Vec<Line> = state
            .notes()
            .iter()
            .take(usize::from(notes_count))
            .map(|n| {
                let text =
                    truncate_to_width_ellipsis(&format!("Warning: {}", n.text), width, options);
                Line::from(text).style(pal.text(Role::Warning))
            })
            .collect();
        frame.render_widget(
            Text::from(lines),
            Rect::new(area.x, notes_y, area.width, notes_count),
        );
    }
}

/// Draw the filter and rows of the `session.config` overlay.
pub(super) fn draw_config_list(
    state: &State,
    list: &ConfigListView,
    area: Rect,
    frame: &mut Frame,
) {
    let pal = Palette::of(state);
    if area.width == 0 || area.height == 0 {
        return;
    }
    let width = usize::from(area.width);
    let options = display_options(state);
    let query = truncate_to_width(&format!("> {}", list.filter), width);
    frame.render_widget(Line::from(query), Rect::new(area.x, area.y, area.width, 1));
    if area.height < 2 {
        return;
    }
    let body = Rect::new(area.x, area.y + 1, area.width, area.height - 1);
    if let Some(message) = list.empty_message() {
        frame.render_widget(
            Paragraph::new(Line::from(message).style(pal.dim())).wrap(Wrap { trim: false }),
            body,
        );
        return;
    }
    let lines = list
        .rows
        .iter()
        .map(|row| {
            let mut spans = vec![
                Span::raw(row.name.clone()),
                Span::raw("  "),
                if row.pending {
                    Span::styled(row.value_name.clone(), pal.dim())
                } else {
                    Span::raw(row.value_name.clone())
                },
            ];
            if let Some(desc) = &row.description {
                let md = inline_markdown_spans(&pal, desc, options);
                if !md.is_empty() {
                    spans.push(Span::raw("  "));
                    spans.extend(md);
                }
            }
            Line::from(truncate_spans_ellipsis(spans, width, options))
        })
        .collect();
    draw_rows(&pal, lines, list.selected, body, frame);
}

/// Draw the filter, group headings and value rows of a value picker.
pub(super) fn draw_value_picker(
    state: &State,
    picker: &ValuePickerView,
    area: Rect,
    frame: &mut Frame,
) {
    let pal = Palette::of(state);
    if area.width == 0 || area.height == 0 {
        return;
    }
    let width = usize::from(area.width);
    let options = display_options(state);
    let query = truncate_to_width(&format!("> {}", picker.filter), width);
    frame.render_widget(Line::from(query), Rect::new(area.x, area.y, area.width, 1));
    if area.height < 2 {
        return;
    }
    let body = Rect::new(area.x, area.y + 1, area.width, area.height - 1);
    if picker.rows.is_empty() {
        frame.render_widget(Line::from("No match").style(pal.dim()), body);
        // No row has the focus: the cursor is at the end of the filter text.
        set_filter_cursor(frame, area, &picker.filter);
        return;
    }
    let check = if options.ascii { "+ " } else { "✓ " };
    let lines: Vec<Line<'static>> = picker
        .rows
        .iter()
        .map(|row| match row {
            ValuePickerRow::Heading(heading) => {
                Line::from(truncate_to_width_ellipsis(heading, width, options))
                    .style(pal.text(Role::Accent))
            }
            ValuePickerRow::Value {
                name,
                thought_level,
                description,
                is_current,
                is_selected,
                ..
            } => {
                let mut spans = Vec::new();
                if *is_current {
                    spans.push(Span::raw(check));
                } else {
                    spans.push(Span::raw("  "));
                }
                if let Some(level) = thought_level {
                    spans.push(Span::raw(ascii_form(
                        &format!("{name} · {level}"),
                        state.settings().ui.ascii,
                    )));
                } else {
                    spans.push(Span::raw(name.clone()));
                }
                if let Some(desc) = description {
                    let md = inline_markdown_spans(&pal, desc, options);
                    if !md.is_empty() {
                        spans.push(Span::raw("  "));
                        spans.extend(md);
                    }
                }
                let line = Line::from(truncate_spans_ellipsis(spans, width, options));
                let line = if *is_selected {
                    line.style(pal.selected())
                } else {
                    line
                };
                mark_row(&pal, line, *is_selected)
            }
        })
        .collect();
    let room = usize::from(body.height);
    let selected_row = picker.selected_row.unwrap_or(0);
    let mut top = (selected_row + 1).saturating_sub(room);
    if top > 0
        && selected_row == top
        && matches!(picker.rows.get(top - 1), Some(ValuePickerRow::Heading(_)))
    {
        top -= 1;
    }
    let shown: Vec<Line> = lines.into_iter().skip(top).take(room).collect();
    frame.render_widget(Text::from(shown), body);
    if let Some(row) = picker
        .selected_row
        .filter(|row| *row >= top && row - top < room)
    {
        let y = body.y + u16::try_from(row - top).unwrap_or(0);
        frame.set_cursor_position(Position::new(body.x, y));
    }
}

/// Put the cursor of the terminal after the filter text on the first row of
/// `area`, which shows `> <filter>`.
pub(super) fn set_filter_cursor(frame: &mut Frame, area: Rect, filter: &str) {
    let end = u16::try_from(display_width(&format!("> {filter}"))).unwrap_or(u16::MAX);
    frame.set_cursor_position(Position::new(
        area.x + end.min(area.width.saturating_sub(1)),
        area.y,
    ));
}

/// Draw the filter and the rows of the queue overlay.
pub(super) fn draw_queue(state: &State, queue: &QueueView, area: Rect, frame: &mut Frame) {
    let pal = Palette::of(state);
    if area.width == 0 || area.height == 0 {
        return;
    }
    let width = usize::from(area.width);
    let options = display_options(state);
    if queue.empty {
        let text = truncate_to_width("The queue is empty", width);
        frame.render_widget(
            Line::from(text).style(pal.dim()),
            Rect::new(area.x, area.y, area.width, 1),
        );
        return;
    }
    let body = if !queue.filter.is_empty() && area.height >= 2 {
        let query = truncate_to_width(&format!("> {}", queue.filter), width);
        frame.render_widget(Line::from(query), Rect::new(area.x, area.y, area.width, 1));
        Rect::new(area.x, area.y + 1, area.width, area.height - 1)
    } else {
        area
    };
    if queue.rows.is_empty() {
        let text = truncate_to_width("No match", width);
        frame.render_widget(
            Line::from(text).style(pal.dim()),
            Rect::new(body.x, body.y, body.width, 1),
        );
        return;
    }
    let lines = queue
        .rows
        .iter()
        .map(|row| Line::from(truncate_to_width_ellipsis(&row.text, width, options)))
        .collect();
    draw_rows(&pal, lines, queue.selected, body, frame);
}

/// Draw the plans of the plan view, with the head row of the plan of the
/// item cursor reversed.
pub(super) fn draw_plan_view(state: &State, area: Rect, frame: &mut Frame) {
    let pal = Palette::of(state);
    if area.width == 0 || area.height == 0 {
        return;
    }
    let view = state.plan_view(area.width, area.height);
    if let Some(message) = view.message {
        frame.render_widget(Line::from(message), area);
        return;
    }
    let head = view.cursor.map(|rows| rows.start);
    let lines: Vec<Line> = styled_lines(state, view.rows)
        .into_iter()
        .enumerate()
        .map(|(index, line)| {
            if Some(index) == head {
                line.style(pal.selected())
            } else {
                line
            }
        })
        .collect();
    frame.render_widget(Text::from(lines), area);
}

/// Draw the diff review: the header, the file list and the diff of the
/// selected file, with the selected file reversed.
pub(super) fn draw_review(state: &State, area: Rect, frame: &mut Frame) {
    let pal = Palette::of(state);
    if area.width == 0 || area.height == 0 {
        return;
    }
    let view = state.review_view(area.width, area.height);
    let width = usize::from(area.width);
    let options = display_options(state);
    let mut lines: Vec<Line> = vec![
        Line::from(truncate_to_width_ellipsis(&view.header, width, options))
            .style(pal.text(Role::Accent)),
        Line::from(truncate_to_width_ellipsis(view.help, width, options)).style(pal.dim()),
    ];
    if let Some(message) = view.message {
        lines.push(Line::from(message));
        frame.render_widget(Text::from(lines), area);
        return;
    }
    for file in &view.files {
        let line = Line::from(file.text.clone());
        let line = if file.selected {
            line.style(pal.selected())
        } else {
            line
        };
        // The text of the file already starts with the mark.
        lines.push(line);
    }
    let files = view.files.len();
    if view.input_cursor.is_none()
        && let Some(index) = view.files.iter().position(|file| file.selected)
    {
        let y = area.y + u16::try_from(2 + index).unwrap_or(u16::MAX);
        if y < area.bottom() {
            frame.set_cursor_position(Position::new(area.x, y));
        }
    }
    lines.extend(styled_lines(state, view.rows));
    frame.render_widget(Text::from(lines), area);
    if let Some((row, column)) = view.input_cursor {
        let y = area.y + u16::try_from(2 + files + row).unwrap_or(u16::MAX);
        let x = area.x + u16::try_from(column).unwrap_or(u16::MAX);
        if y < area.bottom() && x < area.right() {
            frame.set_cursor_position(Position::new(x, y));
        }
    }
}

/// Draw the session list overlay across the full overlay width: header on row 0,
/// optional filter row when active, then live, stored and status rows.
pub(super) fn draw_session_list(state: &State, area: Rect, wall: SystemTime, frame: &mut Frame) {
    let pal = Palette::of(state);
    if area.width == 0 || area.height == 0 {
        return;
    }
    let Some(list) = state.session_list_at(wall) else {
        return;
    };
    let width = usize::from(area.width);
    let options = display_options(state);
    let header = truncate_to_width(&list.header, width);
    frame.render_widget(
        Line::from(header).style(pal.text(Role::Accent)),
        Rect::new(area.x, area.y, area.width, 1),
    );
    if area.height < 2 {
        return;
    }
    let body = if !list.filter.is_empty() && area.height >= 3 {
        let query = truncate_to_width(&format!("> {}", list.filter), width);
        frame.render_widget(
            Line::from(query),
            Rect::new(area.x, area.y + 1, area.width, 1),
        );
        Rect::new(area.x, area.y + 2, area.width, area.height - 2)
    } else {
        Rect::new(area.x, area.y + 1, area.width, area.height - 1)
    };
    let lines: Vec<Line<'static>> = list
        .rows
        .iter()
        .map(|row| {
            let text = session_list::format_row(row, width, options);
            let line = Line::from(text);
            match row {
                SessionListRow::Loading | SessionListRow::Disconnected | SessionListRow::Empty => {
                    line.style(pal.dim())
                }
                SessionListRow::Error(_) => line.style(pal.text(Role::Error)),
                _ => line,
            }
        })
        .collect();
    draw_rows(&pal, lines, list.selected, body, frame);
}

pub(super) fn overlay_title(state: &State, overlay: Overlay) -> String {
    match overlay {
        Overlay::SessionList => "Sessions".to_owned(),
        Overlay::SubagentList => "Subagents".to_owned(),
        Overlay::ThemePicker => "Theme".to_owned(),
        Overlay::TranscriptViewer => "Transcript".to_owned(),
        Overlay::HistorySearch => "History".to_owned(),
        Overlay::ProtocolLog => "Protocol log".to_owned(),
        Overlay::Status => "Status".to_owned(),
        Overlay::Palette => "Commands".to_owned(),
        Overlay::Help => "Help".to_owned(),
        Overlay::AgentPicker => "Agents".to_owned(),
        Overlay::ConfigList => "Config".to_owned(),
        Overlay::ValuePicker => "Options".to_owned(),
        Overlay::Queue => "Queue".to_owned(),
        Overlay::PlanView => "Plan".to_owned(),
        Overlay::Review => "Review".to_owned(),
        Overlay::Login => format!("Log in to {}", state.agent_name()),
    }
}

/// Draw the login overlay: waiting state, no-methods state, or filterable method list.
pub(super) fn draw_login(state: &State, login: &LoginView, area: Rect, frame: &mut Frame) {
    let pal = Palette::of(state);
    if area.width == 0 || area.height == 0 {
        return;
    }
    let width = usize::from(area.width);
    let options = display_options(state);
    if let Some(name) = &login.waiting {
        let text = truncate_to_width_ellipsis(&format!("Waiting for {name}"), width, options);
        frame.render_widget(Line::from(text), Rect::new(area.x, area.y, area.width, 1));
        return;
    }
    if !login.has_methods {
        let mut lines = vec![Line::from("The agent gave no login method")];
        if !login.error_output.is_empty() {
            lines.push(Line::default());
            for err in &login.error_output {
                lines.push(Line::from(truncate_to_width_ellipsis(err, width, options)));
            }
        }
        lines.push(Line::default());
        lines.push(Line::from(format!(
            "Log in with {} outside lott, then run /restart",
            login.program_name
        )));
        frame.render_widget(Paragraph::new(lines).wrap(Wrap { trim: false }), area);
        return;
    }
    let mut y = area.y;
    let bottom = area.y + area.height;
    let query = truncate_to_width(&format!("> {}", login.filter), width);
    frame.render_widget(Line::from(query), Rect::new(area.x, y, area.width, 1));
    y += 1;

    if let Some(error) = &login.error
        && y < bottom
    {
        let text = truncate_to_width_ellipsis(error, width, options);
        frame.render_widget(
            Line::from(text).style(pal.text(Role::Error)),
            Rect::new(area.x, y, area.width, 1),
        );
        y += 1;
    }

    let body_height = usize::from(bottom.saturating_sub(y));
    if body_height == 0 {
        return;
    }

    let mut all_lines: Vec<Line<'static>> = Vec::new();
    let mut selected_range: (usize, usize) = (0, 0);
    for (index, row) in login.rows.iter().enumerate() {
        let start = all_lines.len();
        let name = truncate_to_width_ellipsis(&row.name, width, options);
        let name_line = if index == login.selected {
            Line::from(name).style(pal.selected())
        } else {
            Line::from(name)
        };
        all_lines.push(mark_row(&pal, name_line, index == login.selected));
        if let Some(desc) = &row.description {
            for desc_line in auth::format_description_lines(desc, width, options) {
                all_lines.push(Line::from(desc_line).style(pal.dim()));
            }
        }
        let end = all_lines.len();
        if index == login.selected {
            selected_range = (start, end);
        }
    }
    let top = selected_range.1.saturating_sub(body_height);
    let visible: Vec<Line> = all_lines.into_iter().skip(top).take(body_height).collect();
    let body_area = Rect::new(
        area.x,
        y,
        area.width,
        u16::try_from(body_height).unwrap_or(0),
    );
    frame.render_widget(Text::from(visible), body_area);
    if !login.rows.is_empty() && selected_range.0 >= top && selected_range.0 - top < body_height {
        let row_y = y + u16::try_from(selected_range.0 - top).unwrap_or(0);
        frame.set_cursor_position(Position::new(area.x, row_y));
    } else if login.rows.is_empty() {
        set_filter_cursor(frame, area, &login.filter);
    }
}

/// Draw the protocol log overlay across the full overlay width (so narrow 40-col
/// rows keep all 40 columns without side borders).
pub(super) fn draw_protocol_log(state: &State, area: Rect, frame: &mut Frame) {
    let pal = Palette::of(state);
    if area.width == 0 || area.height == 0 {
        return;
    }
    let log = state.protocol_log();
    let ascii = state.settings().ui.ascii;
    let sep = if ascii { "-" } else { "·" };
    let header = truncate_to_width(
        &format!("Protocol log {sep} {}", log.section().title()),
        usize::from(area.width),
    );
    frame.render_widget(
        Line::from(header).style(pal.text(Role::Accent)),
        Rect::new(area.x, area.y, area.width, 1),
    );

    let searching = log.is_searching() && area.height >= 2;
    let search_rows = u16::from(searching);
    let body_height = area.height.saturating_sub(1 + search_rows);

    if body_height > 0 {
        let body_area = Rect::new(area.x, area.y + 1, area.width, body_height);
        let visible = log.visible_rows(area.width, usize::from(body_height), ascii);
        if visible.is_empty() {
            let empty = match log.section() {
                LogSection::Messages => "No messages",
                LogSection::ErrorOutput => "No error output",
            };
            frame.render_widget(
                Line::from(truncate_to_width(empty, usize::from(area.width))).style(pal.dim()),
                Rect::new(body_area.x, body_area.y, body_area.width, 1),
            );
        } else {
            let visible_selected = visible.iter().position(|row| row.selected);
            let lines: Vec<Line> = visible
                .into_iter()
                .map(|row| {
                    let selected = row.selected;
                    let line = Line::from(row.text);
                    let line = if selected {
                        line.style(pal.selected())
                    } else if row.is_detail {
                        line.style(pal.dim())
                    } else {
                        line
                    };
                    mark_row(&pal, line, selected)
                })
                .collect();
            frame.render_widget(Text::from(lines), body_area);
            if let Some(index) = visible_selected
                && !searching
            {
                frame.set_cursor_position(Position::new(
                    body_area.x,
                    body_area.y + u16::try_from(index).unwrap_or(0),
                ));
            }
        }
    }

    if searching {
        let search_y = area.y + area.height - 1;
        let prompt = format!("/{}", log.search_input());
        let shown = truncate_to_width(&prompt, usize::from(area.width));
        frame.render_widget(
            Line::from(shown.clone()),
            Rect::new(area.x, search_y, area.width, 1),
        );
        let col = display_width(&shown).min(usize::from(area.width.saturating_sub(1)));
        let x = area.x + u16::try_from(col).unwrap_or(0);
        frame.set_cursor_position(Position::new(x, search_y));
    }
}

/// The title rule of a sheet: `── `, the title in bold, a space, `─` up to
/// the fact, a space, the fact and ` ──`. With no fact, `─` fills the row
/// after `── <title> `. The rule fills the row from column 0 to the last
/// column with the role `border`; the fact has the role `text_dim`. ASCII
/// draws `-` for `─`.
pub fn title_rule(state: &State, title: &str, fact: Option<&str>, width: u16) -> Line<'static> {
    let pal = Palette::of(state);
    let options = display_options(state);
    let line = if options.ascii { "-" } else { "─" };
    let width = usize::from(width);
    let border = pal.text(Role::Border);
    let lead = format!("{line}{line} ");
    let tail = fact.map(|fact| format!(" {fact} "));
    let end = format!("{line}{line}");
    let reserved =
        |tail: &Option<String>| 3 + 1 + tail.as_ref().map_or(0, |tail| display_width(tail) + 2);
    let title = truncate_to_width_ellipsis(title, width.saturating_sub(reserved(&tail)), options);
    let mut spans = vec![
        Span::styled(lead, border),
        Span::styled(
            title.clone(),
            border.add_modifier(ratatui::style::Modifier::BOLD),
        ),
        Span::styled(" ", border),
    ];
    let used = 3 + display_width(&title) + 1;
    match tail {
        Some(tail) => {
            let rest = width.saturating_sub(used + display_width(&tail) + 2);
            spans.push(Span::styled(line.repeat(rest), border));
            spans.push(Span::styled(tail, pal.dim()));
            spans.push(Span::styled(end, border));
        }
        None => spans.push(Span::styled(
            line.repeat(width.saturating_sub(used)),
            border,
        )),
    }
    Line::from(spans)
}
