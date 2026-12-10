//! The switches of the `accessibility` capability, proved on the cells of a
//! frame on a backend in memory.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use lott_core::model::{ReportedState, SessionEvent, SessionUpdate, StateReport};
use lott_core::{AgentEvent, Event, Settings, State};
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::buffer::Buffer;

fn running_state(animations: bool, base: Instant) -> State {
    let mut settings = Settings::default();
    settings.ui.animations = animations;
    let mut state = State::new(settings, Vec::new());
    state.update_at(
        Event::Agent(AgentEvent::Session(SessionEvent::Opened {
            id: "s1".into(),
            cwd: PathBuf::from("/work"),
            additional_directories: Vec::new(),
        })),
        base,
    );
    state.update_at(
        Event::Agent(AgentEvent::Session(SessionEvent::Update {
            session: "s1".into(),
            time: None,
            update: SessionUpdate::State(StateReport {
                state: ReportedState::Running,
                stop_reason: None,
                background: None,
            }),
        })),
        base,
    );
    state
}

fn frame_at(state: &State, now: Instant) -> Buffer {
    let mut terminal = Terminal::new(TestBackend::new(60, 12)).unwrap();
    terminal
        .draw(|frame| lott_tui::view_at(state, frame, now))
        .expect("the screen draws");
    terminal.backend().buffer().clone()
}

fn row_of(buffer: &Buffer, needle: &str) -> u16 {
    (0..buffer.area.height)
        .find(|&y| {
            (0..buffer.area.width)
                .map(|x| buffer[(x, y)].symbol())
                .collect::<String>()
                .contains(needle)
        })
        .expect("the row shows")
}

/// The columns of the elapsed time `<digits>s` in the status row.
fn elapsed_columns(buffer: &Buffer, y: u16) -> std::ops::Range<u16> {
    let text: Vec<&str> = (0..buffer.area.width)
        .map(|x| buffer[(x, y)].symbol())
        .collect();
    let start =
        text.iter().position(|s| *s == "W").expect("Working") + "Working · ".chars().count();
    let end = start
        + text[start..]
            .iter()
            .position(|s| *s == "s")
            .expect("seconds")
        + 1;
    u16::try_from(start).unwrap()..u16::try_from(end).unwrap()
}

fn changed(a: &Buffer, b: &Buffer) -> Vec<(u16, u16)> {
    let mut cells = Vec::new();
    for y in 0..a.area.height {
        for x in 0..a.area.width {
            if a[(x, y)] != b[(x, y)] {
                cells.push((x, y));
            }
        }
    }
    cells
}

// Scenario: accessibility > No animation > Busy turn without motion
#[test]
fn only_the_elapsed_time_changes_in_a_busy_turn_without_animations() {
    let base = Instant::now();
    let state = running_state(false, base);
    let first = frame_at(&state, base);
    let y = row_of(&first, "Working");
    let columns = elapsed_columns(&first, y);
    let mut previous = first;
    for step in 1..=30 {
        let now = base + Duration::from_millis(100 * step);
        let next = frame_at(&state, now);
        for (cx, cy) in changed(&previous, &next) {
            assert_eq!(cy, y, "step {step}");
            assert!(
                columns.contains(&cx),
                "cell {cx} outside {columns:?} at step {step}"
            );
        }
        previous = next;
    }
    // The still mark is the `in progress` icon of the `icons` capability.
    assert_eq!(previous[(1, y)].symbol(), "●", "a still mark");
    assert_eq!(
        state.deadline().map(|d| d - base),
        Some(Duration::from_secs(1))
    );
}

// Scenario: accessibility > No animation > Busy turn with motion
#[test]
fn the_spinner_cell_changes_in_a_busy_turn_with_animations() {
    let base = Instant::now();
    let state = running_state(true, base);
    let first = frame_at(&state, base);
    let y = row_of(&first, "Working");
    let later = frame_at(&state, base + Duration::from_millis(300));
    assert!(changed(&first, &later).contains(&(1, y)));
}

// Scenario: accessibility > Elapsed time > One update for each second
#[test]
fn the_elapsed_time_changes_one_time_for_each_second() {
    for animations in [false, true] {
        let base = Instant::now();
        let state = running_state(animations, base);
        let first = frame_at(&state, base);
        let y = row_of(&first, "Working");
        let columns = elapsed_columns(&first, y);
        let read = |buffer: &Buffer| {
            columns
                .clone()
                .map(|x| buffer[(x, y)].symbol())
                .collect::<String>()
        };
        let mut seen = vec![read(&first)];
        for step in 1..=30 {
            let next = frame_at(&state, base + Duration::from_millis(100 * step));
            let text = read(&next);
            if seen.last() != Some(&text) {
                seen.push(text);
            }
        }
        assert_eq!(seen.len(), 4, "animations {animations}: {seen:?}");
    }
}

// ---- Helpers of a full conversation screen. ----

use std::time::SystemTime;

use lott_core::model::{ContentBlock, Field, MessageKind, ToolCallId, ToolCallUpdate, ToolStatus};
use lott_core::settings::Colors;
use lott_core::{Key, KeyCode};

fn session_update(update: SessionUpdate) -> Event {
    Event::Agent(AgentEvent::Session(SessionEvent::Update {
        session: "s1".into(),
        time: Some(SystemTime::UNIX_EPOCH),
        update,
    }))
}

fn conversation(edit: impl FnOnce(&mut Settings)) -> State {
    let mut settings = Settings::default();
    settings.ui.animations = false;
    edit(&mut settings);
    let mut state = State::new(settings, Vec::new());
    state.set_theme_files(Vec::new());
    state.update(Event::Agent(AgentEvent::Session(SessionEvent::Opened {
        id: "s1".into(),
        cwd: PathBuf::from("/work"),
        additional_directories: Vec::new(),
    })));
    state.update(Event::Resize {
        columns: 60,
        rows: 20,
    });
    state
}

fn press(state: &mut State, name: &str) {
    state.update(Event::Key(Key::parse(name).expect("valid key name")));
}

fn type_text(state: &mut State, text: &str) {
    for c in text.chars() {
        let code = if c == ' ' {
            KeyCode::Space
        } else {
            KeyCode::Char(c)
        };
        state.update(Event::Key(Key::plain(code)));
    }
}

