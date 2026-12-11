//! The screen reader mode of the `accessibility` capability, proved on the
//! lines of the printer. The state comes from events, as in a run.

use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime};

use lott_core::model::{
    ChildState, CompactionStatus, CompactionUpdate, ContentBlock, Field, MessageKind, Note,
    NoteKind, Notice, ReportedState, SessionEvent, SessionMessageUpdate, SessionUpdate, Severity,
    ShellEvent, ShellExit, StateReport, StopReason, SubagentUpdate, ToolCallUpdate, ToolContent,
    ToolStatus,
};
use lott_core::reader::{ReaderRequest, spoken_duration};
use lott_core::settings::Thoughts;
use lott_core::{AgentEvent, Event, Key, KeyCode, Settings, State};
use lott_tui::ReaderPrinter;

fn settings() -> Settings {
    let mut settings = Settings::default();
    settings.ui.screen_reader = true;
    settings
}

/// A state in the screen reader mode with the session `s1`, and a printer
/// that printed the start lines.
fn start_with(settings: Settings) -> (State, ReaderPrinter) {
    let mut state = State::new(settings, Vec::new());
    state.update(Event::Agent(AgentEvent::Connected {
        name: "Fake Agent".into(),
    }));
    open(&mut state, "s1");
    let mut printer = ReaderPrinter::default();
    printer.lines(&state);
    (state, printer)
}

fn start() -> (State, ReaderPrinter) {
    start_with(settings())
}

fn open(state: &mut State, id: &str) {
    state.update(Event::Agent(AgentEvent::Session(SessionEvent::Opened {
        id: id.into(),
        cwd: PathBuf::from("/work"),
        additional_directories: Vec::new(),
    })));
}

fn update(state: &mut State, id: &str, update: SessionUpdate) {
    update_at(state, id, update, Instant::now());
}

fn update_at(state: &mut State, id: &str, update: SessionUpdate, now: Instant) {
    state.update_at(
        Event::Agent(AgentEvent::Session(SessionEvent::Update {
            session: id.into(),
            time: Some(SystemTime::now()),
            update,
        })),
        now,
    );
}

fn report(state: ReportedState, stop_reason: Option<StopReason>) -> SessionUpdate {
    SessionUpdate::State(StateReport {
        state,
        stop_reason,
        background: None,
    })
}

fn running(state: &mut State, id: &str) {
    update(state, id, report(ReportedState::Running, None));
}

fn end_turn(state: &mut State, id: &str) {
    update(
        state,
        id,
        report(ReportedState::Idle, Some(StopReason::EndTurn)),
    );
}

fn agent_text(state: &mut State, id: &str, text: &str) {
    update(
        state,
        id,
        SessionUpdate::MessageChunk {
            kind: MessageKind::Agent,
            id: None,
            block: ContentBlock::Text(text.into()),
        },
    );
}

fn tool(state: &mut State, id: &str, title: Field<String>, fields: ToolCallUpdate) {
    update(
        state,
        "s1",
        SessionUpdate::ToolCall(Box::new(ToolCallUpdate {
            id: id.into(),
            title,
            ..fields
        })),
    );
}

fn tool_status(state: &mut State, id: &str, status: ToolStatus) {
    tool(
        state,
        id,
        Field::Keep,
        ToolCallUpdate {
            status: Field::Value(status),
            ..ToolCallUpdate::default()
        },
    );
}

fn type_text(state: &mut State, text: &str) {
    for c in text.chars() {
        state.update(Event::Key(Key::plain(KeyCode::Char(c))));
    }
}

fn enter(state: &mut State) {
    state.update(Event::Key(Key::plain(KeyCode::Enter)));
}

/// The new lines of the printer, with no empty line.
fn printed(printer: &mut ReaderPrinter, state: &State) -> Vec<String> {
    printer
        .lines(state)
        .into_iter()
        .filter(|line| !line.is_empty())
        .collect()
}

// Scenario: accessibility > Tool calls in the screen reader mode > Tool call status table
#[test]
fn a_tool_call_prints_one_line_at_a_final_status() {
    let table: [(ToolStatus, Option<&str>); 7] = [
        (
            ToolStatus::Completed,
            Some("Tool: Read a.rs \u{2014} completed"),
        ),
        (ToolStatus::Failed, Some("Tool: Read a.rs \u{2014} failed")),
        (
            ToolStatus::Cancelled,
            Some("Tool: Read a.rs \u{2014} cancelled"),
        ),
        (
            ToolStatus::Stopped,
            Some("Tool: Read a.rs \u{2014} stopped"),
        ),
        (ToolStatus::Pending, None),
        (ToolStatus::InProgress, None),
        (ToolStatus::Paused, None),
    ];
    for (status, line) in table {
        let (mut state, mut printer) = start();
        running(&mut state, "s1");
        tool(
            &mut state,
            "t1",
            Field::Value("Read a.rs".into()),
            ToolCallUpdate {
                status: Field::Value(ToolStatus::InProgress),
                ..ToolCallUpdate::default()
            },
        );
        printed(&mut printer, &state);

        tool_status(&mut state, "t1", status);

        let lines = printed(&mut printer, &state);
        let expected: Vec<String> = line.into_iter().map(str::to_owned).collect();
        assert_eq!(lines, expected, "{status:?}");
    }
}

// Scenario: accessibility > Tool calls in the screen reader mode > Update after stopped
#[test]
fn a_later_status_prints_the_line_again() {
    let (mut state, mut printer) = start();
    running(&mut state, "s1");
    tool(
        &mut state,
        "t1",
        Field::Value("Read a.rs".into()),
        ToolCallUpdate {
            status: Field::Value(ToolStatus::InProgress),
            ..ToolCallUpdate::default()
        },
    );
    update(&mut state, "s1", SessionUpdate::StaleToolCalls);
    assert!(printed(&mut printer, &state).contains(&"Tool: Read a.rs \u{2014} stopped".to_owned()));

    tool_status(&mut state, "t1", ToolStatus::Completed);

    assert_eq!(
        printed(&mut printer, &state),
        ["Tool: Read a.rs \u{2014} completed"]
    );
}

