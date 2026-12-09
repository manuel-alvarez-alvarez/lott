use super::*;

/// The role of the rule, the user icon and the send icon of the composer.
fn composer_role(state: &State) -> Role {
    if state.composer().shell_mode() {
        Role::Shell
    } else if state.focus() == Focus::Composer {
        Role::BorderFocus
    } else {
        Role::Border
    }
}

/// Draw the rule of the composer on the row `area`: `── ` and the labels,
/// then `─` up to the last column. With no label, the rule has only `─`.
fn draw_composer_rule(state: &State, area: Rect, frame: &mut Frame) {
    let pal = Palette::of(state);
    let style = pal.text(composer_role(state));
    let labels = state.border_labels();
    let line = if labels.is_empty() {
        let dash = if state.settings().ui.ascii {
            "-"
        } else {
            "─"
        };
        Line::styled(dash.repeat(usize::from(area.width)), style)
    } else {
        let ascii = state.settings().ui.ascii;
        let dash = if ascii { "-" } else { "─" };
        let separator = if ascii { " - " } else { " · " };
        let text = format!("{dash}{dash} {} ", labels.join(separator));
        let text =
            truncate_to_width_ellipsis(&text, usize::from(area.width), display_options(state));
        let rest = usize::from(area.width).saturating_sub(display_width(&text));
        Line::from(vec![
            Span::styled(text, style),
            Span::styled(dash.repeat(rest), style),
        ])
    };
    frame.render_widget(line, area);
}

/// Draw the footer rule on the row `area`: `─` in each column, with the role
/// of the composer rule.
pub(super) fn draw_footer_rule(state: &State, area: Rect, frame: &mut Frame) {
    let style = Palette::of(state).text(composer_role(state));
    let dash = if state.settings().ui.ascii {
        "-"
    } else {
        "─"
    };
    frame.render_widget(
        Line::styled(dash.repeat(usize::from(area.width)), style),
        area,
    );
}

/// Draw the user icon and the send icon on the row `row` of the composer.
fn draw_composer_icons(state: &State, row: Rect, frame: &mut Frame) {
    let style = Palette::of(state).text(composer_role(state));
    let form = state.icon_form();
    if row.width < 3 {
        return;
    }
    let user = Rect::new(row.x + 1, row.y, 1, 1);
    frame.render_widget(Line::styled(Icon::User.glyph(form), style), user);
    let send = Rect::new(row.x + row.width - 2, row.y, 1, 1);
    frame.render_widget(Line::styled(Icon::Send.glyph(form), style), send);
}

/// The columns of the text of the composer: from column 4, ending 3 columns
/// before the send icon.
const COMPOSER_MARGIN: u16 = 8;

/// Draw the rule of the composer and one row under it, in place of the text
/// rows, for a child view or a request that waits: the
/// text and the fact at the right edge, dim.
pub(super) fn draw_rule_and_row(
    state: &State,
    row: &(String, Option<String>),
    area: Rect,
    frame: &mut Frame,
) {
    if area.width == 0 || area.height == 0 {
        return;
    }
    draw_composer_rule(state, Rect::new(area.x, area.y, area.width, 1), frame);
    if area.height < 2 {
        return;
    }
    let pal = Palette::of(state);
    let line = gutter_line(
        state,
        GutterRow {
            text: vec![Span::styled(row.0.clone(), pal.dim())],
            fact: row.1.clone().map(|fact| Span::styled(fact, pal.dim())),
            ..GutterRow::default()
        },
        area.width,
    );
    frame.render_widget(line, Rect::new(area.x, area.y + 1, area.width, 1));
}

/// The area of the text of the draft inside the composer at `area`: under
/// the rule, from column 4, with the rows of the shell chips taken off.
pub(crate) fn composer_text_area(state: &State, area: Rect) -> Rect {
    let rows = area.height.saturating_sub(1);
    let chips = state.shell_chips().len();
    let chip_height = u16::try_from(chips.min(usize::from(rows).saturating_sub(1))).unwrap_or(0);
    Rect::new(
        area.x + TEXT_COLUMN.min(area.width),
        area.y + 1 + chip_height,
        area.width.saturating_sub(COMPOSER_MARGIN),
        rows.saturating_sub(chip_height),
    )
}

