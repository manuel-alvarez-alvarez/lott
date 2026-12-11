use super::*;
use lott_core::ProviderRow;
use lott_core::icons::Icon;
use lott_core::model::NoteKind;

/// One entry of a sheet: a heading or the row of a list.
enum Entry {
    Heading(String),
    Row(GutterRow),
    /// A dim row under the row above. The selection skips it.
    Detail(GutterRow),
}

impl Entry {
    /// Whether the selection skips the entry.
    fn is_fixed(&self) -> bool {
        matches!(self, Entry::Heading(_) | Entry::Detail(_))
    }
}

/// The heading row of a group: bold, with the role `accent`.
fn heading_row(pal: &Palette, text: &str) -> GutterRow {
    GutterRow {
        text: vec![Span::styled(text.to_owned(), pal.text(Role::Accent).bold())],
        ..GutterRow::default()
    }
}

/// The first entry that shows, so that the selected entry shows. A heading
/// above the selected entry shows with it.
fn first_visible(entries: &[Entry], selected: usize, room: usize) -> usize {
    // The detail of the selected row shows with it.
    let own = usize::from(matches!(entries.get(selected + 1), Some(Entry::Detail(_))));
    let mut top = (selected + 1 + own).saturating_sub(room);
    if top > 0 && selected == top && matches!(entries.get(top - 1), Some(Entry::Heading(_))) {
        top -= 1;
    }
    top
}

/// Draw `entries` from `top` on `area`, with the entry `selected` as the
/// selected row. The cursor of the terminal goes to the selected row.
/// Returns whether a row shows.
fn paint_entries(
    state: &State,
    entries: &[Entry],
    top: usize,
    selected: Option<usize>,
    area: Rect,
    frame: &mut Frame,
    pal: &Palette,
) {
    let room = usize::from(area.height);
    for (line, entry) in entries.iter().skip(top).take(room).enumerate() {
        let index = top + line;
        let rect = Rect::new(
            area.x,
            area.y + u16::try_from(line).unwrap_or(0),
            area.width,
            1,
        );
        let row = match entry {
            Entry::Heading(text) => heading_row(pal, text),
            Entry::Row(row) | Entry::Detail(row) => row.clone(),
        };
        let line = if Some(index) == selected && matches!(entry, Entry::Row(_)) {
            selected_line(state, row, area.width)
        } else {
            gutter_line(state, row, area.width)
        };
        frame.render_widget(line, rect);
        if Some(index) == selected {
            frame.set_cursor_position(Position::new(rect.x, rect.y));
        }
    }
}

/// Draw a list whose entries are all rows or have headings. The entry
/// `selected` is the selected row. Returns whether a row shows.
fn draw_entries(
    state: &State,
    entries: Vec<Entry>,
    selected: usize,
    area: Rect,
    frame: &mut Frame,
) -> bool {
    let pal = Palette::of(state);
    if area.width == 0 || area.height == 0 {
        return false;
    }
    let headings: Vec<usize> = entries
        .iter()
        .enumerate()
        .filter(|(_, entry)| entry.is_fixed())
        .map(|(index, _)| index)
        .collect();
    let rows = entries.len() - headings.len();
    let top = first_visible(&entries, selected, usize::from(area.height));
    crate::hits::set_list(crate::hits::ListHit {
        area,
        top,
        selected: selected
            - headings
                .iter()
                .filter(|heading| **heading < selected)
                .count(),
        len: rows,
        headings,
    });
    paint_entries(state, &entries, top, Some(selected), area, frame, &pal);
    rows > 0
}

/// The rows of `parts` in aligned columns, as the entries of a list.
fn column_entries(state: &State, parts: &[Vec<String>], width: u16) -> Vec<Entry> {
    list_columns(state, parts, width)
        .into_iter()
        .map(Entry::Row)
        .collect()
}

/// The rows of `parts` in aligned columns, with a tail after the last
/// column of the text of each row. A text that is too wide ends with `…`
/// before the fact of the row.
fn column_entries_with_tail(
    state: &State,
    parts: &[Vec<String>],
    tails: Vec<Vec<Span<'static>>>,
    width: u16,
) -> Vec<Entry> {
    let last = parts
        .iter()
        .map(Vec::len)
        .max()
        .map_or(0, |cells| cells.saturating_sub(2));
    let widest = parts
        .iter()
        .filter_map(|row| row.get(last))
        .map(|cell| display_width(cell))
        .max()
        .unwrap_or(0);
    list_columns(state, parts, width)
        .into_iter()
        .zip(parts)
        .zip(tails)
        .map(|((mut row, cells), tail)| {
            if !tail.is_empty() {
                let cell = cells.get(last).map_or(0, |cell| display_width(cell));
                let pad = widest.saturating_sub(cell) + FACT_GAP;
                row.text.push(Span::raw(" ".repeat(pad)));
                row.text.extend(tail);
            }
            Entry::Row(row)
        })
        .collect()
}

/// The text of `text` as plain text, with no Markdown mark.
fn plain_markdown(state: &State, text: &str) -> String {
    parse_inline_markdown(text, display_options(state))
        .into_iter()
        .map(|span| span.text)
        .collect()
}

/// Give the first column of `row` the inline Markdown style of
/// `description`, when the whole description shows.
fn style_description(state: &State, row: &mut GutterRow, description: &str) {
    let pal = Palette::of(state);
    let plain = plain_markdown(state, description);
    let Some(Span { content, .. }) = row.text.first().cloned() else {
        return;
    };
    let Some(rest) = content.strip_prefix(plain.as_str()) else {
        return;
    };
    let mut spans = inline_markdown_spans(&pal, description, display_options(state));
    spans.push(Span::raw(rest.to_owned()));
    row.text = spans;
}

/// A row with only text, from column 4.
fn text_row(spans: Vec<Span<'static>>) -> Entry {
    Entry::Row(GutterRow {
        text: spans,
        ..GutterRow::default()
    })
}

/// The fact of a list: its count, or `<shown> of <total>` for a filtered list.
fn count_fact(shown: usize, total: usize) -> String {
    if shown == total {
        total.to_string()
    } else {
        format!("{shown} of {total}")
    }
}