// Scenario: accessibility > Long output in the screen reader mode > Output of 100 lines
// Scenario: accessibility > Long output in the screen reader mode > Full output
#[test]
fn a_long_output_is_cut_and_full_prints_it_all() {
    let (mut state, mut printer) = start();
    let output: Vec<String> = (1..=100).map(|n| format!("line {n}")).collect();
    running(&mut state, "s1");
    assert_eq!(printed(&mut printer, &state), ["Working."]);
    tool(
        &mut state,
        "t1",
        Field::Value("cargo test".into()),
        ToolCallUpdate {
            status: Field::Value(ToolStatus::Failed),
            content: Field::Value(vec![ToolContent::Content(ContentBlock::Text(
                output.join("\n"),
            ))]),
            ..ToolCallUpdate::default()
        },
    );

    let lines = printed(&mut printer, &state);
    assert_eq!(lines[0], "Tool: cargo test \u{2014} failed");
    assert_eq!(lines[1..41], output[..40]);
    assert_eq!(lines[41], "60 more lines. /full prints all.");
    assert_eq!(lines.len(), 42);

    type_text(&mut state, "/full");
    enter(&mut state);

    assert_eq!(state.take_reader_requests(), [ReaderRequest::Full]);
    assert_eq!(printer.full_lines(), output);
}

/// With no cut output, `/full` prints `Nothing to print.`, as the rule of the
/// long output tells.
#[test]
fn full_with_no_cut_output_prints_nothing_to_print() {
    let (_state, printer) = start();

    assert_eq!(printer.full_lines(), ["Nothing to print."]);
}

// Scenario: accessibility > Notes in the screen reader mode > Note kind table
// Scenario: accessibility > Labelled items > Note line
#[test]
fn a_note_prints_the_word_of_its_kind() {
    let table = [
        (
            NoteKind::Information,
            "Port 8080 is busy",
            "Note: Port 8080 is busy",
        ),
        (
            NoteKind::Warning,
            "Port 8080 is busy",
            "Note (warning): Port 8080 is busy",
        ),
        (
            NoteKind::Error,
            "Port 8080 is busy",
            "Note (error): Port 8080 is busy",
        ),
        (
            NoteKind::Information,
            "The agent changed the mode to plan",
            "Note: The agent changed the mode to plan",
        ),
    ];
    for (kind, text, line) in table {
        let (mut state, mut printer) = start();

        update(
            &mut state,
            "s1",
            SessionUpdate::Note(Note {
                kind,
                text: text.into(),
            }),
        );

        assert_eq!(printer.lines(&state), [line, ""], "{kind:?}");
    }
}

// Scenario: accessibility > Notices in the screen reader mode > Notice severity table
#[test]
fn a_notice_prints_its_severity_and_its_description() {
    let table = [
        (Severity::Info, "Notice (info): Rate limit"),
        (Severity::Warning, "Notice (warning): Rate limit"),
        (Severity::Error, "Notice (error): Rate limit"),
        (
            Severity::Unknown("debug".into()),
            "Notice (info): Rate limit",
        ),
    ];
    for (severity, line) in table {
        let (mut state, mut printer) = start();

        update(
            &mut state,
            "s1",
            SessionUpdate::Notice(Notice {
                severity: severity.clone(),
                title: "Rate limit".into(),
                description: Some("Slow down".into()),
            }),
        );

        assert_eq!(
            printed(&mut printer, &state),
            [line, "Slow down"],
            "{severity:?}"
        );
    }
}

// Scenario: accessibility > Notices in the screen reader mode > Notice with no description
#[test]
fn a_notice_with_no_description_prints_one_line() {
    let (mut state, mut printer) = start();

    update(
        &mut state,
        "s1",
        SessionUpdate::Notice(Notice {
            severity: Severity::Info,
            title: "Synced".into(),
            description: None,
        }),
    );

    assert_eq!(printed(&mut printer, &state), ["Notice (info): Synced"]);
}

/// A row of the compaction table: the status, the summary, the error and the lines.
type CompactionRow = (
    CompactionStatus,
    Vec<ContentBlock>,
    Option<&'static str>,
    &'static [&'static str],
);

// Scenario: accessibility > Compaction in the screen reader mode > Compaction line table
#[test]
fn a_compaction_prints_its_start_and_its_end() {
    let summary = vec![ContentBlock::Text("Kept the plan".into())];
    let table: [CompactionRow; 6] = [
        (
            CompactionStatus::Completed,
            summary,
            None,
            &["Context compacted", "Summary:", "Kept the plan"],
        ),
        (
            CompactionStatus::Completed,
            Vec::new(),
            None,
            &["Context compacted"],
        ),
        (
            CompactionStatus::Failed,
            Vec::new(),
            Some("too large"),
            &["Compaction failed: too large"],
        ),
        (
            CompactionStatus::Failed,
            Vec::new(),
            None,
            &["Compaction failed"],
        ),
        (
            CompactionStatus::Cancelled,
            Vec::new(),
            None,
            &["Compaction cancelled"],
        ),
        (
            CompactionStatus::Unknown("archived".into()),
            Vec::new(),
            None,
            &[],
        ),
    ];
    for (status, summary, error, lines) in table {
        let (mut state, mut printer) = start();
        update(
            &mut state,
            "s1",
            SessionUpdate::Compaction(CompactionUpdate {
                id: "c1".into(),
                status: Field::Value(CompactionStatus::InProgress),
                ..CompactionUpdate::default()
            }),
        );
        assert_eq!(printed(&mut printer, &state), ["Compacting context"]);

        update(
            &mut state,
            "s1",
            SessionUpdate::Compaction(CompactionUpdate {
                id: "c1".into(),
                status: Field::Value(status.clone()),
                summary: Field::Value(summary),
                error: error.map_or(Field::Keep, |e| Field::Value(e.to_owned())),
            }),
        );

        assert_eq!(printed(&mut printer, &state), lines, "{status:?}");
    }
}

/// Start the `!` command `command` and end it with `end`.
fn shell(command: &str, end: ShellEvent) -> Vec<String> {
    let (mut state, mut printer) = start();
    type_text(&mut state, &format!("!{command}"));
    enter(&mut state);
    let requests = state.take_shell_requests();
    assert_eq!(requests.len(), 1, "the command starts");
    assert!(
        printed(&mut printer, &state).is_empty(),
        "a command that runs prints nothing"
    );
    state.update(Event::Shell(end));
    printed(&mut printer, &state)
}