fn agent_says(state: &mut State, text: &str) {
    state.update(session_update(SessionUpdate::MessageChunk {
        kind: MessageKind::Agent,
        id: Some("a1".into()),
        block: ContentBlock::Text(text.into()),
    }));
}

fn tool_call(state: &mut State, id: &str, title: &str, status: ToolStatus) {
    state.update(session_update(SessionUpdate::ToolCall(Box::new(
        ToolCallUpdate {
            id: ToolCallId::from(id),
            title: Field::Value(title.into()),
            status: Field::Value(status),
            ..ToolCallUpdate::default()
        },
    ))));
}

fn screen_size(state: &State, columns: u16, rows: u16) -> Terminal<TestBackend> {
    let mut terminal = Terminal::new(TestBackend::new(columns, rows)).unwrap();
    terminal
        .draw(|frame| lott_tui::view(state, frame))
        .expect("the screen draws");
    terminal
}

fn screen(state: &State) -> Terminal<TestBackend> {
    screen_size(state, 60, 20)
}

fn lines(buffer: &Buffer) -> Vec<String> {
    (0..buffer.area.height)
        .map(|y| {
            (0..buffer.area.width)
                .map(|x| buffer[(x, y)].symbol())
                .collect::<String>()
                .trim_end()
                .to_owned()
        })
        .collect()
}

fn assert_ascii(state: &State, columns: u16, rows: u16) {
    let terminal = screen_size(state, columns, rows);
    for (y, line) in lines(terminal.backend().buffer()).iter().enumerate() {
        for c in line.chars() {
            assert!(
                ('\u{20}'..='\u{7e}').contains(&c),
                "{c:?} on row {y}: {line:?}"
            );
        }
    }
}

// Scenario: accessibility > ASCII symbols > Screen with only ASCII
#[test]
fn each_character_of_a_conversation_screen_is_ascii() {
    let mut state = conversation(|s| s.ui.ascii = true);
    type_text(&mut state, "hi");
    press(&mut state, "enter");
    tool_call(&mut state, "t1", "Read a file", ToolStatus::Completed);
    tool_call(&mut state, "t2", "Run it", ToolStatus::Failed);
    agent_says(&mut state, "ok");
    assert_ascii(&state, 60, 20);
}

// Scenario: accessibility > ASCII symbols > Agent text stays
#[test]
fn agent_text_keeps_its_characters_with_ascii() {
    let mut state = conversation(|s| s.ui.ascii = true);
    agent_says(&mut state, "naïve → done");
    let terminal = screen(&state);
    assert!(
        lines(terminal.backend().buffer())
            .iter()
            .any(|l| l.contains("naïve → done"))
    );
}

#[allow(dead_code)]
fn unused(_: Colors) {}

fn ascii_after(name: &str, steps: impl FnOnce(&mut State)) {
    let mut state = conversation(|s| s.ui.ascii = true);
    steps(&mut state);
    let terminal = screen(&state);
    for (y, line) in lines(terminal.backend().buffer()).iter().enumerate() {
        for c in line.chars() {
            assert!(
                ('\u{20}'..='\u{7e}').contains(&c),
                "{name}: {c:?} on row {y}: {line:?}"
            );
        }
    }
}

#[test]
fn the_overlays_draw_only_ascii() {
    ascii_after("palette", |s| press(s, "ctrl+p"));
    ascii_after("help", |s| press(s, "f1"));
    ascii_after("status", |s| {
        type_text(s, "/status");
        press(s, "enter");
    });
    ascii_after("sessions", |s| {
        type_text(s, "/sessions");
        press(s, "enter");
    });
    ascii_after("slash list", |s| type_text(s, "/"));
    ascii_after("busy footer", |s| {
        s.update(session_update(SessionUpdate::State(StateReport {
            state: ReportedState::Running,
            stop_reason: None,
            background: None,
        })));
        agent_says(s, "a **b** `c`\n\n- x\n\n> q");
        tool_call(s, "t1", "Read a", ToolStatus::InProgress);
    });
    ascii_after("finished turn", |s| {
        s.update(session_update(SessionUpdate::TurnUsage(
            lott_core::model::TokenUse {
                input: Some(12345),
                output: Some(950),
                total: 13295,
                thought: None,
                cached_read: None,
                cached_write: None,
            },
        )));
        s.update(session_update(SessionUpdate::State(StateReport {
            state: ReportedState::Idle,
            stop_reason: Some(lott_core::model::StopReason::EndTurn),
            background: None,
        })));
    });
    ascii_after("footer message", |s| {
        s.set_footer_message("Stash is full · x")
    });
}

// Scenario: accessibility > ASCII symbols > Shared ASCII forms
#[test]
fn the_shared_symbols_have_their_ascii_forms() {
    let mut state = conversation(|s| s.ui.ascii = true);
    state.update(session_update(SessionUpdate::State(StateReport {
        state: ReportedState::Running,
        stop_reason: None,
        background: None,
    })));
    state.set_footer_message("A long message that cannot fit in the footer of this screen at all");
    let terminal = screen(&state);
    let rows = lines(terminal.backend().buffer());
    // The rule of the composer has `-`, and its row has the ASCII icons.
    let rule = rows
        .iter()
        .position(|r| !r.is_empty() && r.chars().all(|c| c == '-'))
        .expect("a rule");
    let row = &rows[rule + 1];
    assert_eq!(row.chars().nth(1), Some('>'), "{row:?}");
    assert_eq!(row.trim_end().chars().last(), Some('<'), "{row:?}");
    // The ellipsis of a cut message.
    assert!(rows.last().unwrap().contains("..."), "{rows:?}");
    // The spinner of the status row is an ASCII mark in column 1: a frame, or the
    // still mark of a screen with no motion.
    assert!(
        rows.iter().any(
            |r| r.contains("Working") && r.chars().nth(1).is_some_and(|c| "|/-\\*".contains(c))
        ),
        "{rows:?}"
    );
}

