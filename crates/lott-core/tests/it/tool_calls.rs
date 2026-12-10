//! State and layout tests of the `tool-calls` capability: rows, detail,
//! groups, diffs, display terminals, locations and stale tool calls.

use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime};

use lott_core::model::{
    ContentBlock, Diff, Field, FileChange, MessageKind, OptionKind, Patch, PatchDiff,
    PendingRequest, PermissionOption, PermissionOutcome, ReportedState, RequestKind, SessionEvent,
    SessionUpdate, StateReport, TerminalExit, TerminalUpdate, ToolCallId, ToolCallUpdate,
    ToolContent, ToolKind, ToolStatus,
};
use lott_core::settings::{Colors, Detail, Thoughts};
use lott_core::transcript::{RowBg, SpanRole, WordBg};
use lott_core::{AgentEvent, Event, Key, Settings, State};

fn session_event(event: SessionEvent) -> Event {
    Event::Agent(AgentEvent::Session(event))
}

fn opened(id: &str) -> Event {
    session_event(SessionEvent::Opened {
        id: id.into(),
        cwd: PathBuf::from("/work"),
        additional_directories: Vec::new(),
    })
}

fn update(update: SessionUpdate) -> Event {
    session_event(SessionEvent::Update {
        session: "s1".into(),
        time: Some(SystemTime::UNIX_EPOCH),
        update,
    })
}

fn replayed(update: SessionUpdate) -> Event {
    session_event(SessionEvent::Update {
        session: "s1".into(),
        time: None,
        update,
    })
}

fn state_with(detail: Detail, edit: impl FnOnce(&mut Settings)) -> State {
    let mut settings = Settings::default();
    settings.transcript.detail = detail;
    // The tests of the marks need a still mark. The motion tests turn it on.
    settings.ui.animations = false;
    edit(&mut settings);
    let mut state = State::new(settings, Vec::new());
    state.update(opened("s1"));
    state
}

fn compact() -> State {
    state_with(Detail::Compact, |_| {})
}

fn full() -> State {
    state_with(Detail::Full, |_| {})
}

fn tool(id: &str) -> ToolCallUpdate {
    ToolCallUpdate {
        id: ToolCallId::from(id),
        ..ToolCallUpdate::default()
    }
}

fn titled(id: &str, title: &str, status: ToolStatus) -> ToolCallUpdate {
    ToolCallUpdate {
        title: Field::Value(title.into()),
        status: Field::Value(status),
        ..tool(id)
    }
}

fn with_kind(id: &str, title: &str, kind: ToolKind, status: ToolStatus) -> ToolCallUpdate {
    ToolCallUpdate {
        kind: Field::Value(kind),
        ..titled(id, title, status)
    }
}

/// Send a tool call.
fn send(state: &mut State, call: ToolCallUpdate) {
    state.update(update(SessionUpdate::ToolCall(Box::new(call))));
}

fn send_at(state: &mut State, call: ToolCallUpdate, at: Instant) {
    state.update_at(update(SessionUpdate::ToolCall(Box::new(call))), at);
}

fn content(id: &str, items: Vec<ToolContent>) -> ToolCallUpdate {
    ToolCallUpdate {
        content: Field::Value(items),
        ..tool(id)
    }
}

fn text(text: &str) -> ToolContent {
    ToolContent::Content(ContentBlock::Text(text.into()))
}

/// The rows of the transcript with no run row and no empty row: the tool row
/// of an opened run starts with its icon, and its body starts with two spaces.
fn lines(state: &State, width: u16) -> Vec<String> {
    state
        .transcript_frame(width, 200)
        .rows
        .into_iter()
        .zip(raw_lines(state, width))
        .filter(|(row, line)| !row.run && !line.is_empty())
        .map(|(_, line)| line)
        .collect()
}

/// The frame of the transcript with no run row and no empty row: the row of the
/// first tool call comes first, as it does in an opened run.
fn frame_of(state: &State, width: u16, height: u16) -> lott_core::transcript::TranscriptFrame {
    let mut frame = state.transcript_frame(width, height);
    frame.rows.retain(|row| !row.run && !row.spans.is_empty());
    frame
}

/// The rows of the transcript. The fact at the right edge of a row, such as
/// the status icon and the duration, follows its text in square brackets.
fn raw_lines(state: &State, width: u16) -> Vec<String> {
    state
        .transcript_frame(width, 200)
        .rows
        .into_iter()
        .map(|row| {
            let fact: String = row.fact.iter().map(|span| span.text.as_str()).collect();
            // The kind icon of a tool row is in the gutter. It comes before the text.
            let text = match row
                .gutter
                .as_ref()
                .filter(|gutter| gutter.style.role == SpanRole::Gutter)
            {
                Some(gutter) if !row.run => format!("{} {}", gutter.text, row.plain_text()),
                _ => row.plain_text(),
            };
            match fact.is_empty() {
                true => text,
                false => format!("{text}  [{fact}]"),
            }
        })
        .collect()
}

/// The text rows with the indent and the trailing space cut.
fn trimmed(state: &State) -> Vec<String> {
    lines(state, 80)
        .into_iter()
        .map(|line| line.trim().to_owned())
        .collect()
}

fn numbered(prefix: &str, count: usize) -> String {
    (1..=count)
        .map(|n| format!("{prefix}{n}"))
        .collect::<Vec<_>>()
        .join("\n")
}

fn diff(path: &str, old: Option<&str>, new: &str) -> ToolContent {
    ToolContent::Diff(Diff {
        path: PathBuf::from(path),
        old_text: old.map(str::to_owned),
        new_text: new.to_owned(),
    })
}

fn terminal(id: &str, update: impl FnOnce(&mut TerminalUpdate)) -> SessionUpdate {
    let mut terminal = TerminalUpdate {
        id: id.into(),
        ..TerminalUpdate::default()
    };
    update(&mut terminal);
    SessionUpdate::Terminal(terminal)
}

fn exit(code: Option<i32>, signal: Option<&str>) -> Field<TerminalExit> {
    Field::Value(TerminalExit {
        code,
        signal: signal.map(str::to_owned),
    })
}

fn output(id: &str, data: &str) -> SessionUpdate {
    SessionUpdate::TerminalOutput {
        id: id.into(),
        data: data.as_bytes().to_vec(),
    }
}

fn running_state(state: &mut State) {
    state.update(update(SessionUpdate::State(StateReport {
        state: ReportedState::Running,
        stop_reason: None,
        background: None,
    })));
}

fn position(rows: &[String], needle: &str) -> usize {
    rows.iter()
        .position(|row| row.trim() == needle)
        .unwrap_or_else(|| panic!("no row {needle:?} in {rows:?}"))
}

// Scenario: tool-calls > Tool call entity > Update for an unknown ID
#[test]
fn an_update_for_an_unknown_id_makes_the_tool_call() {
    let mut state = compact();
    send(
        &mut state,
        ToolCallUpdate {
            title: Field::Value("Read a.txt".into()),
            ..tool("t7")
        },
    );
    assert_eq!(lines(&state, 80), ["• Read a.txt  [○]"]);
}

// Scenario: tool-calls > Tool call entity > Title that arrives later
#[test]
fn a_later_title_replaces_the_first_title_in_one_row() {
    let mut state = compact();
    send(&mut state, titled("t1", "Terminal", ToolStatus::Pending));
    send(
        &mut state,
        ToolCallUpdate {
            title: Field::Value("ls -la".into()),
            ..tool("t1")
        },
    );
    assert_eq!(lines(&state, 80), ["• ls -la  [○]"]);
}

// Scenario: tool-calls > Tool call entity > Update with one field
#[test]
fn an_update_with_only_a_status_keeps_the_title() {
    let mut state = compact();
    send(&mut state, titled("t1", "ls -la", ToolStatus::InProgress));
    send(
        &mut state,
        ToolCallUpdate {
            status: Field::Value(ToolStatus::Completed),
            ..tool("t1")
        },
    );
    assert_eq!(lines(&state, 80), ["• ls -la  [✓]"]);
}

// Scenario: tool-calls > Row of a tool call > Row with two facts
#[test]
fn a_row_shows_the_diff_counts_and_the_duration_in_order() {
    let mut state = compact();
    let base = Instant::now();
    send_at(
        &mut state,
        ToolCallUpdate {
            title: Field::Value("Edit src/main.rs".into()),
            status: Field::Value(ToolStatus::InProgress),
            content: Field::Value(vec![diff(
                "/work/src/main.rs",
                Some("a\nb\nc\nd"),
                "a\nB\nx\ny\nd",
            )]),
            ..tool("t1")
        },
        base,
    );
    send_at(
        &mut state,
        ToolCallUpdate {
            status: Field::Value(ToolStatus::Completed),
            ..tool("t1")
        },
        base + Duration::from_millis(2100),
    );
    assert_eq!(lines(&state, 80)[0], "• Edit src/main.rs · +3 −2  [✓ 2.1s]");
}

// Scenario: tool-calls > Row of a tool call > Row with no fact
#[test]
fn a_row_with_no_fact_shows_only_the_title() {
    let mut state = compact();
    let base = Instant::now();
    send_at(
        &mut state,
        titled("t1", "Read a.txt", ToolStatus::InProgress),
        base,
    );
    send_at(
        &mut state,
        ToolCallUpdate {
            status: Field::Value(ToolStatus::Completed),
            ..tool("t1")
        },
        base + Duration::from_millis(200),
    );
    assert_eq!(lines(&state, 80), ["• Read a.txt  [✓]"]);
}

// Scenario: tool-calls > Status marks > Status table
#[test]
fn each_status_has_its_mark_and_its_ascii_mark() {
    let table = [
        (ToolStatus::Pending, "○", "o"),
        (ToolStatus::InProgress, "●", "*"),
        (ToolStatus::Completed, "✓", "+"),
        (ToolStatus::Failed, "✗", "x"),
        (ToolStatus::Cancelled, "⊘", "-"),
        (ToolStatus::Stopped, "◌", "."),
        (ToolStatus::Paused, "‖", "="),
    ];
    for (status, mark, ascii_mark) in table {
        let mut state = compact();
        send(&mut state, titled("t1", "Work", status));
        assert_eq!(lines(&state, 80), [format!("• Work  [{mark}]")]);
        let mut state = state_with(Detail::Compact, |s| s.ui.ascii = true);
        send(&mut state, titled("t1", "Work", status));
        assert_eq!(lines(&state, 80), [format!("t Work  [{ascii_mark}]")]);
    }
}

// Scenario: tool-calls > Status marks > No colour
#[test]
fn the_marks_alone_give_the_status_with_no_colour() {
    let mut state = state_with(Detail::Compact, |s| s.ui.colors = Colors::None);
    send(&mut state, titled("t1", "Done", ToolStatus::Completed));
    send(&mut state, titled("t2", "Broken", ToolStatus::Failed));
    assert_eq!(lines(&state, 80), ["• Done  [✓]", "• Broken  [✗]"]);
}

// Scenario: tool-calls > Diff counts > One changed line
#[test]
fn one_changed_line_counts_one_added_and_one_removed() {
    let mut state = compact();
    send(
        &mut state,
        ToolCallUpdate {
            content: Field::Value(vec![diff("/work/a", Some("a\nb\nc"), "a\nB\nc")]),
            ..titled("t1", "Edit", ToolStatus::Completed)
        },
    );
    assert_eq!(lines(&state, 80)[0], "• Edit · +1 −1  [✓]");
}

// Scenario: tool-calls > Diff counts > New file
#[test]
fn a_new_file_of_three_lines_counts_three_added() {
    let mut state = compact();
    send(
        &mut state,
        ToolCallUpdate {
            content: Field::Value(vec![diff("/work/a", None, "x\ny\nz")]),
            ..titled("t1", "Write", ToolStatus::Completed)
        },
    );
    assert_eq!(lines(&state, 80)[0], "• Write · +3 −0  [✓]");
}

// Scenario: tool-calls > Diff counts > Counts in ASCII
#[test]
fn the_diff_counts_use_an_ascii_minus_with_ui_ascii() {
    let mut state = state_with(Detail::Compact, |s| s.ui.ascii = true);
    send(
        &mut state,
        ToolCallUpdate {
            content: Field::Value(vec![diff("/work/a", Some("a\nb"), "a\nc")]),
            ..titled("t1", "Edit", ToolStatus::Completed)
        },
    );
    assert_eq!(lines(&state, 80)[0], "t Edit - +1 -1  [+]");
}

// Scenario: tool-calls > Diff counts > Patch of a v2 diff
#[test]
fn a_v2_patch_counts_its_plus_and_minus_lines_but_not_the_file_lines() {
    let mut state = compact();
    let patch = PatchDiff {
        changes: Vec::new(),
        patch: Some(Patch {
            format: "git_patch".into(),
            text: "--- /work/a\n+++ /work/a\n-x\n+y\n+z".into(),
        }),
    };
    send(
        &mut state,
        ToolCallUpdate {
            content: Field::Value(vec![ToolContent::Patch(patch)]),
            ..titled("t1", "Edit", ToolStatus::Completed)
        },
    );
    assert_eq!(lines(&state, 80)[0], "• Edit · +2 −1  [✓]");
}

// Scenario: tool-calls > Exit status fact > Exit table
#[test]
fn the_row_shows_the_exit_status_of_the_display_terminal() {
    let table: [(Option<i32>, Option<&str>, Option<&str>); 4] = [
        (Some(0), None, None),
        (Some(2), None, Some("exit 2")),
        (None, Some("SIGKILL"), Some("signal SIGKILL")),
        (None, None, None),
    ];
    for (code, signal, fact) in table {
        let mut state = compact();
        send(
            &mut state,
            ToolCallUpdate {
                content: Field::Value(vec![ToolContent::Terminal("term1".into())]),
                ..titled("t1", "Run", ToolStatus::Completed)
            },
        );
        state.update(update(terminal("term1", |t| t.exit = exit(code, signal))));
        let expected = match fact {
            Some(fact) => format!("• Run · {fact}  [✓]"),
            None => "• Run  [✓]".to_owned(),
        };
        assert_eq!(lines(&state, 80)[0], expected);
    }
}

// Scenario: tool-calls > Duration > Duration from the start of the work
#[test]
fn the_duration_runs_from_the_first_status_that_is_not_pending() {
    let mut state = compact();
    let base = Instant::now();
    send_at(&mut state, titled("t1", "Work", ToolStatus::Pending), base);
    send_at(
        &mut state,
        titled("t1", "Work", ToolStatus::InProgress),
        base + Duration::from_secs(5),
    );
    send_at(
        &mut state,
        titled("t1", "Work", ToolStatus::Completed),
        base + Duration::from_secs(8),
    );
    assert_eq!(lines(&state, 80), ["• Work  [✓ 3.0s]"]);
}

// Scenario: tool-calls > Duration > Tool call with no in progress status
#[test]
fn the_duration_without_in_progress_starts_at_the_first_update() {
    let mut state = compact();
    let base = Instant::now();
    send_at(&mut state, titled("t1", "Work", ToolStatus::Pending), base);
    send_at(
        &mut state,
        titled("t1", "Work", ToolStatus::Completed),
        base + Duration::from_secs(2),
    );
    assert_eq!(lines(&state, 80), ["• Work  [✓ 2.0s]"]);
}

// Scenario: tool-calls > Duration > Time of a permission request
#[test]
fn the_wait_for_a_permission_request_does_not_count() {
    let mut state = compact();
    let base = Instant::now();
    send_at(&mut state, titled("t1", "Work", ToolStatus::Pending), base);
    let request = PendingRequest {
        id: "r1".into(),
        kind: RequestKind::Permission {
            details: None,
            tool_call: Some("t1".into()),
            options: vec![PermissionOption {
                id: "yes".into(),
                name: "Yes".into(),
                kind: OptionKind::AllowOnce,
            }],
        },
    };
    state.update_at(update(SessionUpdate::RequestWaiting(request)), base);
    state.update_at(
        update(SessionUpdate::RequestEnded("r1".into())),
        base + Duration::from_secs(30),
    );
    send_at(
        &mut state,
        titled("t1", "Work", ToolStatus::Completed),
        base + Duration::from_secs(32),
    );
    assert_eq!(lines(&state, 80), ["• Work  [✓ 2.0s]"]);
}