// Scenario: accessibility > Shell commands in the screen reader mode > Shell state table
#[test]
fn a_shell_command_prints_its_end_state() {
    let ended = |exit| ShellEvent::Ended {
        id: 1,
        exit,
        duration: Duration::from_millis(5),
    };
    assert_eq!(
        shell("ls", ended(ShellExit::Code(0))),
        ["Shell: ls \u{2014} exit 0"]
    );
    assert_eq!(
        shell("false", ended(ShellExit::Code(1))),
        ["Shell: false \u{2014} exit 1"]
    );
    assert_eq!(
        shell("sleep 60", ended(ShellExit::Signal("SIGINT".into()))),
        ["Shell: sleep 60 \u{2014} signal SIGINT"]
    );
    assert_eq!(
        shell(
            "ls",
            ShellEvent::NotStarted {
                id: 1,
                error: "No such file".into(),
            }
        ),
        ["Shell: ls \u{2014} Could not start: No such file"]
    );
}

fn child(state: &mut State, id: &str, title: &str, child_state: Field<ChildState>) {
    update(
        state,
        "s1",
        SessionUpdate::Subagent(Box::new(SubagentUpdate {
            session: id.into(),
            title: Field::Value(title.into()),
            state: child_state,
            ..SubagentUpdate::default()
        })),
    );
}

fn child_state(state: ReportedState, stop_reason: Option<StopReason>) -> Field<ChildState> {
    Field::Value(ChildState { state, stop_reason })
}

// Scenario: accessibility > Subagents in the screen reader mode > Subagent state table
#[test]
fn a_subagent_prints_the_name_of_its_mark() {
    let table: [(Field<ChildState>, &str); 6] = [
        (
            child_state(ReportedState::Running, None),
            "Subagent Explore: working",
        ),
        (
            child_state(ReportedState::RequiresAction, None),
            "Subagent Explore: needs the user",
        ),
        (
            child_state(ReportedState::Idle, Some(StopReason::Error(None))),
            "Subagent Explore: failed",
        ),
        (
            child_state(ReportedState::Idle, Some(StopReason::EndTurn)),
            "Subagent Explore: idle",
        ),
        (
            child_state(ReportedState::Unknown, None),
            "Subagent Explore: state unknown",
        ),
        (Field::Clear, "Subagent Explore: state unknown"),
    ];
    for (child_state, line) in table {
        let (mut state, mut printer) = start();
        running(&mut state, "s1");
        assert_eq!(printed(&mut printer, &state), ["Working."]);

        child(&mut state, "c1", "Explore", child_state.clone());

        assert_eq!(printed(&mut printer, &state), [line], "{child_state:?}");
    }
}

// Scenario: accessibility > Subagents in the screen reader mode > Subagent starts and ends
#[test]
fn a_subagent_prints_its_marks_and_not_its_messages() {
    let (mut state, mut printer) = start();
    running(&mut state, "s1");
    child(
        &mut state,
        "c1",
        "Search the docs",
        child_state(ReportedState::Running, None),
    );
    agent_text(&mut state, "c1", "A message of the child.\n\n");
    let mut lines = printed(&mut printer, &state);

    child(
        &mut state,
        "c1",
        "Search the docs",
        child_state(ReportedState::Idle, Some(StopReason::EndTurn)),
    );
    lines.extend(printed(&mut printer, &state));

    let subagent: Vec<&String> = lines
        .iter()
        .filter(|l| l.starts_with("Subagent Search the docs: "))
        .collect();
    assert_eq!(subagent.len(), 2, "{lines:?}");
    assert!(!lines.iter().any(|l| l.contains("A message of the child")));
}

// Scenario: accessibility > Session messages in the screen reader mode > Session message line table
#[test]
fn a_session_message_prints_its_label() {
    let table: [(Option<&str>, Option<&str>, &str); 6] = [
        (Some("s1"), Some("c1"), "From Port race:"),
        (Some("c1"), Some("s1"), "To Port race:"),
        (
            Some("s1"),
            Some("0123456789abcdef"),
            "From Port race \u{b7} To 01234567:",
        ),
        (None, None, "From another session:"),
        (
            None,
            Some("s1"),
            "From another session \u{b7} To Port race:",
        ),
        (Some("c1"), None, "Session message:"),
    ];
    for (sender, recipient, line) in table {
        let (mut state, mut printer) = start();
        update(
            &mut state,
            "s1",
            SessionUpdate::Info {
                title: Field::Value("Port race".into()),
                updated_at: Field::Keep,
            },
        );
        child(
            &mut state,
            "c1",
            "Explore",
            child_state(ReportedState::Idle, None),
        );
        update(
            &mut state,
            "c1",
            SessionUpdate::SessionMessage(Box::new(SessionMessageUpdate {
                id: "m1".into(),
                sender: sender.map_or(Field::Keep, |id| Field::Value(id.into())),
                recipient: recipient.map_or(Field::Keep, |id| Field::Value(id.into())),
                content: Field::Value(vec![ContentBlock::Text("Find the parser".into())]),
                ..SessionMessageUpdate::default()
            })),
        );
        state.set_child_view(Some("c1".into()));

        let lines = printed(&mut printer, &state);

        let at = lines
            .iter()
            .position(|l| l == line)
            .unwrap_or_else(|| panic!("{line:?} in {lines:?}"));
        assert_eq!(lines[at + 1], "Find the parser");
    }
}

/// The lines that an agent message of `text` prints after the end of the turn.
fn message_lines(text: &str) -> Vec<String> {
    let (mut state, mut printer) = start();
    running(&mut state, "s1");
    assert_eq!(printed(&mut printer, &state), ["Working."]);
    agent_text(&mut state, "s1", text);
    end_turn(&mut state, "s1");
    let lines = printed(&mut printer, &state);
    let start = lines.iter().position(|l| l == "Agent:").expect("Agent:");
    let end = lines
        .iter()
        .position(|l| l.starts_with("Done in"))
        .expect("Done in");
    lines[start + 1..end].to_vec()
}