/// What the title rule of `overlay` shows: its title and its fact.
fn title_and_fact(state: &State, overlay: Overlay) -> (String, Option<String>) {
    let count = |shown: usize| Some(shown.to_string());
    match overlay {
        Overlay::Palette => {
            let total = lott_core::action::actions()
                .iter()
                .filter(|action| action.command)
                .count();
            let shown = state.palette().map_or(total, |palette| palette.rows.len());
            ("Commands".to_owned(), Some(count_fact(shown, total)))
        }
        Overlay::Help => {
            let id = "app.help";
            let home = lott_core::action::action(id).map_or(Context::Global, |a| a.home());
            let key = state
                .keymap()
                .hint_key(home, id, |_| false)
                .map(|key| key.hint_label())
                .filter(|key| key != "?");
            let fact = match key {
                Some(key) => format!("{key} or ?"),
                None => "?".to_owned(),
            };
            ("Keys".to_owned(), Some(fact))
        }
        Overlay::SessionList => match state.session_list() {
            Some(list) => {
                let title = if list.header.starts_with("Sessions known to lott") {
                    "Sessions known to lott"
                } else if list.header.starts_with("Archived sessions") {
                    "Archived sessions"
                } else {
                    "Sessions"
                };
                (title.to_owned(), Some(list.scope.label().to_owned()))
            }
            None => ("Sessions".to_owned(), None),
        },
        Overlay::Providers => (
            "Providers".to_owned(),
            state.provider_sheet().and_then(|sheet| {
                let providers = sheet
                    .rows
                    .iter()
                    .filter(|row| matches!(row, ProviderRow::Provider { .. }))
                    .count();
                count(providers)
            }),
        ),
        Overlay::SubagentList => (
            "Subagents".to_owned(),
            state
                .subagent_list()
                .and_then(|list| count(list.rows.len())),
        ),
        Overlay::ThemePicker => (
            "Theme".to_owned(),
            state
                .theme_picker()
                .and_then(|picker| count(picker.names.len())),
        ),
        Overlay::AgentPicker => (
            "Agents".to_owned(),
            state
                .agent_picker()
                .and_then(|picker| count(picker.rows.len())),
        ),
        Overlay::ConfigList => (
            "Options".to_owned(),
            state.config_list().and_then(|list| count(list.rows.len())),
        ),
        Overlay::ValuePicker => match state.value_picker() {
            Some(picker) => {
                let values = picker
                    .rows
                    .iter()
                    .filter(|row| matches!(row, ValuePickerRow::Value { .. }))
                    .count();
                (picker.title, Some(values.to_string()))
            }
            None => ("Options".to_owned(), None),
        },
        Overlay::Queue => (
            "Queue".to_owned(),
            state.queue_view().and_then(|queue| count(queue.rows.len())),
        ),
        Overlay::HistorySearch => (
            "History".to_owned(),
            state
                .history_search()
                .and_then(|search| count(search.rows().len())),
        ),
        Overlay::ProtocolLog => (
            "Protocol log".to_owned(),
            Some(state.protocol_log().section().title().to_owned()),
        ),
        Overlay::Status => ("Status".to_owned(), None),
        Overlay::PlanView => ("Plan".to_owned(), None),
        Overlay::Review => {
            let title = lott_core::review::TITLE.to_owned();
            let files = state.review_view(80, 24).header;
            let fact = files
                .rsplit_once(" (")
                .map(|(_, fact)| fact.trim_end_matches(')').to_owned());
            (title, fact)
        }
        Overlay::Login => (format!("Log in to {}", state.agent_name()), None),
        Overlay::TranscriptViewer => ("Transcript".to_owned(), None),
    }
}

/// The text of the filter of the sheet that is open, if it has a filter.
fn sheet_filter(state: &State, overlay: Overlay) -> Option<String> {
    match overlay {
        Overlay::Palette => state.palette().map(|view| view.filter),
        Overlay::SessionList => state.session_list().map(|view| view.filter),
        Overlay::SubagentList => state.subagent_list().map(|view| view.filter),
        Overlay::AgentPicker => state.agent_picker().map(|view| view.filter),
        Overlay::ConfigList => state.config_list().map(|view| view.filter),
        Overlay::ValuePicker => state.value_picker().map(|view| view.filter),
        Overlay::Queue => state.queue_view().map(|view| view.filter),
        Overlay::HistorySearch => state.history_search().map(|view| view.query),
        Overlay::Login => state
            .login_view()
            .filter(|view| view.waiting.is_none() && view.has_methods)
            .map(|view| view.filter),
        _ => None,
    }
}

/// Draw the open overlay as a sheet: the title rule on the first row, and
/// the body under it.
pub(super) fn draw_overlay(
    state: &State,
    overlay: Overlay,
    regions: Regions,
    wall: SystemTime,
    frame: &mut Frame,
) {
    let mut area = regions.overlay();
    let full = matches!(
        overlay,
        Overlay::Status | Overlay::ProtocolLog | Overlay::PlanView | Overlay::Review
    );
    if full && !regions.is_smallest() {
        // A full sheet covers the composer too. The footer stays.
        area = area.union(regions.composer);
    }
    frame.render_widget(Clear, area);
    if area.width == 0 || area.height == 0 {
        return;
    }
    if overlay == Overlay::TranscriptViewer {
        crate::transcript::draw_viewer(state, area, frame);
        return;
    }
    let (title, fact) = title_and_fact(state, overlay);
    frame.render_widget(
        title_rule(state, &title, fact.as_deref(), area.width),
        Rect::new(area.x, area.y, area.width, 1),
    );
    let mut body = Rect::new(area.x, area.y + 1, area.width, area.height - 1);
    let filter = sheet_filter(state, overlay);
    // On the smallest screen the composer is covered: the filter takes the
    // last row of the sheet.
    let filter_rect = filter.as_ref().map(|_| {
        if regions.is_smallest() {
            body.height = body.height.saturating_sub(1);
            Rect::new(area.x, area.bottom() - 1, area.width, 1)
        } else {
            // The composer row has the gutter: the icon is in column 1.
            let text = composer_text_area(state, regions.composer);
            Rect::new(regions.composer.x, text.y, regions.composer.width, 1)
        }
    });
    if body.height == 0 {
        return;
    }
    let has_rows = if let Some(search) = state.history_search() {
        draw_history_search(state, &search, body, frame)
    } else {
        match overlay {
            Overlay::ProtocolLog => draw_protocol_log(state, body, frame),
            Overlay::PlanView => draw_plan_view(state, body, frame),
            Overlay::Review => draw_review(state, body, frame),
            Overlay::SessionList => draw_session_list(state, body, wall, frame),
            Overlay::SubagentList => draw_subagent_list(state, body, frame),
            Overlay::Providers => draw_providers(state, body, frame),
            Overlay::Status => draw_status(state, body, frame),
            Overlay::Palette => state
                .palette()
                .is_some_and(|palette| draw_palette(state, &palette, body, frame)),
            Overlay::Help => state
                .help()
                .is_some_and(|help| draw_help(state, &help, body, frame)),
            Overlay::AgentPicker => state
                .agent_picker()
                .is_some_and(|picker| draw_agent_picker(state, &picker, body, frame)),
            Overlay::ConfigList => state
                .config_list()
                .is_some_and(|list| draw_config_list(state, &list, body, frame)),
            Overlay::ThemePicker => state
                .theme_picker()
                .is_some_and(|picker| draw_theme_picker(state, &picker, body, frame)),
            Overlay::ValuePicker => state
                .value_picker()
                .is_some_and(|picker| draw_value_picker(state, &picker, body, frame)),
            Overlay::Queue => state
                .queue_view()
                .is_some_and(|queue| draw_queue(state, &queue, body, frame)),
            Overlay::Login => state
                .login_view()
                .is_some_and(|login| draw_login(state, &login, body, frame)),
            Overlay::TranscriptViewer | Overlay::HistorySearch => true,
        }
    };
    if let (Some(filter), Some(rect)) = (filter, filter_rect) {
        draw_filter(state, &filter, rect, has_rows, frame);
    }
}