// Scenario: tool-calls > Duration format > Duration table
#[test]
fn a_duration_shows_as_the_duration_table_tells() {
    let table = [
        (Duration::from_millis(400), None),
        (Duration::from_millis(2140), Some("2.1s")),
        (Duration::from_millis(59960), Some("59.9s")),
        (Duration::from_secs(62), Some("1m 02s")),
        (Duration::from_secs(3662), Some("1h 01m 02s")),
    ];
    for (duration, fact) in table {
        let mut state = compact();
        let base = Instant::now();
        send_at(
            &mut state,
            titled("t1", "Work", ToolStatus::InProgress),
            base,
        );
        send_at(
            &mut state,
            titled("t1", "Work", ToolStatus::Completed),
            base + duration,
        );
        let expected = match fact {
            Some(fact) => format!("• Work  [✓ {fact}]"),
            None => "• Work  [✓]".to_owned(),
        };
        assert_eq!(lines(&state, 80), [expected]);
    }
}

// Scenario: tool-calls > Duration format > Stopped tool call
#[test]
fn a_tool_call_that_the_agent_exit_stopped_shows_no_duration() {
    let mut state = compact();
    let base = Instant::now();
    send_at(
        &mut state,
        titled("t1", "Work", ToolStatus::InProgress),
        base,
    );
    state.update_at(
        Event::Agent(AgentEvent::Failed(lott_core::AgentFailure {
            kind: lott_core::FailureKind::Exit(lott_core::ProcessEnd::Status(1)),
            error_output: Vec::new(),
        })),
        base + Duration::from_secs(10),
    );
    assert_eq!(lines(&state, 80)[0], "• Work  [◌]");
}

// Scenario: tool-calls > Title > Long title in compact detail
#[test]
fn a_long_title_in_compact_detail_ends_with_an_ellipsis_before_the_facts() {
    let mut state = compact();
    send(
        &mut state,
        ToolCallUpdate {
            content: Field::Value(vec![diff("/work/a", Some("a\nb\nc"), "a\nB\nc\nd")]),
            ..titled("t1", &"x".repeat(100), ToolStatus::Completed)
        },
    );
    let rows = lines(&state, 40);
    assert!(rows[0].ends_with("… · +2 −1  [✓]"), "{rows:?}");
    assert_eq!(rows.iter().filter(|row| row.ends_with("[✓]")).count(), 1);
    // The text column has 35 columns, and the status icon takes 3 of them.
    // The kind icon is in the gutter.
    assert_eq!(
        rows[0].chars().count(),
        "▷ ".chars().count() + 32 + "  [✓]".chars().count()
    );
}

// Scenario: tool-calls > Title > Long title in full detail
#[test]
fn a_long_title_in_full_detail_wraps_with_no_ellipsis() {
    let mut state = full();
    let title = "x".repeat(100);
    send(&mut state, titled("t1", &title, ToolStatus::Completed));
    let rows = lines(&state, 40);
    assert!(rows.len() >= 3, "{rows:?}");
    assert!(rows.iter().all(|row| !row.contains('…')));
}

// Scenario: tool-calls > Title > Empty title
#[test]
fn an_empty_title_shows_the_name_of_the_tool() {
    let mut state = compact();
    send(
        &mut state,
        ToolCallUpdate {
            title: Field::Value(String::new()),
            name: Field::Value("read_file".into()),
            ..tool("t1")
        },
    );
    assert_eq!(lines(&state, 80), ["• read_file  [○]"]);
}

// Scenario: tool-calls > Title > No title and no name
#[test]
fn no_title_and_no_name_show_tool_call() {
    let mut state = compact();
    send(
        &mut state,
        ToolCallUpdate {
            status: Field::Value(ToolStatus::InProgress),
            ..tool("t9")
        },
    );
    assert_eq!(lines(&state, 80), ["• Tool call  [●]"]);
}

// Requirement tool-calls > Title: a line break shows as a space.
#[test]
fn a_line_break_in_a_compact_title_shows_as_a_space() {
    let mut state = compact();
    send(&mut state, titled("t1", "one\ntwo", ToolStatus::Completed));
    assert_eq!(lines(&state, 80), ["• one two  [✓]"]);
}

// Scenario: tool-calls > Kinds > Kind table
#[test]
fn each_kind_shows_its_icon_in_its_row() {
    // Each kind shows as its own tool row.
    let kinds = [
        (ToolKind::Read, "≡"),
        (ToolKind::Search, "⌕"),
        (ToolKind::Fetch, "⇣"),
        (ToolKind::Edit, "✎"),
        (ToolKind::Delete, "⌫"),
        (ToolKind::Move, "⇄"),
        (ToolKind::Execute, "▷"),
        (ToolKind::Other, "•"),
        (ToolKind::Unknown("_custom".into()), "•"),
    ];
    for (kind, icon) in kinds {
        let mut state = full();
        send(
            &mut state,
            with_kind("t1", "Work", kind, ToolStatus::Completed),
        );
        assert_eq!(lines(&state, 80), [format!("{icon} Work  [✓]")]);
    }
}

// Scenario: tool-calls > Kinds > Think tool call with hidden thoughts
#[test]
fn a_think_tool_call_shows_no_row_with_hidden_thoughts() {
    let mut state = state_with(Detail::Compact, |s| {
        s.transcript.thoughts = Thoughts::Hidden
    });
    send(
        &mut state,
        with_kind(
            "t1",
            "Plan the steps",
            ToolKind::Think,
            ToolStatus::Completed,
        ),
    );
    assert!(
        raw_lines(&state, 80).is_empty(),
        "{:?}",
        raw_lines(&state, 80)
    );
}

// Scenario: tool-calls > Body in compact detail > Compact edit
#[test]
fn an_edit_row_shows_the_diff_counts_and_no_line_of_the_diff() {
    let mut state = compact();
    send(
        &mut state,
        ToolCallUpdate {
            content: Field::Value(vec![diff("/work/a.txt", None, &numbered("n", 5))]),
            kind: Field::Value(ToolKind::Edit),
            ..titled("t1", "Write", ToolStatus::Completed)
        },
    );
    assert_eq!(raw_lines(&state, 80), ["✎ Write · +5 −0  [✓]"]);
}