/// Draw the composer: its rule, the user icon and the send icon, the
/// placeholder or the visible rows of the draft. Place the terminal cursor at
/// the caret when the composer has the focus.
pub(super) fn draw_composer(state: &State, area: Rect, frame: &mut Frame) {
    let pal = Palette::of(state);
    if area.height == 0 {
        return;
    }
    draw_composer_rule(state, Rect::new(area.x, area.y, area.width, 1), frame);
    let inner = composer_text_area(state, area);
    if area.height < 2 || inner.width == 0 || inner.height == 0 {
        return;
    }
    draw_composer_icons(state, Rect::new(area.x, area.y + 1, area.width, 1), frame);
    // The shell chips are rows of their own above the text of the draft.
    let chips = state.shell_chips();
    let chip_rows = usize::from(inner.y - area.y - 1);
    let first_chip = chips.len() - chip_rows;
    let chip_lines: Vec<Line> = chips[first_chip..]
        .iter()
        .map(|chip| Line::from(chip.clone()).style(pal.text(Role::Shell)))
        .collect();
    frame.render_widget(
        Text::from(chip_lines),
        Rect::new(inner.x, area.y + 1, inner.width, inner.y - area.y - 1),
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
        return Line::styled(
            layout.display_row(draft, row, options),
            pal.text(Role::Text),
        );
    };
    let plain = pal.text(Role::Text);
    let selected = pal.selected();
    let (a, b) = (start.max(visual.start), end.min(visual.end));
    let mut spans = vec![Span::styled(
        layout.display_slice(draft, visual.start, a, options),
        plain,
    )];
    if a < b {
        spans.push(Span::styled(
            layout.display_slice(draft, a, b, options),
            selected,
        ));
    } else if visual.is_logical_end && end > visual.end {
        // The selection holds the line break of this row.
        spans.push(Span::styled(" ", selected));
    }
    spans.push(Span::styled(
        layout.display_slice(draft, b.max(a), visual.end, options),
        plain,
    ));
    Line::from(spans)
}

/// Draw the rows of a popup above the composer rule `composer`: the
/// selected row has the selection bar, and the list scrolls to keep it in view.
fn draw_popup(
    state: &State,
    rows: Vec<GutterRow>,
    selected: Option<usize>,
    composer: Rect,
    frame: &mut Frame,
) {
    let height = u16::try_from(rows.len())
        .unwrap_or(u16::MAX)
        .min(composer.y);
    if height == 0 || composer.width == 0 {
        return;
    }
    let area = Rect::new(composer.x, composer.y - height, composer.width, height);
    frame.render_widget(Clear, area);
    let room = usize::from(height);
    let top = selected.map_or(0, |selected| (selected + 1).saturating_sub(room));
    crate::hits::set_list(crate::hits::ListHit {
        area,
        top,
        selected: selected.unwrap_or(usize::MAX),
        len: rows.len(),
        headings: Vec::new(),
    });
    let lines: Vec<Line> = rows
        .into_iter()
        .enumerate()
        .skip(top)
        .take(room)
        .map(|(index, mut row)| {
            if Some(index) == selected {
                return selected_line(state, row, area.width);
            }
            // The text of a row that is not selected has the role `text`.
            let text = Palette::of(state).text(Role::Text);
            row.text = row
                .text
                .into_iter()
                .map(|span| Span::styled(span.content, text.patch(span.style)))
                .collect();
            gutter_line(state, row, area.width)
        })
        .collect();
    frame.render_widget(Text::from(lines), area);
    // The cursor of the terminal is on the first cell of the selected row.
    if let Some(selected) = selected.filter(|selected| *selected >= top && selected - top < room) {
        let y = area.y + u16::try_from(selected - top).unwrap_or(0);
        frame.set_cursor_position(Position::new(area.x, y));
    }
}