/// Draw the filter text on `rect`, after the user icon. With no text, the
/// row keeps the draft that the composer drew, dim. With no row that
/// matches, the cursor of the terminal is at the end of the text.
fn draw_filter(state: &State, filter: &str, rect: Rect, has_rows: bool, frame: &mut Frame) {
    let pal = Palette::of(state);
    if rect.width == 0 {
        return;
    }
    let end = if filter.is_empty() {
        frame.buffer_mut().set_style(rect, pal.dim());
        0
    } else {
        let icon = Icon::User.glyph(state.icon_form());
        let row = GutterRow {
            icon: Some(Span::styled(icon, pal.text(Role::Accent))),
            text: vec![Span::raw(filter.to_owned())],
            ..GutterRow::default()
        };
        frame.render_widget(Clear, rect);
        frame.render_widget(gutter_line(state, row, rect.width), rect);
        display_width(filter)
    };
    if !has_rows {
        let x = usize::from(TEXT_COLUMN) + end;
        let x = u16::try_from(x).unwrap_or(u16::MAX);
        frame.set_cursor_position(Position::new(
            rect.x + x.min(rect.width.saturating_sub(2)),
            rect.y,
        ));
    }
}

/// Draw the theme picker: one row for each theme. The selected row shows the
/// theme on the whole screen, so the rows stay plain.
fn draw_theme_picker(
    state: &State,
    picker: &lott_core::look_ops::ThemePickerView,
    area: Rect,
    frame: &mut Frame,
) -> bool {
    let parts: Vec<Vec<String>> = picker.names.iter().map(|name| vec![name.clone()]).collect();
    let entries = column_entries(state, &parts, area.width);
    draw_entries(state, entries, picker.selected, area, frame)
}

/// Draw the subagent list: one row for each child.
fn draw_subagent_list(state: &State, area: Rect, frame: &mut Frame) -> bool {
    let Some(list) = state.subagent_list() else {
        return false;
    };
    let ascii = state.settings().ui.ascii;
    let pal = Palette::of(state);
    let parts: Vec<Vec<String>> = list
        .rows
        .iter()
        .map(|row| {
            let title = format!(
                "{}{}",
                " ".repeat(2 * row.depth.saturating_sub(1)),
                row.title
            );
            let status = if row.stopping { "stopping" } else { "" };
            vec![title, status.to_owned()]
        })
        .collect();
    let tails: Vec<Vec<Span<'static>>> = list
        .rows
        .iter()
        .map(|row| {
            row.description
                .iter()
                .map(|description| Span::styled(description.clone(), pal.dim()))
                .collect()
        })
        .collect();
    let mut entries = column_entries_with_tail(state, &parts, tails, area.width);
    for (entry, row) in entries.iter_mut().zip(&list.rows) {
        if let Entry::Row(gutter) = entry {
            gutter.icon = Some(Span::raw(row.mark.symbol(ascii)));
        }
    }
    draw_entries(state, entries, list.selected, area, frame)
}

/// Draw the provider sheet: the ID, the API type and the base URL of each
/// provider, or `disabled`, and the fact `required` at the right edge.
fn draw_providers(state: &State, area: Rect, frame: &mut Frame) -> bool {
    let Some(sheet) = state.provider_sheet() else {
        return false;
    };
    let pal = Palette::of(state);
    let parts: Vec<Vec<String>> = sheet
        .rows
        .iter()
        .map(|row| match row {
            ProviderRow::Provider {
                id,
                current: Some((api_type, base_url)),
                ..
            } => vec![id.clone(), api_type.clone(), base_url.clone()],
            ProviderRow::Provider {
                id, current: None, ..
            } => vec![id.clone(), "disabled".to_owned()],
            ProviderRow::Message(text) => vec![text.clone()],
        })
        .collect();
    let mut entries = column_entries(state, &parts, area.width);
    for (entry, row) in entries.iter_mut().zip(&sheet.rows) {
        if let (Entry::Row(gutter), ProviderRow::Provider { required: true, .. }) = (entry, row) {
            gutter.fact = Some(Span::styled("required", pal.dim()));
        }
    }
    draw_entries(state, entries, sheet.selected, area, frame)
}

/// Draw the rows of the history search.
fn draw_history_search(
    state: &State,
    search: &HistorySearchView,
    area: Rect,
    frame: &mut Frame,
) -> bool {
    let pal = Palette::of(state);
    let rows = search.rows();
    let mut area = area;
    if let Some(message) = search.empty_message(state.has_prompt_history()) {
        frame.render_widget(
            gutter_line(
                state,
                GutterRow {
                    text: vec![Span::styled(message, pal.dim())],
                    ..GutterRow::default()
                },
                area.width,
            ),
            Rect::new(area.x, area.y, area.width, 1),
        );
        area = Rect::new(
            area.x,
            area.y + 1,
            area.width,
            area.height.saturating_sub(1),
        );
    }
    let parts: Vec<Vec<String>> = rows.iter().map(|row| vec![(*row).to_owned()]).collect();
    let entries = column_entries(state, &parts, area.width);
    draw_entries(state, entries, search.selected, area, frame)
}