// Scenario: accessibility > Markdown as plain text > Plain text table
#[test]
fn markdown_prints_as_plain_text() {
    let table: [(&str, &[&str]); 8] = [
        ("## Result", &["Result"]),
        (
            "Text in **bold**, *italic* and `code`.",
            &["Text in bold, italic and code."],
        ),
        (
            "```rust\nlet a = 1;\n```",
            &["code:", "let a = 1;", "end code"],
        ),
        ("- first\n- second", &["- first", "- second"]),
        ("3. third\n4. fourth", &["3. third", "4. fourth"]),
        (
            "Read [docs](https://example.com).",
            &["Read docs (https://example.com)."],
        ),
        ("| a | b |\n| - | - |\n| 1 | 2 |", &["a | b", "1 | 2"]),
        ("> Be careful", &["Quote: Be careful"]),
    ];
    for (text, lines) in table {
        assert_eq!(message_lines(text), lines, "{text:?}");
    }
}

// Scenario: accessibility > Markdown as plain text > Code block
#[test]
fn a_code_block_prints_between_two_marks() {
    assert_eq!(
        message_lines("```rust\nlet a = 1;\n```"),
        ["code:", "let a = 1;", "end code"]
    );
}

fn thought_then_message(thoughts: Thoughts) -> Vec<String> {
    let mut settings = settings();
    settings.transcript.thoughts = thoughts;
    let (mut state, mut printer) = start_with(settings);
    running(&mut state, "s1");
    update(
        &mut state,
        "s1",
        SessionUpdate::MessageChunk {
            kind: MessageKind::Thought,
            id: None,
            block: ContentBlock::Text("Look at the test first".into()),
        },
    );
    agent_text(&mut state, "s1", "Done.");
    end_turn(&mut state, "s1");
    printed(&mut printer, &state)
}

// Scenario: accessibility > Thoughts in the screen reader mode > Thoughts folded
#[test]
fn a_folded_thought_does_not_print() {
    let lines = thought_then_message(Thoughts::Folded);

    assert!(!lines.contains(&"Thought:".to_owned()));
    assert!(lines.contains(&"Agent:".to_owned()));
}

// Scenario: accessibility > Thoughts in the screen reader mode > Thoughts shown
#[test]
fn a_shown_thought_prints_before_the_message() {
    let lines = thought_then_message(Thoughts::Shown);

    let thought = lines
        .iter()
        .position(|l| l == "Thought:")
        .expect("Thought:");
    assert_eq!(lines[thought + 1], "Look at the test first");
    let agent = lines.iter().position(|l| l == "Agent:").expect("Agent:");
    assert!(thought < agent);
}

/// The status line of a turn that ends with `end_turn` after `seconds`.
fn done_line(seconds: u64) -> String {
    let (mut state, mut printer) = start();
    let base = Instant::now();
    update_at(&mut state, "s1", report(ReportedState::Running, None), base);
    assert_eq!(printed(&mut printer, &state), ["Working."]);
    update_at(
        &mut state,
        "s1",
        report(ReportedState::Idle, Some(StopReason::EndTurn)),
        base + Duration::from_secs(seconds),
    );
    let lines = printed(&mut printer, &state);
    assert_eq!(lines.len(), 1, "{lines:?}");
    lines[0].clone()
}

// Scenario: accessibility > Status lines > Short turn
#[test]
fn a_short_turn_prints_its_seconds() {
    assert_eq!(done_line(42), "Done in 42 seconds.");
    assert_eq!(spoken_duration(Duration::from_secs(1)), "1 second");
}

// Scenario: accessibility > Status lines > Long turn
#[test]
fn a_long_turn_prints_its_minutes_and_seconds() {
    assert_eq!(done_line(185), "Done in 3 minutes 5 seconds.");
    assert_eq!(
        spoken_duration(Duration::from_secs(61)),
        "1 minute 1 second"
    );
}

/// Two live sessions: `s1` is visible, and `s2` has the title `Port race`.
fn two_sessions() -> (State, ReaderPrinter) {
    let (mut state, mut printer) = start();
    open(&mut state, "s2");
    update(
        &mut state,
        "s2",
        SessionUpdate::Info {
            title: Field::Value("Port race".into()),
            updated_at: Field::Keep,
        },
    );
    printed(&mut printer, &state);
    (state, printer)
}

// Scenario: accessibility > Sessions in the screen reader mode > Other session ends a turn
#[test]
fn another_session_prints_only_the_end_of_its_turn() {
    let (mut state, mut printer) = two_sessions();
    assert_eq!(state.visible().map(|s| s.id.0.as_str()), Some("s1"));
    running(&mut state, "s2");
    agent_text(&mut state, "s2", "The race is fixed.");
    printed(&mut printer, &state);

    end_turn(&mut state, "s2");

    let lines = printed(&mut printer, &state);
    assert_eq!(lines, ["Session Port race is done."]);
}

// Scenario: accessibility > Sessions in the screen reader mode > Other session needs the user
#[test]
fn another_session_prints_that_it_needs_the_user() {
    let (mut state, mut printer) = two_sessions();
    running(&mut state, "s2");
    printed(&mut printer, &state);

    update(
        &mut state,
        "s2",
        SessionUpdate::RequestWaiting(lott_core::model::PendingRequest {
            id: "r1".into(),
            kind: lott_core::model::RequestKind::Permission {
                details: None,
                tool_call: None,
                options: Vec::new(),
            },
        }),
    );

    assert_eq!(
        printed(&mut printer, &state),
        ["Session Port race needs you."]
    );
}

#[test]
fn a_switch_prints_the_items_from_the_last_user_message() {
    let (mut state, mut printer) = two_sessions();
    for n in 1..=3 {
        update(
            &mut state,
            "s2",
            SessionUpdate::Note(Note {
                kind: NoteKind::Information,
                text: format!("Earlier {n}"),
            }),
        );
    }
    update(
        &mut state,
        "s2",
        SessionUpdate::MessageChunk {
            kind: MessageKind::User,
            id: None,
            block: ContentBlock::Text("Fix the race".into()),
        },
    );
    update(
        &mut state,
        "s2",
        SessionUpdate::Note(Note {
            kind: NoteKind::Information,
            text: "Later".into(),
        }),
    );
    printed(&mut printer, &state);

    type_text(&mut state, "/session.next");
    enter(&mut state);

    assert_eq!(
        printed(&mut printer, &state),
        [
            "Session Port race.",
            "3 earlier items. /transcript prints all.",
            "You:",
            "Fix the race",
            "Note: Later",
        ]
    );
}