/// Draw the slash list above the composer: the name, the description and the
/// source of each command, in aligned columns.
pub(super) fn draw_slash_list(state: &State, list: &SlashList, composer: Rect, frame: &mut Frame) {
    // The description takes the columns that the name and the source leave.
    let widest = |part: fn(&lott_core::SlashRow) -> &str| {
        list.rows
            .iter()
            .map(|row| display_width(part(row)))
            .max()
            .unwrap_or(0)
    };
    let (names, sources) = (widest(|row| &row.name), widest(|row| &row.source));
    let room = usize::from(composer.width)
        .saturating_sub(1 + usize::from(TEXT_COLUMN))
        .saturating_sub(names + sources + 4);
    let options = display_options(state);
    let rows: Vec<Vec<String>> = list
        .rows
        .iter()
        .map(|row| {
            vec![
                row.name.clone(),
                truncate_to_width_ellipsis(&row.description, room, options),
                row.source.clone(),
            ]
        })
        .collect();
    let height = usize::from(composer.y).min(8);
    let rows = list_columns(state, &rows, composer.width);
    let shown = rows.len().min(height);
    let top = (list.selected + 1).saturating_sub(shown);
    let window: Vec<GutterRow> = rows.into_iter().skip(top).take(shown).collect();
    draw_popup(state, window, Some(list.selected - top), composer, frame);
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
    let room_width = usize::from(composer.width)
        .saturating_sub(1)
        .saturating_sub(usize::from(TEXT_COLUMN));
    let options = display_options(state);
    let banners = usize::from(list.indexing) + usize::from(list.at_limit);
    let room = usize::from(max_height).saturating_sub(banners);
    let banner = |text: &str| GutterRow {
        text: vec![Span::styled(truncate_to_width(text, room_width), pal.dim())],
        ..GutterRow::default()
    };

    let mut before: Vec<GutterRow> = Vec::new();
    let mut after: Vec<GutterRow> = Vec::new();
    let mut paths: Vec<GutterRow> = Vec::new();
    let mut selected = None;
    if list.indexing {
        before.push(banner(attachments::INDEXING_BANNER));
    }
    if list.rows.is_empty() {
        if !list.indexing && room > 0 {
            before.push(banner(attachments::NO_FILE_MATCHES));
        }
    } else if room > 0 {
        let top = (list.selected + 1).saturating_sub(room);
        for entry in list.rows.iter().skip(top).take(room) {
            paths.push(GutterRow {
                text: vec![Span::raw(truncate_start_ellipsis(
                    &entry.path,
                    room_width,
                    options,
                ))],
                ..GutterRow::default()
            });
        }
        selected = Some(list.selected - top + before.len());
    }
    if list.at_limit {
        after.push(banner(&ascii_form(
            attachments::TOO_MANY_FILES_BANNER,
            state.settings().ui.ascii,
        )));
    }
    let rows: Vec<GutterRow> = before.into_iter().chain(paths).chain(after).collect();
    draw_popup(state, rows, selected, composer, frame);
}

/// The rows of text of the composer.
pub(super) fn text_rows(state: &State, area: Rect) -> u16 {
    let limit = composer::row_limit(state.settings().composer.max_rows, area.height);
    let draft_rows = if state.composer().is_empty() {
        1
    } else {
        let width = usize::from(area.width.saturating_sub(COMPOSER_MARGIN)).max(1);
        state.composer().layout(width).rows.len()
    };
    // The rows of the shell chips count as text rows.
    let rows = (draft_rows + state.shell_chips().len()).clamp(1, limit);
    u16::try_from(rows).unwrap_or(u16::MAX)
}

/// The rows of the live area of the visible session. The task of each
/// capability gives the final text of its rows.
pub(super) fn live_area(state: &State, now: Instant, width: u16) -> LiveArea {
    if state.visible().is_none() {
        return LiveArea::default();
    }
    let row = state.status_row(now);
    let spinner = row
        .as_ref()
        .filter(|row| row.spinner)
        .map(|_| lott_core::spinner_glyph(state.spinner_step(now), state.icon_form()).to_owned());
    let plan_styled = state.plan_rows(width);
    let plan = plan_styled.iter().map(|row| row.plain_text()).collect();
    let queue_rows = state.queue_rows();
    LiveArea {
        subagents: state.subagents_row(),
        background: state.background_row(),
        status: row.map(|row| row.text),
        spinner,
        plan,
        plan_styled,
        queue: queue_rows.iter().map(|row| row.text.clone()).collect(),
        queue_rows,
    }
}

/// `row` as a label and a rest: the label is the first word, in the role
/// `text`, and the rest is in the role `text_dim`.
fn label_row(state: &State, row: &str, width: u16) -> Line<'static> {
    let pal = Palette::of(state);
    let (label, rest) = row.split_once(' ').unwrap_or((row, ""));
    let mut text = vec![Span::styled(label.to_owned(), pal.text(Role::Text))];
    if !rest.is_empty() {
        text.push(Span::styled(format!(" {rest}"), pal.dim()));
    }
    gutter_line(
        state,
        GutterRow {
            text,
            ..GutterRow::default()
        },
        width,
    )
}