/// Draw the rows of the command palette, under the headings of the groups.
fn draw_palette(state: &State, palette: &PaletteView, area: Rect, frame: &mut Frame) -> bool {
    let pal = Palette::of(state);
    let parts: Vec<Vec<String>> = palette
        .rows
        .iter()
        .map(|row| {
            // The reason of an action that is not available takes the place
            // of its key after the columns are set.
            let fact = row.key.clone().unwrap_or_default();
            vec![
                plain_markdown(state, row.action.description),
                row.action.slash.unwrap_or_default().to_owned(),
                fact,
            ]
        })
        .collect();
    let rows = list_columns(state, &parts, area.width);
    let mut entries = Vec::new();
    let mut selected = 0;
    let mut group = "";
    for (index, (mut gutter, row)) in rows.into_iter().zip(&palette.rows).enumerate() {
        if row.group != group {
            group = row.group;
            entries.push(Entry::Heading(group.to_owned()));
        }
        if index == palette.selected {
            selected = entries.len();
        }
        style_description(state, &mut gutter, row.action.description);
        if let Some(reason) = row.unavailable {
            gutter.text = gutter
                .text
                .into_iter()
                .map(|span| Span::styled(span.content, pal.dim()))
                .collect();
            gutter.fact = Some(Span::styled(reason, pal.dim()));
        }
        entries.push(Entry::Row(gutter));
    }
    draw_entries(state, entries, selected, area, frame)
}

/// The width of the help in two columns.
const HELP_TWO_COLUMNS: u16 = 80;