fn select(category: &str, current: &str, values: &[&str]) -> lott_core::model::ConfigOption {
    lott_core::model::ConfigOption {
        id: category.into(),
        name: category.into(),
        description: None,
        category: Some(category.into()),
        value: lott_core::model::ConfigValue::Select {
            current: current.into(),
            values: values
                .iter()
                .map(|value| lott_core::model::SelectValue {
                    id: (*value).into(),
                    name: (*value).into(),
                    description: None,
                    group: None,
                })
                .collect(),
        },
    }
}

fn status_lines(state: &mut State) -> Vec<String> {
    type_text(state, "/status");
    enter(state);
    match state.take_reader_requests().as_slice() {
        [ReaderRequest::Lines(lines)] => lines.clone(),
        other => panic!("one list of lines: {other:?}"),
    }
}

// Scenario: accessibility > Status command > Status line table
#[test]
fn status_prints_a_line_for_each_row() {
    let (mut state, _printer) = start();
    update(
        &mut state,
        "s1",
        SessionUpdate::Info {
            title: Field::Value("Port race".into()),
            updated_at: Field::Keep,
        },
    );
    update(
        &mut state,
        "s1",
        SessionUpdate::ConfigOptions(vec![
            select("mode", "plan", &["default", "plan"]),
            select("thought_level", "high", &["low", "high"]),
        ]),
    );
    update(
        &mut state,
        "s1",
        SessionUpdate::Usage {
            context: Field::Value(lott_core::model::ContextUse {
                used: 52000,
                size: 200_000,
            }),
            cost: Field::Value(lott_core::model::Cost {
                amount: 0.42,
                currency: "USD".into(),
            }),
        },
    );
    let entry = |status| lott_core::model::PlanEntry {
        content: "Step".into(),
        priority: lott_core::model::Priority::Medium,
        status,
    };
    update(
        &mut state,
        "s1",
        SessionUpdate::Plan {
            id: "p1".into(),
            plan: lott_core::model::Plan::Items(vec![
                entry(lott_core::model::EntryStatus::Completed),
                entry(lott_core::model::EntryStatus::InProgress),
                entry(lott_core::model::EntryStatus::Pending),
            ]),
        },
    );

    let lines = status_lines(&mut state);

    assert_eq!(
        lines[..9],
        [
            "Agent: Fake Agent",
            "Session: Port race",
            "Mode: plan",
            "Model: not reported",
            "Thought level: high",
            "Context: 52000 of 200000 tokens (26 %)",
            "Cost: 0.42 USD",
            "Queue: 0 prompts",
            "Plan: 1 of 3 entries completed",
        ]
    );
    assert_eq!(lines[9], "Messages");
}

// Scenario: accessibility > Status command > Agent that reports nothing
#[test]
fn status_tells_each_line_that_the_agent_did_not_report() {
    let (mut state, _printer) = start();

    let lines = status_lines(&mut state);

    for line in [
        "Mode: not reported",
        "Model: not reported",
        "Context: not reported",
        "Cost: not reported",
        "Plan: not reported",
    ] {
        assert!(lines.contains(&line.to_owned()), "{line} in {lines:?}");
    }
}

fn plan_entry(content: &str, status: lott_core::model::EntryStatus) -> lott_core::model::PlanEntry {
    lott_core::model::PlanEntry {
        content: content.into(),
        priority: lott_core::model::Priority::Medium,
        status,
    }
}

fn set_plan(state: &mut State, plan: lott_core::model::Plan) {
    update(
        state,
        "s1",
        SessionUpdate::Plan {
            id: "p1".into(),
            plan,
        },
    );
}

/// The lines of a turn in which the agent sends `plans`, one after the other.
fn turn_with_plans(plans: Vec<lott_core::model::Plan>) -> Vec<String> {
    let (mut state, mut printer) = start();
    running(&mut state, "s1");
    let mut lines = printed(&mut printer, &state);
    for plan in plans {
        set_plan(&mut state, plan);
        lines.extend(printed(&mut printer, &state));
    }
    end_turn(&mut state, "s1");
    lines.extend(printed(&mut printer, &state));
    lines
}

/// The lines after `Plan:`, until the status line of the turn end.
fn plan_after_label(lines: &[String]) -> Vec<String> {
    let label = lines.iter().position(|l| l == "Plan:").expect("Plan:");
    let done = lines
        .iter()
        .position(|l| l.starts_with("Done in"))
        .expect("Done in");
    lines[label + 1..done].to_vec()
}

// Scenario: accessibility > Plan in the screen reader mode > Entry line table
#[test]
fn a_plan_entry_prints_its_ascii_mark() {
    use lott_core::model::EntryStatus;
    let table = [
        (EntryStatus::Pending, "[ ] Step"),
        (EntryStatus::InProgress, "[>] Step"),
        (EntryStatus::Completed, "[x] Step"),
        (EntryStatus::Cancelled, "[-] Step"),
        (EntryStatus::Unknown("blocked".into()), "[ ] Step"),
    ];
    for (status, line) in table {
        let lines = turn_with_plans(vec![lott_core::model::Plan::Items(vec![plan_entry(
            "Step",
            status.clone(),
        )])]);

        assert_eq!(plan_after_label(&lines), [line], "{status:?}");
    }
}

// Scenario: accessibility > Plan in the screen reader mode > Markdown plan
#[test]
fn a_markdown_plan_prints_as_plain_text() {
    let lines = turn_with_plans(vec![lott_core::model::Plan::Markdown {
        content: "## Steps\n1. **Read** the code".into(),
        path: None,
    }]);

    assert_eq!(plan_after_label(&lines), ["Steps", "1. Read the code"]);
}

// Scenario: accessibility > Plan in the screen reader mode > Plan of an unknown kind
#[test]
fn a_plan_of_an_unknown_kind_prints_one_line() {
    let lines = turn_with_plans(vec![lott_core::model::Plan::Unknown {
        type_name: "kanban".into(),
    }]);

    assert_eq!(
        plan_after_label(&lines),
        ["Plan of type kanban is not shown"]
    );
}

