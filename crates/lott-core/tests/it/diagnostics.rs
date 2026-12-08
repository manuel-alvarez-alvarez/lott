//! The state and model rules of the `diagnostics` capability: events in, state out.

use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use lott_core::diagnostics::{
    ClockTime, Direction, EntryKind, IgnoreReason, LogEntry, LogSection, MAX_ENTRY_BYTES,
    MAX_LOG_ENTRIES, ResponseOutcome,
};
use lott_core::model::{Item, SessionEvent};
use lott_core::shell::{Focus, Overlay};
use lott_core::{AgentEvent, Event, Key, KeyCode, Modifiers, State};

fn sample_time() -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(1_796_558_584)
}

#[allow(clippy::too_many_arguments)]
fn entry(
    direction: Direction,
    kind: EntryKind,
    method: Option<&str>,
    session_update: Option<&str>,
    request_id: Option<&str>,
    size: usize,
    text: &str,
    ignored: Option<IgnoreReason>,
) -> LogEntry {
    LogEntry::from_wire(
        sample_time(),
        ClockTime::new(12, 3, 4),
        direction,
        kind,
        method.map(str::to_owned),
        session_update.map(str::to_owned),
        request_id.map(str::to_owned),
        size,
        text.to_owned(),
        ignored,
    )
}