/// Draw the keys and the description of each row of the help, under the
/// headings of the groups. From 80 columns, the groups show in two columns.
fn draw_help(state: &State, help: &HelpView, area: Rect, frame: &mut Frame) -> bool {
    let pal = Palette::of(state);
    if area.width == 0 || area.height == 0 {
        return false;
    }
    let mut body = area;
    if let Some(hint) = help.hint.filter(|_| area.height > 2) {
        let width = usize::from(area.width).saturating_sub(usize::from(TEXT_COLUMN) + 1);
        let line = gutter_line(
            state,
            GutterRow {
                text: vec![Span::styled(
                    truncate_to_width_ellipsis(hint, width, display_options(state)),
                    pal.dim(),
                )],
                ..GutterRow::default()
            },
            area.width,
        );
        frame.render_widget(line, Rect::new(area.x, area.bottom() - 1, area.width, 1));
        body.height -= 1;
    }
    let two = area.width >= HELP_TWO_COLUMNS;
    // The groups, each with the index of its first and its last row.
    let mut groups: Vec<(&'static str, std::ops::Range<usize>)> = Vec::new();
    for (index, row) in help.rows.iter().enumerate() {
        match groups.last_mut() {
            Some((name, range)) if *name == row.group => range.end = index + 1,
            _ => groups.push((row.group, index..index + 1)),
        }
    }
    // The first group of the second column: the groups split by rows.
    let split = if two {
        let total: usize = groups.iter().map(|(_, range)| range.len() + 1).sum();
        let mut sum = 0;
        groups
            .iter()
            .position(|(_, range)| {
                let next = sum + range.len() + 1;
                let over = next * 2 > total && sum > 0;
                sum = next;
                over
            })
            .unwrap_or(groups.len())
    } else {
        groups.len()
    };
    let column_width = if two { area.width / 2 } else { area.width };
    let mut columns: Vec<(Vec<Entry>, Option<usize>)> = Vec::new();
    for part in [&groups[..split], &groups[split..]] {
        if part.is_empty() && !columns.is_empty() {
            continue;
        }
        let mut entries = Vec::new();
        let mut selected = None;
        for (name, range) in part {
            entries.push(Entry::Heading((*name).to_owned()));
            let parts: Vec<Vec<String>> = help.rows[range.clone()]
                .iter()
                .map(|row| vec![row.keys.join(", "), row.description.to_owned()])
                .collect();
            let widest = parts
                .iter()
                .map(|row| display_width(&row[0]))
                .max()
                .unwrap_or(0);
            // The keys of an action can be many: a third of the column at most.
            let keys_width = widest.min(usize::from(column_width) / 3);
            for (offset, row) in parts.iter().enumerate() {
                if range.start + offset == help.selected {
                    selected = Some(entries.len());
                }
                let cut = truncate_to_width_ellipsis(&row[0], keys_width, display_options(state));
                let key = format!("{cut:keys_width$}");
                entries.push(text_row(vec![
                    Span::styled(key, pal.text(Role::Accent)),
                    Span::raw("  "),
                    Span::raw(row[1].clone()),
                ]));
            }
        }
        columns.push((entries, selected));
    }
    let room = usize::from(body.height);
    let top = columns
        .iter()
        .filter_map(|(entries, selected)| {
            selected.map(|selected| first_visible(entries, selected, room))
        })
        .max()
        .unwrap_or(0);
    // The wheel and the click find the list. In two columns, a click on a
    // row has no row to select, so the list has no row for a click.
    let (headings, len) = match columns.as_slice() {
        [(entries, _)] => (
            entries
                .iter()
                .enumerate()
                .filter(|(_, entry)| matches!(entry, Entry::Heading(_)))
                .map(|(index, _)| index)
                .collect::<Vec<_>>(),
            help.rows.len(),
        ),
        _ => (Vec::new(), 0),
    };
    crate::hits::set_list(crate::hits::ListHit {
        area: body,
        top,
        selected: help.selected,
        len,
        headings,
    });
    for (index, (entries, selected)) in columns.iter().enumerate() {
        let x = body.x + u16::try_from(index).unwrap_or(0) * column_width;
        let width = if index + 1 == columns.len() && two {
            body.right().saturating_sub(x)
        } else {
            column_width
        };
        let rect = Rect::new(x, body.y, width, body.height);
        paint_entries(state, entries, top, *selected, rect, frame, &pal);
    }
    !help.rows.is_empty()
}

/// Draw the status, the rows and the notes of the agent picker.
fn draw_agent_picker(
    state: &State,
    picker: &AgentPickerView,
    area: Rect,
    frame: &mut Frame,
) -> bool {
    let pal = Palette::of(state);
    let options = display_options(state);
    let width = usize::from(area.width);
    let text_room = width.saturating_sub(usize::from(TEXT_COLUMN) + 1);
    let mut y = area.y;
    let bottom = area.bottom();
    let dim_row = |text: &str| {
        gutter_line(
            state,
            GutterRow {
                text: vec![Span::styled(
                    truncate_to_width_ellipsis(text, text_room, options),
                    pal.dim(),
                )],
                ..GutterRow::default()
            },
            area.width,
        )
    };

    if y < bottom
        && let Some(status) = picker.status.line()
    {
        frame.render_widget(dim_row(&status), Rect::new(area.x, y, area.width, 1));
        y += 1;
    }

    // The notes take rows at the bottom when there is room beyond at least
    // one body row.
    let note_rows: Vec<Line<'static>> = state
        .notes()
        .iter()
        .flat_map(|note| {
            let kind = match note.level {
                lott_core::NoteLevel::Warning => NoteKind::Warning,
            };
            note_lines(state, kind, &note.text, area.width)
        })
        .collect();
    let available = bottom.saturating_sub(y);
    let notes_count = if available > 1 {
        u16::try_from(note_rows.len())
            .unwrap_or(u16::MAX)
            .min(available - 1)
    } else {
        0
    };
    let body_height = available.saturating_sub(notes_count);
    let mut has_rows = false;
    if body_height > 0 {
        let body = Rect::new(area.x, y, area.width, body_height);
        if let Some(message) = picker.empty_message() {
            frame.render_widget(
                Paragraph::new(Line::from(message).style(pal.dim())).wrap(Wrap { trim: false }),
                Rect::new(
                    body.x + TEXT_COLUMN.min(body.width),
                    body.y,
                    body.width.saturating_sub(TEXT_COLUMN + 1),
                    body.height,
                ),
            );
        } else {
            let mut parts: Vec<Vec<String>> = Vec::new();
            let mut tails: Vec<Vec<Span<'static>>> = Vec::new();
            let mut marked: Vec<bool> = Vec::new();
            let mut registry: Vec<bool> = Vec::new();
            let mut indexes: Vec<String> = Vec::new();
            let ascii = state.icon_form() == lott_core::icons::IconForm::Ascii;
            for row in &picker.rows {
                registry.push(matches!(row.kind, AgentRowKind::Registry { .. }));
                indexes.push(match &row.kind {
                    AgentRowKind::Registry { version, .. } => version.to_string(),
                    AgentRowKind::Named { .. } => String::new(),
                });
                marked.push(matches!(
                    row.kind,
                    AgentRowKind::Registry {
                        installed: Some(_),
                        ..
                    }
                ));
                match &row.kind {
                    AgentRowKind::Named { command } => {
                        parts.push(vec![
                            row.name.clone(),
                            command.to_string(),
                            row.readiness.to_string(),
                        ]);
                        tails.push(Vec::new());
                    }
                    AgentRowKind::Registry { description, .. } => {
                        parts.push(vec![
                            row.name.clone(),
                            row.kind.version_cell(ascii).unwrap_or_default(),
                            row.readiness.to_string(),
                        ]);
                        let tail = description
                            .as_deref()
                            .filter(|description| !description.is_empty())
                            .map(|description| {
                                vec![Span::styled(description.to_owned(), pal.dim())]
                            })
                            .unwrap_or_default();
                        tails.push(tail);
                    }
                }
            }
            fit_agent_columns(
                state, &mut parts, &mut tails, &registry, &indexes, area.width,
            );
            let mut entries = column_entries_with_tail(state, &parts, tails, area.width);
            let mark = Icon::Installed.glyph(state.icon_form());
            for (entry, marked) in entries.iter_mut().zip(marked) {
                if let Entry::Row(gutter) = entry
                    && marked
                    && !state.screen_reader()
                {
                    gutter.icon = Some(Span::styled(mark, pal.text(Role::Accent)));
                }
            }
            has_rows = draw_entries(state, entries, picker.selected, body, frame);
        }
    }
    for (index, line) in note_rows
        .into_iter()
        .take(usize::from(notes_count))
        .enumerate()
    {
        let row_y = y + body_height + u16::try_from(index).unwrap_or(0);
        frame.render_widget(line, Rect::new(area.x, row_y, area.width, 1));
    }
    has_rows
}

/// Fit the cells of the agent picker to `width`: the version column keeps
/// the width of its widest cell, and the version cell with `→` gets one
/// spare cell. A row that does not fit loses its description first, then
/// the end of its name down to 1 cell plus `…` (ASCII `...`), then the end
/// of its readiness. The version cell takes the room that the floor of the
/// name and the readiness `update` leave: when `<installed> → <index>` is wider,
/// the cell shows the index version, and when that is wider, it ends with
/// `…`. A screen under `SMALLEST_SCREEN` does not draw the picker.
/// The cells of `parts` are the name, the version (the command of a named
/// agent) and the readiness; `registry` marks the version rows and `indexes`
/// holds their index versions.
/// The width that the picker keeps for a readiness: `update`.
const KEPT_READINESS: usize = 6;

fn fit_agent_columns(
    state: &State,
    parts: &mut [Vec<String>],
    tails: &mut [Vec<Span<'static>>],
    registry: &[bool],
    indexes: &[String],
    width: u16,
) {
    let options = display_options(state);
    let floor = 1 + display_width(if options.ascii { "..." } else { "…" });
    let widest = |parts: &[Vec<String>], index: usize| {
        parts
            .iter()
            .map(|row| display_width(&row[index]))
            .max()
            .unwrap_or(0)
    };
    let room = usize::from(width)
        .saturating_sub(1)
        .saturating_sub(usize::from(TEXT_COLUMN));
    // The name keeps its floor and the readiness `update` stays whole. The
    // version cell takes the rest, in three steps: the whole cell with its spare cell, else the
    // index version alone, else the index version ending with `…`.
    let version_room = room.saturating_sub(floor + KEPT_READINESS + 2 * FACT_GAP);
    for ((row, registry), index) in parts.iter_mut().zip(registry).zip(indexes) {
        if !*registry {
            continue;
        }
        let spare = usize::from(row[1].contains('→'));
        if display_width(&row[1]) + spare > version_room {
            row[1] = truncate_to_width_ellipsis(index, version_room, options);
        }
    }
    let version = parts
        .iter()
        .zip(registry)
        .filter(|(_, registry)| **registry)
        .map(|(row, _)| display_width(&row[1]))
        .max()
        .unwrap_or(0);
    let readiness_room = room.saturating_sub(version + 2 * FACT_GAP + floor);
    for row in parts.iter_mut() {
        row[2] = truncate_to_width_ellipsis(&row[2], readiness_room, options);
    }
    let readiness = widest(parts, 2);
    let command_room = room
        .saturating_sub(readiness + 2 * FACT_GAP + floor)
        .max(version);
    for row in parts.iter_mut() {
        row[1] = truncate_to_width_ellipsis(&row[1], command_room, options);
    }
    let version = widest(parts, 1);
    let fact = if readiness > 0 {
        readiness + FACT_GAP
    } else {
        0
    };
    let name_room = room.saturating_sub(fact + FACT_GAP + version);
    for row in parts.iter_mut() {
        row[0] = truncate_to_width_ellipsis(&row[0], name_room, options);
    }
    let names = widest(parts, 0);
    // The spare cell of the arrow sits between the version column and the
    // description of every row, so the description column stays aligned.
    let spare = usize::from(parts.iter().any(|row| row[1].contains('→')));
    let description_room = room
        .saturating_sub(readiness + FACT_GAP)
        .saturating_sub(names + FACT_GAP + version + spare + FACT_GAP);
    for tail in tails.iter_mut() {
        let Some(span) = tail.first_mut() else {
            continue;
        };
        if description_room < 2 {
            tail.clear();
        } else {
            let text = truncate_to_width_ellipsis(&span.content, description_room, options);
            span.content = format!("{}{text}", " ".repeat(spare)).into();
        }
    }
}

/// Draw the rows of the `session.config` overlay.
fn draw_config_list(state: &State, list: &ConfigListView, area: Rect, frame: &mut Frame) -> bool {
    let pal = Palette::of(state);
    if let Some(message) = list.empty_message() {
        frame.render_widget(
            Paragraph::new(Line::from(message).style(pal.dim())).wrap(Wrap { trim: false }),
            Rect::new(
                area.x + TEXT_COLUMN.min(area.width),
                area.y,
                area.width.saturating_sub(TEXT_COLUMN + 1),
                area.height,
            ),
        );
        return false;
    }
    let options = display_options(state);
    let parts: Vec<Vec<String>> = list
        .rows
        .iter()
        .map(|row| vec![row.name.clone(), row.value_name.clone(), String::new()])
        .collect();
    let tails: Vec<Vec<Span<'static>>> = list
        .rows
        .iter()
        .map(|row| {
            row.description
                .as_deref()
                .map(|desc| inline_markdown_spans(&pal, desc, options))
                .unwrap_or_default()
        })
        .collect();
    let mut entries = column_entries_with_tail(state, &parts, tails, area.width);
    // A value that waits for the agent is dim.
    for (entry, row) in entries.iter_mut().zip(&list.rows) {
        if let Entry::Row(gutter) = entry
            && row.pending
            && let Some(first) = gutter.text.first_mut()
            && let Some(at) = first.content.len().checked_sub(row.value_name.len())
            && first.content.ends_with(&row.value_name)
        {
            let value = first.content[at..].to_owned();
            first.content = first.content[..at].to_owned().into();
            gutter.text.insert(1, Span::styled(value, pal.dim()));
        }
    }
    draw_entries(state, entries, list.selected, area, frame)
}

/// Draw the group headings and the value rows of a value picker.
fn draw_value_picker(
    state: &State,
    picker: &ValuePickerView,
    area: Rect,
    frame: &mut Frame,
) -> bool {
    let pal = Palette::of(state);
    if picker.rows.is_empty() {
        frame.render_widget(
            gutter_line(
                state,
                GutterRow {
                    text: vec![Span::styled("No match", pal.dim())],
                    ..GutterRow::default()
                },
                area.width,
            ),
            Rect::new(area.x, area.y, area.width, 1),
        );
        return false;
    }
    let options = display_options(state);
    let check = Icon::Completed.glyph(state.icon_form());
    // The value rows have their names in one column, then the description.
    let mut parts: Vec<Vec<String>> = Vec::new();
    let mut tails: Vec<Vec<Span<'static>>> = Vec::new();
    let mut current: Vec<bool> = Vec::new();
    for row in &picker.rows {
        if let ValuePickerRow::Value {
            name,
            thought_level,
            description,
            is_current,
            ..
        } = row
        {
            let name = match thought_level {
                Some(level) => ascii_form(&format!("{name} · {level}"), options.ascii),
                None => name.clone(),
            };
            parts.push(vec![name, String::new()]);
            tails.push(
                description
                    .as_deref()
                    .map(|desc| inline_markdown_spans(&pal, desc, options))
                    .unwrap_or_default(),
            );
            current.push(*is_current);
        }
    }
    let mut values = column_entries_with_tail(state, &parts, tails, area.width).into_iter();
    let mut marks = current.into_iter();
    let entries: Vec<Entry> = picker
        .rows
        .iter()
        .filter_map(|row| match row {
            ValuePickerRow::Heading(heading) => Some(Entry::Heading(heading.clone())),
            ValuePickerRow::Value { .. } => match (values.next(), marks.next()) {
                (Some(Entry::Row(mut gutter)), Some(is_current)) => {
                    gutter.icon = is_current.then(|| Span::styled(check, pal.text(Role::Accent)));
                    Some(Entry::Row(gutter))
                }
                _ => None,
            },
        })
        .collect();
    let selected = picker.selected_row.unwrap_or(0);
    draw_entries(state, entries, selected, area, frame)
}

/// Draw the rows of the queue overlay: the place and the text.
fn draw_queue(state: &State, queue: &QueueView, area: Rect, frame: &mut Frame) -> bool {
    let pal = Palette::of(state);
    let message = if queue.empty {
        Some("The queue is empty")
    } else if queue.rows.is_empty() {
        Some("No match")
    } else {
        None
    };
    if let Some(message) = message {
        frame.render_widget(
            gutter_line(
                state,
                GutterRow {
                    text: vec![Span::styled(message, pal.dim())],
                    ..GutterRow::default()
                },
                area.width,
            ),
            Rect::new(area.x, area.y, area.width, 1),
        );
        return false;
    }
    let parts: Vec<Vec<String>> = queue
        .rows
        .iter()
        .map(|row| {
            let prefix = format!("Queued {}: ", row.index + 1);
            let text = row.text.strip_prefix(&prefix).unwrap_or(&row.text);
            vec![(row.index + 1).to_string(), text.to_owned(), String::new()]
        })
        .collect();
    let entries = column_entries(state, &parts, area.width);
    draw_entries(state, entries, queue.selected, area, frame)
}

/// Draw the plans of the plan view in the gutter and the text column, with
/// the head row of the plan of the item cursor as the selected row.
fn draw_plan_view(state: &State, area: Rect, frame: &mut Frame) -> bool {
    let pal = Palette::of(state);
    let text_width = area.width.saturating_sub(TEXT_COLUMN + 1).max(1);
    let view = state.plan_view(text_width, area.height);
    if let Some(message) = view.message {
        frame.render_widget(
            gutter_line(
                state,
                GutterRow {
                    text: vec![Span::styled(message, pal.dim())],
                    ..GutterRow::default()
                },
                area.width,
            ),
            area,
        );
        return false;
    }
    let head = view.cursor.map(|rows| rows.start);
    let lines: Vec<Line> = styled_lines(state, view.rows)
        .into_iter()
        .enumerate()
        .map(|(index, line)| {
            let row = GutterRow {
                text: line.spans,
                ..GutterRow::default()
            };
            if Some(index) == head {
                selected_line(state, row, area.width)
            } else {
                gutter_line(state, row, area.width)
            }
        })
        .collect();
    frame.render_widget(Text::from(lines), area);
    true
}

/// Draw the diff review: the help row, the file list and the diff of the
/// selected file, with the selected file as the selected row.
fn draw_review(state: &State, area: Rect, frame: &mut Frame) -> bool {
    let pal = Palette::of(state);
    // The view counts the title row, which the sheet draws. The mark of its
    // file rows takes 2 columns, which the selection bar replaces.
    let view = state.review_view(area.width.saturating_sub(3), area.height + 1);
    let options = display_options(state);
    let width = usize::from(area.width).saturating_sub(usize::from(TEXT_COLUMN) + 1);
    let mut lines: Vec<Line> = vec![gutter_line(
        state,
        GutterRow {
            text: vec![Span::styled(
                truncate_to_width_ellipsis(view.help, width, options),
                pal.dim(),
            )],
            ..GutterRow::default()
        },
        area.width,
    )];
    if let Some(message) = view.message {
        lines.push(gutter_line(
            state,
            GutterRow {
                text: vec![Span::raw(message)],
                ..GutterRow::default()
            },
            area.width,
        ));
        frame.render_widget(Text::from(lines), area);
        return false;
    }
    for file in &view.files {
        let text = file.text.get(2..).unwrap_or_default().to_owned();
        let row = GutterRow {
            text: vec![Span::raw(text)],
            ..GutterRow::default()
        };
        lines.push(if file.selected {
            selected_line(state, row, area.width)
        } else {
            gutter_line(state, row, area.width)
        });
    }
    let files = view.files.len();
    if view.input_cursor.is_none()
        && let Some(index) = view.files.iter().position(|file| file.selected)
    {
        let y = area.y + u16::try_from(1 + index).unwrap_or(u16::MAX);
        if y < area.bottom() {
            frame.set_cursor_position(Position::new(area.x, y));
        }
    }
    lines.extend(styled_lines(state, view.rows));
    frame.render_widget(Text::from(lines), area);
    if let Some((row, column)) = view.input_cursor {
        let y = area.y + u16::try_from(1 + files + row).unwrap_or(u16::MAX);
        let x = area.x + u16::try_from(column).unwrap_or(u16::MAX);
        if y < area.bottom() && x < area.right() {
            frame.set_cursor_position(Position::new(x, y));
        }
    }
    true
}

/// Draw the session list: one row for each live and stored session, and the
/// state rows.
fn draw_session_list(state: &State, area: Rect, wall: SystemTime, frame: &mut Frame) -> bool {
    let pal = Palette::of(state);
    let Some(list) = state.session_list_at(wall) else {
        return false;
    };
    let ascii = state.settings().ui.ascii;
    let all = list.scope != lott_core::SessionScope::ThisDirectory;
    let mut parts: Vec<Vec<String>> = Vec::new();
    for row in &list.rows {
        match row {
            SessionListRow::Live {
                title,
                directory,
                time,
                ..
            }
            | SessionListRow::Stored {
                title,
                directory,
                time,
                ..
            } => {
                let mut cells = vec![title.clone()];
                if all {
                    cells.push(directory.clone().unwrap_or_default());
                }
                cells.push(time.clone().unwrap_or_default());
                parts.push(cells);
            }
            _ => {}
        }
    }
    let mut columns = list_columns(state, &parts, area.width).into_iter();
    let room = usize::from(area.width).saturating_sub(usize::from(TEXT_COLUMN) + 1);
    let mut entries: Vec<Entry> = Vec::new();
    // The entry of the selected row: each second row above it counts.
    let mut selected = list.selected;
    for (index, row) in list.rows.iter().enumerate() {
        match row {
            SessionListRow::Live { mark, .. } => {
                let mut gutter = columns.next().unwrap_or_default();
                gutter.icon = Some(Span::raw(mark.symbol(ascii)));
                entries.push(Entry::Row(gutter));
            }
            SessionListRow::Stored { .. } => {
                entries.push(Entry::Row(columns.next().unwrap_or_default()));
            }
            SessionListRow::Loading | SessionListRow::Disconnected | SessionListRow::Empty => {
                entries.push(text_row(vec![Span::styled(
                    session_list::format_row(row, usize::from(area.width), display_options(state)),
                    pal.dim(),
                )]));
            }
            SessionListRow::Error(_) => entries.push(text_row(vec![Span::styled(
                session_list::format_row(row, usize::from(area.width), display_options(state)),
                pal.text(Role::Error),
            )])),
        }
        if let Some(detail) = row.detail() {
            // The second row is one row: a long text ends with `…`.
            let text = truncate_to_width_ellipsis(detail, room, display_options(state));
            entries.push(Entry::Detail(GutterRow {
                text: vec![Span::styled(text, pal.dim())],
                ..GutterRow::default()
            }));
            if index < list.selected {
                selected += 1;
            }
        }
    }
    draw_entries(state, entries, selected, area, frame)
}

/// Draw the status view: the headings and the lines `<label>: <value>`.
fn draw_status(state: &State, area: Rect, frame: &mut Frame) -> bool {
    let pal = Palette::of(state);
    // The text starts in column 4 and leaves the last column empty.
    let text_width = area.width.saturating_sub(TEXT_COLUMN + 1).max(1);
    state.set_status_area(text_width, area.height);
    let mut plain_zone = false;
    let mut entries: Vec<Entry> = Vec::new();
    for row in state.status_rows() {
        let heading = !plain_zone && lott_core::STATUS_HEADINGS.contains(&row.as_str());
        if heading {
            plain_zone = row == "Messages";
            entries.push(Entry::Heading(row));
        } else if plain_zone || row.is_empty() {
            entries.push(text_row(vec![Span::raw(row)]));
        } else if let Some((label, value)) = row.split_once(": ") {
            let value_style = if value == "no" {
                pal.dim()
            } else {
                pal.text(Role::Text)
            };
            entries.push(text_row(vec![
                Span::styled(format!("{label}: "), pal.dim()),
                Span::styled(value.to_owned(), value_style),
            ]));
        } else {
            entries.push(text_row(vec![Span::raw(row)]));
        }
    }
    let top = state.status_scroll();
    paint_entries(state, &entries, top, None, area, frame, &pal);
    true
}

/// Draw the login overlay: waiting state, no-methods state, or filterable method list.
fn draw_login(state: &State, login: &LoginView, area: Rect, frame: &mut Frame) -> bool {
    let pal = Palette::of(state);
    let width = usize::from(area.width);
    let text_room = width.saturating_sub(usize::from(TEXT_COLUMN) + 1);
    let options = display_options(state);
    let line = |text: String, style: Style| {
        gutter_line(
            state,
            GutterRow {
                text: vec![Span::styled(text, style)],
                ..GutterRow::default()
            },
            area.width,
        )
    };
    if let Some(name) = &login.waiting {
        let text = truncate_to_width_ellipsis(&format!("Waiting for {name}"), text_room, options);
        frame.render_widget(
            line(text, Style::new()),
            Rect::new(area.x, area.y, area.width, 1),
        );
        return false;
    }
    if !login.has_methods {
        let mut lines = vec![line(
            "The agent gave no login method".to_owned(),
            Style::new(),
        )];
        if !login.error_output.is_empty() {
            lines.push(Line::default());
            for err in &login.error_output {
                lines.push(line(
                    truncate_to_width_ellipsis(err, text_room, options),
                    Style::new(),
                ));
            }
        }
        lines.push(Line::default());
        lines.push(line(
            truncate_to_width_ellipsis(
                &format!(
                    "Log in with {} outside lott, then run /restart",
                    login.program_name
                ),
                text_room,
                options,
            ),
            Style::new(),
        ));
        frame.render_widget(Text::from(lines), area);
        return false;
    }
    let mut y = area.y;
    let bottom = area.bottom();
    if let Some(error) = &login.error
        && y < bottom
    {
        let text = truncate_to_width_ellipsis(error, text_room, options);
        frame.render_widget(
            line(text, pal.text(Role::Error)),
            Rect::new(area.x, y, area.width, 1),
        );
        y += 1;
    }
    let body_height = usize::from(bottom.saturating_sub(y));
    if body_height == 0 {
        return !login.rows.is_empty();
    }
    let mut all_lines: Vec<Line<'static>> = Vec::new();
    let mut selected_range: (usize, usize) = (0, 0);
    for (index, row) in login.rows.iter().enumerate() {
        let start = all_lines.len();
        let gutter = GutterRow {
            text: vec![Span::raw(row.name.clone())],
            ..GutterRow::default()
        };
        all_lines.push(if index == login.selected {
            selected_line(state, gutter, area.width)
        } else {
            gutter_line(state, gutter, area.width)
        });
        if let Some(desc) = &row.description {
            for desc_line in auth::format_description_lines(desc, text_room, options) {
                all_lines.push(line(desc_line, pal.dim()));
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
    }
    !login.rows.is_empty()
}

/// Draw the protocol log: its rows, and the search row at the bottom.
fn draw_protocol_log(state: &State, area: Rect, frame: &mut Frame) -> bool {
    let pal = Palette::of(state);
    let log = state.protocol_log();
    let ascii = state.settings().ui.ascii;
    let searching = log.is_searching() && area.height >= 2;
    let body_height = area.height.saturating_sub(u16::from(searching));
    let text_width = area.width.saturating_sub(TEXT_COLUMN + 1).max(1);
    let mut has_rows = false;
    if body_height > 0 {
        let body_area = Rect::new(area.x, area.y, area.width, body_height);
        let visible = log.visible_rows(text_width, usize::from(body_height), ascii);
        if visible.is_empty() {
            let empty = match log.section() {
                LogSection::Messages => "No messages",
                LogSection::ErrorOutput => "No error output",
            };
            frame.render_widget(
                gutter_line(
                    state,
                    GutterRow {
                        text: vec![Span::styled(empty, pal.dim())],
                        ..GutterRow::default()
                    },
                    area.width,
                ),
                Rect::new(body_area.x, body_area.y, body_area.width, 1),
            );
        } else {
            has_rows = true;
            let visible_selected = visible.iter().position(|row| row.selected);
            let lines: Vec<Line> = visible
                .into_iter()
                .map(|row| {
                    let selected = row.selected;
                    let style = if row.is_detail {
                        pal.dim()
                    } else {
                        Style::new()
                    };
                    let gutter = GutterRow {
                        text: vec![Span::styled(row.text, style)],
                        ..GutterRow::default()
                    };
                    if selected {
                        selected_line(state, gutter, area.width)
                    } else {
                        gutter_line(state, gutter, area.width)
                    }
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
        let room = usize::from(text_width);
        let prompt = truncate_to_width(&format!("/{}", log.search_input()), room);
        let shown = display_width(&prompt);
        frame.render_widget(
            gutter_line(
                state,
                GutterRow {
                    text: vec![Span::raw(prompt)],
                    ..GutterRow::default()
                },
                area.width,
            ),
            Rect::new(area.x, search_y, area.width, 1),
        );
        let col = usize::from(TEXT_COLUMN) + shown.min(room.saturating_sub(1));
        let x = area.x + u16::try_from(col).unwrap_or(0);
        frame.set_cursor_position(Position::new(x, search_y));
    }
    has_rows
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