// Scenario: accessibility > Colour is never the only signal > Failed tool call without colour
#[test]
fn a_failed_tool_call_has_another_mark_than_a_completed_one_without_colour() {
    // The detail is full, so that each tool call shows its own row.
    let mut state = conversation(|s| {
        s.ui.colors = Colors::None;
        s.transcript.detail = lott_core::settings::Detail::Full;
    });
    tool_call(&mut state, "t1", "Read a", ToolStatus::Completed);
    tool_call(&mut state, "t2", "Read b", ToolStatus::Failed);
    let terminal = screen(&state);
    let rows = lines(terminal.backend().buffer());
    let mark = |title: &str| {
        let row = rows.iter().find(|r| r.contains(title)).expect("a row");
        // The status icon is at the right edge, in the column before the last.
        row.trim_end().chars().last().unwrap()
    };
    assert_ne!(mark("Read a"), mark("Read b"), "{rows:?}");
}

// Scenario: accessibility > Colour is never the only signal > Selected row without colour
#[test]
fn the_selected_row_of_a_list_starts_with_an_angle_without_colour() {
    let mut state = conversation(|s| s.ui.colors = Colors::None);
    press(&mut state, "ctrl+p");
    press(&mut state, "down");
    let terminal = screen(&state);
    let rows = lines(terminal.backend().buffer());
    // Row 0 is the title rule and row 1 is a heading. The list starts at row 2.
    let marked: Vec<usize> = (2..rows.len())
        .filter(|&i| rows[i].starts_with('▌'))
        .collect();
    assert_eq!(marked, vec![3], "the second row of the list: {rows:#?}");
}

fn cursor(terminal: &mut Terminal<TestBackend>) -> (u16, u16) {
    let position = terminal.get_cursor_position().expect("a cursor");
    (position.x, position.y)
}

// Scenario: accessibility > Real cursor in a list > Cursor follows the selection
#[test]
fn the_cursor_is_on_the_first_cell_of_the_selected_row() {
    let mut state = conversation(|_| {});
    state.update(Event::Agent(AgentEvent::Abilities {
        abilities: lott_core::Abilities {
            list_sessions: true,
            ..lott_core::Abilities::default()
        },
        auth_methods: Vec::new(),
    }));
    press(&mut state, "f2");
    let stored = |id: &str, title: &str| lott_core::StoredSession {
        id: id.into(),
        cwd: PathBuf::from("/work"),
        title: Some(title.to_owned()),
        updated_at: Some(SystemTime::UNIX_EPOCH),
    };
    state.update(Event::Agent(AgentEvent::SessionList {
        sessions: vec![stored("s8", "Eight"), stored("s9", "Nine")],
        next_cursor: None,
    }));
    let mut before = screen(&state);
    let first = cursor(&mut before);
    press(&mut state, "down");
    let mut after = screen(&state);
    let (x, y) = cursor(&mut after);
    assert_eq!(y, first.1 + 1, "one row down");
    assert_eq!(x, first.0, "the first cell of the row");
    assert_eq!(x, 0);
}

// Scenario: accessibility > Real cursor in a list > Filter with no row
#[test]
fn the_cursor_is_at_the_end_of_a_filter_that_matches_no_row() {
    let mut state = conversation(|_| {});
    press(&mut state, "ctrl+p");
    type_text(&mut state, "zzzz");
    let mut terminal = screen(&state);
    let rows = lines(terminal.backend().buffer());
    // The filter is in the composer row, after the user icon.
    let y = rows
        .iter()
        .position(|r| r.contains("zzzz"))
        .expect("the filter");
    let x = rows[y].chars().position(|c| c == 'z').unwrap() + 4;
    assert_eq!(
        cursor(&mut terminal),
        (u16::try_from(x).unwrap(), u16::try_from(y).unwrap())
    );
}

use lott_core::model::{
    Diff, OptionKind, PendingRequest, PermissionOption, RequestKind, ToolContent,
};

fn asking(columns: u16, rows: u16, diff_lines: usize, base: Instant) -> State {
    let mut state = State::default();
    state.update_at(Event::Resize { columns, rows }, base);
    state.update_at(
        Event::Agent(AgentEvent::Session(SessionEvent::Opened {
            id: "s1".into(),
            cwd: PathBuf::from("/work"),
            additional_directories: Vec::new(),
        })),
        base,
    );
    let new_text: String = (0..diff_lines).map(|i| format!("line {i}\n")).collect();
    state.update_at(
        session_update(SessionUpdate::ToolCall(Box::new(ToolCallUpdate {
            id: "t1".into(),
            title: Field::Value("Edit a.rs".into()),
            content: Field::Value(vec![ToolContent::Diff(Diff {
                path: "/work/a.rs".into(),
                old_text: Some("old\n".into()),
                new_text,
            })]),
            ..ToolCallUpdate::default()
        }))),
        base,
    );
    let option = |id: &str, name: &str, kind| PermissionOption {
        id: id.into(),
        name: name.into(),
        kind,
    };
    state.update_at(
        session_update(SessionUpdate::RequestWaiting(PendingRequest {
            id: "r1".into(),
            kind: RequestKind::Permission {
                details: None,
                tool_call: Some("t1".into()),
                options: vec![
                    option("a", "Allow once", OptionKind::AllowOnce),
                    option("b", "Allow always", OptionKind::AllowAlways),
                    option("c", "Reject once", OptionKind::RejectOnce),
                    option("d", "Reject always", OptionKind::RejectAlways),
                ],
            },
        })),
        base,
    );
    state.take_commands();
    state
}

// Scenario: accessibility > No time limit for the user > Permission dialog waits
#[test]
fn a_permission_dialog_waits_for_an_hour() {
    let base = Instant::now();
    let mut state = asking(60, 16, 3, base);
    state.update_at(Event::Tick, base + Duration::from_secs(3600));
    let terminal = screen_size(&state, 60, 16);
    let text = lines(terminal.backend().buffer()).join("\n");
    assert!(text.contains("Allow once"), "{text}");
    assert!(state.take_commands().is_empty(), "no answer was sent");
}

