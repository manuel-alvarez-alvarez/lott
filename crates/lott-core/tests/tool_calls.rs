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

/// Send a tool call. The run row of a folded run shows no tool row.
fn send_folded(state: &mut State, call: ToolCallUpdate) {
    state.update(update(SessionUpdate::ToolCall(Box::new(call))));
}

fn send_folded_at(state: &mut State, call: ToolCallUpdate, at: Instant) {
    state.update_at(update(SessionUpdate::ToolCall(Box::new(call))), at);
}

/// Open the last run of the transcript in the viewer, when it is folded. The
/// cursor goes to the run row, `Enter` opens the run and the viewer closes.
fn open_last_run(state: &mut State) {
    let frame = state.transcript_frame(80, 200);
    let Some(run) = frame.rows.iter().rev().find(|row| row.run) else {
        return;
    };
    let folded = run
        .gutter
        .as_ref()
        .is_some_and(|gutter| ["⊞", "#"].contains(&gutter.text.as_str()));
    let Some(target) = run.item.filter(|_| folded) else {
        return;
    };
    press(state, "f3");
    for _ in 0..200 {
        if state.viewer_cursor() == Some(target) {
            break;
        }
        press(state, "up");
    }
    press(state, "enter");
    press(state, "esc");
}

/// Send a tool call and open its run, so that the tool row shows.
fn send(state: &mut State, call: ToolCallUpdate) {
    send_folded(state, call);
    open_last_run(state);
}

fn send_at(state: &mut State, call: ToolCallUpdate, at: Instant) {
    send_folded_at(state, call, at);
    open_last_run(state);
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

/// The rows of the transcript, with no run row and no hairline: the tool row of
/// an opened run starts with its icon, and its detail starts with two spaces.
fn lines(state: &State, width: u16) -> Vec<String> {
    let mut last_item = None;
    let mut out = Vec::new();
    for (row, line) in state
        .transcript_frame(width, 200)
        .rows
        .into_iter()
        .zip(raw_lines(state, width))
    {
        if row.run {
            last_item = None;
            continue;
        }
        match line.strip_prefix("│ ").or_else(|| line.strip_prefix("| ")) {
            Some(rest) if row.item == last_item && row.item.is_some() => {
                out.push(format!("  {rest}"))
            }
            Some(rest) => {
                last_item = row.item;
                out.push(rest.to_owned())
            }
            None => {
                last_item = row.item;
                out.push(line)
            }
        }
    }
    out
}

/// The frame of the transcript with no run row and no hairline: the row of the
/// first tool call comes first, as it does in an opened run.
fn frame_of(state: &State, width: u16, height: u16) -> lott_core::transcript::TranscriptFrame {
    let mut frame = state.transcript_frame(width, height);
    frame.rows.retain(|row| !row.run);
    for row in &mut frame.rows {
        if row
            .spans
            .first()
            .is_some_and(|span| ["│", "|"].contains(&span.text.as_str()))
        {
            row.spans.drain(..2);
        }
    }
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
            match fact.is_empty() {
                true => row.plain_text(),
                false => format!("{}  [{fact}]", row.plain_text()),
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
    // The text leaves room for the status icon: 35 columns less 3.
    assert_eq!(rows[0].chars().count(), 30 + "  [✓]".chars().count());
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
    let kinds = [
        (ToolKind::Read, "≡"),
        (ToolKind::Search, "⌕"),
        (ToolKind::Edit, "✎"),
        (ToolKind::Delete, "⌫"),
        (ToolKind::Move, "⇄"),
        (ToolKind::Execute, "▷"),
        (ToolKind::Think, "•"),
        (ToolKind::Fetch, "⇣"),
        (ToolKind::SwitchMode, "•"),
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
fn a_think_tool_call_is_a_row_with_hidden_thoughts() {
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
    assert_eq!(lines(&state, 80), ["• Plan the steps  [✓]"]);
}

// Scenario: tool-calls > Compact detail > Completed read
#[test]
fn compact_detail_shows_the_run_row_and_no_content_of_a_completed_tool_call() {
    let mut state = compact();
    send_folded(
        &mut state,
        ToolCallUpdate {
            content: Field::Value(vec![text("page body")]),
            kind: Field::Value(ToolKind::Fetch),
            ..titled("t1", "Fetch", ToolStatus::Completed)
        },
    );
    assert_eq!(raw_lines(&state, 80), ["fetched Fetch  [✓]"]);
}

// Scenario: tool-calls > Compact detail > Folded diff
#[test]
fn a_folded_run_shows_the_diff_counts_and_no_line_of_the_diff() {
    let mut state = compact();
    send_folded(
        &mut state,
        ToolCallUpdate {
            content: Field::Value(vec![diff("/work/a.txt", None, &numbered("n", 5))]),
            kind: Field::Value(ToolKind::Edit),
            ..titled("t1", "Write", ToolStatus::Completed)
        },
    );
    assert_eq!(raw_lines(&state, 80), ["edited a.txt +5 −0  [✓]"]);
}

// Scenario: tool-calls > Diff in compact detail > Diff longer than the limit
#[test]
fn a_long_diff_in_compact_detail_shows_the_limit_and_the_rest_count() {
    let mut state = state_with(Detail::Compact, |s| s.transcript.diff_lines = 40);
    send(
        &mut state,
        ToolCallUpdate {
            content: Field::Value(vec![diff("/work/a.txt", None, &numbered("n", 100))]),
            ..titled("t1", "Write", ToolStatus::Completed)
        },
    );
    let rows = trimmed(&state);
    assert_eq!(rows[1], "a.txt (new file)");
    assert_eq!(rows[2], "1 + n1");
    assert_eq!(rows[41], "40 + n40");
    assert_eq!(rows[42], "… +60 lines");
    assert_eq!(rows.len(), 43);
}

// Scenario: tool-calls > Diff in compact detail > Diff of a pending tool call
#[test]
fn a_diff_of_a_pending_tool_call_shows_under_the_row() {
    let mut state = compact();
    send(
        &mut state,
        ToolCallUpdate {
            content: Field::Value(vec![diff("/work/a.txt", None, &numbered("n", 5))]),
            ..titled("t1", "Write", ToolStatus::Pending)
        },
    );
    let rows = trimmed(&state);
    assert_eq!(rows.len(), 7, "{rows:?}");
    assert_eq!(rows[6], "5 + n5");
}

// Scenario: tool-calls > Failed tool call in compact detail > Long error text
#[test]
fn a_long_error_text_shows_the_limit_and_the_rest_count() {
    let mut state = state_with(Detail::Compact, |s| s.transcript.tool_output_lines = 5);
    send(
        &mut state,
        ToolCallUpdate {
            content: Field::Value(vec![text(&numbered("e", 12))]),
            ..titled("t1", "Run", ToolStatus::Failed)
        },
    );
    assert_eq!(
        trimmed(&state)[1..],
        ["e1", "e2", "e3", "e4", "e5", "… +7 lines"]
    );
}

// Scenario: tool-calls > Failed tool call in compact detail > Failed command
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
    assert_eq!(
        rows[1..],
        ["… +25 lines", "l26", "l27", "l28", "l29", "l30"]
    );
}

// Scenario: tool-calls > Failed tool call in compact detail > Short error text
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

// Requirement tool-calls > Failed tool call in compact detail: a block that is not text.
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
    assert_eq!(trimmed(&state)[1..], ["[Image: image/png, 2.0 KiB]"]);
}

// Scenario: tool-calls > Running terminal in compact detail > Command that prints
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
    assert_eq!(trimmed(&state)[1..], ["l16", "l17", "l18", "l19", "l20"]);
}

// Scenario: tool-calls > Running terminal in compact detail > Command that ends well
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
    state.update(update(output("term1", "a\nb\nc\nd\ne\n")));
    state.update(update(terminal("term1", |t| t.exit = exit(Some(0), None))));
    send(
        &mut state,
        ToolCallUpdate {
            status: Field::Value(ToolStatus::Completed),
            ..tool("t1")
        },
    );
    assert_eq!(lines(&state, 80), ["• Run  [✓]"]);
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
    assert_eq!(
        raw[1..],
        ["  Input", "  {", "    \"path\": \"a.txt\"", "  }"]
    );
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
    send_folded(
        state,
        with_kind(id, &format!("Read {id}"), ToolKind::Read, status),
    );
}

