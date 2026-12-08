//! View rules of the `diagnostics` capability in `lott-tui`, on a backend in memory.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use lott_core::diagnostics::{
    ClockTime, Direction, EntryKind, IgnoreReason, LogEntry, ResponseOutcome,
};
use lott_core::{AgentEvent, Event, Key, KeyCode, Settings, State};
use ratatui::Terminal;
use ratatui::backend::TestBackend;

fn screen_rows(state: &State, columns: u16, rows: u16) -> Vec<String> {
    let mut terminal = Terminal::new(TestBackend::new(columns, rows)).unwrap();
    terminal
        .draw(|frame| lott_tui::view(state, frame))
        .expect("the screen draws");
    let buffer = terminal.backend().buffer();
    let width = usize::from(buffer.area.width);
    buffer
        .content
        .chunks(width)
        .map(|row| {
            row.iter()
                .map(|cell| cell.symbol())
                .collect::<String>()
                .trim_end()
                .to_owned()
        })
        // The text of a row starts in column 4, after the gutter.
        .map(|row| match row.char_indices().nth(4) {
            Some((at, _)) if row[..at].chars().all(|c| matches!(c, ' ' | '▌' | '|')) => {
                row[at..].to_owned()
            }
            _ => row,
        })
        .collect()
}

fn sample_time() -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(1_796_558_584)
}

#[allow(clippy::too_many_arguments)]
fn push_entry(
    state: &mut State,
    clock: ClockTime,
    direction: Direction,
    kind: EntryKind,
    method: Option<&str>,
    session_update: Option<&str>,
    request_id: Option<&str>,
    size: usize,
    text: &str,
    ignored: Option<IgnoreReason>,
) {
    state.update(Event::Agent(AgentEvent::LogEntry(Box::new(
        LogEntry::from_wire(
            sample_time(),
            clock,
            direction,
            kind,
            method.map(str::to_owned),
            session_update.map(str::to_owned),
            request_id.map(str::to_owned),
            size,
            text.to_owned(),
            ignored,
        ),
    ))));
}

// Scenario: diagnostics > Rows of the log > Row of a request
#[test]
fn row_of_a_request_shows_time_arrow_kind_method_id_and_size() {
    let mut state = State::default();
    push_entry(
        &mut state,
        ClockTime::new(12, 3, 4),
        Direction::Send,
        EntryKind::Request,
        Some("session/prompt"),
        None,
        Some("7"),
        1024,
        r#"{"jsonrpc":"2.0","id":7,"method":"session/prompt","params":{}}"#,
        None,
    );
    state.update(Event::Key(Key::plain(KeyCode::F(12))));

    let rows = screen_rows(&state, 100, 15);
    assert!(
        rows.iter()
            .any(|r| r == "12:03:04 → request session/prompt #7 1024 B"),
        "{rows:?}"
    );
}

// Scenario: diagnostics > Rows of the log > Row of an update
#[test]
fn row_of_an_update_shows_session_update_kind() {
    let mut state = State::default();
    push_entry(
        &mut state,
        ClockTime::new(12, 3, 5),
        Direction::Receive,
        EntryKind::Notification,
        Some("session/update"),
        Some("agent_message_chunk"),
        None,
        310,
        r#"{"jsonrpc":"2.0","method":"session/update","params":{"update":{"sessionUpdate":"agent_message_chunk"}}}"#,
        None,
    );
    state.update(Event::Key(Key::plain(KeyCode::F(12))));

    let rows = screen_rows(&state, 100, 15);
    assert!(
        rows.iter()
            .any(|r| r == "12:03:05 ← notification session/update agent_message_chunk 310 B"),
        "{rows:?}"
    );
}

// Scenario: diagnostics > Rows of the log > ASCII symbols
#[test]
fn ascii_setting_uses_ascii_direction_and_warning_marks() {
    let mut settings = Settings::default();
    settings.ui.ascii = true;
    let mut state = State::new(settings, Vec::new());
    push_entry(
        &mut state,
        ClockTime::new(12, 3, 4),
        Direction::Send,
        EntryKind::Request,
        Some("session/prompt"),
        None,
        Some("7"),
        1024,
        r#"{"jsonrpc":"2.0","id":7,"method":"session/prompt"}"#,
        None,
    );
    state.update(Event::Key(Key::plain(KeyCode::F(12))));

    let rows = screen_rows(&state, 100, 15);
    assert!(
        rows.iter()
            .any(|r| r == "12:03:04 > request session/prompt #7 1024 B"),
        "{rows:?}"
    );
}