// Scenario: accessibility > Use at the smallest screen > Palette at the smallest screen
#[test]
fn the_palette_covers_the_smallest_screen_and_reaches_each_row() {
    let mut state = conversation(|_| {});
    state.update(Event::Resize {
        columns: 40,
        rows: 10,
    });
    press(&mut state, "ctrl+p");
    let terminal = screen_size(&state, 40, 10);
    let rows = lines(terminal.backend().buffer());
    assert!(rows[0].starts_with("── Commands "), "{rows:#?}");
    // Down reaches each row: the cursor marks the selected row on the screen.
    let mut deepest = 0;
    for step in 0..14 {
        let mut terminal = screen_size(&state, 40, 10);
        let (x, y) = cursor(&mut terminal);
        assert_eq!(x, 0, "step {step}");
        assert!((2..=8).contains(&y), "step {step}: row {y}");
        deepest = deepest.max(y);
        press(&mut state, "down");
    }
    assert_eq!(deepest, 8, "the last visible row is reached");
    // Enter runs a row.
    let mut state = conversation(|_| {});
    state.update(Event::Resize {
        columns: 40,
        rows: 10,
    });
    press(&mut state, "ctrl+p");
    type_text(&mut state, "app.status");
    press(&mut state, "enter");
    let terminal = screen_size(&state, 40, 10);
    let text = lines(terminal.backend().buffer()).join("\n");
    assert!(
        !text.contains("Commands") && text.contains("lott:"),
        "{text}"
    );
}

// Scenario: accessibility > Use at the smallest screen > Permission dialog at the smallest screen
#[test]
fn the_permission_dialog_covers_the_smallest_screen() {
    let base = Instant::now();
    let mut state = asking(40, 10, 50, base);
    let terminal = screen_size(&state, 40, 10);
    let rows = lines(terminal.backend().buffer());
    assert!(
        rows.iter()
            .any(|row| row.contains("Permission · Edit a.rs")),
        "{rows:#?}"
    );
    // The band covers each row above the footer.
    assert!(
        rows[..9].iter().all(|row| row.starts_with('▌')),
        "{rows:#?}"
    );
    let all = rows.join("\n");
    // Each option is reachable with Down.
    for name in ["Allow once", "Allow always", "Reject once", "Reject always"] {
        let mut seen = false;
        let mut probe = asking(40, 10, 50, base);
        for step in 0..4u64 {
            let t = screen_size(&probe, 40, 10);
            if lines(t.backend().buffer()).join("\n").contains(name) {
                seen = true;
                break;
            }
            probe.update_at(
                Event::Key(Key::parse("down").unwrap()),
                base + Duration::from_secs(1 + step),
            );
        }
        assert!(seen, "{name} is not reachable: {all}");
    }
    // The key `2` answers with the second option after the key guard.
    state.update_at(
        Event::Key(Key::plain(KeyCode::Char('2'))),
        base + Duration::from_secs(1),
    );
    let commands = state.take_commands();
    assert_eq!(commands.len(), 1, "{commands:?}");
    assert!(format!("{commands:?}").contains("\"b\""), "{commands:?}");
}

fn status_text(state: &State) -> String {
    let terminal = screen_size(state, 60, 40);
    lines(terminal.backend().buffer()).join("\n")
}

fn open_status(state: &mut State) {
    type_text(state, "/status");
    press(state, "enter");
}

// Scenario: accessibility > List of footer messages > Message that the user missed
#[test]
fn the_status_view_lists_a_footer_message_that_went_away() {
    let mut state = conversation(|_| {});
    state.set_wall_time(SystemTime::UNIX_EPOCH + Duration::from_secs(14 * 3600 + 5 * 60 + 9));
    state.set_footer_message("Copied 3 lines (osc52)");
    press(&mut state, "x");
    assert_eq!(state.footer_message(), None, "the message went away");
    press(&mut state, "backspace");
    type_text(&mut state, "/status");
    press(&mut state, "enter");
    let text = status_text(&state);
    let at = text.find("Messages").expect("the title");
    assert!(
        text[at..].contains("14:05:09 Copied 3 lines (osc52)"),
        "{text}"
    );
}

// Scenario: accessibility > List of footer messages > More than 20 messages
#[test]
fn the_status_view_keeps_the_last_20_footer_messages() {
    let mut state = conversation(|_| {});
    for number in 1..=25 {
        state.set_footer_message(format!("message {number}"));
        press(&mut state, "x");
        press(&mut state, "backspace");
    }
    open_status(&mut state);
    let messages = state.footer_messages();
    assert_eq!(messages.len(), 20);
    assert!(messages[0].ends_with("message 25"), "the newest first");
    assert!(messages[19].ends_with("message 6"));
}

#[test]
fn the_status_view_says_when_there_is_no_message() {
    let mut state = conversation(|_| {});
    open_status(&mut state);
    let text = status_text(&state);
    assert!(text.contains("No messages"), "{text}");
}

// Scenario: accessibility > Colour is never the only signal > Signal table
#[test]
fn each_state_of_the_signal_table_has_its_signal_without_colour() {
    let mut state = conversation(|s| {
        s.ui.colors = Colors::None;
        s.transcript.detail = lott_core::settings::Detail::Full;
    });
    // The status of a tool call.
    for (id, status) in [
        ("t1", ToolStatus::Pending),
        ("t2", ToolStatus::InProgress),
        ("t3", ToolStatus::Completed),
        ("t4", ToolStatus::Failed),
        ("t5", ToolStatus::Cancelled),
        ("t6", ToolStatus::Stopped),
        ("t7", ToolStatus::Paused),
    ] {
        tool_call(&mut state, id, &format!("Call {id}"), status);
    }
    // The status of a plan entry.
    state.update(session_update(SessionUpdate::Plan {
        id: "default".into(),
        plan: lott_core::model::Plan::Items(
            [
                ("Todo", lott_core::model::EntryStatus::Pending),
                ("Doing", lott_core::model::EntryStatus::InProgress),
                ("Done", lott_core::model::EntryStatus::Completed),
            ]
            .into_iter()
            .map(|(content, status)| lott_core::model::PlanEntry {
                content: content.to_owned(),
                priority: lott_core::model::Priority::Medium,
                status,
            })
            .collect(),
        ),
    }));
    // The kind of a note.
    state.set_footer_message("A footer message");
    let terminal = screen_size(&state, 60, 40);
    let rows = lines(terminal.backend().buffer());
    let mark_of = |text: &str| -> char {
        let row = rows
            .iter()
            .find(|r| r.contains(text))
            .unwrap_or_else(|| panic!("no {text}: {rows:#?}"));
        // The status icon is at the right edge, in the column before the last.
        row.trim_end().chars().last().unwrap()
    };
    let marks: Vec<char> = (1..=7).map(|n| mark_of(&format!("Call t{n}"))).collect();
    assert_eq!(marks[0], '○');
    assert_eq!(marks[2], '✓');
    assert_eq!(marks[3], '✗');
    assert_eq!(marks[4], '⊘');
    assert_eq!(marks[5], '◌');
    assert_eq!(marks[6], '‖');
    let mut unique = marks.clone();
    unique.sort_unstable();
    unique.dedup();
    assert_eq!(unique.len(), 7, "each status has its own mark: {marks:?}");
    assert!(
        rows.iter().any(|r| r.contains("Plan 1/3 ▸ Doing")),
        "{rows:#?}"
    );
}