// Scenario: tool-calls > Body in compact detail > Status table
#[test]
fn the_compact_body_follows_the_status_table() {
    for (status, body) in [
        (ToolStatus::Pending, &["… +1 lines", "e2", "e3"][..]),
        (ToolStatus::InProgress, &["… +1 lines", "e2", "e3"]),
        (ToolStatus::Paused, &["… +1 lines", "e2", "e3"]),
        (
            ToolStatus::Failed,
            &["e1", "e2", "e3", "a.txt (new file)", "1 + new"],
        ),
        (ToolStatus::Completed, &[]),
        (ToolStatus::Cancelled, &[]),
        (ToolStatus::Stopped, &[]),
    ] {
        let mut state = state_with(Detail::Compact, |s| s.transcript.tool_output_lines = 2);
        send(
            &mut state,
            ToolCallUpdate {
                content: Field::Value(vec![
                    text(&numbered("e", 3)),
                    diff("/work/a.txt", None, "new"),
                ]),
                locations: Field::Value(vec![lott_core::model::Location {
                    path: "/work/a.rs".into(),
                    line: None,
                }]),
                raw_input: Field::Value(r#"{"timeout":30}"#.into()),
                raw_output: Field::Value(r#"{"code":0}"#.into()),
                ..titled("t1", "Run", status)
            },
        );
        assert_eq!(trimmed(&state)[1..], *body, "{status:?}");
    }
}

/// An `edit` call with the status `status` and a diff of a new file with
/// the lines `n1` to `n<lines>`.
fn edit_with_diff(state: &mut State, status: ToolStatus, lines: usize) {
    send(
        state,
        ToolCallUpdate {
            content: Field::Value(vec![diff("/work/a.txt", None, &numbered("n", lines))]),
            ..with_kind("t1", "Write", ToolKind::Edit, status)
        },
    );
}

// Scenario: tool-calls > Diff of a failed tool call > Failed edit
#[test]
fn a_failed_edit_shows_its_diff_in_compact_detail() {
    let mut state = compact();
    edit_with_diff(&mut state, ToolStatus::Failed, 5);
    assert_eq!(
        trimmed(&state)[1..],
        [
            "a.txt (new file)",
            "1 + n1",
            "2 + n2",
            "3 + n3",
            "4 + n4",
            "5 + n5"
        ]
    );
}

// Scenario: tool-calls > Diff of a failed tool call > Diff longer than the limit
#[test]
fn a_long_diff_of_a_failed_edit_ends_with_the_review_row() {
    let mut state = state_with(Detail::Compact, |s| s.transcript.diff_lines = 40);
    edit_with_diff(&mut state, ToolStatus::Failed, 100);
    let rows = trimmed(&state);
    assert_eq!(rows[1], "a.txt (new file)");
    assert_eq!(rows[2], "1 + n1");
    assert_eq!(rows[41], "40 + n40");
    assert_eq!(rows[42], "… +60 lines · F4 review");
    assert_eq!(rows.len(), 43);
}

// Scenario: tool-calls > Diff of a failed tool call > Smaller limit
#[test]
fn the_diff_of_a_failed_edit_follows_the_setting() {
    let mut state = state_with(Detail::Compact, |s| s.transcript.diff_lines = 3);
    edit_with_diff(&mut state, ToolStatus::Failed, 5);
    assert_eq!(
        trimmed(&state)[1..],
        [
            "a.txt (new file)",
            "1 + n1",
            "2 + n2",
            "3 + n3",
            "… +2 lines · F4 review"
        ]
    );
}

// Requirement: tool-calls > Diff of a failed tool call: the key of `diff.review` from the key map.
#[test]
fn the_review_row_names_the_key_of_the_key_map() {
    let mut state = state_with(Detail::Compact, |s| {
        s.transcript.diff_lines = 1;
        s.keys
            .entry("global".into())
            .or_default()
            .insert("diff.review".into(), vec!["f4".into(), "ctrl+r".into()]);
    });
    edit_with_diff(&mut state, ToolStatus::Failed, 3);
    assert_eq!(
        trimmed(&state).last().map(String::as_str),
        Some("… +2 lines · Ctrl+R review"),
    );
}

// Scenario: tool-calls > Diff of a failed tool call > Error text and diff
#[test]
fn a_failed_edit_shows_its_diff_and_then_its_error_text() {
    let mut state = compact();
    send(
        &mut state,
        ToolCallUpdate {
            content: Field::Value(vec![
                diff("/work/a.txt", None, &numbered("n", 5)),
                text("old text not found"),
            ]),
            ..with_kind("t1", "Write", ToolKind::Edit, ToolStatus::Failed)
        },
    );
    let rows = trimmed(&state);
    assert_eq!(rows[1], "a.txt (new file)");
    assert_eq!(rows[6], "5 + n5");
    assert_eq!(rows.last().map(String::as_str), Some("old text not found"));
}

// Scenario: tool-calls > Diff of a failed tool call > Statuses with no diff
#[test]
fn an_edit_that_did_not_fail_shows_no_diff_in_compact_detail() {
    for status in [
        ToolStatus::Pending,
        ToolStatus::InProgress,
        ToolStatus::Paused,
        ToolStatus::Completed,
        ToolStatus::Cancelled,
        ToolStatus::Stopped,
    ] {
        let mut state = compact();
        edit_with_diff(&mut state, status, 5);
        assert_eq!(
            trimmed(&state).len(),
            1,
            "{status:?}: {:?}",
            trimmed(&state)
        );
    }
}

// Scenario: tool-calls > Body in compact detail > Failed edit location
#[test]
fn a_failed_edit_shows_its_diff_and_no_location() {
    let mut state = compact();
    send(
        &mut state,
        ToolCallUpdate {
            content: Field::Value(vec![diff("/work/a.txt", None, &numbered("n", 5))]),
            locations: Field::Value(vec![lott_core::model::Location {
                path: "/work/a.rs".into(),
                line: None,
            }]),
            ..with_kind("t1", "Write", ToolKind::Edit, ToolStatus::Failed)
        },
    );
    let rows = trimmed(&state);
    assert_eq!(rows[6], "5 + n5");
    assert!(!rows.iter().any(|row| row.contains("a.rs")), "{rows:?}");
}

/// A completed `execute` call with the output lines `l1` to `l30` in a
/// display terminal.
fn long_command(state: &mut State) {
    send(
        state,
        ToolCallUpdate {
            content: Field::Value(vec![ToolContent::Terminal("term1".into())]),
            ..with_kind("t1", "Run", ToolKind::Execute, ToolStatus::Completed)
        },
    );
    state.update(update(output("term1", &(numbered("l", 30) + "\n"))));
    state.update(update(terminal("term1", |t| t.exit = exit(Some(0), None))));
}

/// The rows of `l1` to `l30` under the tool row, from column 6.
fn shows_each_output_line(state: &State) {
    let rows = lines(state, 80);
    for n in 1..=30 {
        let row = format!("  l{n}");
        assert!(rows.contains(&row), "{row}: {rows:?}");
    }
}

// Scenario: tool-calls > Open and fold a tool row > Open a completed tool row
#[test]
fn enter_on_a_completed_tool_row_shows_its_full_body() {
    let mut state = compact();
    long_command(&mut state);
    assert_eq!(lines(&state, 80).len(), 1);
    press(&mut state, "f3");
    press(&mut state, "enter");
    press(&mut state, "q");
    shows_each_output_line(&state);
}

// Scenario: tool-calls > Open and fold a tool row > Open a read
#[test]
fn enter_on_a_read_shows_its_text_content() {
    let mut state = compact();
    send(
        &mut state,
        ToolCallUpdate {
            content: Field::Value(vec![text("fn main() {}")]),
            ..with_kind("t1", "Read", ToolKind::Read, ToolStatus::Completed)
        },
    );
    assert_eq!(lines(&state, 80).len(), 1);
    press(&mut state, "f3");
    press(&mut state, "enter");
    press(&mut state, "q");
    assert_eq!(lines(&state, 80)[1..], ["  fn main() {}"]);
}

// Scenario: tool-calls > Open and fold a tool row > Fold an opened tool row
#[test]
fn enter_on_an_opened_tool_row_folds_it_to_the_compact_body() {
    let mut state = compact();
    long_command(&mut state);
    press(&mut state, "f3");
    press(&mut state, "enter");
    press(&mut state, "enter");
    press(&mut state, "q");
    assert_eq!(lines(&state, 80).len(), 1);
}

// Scenario: tool-calls > Open and fold a tool row > Fold a tool row in full detail
#[test]
fn a_folded_tool_row_in_full_detail_shows_the_compact_body() {
    let mut state = full();
    long_command(&mut state);
    shows_each_output_line(&state);
    press(&mut state, "f3");
    press(&mut state, "enter");
    press(&mut state, "q");
    assert_eq!(lines(&state, 80).len(), 1);
}

// Scenario: tool-calls > Open and fold a tool row > Count of the items
#[test]
fn the_viewer_counts_each_read_as_one_item() {
    let mut state = compact();
    let message = |state: &mut State, kind, id: &str| {
        state.update(update(SessionUpdate::MessageChunk {
            kind,
            id: Some(id.into()),
            block: ContentBlock::Text(id.into()),
        }));
    };
    message(&mut state, MessageKind::User, "u1");
    message(&mut state, MessageKind::Agent, "a1");
    read(&mut state, "r1", ToolStatus::Completed);
    read(&mut state, "r2", ToolStatus::Completed);
    send(
        &mut state,
        with_kind("e1", "Edit", ToolKind::Edit, ToolStatus::Completed),
    );
    message(&mut state, MessageKind::Agent, "a2");
    press(&mut state, "f3");
    press(&mut state, "k");
    assert_eq!(viewer_fact(&state), "item 5 of 6");
}

// Scenario: tool-calls > Output of a failed tool call > Long error text
#[test]
fn a_long_error_text_shows_the_rest_count_and_the_last_lines() {
    let mut state = state_with(Detail::Compact, |s| s.transcript.failed_output_lines = 20);
    send(
        &mut state,
        ToolCallUpdate {
            content: Field::Value(vec![text(&numbered("e", 30))]),
            ..titled("t1", "Run", ToolStatus::Failed)
        },
    );
    let rows = trimmed(&state);
    assert_eq!(rows[1], "… +10 lines");
    assert_eq!(
        rows[2..],
        (11..=30).map(|n| format!("e{n}")).collect::<Vec<_>>()[..]
    );
}

// Scenario: tool-calls > Output of a failed tool call > Failed command
#[test]
fn a_failed_command_shows_the_end_of_its_output() {
    let mut state = compact();
    send(
        &mut state,
        ToolCallUpdate {
            content: Field::Value(vec![ToolContent::Terminal("term1".into())]),
            ..titled("t1", "Run", ToolStatus::Failed)
        },
    );
    state.update(update(terminal("term1", |t| t.exit = exit(Some(1), None))));
    state.update(update(output("term1", &(numbered("l", 30) + "\n"))));
    let rows = trimmed(&state);
    assert_eq!(rows[0], "• Run · exit 1  [✗]");
    assert_eq!(rows[1], "… +10 lines");
    assert_eq!(
        rows[2..],
        (11..=30).map(|n| format!("l{n}")).collect::<Vec<_>>()[..]
    );
}

// Scenario: tool-calls > Output of a failed tool call > Short error text
#[test]
fn a_short_error_text_shows_under_the_row_with_no_count() {
    let mut state = compact();
    send(
        &mut state,
        ToolCallUpdate {
            content: Field::Value(vec![text("Permission denied: rm")]),
            ..titled("t1", "Run", ToolStatus::Failed)
        },
    );
    let rows = trimmed(&state);
    assert_eq!(rows[1..], ["Permission denied: rm"]);
}

// Requirement tool-calls > Output of a tool call: a block that is not text.
#[test]
fn a_failed_tool_call_shows_a_block_that_is_not_text_as_one_line() {
    let mut state = compact();
    send(
        &mut state,
        ToolCallUpdate {
            content: Field::Value(vec![ToolContent::Content(ContentBlock::Image {
                mime_type: "image/png".into(),
                size: 2048,
                data: None,
            })]),
            ..titled("t1", "Run", ToolStatus::Failed)
        },
    );
    assert_eq!(trimmed(&state)[1..], ["▣ Image · image/png · 2.0 KiB"]);
}

// Scenario: tool-calls > Output of a tool call > Command that prints
#[test]
fn a_running_terminal_shows_its_last_lines_in_compact_detail() {
    let mut state = compact();
    send(
        &mut state,
        ToolCallUpdate {
            content: Field::Value(vec![ToolContent::Terminal("term1".into())]),
            ..titled("t1", "Run", ToolStatus::InProgress)
        },
    );
    state.update(update(terminal("term1", |_| {})));
    state.update(update(output("term1", &(numbered("l", 20) + "\n"))));
    assert_eq!(
        trimmed(&state)[1..],
        ["… +15 lines", "l16", "l17", "l18", "l19", "l20"]
    );
}

// Scenario: tool-calls > Output of a tool call > Command that ends well
#[test]
fn a_terminal_that_ended_well_shows_no_output() {
    let mut state = compact();
    send(
        &mut state,
        ToolCallUpdate {
            content: Field::Value(vec![ToolContent::Terminal("term1".into())]),
            ..titled("t1", "Run", ToolStatus::InProgress)
        },
    );
    state.update(update(output("term1", &(numbered("l", 8) + "\n"))));
    state.update(update(terminal("term1", |t| t.exit = exit(Some(0), None))));
    send(
        &mut state,
        ToolCallUpdate {
            status: Field::Value(ToolStatus::Completed),
            ..tool("t1")
        },
    );
    assert_eq!(trimmed(&state), ["• Run  [✓]"]);
}

// Scenario: tool-calls > Full detail > Completed tool call in full detail
#[test]
fn full_detail_shows_the_content_and_then_the_locations() {
    let mut state = full();
    send(
        &mut state,
        ToolCallUpdate {
            content: Field::Value(vec![text("page body")]),
            locations: Field::Value(vec![lott_core::model::Location {
                path: "/work/a.rs".into(),
                line: None,
            }]),
            ..titled("t1", "Fetch", ToolStatus::Completed)
        },
    );
    let rows = trimmed(&state);
    assert_eq!(rows, ["• Fetch  [✓]", "page body", "a.rs"]);
}

// Scenario: tool-calls > Full detail > Long diff in full detail
#[test]
fn a_long_diff_in_full_detail_shows_every_line() {
    let mut state = full();
    send(
        &mut state,
        ToolCallUpdate {
            content: Field::Value(vec![diff("/work/a.txt", None, &numbered("n", 100))]),
            ..titled("t1", "Write", ToolStatus::Completed)
        },
    );
    let rows = trimmed(&state);
    assert_eq!(rows.len(), 102);
    assert!(rows.iter().all(|row| !row.starts_with("… +")));
}

// Scenario: tool-calls > Raw input and raw output > Small raw input
#[test]
fn a_small_raw_input_shows_under_its_heading_and_no_output_heading() {
    let mut state = full();
    send(
        &mut state,
        ToolCallUpdate {
            raw_input: Field::Value(r#"{"path":"a.txt"}"#.into()),
            ..titled("t1", "Read", ToolStatus::Completed)
        },
    );
    let raw = lines(&state, 80);
    assert_eq!(raw[1..], ["  Input", "  path: a.txt"]);
}

// Scenario: tool-calls > Raw input and raw output > Large raw output
#[test]
fn a_large_raw_output_is_cut_at_one_hundred_lines() {
    let mut state = full();
    let items: Vec<String> = (0..498).map(|n| n.to_string()).collect();
    let raw = serde_json::to_string(&items).unwrap();
    send(
        &mut state,
        ToolCallUpdate {
            raw_output: Field::Value(raw),
            ..titled("t1", "Read", ToolStatus::Completed)
        },
    );
    let rows = trimmed(&state);
    assert_eq!(rows[1], "Output");
    assert_eq!(rows.len(), 1 + 1 + 100 + 1);
    assert_eq!(rows[102], "… +400 lines");
}

// Scenario: tool-calls > Raw data is not parsed > Command only in the raw input
#[test]
fn a_command_in_the_raw_input_does_not_show_in_compact_detail() {
    let mut state = compact();
    send(
        &mut state,
        ToolCallUpdate {
            kind: Field::Value(ToolKind::Execute),
            raw_input: Field::Value(r#"{"command":"rm -rf /tmp/x"}"#.into()),
            ..titled("t1", "Terminal", ToolStatus::InProgress)
        },
    );
    assert_eq!(lines(&state, 80), ["▷ Terminal  [●]"]);
}

fn read(state: &mut State, id: &str, status: ToolStatus) {
    send(
        state,
        with_kind(id, &format!("Read {id}"), ToolKind::Read, status),
    );
}

// Scenario: tool-calls > Order of content > Three content items
#[test]
fn content_shows_in_the_order_of_the_agent() {
    let mut state = full();
    send(
        &mut state,
        ToolCallUpdate {
            content: Field::Value(vec![text("A"), diff("/work/a.txt", None, "one"), text("B")]),
            ..titled("t1", "Work", ToolStatus::Completed)
        },
    );
    let rows = trimmed(&state);
    assert_eq!(
        rows,
        [
            "• Work · +1 −0  [✓]",
            "A",
            "a.txt (new file)",
            "1 + one",
            "B"
        ]
    );
}

// Scenario: tool-calls > Order of content > New content list
#[test]
fn a_new_content_list_replaces_the_content_that_shows() {
    let mut state = full();
    send(
        &mut state,
        ToolCallUpdate {
            content: Field::Value(vec![text("A")]),
            ..titled("t1", "Work", ToolStatus::Completed)
        },
    );
    send(&mut state, content("t1", vec![text("C")]));
    assert_eq!(trimmed(&state), ["• Work  [✓]", "C"]);
}

// Scenario: tool-calls > Content blocks of a tool call > Markdown text
#[test]
fn a_text_block_shows_as_markdown() {
    let mut state = full();
    send(
        &mut state,
        ToolCallUpdate {
            content: Field::Value(vec![text("**ok**")]),
            ..titled("t1", "Work", ToolStatus::Completed)
        },
    );
    let frame = frame_of(&state, 80, 20);
    let span = frame.rows[1]
        .spans
        .iter()
        .find(|span| span.text == "ok")
        .expect("a span with ok");
    assert!(span.style.bold);
}

// Scenario: tool-calls > Content blocks of a tool call > Image content
#[test]
fn a_tool_call_shows_an_image_block_as_its_label() {
    let mut state = full();
    send(
        &mut state,
        ToolCallUpdate {
            content: Field::Value(vec![ToolContent::Content(ContentBlock::Image {
                mime_type: "image/png".into(),
                size: 2048,
                data: None,
            })]),
            ..titled("t1", "Work", ToolStatus::Completed)
        },
    );
    assert_eq!(trimmed(&state)[1], "▣ Image · image/png · 2.0 KiB");
}

// Scenario: tool-calls > Content blocks of a tool call > Unknown content type
#[test]
fn an_unknown_content_type_shows_the_unsupported_line() {
    let mut state = full();
    send(
        &mut state,
        ToolCallUpdate {
            content: Field::Value(vec![ToolContent::Unsupported {
                type_name: "chart".into(),
            }]),
            ..titled("t1", "Work", ToolStatus::Completed)
        },
    );
    assert_eq!(trimmed(&state)[1], "[Unsupported content: chart]");
}

fn one_diff(state: &mut State, content: ToolContent) {
    send(
        state,
        ToolCallUpdate {
            content: Field::Value(vec![content]),
            ..titled("t1", "Edit", ToolStatus::Completed)
        },
    );
}

/// The rows under the row of the tool call, without the row itself.
fn under(state: &State) -> Vec<String> {
    trimmed(state)[1..].to_vec()
}

fn twenty(changed: Option<(usize, &str)>) -> String {
    (1..=20)
        .map(|n| match changed {
            Some((at, text)) if at == n => text.to_owned(),
            _ => format!("l{n}"),
        })
        .collect::<Vec<_>>()
        .join("\n")
}

// Scenario: tool-calls > Diff from two texts > One changed line in a long file
#[test]
fn a_diff_shows_the_changed_line_with_three_lines_of_context() {
    let mut state = full();
    one_diff(
        &mut state,
        diff(
            "/work/a.txt",
            Some(&twenty(None)),
            &twenty(Some((10, "L10"))),
        ),
    );
    assert_eq!(
        under(&state),
        [
            "a.txt",
            "7  7   l7",
            "8  8   l8",
            "9  9   l9",
            "10    - l10",
            "10 + L10",
            "11 11   l11",
            "12 12   l12",
            "13 13   l13"
        ]
    );
}

// Scenario: tool-calls > Diff from two texts > Aligned number columns
#[test]
fn the_number_columns_of_a_diff_are_as_wide_as_the_widest_number_that_shows() {
    let mut state = full();
    // A file of 150 lines, with a change in line 12: the hunk shows the
    // lines 9 to 15, so each number column is 2 columns wide.
    let old = numbered("l", 150);
    let new = old.replace("l12\n", "L12\n");
    one_diff(&mut state, diff("/work/a.txt", Some(&old), &new));

    // The rows under the header of the diff, with the indent of the content.
    let rows: Vec<String> = lines(&state, 80)
        .into_iter()
        .skip(2)
        .map(|row| row.chars().skip(2).collect())
        .collect();
    assert_eq!(rows.len(), 8, "{rows:?}");
    assert_eq!(rows[0], " 9  9   l9");
    assert_eq!(rows[3], "12    - l12");
    assert_eq!(rows[4], "   12 + L12");
    for row in &rows {
        let cells: Vec<char> = row.chars().collect();
        // Two columns of 2 cells, one space after each, then the sign.
        assert_eq!(cells[2], ' ', "{row:?}");
        assert_eq!(cells[5], ' ', "{row:?}");
        assert!(matches!(cells[6], ' ' | '-' | '+'), "{row:?}");
        assert_eq!(cells[7], ' ', "{row:?}");
    }
}

// Scenario: tool-calls > Diff from two texts > Two hunks
#[test]
fn two_far_changes_make_two_hunks_with_a_gap_row() {
    let mut state = full();
    let old = numbered("l", 40);
    let new = old.replace("l2\n", "L2\n").replace("l38\n", "L38\n");
    one_diff(&mut state, diff("/work/a.txt", Some(&old), &new));
    let rows = under(&state);
    assert_eq!(rows.iter().filter(|row| *row == "⋮").count(), 1, "{rows:?}");
    assert!(position(&rows, "⋮") > position(&rows, "2 + L2"));
    assert!(position(&rows, "⋮") < position(&rows, "38 + L38"));
}

// Scenario: tool-calls > Diff from two texts > Only the line ends differ
#[test]
fn texts_that_differ_only_in_line_ends_show_no_change() {
    let mut state = full();
    one_diff(
        &mut state,
        diff("/work/a.txt", Some("a\r\nb\r\n"), "a\nb\n"),
    );
    assert_eq!(under(&state), ["a.txt", "No change"]);
}

// Scenario: tool-calls > Colours of a diff > Changed word
#[test]
fn a_changed_word_has_the_word_background_roles() {
    let mut state = full();
    one_diff(
        &mut state,
        diff("/work/a.txt", Some("let port = 80;"), "let port = 8080;"),
    );
    let frame = frame_of(&state, 80, 20);
    let removed = &frame.rows[2];
    let added = &frame.rows[3];
    assert_eq!(removed.bg, RowBg::DiffRemoved);
    assert_eq!(added.bg, RowBg::DiffAdded);
    let marked = |row: &lott_core::transcript::TranscriptRow, word: WordBg| -> String {
        row.spans
            .iter()
            .filter(|span| span.style.word_bg == word)
            .map(|span| span.text.clone())
            .collect()
    };
    assert_eq!(marked(removed, WordBg::Removed), "80");
    assert_eq!(marked(added, WordBg::Added), "8080");
    assert!(removed.plain_text().contains("let port = "));
}

// Scenario: tool-calls > Colours of a diff > Diff with no colour
#[test]
fn a_diff_with_no_colour_shows_plus_and_minus_signs() {
    let mut state = state_with(Detail::Full, |s| s.ui.colors = Colors::None);
    one_diff(&mut state, diff("/work/a.txt", Some("a"), "b"));
    let rows = under(&state);
    assert!(rows.iter().any(|row| row.ends_with("- a")), "{rows:?}");
    assert!(rows.iter().any(|row| row.ends_with("+ b")), "{rows:?}");
}

// Scenario: tool-calls > Syntax colour of a diff > Rust file
#[test]
fn a_rust_diff_line_has_different_colours_for_keyword_and_string() {
    let mut state = full();
    one_diff(&mut state, diff("/work/a.rs", None, "let x = \"a\";"));
    let frame = frame_of(&state, 80, 20);
    let row = &frame.rows[2];
    let role_of = |text: &str| {
        row.spans
            .iter()
            .find(|span| span.text.contains(text))
            .unwrap_or_else(|| panic!("no span with {text}"))
            .style
            .role
    };
    assert_eq!(role_of("let"), SpanRole::SyntaxKeyword);
    assert_eq!(role_of("\"a\""), SpanRole::SyntaxString);
}

// Scenario: tool-calls > Syntax colour of a diff > Unknown extension
#[test]
fn a_diff_of_an_unknown_extension_has_no_syntax_colour() {
    let mut state = full();
    one_diff(&mut state, diff("/work/data.xyz", None, "let x = \"a\";"));
    let frame = frame_of(&state, 80, 20);
    let roles: Vec<SpanRole> = frame.rows[2]
        .spans
        .iter()
        .map(|span| span.style.role)
        .collect();
    assert!(
        roles
            .iter()
            .all(|role| !matches!(role, SpanRole::SyntaxKeyword | SpanRole::SyntaxString))
    );
}

// Scenario: tool-calls > Header of a diff > Path inside the session directory
#[test]
fn a_path_inside_the_session_directory_shows_relative() {
    let mut state = full();
    one_diff(&mut state, diff("/work/src/a.rs", Some("a"), "b"));
    assert_eq!(under(&state)[0], "src/a.rs");
}

// Scenario: tool-calls > Header of a diff > Path outside the session directory
#[test]
fn a_path_outside_the_session_directory_shows_in_full() {
    let mut state = full();
    one_diff(&mut state, diff("/etc/hosts", Some("a"), "b"));
    assert_eq!(under(&state)[0], "/etc/hosts");
}

// Scenario: tool-calls > Header of a diff > New file
#[test]
fn a_new_file_has_the_new_file_header_and_numbered_added_lines() {
    let mut state = full();
    one_diff(&mut state, diff("/work/notes.txt", None, "a\nb"));
    assert_eq!(under(&state), ["notes.txt (new file)", "1 + a", "2 + b"]);
}

// Scenario: tool-calls > Diff with no change > Equal texts
#[test]
fn equal_texts_show_the_header_and_no_change() {
    let mut state = full();
    one_diff(&mut state, diff("/work/a.rs", Some("same"), "same"));
    assert_eq!(under(&state), ["a.rs", "No change"]);
}

// Requirement tool-calls > Diff with no change: a v2 diff with no change entry and no patch.
#[test]
fn a_v2_diff_with_no_change_entry_and_no_patch_shows_only_no_change() {
    let mut state = full();
    one_diff(&mut state, ToolContent::Patch(PatchDiff::default()));
    assert_eq!(under(&state), ["No change"]);
}

// Scenario: tool-calls > Diff that is too large > Two large texts
#[test]
fn two_large_texts_show_no_diff_and_no_counts() {
    let mut state = full();
    let big = "x\n".repeat(512 * 1024);
    one_diff(
        &mut state,
        diff("/work/a.txt", Some(&big), &big.replace("x\n", "y\n")),
    );
    let rows = trimmed(&state);
    assert_eq!(rows[0], "• Edit  [✓]");
    assert_eq!(rows[1..], ["a.txt", "Diff too large to show (2.0 MiB)"]);
}

fn change(operation: &str, path: &str) -> FileChange {
    FileChange {
        operation: operation.into(),
        path: path.into(),
        old_path: None,
        file_type: None,
        mime_type: None,
    }
}

// Scenario: tool-calls > Changes of a v2 diff > Change table
#[test]
fn each_change_of_a_v2_diff_has_its_header_line() {
    let moved = FileChange {
        old_path: Some("/work/a.rs".into()),
        ..change("move", "/work/b.rs")
    };
    let binary = FileChange {
        file_type: Some("binary".into()),
        ..change("modify", "/work/logo.png")
    };
    let directory = FileChange {
        file_type: Some("directory".into()),
        ..change("delete", "/work/old")
    };
    let table = [
        (change("add", "/work/a.rs"), "add a.rs"),
        (moved, "move a.rs → b.rs"),
        (binary, "modify logo.png (binary)"),
        (directory, "delete old (directory)"),
        (change("chmod", "/work/run.sh"), "chmod run.sh"),
    ];
    for (change, header) in table {
        let mut state = full();
        let patch = PatchDiff {
            changes: vec![change],
            patch: None,
        };
        one_diff(&mut state, ToolContent::Patch(patch));
        assert_eq!(under(&state), [header]);
    }
}

// Scenario: tool-calls > Patch of a v2 diff > Git patch
#[test]
fn a_git_patch_shows_dim_headers_and_coloured_lines() {
    let mut state = full();
    let patch = PatchDiff {
        changes: vec![change("modify", "/work/a.rs")],
        patch: Some(Patch {
            format: "git_patch".into(),
            text: "@@ -1 +1 @@\n-old\n+new".into(),
        }),
    };
    one_diff(&mut state, ToolContent::Patch(patch));
    let frame = frame_of(&state, 80, 20);
    let rows = &frame.rows;
    assert_eq!(rows[1].plain_text().trim(), "modify a.rs");
    assert_eq!(rows[2].plain_text().trim(), "@@ -1 +1 @@");
    assert!(
        rows[2]
            .spans
            .iter()
            .filter(|span| !span.text.trim().is_empty())
            .all(|span| span.style.role == SpanRole::DiffContext)
    );
    assert_eq!(rows[3].plain_text().trim(), "-old");
    assert_eq!(rows[3].bg, RowBg::DiffRemoved);
    assert_eq!(rows[4].plain_text().trim(), "+new");
    assert_eq!(rows[4].bg, RowBg::DiffAdded);
}

// Scenario: tool-calls > Patch of a v2 diff > No patch
#[test]
fn a_v2_diff_with_no_patch_shows_only_its_header_lines() {
    let mut state = full();
    let patch = PatchDiff {
        changes: vec![change("add", "/work/a.rs")],
        patch: None,
    };
    one_diff(&mut state, ToolContent::Patch(patch));
    assert_eq!(under(&state), ["add a.rs"]);
}

// Scenario: tool-calls > Patch of a v2 diff > Unknown patch format
#[test]
fn a_patch_of_an_unknown_format_is_not_shown() {
    let mut state = full();
    let patch = PatchDiff {
        changes: vec![change("modify", "/work/a.rs")],
        patch: Some(Patch {
            format: "bsdiff".into(),
            text: "binary".into(),
        }),
    };
    one_diff(&mut state, ToolContent::Patch(patch));
    assert_eq!(
        under(&state),
        ["modify a.rs", "Patch format bsdiff is not shown"]
    );
}

fn dimmed_diff_rows(state: &State) -> Vec<bool> {
    frame_of(state, 80, 20)
        .rows
        .iter()
        .skip(1)
        .map(|row| row.dimmed)
        .collect()
}

// Scenario: tool-calls > Diff of a change that did not happen > Rejected edit
#[test]
fn the_diff_of_a_rejected_edit_shows_dim() {
    let mut state = full();
    one_diff(&mut state, diff("/work/a.txt", None, "x"));
    state.update(update(SessionUpdate::PermissionAnswered {
        tool_call: "t1".into(),
        outcome: PermissionOutcome::Selected {
            name: "No".into(),
            kind: OptionKind::RejectOnce,
        },
    }));
    let dimmed = dimmed_diff_rows(&state);
    assert!(!dimmed.is_empty() && dimmed.iter().all(|dim| *dim));
}

// Scenario: tool-calls > Diff of a change that did not happen > Failed edit
#[test]
fn the_diff_of_a_failed_edit_shows_dim() {
    let mut state = full();
    send(
        &mut state,
        ToolCallUpdate {
            content: Field::Value(vec![diff("/work/a.txt", None, "x")]),
            ..titled("t1", "Edit", ToolStatus::InProgress)
        },
    );
    send(
        &mut state,
        ToolCallUpdate {
            status: Field::Value(ToolStatus::Failed),
            ..tool("t1")
        },
    );
    let dimmed = dimmed_diff_rows(&state);
    assert!(!dimmed.is_empty() && dimmed.iter().all(|dim| *dim));
}

// Scenario: tool-calls > Diff of a change that did not happen > Completed edit
#[test]
fn the_diff_of_a_completed_edit_does_not_show_dim() {
    let mut state = compact();
    one_diff(&mut state, diff("/work/a.txt", None, "x"));
    assert!(dimmed_diff_rows(&state).iter().all(|dim| !*dim));
}

fn command_terminal(state: &mut State, status: ToolStatus) {
    send(
        state,
        ToolCallUpdate {
            content: Field::Value(vec![ToolContent::Terminal("term1".into())]),
            ..titled("t1", "Run", status)
        },
    );
}

// Scenario: tool-calls > Display terminal > Terminal of a v2 agent
#[test]
fn a_terminal_with_a_command_shows_header_output_and_exit() {
    let mut state = full();
    command_terminal(&mut state, ToolStatus::Completed);
    state.update(update(terminal("term1", |t| {
        t.command = Field::Value("cargo test".into());
        t.exit = exit(Some(0), None);
    })));
    state.update(update(output("term1", "ok\n")));
    assert_eq!(under(&state), ["$ cargo test", "ok", "exit 0"]);
}

// Scenario: tool-calls > Display terminal > Terminal of the v1 extension
#[test]
fn a_terminal_with_no_command_shows_no_header() {
    let mut state = full();
    command_terminal(&mut state, ToolStatus::Failed);
    state.update(update(output("term1", "a.ts\n")));
    state.update(update(terminal("term1", |t| t.exit = exit(Some(1), None))));
    let rows = under(&state);
    assert_eq!(rows, ["a.ts", "exit 1"]);
    assert!(rows.iter().all(|row| !row.starts_with('$')));
}

// Scenario: tool-calls > Display terminal > Terminal that a signal ended
#[test]
fn a_terminal_that_a_signal_ended_shows_the_signal() {
    let mut state = full();
    command_terminal(&mut state, ToolStatus::Failed);
    state.update(update(terminal("term1", |t| {
        t.exit = exit(None, Some("SIGTERM"))
    })));
    assert_eq!(trimmed(&state).last().unwrap(), "signal SIGTERM");
}

// Scenario: tool-calls > Working directory of a terminal > Directory inside the session directory
#[test]
fn a_terminal_in_a_subdirectory_shows_its_relative_directory() {
    let mut state = full();
    command_terminal(&mut state, ToolStatus::InProgress);
    state.update(update(terminal("term1", |t| {
        t.cwd = Field::Value("/work/api".into())
    })));
    state.update(update(output("term1", "x\n")));
    assert_eq!(under(&state), ["in api", "x"]);
}

// Scenario: tool-calls > Limit of terminal output > Two mebibytes of output
#[test]
fn two_mebibytes_of_output_keep_the_end_and_the_marker() {
    let mut state = full();
    command_terminal(&mut state, ToolStatus::InProgress);
    state.update(update(terminal("term1", |_| {})));
    let line_count = 2 * 1024 * 1024 / 100;
    for chunk in 0..(line_count / 100) {
        let data: String = (0..100)
            .map(|n| format!("{:>99}\n", chunk * 100 + n))
            .collect();
        state.update(update(output("term1", &data)));
    }
    let rows: Vec<String> = frame_of(&state, 120, u16::MAX)
        .rows
        .iter()
        .map(|row| row.plain_text())
        .collect();
    assert_eq!(rows[1].trim(), "… earlier output dropped");
    let last = line_count / 100 * 100 - 1;
    assert_eq!(rows.last().unwrap().trim(), last.to_string());
    let shown: usize = rows[2..].iter().map(|row| row.len() + 1).sum();
    assert!(shown <= 1024 * 1024 + 2 * rows.len(), "{shown}");
}

// Scenario: tool-calls > Terminal with no output > Silent command
#[test]
fn a_silent_command_shows_no_output_and_then_its_exit() {
    let mut state = full();
    command_terminal(&mut state, ToolStatus::Completed);
    state.update(update(terminal("term1", |t| t.exit = exit(Some(0), None))));
    assert_eq!(under(&state), ["(no output)", "exit 0"]);
}

// Scenario: tool-calls > Terminal with no output > Unknown terminal ID
#[test]
fn an_unknown_terminal_id_shows_no_output_and_no_exit_line() {
    let mut state = full();
    send(
        &mut state,
        ToolCallUpdate {
            content: Field::Value(vec![ToolContent::Terminal("x9".into())]),
            ..titled("t1", "Run", ToolStatus::InProgress)
        },
    );
    assert_eq!(lines(&state, 80), ["• Run  [●]"]);
}

// Scenario: tool-calls > Session content > Tool call that starts a subagent
#[test]
fn a_session_content_item_shows_the_subagent_line_in_compact_detail() {
    let mut state = compact();
    state.update(update(SessionUpdate::Subagent(Box::new(
        lott_core::model::SubagentUpdate {
            session: "child".into(),
            title: Field::Value("Review the tests".into()),
            ..Default::default()
        },
    ))));
    send(
        &mut state,
        ToolCallUpdate {
            content: Field::Value(vec![ToolContent::Session("child".into())]),
            ..titled("t1", "Task", ToolStatus::InProgress)
        },
    );
    assert_eq!(
        &raw_lines(&state, 80)[1..],
        ["• Task  [●]", "", "  → Subagent Review the tests"]
    );
}

// Scenario: tool-calls > Session content > Child session with no title
#[test]
fn a_child_session_with_no_title_shows_only_subagent() {
    let mut state = compact();
    send(
        &mut state,
        ToolCallUpdate {
            content: Field::Value(vec![ToolContent::Session("child".into())]),
            ..titled("t1", "Task", ToolStatus::InProgress)
        },
    );
    assert_eq!(raw_lines(&state, 80)[2], "  → Subagent");
}

// Scenario: tool-calls > Locations > Location with a line
#[test]
fn a_location_with_a_line_shows_the_path_and_the_line() {
    let mut state = full();
    send(
        &mut state,
        ToolCallUpdate {
            locations: Field::Value(vec![lott_core::model::Location {
                path: "/work/src/a.rs".into(),
                line: Some(12),
            }]),
            ..titled("t1", "Read", ToolStatus::Completed)
        },
    );
    assert_eq!(under(&state), ["src/a.rs:12"]);
}

// Scenario: tool-calls > Locations > Location with no line
#[test]
fn a_location_with_no_line_shows_the_full_path() {
    let mut state = full();
    send(
        &mut state,
        ToolCallUpdate {
            locations: Field::Value(vec![lott_core::model::Location {
                path: "/etc/hosts".into(),
                line: None,
            }]),
            ..titled("t1", "Read", ToolStatus::Completed)
        },
    );
    assert_eq!(under(&state), ["/etc/hosts"]);
}

// Scenario: tool-calls > Permission outcome > Selected option
#[test]
fn the_selected_option_shows_in_full_detail() {
    let mut state = full();
    let base = Instant::now();
    send_at(&mut state, titled("t1", "Run", ToolStatus::Completed), base);
    state.update_at(
        update(SessionUpdate::RequestWaiting(PendingRequest {
            id: "r1".into(),
            kind: RequestKind::Permission {
                details: None,
                tool_call: Some("t1".into()),
                options: vec![PermissionOption {
                    id: "always".into(),
                    name: "Yes, and don't ask again".into(),
                    kind: OptionKind::AllowAlways,
                }],
            },
        })),
        base,
    );
    // The user answers after the key guard.
    state.update_at(
        Event::Key(Key::plain(lott_core::KeyCode::Char('1'))),
        base + Duration::from_millis(500),
    );
    let rows = lines(&state, 80);
    assert_eq!(rows[0], "• Run · allowed always  [✓]");
    assert!(
        rows.iter().all(|row| !row.contains("Permission:")),
        "{rows:?}"
    );
}

// Scenario: tool-calls > Permission outcome > Cancelled request
#[test]
fn an_interrupt_gives_the_waiting_request_the_cancelled_outcome() {
    let mut state = full();
    running_state(&mut state);
    send(&mut state, titled("t1", "Run", ToolStatus::InProgress));
    state.update(update(SessionUpdate::RequestWaiting(PendingRequest {
        id: "r1".into(),
        kind: RequestKind::Permission {
            details: None,
            tool_call: Some("t1".into()),
            options: Vec::new(),
        },
    })));
    state.update(Event::Run(
        lott_core::action::action("app.interrupt").unwrap(),
    ));
    assert_eq!(lines(&state, 80)[0], "• Run · cancelled  [⊘]");
}

fn end_turn(state: &mut State, reason: lott_core::model::StopReason) {
    state.update(update(SessionUpdate::StaleToolCalls));
    state.update(update(SessionUpdate::State(StateReport {
        state: ReportedState::Idle,
        stop_reason: Some(reason),
        background: None,
    })));
}

fn first_row(state: &State) -> String {
    lines(state, 80)[0].clone()
}

// Scenario: tool-calls > Stale tool calls at the end of a v1 turn > Turn ends with a tool call in progress
#[test]
fn a_tool_call_in_progress_at_the_turn_end_is_stopped() {
    let mut state = compact();
    running_state(&mut state);
    send(&mut state, titled("t1", "Work", ToolStatus::InProgress));
    end_turn(&mut state, lott_core::model::StopReason::EndTurn);
    assert_eq!(first_row(&state), "• Work  [◌]");
}

// Scenario: tool-calls > Stale tool calls at the end of a v1 turn > Interrupted turn
#[test]
fn an_interrupted_turn_cancels_the_open_tool_call() {
    let mut state = compact();
    running_state(&mut state);
    send(&mut state, titled("t1", "Work", ToolStatus::InProgress));
    state.update(Event::Run(
        lott_core::action::action("app.interrupt").unwrap(),
    ));
    // The agent reports a late in progress update before it ends the turn.
    send(&mut state, titled("t1", "Work", ToolStatus::InProgress));
    end_turn(&mut state, lott_core::model::StopReason::Cancelled);
    assert_eq!(first_row(&state), "• Work  [⊘]");
}

// Scenario: tool-calls > Stale tool calls at the end of a v1 turn > Update after the end of the turn
#[test]
fn an_update_after_the_end_of_the_turn_changes_the_tool_call_again() {
    let mut state = compact();
    running_state(&mut state);
    send(&mut state, titled("t1", "Work", ToolStatus::InProgress));
    end_turn(&mut state, lott_core::model::StopReason::EndTurn);
    assert_eq!(first_row(&state), "• Work  [◌]");
    send(
        &mut state,
        ToolCallUpdate {
            status: Field::Value(ToolStatus::Completed),
            ..tool("t1")
        },
    );
    assert_eq!(first_row(&state), "• Work  [✓]");
}

fn agent_exits(state: &mut State) {
    state.update(Event::Agent(AgentEvent::Failed(lott_core::AgentFailure {
        kind: lott_core::FailureKind::Exit(lott_core::ProcessEnd::Status(1)),
        error_output: Vec::new(),
    })));
}

// Scenario: tool-calls > Tool calls when the agent exits > Agent exits during a command
#[test]
fn the_agent_exit_stops_the_tool_call_and_ends_the_running_terminal() {
    let mut state = full();
    command_terminal(&mut state, ToolStatus::InProgress);
    state.update(update(terminal("term1", |_| {})));
    assert!(!trimmed(&state).contains(&"ended".to_owned()));
    agent_exits(&mut state);
    let rows = trimmed(&state);
    assert_eq!(rows[0], "• Run  [◌]");
    assert_eq!(rows[1], "(no output)");
    assert_eq!(rows[2], "ended");
}

// Scenario: tool-calls > Tool calls of a session that loads > Replay with an open tool call
#[test]
fn a_replayed_open_tool_call_is_stopped_when_the_load_ends() {
    let mut state = compact();
    state.update(session_event(SessionEvent::LoadStarted { id: "s1".into() }));
    state.update(replayed(SessionUpdate::ToolCall(Box::new(titled(
        "t1",
        "Work",
        ToolStatus::InProgress,
    )))));
    assert_eq!(first_row(&state), "• Work  [●]");
    state.update(replayed(SessionUpdate::StaleToolCalls));
    state.update(session_event(SessionEvent::Loaded { id: "s1".into() }));
    assert_eq!(lines(&state, 80), ["• Work  [◌]"]);
}

// Scenario: tool-calls > Tool calls of a session that loads > Replay with a completed tool call
#[test]
fn a_replayed_completed_tool_call_shows_no_duration() {
    let mut state = compact();
    let base = Instant::now();
    state.update_at(
        replayed(SessionUpdate::ToolCall(Box::new(titled(
            "t2",
            "Work",
            ToolStatus::Pending,
        )))),
        base,
    );
    state.update_at(
        replayed(SessionUpdate::ToolCall(Box::new(titled(
            "t2",
            "Work",
            ToolStatus::Completed,
        )))),
        base + Duration::from_secs(4),
    );
    assert_eq!(lines(&state, 80), ["• Work  [✓]"]);
}

/// A state with motion. Its clock starts at `base`.
fn moving_state(base: Instant) -> State {
    let mut settings = Settings::default();
    settings.transcript.detail = Detail::Compact;
    settings.ui.animations = true;
    let mut state = State::new(settings, Vec::new());
    state.update_at(opened("s1"), base);
    state
}

/// The first character of the fact at the right edge of the first row.
fn mark_of(state: &State) -> char {
    first_row(state)
        .split('[')
        .nth(1)
        .and_then(|fact| fact.chars().next())
        .expect("the row has a fact")
}

// Scenario: tool-calls > Status marks > Status table
#[test]
fn the_in_progress_spinner_moves_with_the_clock_when_animations_are_on() {
    let base = Instant::now();
    let mut state = moving_state(base);
    send_at(
        &mut state,
        titled("t1", "Work", ToolStatus::InProgress),
        base,
    );
    let first = mark_of(&state);
    assert!("⠋⠙⠹⠸⠼⠴⠦⠧⠇⠏".contains(first));
    state.update_at(Event::Tick, base + Duration::from_millis(100));
    let second = mark_of(&state);
    assert!("⠋⠙⠹⠸⠼⠴⠦⠧⠇⠏".contains(second));
    assert_ne!(first, second);
    assert_eq!(first_row(&state), format!("• Work  [{second}]"));
    // The spinner asks for the next frame.
    assert_eq!(state.deadline(), Some(base + Duration::from_millis(200)));
}

// Scenario: tool-calls > Status marks > Status table
#[test]
fn the_in_progress_spinner_uses_ascii_frames_with_ui_ascii() {
    let base = Instant::now();
    let mut state = state_with(Detail::Compact, |s| {
        s.ui.animations = true;
        s.ui.ascii = true;
    });
    send_at(
        &mut state,
        titled("t1", "Work", ToolStatus::InProgress),
        base,
    );
    state.update_at(Event::Tick, base + Duration::from_millis(100));
    assert!("|/-\\".contains(mark_of(&state)));
}

// Scenario: tool-calls > Status marks > Status table
#[test]
fn the_in_progress_mark_is_still_with_animations_off() {
    let base = Instant::now();
    let mut state = compact();
    send_at(
        &mut state,
        titled("t1", "Work", ToolStatus::InProgress),
        base,
    );
    state.update_at(Event::Tick, base + Duration::from_millis(100));
    assert_eq!(first_row(&state), "• Work  [●]");
    assert_eq!(state.deadline(), None);
}

// Scenario: tool-calls > Status marks > Status table
#[test]
fn only_an_in_progress_tool_call_has_a_spinner() {
    let base = Instant::now();
    let mut state = state_with(Detail::Compact, |s| s.ui.animations = true);
    send_at(
        &mut state,
        titled("t1", "Work", ToolStatus::Completed),
        base,
    );
    state.update_at(Event::Tick, base + Duration::from_millis(100));
    assert_eq!(first_row(&state), "• Work  [✓]");
    assert_eq!(state.deadline(), None);
}

// Scenario: tool-calls > Tool calls of a session that loads > Replay with an open tool call
#[test]
fn a_session_that_loads_shows_no_spinner() {
    let base = Instant::now();
    let mut state = moving_state(base);
    state.update_at(
        session_event(SessionEvent::LoadStarted { id: "s1".into() }),
        base,
    );
    state.update_at(
        replayed(SessionUpdate::ToolCall(Box::new(titled(
            "t1",
            "Work",
            ToolStatus::InProgress,
        )))),
        base,
    );
    assert_eq!(first_row(&state), "• Work  [●]");
}

fn press(state: &mut State, name: &str) {
    state.update(Event::Key(Key::parse(name).expect("valid key name")));
}

// Scenario: tool-calls > Content blocks of a tool call > Markdown text
#[test]
fn a_failed_tool_call_shows_its_error_text_as_markdown() {
    let mut state = compact();
    send(
        &mut state,
        ToolCallUpdate {
            content: Field::Value(vec![text("**ok** done")]),
            ..titled("t1", "Run", ToolStatus::Failed)
        },
    );
    let rows = frame_of(&state, 80, 200).rows;
    assert_eq!(rows[1].plain_text().trim(), "ok done");
    let bold = rows[1]
        .spans
        .iter()
        .find(|span| span.text.contains("ok"))
        .expect("a span with ok");
    assert!(bold.style.bold);
}

// Requirement tool-calls > Output of a failed tool call: Markdown text within the limit.
#[test]
fn a_long_markdown_error_text_is_cut_at_the_limit() {
    let mut state = state_with(Detail::Compact, |s| s.transcript.failed_output_lines = 3);
    let list: Vec<String> = (1..=10).map(|n| format!("**item{n}**")).collect();
    send(
        &mut state,
        ToolCallUpdate {
            content: Field::Value(vec![text(&list.join("\n"))]),
            ..titled("t1", "Run", ToolStatus::Failed)
        },
    );
    let rows = trimmed(&state);
    assert_eq!(rows.len(), 1 + 1 + 3);
    assert_eq!(rows[1], "… +7 lines");
    assert_eq!(rows[4], "item10");
}

// Requirement tool-calls > Raw input and raw output: a large minified value is pretty printed.
#[test]
fn a_large_minified_raw_input_is_pretty_printed_and_cut() {
    let mut state = full();
    let items: Vec<String> = (0..60_000).map(|n| format!("item{n}")).collect();
    let raw = serde_json::to_string(&items).unwrap();
    assert!(raw.len() > 256 * 1024);
    send(
        &mut state,
        ToolCallUpdate {
            raw_input: Field::Value(raw),
            ..titled("t1", "Read", ToolStatus::Completed)
        },
    );
    let rows = trimmed(&state);
    assert_eq!(rows[1], "Input");
    assert_eq!(rows[2], "[");
    assert_eq!(rows.len(), 1 + 1 + 100 + 1);
    assert_eq!(rows[102], "… +59902 lines");
}

// Scenario: tool-calls > Exit status fact > Exit table
#[test]
fn an_unknown_last_terminal_gives_no_exit_fact() {
    let mut state = compact();
    send(
        &mut state,
        ToolCallUpdate {
            content: Field::Value(vec![
                ToolContent::Terminal("term1".into()),
                ToolContent::Terminal("nope".into()),
            ]),
            ..titled("t1", "Run", ToolStatus::Completed)
        },
    );
    state.update(update(terminal("term1", |t| t.exit = exit(Some(2), None))));
    assert_eq!(lines(&state, 80)[0], "• Run  [✓]");
}

// Requirement tool-calls > Output of a failed tool call: an empty source line keeps its row.
#[test]
fn an_empty_line_of_a_failed_text_keeps_its_row_and_counts() {
    let mut state = state_with(Detail::Compact, |s| s.transcript.failed_output_lines = 3);
    send(
        &mut state,
        ToolCallUpdate {
            content: Field::Value(vec![text("e1\ne2\n\ne4")]),
            ..titled("t1", "Run", ToolStatus::Failed)
        },
    );
    assert_eq!(trimmed(&state)[1..], ["… +1 lines", "e2", "", "e4"]);
}

/// The tool call `t1` in progress, in the viewer, with the commands of the
/// state taken.
fn stop_in_viewer(state: &mut State) -> Vec<lott_core::ModelCommand> {
    press(state, "f3");
    state.take_commands();
    press(state, "x");
    state.take_commands()
}

// Scenario: tool-calls > Stop one tool call or terminal > Tool call with the cancel capability
#[test]
fn x_on_a_tool_call_with_the_cancel_capability_stops_it() {
    let mut state = compact();
    send(
        &mut state,
        ToolCallUpdate {
            can_cancel: Field::Value(true),
            ..titled("t1", "Run", ToolStatus::InProgress)
        },
    );
    assert_eq!(
        stop_in_viewer(&mut state),
        [lott_core::ModelCommand::CancelToolCall {
            session: "s1".into(),
            tool_call: "t1".into(),
        }]
    );
}

// Scenario: tool-calls > Stop one tool call or terminal > Terminal with the cancel capability
#[test]
fn x_on_a_tool_call_stops_its_terminal_with_the_cancel_capability() {
    let mut state = compact();
    send(
        &mut state,
        ToolCallUpdate {
            content: Field::Value(vec![
                ToolContent::Terminal("term0".into()),
                ToolContent::Terminal("term1".into()),
            ]),
            ..titled("t1", "Run", ToolStatus::InProgress)
        },
    );
    state.update(update(terminal("term0", |_| {})));
    state.update(update(terminal("term1", |t| {
        t.can_cancel = Field::Value(true)
    })));
    assert_eq!(
        stop_in_viewer(&mut state),
        [lott_core::ModelCommand::CancelTerminal {
            session: "s1".into(),
            terminal: "term1".into(),
        }]
    );
}

// Scenario: tool-calls > Stop one tool call or terminal > v1 tool call
#[test]
fn x_on_a_tool_call_without_the_cancel_capability_sends_nothing() {
    let mut state = compact();
    send(&mut state, titled("t1", "Run", ToolStatus::InProgress));
    assert!(stop_in_viewer(&mut state).is_empty());
    assert_eq!(
        state.footer_message(),
        Some("The agent does not let you stop this")
    );
}

// ---- Reads, searches and fetches ----

fn agent_says(state: &mut State, text: &str) {
    state.update(update(SessionUpdate::MessageChunk {
        kind: MessageKind::Agent,
        id: None,
        block: ContentBlock::Text(text.into()),
    }));
}

fn waiting(state: &mut State, request: &str, call: &str) {
    state.update(update(SessionUpdate::RequestWaiting(PendingRequest {
        id: request.into(),
        kind: RequestKind::Permission {
            tool_call: Some(call.into()),
            options: Vec::new(),
            details: None,
        },
    })));
}

/// Send a completed read, search and fetch. The raw input of each shows only
/// when its tool row is opened.
fn explore_calls(state: &mut State) {
    for (id, kind) in [
        ("r", ToolKind::Read),
        ("s", ToolKind::Search),
        ("f", ToolKind::Fetch),
    ] {
        send(
            state,
            ToolCallUpdate {
                raw_input: Field::Value(format!(r#"{{"id":"{id}"}}"#)),
                ..with_kind(id, &format!("Work {id}"), kind, ToolStatus::Completed)
            },
        );
    }
}

// Requirement tool-calls > Open and fold a tool row: `view.toggle_item` opens a
// folded tool row of a read, a search and a fetch, and folds an opened one.
#[test]
fn enter_opens_and_folds_each_read_search_and_fetch_row() {
    let mut state = compact();
    explore_calls(&mut state);
    let folded = ["≡ Work r  [✓]", "⌕ Work s  [✓]", "⇣ Work f  [✓]"];
    assert_eq!(shown(&state, 80), folded);
    press(&mut state, "f3");
    for (at, id) in ["f", "s", "r"].into_iter().enumerate() {
        if at > 0 {
            press(&mut state, "up");
        }
        press(&mut state, "enter");
        assert!(
            shown(&state, 80).contains(&format!("  id: {id}")),
            "{id} opens: {:?}",
            shown(&state, 80)
        );
        press(&mut state, "enter");
        assert_eq!(shown(&state, 80), folded, "{id} folds");
    }
}

// Requirement tool-calls > Open and fold a tool row: a click opens a folded tool
// row of a read, a search and a fetch, and a second click folds it.
#[test]
fn a_click_opens_and_folds_each_read_search_and_fetch_row() {
    let mut state = compact();
    explore_calls(&mut state);
    let folded = shown(&state, 80);
    for id in ["r", "s", "f"] {
        let click = |state: &mut State| {
            let at = raw_lines(state, 80)
                .iter()
                .position(|row| row.contains(&format!("Work {id}")))
                .expect("the tool row");
            state.update(Event::Click(lott_core::mouse::Click::TranscriptRow {
                row: u16::try_from(at).unwrap(),
                width: 80,
                height: 200,
            }));
        };
        click(&mut state);
        assert!(
            shown(&state, 80).contains(&format!("  id: {id}")),
            "{id} opens: {:?}",
            shown(&state, 80)
        );
        click(&mut state);
        assert_eq!(shown(&state, 80), folded, "{id} folds");
    }
}

// Scenario: tool-calls > Status of a run row > Status table
#[test]
fn the_run_row_shows_the_first_status_of_the_table_that_applies() {
    let table = [
        (vec![ToolStatus::InProgress, ToolStatus::Failed], "●"),
        (vec![ToolStatus::Pending, ToolStatus::Failed], "○"),
        (vec![ToolStatus::Paused, ToolStatus::Failed], "‖"),
        (vec![ToolStatus::Failed, ToolStatus::Cancelled], "✗"),
        (vec![ToolStatus::Cancelled, ToolStatus::Completed], "⊘"),
        (vec![ToolStatus::Stopped, ToolStatus::Completed], "◌"),
        (vec![ToolStatus::Completed, ToolStatus::Completed], "✓"),
    ];
    for (statuses, mark) in table {
        let mut state = state_with(Detail::Quiet, |_| {});
        for (index, status) in statuses.into_iter().enumerate() {
            read(&mut state, &format!("t{index}"), status);
        }
        let rows = raw_lines(&state, 80);
        assert_eq!(rows.len(), 1, "{rows:?}");
        assert!(rows[0].ends_with(&format!("[{mark}]")), "{mark}: {rows:?}");
    }
    // A request that waits comes before each status.
    let mut state = state_with(Detail::Quiet, |_| {});
    read(&mut state, "t0", ToolStatus::InProgress);
    read(&mut state, "t1", ToolStatus::Pending);
    waiting(&mut state, "r1", "t1");
    let rows = raw_lines(&state, 80);
    assert!(rows[0].ends_with("[○ waits for you]"), "{rows:?}");
}

// Scenario: tool-calls > Tool row that waits for the user > Waiting tool row
#[test]
fn a_tool_row_that_waits_shows_waits_for_you_the_bar_and_no_duration() {
    let mut state = compact();
    let base = Instant::now();
    send_at(
        &mut state,
        with_kind(
            "a",
            "rm -rf build",
            ToolKind::Execute,
            ToolStatus::InProgress,
        ),
        base,
    );
    state.update_at(
        update(SessionUpdate::RequestWaiting(PendingRequest {
            id: "r1".into(),
            kind: RequestKind::Permission {
                tool_call: Some("a".into()),
                options: vec![PermissionOption {
                    id: "yes".into(),
                    name: "Yes".into(),
                    kind: OptionKind::AllowOnce,
                }],
                details: None,
            },
        })),
        base + Duration::from_secs(5),
    );
    let rows = raw_lines(&state, 80);
    assert_eq!(rows[0], "▷ rm -rf build  [○ waits for you]");
    let frame = state.transcript_frame(80, 20);
    let row = &frame.rows[0];
    let bar = row.bar.as_ref().expect("the bar of the waiting row");
    assert_eq!(bar.text, "▌");
    assert_eq!(bar.style.role, SpanRole::Attention);
    assert!(
        row.fact
            .iter()
            .all(|span| span.style.role == SpanRole::Attention)
    );
    // The request ends: the bar goes away.
    state.update(update(SessionUpdate::RequestEnded("r1".into())));
    assert!(state.transcript_frame(80, 20).rows[0].bar.is_none());
}

// Scenario: tool-calls > Tool row that waits for the user > Waiting read
#[test]
fn only_the_tool_row_of_the_waiting_read_has_the_bar_of_attention() {
    let mut state = compact();
    read(&mut state, "a", ToolStatus::Pending);
    agent_says(&mut state, "between");
    read(&mut state, "b", ToolStatus::Completed);
    waiting(&mut state, "r1", "a");
    let frame = state.transcript_frame(80, 20);
    let barred: Vec<String> = frame
        .rows
        .iter()
        .filter(|row| row.bar.is_some())
        .map(|row| row.plain_text())
        .collect();
    assert_eq!(barred, ["Read a"]);
    assert_eq!(raw_lines(&state, 80)[0], "≡ Read a  [○ waits for you]");
    assert!(
        raw_lines(&state, 80).contains(&"≡ Read b  [✓]".to_owned()),
        "{:?}",
        raw_lines(&state, 80)
    );
}

// Requirement tool-calls > Status of a run row: a tool call that ends from `pending` counts from its first update.
#[test]
fn a_run_row_with_a_call_that_ends_from_pending_counts_from_its_first_update() {
    let mut state = state_with(Detail::Quiet, |_| {});
    let base = Instant::now();
    send_at(
        &mut state,
        with_kind("a", "Read a", ToolKind::Read, ToolStatus::InProgress),
        base,
    );
    let complete = |id: &str| ToolCallUpdate {
        status: Field::Value(ToolStatus::Completed),
        ..tool(id)
    };
    send_at(&mut state, complete("a"), base + Duration::from_secs(1));
    send_at(
        &mut state,
        with_kind("b", "Read b", ToolKind::Read, ToolStatus::Pending),
        base + Duration::from_secs(1),
    );
    send_at(&mut state, complete("b"), base + Duration::from_secs(3));
    assert_eq!(raw_lines(&state, 80), ["Explored 2 files  [✓ 3.0s]"]);
}

// Requirement tool-calls > Status of a run row: an open row counts from its first start.
#[test]
fn a_run_row_in_progress_counts_from_the_first_update_of_a_call_that_ended_from_pending() {
    let mut state = state_with(Detail::Quiet, |_| {});
    let base = Instant::now();
    send_at(
        &mut state,
        with_kind("a", "Read a", ToolKind::Read, ToolStatus::Pending),
        base,
    );
    send_at(
        &mut state,
        ToolCallUpdate {
            status: Field::Value(ToolStatus::Completed),
            ..tool("a")
        },
        base + Duration::from_secs(3),
    );
    send_at(
        &mut state,
        with_kind("b", "Read b", ToolKind::Read, ToolStatus::InProgress),
        base + Duration::from_secs(3),
    );
    state.update_at(Event::Tick, base + Duration::from_secs(4));
    assert_eq!(
        raw_lines(&state, 80),
        ["Explored 2 files, 1 running  [● 4s]"]
    );
}

// Scenario: tool-calls > Duration format > Stopped tool call
#[test]
fn a_tool_call_that_lott_stopped_shows_no_duration() {
    let mut state = compact();
    running_state(&mut state);
    let base = Instant::now();
    send_at(
        &mut state,
        titled("t1", "Work", ToolStatus::InProgress),
        base,
    );
    end_turn(&mut state, lott_core::model::StopReason::EndTurn);
    state.update_at(Event::Tick, base + Duration::from_secs(10));
    assert_eq!(raw_lines(&state, 80)[0], "• Work  [◌]");
}

// Scenario: tool-calls > Duration format > Duration table
#[test]
fn a_run_row_of_a_replayed_open_tool_call_shows_no_duration() {
    let mut state = state_with(Detail::Quiet, |_| {});
    let base = Instant::now();
    state.update_at(
        session_event(SessionEvent::LoadStarted { id: "s1".into() }),
        base,
    );
    state.update_at(
        replayed(SessionUpdate::ToolCall(Box::new(with_kind(
            "t1",
            "Work",
            ToolKind::Read,
            ToolStatus::InProgress,
        )))),
        base,
    );
    state.update_at(Event::Tick, base + Duration::from_secs(3));
    assert_eq!(raw_lines(&state, 80), ["Explored 1 file, 1 running  [●]"]);
}

// Requirement tool-calls > Open and fold a tool row: `view.toggle_item` on a tool row shows its full detail.
#[test]
fn enter_on_a_tool_row_shows_and_folds_its_full_detail() {
    let mut state = compact();
    send(
        &mut state,
        ToolCallUpdate {
            locations: Field::Value(vec![lott_core::model::Location {
                path: "/work/a.rs".into(),
                line: None,
            }]),
            ..with_kind("a", "Run", ToolKind::Execute, ToolStatus::Completed)
        },
    );
    press(&mut state, "f3");
    assert!(!raw_lines(&state, 80).iter().any(|row| row.contains("a.rs")));
    press(&mut state, "enter");
    assert!(raw_lines(&state, 80).iter().any(|row| row.contains("a.rs")));
    press(&mut state, "enter");
    assert!(!raw_lines(&state, 80).iter().any(|row| row.contains("a.rs")));
}

// Scenario: transcript > Jumps in the viewer > Next tool row of an open run
#[test]
fn the_next_tool_key_moves_from_a_child_row_to_the_next_child_row() {
    let mut state = state_with(Detail::Quiet, |_| {});
    for id in ["a", "b", "c"] {
        read(&mut state, id, ToolStatus::Completed);
    }
    press(&mut state, "f3");
    press(&mut state, "enter");
    // The run row, then one stop for each child row.
    press(&mut state, "down");
    assert_eq!(state.viewer_cursor(), Some(0));
    press(&mut state, "]");
    assert_eq!(state.viewer_cursor(), Some(1));
    press(&mut state, "]");
    assert_eq!(state.viewer_cursor(), Some(2));
    press(&mut state, "[");
    assert_eq!(state.viewer_cursor(), Some(1));
}

// Scenario: transcript > Jumps in the viewer > Next tool call
#[test]
fn the_next_tool_key_moves_from_a_message_to_a_tool_row() {
    let mut state = compact();
    state.update(update(SessionUpdate::MessageChunk {
        kind: MessageKind::User,
        id: None,
        block: ContentBlock::Text("go".into()),
    }));
    agent_says(&mut state, "first");
    agent_says(&mut state, "second");
    send(&mut state, titled("t1", "Work", ToolStatus::Completed));
    press(&mut state, "f3");
    press(&mut state, "g");
    assert_eq!(state.viewer_cursor(), Some(0));
    press(&mut state, "]");
    assert_eq!(state.viewer_cursor(), Some(2));
}

// Requirement tool-calls > Name of a tool call: an `execute` tool call with no command has its title.
#[test]
fn an_execute_tool_call_with_a_location_and_no_command_is_named_by_its_title() {
    let mut state = compact();
    running_state(&mut state);
    send(
        &mut state,
        ToolCallUpdate {
            locations: Field::Value(vec![lott_core::model::Location {
                path: PathBuf::from("/work/src/lib.rs"),
                line: None,
            }]),
            ..with_kind("a", "Terminal", ToolKind::Execute, ToolStatus::InProgress)
        },
    );
    let session = state.visible().expect("the session");
    assert_eq!(
        session.act(lott_core::safety::DisplayOptions::unicode()),
        "Running Terminal"
    );
}

// ---- Quiet detail: the run row. ----

fn quiet() -> State {
    state_with(Detail::Quiet, |_| {})
}

fn quiet_with(edit: impl FnOnce(&mut Settings)) -> State {
    state_with(Detail::Quiet, edit)
}

/// Send a tool call of `kind` with the title `<Kind> <id>`.
fn kind_call(state: &mut State, id: &str, kind: ToolKind, status: ToolStatus) {
    let title = format!("{kind:?} {id}");
    send(state, with_kind(id, &title, kind, status));
}

fn thought(state: &mut State, text: &str) {
    state.update(update(SessionUpdate::MessageChunk {
        kind: MessageKind::Thought,
        id: None,
        block: ContentBlock::Text(text.into()),
    }));
}

/// The rows of the transcript that are not empty, as `raw_lines` gives them.
fn shown(state: &State, width: u16) -> Vec<String> {
    raw_lines(state, width)
        .into_iter()
        .filter(|line| !line.is_empty())
        .collect()
}

/// The text of the first run row, with no fact.
fn run_text(state: &State, width: u16) -> String {
    state
        .transcript_frame(width, 200)
        .rows
        .into_iter()
        .find(|row| row.run)
        .map(|row| row.plain_text())
        .expect("a run row")
}

/// The run rows of the transcript.
fn run_rows(state: &State) -> Vec<lott_core::transcript::TranscriptRow> {
    state
        .transcript_frame(80, 200)
        .rows
        .into_iter()
        .filter(|row| row.run)
        .collect()
}

/// The icon in the gutter of the first run row.
fn run_icon(state: &State) -> String {
    run_rows(state)
        .first()
        .and_then(|row| row.gutter.as_ref())
        .map(|gutter| gutter.text.clone())
        .expect("a run row with an icon")
}

/// Open the viewer on the last run row and press `Enter`.
fn open_run_in_viewer(state: &mut State) {
    press(state, "f3");
    press(state, "enter");
}

/// A completed `execute` tool call with a display terminal that wrote `lines`.
fn command_with_output(state: &mut State, id: &str, status: ToolStatus, lines: &[&str]) {
    let term = format!("term_{id}");
    send(
        state,
        ToolCallUpdate {
            kind: Field::Value(ToolKind::Execute),
            content: Field::Value(vec![ToolContent::Terminal(term.as_str().into())]),
            ..titled(id, &format!("Run {id}"), status)
        },
    );
    state.update(update(terminal(&term, |t| {
        t.command = Field::Value(format!("run {id}"));
        t.exit = exit(Some(0), None);
    })));
    let mut text = lines.join("\n");
    text.push('\n');
    state.update(update(output(&term, &text)));
}

// Scenario: tool-calls > Rows of a detail level > Level table
#[test]
fn each_detail_level_shows_the_rows_of_the_level_table() {
    let table = [
        (Detail::Quiet, vec!["Edited 1 file, explored 1 file  [✓]"]),
        (
            Detail::Compact,
            vec!["≡ Read a.rs  [✓]", "✎ Edit a.rs  [✓]"],
        ),
        (
            Detail::Full,
            // Full detail shows the raw input of the edit.
            vec![
                "≡ Read a.rs  [✓]",
                "✎ Edit a.rs  [✓]",
                "  Input",
                "  path: a.rs",
            ],
        ),
    ];
    for (detail, rows) in table {
        let mut state = state_with(detail, |_| {});
        send(
            &mut state,
            with_kind("r", "Read a.rs", ToolKind::Read, ToolStatus::Completed),
        );
        send(
            &mut state,
            ToolCallUpdate {
                raw_input: Field::Value(r#"{"path":"a.rs"}"#.into()),
                ..with_kind("e", "Edit a.rs", ToolKind::Edit, ToolStatus::Completed)
            },
        );
        assert_eq!(shown(&state, 80), rows, "{detail:?}");
    }
}

// Scenario: tool-calls > Rows of a detail level > Default rows
#[test]
fn the_default_settings_show_a_run_row_and_no_tool_row() {
    let mut state = State::new(Settings::default(), Vec::new());
    state.update(opened("s1"));
    send(
        &mut state,
        with_kind("e", "Edit a.rs", ToolKind::Edit, ToolStatus::Completed),
    );
    assert_eq!(shown(&state, 80), ["Edited 1 file  [✓]"]);
}

// Scenario: tool-calls > Run row > Tool calls of more kinds
#[test]
fn tool_calls_of_more_kinds_make_one_run_row() {
    let mut state = quiet();
    kind_call(&mut state, "e", ToolKind::Edit, ToolStatus::Completed);
    kind_call(&mut state, "x", ToolKind::Execute, ToolStatus::Completed);
    kind_call(&mut state, "r", ToolKind::Read, ToolStatus::Completed);
    kind_call(&mut state, "o", ToolKind::Other, ToolStatus::Completed);
    assert_eq!(
        shown(&state, 80),
        ["Edited 1 file, ran 1 command, used 1 tool, explored 1 file  [✓]"]
    );
}

// Scenario: tool-calls > Run row > One tool call alone
#[test]
fn one_tool_call_alone_is_a_run_row_between_two_messages() {
    let mut state = quiet();
    agent_says(&mut state, "before");
    kind_call(&mut state, "x", ToolKind::Execute, ToolStatus::Completed);
    agent_says(&mut state, "after");
    assert_eq!(shown(&state, 80), ["before", "Ran 1 command  [✓]", "after"]);
}

// Scenario: tool-calls > Run row > Hidden thought between two tool calls
#[test]
fn a_hidden_thought_does_not_end_a_run() {
    let mut state = quiet_with(|settings| settings.transcript.thoughts = Thoughts::Hidden);
    kind_call(&mut state, "a", ToolKind::Edit, ToolStatus::Completed);
    thought(&mut state, "plan");
    kind_call(&mut state, "b", ToolKind::Edit, ToolStatus::Completed);
    assert_eq!(shown(&state, 80), ["Edited 2 files  [✓]"]);
}

// Scenario: tool-calls > Run row > Shown thought between two tool calls
#[test]
fn a_shown_thought_ends_a_run() {
    let mut state = quiet_with(|settings| settings.transcript.thoughts = Thoughts::Folded);
    kind_call(&mut state, "a", ToolKind::Edit, ToolStatus::Completed);
    thought(&mut state, "plan");
    kind_call(&mut state, "b", ToolKind::Edit, ToolStatus::Completed);
    assert_eq!(
        shown(&state, 80),
        ["Edited 1 file  [✓]", "Thought · plan", "Edited 1 file  [✓]"]
    );
}

// Scenario: tool-calls > Run row > Message between two tool calls
#[test]
fn a_message_ends_a_run() {
    let mut state = quiet();
    kind_call(&mut state, "a", ToolKind::Read, ToolStatus::Completed);
    agent_says(&mut state, "between");
    kind_call(&mut state, "b", ToolKind::Read, ToolStatus::Completed);
    assert_eq!(
        shown(&state, 80),
        ["Explored 1 file  [✓]", "between", "Explored 1 file  [✓]"]
    );
}

// Scenario: tool-calls > Run row > Think tool call after an edit
#[test]
fn a_think_tool_call_after_an_edit_joins_its_run() {
    let mut state = quiet_with(|settings| settings.transcript.thoughts = Thoughts::Folded);
    kind_call(&mut state, "e", ToolKind::Edit, ToolStatus::Completed);
    send(
        &mut state,
        with_kind(
            "t",
            "Plan the steps",
            ToolKind::Think,
            ToolStatus::Completed,
        ),
    );
    assert_eq!(shown(&state, 80), ["Edited 1 file, used 1 tool  [✓]"]);
}

// Scenario: tool-calls > Run row > Think tool call with shown thoughts
#[test]
fn a_think_tool_call_with_shown_thoughts_is_a_run_row() {
    let mut state = quiet_with(|settings| settings.transcript.thoughts = Thoughts::Shown);
    send(
        &mut state,
        with_kind(
            "t",
            "Plan the steps",
            ToolKind::Think,
            ToolStatus::Completed,
        ),
    );
    let rows = shown(&state, 80);
    assert_eq!(rows, ["Used 1 tool  [✓]"]);
    assert!(rows.iter().all(|row| !row.contains("Plan the steps")));
}

// Scenario: tool-calls > Run row > Hidden think tool call between two edits
#[test]
fn a_hidden_think_tool_call_between_two_edits_is_in_the_run() {
    let mut state = quiet_with(|settings| settings.transcript.thoughts = Thoughts::Hidden);
    kind_call(&mut state, "a", ToolKind::Edit, ToolStatus::Completed);
    send(
        &mut state,
        with_kind(
            "t",
            "Plan the steps",
            ToolKind::Think,
            ToolStatus::Completed,
        ),
    );
    kind_call(&mut state, "b", ToolKind::Edit, ToolStatus::Completed);
    assert_eq!(shown(&state, 80), ["Edited 2 files, used 1 tool  [✓]"]);
    open_run_in_viewer(&mut state);
    assert_eq!(
        shown(&state, 80),
        [
            "Edited 2 files, used 1 tool  [✓]",
            "✎ Edit a  [✓]",
            "∴ Plan the steps  [✓]",
            "✎ Edit b  [✓]"
        ]
    );
}

// Scenario: tool-calls > Run row > One hidden think tool call
#[test]
fn one_hidden_think_tool_call_is_a_run_row() {
    let mut state = quiet_with(|settings| settings.transcript.thoughts = Thoughts::Hidden);
    agent_says(&mut state, "before");
    send(
        &mut state,
        with_kind(
            "t",
            "Plan the steps",
            ToolKind::Think,
            ToolStatus::Completed,
        ),
    );
    agent_says(&mut state, "after");
    assert_eq!(shown(&state, 80), ["before", "Used 1 tool  [✓]", "after"]);
}

// Scenario: tool-calls > Run row > Run row icon
#[test]
fn a_folded_run_row_has_the_folded_item_icon() {
    for (ascii, icon) in [(false, "▸"), (true, ">")] {
        let mut state = quiet_with(|settings| settings.ui.ascii = ascii);
        kind_call(&mut state, "e", ToolKind::Edit, ToolStatus::Completed);
        assert_eq!(run_icon(&state), icon);
        assert_eq!(run_text(&state, 80), "Edited 1 file");
    }
}

// Scenario: tool-calls > Words of a run row > Segment table
#[test]
fn each_segment_of_the_segment_table_has_its_words() {
    let table = [
        (
            ToolKind::Edit,
            ToolStatus::Completed,
            "Edited 1 file",
            "Edited 2 files",
        ),
        (
            ToolKind::Delete,
            ToolStatus::Completed,
            "Deleted 1 file",
            "Deleted 2 files",
        ),
        (
            ToolKind::Move,
            ToolStatus::Completed,
            "Moved 1 file",
            "Moved 2 files",
        ),
        (
            ToolKind::Execute,
            ToolStatus::Completed,
            "Ran 1 command",
            "Ran 2 commands",
        ),
        (
            ToolKind::Other,
            ToolStatus::Completed,
            "Used 1 tool",
            "Used 2 tools",
        ),
        (
            ToolKind::SwitchMode,
            ToolStatus::Completed,
            "Used 1 tool",
            "Used 2 tools",
        ),
        (
            ToolKind::Think,
            ToolStatus::Completed,
            "Used 1 tool",
            "Used 2 tools",
        ),
        (
            ToolKind::Unknown("_custom".into()),
            ToolStatus::Completed,
            "Used 1 tool",
            "Used 2 tools",
        ),
        (
            ToolKind::Read,
            ToolStatus::Completed,
            "Explored 1 file",
            "Explored 2 files",
        ),
        (
            ToolKind::Other,
            ToolStatus::InProgress,
            "Used 1 tool, 1 running",
            "Used 2 tools, 2 running",
        ),
        (
            ToolKind::Other,
            ToolStatus::Failed,
            "Used 1 tool, 1 failed",
            "Used 2 tools, 2 failed",
        ),
    ];
    for (kind, status, one, two) in table {
        let mut state = quiet();
        kind_call(&mut state, "a", kind.clone(), status);
        assert_eq!(run_text(&state, 80), one, "{kind:?} {status:?}");
        kind_call(&mut state, "b", kind.clone(), status);
        assert_eq!(run_text(&state, 80), two, "{kind:?} {status:?}");
    }
}

/// The tool calls of the scenario `All segments`.
fn all_segments(state: &mut State) {
    for id in ["e1", "e2"] {
        kind_call(state, id, ToolKind::Edit, ToolStatus::Completed);
    }
    kind_call(state, "x1", ToolKind::Execute, ToolStatus::Completed);
    kind_call(state, "x2", ToolKind::Execute, ToolStatus::Completed);
    kind_call(state, "x3", ToolKind::Execute, ToolStatus::Failed);
    for id in ["r1", "r2", "r3"] {
        kind_call(state, id, ToolKind::Read, ToolStatus::Completed);
    }
    kind_call(state, "r4", ToolKind::Read, ToolStatus::InProgress);
    kind_call(state, "s1", ToolKind::Search, ToolStatus::Completed);
}

// Scenario: tool-calls > Words of a run row > All segments
#[test]
fn a_run_row_shows_each_segment_in_the_order_of_the_table() {
    let mut state = quiet();
    all_segments(&mut state);
    assert_eq!(
        run_text(&state, 100),
        "Edited 2 files, ran 3 commands, explored 4 files, 1 search, 1 running, 1 failed"
    );
}

// Scenario: tool-calls > Words of a run row > Only reads and searches
#[test]
fn a_run_of_reads_and_a_search_has_the_explored_words() {
    let mut state = quiet();
    kind_call(&mut state, "a", ToolKind::Read, ToolStatus::Completed);
    kind_call(&mut state, "b", ToolKind::Read, ToolStatus::Completed);
    kind_call(&mut state, "c", ToolKind::Search, ToolStatus::Completed);
    assert_eq!(run_text(&state, 80), "Explored 2 files, 1 search");
}

// Scenario: tool-calls > Words of a run row > Read in progress
#[test]
fn a_read_in_progress_counts_and_its_name_does_not_show() {
    let mut state = quiet();
    kind_call(&mut state, "a", ToolKind::Read, ToolStatus::Completed);
    send(
        &mut state,
        ToolCallUpdate {
            locations: Field::Value(vec![lott_core::model::Location {
                path: PathBuf::from("/work/src/parser.rs"),
                line: None,
            }]),
            ..with_kind(
                "b",
                "Read /work/src/parser.rs",
                ToolKind::Read,
                ToolStatus::InProgress,
            )
        },
    );
    let rows = shown(&state, 80);
    assert_eq!(run_text(&state, 80), "Explored 2 files, 1 running");
    assert!(
        rows.iter().all(|row| !row.contains("parser.rs")),
        "{rows:?}"
    );
}

// Scenario: tool-calls > Words of a run row > Roles of the segments
#[test]
fn the_running_count_has_the_role_accent_and_the_failed_count_the_role_error() {
    let mut state = quiet();
    kind_call(&mut state, "a", ToolKind::Execute, ToolStatus::InProgress);
    kind_call(&mut state, "b", ToolKind::Execute, ToolStatus::Failed);
    let row = run_rows(&state).remove(0);
    assert_eq!(row.plain_text(), "Ran 2 commands, 1 running, 1 failed");
    let roles: Vec<(&str, SpanRole)> = row
        .spans
        .iter()
        .map(|span| (span.text.as_str(), span.style.role))
        .collect();
    assert_eq!(
        roles,
        [
            ("Ran 2 commands", SpanRole::ToolText),
            (", ", SpanRole::ToolText),
            ("1 running", SpanRole::Accent),
            (", ", SpanRole::ToolText),
            ("1 failed", SpanRole::Error),
        ]
    );
}

// Scenario: tool-calls > Words of a run row > Words at 40 columns
#[test]
fn words_that_do_not_fit_end_with_an_ellipsis_before_the_status() {
    let mut state = quiet();
    all_segments(&mut state);
    let row = run_rows_at(&state, 40).remove(0);
    assert!(row.plain_text().ends_with('…'), "{:?}", row.plain_text());
    let fact: String = row.fact.iter().map(|span| span.text.as_str()).collect();
    assert_eq!(fact, "●");
}

fn run_rows_at(state: &State, width: u16) -> Vec<lott_core::transcript::TranscriptRow> {
    state
        .transcript_frame(width, 10)
        .rows
        .into_iter()
        .filter(|row| row.run)
        .collect()
}

// Scenario: tool-calls > Status of a run row > Running run row
#[test]
fn a_running_run_row_shows_the_seconds_since_its_start() {
    let mut state = quiet();
    let base = Instant::now();
    send_at(
        &mut state,
        with_kind("x", "Run tests", ToolKind::Execute, ToolStatus::InProgress),
        base,
    );
    state.update_at(Event::Tick, base + Duration::from_secs(3));
    assert_eq!(shown(&state, 80), ["Ran 1 command, 1 running  [● 3s]"]);
}

// Scenario: tool-calls > Status of a run row > Completed run row
#[test]
fn a_completed_run_row_shows_the_time_from_the_first_start_to_the_last_end() {
    let mut state = quiet();
    let base = Instant::now();
    send_at(
        &mut state,
        with_kind("e", "Edit a", ToolKind::Edit, ToolStatus::InProgress),
        base,
    );
    send_at(
        &mut state,
        with_kind("x", "Run b", ToolKind::Execute, ToolStatus::InProgress),
        base + Duration::from_secs(1),
    );
    for (id, at) in [("e", 2000), ("x", 4300)] {
        send_at(
            &mut state,
            ToolCallUpdate {
                status: Field::Value(ToolStatus::Completed),
                ..tool(id)
            },
            base + Duration::from_millis(at),
        );
    }
    assert_eq!(
        shown(&state, 80),
        ["Edited 1 file, ran 1 command  [✓ 4.3s]"]
    );
}

// Scenario: tool-calls > Status of a run row > Failed tool call and no open one
#[test]
fn a_run_row_with_a_failed_tool_call_and_no_open_one_ends_with_the_failed_icon() {
    let mut state = quiet();
    kind_call(&mut state, "e", ToolKind::Edit, ToolStatus::Failed);
    kind_call(&mut state, "r", ToolKind::Read, ToolStatus::Completed);
    assert!(shown(&state, 80)[0].ends_with("[✗]"));
}

// Scenario: tool-calls > Status of a run row > Failed and open tool calls
#[test]
fn a_run_row_with_failed_and_open_tool_calls_has_the_running_icon_and_the_failed_count() {
    let mut state = quiet();
    kind_call(&mut state, "x", ToolKind::Execute, ToolStatus::Failed);
    kind_call(&mut state, "r", ToolKind::Read, ToolStatus::InProgress);
    assert_eq!(
        shown(&state, 80),
        ["Ran 1 command, explored 1 file, 1 running, 1 failed  [●]"]
    );
}

// Scenario: tool-calls > Folded run row > Edit and command
#[test]
fn a_folded_run_row_shows_no_diff_and_no_output() {
    let mut state = quiet();
    send(
        &mut state,
        ToolCallUpdate {
            kind: Field::Value(ToolKind::Edit),
            content: Field::Value(vec![diff("/work/a.rs", Some("one\n"), "two\n")]),
            ..titled("e", "Edit a.rs", ToolStatus::Completed)
        },
    );
    let eight: Vec<String> = (1..=8).map(|n| format!("out{n}")).collect();
    let eight: Vec<&str> = eight.iter().map(String::as_str).collect();
    command_with_output(&mut state, "x", ToolStatus::Completed, &eight);
    assert_eq!(shown(&state, 80), ["Edited 1 file, ran 1 command  [✓]"]);
}

// Scenario: tool-calls > Folded run row > Failed command
#[test]
fn a_folded_run_row_shows_no_output_of_a_failed_command() {
    let mut state = quiet();
    send(
        &mut state,
        ToolCallUpdate {
            kind: Field::Value(ToolKind::Execute),
            content: Field::Value(vec![text("error: 2 tests failed")]),
            ..titled("x", "Run tests", ToolStatus::Failed)
        },
    );
    assert_eq!(shown(&state, 80), ["Ran 1 command, 1 failed  [✗]"]);
}

// Scenario: tool-calls > Opened run row > Open a run row
#[test]
fn enter_on_a_run_row_opens_it_with_one_folded_child_row_for_each_tool_call() {
    let mut state = quiet();
    send(
        &mut state,
        with_kind("e", "Edit src/a.rs", ToolKind::Edit, ToolStatus::Completed),
    );
    send(
        &mut state,
        with_kind("r", "Read src/b.rs", ToolKind::Read, ToolStatus::Completed),
    );
    open_run_in_viewer(&mut state);
    assert_eq!(run_icon(&state), "▾");
    let rows = state.transcript_frame(80, 20).rows;
    let children: Vec<(Option<String>, String)> = rows[1..]
        .iter()
        .map(|row| {
            (
                row.gutter.as_ref().map(|g| g.text.clone()),
                row.plain_text(),
            )
        })
        .collect();
    assert_eq!(
        children,
        [
            (None, "✎ Edit src/a.rs".to_owned()),
            (None, "≡ Read src/b.rs".to_owned())
        ]
    );
}

// Scenario: tool-calls > Opened run row > Facts of a child row
#[test]
fn a_child_row_shows_the_facts_of_its_tool_call_and_no_diff() {
    let mut state = quiet();
    send(
        &mut state,
        ToolCallUpdate {
            kind: Field::Value(ToolKind::Edit),
            content: Field::Value(vec![diff("/work/src/lexer.rs", None, "a\nb\nc\n")]),
            ..titled("w", "Write src/lexer.rs", ToolStatus::Completed)
        },
    );
    open_run_in_viewer(&mut state);
    assert_eq!(
        shown(&state, 80),
        [
            "Edited 1 file  [✓]",
            "✎ Write src/lexer.rs · +3 −0 · new file  [✓]"
        ]
    );
}

// Scenario: tool-calls > Opened run row > Mode switch child row
#[test]
fn a_mode_switch_child_row_shows_the_two_modes() {
    let mut state = quiet();
    let options = |current: &str| {
        let value = |id: &str, name: &str| lott_core::model::SelectValue {
            id: id.into(),
            name: name.into(),
            description: None,
            group: None,
        };
        update(SessionUpdate::ConfigOptions(vec![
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
    send(
        &mut state,
        with_kind("m", "Switch", ToolKind::SwitchMode, ToolStatus::InProgress),
    );
    state.update(options("code"));
    send(
        &mut state,
        ToolCallUpdate {
            status: Field::Value(ToolStatus::Completed),
            ..tool("m")
        },
    );
    // The mode note follows the run row: the cursor goes up to the run row.
    press(&mut state, "f3");
    press(&mut state, "up");
    press(&mut state, "enter");
    assert_eq!(
        shown(&state, 80),
        [
            "Used 1 tool  [✓]",
            "◐ Plan → Code  [✓]",
            "Mode: Plan → Code"
        ]
    );
}

// Scenario: tool-calls > Opened run row > Think child row
#[test]
fn a_think_child_row_has_the_thought_icon() {
    let mut state = quiet();
    send(
        &mut state,
        with_kind(
            "t",
            "Plan the steps",
            ToolKind::Think,
            ToolStatus::Completed,
        ),
    );
    open_run_in_viewer(&mut state);
    assert_eq!(shown(&state, 80)[1], "∴ Plan the steps  [✓]");
}

/// The thirty output lines of a command.
fn thirty() -> Vec<String> {
    (1..=30).map(|n| format!("line {n}")).collect()
}

// Scenario: tool-calls > Detail of a child row > Show a child row
#[test]
fn enter_on_a_child_row_shows_the_full_detail_of_its_tool_call() {
    let mut state = quiet();
    let lines = thirty();
    let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
    command_with_output(&mut state, "x", ToolStatus::Completed, &lines);
    open_run_in_viewer(&mut state);
    press(&mut state, "down");
    press(&mut state, "enter");
    let rows = raw_lines(&state, 80);
    for line in &lines {
        // A body starts two columns right of the title: from column 6.
        assert!(rows.contains(&format!("  {line}")), "{line}: {rows:?}");
    }
}

// Scenario: tool-calls > Detail of a child row > Fold a child row
#[test]
fn enter_on_a_shown_child_row_folds_it_and_the_run_row_stays_open() {
    let mut state = quiet();
    command_with_output(&mut state, "x", ToolStatus::Completed, &["only"]);
    open_run_in_viewer(&mut state);
    press(&mut state, "down");
    press(&mut state, "enter");
    assert!(raw_lines(&state, 80).contains(&"  only".to_owned()));
    press(&mut state, "enter");
    assert_eq!(shown(&state, 80), ["Ran 1 command  [✓]", "▷ Run x  [✓]"]);
    assert_eq!(run_icon(&state), "▾");
}

// Scenario: tool-calls > Updates of a run row > Command that completes
#[test]
fn a_command_that_completes_changes_the_words_and_the_run_row_stays_folded() {
    let mut state = quiet();
    kind_call(&mut state, "x", ToolKind::Execute, ToolStatus::InProgress);
    assert_eq!(run_text(&state, 80), "Ran 1 command, 1 running");
    send(
        &mut state,
        ToolCallUpdate {
            status: Field::Value(ToolStatus::Completed),
            ..tool("x")
        },
    );
    assert_eq!(shown(&state, 80), ["Ran 1 command  [✓]"]);
    assert_eq!(run_icon(&state), "▸");
}

// Scenario: tool-calls > Updates of a run row > New tool call after a run row
#[test]
fn a_new_tool_call_after_a_run_row_joins_it() {
    let mut state = quiet();
    kind_call(&mut state, "a", ToolKind::Edit, ToolStatus::Completed);
    assert_eq!(shown(&state, 80), ["Edited 1 file  [✓]"]);
    kind_call(&mut state, "b", ToolKind::Edit, ToolStatus::Completed);
    assert_eq!(shown(&state, 80), ["Edited 2 files  [✓]"]);
}

// Scenario: tool-calls > Updates of a run row > New tool call in an opened run row
#[test]
fn a_new_tool_call_in_an_opened_run_row_adds_a_folded_child_row() {
    let mut state = quiet();
    kind_call(&mut state, "a", ToolKind::Edit, ToolStatus::Completed);
    open_run_in_viewer(&mut state);
    press(&mut state, "esc");
    send(
        &mut state,
        ToolCallUpdate {
            content: Field::Value(vec![text("read text")]),
            ..with_kind("b", "Read b", ToolKind::Read, ToolStatus::Completed)
        },
    );
    assert_eq!(run_icon(&state), "▾");
    assert_eq!(
        shown(&state, 80),
        [
            "Edited 1 file, explored 1 file  [✓]",
            "✎ Edit a  [✓]",
            "≡ Read b  [✓]"
        ]
    );
}

fn user_says(state: &mut State, text: &str) {
    state.update(update(SessionUpdate::MessageChunk {
        kind: MessageKind::User,
        id: None,
        block: ContentBlock::Text(text.into()),
    }));
}

/// The fact of the title rule of the viewer.
fn viewer_fact(state: &State) -> String {
    state.viewer_frame(80, 30).expect("the viewer").fact
}

// Scenario: tool-calls > Run rows in the viewer > Count of the items in quiet detail
#[test]
fn the_viewer_counts_a_folded_run_row_as_one_item() {
    let mut state = quiet();
    user_says(&mut state, "question");
    agent_says(&mut state, "first");
    kind_call(&mut state, "a", ToolKind::Read, ToolStatus::Completed);
    kind_call(&mut state, "b", ToolKind::Read, ToolStatus::Completed);
    kind_call(&mut state, "c", ToolKind::Edit, ToolStatus::Completed);
    agent_says(&mut state, "last");
    press(&mut state, "f3");
    press(&mut state, "up");
    assert_eq!(viewer_fact(&state), "item 3 of 4");
}

// Scenario: tool-calls > Run rows in the viewer > Child row state of a folded run
#[test]
fn a_shown_child_row_shows_again_after_its_run_row_folds_and_opens() {
    let mut state = quiet();
    command_with_output(&mut state, "x", ToolStatus::Completed, &["only"]);
    open_run_in_viewer(&mut state);
    press(&mut state, "down");
    press(&mut state, "enter");
    press(&mut state, "up");
    press(&mut state, "enter");
    assert_eq!(shown(&state, 80), ["Ran 1 command  [✓]"]);
    press(&mut state, "enter");
    assert!(raw_lines(&state, 80).contains(&"  only".to_owned()));
}

// Scenario: tool-calls > Run rows in the viewer > Search match in a folded run row
#[test]
fn a_search_match_in_a_folded_run_row_opens_the_run_row_and_the_child_row() {
    let mut state = quiet();
    agent_says(&mut state, "start");
    command_with_output(
        &mut state,
        "x",
        ToolStatus::Completed,
        &["bind: port in use"],
    );
    agent_says(&mut state, "end");
    press(&mut state, "f3");
    press(&mut state, "/");
    for key in "bind:".chars() {
        press(&mut state, &key.to_string());
    }
    press(&mut state, "enter");
    let frame = state.viewer_frame(80, 30).expect("the viewer");
    let run = frame
        .rows
        .iter()
        .find(|row| row.row.run)
        .expect("the run row");
    assert_eq!(run.row.gutter.as_ref().map(|g| g.text.as_str()), Some("▾"));
    let found = frame
        .rows
        .iter()
        .find(|row| row.row.plain_text().contains("bind: port in use"))
        .expect("the line of the match");
    assert!(found.highlights.iter().any(|light| light.current));
}

// Scenario: tool-calls > Actions on a folded run row > Stop from a folded run row
#[test]
fn x_on_a_folded_run_row_stops_its_open_tool_call() {
    let mut state = quiet();
    kind_call(&mut state, "r", ToolKind::Read, ToolStatus::Completed);
    send(
        &mut state,
        ToolCallUpdate {
            can_cancel: Field::Value(true),
            ..with_kind("x", "Run", ToolKind::Execute, ToolStatus::InProgress)
        },
    );
    assert_eq!(
        stop_in_viewer(&mut state),
        [lott_core::ModelCommand::CancelToolCall {
            session: "s1".into(),
            tool_call: "x".into(),
        }]
    );
}

// Scenario: tool-calls > Actions on a folded run row > Copy of a folded run row
#[test]
fn y_on_a_folded_run_row_copies_the_content_of_each_tool_call_in_order() {
    let mut state = quiet();
    for (id, content) in [("a", "one"), ("b", "two")] {
        send(
            &mut state,
            ToolCallUpdate {
                content: Field::Value(vec![text(content)]),
                ..with_kind(id, "Work", ToolKind::Other, ToolStatus::Completed)
            },
        );
    }
    press(&mut state, "f3");
    press(&mut state, "y");
    assert_eq!(state.take_copy().expect("a copy").text, "one\ntwo");
}

// Scenario: tool-calls > Actions on a folded run row > Media on a folded run row
#[test]
fn shift_o_on_a_folded_run_row_shows_no_media_here() {
    let mut state = quiet();
    send(
        &mut state,
        ToolCallUpdate {
            content: Field::Value(vec![ToolContent::Content(ContentBlock::Image {
                mime_type: "image/png".into(),
                size: 4,
                data: Some(std::sync::Arc::from(&b"\x89PNG"[..])),
            })]),
            ..with_kind("i", "Shot", ToolKind::Other, ToolStatus::Completed)
        },
    );
    press(&mut state, "f3");
    press(&mut state, "shift+o");
    assert_eq!(state.footer_message(), Some("No media here"));
}

// Scenario: tool-calls > Tool row that waits for the user > Waiting run row
#[test]
fn a_run_row_with_a_waiting_tool_call_has_the_bar_and_waits_for_you() {
    let mut state = quiet();
    kind_call(&mut state, "r", ToolKind::Read, ToolStatus::Completed);
    kind_call(&mut state, "x", ToolKind::Execute, ToolStatus::Pending);
    waiting(&mut state, "p1", "x");
    let row = run_rows(&state).remove(0);
    assert_eq!(row.bar.as_ref().map(|bar| bar.text.as_str()), Some("▌"));
    assert_eq!(
        row.bar.as_ref().map(|bar| bar.style.role),
        Some(SpanRole::Attention)
    );
    let fact: String = row.fact.iter().map(|span| span.text.as_str()).collect();
    assert_eq!(fact, "○ waits for you");
    assert!(
        row.plain_text().contains("1 running"),
        "{}",
        row.plain_text()
    );
}

// Scenario: tool-calls > Body of a tool row > Body of a child row
#[test]
fn the_body_of_a_shown_child_row_has_one_empty_row_above_and_below() {
    let mut state = quiet();
    send(
        &mut state,
        ToolCallUpdate {
            kind: Field::Value(ToolKind::Edit),
            content: Field::Value(vec![diff("/work/a.rs", Some("one\n"), "two\n")]),
            ..titled("e", "Edit a.rs", ToolStatus::Completed)
        },
    );
    agent_says(&mut state, "after");
    press(&mut state, "f3");
    press(&mut state, "up");
    press(&mut state, "enter");
    press(&mut state, "down");
    press(&mut state, "enter");
    let rows = raw_lines(&state, 80);
    let child = position(&rows, "✎ Edit a.rs · +1 −1  [✓]");
    let message = position(&rows, "after");
    assert_eq!(rows[child + 1], "", "{rows:?}");
    assert_eq!(rows[message - 1], "", "{rows:?}");
    let body = &rows[child + 2..message - 1];
    assert!(!body.is_empty(), "{rows:?}");
    for row in body {
        assert!(row.starts_with("  ") && !row.trim().is_empty(), "{rows:?}");
    }
}

// Requirement tool-calls > Run rows in the viewer: a search match in a hidden
// `think` tool call of a folded run row opens the run row and the child row.
#[test]
fn a_search_match_in_a_hidden_think_call_of_a_run_opens_its_child_row() {
    let mut state = quiet_with(|settings| settings.transcript.thoughts = Thoughts::Hidden);
    agent_says(&mut state, "start");
    send(
        &mut state,
        ToolCallUpdate {
            content: Field::Value(vec![text("Read the parser first")]),
            ..with_kind(
                "t",
                "Plan the steps",
                ToolKind::Think,
                ToolStatus::Completed,
            )
        },
    );
    agent_says(&mut state, "end");
    press(&mut state, "f3");
    press(&mut state, "/");
    for key in "parser first".chars() {
        let name = if key == ' ' {
            "space".to_owned()
        } else {
            key.to_string()
        };
        press(&mut state, &name);
    }
    press(&mut state, "enter");
    let frame = state.viewer_frame(80, 30).expect("the viewer");
    let texts: Vec<String> = frame.rows.iter().map(|row| row.row.plain_text()).collect();
    assert!(texts.contains(&"∴ Plan the steps".to_owned()), "{texts:?}");
    let found = frame
        .rows
        .iter()
        .find(|row| row.row.plain_text().contains("Read the parser first"))
        .expect("the line of the match");
    assert!(found.highlights.iter().any(|light| light.current));
}

/// Announce the child session `id` of `s1`.
fn child(state: &mut State, id: &str) {
    state.update(update(SessionUpdate::Subagent(Box::new(
        lott_core::model::SubagentUpdate {
            session: id.into(),
            title: Field::Value(format!("Child {id}")),
            ..Default::default()
        },
    ))));
}

// Requirement tool-calls > Actions on a folded run row: `view.open_subagent`
// acts for the open tool calls first.
#[test]
fn o_on_a_folded_run_row_opens_the_child_of_the_open_tool_call() {
    let mut state = quiet();
    child(&mut state, "c1");
    child(&mut state, "c2");
    for (id, session, status) in [
        ("done", "c1", ToolStatus::Completed),
        ("open", "c2", ToolStatus::InProgress),
    ] {
        send(
            &mut state,
            ToolCallUpdate {
                content: Field::Value(vec![ToolContent::Session(session.into())]),
                ..with_kind(id, "Task", ToolKind::Other, status)
            },
        );
    }
    press(&mut state, "f3");
    press(&mut state, "o");
    assert!(state.child_view_open());
    assert_eq!(state.on_screen().expect("the child view").id.0, "c2");
}

// Requirement tool-calls > Actions on a folded run row: `view.cancel_item`
// acts for the open tool calls first. A stopped tool call is not open.
#[test]
fn x_on_a_folded_run_row_stops_the_open_tool_call_before_a_stopped_one() {
    let mut state = quiet();
    // A replayed open tool call is stopped when the load ends.
    state.update(session_event(SessionEvent::LoadStarted { id: "s1".into() }));
    state.update(replayed(SessionUpdate::ToolCall(Box::new(
        ToolCallUpdate {
            can_cancel: Field::Value(true),
            ..with_kind("old", "Work", ToolKind::Other, ToolStatus::InProgress)
        },
    ))));
    state.update(replayed(SessionUpdate::StaleToolCalls));
    state.update(session_event(SessionEvent::Loaded { id: "s1".into() }));
    send(
        &mut state,
        ToolCallUpdate {
            can_cancel: Field::Value(true),
            ..with_kind("new", "Work", ToolKind::Other, ToolStatus::InProgress)
        },
    );
    assert_eq!(shown(&state, 80), ["Used 2 tools, 1 running  [●]"]);
    assert_eq!(
        stop_in_viewer(&mut state),
        [lott_core::ModelCommand::CancelToolCall {
            session: "s1".into(),
            tool_call: "new".into(),
        }]
    );
}