// Scenario: accessibility > Plan in the screen reader mode > Plan at the end of the turn
#[test]
fn a_plan_prints_one_time_at_the_end_of_the_turn() {
    use lott_core::model::EntryStatus::{Completed, InProgress, Pending};
    let plan = |read, fix, run| {
        lott_core::model::Plan::Items(vec![
            plan_entry("Read the code", read),
            plan_entry("Fix the bug", fix),
            plan_entry("Run the tests", run),
        ])
    };
    let lines = turn_with_plans(vec![
        plan(Pending, Pending, Pending),
        plan(InProgress, Pending, Pending),
        plan(Completed, InProgress, Pending),
    ]);

    assert_eq!(lines.iter().filter(|l| *l == "Plan:").count(), 1);
    assert_eq!(
        plan_after_label(&lines),
        ["[x] Read the code", "[>] Fix the bug", "[ ] Run the tests"]
    );
}

// Scenario: accessibility > Plan in the screen reader mode > Plan did not change
#[test]
fn a_plan_that_did_not_change_does_not_print() {
    let (mut state, mut printer) = start();
    running(&mut state, "s1");
    set_plan(
        &mut state,
        lott_core::model::Plan::Items(vec![plan_entry(
            "Step",
            lott_core::model::EntryStatus::Pending,
        )]),
    );
    end_turn(&mut state, "s1");
    printed(&mut printer, &state);

    running(&mut state, "s1");
    printed(&mut printer, &state);
    end_turn(&mut state, "s1");

    let lines = printed(&mut printer, &state);
    assert!(!lines.contains(&"Plan:".to_owned()), "{lines:?}");
}

/// Run the slash command `command` and give the lines that the front end
/// prints for it.
fn command_lines(state: &mut State, printer: &mut ReaderPrinter, command: &str) -> Vec<String> {
    type_text(state, command);
    enter(state);
    let mut lines = Vec::new();
    for request in state.take_reader_requests() {
        match request {
            ReaderRequest::Lines(more) => lines.extend(more),
            ReaderRequest::Full => lines.extend(printer.full_lines()),
            ReaderRequest::Transcript => lines.extend(printer.transcript_lines(state)),
            ReaderRequest::Find(text) => lines.extend(printer.find_lines(state, &text)),
            ReaderRequest::Diffs(diffs) => lines.extend(printer.diff_lines(diffs)),
        }
    }
    lines.retain(|line| !line.is_empty());
    lines
}

// Scenario: accessibility > Views as printed text > Printed view table
#[test]
fn each_view_prints_as_lines() {
    let (mut state, mut printer) = start();
    // The views of a session with no data.
    assert!(
        command_lines(&mut state, &mut printer, "/status").contains(&"Queue: 0 prompts".to_owned())
    );
    assert_eq!(
        command_lines(&mut state, &mut printer, "/plan"),
        ["No plan."]
    );
    assert_eq!(
        command_lines(&mut state, &mut printer, "/diff"),
        ["No changes."]
    );
    assert_eq!(
        command_lines(&mut state, &mut printer, "/queue"),
        ["The queue is empty."]
    );
    assert_eq!(
        command_lines(&mut state, &mut printer, "/log"),
        ["No log file. Start lott with --log <file>."]
    );
    assert_eq!(
        command_lines(&mut state, &mut printer, "/find fails"),
        ["No match."]
    );

    // A turn with a message, a plan and a file change.
    running(&mut state, "s1");
    agent_text(&mut state, "s1", "The test fails.\n\nI fix it.");
    tool(
        &mut state,
        "t1",
        Field::Value("Edit a.rs".into()),
        ToolCallUpdate {
            status: Field::Value(ToolStatus::Completed),
            content: Field::Value(vec![ToolContent::Diff(lott_core::model::Diff {
                path: PathBuf::from("/work/a.rs"),
                old_text: Some("one\n".into()),
                new_text: "two\n".into(),
            })]),
            ..ToolCallUpdate::default()
        },
    );
    set_plan(
        &mut state,
        lott_core::model::Plan::Items(vec![plan_entry(
            "Step",
            lott_core::model::EntryStatus::Completed,
        )]),
    );
    end_turn(&mut state, "s1");
    printed(&mut printer, &state);

    let transcript = command_lines(&mut state, &mut printer, "/transcript");
    assert_eq!(
        transcript[..4],
        [
            "Agent:",
            "The test fails.",
            "I fix it.",
            "Tool: Edit a.rs \u{2014} completed"
        ]
    );
    assert_eq!(
        command_lines(&mut state, &mut printer, "/find fails"),
        ["The test fails."]
    );
    assert_eq!(
        command_lines(&mut state, &mut printer, "/plan"),
        ["Plan:", "[x] Step"]
    );
    assert_eq!(
        command_lines(&mut state, &mut printer, "/diff"),
        ["a.rs", "-one", "+two"]
    );
}

// Scenario: accessibility > Views as printed text > Printed view table
#[test]
fn log_prints_the_path_of_the_log_file() {
    let mut settings = settings();
    settings.log.file = Some(PathBuf::from("/tmp/lott.jsonl"));
    let (mut state, mut printer) = start_with(settings);

    assert_eq!(
        command_lines(&mut state, &mut printer, "/log"),
        ["/tmp/lott.jsonl"]
    );
}

/// A state with a completed tool call whose diff adds `count` lines.
fn state_with_diff(count: usize) -> (State, ReaderPrinter, Vec<String>) {
    let (mut state, mut printer) = start();
    let new: String = (1..=count).map(|n| format!("line {n}\n")).collect();
    running(&mut state, "s1");
    tool(
        &mut state,
        "t1",
        Field::Value("Edit a.rs".into()),
        ToolCallUpdate {
            status: Field::Value(ToolStatus::Completed),
            content: Field::Value(vec![ToolContent::Diff(lott_core::model::Diff {
                path: PathBuf::from("/work/a.rs"),
                old_text: None,
                new_text: new,
            })]),
            ..ToolCallUpdate::default()
        },
    );
    end_turn(&mut state, "s1");
    printed(&mut printer, &state);
    let added = (1..=count).map(|n| format!("+line {n}")).collect();
    (state, printer, added)
}