// Scenario: accessibility > Colour is never the only signal > Signal table
#[test]
fn the_selected_option_and_the_diff_lines_have_their_signals_without_colour() {
    let base = Instant::now();
    let mut state = asking(60, 20, 2, base);
    state.update(Event::Resize {
        columns: 60,
        rows: 20,
    });
    let terminal = screen_size(&state, 60, 20);
    let rows = lines(terminal.backend().buffer());
    let buffer = terminal.backend().buffer();
    let (x, y) = rows
        .iter()
        .enumerate()
        .find_map(|(y, row)| {
            row.find("Allow once")
                .map(|byte| (row[..byte].chars().count(), y))
        })
        .unwrap_or_else(|| panic!("no selected option: {rows:#?}"));
    assert!(
        buffer[(u16::try_from(x).unwrap(), u16::try_from(y).unwrap())]
            .modifier
            .contains(Modifier::REVERSED),
        "{rows:#?}"
    );
    assert!(rows.iter().any(|r| r.contains("- old")), "{rows:#?}");
    assert!(rows.iter().any(|r| r.contains("+ line 0")), "{rows:#?}");
}

// ---- The rows of the signal table, one test for each kind of state. ----

use lott_core::model::{
    ChildState, ConfigOption, ConfigValue, ContextUse, EntryStatus, Notice, Plan, PlanEntry,
    Priority, SelectValue, Severity, StopReason, SubagentUpdate, TurnError,
};
use ratatui::style::Modifier;

fn report(state: &mut State, id: &str, reported: ReportedState, stop: Option<StopReason>) {
    state.update(Event::Agent(AgentEvent::Session(SessionEvent::Update {
        session: id.into(),
        time: Some(SystemTime::UNIX_EPOCH),
        update: SessionUpdate::State(StateReport {
            state: reported,
            stop_reason: stop,
            background: None,
        }),
    })));
}

fn screen_rows(state: &State, columns: u16, rows: u16) -> Vec<String> {
    let terminal = screen_size(state, columns, rows);
    lines(terminal.backend().buffer())
}

fn has_row(rows: &[String], text: &str) -> bool {
    rows.iter().any(|row| row.contains(text))
}

// Scenario: accessibility > Colour is never the only signal > Signal table
#[test]
fn the_session_marks_show_without_colour() {
    let mut state = conversation(|s| s.ui.colors = Colors::None);
    for id in ["s2", "s3", "s4", "s6", "s5"] {
        state.update(Event::Agent(AgentEvent::Session(SessionEvent::Opened {
            id: id.into(),
            cwd: PathBuf::from("/work"),
            additional_directories: Vec::new(),
        })));
    }
    report(&mut state, "s2", ReportedState::Running, None);
    report(&mut state, "s3", ReportedState::RequiresAction, None);
    report(&mut state, "s4", ReportedState::Running, None);
    report(
        &mut state,
        "s4",
        ReportedState::Idle,
        Some(StopReason::Error(None)),
    );
    report(&mut state, "s6", ReportedState::Running, None);
    report(
        &mut state,
        "s6",
        ReportedState::Idle,
        Some(StopReason::EndTurn),
    );
    report(&mut state, "s5", ReportedState::Unknown, None);
    state.update(Event::Agent(AgentEvent::Abilities {
        abilities: lott_core::Abilities {
            list_sessions: true,
            ..lott_core::Abilities::default()
        },
        auth_methods: Vec::new(),
    }));
    press(&mut state, "f2");
    let rows = screen_rows(&state, 60, 20).join("\n");
    for mark in ["●", "!", "✗", "?", "•", "○"] {
        assert!(rows.contains(mark), "no session mark {mark}: {rows}");
    }
}

// Scenario: accessibility > Colour is never the only signal > Signal table
#[test]
fn the_child_state_marks_show_without_colour() {
    let mut state = conversation(|s| s.ui.colors = Colors::None);
    let child = |state: &mut State, id: &str, reported: ReportedState, stop: Option<StopReason>| {
        state.update(session_update(SessionUpdate::Subagent(Box::new(
            SubagentUpdate {
                session: id.into(),
                title: Field::Value(format!("Child {id}")),
                state: Field::Value(ChildState {
                    state: reported,
                    stop_reason: stop,
                }),
                ..SubagentUpdate::default()
            },
        ))));
    };
    child(&mut state, "c1", ReportedState::Running, None);
    child(&mut state, "c2", ReportedState::RequiresAction, None);
    child(
        &mut state,
        "c3",
        ReportedState::Idle,
        Some(StopReason::Error(None)),
    );
    child(&mut state, "c4", ReportedState::Idle, None);
    child(&mut state, "c5", ReportedState::Unknown, None);
    state.update(Event::Run(
        lott_core::action::action("subagent.view").unwrap(),
    ));
    let rows = screen_rows(&state, 60, 20);
    let mark_of = |title: &str| {
        let row = rows
            .iter()
            .find(|r| r.contains(title))
            .unwrap_or_else(|| panic!("{title}: {rows:#?}"));
        row.trim_start_matches(['▌', '>', ' ', '│'])
            .chars()
            .next()
            .unwrap()
    };
    assert_eq!(mark_of("Child c1"), '●');
    assert_eq!(mark_of("Child c2"), '!');
    assert_eq!(mark_of("Child c3"), '✗');
    assert_eq!(mark_of("Child c4"), '○');
    assert_eq!(mark_of("Child c5"), '?');
}