/// `spans` with the first word in the role `text` and the rest in the role
/// `text_dim`. The other styles of a span stay.
fn label_spans(pal: &Palette, spans: Vec<Span<'static>>) -> Vec<Span<'static>> {
    let mut label = true;
    let mut out = Vec::new();
    for span in spans {
        let mut rest = span.content.as_ref();
        while !rest.is_empty() {
            let (part, tail) = if label {
                match rest.find(' ') {
                    Some(index) => (&rest[..index], &rest[index..]),
                    None => (rest, ""),
                }
            } else {
                (rest, "")
            };
            let style = span.style.patch(if label {
                pal.text(Role::Text)
            } else {
                pal.dim()
            });
            if !part.is_empty() {
                out.push(Span::styled(part.to_owned(), style));
            }
            if label && !tail.is_empty() {
                label = false;
                rest = tail;
            } else {
                rest = "";
            }
        }
    }
    out
}

/// The rows of the live area that fit in `room` rows, each drawn on the
/// gutter and the text column.
pub(super) fn live_lines(
    state: &State,
    live: &LiveArea,
    room: u16,
    width: u16,
) -> Vec<Line<'static>> {
    use lott_core::LiveRowKind;
    let pal = Palette::of(state);
    let mut plan_lines: Vec<Option<Line>> = styled_lines(state, live.plan_styled.clone())
        .into_iter()
        .map(Some)
        .collect();
    live.fit_rows(room)
        .into_iter()
        .map(|(row, kind)| match kind {
            LiveKind::Status => gutter_line(
                state,
                GutterRow {
                    icon: live
                        .spinner
                        .clone()
                        .map(|glyph| Span::styled(glyph, pal.text(Role::Accent))),
                    text: vec![Span::styled(row.to_owned(), pal.text(Role::Text))],
                    ..GutterRow::default()
                },
                width,
            ),
            LiveKind::Subagents | LiveKind::Background => label_row(state, row, width),
            LiveKind::Plan(index) => match plan_lines.get_mut(index).and_then(Option::take) {
                Some(line) => {
                    let spans = if index == 0 {
                        label_spans(&pal, line.spans)
                    } else {
                        line.spans
                    };
                    gutter_line(
                        state,
                        GutterRow {
                            text: spans,
                            ..GutterRow::default()
                        },
                        width,
                    )
                }
                None => label_row(state, row, width),
            },
            LiveKind::Queue(index) => {
                let Some(queue) = live.queue_rows.get(index) else {
                    return label_row(state, row, width);
                };
                let fact = queue.fact.clone().map(|fact| Span::styled(fact, pal.dim()));
                let queued = |style: Style| GutterRow {
                    icon: Some(Span::styled(Icon::User.glyph(state.icon_form()), pal.dim())),
                    text: vec![Span::styled(queue.text.clone(), style)],
                    fact: fact.clone(),
                    ..GutterRow::default()
                };
                let row = match queue.kind {
                    LiveRowKind::Sending | LiveRowKind::Queued => {
                        queued(pal.on(Role::Text, Role::UserBackground))
                    }
                    LiveRowKind::Paused => GutterRow {
                        text: vec![Span::styled(queue.text.clone(), pal.text(Role::Warning))],
                        fact,
                        ..GutterRow::default()
                    },
                    LiveRowKind::More => GutterRow {
                        text: vec![Span::styled(queue.text.clone(), pal.dim())],
                        ..GutterRow::default()
                    },
                };
                let planed = matches!(
                    queue.kind,
                    LiveRowKind::Sending | LiveRowKind::Queued | LiveRowKind::More
                );
                let line = gutter_line(state, row, width);
                if !planed {
                    return line;
                }
                // The plane covers column 0 to the last column.
                let plane = pal.fill(Role::UserBackground);
                paint_columns(line, 0, usize::from(width), plane)
            }
        })
        .collect()
}