/// The 40 line limit of the long output applies to a diff of `/diff` too.
#[test]
fn the_diff_view_cuts_a_long_diff_and_full_prints_it_all() {
    let (mut state, mut printer, added) = state_with_diff(100);

    let lines = command_lines(&mut state, &mut printer, "/diff");

    assert_eq!(lines[0], "a.rs");
    assert_eq!(lines[1..41], added[..40]);
    assert_eq!(lines[41], "60 more lines. /full prints all.");
    assert_eq!(lines.len(), 42);
    assert_eq!(command_lines(&mut state, &mut printer, "/full"), added);
}

/// A diff of 40 lines is at the limit of the long output: it prints whole.
#[test]
fn the_diff_view_prints_a_diff_of_40_lines_whole() {
    let (mut state, mut printer, added) = state_with_diff(40);

    let lines = command_lines(&mut state, &mut printer, "/diff");

    assert_eq!(lines[0], "a.rs");
    assert_eq!(lines[1..], added[..]);
    assert_eq!(
        command_lines(&mut state, &mut printer, "/full"),
        ["Nothing to print."]
    );
}

fn ascii_settings() -> Settings {
    let mut settings = settings();
    settings.ui.ascii = true;
    settings
}

/// Each character of `lines` is from U+0020 to U+007E.
fn assert_ascii(lines: &[String]) {
    for line in lines {
        assert!(
            line.chars().all(|c| (' '..='~').contains(&c)),
            "{line:?} is not ASCII"
        );
    }
}

// Scenario: accessibility > ASCII symbols > Shared ASCII forms
#[test]
fn the_session_menu_uses_the_ascii_separator() {
    let (mut state, mut printer) = start_with(ascii_settings());
    state.set_selected_agent(lott_core::catalog::SelectedAgent::Named {
        name: "fake".into(),
    });
    let agent = state.agent_identity().expect("an agent identity");
    state.load_session_index(lott_core::SessionIndex::new(vec![
        lott_core::SessionEntry {
            agent,
            id: "old1".into(),
            cwd: PathBuf::from("/work"),
            title: Some("Old work".into()),
            updated_at: SystemTime::now() - Duration::from_secs(3600),
            first_prompt: None,
            messages: None,
        },
    ]));

    type_text(&mut state, "/sessions");
    enter(&mut state);

    let menu = state.reader_menu().expect("the session menu");
    let stored = menu
        .choices
        .iter()
        .find(|c| c.starts_with("Old work"))
        .unwrap_or_else(|| panic!("the stored session in {:?}", menu.choices));
    assert!(stored.starts_with("Old work - "), "{stored:?}");
    assert_ascii(&printer.lines(&state));
}

// Scenario: accessibility > ASCII symbols > Shared ASCII forms
#[test]
fn the_agent_menu_uses_the_ascii_separator() {
    let mut settings = ascii_settings();
    settings.agents.insert(
        "fake".into(),
        lott_core::settings::AgentSettings {
            command: Some("fake-agent".into()),
            ..lott_core::settings::AgentSettings::default()
        },
    );
    let mut state = State::new(settings, Vec::new());
    state.open_agent_picker();
    let mut printer = ReaderPrinter::default();

    let menu = state.reader_menu().expect("the agent menu");

    assert!(menu.choices[0].starts_with("fake - "), "{:?}", menu.choices);
    assert_ascii(&printer.lines(&state));
}

// Scenario: accessibility > ASCII symbols > Shared ASCII forms
#[test]
fn the_tool_line_uses_the_ascii_dash() {
    let (mut state, mut printer) = start_with(ascii_settings());
    running(&mut state, "s1");
    tool(
        &mut state,
        "t1",
        Field::Value("Read a.rs".into()),
        ToolCallUpdate {
            status: Field::Value(ToolStatus::Completed),
            ..ToolCallUpdate::default()
        },
    );

    let lines = printed(&mut printer, &state);

    assert!(
        lines.contains(&"Tool: Read a.rs - completed".to_owned()),
        "{lines:?}"
    );
    assert_ascii(&lines);
}

// Scenario: icons > No icon in the screen reader mode > Agent message in the screen reader mode
#[test]
fn the_screen_reader_mode_prints_no_icon() {
    let mut settings = settings();
    settings.ui.icons = lott_core::settings::Icons::Nerd;
    let mut state = State::new(settings, Vec::new());
    let mut printer = ReaderPrinter::default();
    let mut all = Vec::new();
    state.update(Event::Agent(AgentEvent::Connected {
        name: "Fake Agent".into(),
    }));
    open(&mut state, "s1");
    all.extend(printer.lines(&state));
    running(&mut state, "s1");
    agent_text(&mut state, "s1", "ok");
    end_turn(&mut state, "s1");
    all.extend(printer.lines(&state));

    assert!(all.iter().any(|line| line == "Agent:"), "{all:#?}");
    assert!(all.iter().any(|line| line == "ok"), "{all:#?}");
    assert!(
        all.iter()
            .flat_map(|line| line.chars())
            .all(|c| !('\u{F0000}'..='\u{FFFFD}').contains(&c)),
        "{all:#?}"
    );
}

// Scenario: accessibility > Wording of the screen reader mode > Start in the screen reader mode
#[test]
fn the_start_prints_the_connection_and_not_the_welcome_text() {
    let mut state = State::new(settings(), Vec::new());
    let mut printer = ReaderPrinter::default();
    state.update(Event::Agent(AgentEvent::Connected {
        name: "Fake Agent".into(),
    }));
    let lines = printer.lines(&state);

    assert!(
        lines
            .iter()
            .any(|line| line.contains("Connected") && line.contains("Fake Agent")),
        "{lines:#?}"
    );
    assert!(lines.iter().all(|line| !line.contains("Write a request.")));
}