// Scenario: accessibility > Colour is never the only signal > Signal table
#[test]
fn the_plan_entry_marks_and_the_line_through_show_without_colour() {
    let mut state = conversation(|s| s.ui.colors = Colors::None);
    let entry = |content: &str, status| PlanEntry {
        content: content.to_owned(),
        priority: Priority::Medium,
        status,
    };
    state.update(session_update(SessionUpdate::Plan {
        id: "default".into(),
        plan: Plan::Items(vec![
            entry("Todo", EntryStatus::Pending),
            entry("Doing", EntryStatus::InProgress),
            entry("Done", EntryStatus::Completed),
            entry("Dropped", EntryStatus::Cancelled),
        ]),
    }));
    state.update(Event::Run(
        lott_core::action::action("plan.toggle").unwrap(),
    ));
    let terminal = screen_size(&state, 60, 20);
    let buffer = terminal.backend().buffer();
    let rows = lines(buffer);
    for text in ["□ Todo", "▸ Doing", "✓ Done", "⊘ Dropped"] {
        assert!(has_row(&rows, text), "{text}: {rows:#?}");
    }
    let y = rows.iter().position(|r| r.contains("Dropped")).unwrap();
    let x = rows[y].chars().position(|c| c == 'D').unwrap();
    assert!(
        buffer[(u16::try_from(x).unwrap(), u16::try_from(y).unwrap())]
            .modifier
            .contains(Modifier::CROSSED_OUT),
        "the line through a cancelled entry"
    );
}

// Scenario: accessibility > Colour is never the only signal > Signal table
#[test]
fn the_note_and_notice_marks_show_without_colour() {
    let mut state = conversation(|s| s.ui.colors = Colors::None);
    for (stop, text) in [
        (StopReason::Cancelled, " ·  Interrupted"),
        (StopReason::Refusal, " !  The agent refused"),
        (
            StopReason::Error(Some(TurnError {
                code: -32603,
                message: "boom".into(),
            })),
            " ✗  Error -32603: boom",
        ),
    ] {
        report(&mut state, "s1", ReportedState::Running, None);
        report(&mut state, "s1", ReportedState::Idle, Some(stop));
        let rows = screen_rows(&state, 60, 20);
        assert!(has_row(&rows, text), "{text}: {rows:#?}");
    }
    for (severity, title, mark) in [
        (Severity::Info, "Info title", "·"),
        (Severity::Warning, "Warn title", "!"),
        (Severity::Error, "Error title", "✗"),
    ] {
        state.update(session_update(SessionUpdate::Notice(Notice {
            severity,
            title: title.into(),
            description: None,
        })));
        let rows = screen_rows(&state, 60, 20);
        assert!(
            has_row(&rows, &format!(" {mark}  {title}")),
            "{title}: {rows:#?}"
        );
    }
}

fn select(id: &str, category: &str, current: &str, names: &[(&str, &str)]) -> ConfigOption {
    ConfigOption {
        id: id.into(),
        name: id.into(),
        description: None,
        category: Some(category.into()),
        value: ConfigValue::Select {
            current: current.into(),
            values: names
                .iter()
                .map(|(value, name)| SelectValue {
                    id: (*value).into(),
                    name: (*name).into(),
                    description: None,
                    group: None,
                })
                .collect(),
        },
    }
}

// Scenario: accessibility > Colour is never the only signal > Signal table
#[test]
fn the_selected_row_of_a_value_picker_has_a_mark_and_the_cursor() {
    let mut state = conversation(|s| s.ui.colors = Colors::None);
    state.update(session_update(SessionUpdate::ConfigOptions(vec![select(
        "model",
        "model",
        "haiku",
        &[("opus", "Opus"), ("haiku", "Haiku")],
    )])));
    press(&mut state, "alt+m");
    let mut terminal = screen(&state);
    let rows = lines(terminal.backend().buffer());
    let haiku = rows.iter().position(|r| r.contains("Haiku")).unwrap();
    let opus = rows.iter().position(|r| r.contains("Opus")).unwrap();
    assert!(rows[haiku].starts_with('▌'), "{rows:#?}");
    assert!(!rows[opus].starts_with('▌'), "{rows:#?}");
    let (x, y) = cursor(&mut terminal);
    assert_eq!((usize::from(y), x), (haiku, 0), "{rows:#?}");
}

// Scenario: accessibility > Colour is never the only signal > Signal table
#[test]
fn the_context_warning_and_the_mode_name_show_without_colour() {
    let mut state = conversation(|s| {
        s.ui.colors = Colors::None;
        s.footer.items = vec!["mode".into(), "context".into()];
    });
    state.update(session_update(SessionUpdate::ConfigOptions(vec![select(
        "mode",
        "mode",
        "plan",
        &[("default", "Default"), ("plan", "Plan")],
    )])));
    state.update(session_update(SessionUpdate::Usage {
        context: Field::Value(ContextUse {
            used: 85,
            size: 100,
        }),
        cost: Field::Keep,
    }));
    let rows = screen_rows(&state, 60, 20);
    let footer = rows.last().unwrap();
    assert!(footer.contains("Plan"), "{footer}");
    assert!(footer.contains("ctx 85% !"), "{footer}");
}

// Scenario: accessibility > Colour is never the only signal > Signal table
#[test]
fn a_link_is_underlined_and_a_search_match_is_reversed_without_colour() {
    let mut state = conversation(|s| s.ui.colors = Colors::None);
    agent_says(
        &mut state,
        "see [the docs](https://example.com) for the port",
    );
    let terminal = screen(&state);
    let buffer = terminal.backend().buffer();
    let rows = lines(buffer);
    let y = rows.iter().position(|r| r.contains("the docs")).unwrap();
    let x = rows[y].find("the docs").unwrap();
    let x = u16::try_from(rows[y][..x].chars().count()).unwrap();
    assert!(
        buffer[(x, u16::try_from(y).unwrap())]
            .modifier
            .contains(Modifier::UNDERLINED),
        "the link"
    );
    press(&mut state, "f3");
    press(&mut state, "/");
    type_text(&mut state, "port");
    press(&mut state, "enter");
    let terminal = screen(&state);
    let buffer = terminal.backend().buffer();
    let rows = lines(buffer);
    let y = rows.iter().position(|r| r.contains("port")).unwrap();
    let x = u16::try_from(
        rows[y]
            .find("port")
            .map(|b| rows[y][..b].chars().count())
            .unwrap(),
    )
    .unwrap();
    assert!(
        buffer[(x, u16::try_from(y).unwrap())]
            .modifier
            .contains(Modifier::REVERSED),
        "the search match"
    );
}