// Scenario: diagnostics > Rows of responses and invalid lines > Row of an error response
#[test]
fn row_of_an_error_response_shows_method_id_error_code_and_size() {
    let mut state = State::default();
    push_entry(
        &mut state,
        ClockTime::new(12, 3, 6),
        Direction::Receive,
        EntryKind::Response(ResponseOutcome::Error(-32000)),
        Some("session/new"),
        None,
        Some("2"),
        96,
        r#"{"jsonrpc":"2.0","id":2,"error":{"code":-32000,"message":"fail"}}"#,
        None,
    );
    state.update(Event::Key(Key::plain(KeyCode::F(12))));

    let rows = screen_rows(&state, 100, 15);
    assert!(
        rows.iter()
            .any(|r| r == "12:03:06 ← response session/new #2 error -32000 96 B"),
        "{rows:?}"
    );
}

// Scenario: diagnostics > Rows of responses and invalid lines > Row of an invalid line
#[test]
fn row_of_an_invalid_line_shows_line_preview_and_size() {
    let mut state = State::default();
    push_entry(
        &mut state,
        ClockTime::new(12, 3, 7),
        Direction::Receive,
        EntryKind::InvalidLine,
        None,
        None,
        None,
        5,
        "hello",
        Some(IgnoreReason::InvalidLine),
    );
    state.update(Event::Key(Key::plain(KeyCode::F(12))));

    let rows = screen_rows(&state, 100, 15);
    assert!(
        rows.iter()
            .any(|r| r.contains("12:03:07 ← invalid line hello 5 B")),
        "{rows:?}"
    );
}

// Scenario: diagnostics > Log rows on a narrow screen > Screen of 40 columns
#[test]
fn narrow_screen_omits_time_and_size_and_fits_40_columns() {
    let mut state = State::default();
    push_entry(
        &mut state,
        ClockTime::new(12, 3, 4),
        Direction::Receive,
        EntryKind::Request,
        Some("session/request_permission"),
        None,
        Some("12"),
        512,
        r#"{"jsonrpc":"2.0","id":12,"method":"session/request_permission"}"#,
        None,
    );
    state.update(Event::Key(Key::plain(KeyCode::F(12))));

    let rows = screen_rows(&state, 40, 12);
    // The text starts in column 4, so the row is cut to 36 columns.
    assert!(
        rows.iter()
            .any(|r| r.starts_with("← request session/request_permis")),
        "{rows:?}"
    );
    assert!(rows.iter().all(|r| r.chars().count() <= 40), "{rows:?}");
}

// Scenario: diagnostics > Marks for ignored messages > Unknown update
#[test]
fn unknown_update_row_starts_with_warning_and_ends_with_ignored_reason() {
    let mut state = State::default();
    push_entry(
        &mut state,
        ClockTime::new(12, 3, 5),
        Direction::Receive,
        EntryKind::Notification,
        Some("session/update"),
        Some("_vendor_update"),
        None,
        90,
        r#"{"jsonrpc":"2.0","method":"session/update","params":{"update":{"sessionUpdate":"_vendor_update"}}}"#,
        Some(IgnoreReason::UnknownUpdate),
    );
    state.update(Event::Key(Key::plain(KeyCode::F(12))));

    let rows = screen_rows(&state, 120, 15);
    assert!(
        rows.iter()
            .any(|r| r.starts_with('⚠') && r.ends_with("ignored: unknown update")),
        "{rows:?}"
    );
}