// Scenario: accessibility > Wording of the screen reader mode > Run in the screen reader mode
#[test]
fn each_tool_call_of_a_run_prints_its_own_line() {
    let (mut state, mut printer) = start();
    running(&mut state, "s1");
    for (id, title) in [("t1", "Read a.rs"), ("t2", "Read b.rs")] {
        tool(
            &mut state,
            id,
            Field::Value(title.into()),
            ToolCallUpdate {
                kind: Field::Value(lott_core::model::ToolKind::Read),
                status: Field::Value(ToolStatus::Completed),
                ..ToolCallUpdate::default()
            },
        );
    }
    let lines = printed(&mut printer, &state);

    assert!(
        lines.contains(&"Tool: Read a.rs — completed".to_owned()),
        "{lines:#?}"
    );
    assert!(
        lines.contains(&"Tool: Read b.rs — completed".to_owned()),
        "{lines:#?}"
    );
    assert!(lines.iter().all(|line| !line.contains("Explored")));
}

// Scenario: accessibility > Wording of the screen reader mode > Quiet detail in the screen reader mode
#[test]
fn quiet_detail_in_the_screen_reader_mode() {
    let mut quiet = settings();
    quiet.transcript.detail = lott_core::settings::Detail::Quiet;
    let (mut state, mut printer) = start_with(quiet);
    running(&mut state, "s1");
    for (id, title) in [("t1", "Edit a.rs"), ("t2", "Edit b.rs")] {
        tool(
            &mut state,
            id,
            Field::Value(title.into()),
            ToolCallUpdate {
                kind: Field::Value(lott_core::model::ToolKind::Edit),
                status: Field::Value(ToolStatus::Completed),
                ..ToolCallUpdate::default()
            },
        );
    }
    let lines = printed(&mut printer, &state);

    assert!(
        lines.contains(&"Tool: Edit a.rs — completed".to_owned()),
        "{lines:#?}"
    );
    assert!(
        lines.contains(&"Tool: Edit b.rs — completed".to_owned()),
        "{lines:#?}"
    );
    assert!(lines.iter().all(|line| !line.contains("Edited 2 files")));
}

// Scenario: transcript > Half rows of a user message > Block in the screen reader mode
#[test]
fn the_screen_reader_mode_prints_no_half_row() {
    let (mut state, mut printer) = start();
    update(
        &mut state,
        "s1",
        SessionUpdate::MessageChunk {
            kind: MessageKind::User,
            id: None,
            block: ContentBlock::Text("fix it".into()),
        },
    );

    let lines = printer.lines(&state);
    let shown: Vec<&String> = lines.iter().filter(|line| !line.is_empty()).collect();
    assert_eq!(shown, ["You:", "fix it"]);
    assert!(
        lines
            .iter()
            .all(|line| !line.contains('▄') && !line.contains('▀')),
        "{lines:?}"
    );
}

// Scenario: prompt-turn > Plane of the prompt rows of the live area > Queue in the screen reader mode
#[test]
fn the_screen_reader_mode_prints_no_half_row_for_the_queue() {
    let (mut state, mut printer) = start();
    running(&mut state, "s1");
    printed(&mut printer, &state);
    type_text(&mut state, "then run it");
    enter(&mut state);

    let lines = printer.lines(&state);
    assert!(
        lines.iter().any(|line| line == "Queued. 1 in the queue."),
        "{lines:?}"
    );
    assert!(
        lines
            .iter()
            .all(|line| !line.contains('▄') && !line.contains('▀')),
        "{lines:?}"
    );
}

// Scenario: tool-calls > Body of a tool row > Body in the screen reader mode
#[test]
fn body_in_the_screen_reader_mode() {
    let (mut state, mut printer) = start();
    running(&mut state, "s1");
    printed(&mut printer, &state);
    tool(
        &mut state,
        "t1",
        Field::Value("cargo test".into()),
        ToolCallUpdate {
            status: Field::Value(ToolStatus::Failed),
            content: Field::Value(vec![ToolContent::Content(ContentBlock::Text(
                "error: 2 tests failed".into(),
            ))]),
            ..ToolCallUpdate::default()
        },
    );

    let lines = printer.lines(&state);
    let at = lines
        .iter()
        .position(|line| line == "Tool: cargo test \u{2014} failed")
        .expect("the status line");
    assert_eq!(lines[at + 1], "error: 2 tests failed");
}

// Scenario: transcript > Blocks that are not text > Block table
#[test]
fn an_image_and_a_resource_link_print_with_their_labels_in_the_reader() {
    let (mut state, mut printer) = start();
    update(
        &mut state,
        "s1",
        SessionUpdate::Message {
            kind: MessageKind::Agent,
            id: "m1".into(),
            content: Field::Value(vec![
                ContentBlock::Image {
                    mime_type: "image/png".into(),
                    size: 2048,
                    data: None,
                },
                ContentBlock::ResourceLink {
                    name: "spec".into(),
                    title: Some("The spec".into()),
                    description: None,
                    uri: "https://a.example/spec".into(),
                    size: Some(2048),
                    mime_type: None,
                },
            ]),
        },
    );
    running(&mut state, "s1");
    update(&mut state, "s1", report(ReportedState::Idle, None));

    let lines = printed(&mut printer, &state);
    assert!(
        lines
            .iter()
            .any(|line| line.contains("Image · image/png · 2.0 KiB")),
        "{lines:#?}"
    );
    assert!(
        lines.iter().any(|line| line.contains("The spec · 2.0 KiB")),
        "{lines:#?}"
    );
}

// Scenario: agent-catalog > Mark of an installed agent > Screen reader mode
#[test]
fn the_agent_menu_shows_installed_before_the_name_and_no_icon() {
    let mut settings = settings();
    settings.ui.icons = lott_core::settings::Icons::Nerd;
    let mut state = State::new(settings, Vec::new());
    state.open_agent_picker();
    state.set_registry_entries(vec![lott_core::catalog::RegistryEntry {
        id: "amp-acp".into(),
        name: "Amp".into(),
        version: "0.13.0".into(),
        availability: lott_core::catalog::RegistryAvailability::Binary {
            installed_version: Some("0.13.0".into()),
        },
        ..lott_core::catalog::RegistryEntry::default()
    }]);

    let menu = state.reader_menu().expect("the agent menu");

    let choice = menu
        .choices
        .iter()
        .find(|c| c.contains("Amp"))
        .expect("row");
    assert!(choice.starts_with("installed Amp"), "{choice:?}");
    assert!(
        choice.contains("0.13.0") && choice.ends_with("ready"),
        "{choice:?}"
    );
    assert!(
        !choice.contains('\u{F05E0}') && !choice.contains('●'),
        "{choice:?}"
    );
}