#[test]
fn the_history_search_marks_and_points_at_its_selected_row() {
    let mut state = conversation(|s| s.ui.colors = Colors::None);
    for text in ["first prompt", "second prompt"] {
        type_text(&mut state, text);
        press(&mut state, "enter");
        report(
            &mut state,
            "s1",
            ReportedState::Idle,
            Some(StopReason::EndTurn),
        );
    }
    press(&mut state, "ctrl+r");
    let mut terminal = screen(&state);
    let rows = lines(terminal.backend().buffer());
    let marked = rows
        .iter()
        .position(|r| r.starts_with('▌') && r.contains("prompt"))
        .unwrap_or_else(|| panic!("{rows:#?}"));
    let (x, y) = cursor(&mut terminal);
    assert_eq!((usize::from(y), x), (marked, 0), "{rows:#?}");
}

#[test]
fn the_status_view_lists_each_occurrence_of_a_repeated_footer_message() {
    let mut state = conversation(|_| {});
    state.set_wall_time(SystemTime::UNIX_EPOCH + Duration::from_secs(14 * 3600 + 5 * 60 + 9));
    state.set_footer_message("Copied 3 lines (osc52)");
    state.set_wall_time(SystemTime::UNIX_EPOCH + Duration::from_secs(14 * 3600 + 5 * 60 + 20));
    state.set_footer_message("Copied 3 lines (osc52)");
    let messages = state.footer_messages();
    assert_eq!(
        messages,
        [
            "14:05:20 Copied 3 lines (osc52)",
            "14:05:09 Copied 3 lines (osc52)"
        ]
    );
}

#[test]
fn the_login_confirmation_covers_the_smallest_screen() {
    use lott_core::{AuthKind, AuthMethod};
    let mut state = State::default();
    state.set_directory(PathBuf::from("/work/app"));
    state.set_agent_command(lott_core::AgentCommand {
        program: "fake-agent".into(),
        args: Vec::new(),
        env: Default::default(),
        protocol: Default::default(),
    });
    state.update(Event::Resize {
        columns: 40,
        rows: 10,
    });
    state.update(Event::Agent(AgentEvent::Abilities {
        abilities: lott_core::Abilities::default(),
        auth_methods: vec![AuthMethod {
            id: "login".into(),
            name: "Log in".into(),
            description: None,
            kind: AuthKind::Terminal {
                args: vec!["a".into()],
                env: Vec::new(),
            },
        }],
    }));
    state.update(Event::Agent(AgentEvent::Connected {
        name: "Fake Agent".into(),
    }));
    state.update(Event::Run(
        lott_core::action::action("agent.login").unwrap(),
    ));
    press(&mut state, "enter");
    let rows = screen_rows(&state, 40, 10);
    // The band takes the rows above the footer, and the footer shows the hints.
    assert!(rows[9].starts_with(" Enter run"), "{rows:#?}");
    assert!(
        rows.iter()
            .any(|row| row.starts_with('▌') && row.contains("Run this command to log in?")),
        "{rows:#?}"
    );
}

#[test]
fn the_status_view_lists_the_messages_of_the_agent_picker() {
    use lott_core::{RegistryAvailability, RegistryEntry};
    let mut state = conversation(|_| {});
    let entry = |id: &str, quarantine: Option<&str>, availability| RegistryEntry {
        id: id.into(),
        name: id.into(),
        version: "1.0.0".into(),
        description: None,
        quarantine: quarantine.map(str::to_owned),
        license: None,
        plan: None,
        availability,
    };
    state.open_agent_picker();
    state.set_registry_entries(vec![
        entry(
            "a-quarantined",
            Some("Broken wheel"),
            RegistryAvailability::Binary {
                installed_version: None,
            },
        ),
        entry(
            "b-missing",
            None,
            RegistryAvailability::Unavailable(vec!["needs npx".into()]),
        ),
    ]);
    press(&mut state, "enter");
    press(&mut state, "down");
    press(&mut state, "enter");
    let messages = state.footer_messages();
    assert!(
        messages[1].ends_with("This agent is quarantined: Broken wheel"),
        "{messages:?}"
    );
    assert!(
        messages[0].ends_with("Not available here: needs npx"),
        "{messages:?}"
    );
}

// Scenario: transcript > Half rows of a user message > Half rows in ASCII
#[test]
fn the_half_rows_are_empty_rows_in_ascii() {
    let mut settings = Settings::default();
    settings.ui.ascii = true;
    let mut state = State::new(settings, Vec::new());
    let base = Instant::now();
    state.update_at(
        Event::Agent(AgentEvent::Session(SessionEvent::Opened {
            id: "s1".into(),
            cwd: PathBuf::from("/work"),
            additional_directories: Vec::new(),
        })),
        base,
    );
    for (kind, id, text) in [
        (lott_core::model::MessageKind::Agent, "m1", "a"),
        (lott_core::model::MessageKind::User, "m2", "b"),
        (lott_core::model::MessageKind::Agent, "m3", "c"),
    ] {
        state.update_at(
            Event::Agent(AgentEvent::Session(SessionEvent::Update {
                session: "s1".into(),
                time: None,
                update: SessionUpdate::MessageChunk {
                    kind,
                    id: Some(id.into()),
                    block: lott_core::model::ContentBlock::Text(text.into()),
                },
            })),
            base,
        );
    }

    let buffer = frame_at(&state, base);
    let text = |y: u16| {
        (0..buffer.area.width)
            .map(|x| buffer[(x, y)].symbol())
            .collect::<String>()
            .trim_end()
            .to_owned()
    };
    assert_eq!(text(0), " ~  a");
    assert_eq!(text(1), "");
    assert_eq!(text(2), " >  b");
    assert_eq!(text(3), "");
    assert_eq!(text(4), " ~  c");
    // The plane stays under the row of the message.
    for x in 0..=59 {
        assert_eq!(
            buffer[(x, 2)].bg,
            ratatui::style::Color::DarkGray,
            "column {x}"
        );
    }
}