fn push_notification(state: &mut State, name: &str) {
    let text = format!(r#"{{"jsonrpc":"2.0","method":"{name}"}}"#);
    let size = text.len();
    state.update(Event::Agent(AgentEvent::LogEntry(Box::new(entry(
        Direction::Receive,
        EntryKind::Notification,
        Some(name),
        None,
        None,
        size,
        &text,
        None,
    )))));
}

fn type_text(state: &mut State, text: &str) {
    for ch in text.chars() {
        state.update(Event::Key(Key::plain(KeyCode::Char(ch))));
    }
}

fn opened(id: &str) -> Event {
    Event::Agent(AgentEvent::Session(SessionEvent::Opened {
        id: id.into(),
        cwd: PathBuf::from("/work"),
        additional_directories: Vec::new(),
    }))
}

// Scenario: diagnostics > Protocol log in memory > Oldest entry drops
#[test]
fn oldest_entry_drops_after_2000_entries() {
    let mut state = State::default();
    for i in 1..=MAX_LOG_ENTRIES {
        push_notification(&mut state, &format!("event/{i}"));
    }
    assert_eq!(state.protocol_log().entries().len(), MAX_LOG_ENTRIES);
    assert_eq!(
        state
            .protocol_log()
            .entries()
            .front()
            .unwrap()
            .method
            .as_deref(),
        Some("event/1")
    );

    push_notification(&mut state, "event/2001");

    let entries = state.protocol_log().entries();
    assert_eq!(entries.len(), MAX_LOG_ENTRIES);
    assert_eq!(entries.front().unwrap().method.as_deref(), Some("event/2"));
    assert_eq!(
        entries.back().unwrap().method.as_deref(),
        Some("event/2001")
    );
    assert!(
        !entries
            .iter()
            .any(|e| e.method.as_deref() == Some("event/1"))
    );
}

// Scenario: diagnostics > Large message in the log > Prompt with an image
#[test]
fn large_message_keeps_16_kib_and_full_size() {
    let total = 2 * 1024 * 1024; // 2_097_152 bytes
    let prefix = r#"{"jsonrpc":"2.0","id":7,"method":"session/prompt","params":{"data":""#;
    let suffix = r#""}}"#;
    let padding = "A".repeat(total - prefix.len() - suffix.len());
    let line = format!("{prefix}{padding}{suffix}");
    assert_eq!(line.len(), total);

    let mut state = State::default();
    state.update(Event::Agent(AgentEvent::LogEntry(Box::new(entry(
        Direction::Send,
        EntryKind::Request,
        Some("session/prompt"),
        None,
        Some("7"),
        line.len(),
        &line,
        None,
    )))));

    let stored = state.protocol_log().entries().back().unwrap();
    assert_eq!(stored.text.len(), MAX_ENTRY_BYTES);
    assert_eq!(stored.size, 2_097_152);
    assert_eq!(stored.omitted_bytes, 2_097_152 - MAX_ENTRY_BYTES);
}

// Scenario: diagnostics > Protocol log view > Open with the slash name
#[test]
fn slash_log_opens_protocol_log_without_sending_prompt() {
    let mut state = State::default();
    type_text(&mut state, "/log");

    state.update(Event::Key(Key::plain(KeyCode::Enter)));

    assert_eq!(state.views().overlay(), Some(Overlay::ProtocolLog));
    assert_eq!(state.focus(), Focus::Overlay(Overlay::ProtocolLog));
    assert_eq!(state.take_submitted(), None);
    assert!(state.draft().is_empty());
}

// Scenario: diagnostics > Protocol log view > Same key closes the view
#[test]
fn pressing_f12_again_closes_protocol_log() {
    let mut state = State::default();
    state.update(Event::Key(Key::plain(KeyCode::F(12))));
    assert_eq!(state.views().overlay(), Some(Overlay::ProtocolLog));

    state.update(Event::Key(Key::plain(KeyCode::F(12))));

    assert_eq!(state.views().overlay(), None);
    assert_eq!(state.focus(), Focus::Composer);
}

// Scenario: diagnostics > Follow of new entries > Log follows the agent
#[test]
fn log_follows_new_entries_while_cursor_is_on_last_row() {
    let mut state = State::default();
    push_notification(&mut state, "first");
    push_notification(&mut state, "second");
    state.update(Event::Key(Key::plain(KeyCode::F(12))));
    assert_eq!(state.protocol_log().cursor(), 1);

    push_notification(&mut state, "third");

    assert_eq!(state.protocol_log().cursor(), 2);
}

// Scenario: diagnostics > Follow of new entries > User reads older rows
#[test]
fn reading_older_rows_pauses_follow_until_view_bottom() {
    let mut state = State::default();
    state.update(Event::Resize {
        columns: 80,
        rows: 12,
    });
    for i in 1..=10 {
        push_notification(&mut state, &format!("n/{i}"));
    }
    state.update(Event::Key(Key::plain(KeyCode::F(12))));
    assert_eq!(state.protocol_log().cursor(), 9);

    for _ in 0..3 {
        state.update(Event::Key(Key::plain(KeyCode::Up)));
    }
    assert_eq!(state.protocol_log().cursor(), 6);
    let scroll_before = state.protocol_log().scroll_top();
    let visible_before = state.protocol_log().visible_rows(80, 6, false);

    push_notification(&mut state, "n/11");

    assert_eq!(state.protocol_log().cursor(), 6);
    assert_eq!(state.protocol_log().scroll_top(), scroll_before);
    assert_eq!(
        state.protocol_log().visible_rows(80, 6, false),
        visible_before
    );

    // `view.bottom` (`End` or `G`) resumes follow.
    state.update(Event::Key(Key::plain(KeyCode::End)));
    assert_eq!(state.protocol_log().cursor(), 10);

    push_notification(&mut state, "n/12");
    assert_eq!(state.protocol_log().cursor(), 11);
}

// Scenario: diagnostics > Search in the log > Search for a method
#[test]
fn search_moves_cursor_to_matching_method_case_insensitively() {
    let mut state = State::default();
    push_notification(&mut state, "first");
    let perm_text =
        r#"{"jsonrpc":"2.0","id":12,"method":"session/request_permission","params":{}}"#;
    state.update(Event::Agent(AgentEvent::LogEntry(Box::new(entry(
        Direction::Receive,
        EntryKind::Request,
        Some("session/request_permission"),
        None,
        Some("12"),
        perm_text.len(),
        perm_text,
        None,
    )))));
    push_notification(&mut state, "last");
    state.update(Event::Key(Key::plain(KeyCode::F(12))));
    assert_eq!(state.protocol_log().cursor(), 2);

    state.update(Event::Key(Key::plain(KeyCode::Char('/'))));
    type_text(&mut state, "request_permission");
    state.update(Event::Key(Key::plain(KeyCode::Enter)));

    assert_eq!(state.protocol_log().cursor(), 1);
    assert_eq!(
        state.protocol_log().entries()[1].method.as_deref(),
        Some("session/request_permission")
    );
}

// Scenario: diagnostics > Search in the log > Search for ignored messages
#[test]
fn search_finds_ignored_messages_and_navigates_with_next_and_previous() {
    let mut state = State::default();
    push_notification(&mut state, "applied/one");
    state.update(Event::Agent(AgentEvent::LogEntry(Box::new(entry(
        Direction::Receive,
        EntryKind::Notification,
        Some("session/update"),
        Some("_vendor_update"),
        None,
        80,
        r#"{"jsonrpc":"2.0","method":"session/update"}"#,
        Some(IgnoreReason::UnknownUpdate),
    )))));
    push_notification(&mut state, "applied/two");
    state.update(Event::Agent(AgentEvent::LogEntry(Box::new(entry(
        Direction::Receive,
        EntryKind::InvalidLine,
        None,
        None,
        None,
        5,
        "hello",
        Some(IgnoreReason::InvalidLine),
    )))));
    push_notification(&mut state, "applied/three");
    state.update(Event::Key(Key::plain(KeyCode::F(12))));

    state.update(Event::Key(Key::plain(KeyCode::Char('/'))));
    type_text(&mut state, "ignored:");
    state.update(Event::Key(Key::plain(KeyCode::Enter)));

    assert_eq!(state.protocol_log().cursor(), 1);
    assert!(state.protocol_log().entries()[1].ignored.is_some());

    // `n` moves to the next ignored entry, `N` moves back.
    state.update(Event::Key(Key::plain(KeyCode::Char('n'))));
    assert_eq!(state.protocol_log().cursor(), 3);
    state.update(Event::Key(Key::new(Modifiers::SHIFT, KeyCode::Char('N'))));
    assert_eq!(state.protocol_log().cursor(), 1);
}

// Scenario: diagnostics > Search in the log > No match
#[test]
fn search_with_no_match_shows_footer_message() {
    let mut state = State::default();
    push_notification(&mut state, "session/update");
    state.update(Event::Key(Key::plain(KeyCode::F(12))));

    state.update(Event::Key(Key::plain(KeyCode::Char('/'))));
    type_text(&mut state, "zzzz");
    state.update(Event::Key(Key::plain(KeyCode::Enter)));

    assert_eq!(state.footer_message(), Some("No match"));
}

#[test]
fn copy_item_produces_pretty_json_copy_request_and_label() {
    let init = r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":1}}"#;
    let mut state = State::default();
    state.update(Event::Agent(AgentEvent::LogEntry(Box::new(entry(
        Direction::Send,
        EntryKind::Request,
        Some("initialize"),
        None,
        Some("1"),
        init.len(),
        init,
        None,
    )))));
    state.update(Event::Key(Key::plain(KeyCode::F(12))));

    state.update(Event::Key(Key::plain(KeyCode::Char('y'))));

    let copied = state.take_copy().expect("copy request was produced");
    assert!(copied.text.contains("\n  \"method\": \"initialize\""));
    assert!(copied.text.contains("\n    \"protocolVersion\": 1"));
    assert_eq!(copied.label, "Copied 1 message");
}

#[test]
fn copy_item_in_error_section_produces_line_copy_request_and_label() {
    let mut state = State::default();
    state.update(Event::Agent(AgentEvent::ErrorLine("warn: slow".into())));
    state.update(Event::Key(Key::plain(KeyCode::F(12))));
    state.update(Event::Key(Key::plain(KeyCode::Tab)));
    assert_eq!(state.protocol_log().section(), LogSection::ErrorOutput);

    state.update(Event::Key(Key::plain(KeyCode::Char('y'))));

    let copied = state.take_copy().expect("copy request was produced");
    assert_eq!(copied.text, "warn: slow");
    assert_eq!(copied.label, "Copied 1 line");
}

// Scenario: diagnostics > Close the log > Close with q
#[test]
fn closing_protocol_log_with_q_preserves_draft() {
    let mut state = State::default();
    type_text(&mut state, "fix the test");
    state.update(Event::Key(Key::plain(KeyCode::F(12))));
    assert_eq!(state.views().overlay(), Some(Overlay::ProtocolLog));

    state.update(Event::Key(Key::plain(KeyCode::Char('q'))));

    assert_eq!(state.views().overlay(), None);
    assert_eq!(state.draft(), "fix the test");
}

// Scenario: diagnostics > Close the log > Action for a tool call
#[test]
fn unhandled_viewer_action_x_has_no_effect_in_protocol_log() {
    let mut state = State::default();
    push_notification(&mut state, "session/update");
    state.update(Event::Key(Key::plain(KeyCode::F(12))));

    state.update(Event::Key(Key::plain(KeyCode::Char('x'))));

    assert_eq!(state.views().overlay(), Some(Overlay::ProtocolLog));
    assert_eq!(state.take_submitted(), None);
    assert_eq!(state.take_copy(), None);
    assert_eq!(state.footer_message(), None);
}

// Scenario: diagnostics > Agent error output section > More than 200 lines
#[test]
fn error_output_keeps_last_200_lines() {
    let mut state = State::default();
    for i in 1..=250 {
        state.update(Event::Agent(AgentEvent::ErrorLine(format!("line-{i}"))));
    }

    let errors = state.protocol_log().errors();
    assert_eq!(errors.len(), 200);
    assert_eq!(errors.front().map(String::as_str), Some("line-51"));
    assert_eq!(errors.back().map(String::as_str), Some("line-250"));
    assert!(!errors.iter().any(|l| l == "line-50"));
}

#[test]
fn log_file_fault_before_first_session_appears_in_first_session() {
    let mut state = State::default();
    state.note_log_file_fault(
        "Cannot write the log file /no/such/dir/acp.jsonl: No such file or directory",
    );

    state.update(opened("s1"));

    let session = state.visible().expect("first session is visible");
    let notes: Vec<&str> = session
        .timeline
        .items()
        .iter()
        .filter_map(|item| match item {
            Item::Note(note) => Some(note.text.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(
        notes,
        vec!["Cannot write the log file /no/such/dir/acp.jsonl: No such file or directory"]
    );
}

#[test]
fn log_file_fault_during_run_adds_one_note_to_visible_session() {
    let mut state = State::default();
    state.update(opened("s1"));

    state.update(Event::Agent(AgentEvent::LogFileFault(
        "Cannot write the log file /tmp/acp.jsonl: No space left on device".into(),
    )));
    for i in 1..=10 {
        push_notification(&mut state, &format!("note/{i}"));
    }

    let session = state.visible().expect("visible session");
    let notes: Vec<&str> = session
        .timeline
        .items()
        .iter()
        .filter_map(|item| match item {
            Item::Note(note) => Some(note.text.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(notes.len(), 1);
    assert!(notes[0].starts_with("Cannot write the log file /tmp/acp.jsonl:"));
    assert_eq!(state.protocol_log().entries().len(), 10);
}

#[test]
fn unknown_response_row_omits_method_and_shows_ok() {
    let entry = entry(
        Direction::Receive,
        EntryKind::Response(ResponseOutcome::Ok),
        None,
        None,
        Some("99"),
        42,
        r#"{"jsonrpc":"2.0","id":99,"result":{}}"#,
        Some(IgnoreReason::UnknownResponse),
    );
    assert_eq!(
        entry.format_row(100, false),
        "⚠ 12:03:04 ← response #99 ok 42 B ignored: unknown response"
    );
}