// Scenario: diagnostics > Message detail > Detail of a request
#[test]
fn enter_expands_and_folds_pretty_printed_json_detail() {
    let mut state = State::default();
    let init = r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":1}}"#;
    push_entry(
        &mut state,
        ClockTime::new(12, 3, 4),
        Direction::Send,
        EntryKind::Request,
        Some("initialize"),
        None,
        Some("1"),
        init.len(),
        init,
        None,
    );
    state.update(Event::Key(Key::plain(KeyCode::F(12))));

    // Expand with Enter.
    state.update(Event::Key(Key::plain(KeyCode::Enter)));
    let rows = screen_rows(&state, 100, 20);
    let method_row = rows
        .iter()
        .position(|r| r.contains(r#""method": "initialize""#))
        .unwrap_or_else(|| panic!("missing method line in {rows:?}"));
    let version_row = rows
        .iter()
        .position(|r| r.contains(r#""protocolVersion": 1"#))
        .unwrap_or_else(|| panic!("missing protocolVersion line in {rows:?}"));
    assert_ne!(method_row, version_row);

    // Fold again with Enter.
    state.update(Event::Key(Key::plain(KeyCode::Enter)));
    let folded = screen_rows(&state, 100, 20);
    assert!(!folded.iter().any(|r| r.contains(r#""protocolVersion": 1"#)));
}

// Scenario: diagnostics > Message detail > Detail of a cut entry
#[test]
fn cut_entry_detail_ends_with_omitted_bytes_line() {
    let total = 2 * 1024 * 1024;
    let prefix = r#"{"jsonrpc":"2.0","id":7,"method":"session/prompt","params":{"data":""#;
    let suffix = r#""}}"#;
    let body = format!(
        "{prefix}{}{suffix}",
        "B".repeat(total - prefix.len() - suffix.len())
    );

    let mut state = State::default();
    push_entry(
        &mut state,
        ClockTime::new(12, 3, 4),
        Direction::Send,
        EntryKind::Request,
        Some("session/prompt"),
        None,
        Some("7"),
        body.len(),
        &body,
        None,
    );
    state.update(Event::Key(Key::plain(KeyCode::F(12))));
    state.update(Event::Key(Key::plain(KeyCode::Enter)));

    let rows = screen_rows(&state, 100, 15);
    assert!(rows.iter().any(|r| r == "… +2080768 bytes"), "{rows:?}");
}

// Scenario: diagnostics > Message detail > Escape sequence in a message
#[test]
fn escape_character_in_message_detail_shows_escaped_and_emits_no_esc_byte() {
    let mut state = State::default();
    let msg = r#"{"jsonrpc":"2.0","method":"session/update","params":{"text":"a\u001b[31mb"}}"#;
    push_entry(
        &mut state,
        ClockTime::new(12, 3, 4),
        Direction::Receive,
        EntryKind::Notification,
        Some("session/update"),
        None,
        None,
        msg.len(),
        msg,
        None,
    );
    state.update(Event::Key(Key::plain(KeyCode::F(12))));
    state.update(Event::Key(Key::plain(KeyCode::Enter)));

    let rows = screen_rows(&state, 100, 20);
    assert!(rows.iter().any(|r| r.contains(r"\u001b")), "{rows:?}");
    assert!(!rows.iter().any(|r| r.contains('\x1b')), "{rows:?}");
}

// Scenario: diagnostics > Agent error output section > Change of the section
#[test]
fn tab_switches_to_agent_error_output_section_and_shows_stderr_lines() {
    let mut state = State::default();
    state.update(Event::Agent(AgentEvent::ErrorLine("warn: slow".into())));
    state.update(Event::Key(Key::plain(KeyCode::F(12))));

    state.update(Event::Key(Key::plain(KeyCode::Tab)));

    let rows = screen_rows(&state, 100, 15);
    assert!(rows[0].contains("Agent error output"), "{rows:?}");
    assert!(rows.iter().any(|r| r == "warn: slow"), "{rows:?}");
}

// Scenario: diagnostics > Agent error output section > Agent that wrote nothing
#[test]
fn empty_agent_error_output_section_shows_no_error_output() {
    let mut state = State::default();
    state.update(Event::Key(Key::plain(KeyCode::F(12))));
    state.update(Event::Key(Key::plain(KeyCode::Tab)));

    let rows = screen_rows(&state, 100, 15);
    assert!(rows.iter().any(|r| r == "No error output"), "{rows:?}");
}

#[test]
fn empty_protocol_log_shows_title_and_no_messages() {
    let mut state = State::default();
    state.update(Event::Key(Key::plain(KeyCode::F(12))));

    let rows = screen_rows(&state, 80, 15);
    assert!(rows[0].contains("Protocol log"), "{rows:?}");
    assert!(rows.iter().any(|r| r == "No messages"), "{rows:?}");
}