// Requirement: tool-calls > Row of a tool call: the kind icon of a read in ASCII.
#[test]
fn read_row_in_ascii() {
    let mut settings = Settings::default();
    settings.ui.ascii = true;
    settings.ui.animations = false;
    settings.transcript.detail = lott_core::settings::Detail::Full;
    let mut state = State::new(settings, Vec::new());
    state.update(Event::Agent(AgentEvent::Session(SessionEvent::Opened {
        id: "s1".into(),
        cwd: PathBuf::from("/work"),
        additional_directories: Vec::new(),
    })));
    state.update(Event::Agent(AgentEvent::Session(SessionEvent::Update {
        session: "s1".into(),
        time: None,
        update: SessionUpdate::ToolCall(Box::new(lott_core::model::ToolCallUpdate {
            id: lott_core::model::ToolCallId::from("t1"),
            title: lott_core::model::Field::Value("Read a.txt".into()),
            kind: lott_core::model::Field::Value(lott_core::model::ToolKind::Read),
            status: lott_core::model::Field::Value(lott_core::model::ToolStatus::Completed),
            ..lott_core::model::ToolCallUpdate::default()
        })),
    })));
    let buffer = frame_at(&state, Instant::now());
    let y = row_of(&buffer, "Read a.txt");
    assert_eq!(buffer[(1, y)].symbol(), "r");
    let title: String = (4..14).map(|x| buffer[(x, y)].symbol()).collect();
    assert_eq!(title, "Read a.txt");
    assert!(
        (0..buffer.area.width).all(|x| buffer[(x, y)].symbol() != "|"),
        "no hairline"
    );
}

// Scenario: tool-calls > Mode switch tool call > Mode switch in ASCII
#[test]
fn mode_switch_in_ascii() {
    let mut state = conversation(|settings| {
        settings.ui.ascii = true;
        settings.transcript.detail = lott_core::settings::Detail::Compact;
    });
    let options = |current: &str| {
        let value = |id: &str, name: &str| lott_core::model::SelectValue {
            id: id.into(),
            name: name.into(),
            description: None,
            group: None,
        };
        session_update(SessionUpdate::ConfigOptions(vec![
            lott_core::model::ConfigOption {
                id: "mode".into(),
                name: "Mode".into(),
                description: None,
                category: Some("mode".into()),
                value: lott_core::model::ConfigValue::Select {
                    current: current.into(),
                    values: vec![value("plan", "Plan"), value("code", "Code")],
                },
            },
        ]))
    };
    state.update(options("plan"));
    state.update(session_update(SessionUpdate::ToolCall(Box::new(
        ToolCallUpdate {
            id: ToolCallId::from("m"),
            title: Field::Value("Switch".into()),
            kind: Field::Value(lott_core::model::ToolKind::SwitchMode),
            status: Field::Value(ToolStatus::InProgress),
            ..ToolCallUpdate::default()
        },
    ))));
    state.update(options("code"));
    let terminal = screen(&state);
    let buffer = terminal.backend().buffer();
    let y = row_of(buffer, "Plan -> Code");
    assert_eq!(buffer[(1, y)].symbol(), "%");
    let text: String = (4..16).map(|x| buffer[(x, y)].symbol()).collect();
    assert_eq!(text, "Plan -> Code");
}

// Scenario: subagents > Subagent item > Item in ASCII
#[test]
fn item_in_ascii() {
    let mut state = conversation(|settings| settings.ui.ascii = true);
    let base = Instant::now();
    state.update_at(
        session_update(SessionUpdate::Subagent(Box::new(
            lott_core::model::SubagentUpdate {
                session: "c1".into(),
                title: Field::Value("Explore".into()),
                state: Field::Value(lott_core::model::ChildState {
                    state: ReportedState::Running,
                    stop_reason: None,
                }),
                ..Default::default()
            },
        ))),
        base,
    );
    let buffer = frame_at(&state, base + Duration::from_secs(4));
    let y = row_of(&buffer, "Explore");
    assert_eq!(buffer[(1, y)].symbol(), "&");
    let row: String = (0..buffer.area.width)
        .map(|x| buffer[(x, y)].symbol())
        .collect();
    assert!(row.trim_end().ends_with("* 4s"), "{row:?}");
}

// Scenario: transcript > Blocks that are not text > Media in ASCII
#[test]
fn an_image_label_has_the_ascii_icon_and_keeps_its_separators() {
    let mut state = conversation(|s| s.ui.ascii = true);
    state.update(Event::Agent(AgentEvent::Session(SessionEvent::Update {
        session: "s1".into(),
        time: Some(SystemTime::UNIX_EPOCH),
        update: SessionUpdate::MessageChunk {
            kind: MessageKind::Agent,
            id: Some("m1".into()),
            block: ContentBlock::Image {
                mime_type: "image/png".into(),
                size: 2048,
                data: None,
            },
        },
    })));

    let rows = screen_rows(&state, 60, 20);
    assert!(
        rows.iter()
            .any(|row| row.trim() == "~  i Image · image/png · 2.0 KiB"),
        "{rows:#?}"
    );
}

// Scenario: plans > Entry priority > Low priority in ASCII
#[test]
fn low_priority_in_ascii() {
    let mut state = conversation(|s| s.ui.ascii = true);
    state.update(session_update(SessionUpdate::Plan {
        id: "default".into(),
        plan: Plan::Items(vec![PlanEntry {
            content: "a".to_owned(),
            priority: Priority::Low,
            status: EntryStatus::Pending,
        }]),
    }));
    state.update(Event::Run(
        lott_core::action::action("plan.toggle").unwrap(),
    ));

    let terminal = screen_size(&state, 60, 20);
    let rows = lines(terminal.backend().buffer());

    assert!(has_row(&rows, "[ ] v a"), "{rows:#?}");
}