fn search(state: &mut State, id: &str, status: ToolStatus) {
    send_folded(
        state,
        with_kind(id, &format!("Search {id}"), ToolKind::Search, status),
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
fn an_image_block_shows_its_display_line() {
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
    assert_eq!(trimmed(&state)[1], "[Image: image/png, 2.0 KiB]");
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
    let mut state = compact();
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
    let mut state = compact();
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
    let mut state = compact();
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
    let mut state = compact();
    one_diff(
        &mut state,
        diff("/work/a.txt", Some("a\r\nb\r\n"), "a\nb\n"),
    );
    assert_eq!(under(&state), ["a.txt", "No change"]);
}

// Scenario: tool-calls > Colours of a diff > Changed word
#[test]
fn a_changed_word_has_the_word_background_roles() {
    let mut state = compact();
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
    let mut state = state_with(Detail::Compact, |s| s.ui.colors = Colors::None);
    one_diff(&mut state, diff("/work/a.txt", Some("a"), "b"));
    let rows = under(&state);
    assert!(rows.iter().any(|row| row.ends_with("- a")), "{rows:?}");
    assert!(rows.iter().any(|row| row.ends_with("+ b")), "{rows:?}");
}

// Scenario: tool-calls > Syntax colour of a diff > Rust file
#[test]
fn a_rust_diff_line_has_different_colours_for_keyword_and_string() {
    let mut state = compact();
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
    let mut state = compact();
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
    let mut state = compact();
    one_diff(&mut state, diff("/work/src/a.rs", Some("a"), "b"));
    assert_eq!(under(&state)[0], "src/a.rs");
}

// Scenario: tool-calls > Header of a diff > Path outside the session directory
#[test]
fn a_path_outside_the_session_directory_shows_in_full() {
    let mut state = compact();
    one_diff(&mut state, diff("/etc/hosts", Some("a"), "b"));
    assert_eq!(under(&state)[0], "/etc/hosts");
}

// Scenario: tool-calls > Header of a diff > New file
#[test]
fn a_new_file_has_the_new_file_header_and_numbered_added_lines() {
    let mut state = compact();
    one_diff(&mut state, diff("/work/notes.txt", None, "a\nb"));
    assert_eq!(under(&state), ["notes.txt (new file)", "1 + a", "2 + b"]);
}

// Scenario: tool-calls > Diff with no change > Equal texts
#[test]
fn equal_texts_show_the_header_and_no_change() {
    let mut state = compact();
    one_diff(&mut state, diff("/work/a.rs", Some("same"), "same"));
    assert_eq!(under(&state), ["a.rs", "No change"]);
}

// Requirement tool-calls > Diff with no change: a v2 diff with no change entry and no patch.
#[test]
fn a_v2_diff_with_no_change_entry_and_no_patch_shows_only_no_change() {
    let mut state = compact();
    one_diff(&mut state, ToolContent::Patch(PatchDiff::default()));
    assert_eq!(under(&state), ["No change"]);
}

// Scenario: tool-calls > Diff that is too large > Two large texts
#[test]
fn two_large_texts_show_no_diff_and_no_counts() {
    let mut state = compact();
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
        let mut state = compact();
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
    let mut state = compact();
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
    let mut state = compact();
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
    let mut state = compact();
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
    let mut state = compact();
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
    let mut state = compact();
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
    send_folded(
        &mut state,
        ToolCallUpdate {
            content: Field::Value(vec![ToolContent::Session("child".into())]),
            ..titled("t1", "Task", ToolStatus::InProgress)
        },
    );
    assert_eq!(
        &raw_lines(&state, 80)[1..],
        ["uses Task  [●]", "  → Subagent Review the tests"]
    );
}

// Scenario: tool-calls > Session content > Child session with no title
#[test]
fn a_child_session_with_no_title_shows_only_subagent() {
    let mut state = compact();
    send_folded(
        &mut state,
        ToolCallUpdate {
            content: Field::Value(vec![ToolContent::Session("child".into())]),
            ..titled("t1", "Task", ToolStatus::InProgress)
        },
    );
    assert_eq!(raw_lines(&state, 80)[1], "  → Subagent");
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
    assert_eq!(under(&state), ["Permission: Yes, and don't ask again"]);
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
    assert_eq!(under(&state), ["Permission: cancelled"]);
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
    open_last_run(&mut state);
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
    open_last_run(&mut state);
    assert_eq!(lines(&state, 80), ["• Work  [✓]"]);
}

/// A state with motion. Its clock starts at `base`.
fn moving_state(base: Instant) -> State {
    let mut settings = Settings::default();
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
    open_last_run(&mut state);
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

// Requirement tool-calls > Failed tool call in compact detail: Markdown text within the limit.
#[test]
fn a_long_markdown_error_text_is_cut_at_the_limit() {
    let mut state = state_with(Detail::Compact, |s| s.transcript.tool_output_lines = 3);
    let list: Vec<String> = (1..=10).map(|n| format!("**item{n}**")).collect();
    send(
        &mut state,
        ToolCallUpdate {
            content: Field::Value(vec![text(&list.join("\n"))]),
            ..titled("t1", "Run", ToolStatus::Failed)
        },
    );
    let rows = trimmed(&state);
    assert_eq!(rows.len(), 1 + 3 + 1);
    assert_eq!(rows[4], "… +7 lines");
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

// Requirement tool-calls > Failed tool call in compact detail: an empty source line keeps its row.
#[test]
fn an_empty_line_of_a_failed_text_keeps_its_row_and_counts() {
    let mut state = state_with(Detail::Compact, |s| s.transcript.tool_output_lines = 3);
    send(
        &mut state,
        ToolCallUpdate {
            content: Field::Value(vec![text("e1\n\ne3\ne4")]),
            ..titled("t1", "Run", ToolStatus::Failed)
        },
    );
    assert_eq!(trimmed(&state)[1..], ["e1", "", "e3", "… +1 lines"]);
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

// ---- Runs of tool calls ----

fn agent_says(state: &mut State, text: &str) {
    state.update(update(SessionUpdate::MessageChunk {
        kind: MessageKind::Agent,
        id: None,
        block: ContentBlock::Text(text.into()),
    }));
}

fn thinks(state: &mut State, text: &str) {
    state.update(update(SessionUpdate::MessageChunk {
        kind: MessageKind::Thought,
        id: None,
        block: ContentBlock::Text(text.into()),
    }));
}

// Scenario: tool-calls > Failed tool call in compact detail > Long error text
#[test]
fn a_folded_run_shows_the_error_text_in_column_six_with_the_rest_count() {
    let mut state = state_with(Detail::Compact, |s| s.transcript.tool_output_lines = 5);
    send_folded(
        &mut state,
        ToolCallUpdate {
            content: Field::Value(vec![text(&numbered("e", 12))]),
            ..titled("t1", "Run", ToolStatus::Failed)
        },
    );
    assert_eq!(
        raw_lines(&state, 80),
        [
            "used Run  [✗]",
            "  e1",
            "  e2",
            "  e3",
            "  e4",
            "  e5",
            "  … +7 lines"
        ]
    );
}

// Scenario: tool-calls > Failed tool call in compact detail > Failed command
#[test]
fn a_folded_run_shows_the_end_of_the_output_of_a_failed_command() {
    let mut state = state_with(Detail::Compact, |s| s.transcript.tool_output_lines = 5);
    send_folded(
        &mut state,
        ToolCallUpdate {
            content: Field::Value(vec![ToolContent::Terminal("term1".into())]),
            ..titled("t1", "Run", ToolStatus::Failed)
        },
    );
    state.update(update(terminal("term1", |t| t.exit = exit(Some(1), None))));
    state.update(update(output("term1", &(numbered("l", 30) + "\n"))));
    let rows = raw_lines(&state, 80);
    assert_eq!(rows[0], "used Run  [✗]");
    assert_eq!(
        &rows[1..],
        ["  … +25 lines", "  l26", "  l27", "  l28", "  l29", "  l30"]
    );
}

// Scenario: tool-calls > Failed tool call in compact detail > Short error text
#[test]
fn a_short_error_text_shows_under_the_run_row_with_no_count() {
    let mut state = compact();
    send_folded(
        &mut state,
        ToolCallUpdate {
            content: Field::Value(vec![text("Permission denied: rm")]),
            ..titled("t1", "Run", ToolStatus::Failed)
        },
    );
    assert_eq!(
        raw_lines(&state, 80),
        ["used Run  [✗]", "  Permission denied: rm"]
    );
}

// Scenario: tool-calls > Running terminal in compact detail > Command that prints
#[test]
fn a_folded_run_shows_the_last_lines_of_a_terminal_that_runs() {
    let mut state = state_with(Detail::Compact, |s| s.transcript.tool_output_lines = 5);
    send_folded(
        &mut state,
        ToolCallUpdate {
            content: Field::Value(vec![ToolContent::Terminal("term1".into())]),
            ..titled("t1", "Run", ToolStatus::InProgress)
        },
    );
    state.update(update(terminal("term1", |_| {})));
    state.update(update(output("term1", &(numbered("l", 20) + "\n"))));
    let rows = raw_lines(&state, 80);
    assert_eq!(rows[0], "uses Run  [●]");
    assert_eq!(&rows[1..], ["  l16", "  l17", "  l18", "  l19", "  l20"]);
}

// Scenario: tool-calls > Running terminal in compact detail > Command that ends well
#[test]
fn a_folded_run_shows_no_output_of_a_terminal_that_ended_well() {
    let mut state = compact();
    send_folded(
        &mut state,
        ToolCallUpdate {
            content: Field::Value(vec![ToolContent::Terminal("term1".into())]),
            ..titled("t1", "Run", ToolStatus::InProgress)
        },
    );
    state.update(update(terminal("term1", |_| {})));
    state.update(update(output("term1", &(numbered("l", 5) + "\n"))));
    state.update(update(terminal("term1", |t| t.exit = exit(Some(0), None))));
    send_folded(
        &mut state,
        ToolCallUpdate {
            status: Field::Value(ToolStatus::Completed),
            ..tool("t1")
        },
    );
    assert_eq!(raw_lines(&state, 80), ["used Run  [✓]"]);
}

// Scenario: tool-calls > Groups of tool calls > Reads and a search
#[test]
fn reads_and_a_search_next_to_each_other_show_as_one_run_row() {
    let mut state = compact();
    for id in ["a", "b", "c"] {
        read(&mut state, id, ToolStatus::Completed);
    }
    search(&mut state, "d", ToolStatus::Completed);
    assert_eq!(raw_lines(&state, 80), ["explored 4 files  [✓]"]);
}

// Scenario: tool-calls > Groups of tool calls > Only reads
#[test]
fn two_reads_show_as_one_run_row() {
    let mut state = compact();
    read(&mut state, "a", ToolStatus::Completed);
    read(&mut state, "b", ToolStatus::Completed);
    assert_eq!(raw_lines(&state, 80), ["explored 2 files  [✓]"]);
}

// Scenario: tool-calls > Groups of tool calls > One read alone
#[test]
fn one_read_between_messages_is_a_run_row() {
    let mut state = compact();
    agent_says(&mut state, "before");
    send_folded(
        &mut state,
        with_kind("t1", "Read a.txt", ToolKind::Read, ToolStatus::Completed),
    );
    agent_says(&mut state, "after");
    let rows = raw_lines(&state, 80);
    assert!(
        rows.contains(&"explored 1 file  [✓]".to_owned()),
        "{rows:?}"
    );
    assert!(
        !rows.iter().any(|row| row.contains("Read a.txt")),
        "{rows:?}"
    );
}

// Scenario: tool-calls > Groups of tool calls > Hidden thought between two reads
#[test]
fn a_hidden_thought_does_not_separate_two_reads() {
    let mut state = state_with(Detail::Compact, |s| {
        s.transcript.thoughts = Thoughts::Hidden
    });
    read(&mut state, "a", ToolStatus::Completed);
    thinks(&mut state, "hmm");
    read(&mut state, "b", ToolStatus::Completed);
    assert_eq!(raw_lines(&state, 80), ["explored 2 files  [✓]"]);
}

// Scenario: tool-calls > Groups of tool calls > Run of four kinds
#[test]
fn a_run_of_four_kinds_shows_one_phrase_for_each_kind() {
    let mut state = compact();
    read(&mut state, "a", ToolStatus::Completed);
    search(&mut state, "b", ToolStatus::Completed);
    send_folded(
        &mut state,
        ToolCallUpdate {
            content: Field::Value(vec![diff("/work/src/parser.rs", Some("a"), "b")]),
            ..with_kind("c", "Edit", ToolKind::Edit, ToolStatus::Completed)
        },
    );
    send_folded(
        &mut state,
        ToolCallUpdate {
            content: Field::Value(vec![ToolContent::Terminal("term1".into())]),
            ..with_kind("d", "Run", ToolKind::Execute, ToolStatus::Completed)
        },
    );
    state.update(update(terminal("term1", |t| {
        t.command = Field::Value("cargo test".into());
        t.exit = exit(Some(0), None);
    })));
    assert_eq!(
        raw_lines(&state, 80),
        ["explored 2 files · edited parser.rs +1 −1 · ran cargo test  [✓]"]
    );
}

// Scenario: tool-calls > Tool calls that are not in a group > Failed read between reads
#[test]
fn a_failed_read_between_reads_stays_in_the_run() {
    let mut state = compact();
    read(&mut state, "a", ToolStatus::Completed);
    read(&mut state, "b", ToolStatus::Completed);
    send_folded(
        &mut state,
        with_kind("c", "Read b.txt", ToolKind::Read, ToolStatus::Failed),
    );
    read(&mut state, "d", ToolStatus::Completed);
    read(&mut state, "e", ToolStatus::Completed);
    assert_eq!(raw_lines(&state, 80), ["explored 5 files  [✗]"]);
}

// Scenario: tool-calls > Tool calls that are not in a group > Full detail
#[test]
fn full_detail_shows_the_run_row_and_each_tool_call_under_it() {
    let mut state = full();
    for id in ["a", "b", "c"] {
        read(&mut state, id, ToolStatus::Completed);
    }
    assert_eq!(
        raw_lines(&state, 80),
        [
            "explored 3 files  [✓]",
            "│ ≡ Read a  [✓]",
            "│ ≡ Read b  [✓]",
            "│ ≡ Read c  [✓]"
        ]
    );
}

// Scenario: tool-calls > Tool calls that are not in a group > Shown thought between two reads
#[test]
fn a_shown_thought_between_two_reads_makes_two_runs() {
    let mut state = state_with(Detail::Compact, |s| s.transcript.thoughts = Thoughts::Shown);
    read(&mut state, "a", ToolStatus::Completed);
    thinks(&mut state, "hmm");
    read(&mut state, "b", ToolStatus::Completed);
    let rows = raw_lines(&state, 80);
    let runs: Vec<&String> = rows.iter().filter(|row| row.contains("explored")).collect();
    assert_eq!(runs, ["explored 1 file  [✓]", "explored 1 file  [✓]"]);
    let thought = rows
        .iter()
        .position(|row| row.contains("hmm"))
        .expect("the thought");
    let first = rows
        .iter()
        .position(|row| row.contains("explored"))
        .unwrap();
    let last = rows
        .iter()
        .rposition(|row| row.contains("explored"))
        .unwrap();
    assert!(first < thought && thought < last, "{rows:?}");
}

// Scenario: tool-calls > Updates of a group > Read that completes
#[test]
fn a_read_that_completes_changes_the_words_of_its_run_row() {
    let mut state = compact();
    read(&mut state, "a", ToolStatus::Completed);
    read(&mut state, "b", ToolStatus::Completed);
    read(&mut state, "c", ToolStatus::InProgress);
    assert_eq!(raw_lines(&state, 80), ["explores 3 files  [●]"]);
    send_folded(
        &mut state,
        ToolCallUpdate {
            status: Field::Value(ToolStatus::Completed),
            ..tool("c")
        },
    );
    assert_eq!(raw_lines(&state, 80), ["explored 3 files  [✓]"]);
}

// Scenario: tool-calls > Updates of a group > New content for a read of a group
#[test]
fn new_content_for_a_read_of_a_run_does_not_open_the_run() {
    let mut state = compact();
    read(&mut state, "a", ToolStatus::Completed);
    read(&mut state, "b", ToolStatus::Completed);
    send_folded(&mut state, content("a", vec![text("new body")]));
    assert_eq!(raw_lines(&state, 80), ["explored 2 files  [✓]"]);
}

// Requirement tool-calls > Updates of a group: a new tool call joins the run.
#[test]
fn a_new_tool_call_directly_after_a_run_joins_it() {
    let mut state = compact();
    read(&mut state, "a", ToolStatus::Completed);
    read(&mut state, "b", ToolStatus::Completed);
    read(&mut state, "c", ToolStatus::Completed);
    assert_eq!(raw_lines(&state, 80), ["explored 3 files  [✓]"]);
}

// Scenario: tool-calls > Words of a run row > Phrase table
#[test]
fn each_kind_has_its_phrase_in_the_run_row() {
    let call =
        |id: &str, title: &str, kind: ToolKind| with_kind(id, title, kind, ToolStatus::Completed);
    let edit = |id: &str, path: &str, old: &str, new: &str| ToolCallUpdate {
        content: Field::Value(vec![diff(path, Some(old), new)]),
        ..call(id, "Edit", ToolKind::Edit)
    };
    let table: Vec<(Vec<ToolCallUpdate>, &str)> = vec![
        (vec![call("a", "Read a", ToolKind::Read)], "explored 1 file"),
        (
            vec![
                call("a", "Read a", ToolKind::Read),
                call("b", "Read b", ToolKind::Read),
                call("c", "Search", ToolKind::Search),
            ],
            "explored 3 files",
        ),
        (
            vec![edit("a", "/work/src/parser.rs", "x", "y")],
            "edited parser.rs +1 −1",
        ),
        (
            vec![
                edit("a", "/work/a.rs", "1\n2\n3", "1\nx\ny\nz\nw"),
                edit("b", "/work/b.rs", "q", "q\nr"),
            ],
            "edited 2 files +5 −2",
        ),
        (
            vec![ToolCallUpdate {
                locations: Field::Value(vec![lott_core::model::Location {
                    path: PathBuf::from("/work/old.rs"),
                    line: None,
                }]),
                ..call("a", "Delete", ToolKind::Delete)
            }],
            "deleted old.rs",
        ),
        (
            vec![ToolCallUpdate {
                locations: Field::Value(vec![lott_core::model::Location {
                    path: PathBuf::from("/work/a.rs"),
                    line: None,
                }]),
                ..call("a", "Move", ToolKind::Move)
            }],
            "moved a.rs",
        ),
        (
            vec![call("a", "Terminal", ToolKind::Execute)],
            "ran Terminal",
        ),
        (
            vec![
                call("a", "Terminal", ToolKind::Execute),
                call("b", "Terminal", ToolKind::Execute),
                call("c", "Terminal", ToolKind::Execute),
            ],
            "ran 3 commands",
        ),
        (
            vec![call("a", "Fetch docs.rs", ToolKind::Fetch)],
            "fetched Fetch docs.rs",
        ),
        (
            vec![
                call("a", "Fetch a", ToolKind::Fetch),
                call("b", "Fetch b", ToolKind::Fetch),
            ],
            "fetched 2 pages",
        ),
        (
            vec![call("a", "Ask the user", ToolKind::Other)],
            "used Ask the user",
        ),
        (
            vec![
                call("a", "Plan", ToolKind::Think),
                call("b", "Plan more", ToolKind::Think),
            ],
            "used 2 tools",
        ),
    ];
    for (calls, phrase) in table {
        let mut state = compact();
        for call in calls {
            send_folded(&mut state, call);
        }
        assert_eq!(raw_lines(&state, 80), [format!("{phrase}  [✓]")]);
    }
}

// Scenario: tool-calls > Words of a run row > Phrase table
#[test]
fn an_execute_tool_call_with_a_command_shows_its_command_in_the_phrase() {
    let mut state = compact();
    send_folded(
        &mut state,
        ToolCallUpdate {
            content: Field::Value(vec![ToolContent::Terminal("term1".into())]),
            ..with_kind("a", "Terminal", ToolKind::Execute, ToolStatus::Completed)
        },
    );
    state.update(update(terminal("term1", |t| {
        t.command = Field::Value("cargo test".into());
        t.exit = exit(Some(0), None);
    })));
    assert_eq!(raw_lines(&state, 80), ["ran cargo test  [✓]"]);
}

// Scenario: tool-calls > Words of a run row > Present verb
#[test]
fn a_phrase_with_a_tool_call_that_works_has_the_present_verb_and_the_role_text() {
    let mut state = compact();
    read(&mut state, "a", ToolStatus::Completed);
    send_folded(
        &mut state,
        ToolCallUpdate {
            content: Field::Value(vec![ToolContent::Terminal("term1".into())]),
            ..with_kind("b", "Terminal", ToolKind::Execute, ToolStatus::InProgress)
        },
    );
    state.update(update(terminal("term1", |t| {
        t.command = Field::Value("cargo test".into())
    })));
    assert_eq!(
        raw_lines(&state, 80),
        ["explored 1 file · runs cargo test  [●]"]
    );
    let frame = state.transcript_frame(80, 20);
    let roles: Vec<(String, SpanRole)> = frame.rows[0]
        .spans
        .iter()
        .map(|span| (span.text.clone(), span.style.role))
        .collect();
    assert_eq!(
        roles,
        [
            ("explored 1 file".to_owned(), SpanRole::ToolText),
            (" · ".to_owned(), SpanRole::ToolText),
            ("runs cargo test".to_owned(), SpanRole::Text),
        ]
    );
}

// Scenario: tool-calls > Words of a run row > Present verb table
#[test]
fn each_open_phrase_starts_with_its_present_verb() {
    let table = [
        (ToolKind::Read, "explores"),
        (ToolKind::Edit, "edits"),
        (ToolKind::Delete, "deletes"),
        (ToolKind::Move, "moves"),
        (ToolKind::Execute, "runs"),
        (ToolKind::Fetch, "fetches"),
        (ToolKind::Other, "uses"),
    ];
    for (kind, verb) in table {
        let mut state = compact();
        send_folded(
            &mut state,
            with_kind("a", "Work", kind, ToolStatus::InProgress),
        );
        assert!(
            raw_lines(&state, 80)[0].starts_with(&format!("{verb} ")),
            "{verb}"
        );
    }
}

// Scenario: tool-calls > Name in a run phrase > Edit with a location and no diff
#[test]
fn the_name_of_an_edit_with_no_diff_is_the_last_part_of_its_location() {
    let mut state = compact();
    send_folded(
        &mut state,
        ToolCallUpdate {
            locations: Field::Value(vec![lott_core::model::Location {
                path: PathBuf::from("/work/src/lib.rs"),
                line: None,
            }]),
            ..with_kind("a", "Edit", ToolKind::Edit, ToolStatus::Completed)
        },
    );
    assert_eq!(raw_lines(&state, 80), ["edited lib.rs  [✓]"]);
}

// Scenario: tool-calls > Status of a run > Run status table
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
        let mut state = compact();
        for (index, status) in statuses.into_iter().enumerate() {
            read(&mut state, &format!("t{index}"), status);
        }
        let rows = raw_lines(&state, 80);
        assert!(rows[0].ends_with(&format!("[{mark}]")), "{mark}: {rows:?}");
    }
}

// Scenario: tool-calls > Status of a run > Run in progress
#[test]
fn a_run_in_progress_shows_the_seconds_since_its_first_start() {
    let mut state = compact();
    let base = Instant::now();
    send_folded_at(
        &mut state,
        with_kind("a", "Read a", ToolKind::Read, ToolStatus::InProgress),
        base,
    );
    state.update_at(Event::Tick, base + Duration::from_secs(3));
    assert_eq!(raw_lines(&state, 80), ["explores 1 file  [● 3s]"]);
}

// Scenario: tool-calls > Status of a run > Waiting run with no duration
#[test]
fn a_run_that_waits_for_the_user_shows_waits_for_you_and_no_duration() {
    let mut state = compact();
    let base = Instant::now();
    send_folded_at(
        &mut state,
        with_kind("a", "Edit", ToolKind::Edit, ToolStatus::InProgress),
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
    assert!(rows[0].ends_with("[○ waits for you]"), "{rows:?}");
    assert!(!rows[0].contains("5s"), "{rows:?}");
}

// Scenario: tool-calls > Status of a run > Completed run
#[test]
fn a_completed_run_shows_the_time_from_the_first_start_to_the_last_end() {
    let mut state = compact();
    let base = Instant::now();
    send_folded_at(
        &mut state,
        with_kind("a", "Read a", ToolKind::Read, ToolStatus::InProgress),
        base,
    );
    send_folded_at(
        &mut state,
        with_kind("b", "Read b", ToolKind::Read, ToolStatus::InProgress),
        base + Duration::from_secs(1),
    );
    send_folded_at(
        &mut state,
        ToolCallUpdate {
            status: Field::Value(ToolStatus::Completed),
            ..tool("a")
        },
        base + Duration::from_secs(2),
    );
    send_folded_at(
        &mut state,
        ToolCallUpdate {
            status: Field::Value(ToolStatus::Completed),
            ..tool("b")
        },
        base + Duration::from_millis(4300),
    );
    assert_eq!(raw_lines(&state, 80), ["explored 2 files  [✓ 4.3s]"]);
}

// Scenario: tool-calls > Run that waits for the user > Waiting run
#[test]
fn a_run_that_waits_has_the_bar_of_attention_in_column_zero() {
    let mut state = compact();
    read(&mut state, "a", ToolStatus::Completed);
    send_folded(
        &mut state,
        with_kind("b", "Edit", ToolKind::Edit, ToolStatus::Pending),
    );
    state.update(update(SessionUpdate::RequestWaiting(PendingRequest {
        id: "r1".into(),
        kind: RequestKind::Permission {
            tool_call: Some("b".into()),
            options: Vec::new(),
            details: None,
        },
    })));
    let frame = state.transcript_frame(80, 20);
    let run = &frame.rows[0];
    let bar = run.bar.as_ref().expect("the bar of the waiting run");
    assert_eq!(bar.text, "▌");
    assert_eq!(bar.style.role, SpanRole::Attention);
    assert!(
        run.fact
            .iter()
            .all(|span| span.style.role == SpanRole::Attention)
    );
    assert_eq!(
        raw_lines(&state, 80)[0],
        "explored 1 file · edits Edit  [○ waits for you]"
    );
    // The request ends: the bar goes away.
    state.update(update(SessionUpdate::RequestEnded("r1".into())));
    assert!(state.transcript_frame(80, 20).rows[0].bar.is_none());
}

// Requirement tool-calls > Run that waits for the user: the only run row with attention.
#[test]
fn only_one_run_row_has_the_bar_of_attention() {
    let mut state = compact();
    read(&mut state, "a", ToolStatus::Pending);
    agent_says(&mut state, "between");
    read(&mut state, "b", ToolStatus::Pending);
    for (id, call) in [("r1", "a"), ("r2", "b")] {
        state.update(update(SessionUpdate::RequestWaiting(PendingRequest {
            id: id.into(),
            kind: RequestKind::Permission {
                tool_call: Some(call.into()),
                options: Vec::new(),
                details: None,
            },
        })));
    }
    let frame = state.transcript_frame(80, 20);
    let barred = frame.rows.iter().filter(|row| row.bar.is_some()).count();
    assert_eq!(barred, 1);
}

// Scenario: tool-calls > Opened run > Run opened with Enter
#[test]
fn enter_on_a_run_in_the_viewer_opens_it_in_place_and_marks_its_rows() {
    let mut state = compact();
    send_folded(
        &mut state,
        with_kind(
            "a",
            "Read src/parser.rs",
            ToolKind::Read,
            ToolStatus::Completed,
        ),
    );
    send_folded(
        &mut state,
        with_kind(
            "b",
            "Search for parse",
            ToolKind::Search,
            ToolStatus::Completed,
        ),
    );
    press(&mut state, "f3");
    assert_eq!(raw_lines(&state, 80), ["explored 2 files  [✓]"]);
    press(&mut state, "enter");
    assert_eq!(
        raw_lines(&state, 80),
        [
            "explored 2 files  [✓]",
            "│ ≡ Read src/parser.rs  [✓]",
            "│ ⌕ Search for parse  [✓]"
        ]
    );
    let frame = state.viewer_frame(80, 20).expect("the viewer");
    let marked: Vec<bool> = frame.rows.iter().map(|row| row.marked).collect();
    assert_eq!(marked, [true, true, true]);
    assert_eq!(
        frame.rows[0].row.gutter.as_ref().map(|g| g.text.as_str()),
        Some("▾")
    );
}

// Scenario: tool-calls > Opened run > Run opened with Enter
#[test]
fn the_hairline_of_an_opened_run_has_the_role_border_and_the_detail_stays_behind_it() {
    let mut state = compact();
    send_folded(
        &mut state,
        ToolCallUpdate {
            content: Field::Value(vec![diff("/work/a.txt", None, "x")]),
            ..with_kind("a", "Write", ToolKind::Edit, ToolStatus::Completed)
        },
    );
    press(&mut state, "f3");
    press(&mut state, "enter");
    let frame = state.transcript_frame(80, 20);
    // The run row, the tool row and then the rows of the diff: no empty row between.
    assert!(frame.rows.iter().all(|row| !row.spans.is_empty()));
    for row in &frame.rows[1..] {
        let hairline = row.spans.first().expect("the hairline");
        assert_eq!(hairline.text, "│");
        assert_eq!(hairline.style.role, SpanRole::Border);
    }
}

// Scenario: tool-calls > Group in the viewer > Open a group
#[test]
fn enter_on_a_tool_row_of_an_open_run_shows_and_folds_the_detail_of_that_tool_call() {
    let mut state = compact();
    read(&mut state, "a", ToolStatus::Completed);
    send_folded(
        &mut state,
        ToolCallUpdate {
            content: Field::Value(vec![text("body of b")]),
            ..with_kind("b", "Read b", ToolKind::Read, ToolStatus::Completed)
        },
    );
    press(&mut state, "f3");
    press(&mut state, "enter");
    // The cursor goes from the run row to the tool rows.
    press(&mut state, "down");
    press(&mut state, "down");
    assert_eq!(state.viewer_cursor(), Some(1));
    assert!(
        !raw_lines(&state, 80)
            .iter()
            .any(|row| row.contains("body of b"))
    );
    press(&mut state, "enter");
    assert!(
        raw_lines(&state, 80)
            .iter()
            .any(|row| row.contains("body of b"))
    );
    assert_eq!(state.viewer_cursor(), Some(1));
    press(&mut state, "enter");
    assert!(
        !raw_lines(&state, 80)
            .iter()
            .any(|row| row.contains("body of b"))
    );
}

// Scenario: tool-calls > Group in the viewer > Open a group
#[test]
fn enter_on_the_run_row_of_an_open_run_folds_it() {
    let mut state = compact();
    read(&mut state, "a", ToolStatus::Completed);
    read(&mut state, "b", ToolStatus::Completed);
    press(&mut state, "f3");
    press(&mut state, "enter");
    assert_eq!(raw_lines(&state, 80).len(), 3);
    press(&mut state, "up");
    press(&mut state, "enter");
    assert_eq!(raw_lines(&state, 80), ["explored 2 files  [✓]"]);
}

// Scenario: tool-calls > Group in the viewer > Open a group
#[test]
fn the_run_folds_again_when_toggle_all_folds_each_item() {
    let mut state = compact();
    read(&mut state, "a", ToolStatus::Completed);
    read(&mut state, "b", ToolStatus::Completed);
    press(&mut state, "f3");
    press(&mut state, "enter");
    // A tool call shows folded detail, so the key opens each one.
    press(&mut state, "a");
    assert_eq!(raw_lines(&state, 80).len(), 3);
    // Each tool call and the run are open, so the key folds them.
    press(&mut state, "a");
    assert_eq!(raw_lines(&state, 80), ["explored 2 files  [✓]"]);
}

// Scenario: tool-calls > Group in the viewer > Open a group
#[test]
fn the_run_folds_again_after_the_detail_toggle() {
    let mut state = compact();
    read(&mut state, "a", ToolStatus::Completed);
    read(&mut state, "b", ToolStatus::Completed);
    press(&mut state, "f3");
    press(&mut state, "enter");
    press(&mut state, "ctrl+o");
    press(&mut state, "ctrl+o");
    assert_eq!(raw_lines(&state, 80), ["explored 2 files  [✓]"]);
}

// Scenario: tool-calls > Group in the viewer > Count of the items
#[test]
fn a_folded_run_is_one_item_of_the_viewer() {
    let mut state = compact();
    state.update(update(SessionUpdate::MessageChunk {
        kind: MessageKind::User,
        id: None,
        block: ContentBlock::Text("go".into()),
    }));
    agent_says(&mut state, "first");
    for id in ["a", "b", "c", "d"] {
        read(&mut state, id, ToolStatus::Completed);
    }
    agent_says(&mut state, "last");
    press(&mut state, "f3");
    press(&mut state, "up");
    let status = state.viewer_frame(80, 20).expect("the viewer").status;
    assert!(status.contains("item 3 of 4"), "{status}");
}

// Scenario: tool-calls > Run row on a narrow screen > Run at 40 columns
#[test]
fn a_run_row_that_does_not_fit_shows_the_count_and_the_diff_counts() {
    let mut state = compact();
    let base = Instant::now();
    let calls = [
        ToolCallUpdate {
            ..with_kind("a", "Read a", ToolKind::Read, ToolStatus::InProgress)
        },
        ToolCallUpdate {
            ..with_kind("b", "Read b", ToolKind::Read, ToolStatus::InProgress)
        },
        ToolCallUpdate {
            content: Field::Value(vec![diff("/work/src/parser.rs", Some("a"), "b")]),
            ..with_kind("c", "Edit", ToolKind::Edit, ToolStatus::InProgress)
        },
        ToolCallUpdate {
            content: Field::Value(vec![ToolContent::Terminal("term1".into())]),
            ..with_kind("d", "Run", ToolKind::Execute, ToolStatus::InProgress)
        },
    ];
    for call in calls {
        send_folded_at(&mut state, call, base);
    }
    state.update_at(
        update(terminal("term1", |t| {
            t.command = Field::Value("cargo test".into())
        })),
        base,
    );
    for id in ["a", "b", "c", "d"] {
        send_folded_at(
            &mut state,
            ToolCallUpdate {
                status: Field::Value(ToolStatus::Completed),
                ..tool(id)
            },
            base + Duration::from_millis(4300),
        );
    }
    assert_eq!(
        raw_lines(&state, 80),
        ["explored 2 files · edited parser.rs +1 −1 · ran cargo test  [✓ 4.3s]"]
    );
    let narrow = raw_lines(&state, 40);
    assert!(narrow[0].starts_with("4 tool calls +1 −1"), "{narrow:?}");
    assert!(narrow[0].ends_with("[✓ 4.3s]"), "{narrow:?}");
}

// Scenario: tool-calls > Run row on a narrow screen > Run at 40 columns
#[test]
fn a_run_row_of_one_tool_call_that_does_not_fit_shows_one_tool_call() {
    let mut state = compact();
    send_folded(
        &mut state,
        with_kind(
            "a",
            &"x".repeat(60),
            ToolKind::Execute,
            ToolStatus::Completed,
        ),
    );
    assert_eq!(raw_lines(&state, 40)[0], "1 tool call  [✓]");
}

// Requirement tool-calls > Run row on a narrow screen: words that do not fit end with an ellipsis.
#[test]
fn the_words_of_a_run_row_end_with_an_ellipsis_when_even_the_count_does_not_fit() {
    let mut state = compact();
    for id in ["a", "b", "c"] {
        read(&mut state, id, ToolStatus::Completed);
    }
    let rows = raw_lines(&state, 14);
    assert!(rows[0].contains('…'), "{rows:?}");
}

// Scenario: transcript > Jumps in the viewer > Next tool row of an open run
#[test]
fn the_next_tool_key_moves_from_a_tool_row_to_the_next_tool_row_of_an_open_run() {
    let mut state = compact();
    for id in ["a", "b", "c"] {
        read(&mut state, id, ToolStatus::Completed);
    }
    press(&mut state, "f3");
    press(&mut state, "enter");
    // The run row, then one stop for each tool row.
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
fn the_next_tool_key_moves_from_a_message_to_a_folded_run() {
    let mut state = compact();
    state.update(update(SessionUpdate::MessageChunk {
        kind: MessageKind::User,
        id: None,
        block: ContentBlock::Text("go".into()),
    }));
    agent_says(&mut state, "first");
    agent_says(&mut state, "second");
    send_folded(&mut state, titled("t1", "Work", ToolStatus::Completed));
    press(&mut state, "f3");
    press(&mut state, "g");
    assert_eq!(state.viewer_cursor(), Some(0));
    press(&mut state, "]");
    assert_eq!(state.viewer_cursor(), Some(2));
}

// Scenario: tool-calls > Duration format > Stopped tool call
#[test]
fn a_run_with_a_tool_call_that_lott_stopped_shows_no_duration() {
    let mut state = compact();
    running_state(&mut state);
    let base = Instant::now();
    send_folded_at(
        &mut state,
        titled("t1", "Work", ToolStatus::InProgress),
        base,
    );
    end_turn(&mut state, lott_core::model::StopReason::EndTurn);
    state.update_at(Event::Tick, base + Duration::from_secs(10));
    assert_eq!(raw_lines(&state, 80)[0], "used Work  [◌]");
}

// Scenario: tool-calls > Status of a run > Completed run
#[test]
fn a_run_with_a_tool_call_that_ends_from_pending_counts_from_its_first_update() {
    let mut state = compact();
    let base = Instant::now();
    send_folded_at(
        &mut state,
        with_kind("a", "Read a", ToolKind::Read, ToolStatus::InProgress),
        base,
    );
    send_folded_at(
        &mut state,
        ToolCallUpdate {
            status: Field::Value(ToolStatus::Completed),
            ..tool("a")
        },
        base + Duration::from_secs(1),
    );
    send_folded_at(
        &mut state,
        with_kind("b", "Read b", ToolKind::Read, ToolStatus::Pending),
        base + Duration::from_secs(1),
    );
    send_folded_at(
        &mut state,
        ToolCallUpdate {
            status: Field::Value(ToolStatus::Completed),
            ..tool("b")
        },
        base + Duration::from_secs(3),
    );
    assert_eq!(raw_lines(&state, 80), ["explored 2 files  [✓ 3.0s]"]);
}

// Scenario: tool-calls > Status of a run > Run in progress
#[test]
fn a_run_in_progress_counts_from_the_first_update_of_a_call_that_ended_from_pending() {
    let mut state = compact();
    let base = Instant::now();
    send_folded_at(
        &mut state,
        with_kind("a", "Read a", ToolKind::Read, ToolStatus::Pending),
        base,
    );
    send_folded_at(
        &mut state,
        ToolCallUpdate {
            status: Field::Value(ToolStatus::Completed),
            ..tool("a")
        },
        base + Duration::from_secs(3),
    );
    send_folded_at(
        &mut state,
        with_kind("b", "Read b", ToolKind::Read, ToolStatus::InProgress),
        base + Duration::from_secs(3),
    );
    state.update_at(Event::Tick, base + Duration::from_secs(4));
    assert_eq!(raw_lines(&state, 80), ["explores 2 files  [● 4s]"]);
}

// Scenario: tool-calls > Duration format > Duration table
#[test]
fn a_run_of_a_replayed_open_tool_call_shows_no_duration() {
    let mut state = compact();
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
    assert_eq!(raw_lines(&state, 80), ["explores 1 file  [●]"]);
}

// Scenario: tool-calls > Name in a run phrase > Edit with a location and no diff
#[test]
fn an_execute_tool_call_with_a_location_and_no_command_is_named_by_its_title() {
    let mut state = compact();
    send_folded(
        &mut state,
        ToolCallUpdate {
            locations: Field::Value(vec![lott_core::model::Location {
                path: PathBuf::from("/work/src/lib.rs"),
                line: None,
            }]),
            ..with_kind("a", "Terminal", ToolKind::Execute, ToolStatus::Completed)
        },
    );
    assert_eq!(raw_lines(&state, 80), ["ran Terminal  [✓]"]);
}