/// `line` with the background of `plane` on the columns `from` to `to`
/// (the end is not included). The plane goes on after the text up to `to`.
fn paint_columns(line: Line<'static>, from: usize, to: usize, plane: Style) -> Line<'static> {
    let mut column = 0;
    let mut spans: Vec<Span<'static>> = Vec::new();
    for span in line.spans {
        for character in span.content.chars() {
            let width = display_width(&character.to_string());
            let style = if column >= from && column < to {
                match plane.bg {
                    Some(bg) => span.style.bg(bg),
                    None => span.style,
                }
            } else {
                span.style
            };
            column += width;
            match spans.last_mut() {
                Some(last) if last.style == style => last.content.to_mut().push(character),
                _ => spans.push(Span::styled(character.to_string(), style)),
            }
        }
    }
    // The plane goes on past the end of the text.
    if column < to
        && let Some(bg) = plane.bg
    {
        spans.push(Span::styled(" ".repeat(to - column), Style::new().bg(bg)));
    }
    Line::from(spans)
}

/// The start view text for an agent that offers no sessions.
pub(super) const NO_SESSIONS: &str = "The agent offers no sessions";

/// `text` in rows of at most `width` columns, wrapped at the spaces. A word
/// that is wider than a row takes more than one row.
fn wrap_words(text: &str, width: usize) -> Vec<String> {
    let mut rows: Vec<String> = Vec::new();
    let mut current = String::new();
    for word in text.split(' ') {
        let joined = if current.is_empty() {
            word.to_owned()
        } else {
            format!("{current} {word}")
        };
        if display_width(&joined) <= width {
            current = joined;
            continue;
        }
        if !current.is_empty() {
            rows.push(std::mem::take(&mut current));
        }
        let mut parts = lott_core::safety::wrap_to_width(word, width);
        current = parts.pop().unwrap_or_default();
        rows.extend(parts);
    }
    rows.push(current);
    rows
}

/// The welcome text of the first screen, before and after the key of
/// `transcript.view`.
const WELCOME: (&str, &str) = (
    "Write a request. The conversation comes first; select an item with",
    "to see all its detail.",
);

/// The hints of the hint row of the first screen, from the key map.
fn first_screen_hints(state: &State) -> Vec<lott_core::Hint> {
    use lott_core::Context;
    let keymap = state.keymap();
    let character = |key: &str, verb: &str| lott_core::Hint {
        key: key.to_owned(),
        verb: verb.to_owned(),
    };
    let mut hints = vec![
        Some(character("?", "keys")),
        keymap.hint(Context::Global, "app.palette", "commands", |_| false),
        Some(character("@", "files")),
    ];
    if state.settings().shell.enabled {
        hints.push(Some(character("!", "shell")));
    }
    if state.footer_option("mode").is_some() {
        hints.push(keymap.hint(Context::Global, "session.mode_cycle", "mode", |_| false));
    }
    hints.into_iter().flatten().collect()
}

/// The rows of the first screen of `area`: the empty rows above, the title
/// row, the welcome text, the hint row and the state rows, from column 4,
/// with one empty row between two parts.
pub(super) fn first_screen(state: &State, area: Rect) -> Vec<Line<'static>> {
    let pal = Palette::of(state);
    let width = area.width;
    let room = usize::from(width)
        .saturating_sub(1)
        .saturating_sub(usize::from(TEXT_COLUMN));
    let ascii = state.settings().ui.ascii;
    let dot = if ascii { "  -  " } else { "  ·  " };
    let mut title_rows: Vec<Line<'static>> = Vec::new();
    let mut welcome_rows: Vec<Line<'static>> = Vec::new();
    let mut hint_rows: Vec<Line<'static>> = Vec::new();

    // The title row.
    let agent = match state.connection() {
        Connection::Connected { name } => Some(name.clone()),
        _ => state
            .selected_agent()
            .and_then(SelectedAgent::display_name)
            .map(str::to_owned),
    };
    let mut title = vec![Span::styled(
        format!("lott {VERSION}"),
        pal.text(Role::Accent).bold(),
    )];
    let directory = lott_core::session_list::format_directory(state.directory(), state.home());
    for part in agent
        .into_iter()
        .chain((!directory.is_empty()).then_some(directory))
    {
        title.push(Span::styled(format!("{dot}{part}"), pal.dim()));
    }
    title_rows.push(gutter_line(
        state,
        GutterRow {
            icon: Some(Span::styled(
                Icon::Agent.glyph(state.icon_form()),
                pal.text(Role::Avatar),
            )),
            text: title,
            ..GutterRow::default()
        },
        width,
    ));

    // The welcome text and the hint row.
    let key = state
        .keymap()
        .hint_key(lott_core::Context::Global, "transcript.view", |_| false)
        .map(|key| key.hint_label());
    let welcome = match key {
        Some(key) => format!("{} {key} {}", WELCOME.0, WELCOME.1),
        None => "Write a request. The conversation comes first.".to_owned(),
    };
    welcome_rows.push(Line::default());
    for row in wrap_words(&welcome, room) {
        welcome_rows.push(gutter_line(
            state,
            GutterRow {
                text: vec![Span::styled(row, pal.text(Role::Text))],
                ..GutterRow::default()
            },
            width,
        ));
    }
    hint_rows.push(Line::default());
    let mut hints = first_screen_hints(state);
    // A hint that does not fit leaves, from the end, with the hints after it.
    let hints_width = |hints: &[lott_core::Hint]| {
        hints
            .iter()
            .map(|hint| display_width(&hint.key) + 1 + display_width(&hint.verb))
            .sum::<usize>()
            + 3 * hints.len().saturating_sub(1)
    };
    while hints.len() > 1 && hints_width(&hints) > room {
        hints.pop();
    }
    let mut hint_row: Vec<Span<'static>> = Vec::new();
    for (index, hint) in hints.into_iter().enumerate() {
        if index > 0 {
            hint_row.push(Span::raw("   "));
        }
        hint_row.push(Span::styled(hint.key, pal.text(Role::User)));
        hint_row.push(Span::styled(format!(" {}", hint.verb), pal.dim()));
    }
    hint_rows.push(gutter_line(
        state,
        GutterRow {
            text: hint_row,
            ..GutterRow::default()
        },
        width,
    ));

    // The state rows.
    let mut states: Vec<Line<'static>> = Vec::new();
    let mut plain = |text: &str, style: Style| {
        for row in wrap_words(text, room) {
            states.push(gutter_line(
                state,
                GutterRow {
                    text: vec![Span::styled(row, style)],
                    ..GutterRow::default()
                },
                width,
            ));
        }
    };
    let text = pal.text(Role::Text);
    match state.connection() {
        Connection::Unselected => {}
        Connection::Connecting => match state.package_start_text() {
            Some(text_) => plain(&text_, text),
            None => plain("Connecting", text),
        },
        Connection::Connected { .. } => plain("Connected", text),
        Connection::Failed(failure) => {
            plain(&failure.kind.to_string(), pal.text(Role::Error));
            for hint in state.failure_hints() {
                plain(&hint, text);
            }
            if !failure.error_output.is_empty() {
                plain("Agent error output:", pal.dim());
                for line in &failure.error_output {
                    plain(line, text);
                }
            }
        }
    }
    for line in state.registry_start_lines() {
        plain(&line, text);
    }
    if let Some(error) = state.setup_failure() {
        plain("Session failed", pal.text(Role::Error));
        plain(error, text);
    } else if state.abilities().no_sessions
        && matches!(state.connection(), Connection::Connected { .. })
    {
        plain(NO_SESSIONS, text);
    } else if state.visible().is_some_and(|session| session.is_starting()) {
        plain("Starting session", text);
    }
    if !states.is_empty() {
        states.insert(0, Line::default());
    }

    // The notes, with the mark of their kind.
    let mut notes: Vec<Line<'static>> = Vec::new();
    if let Some(notice) = state.start_login_notice() {
        notes.extend(note_lines(
            state,
            lott_core::model::NoteKind::Warning,
            notice,
            width,
        ));
    }
    for note in state.notes() {
        let kind = match note.level {
            NoteLevel::Warning => lott_core::model::NoteKind::Warning,
        };
        notes.extend(note_lines(state, kind, &note.text, width));
    }
    for note in state.pending_session_notes() {
        notes.extend(note_lines(state, note.kind, &note.text, width));
    }
    if !notes.is_empty() {
        notes.insert(0, Line::default());
    }

    // The first screen has to fit: first the empty rows above it get fewer,
    // then the hint row and the welcome text leave. The title row, the state
    // rows and the notes stay, because they say what is wrong.
    let height = usize::from(area.height);
    let kept = title_rows.len() + states.len() + notes.len();
    let mut above = height / 4;
    while kept + welcome_rows.len() + hint_rows.len() + above > height {
        if above > 0 {
            above -= 1;
        } else if !hint_rows.is_empty() {
            hint_rows.clear();
        } else if !welcome_rows.is_empty() {
            welcome_rows.clear();
        } else {
            break;
        }
    }
    let mut lines: Vec<Line<'static>> = vec![Line::default(); above];
    lines.extend(title_rows);
    lines.extend(welcome_rows);
    lines.extend(hint_rows);
    lines.extend(states);
    lines.extend(notes);
    lines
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
