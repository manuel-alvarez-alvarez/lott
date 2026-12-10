//! The scenes of the group `transcript`: each item of the timeline and each
//! state of a tool row in the main view, with the composer and the footer of
//! an idle session.

use std::time::Duration;

use lott_core::model::{
    ChildState, CompactionId, CompactionStatus, CompactionUpdate, ConfigOption, ConfigValue,
    ContentBlock, Diff, Field, FileChange, FormSchema, Location, MessageId, MessageKind, Note,
    NoteKind, Notice, OptionKind, PatchDiff, PendingRequest, PermissionOption, PermissionOutcome,
    PromptId, Question, QuestionMode, ReportedState, RequestKind, ResourceBody, SelectValue,
    SessionMessageUpdate, SessionUpdate, Severity, StateReport, StopReason, SubagentUpdate,
    TerminalExit, TerminalUpdate, TokenUse, ToolCallId, ToolCallUpdate, ToolContent, ToolKind,
    ToolStatus,
};
use lott_core::model::{Patch, SessionEvent};
use lott_core::settings::{Detail, Thoughts};
use lott_core::{AgentEvent, Event, Key, KeyCode, ShellEvent, ShellExit, State};

use super::Scene;
use super::fixture::{DIRECTORY, SESSION, Setup};

pub(super) fn scenes() -> Vec<Scene> {
    vec![
        Scene::new(
            "transcript-user-message",
            "fix the failing parser test",
            user_message,
        ),
        Scene::new("transcript-agent-markdown", "parse_expr", agent_markdown),
        Scene::new(
            "transcript-agent-streaming",
            "fn parse_expr",
            agent_streaming,
        ),
        Scene::new("transcript-code-block", "fn parse_expr", code_block),
        Scene::new("transcript-table", "Test", table),
        Scene::new("transcript-table-stacked", "Test", table_stacked),
        Scene::new("transcript-thoughts", "Thought", thoughts),
        Scene::new("transcript-tool-reads", "parser.rs", tool_reads),
        Scene::new("transcript-tool-opened", "fn parse_expr", tool_opened),
        Scene::new("transcript-tool-rows", "cargo test", tool_rows),
        Scene::new("transcript-tool-running", "cargo test", tool_running),
        Scene::new("transcript-tool-failed", "exit 101", tool_failed),
        Scene::new("transcript-tool-failed-edit", "F4 review", tool_failed_edit),
        Scene::new("transcript-tool-statuses", "Stopped", tool_statuses),
        Scene::new("transcript-tool-waits", "waits for you", tool_waits),
        Scene::new("transcript-tool-kinds", "Move", tool_kinds),
        Scene::new("transcript-tool-think", "plan", tool_think),
        Scene::new("transcript-tool-edit-diff", "src/parser.rs", tool_edit_diff),
        Scene::new("transcript-tool-new-file", "new file", tool_new_file),
        Scene::new(
            "transcript-tool-diff-cases",
            "src/parser.rs",
            tool_diff_cases,
        ),
        Scene::new(
            "transcript-tool-v2-changes",
            "src/lexer.rs",
            tool_v2_changes,
        ),
        Scene::new(
            "transcript-tool-permission-fact",
            "Reject",
            tool_permission_fact,
        ),
        Scene::new("transcript-tool-content", "unsupported", tool_content),
        Scene::new("transcript-tool-full-detail", "command:", tool_full_detail),
        Scene::new("transcript-media", "README.md", media),
        Scene::new("transcript-subagent", "Subagent", subagent),
        Scene::new("transcript-shell-command", "git status", shell_command),
        Scene::new("transcript-notes", "Warning", notes),
        Scene::new("transcript-notices", "Rate limit", notices),
        Scene::new("transcript-compaction", "Compact", compaction),
        Scene::new("transcript-turn-end", "tokens", turn_end),
        Scene::new("transcript-question-note", "Answered", question_note),
        Scene::new(
            "transcript-sticky-prompt",
            "fix the failing parser test",
            sticky_prompt,
        ),
        Scene::new("transcript-full-detail", "cargo test", full_detail),
        Scene::new("transcript-child-view", "Subagent", child_view),
        Scene::new("transcript-unsafe-text", "U+200B", unsafe_text),
        Scene::new("transcript-quiet-runs", "Ran 1 command", quiet_runs),
        Scene::new(
            "transcript-quiet-words",
            "explored 4 files, 1 search, 1 running, 1 failed",
            quiet_words,
        ),
        Scene::new("transcript-quiet-open", "cargo test", quiet_open),
        Scene::new("transcript-quiet-failed", "1 failed", quiet_failed),
        Scene::new("transcript-quiet-waits", "waits for you", quiet_waits),
    ]
}

// ---- Helpers of the group ----

/// A state with an open session and the settings of the scene, changed by `edit`.
fn session_with(setup: &Setup, edit: impl FnOnce(&mut lott_core::settings::Settings)) -> State {
    let mut state = setup.state_with(edit);
    setup.connect(&mut state);
    setup.open(&mut state);
    state
}

/// Give the session update `update` to the session of the scenes.
fn feed(setup: &Setup, state: &mut State, update: SessionUpdate) {
    feed_to(setup, state, SESSION, update);
}

fn feed_to(setup: &Setup, state: &mut State, session: &str, update: SessionUpdate) {
    setup.send(
        state,
        Event::Agent(AgentEvent::Session(SessionEvent::Update {
            session: session.into(),
            time: Some(setup.wall()),
            update,
        })),
    );
}

fn press(setup: &Setup, state: &mut State, name: &str) {
    setup.send(state, Event::Key(Key::parse(name).expect("a key name")));
}

fn chunk(kind: MessageKind, id: Option<&str>, block: ContentBlock) -> SessionUpdate {
    SessionUpdate::MessageChunk {
        kind,
        id: id.map(MessageId::from),
        block,
    }
}

fn text(value: &str) -> ContentBlock {
    ContentBlock::Text(value.into())
}

fn agent(setup: &Setup, state: &mut State, value: &str) {
    feed(setup, state, chunk(MessageKind::Agent, None, text(value)));
}

/// The user sends `value` as a prompt.
fn prompt(setup: &Setup, state: &mut State, value: &str) {
    feed(
        setup,
        state,
        SessionUpdate::PromptSent {
            prompt: PromptId(1),
            content: vec![text(value)],
        },
    );
}

fn running(setup: &Setup, state: &mut State) {
    feed(
        setup,
        state,
        SessionUpdate::State(StateReport {
            state: ReportedState::Running,
            stop_reason: None,
            background: None,
        }),
    );
}

/// A tool call with `edit` on the update.
fn call(
    setup: &Setup,
    state: &mut State,
    id: &str,
    title: &str,
    kind: ToolKind,
    status: ToolStatus,
    edit: impl FnOnce(&mut ToolCallUpdate),
) {
    let mut call = ToolCallUpdate {
        id: ToolCallId::from(id),
        title: Field::Value(title.into()),
        kind: Field::Value(kind),
        status: Field::Value(status),
        ..ToolCallUpdate::default()
    };
    edit(&mut call);
    feed(setup, state, SessionUpdate::ToolCall(Box::new(call)));
}

fn location(path: &str) -> Field<Vec<Location>> {
    Field::Value(vec![Location {
        path: format!("{DIRECTORY}/{path}").into(),
        line: None,
    }])
}

fn text_content(value: &str) -> Field<Vec<ToolContent>> {
    Field::Value(vec![ToolContent::Content(text(value))])
}

fn read(setup: &Setup, state: &mut State, id: &str, path: &str, status: ToolStatus) {
    call(
        setup,
        state,
        id,
        &format!("Read {path}"),
        ToolKind::Read,
        status,
        |call| {
            call.locations = location(path);
        },
    );
}

/// A display terminal `id` of `command` with `lines` of output, and its exit code.
fn terminal(setup: &Setup, state: &mut State, id: &str, lines: &[String], exit: Option<i32>) {
    let mut output = lines.join("\n");
    output.push('\n');
    feed(
        setup,
        state,
        SessionUpdate::Terminal(TerminalUpdate {
            id: id.into(),
            command: Field::Value("cargo test".into()),
            output: Field::Value(output.into_bytes()),
            exit: match exit {
                Some(code) => Field::Value(TerminalExit {
                    code: Some(code),
                    signal: None,
                }),
                None => Field::Keep,
            },
            ..TerminalUpdate::default()
        }),
    );
}

fn numbered(prefix: &str, count: usize) -> Vec<String> {
    (1..=count).map(|n| format!("{prefix}{n}")).collect()
}

fn permission_options() -> Vec<PermissionOption> {
    vec![
        PermissionOption {
            id: "allow".into(),
            name: "Allow".into(),
            kind: OptionKind::AllowOnce,
        },
        PermissionOption {
            id: "reject".into(),
            name: "Reject".into(),
            kind: OptionKind::RejectOnce,
        },
    ]
}

/// A function in Rust, as a fenced code block.
fn rust_block() -> String {
    [
        "```rust",
        "fn parse_expr(input: &str) -> Result<Expr, ParseError> {",
        "    let tokens = lex(input)?;",
        "    // Parse the tokens with one token of look-ahead.",
        "    let mut parser = Parser::new(tokens);",
        "    parser.expr(0)",
        "}",
        "```",
    ]
    .join("\n")
}

// ---- Messages ----

fn user_message(setup: &Setup) -> State {
    let mut state = setup.session();
    feed(
        setup,
        &mut state,
        SessionUpdate::PromptSent {
            prompt: PromptId(1),
            content: vec![
                text("fix the failing parser test\n\nIt fails since the last change of the lexer."),
                ContentBlock::ResourceLink {
                    name: "parser.rs".into(),
                    title: None,
                    description: None,
                    uri: format!("file://{DIRECTORY}/src/parser.rs"),
                    size: None,
                    mime_type: None,
                },
                ContentBlock::Image {
                    mime_type: "image/png".into(),
                    size: 48_213,
                    data: None,
                },
            ],
        },
    );
    state
}

fn agent_markdown(setup: &Setup) -> State {
    let mut state = setup.session();
    agent(
        setup,
        &mut state,
        "## The cause\n\n\
         The function `parse_expr` reads one token too far. It is **not** a lexer fault, and \
         the *old* test hid it. See [the notes](https://example.com/notes).\n\n\
         - Stop at the closing bracket.\n\
         - Keep the position of the last token.\n\
         - Add a test for `1 + (2`.\n\n\
         > A parser that reads ahead must give the token back.\n",
    );
    state
}

fn agent_streaming(setup: &Setup) -> State {
    let mut state = setup.session();
    running(setup, &mut state);
    agent(
        setup,
        &mut state,
        "I change the loop of the parser:\n\n```rust\nfn parse_expr(input: &str) -> Expr {\n    let mut left = atom(input);\n    while let Some(op) = peek(input) {",
    );
    state
}

fn code_block(setup: &Setup) -> State {
    let mut state = setup.session();
    agent(
        setup,
        &mut state,
        &format!(
            "This is the new function:\n\n{}\n\nIt stops at the first error.",
            rust_block()
        ),
    );
    state
}

fn table(setup: &Setup) -> State {
    let mut state = setup.session();
    agent(
        setup,
        &mut state,
        "| Test | Result | Time |\n| --- | --- | --- |\n| parses_a_sum | passed | 0.2 s |\n| parses_a_group | failed | 1.4 s |\n| rejects_a_bare_operator | passed | 0.1 s |\n",
    );
    state
}

fn table_stacked(setup: &Setup) -> State {
    let mut state = setup.session();
    let headers = [
        "Test case",
        "Source",
        "Line no",
        "Column",
        "Severity",
        "Rule id",
        "Expected",
        "Actual",
        "Elapsed",
        "Retries",
        "Owner",
        "Outcome",
    ];
    let rows = [
        [
            "parses_a_group",
            "parser.rs",
            "88",
            "14",
            "error",
            "group",
            "token",
            "end",
            "1.4 s",
            "2",
            "lexer",
            "failed",
        ],
        [
            "rejects_a_bare_operator",
            "parser.rs",
            "120",
            "3",
            "error",
            "unary",
            "operand",
            "plus",
            "0.1 s",
            "0",
            "parser",
            "passed",
        ],
    ];
    let line = |cells: &[&str]| format!("| {} |\n", cells.join(" | "));
    let mut markdown = line(&headers);
    markdown.push_str(&line(&["---"; 12]));
    for row in &rows {
        markdown.push_str(&line(row));
    }
    agent(setup, &mut state, &markdown);
    state
}

fn thoughts(setup: &Setup) -> State {
    let mut state = session_with(setup, |settings| {
        settings.transcript.thoughts = Thoughts::Folded;
    });
    let at = |seconds: u64| setup.now() + Duration::from_secs(seconds);
    state.update_at(
        Event::Agent(AgentEvent::Session(SessionEvent::Update {
            session: SESSION.into(),
            time: Some(setup.wall()),
            update: SessionUpdate::State(StateReport {
                state: ReportedState::Running,
                stop_reason: None,
                background: None,
            }),
        })),
        at(0),
    );
    let thought = |state: &mut State, id: &str, value: &str, seconds: u64| {
        state.update_at(
            Event::Agent(AgentEvent::Session(SessionEvent::Update {
                session: SESSION.into(),
                time: Some(setup.wall()),
                update: chunk(MessageKind::Thought, Some(id), text(value)),
            })),
            at(seconds),
        );
    };
    thought(&mut state, "k1", "Read the failing test first\n", 0);
    thought(&mut state, "k1", "The error comes from the group rule", 7);
    state.update_at(
        Event::Agent(AgentEvent::Session(SessionEvent::Update {
            session: SESSION.into(),
            time: Some(setup.wall()),
            update: chunk(
                MessageKind::Agent,
                Some("m1"),
                text("I look at the group rule."),
            ),
        })),
        at(8),
    );
    thought(
        &mut state,
        "k2",
        "The loop reads one token too far.\nI add a check before the read.",
        9,
    );
    state.update_at(
        Event::Agent(AgentEvent::Session(SessionEvent::Update {
            session: SESSION.into(),
            time: Some(setup.wall()),
            update: chunk(MessageKind::Agent, Some("m2"), text("The fix is small.")),
        })),
        at(12),
    );
    // Open the second thought in the viewer, and go back to the main view.
    press(setup, &mut state, "f3");
    press(setup, &mut state, "k");
    press(setup, &mut state, "enter");
    press(setup, &mut state, "q");
    state
}

// ---- Tool rows ----

/// A completed read, search and fetch, each on its own tool row, and a read
/// in progress.
fn tool_reads(setup: &Setup) -> State {
    let mut state = setup.session();
    running(setup, &mut state);
    read(
        setup,
        &mut state,
        "a",
        "src/lexer.rs",
        ToolStatus::Completed,
    );
    call(
        setup,
        &mut state,
        "b",
        "Search parse_expr",
        ToolKind::Search,
        ToolStatus::Completed,
        |_| {},
    );
    call(
        setup,
        &mut state,
        "c",
        "Fetch https://docs.rs/nom",
        ToolKind::Fetch,
        ToolStatus::Completed,
        |_| {},
    );
    read(
        setup,
        &mut state,
        "d",
        "src/parser.rs",
        ToolStatus::InProgress,
    );
    state
}

/// A folded command row, and a read row that the viewer opened: its text
/// content, its location and its raw input show.
fn tool_opened(setup: &Setup) -> State {
    let mut state = session_with(setup, |_| {});
    call(
        setup,
        &mut state,
        "x1",
        "cargo build",
        ToolKind::Execute,
        ToolStatus::Completed,
        |_| {},
    );
    call(
        setup,
        &mut state,
        "r1",
        "Read src/parser.rs",
        ToolKind::Read,
        ToolStatus::Completed,
        |call| {
            call.locations = location("src/parser.rs");
            call.content = Field::Value(vec![ToolContent::Content(text(
                "fn parse_expr(input: &str) -> Expr {\n    let mut left = atom(input);\n    left\n}",
            ))]);
            call.raw_input = Field::Value(r#"{"path":"src/parser.rs"}"#.into());
        },
    );
    // The viewer opens on the read: `Enter` opens it in the main view.
    press(setup, &mut state, "f3");
    press(setup, &mut state, "enter");
    press(setup, &mut state, "q");
    state
}

/// The story of a turn: the tool rows of an edit and a test run.
fn story(setup: &Setup, state: &mut State) {
    prompt(setup, state, "fix the failing parser test");
    story_reads(setup, state);
    story_failed_run(setup, state);
    story_fix(setup, state);
}

/// The reads and the search of the story.
fn story_reads(setup: &Setup, state: &mut State) {
    read(setup, state, "r1", "src/parser.rs", ToolStatus::Completed);
    read(setup, state, "r2", "tests/parser.rs", ToolStatus::Completed);
    call(
        setup,
        state,
        "s1",
        "Search parse_expr",
        ToolKind::Search,
        ToolStatus::Completed,
        |_| {},
    );
}

/// The test run of the story that fails.
fn story_failed_run(setup: &Setup, state: &mut State) {
    call(
        setup,
        state,
        "x1",
        "cargo test",
        ToolKind::Execute,
        ToolStatus::Failed,
        |call| {
            call.content = Field::Value(vec![ToolContent::Terminal("term1".into())]);
        },
    );
    terminal(
        setup,
        state,
        "term1",
        &[
            "running 12 tests".into(),
            "test parses_a_group ... FAILED".into(),
            "test result: FAILED. 11 passed; 1 failed".into(),
        ],
        Some(101),
    );
}

/// The edit of the story and the test run that passes.
fn story_fix(setup: &Setup, state: &mut State) {
    call(
        setup,
        state,
        "e1",
        "Edit src/parser.rs",
        ToolKind::Edit,
        ToolStatus::Completed,
        |call| {
            call.locations = location("src/parser.rs");
            call.content = Field::Value(vec![ToolContent::Diff(parser_diff())]);
        },
    );
    call(
        setup,
        state,
        "x2",
        "cargo test",
        ToolKind::Execute,
        ToolStatus::Completed,
        |call| {
            call.content = Field::Value(vec![ToolContent::Terminal("term2".into())]);
        },
    );
    terminal(
        setup,
        state,
        "term2",
        &[
            "running 12 tests".into(),
            "test result: ok. 12 passed; 0 failed".into(),
        ],
        Some(0),
    );
}

fn parser_diff() -> Diff {
    Diff {
        path: format!("{DIRECTORY}/src/parser.rs").into(),
        old_text: Some(
            "fn parse_expr(input: &str) -> Expr {\n    let mut left = atom(input);\n    while let Some(op) = peek(input) {\n        let right = atom(input);\n        left = Expr::binary(op, left, right);\n    }\n    left\n}\n".into(),
        ),
        new_text:
            "fn parse_expr(input: &str) -> Expr {\n    let mut left = atom(input);\n    while let Some(op) = peek(input) {\n        advance(input);\n        let right = parse_expr_with(input, op.precedence());\n        left = Expr::binary(op, left, right);\n    }\n    left\n}\n".into(),
    }
}

/// The tool rows of a turn: a tool row for each read, the edit with its
/// counts, and the test run that runs with its last output rows.
pub(super) fn tool_rows(setup: &Setup) -> State {
    let mut state = session_with(setup, |_| {});
    prompt(setup, &mut state, "fix the failing parser test");
    running(setup, &mut state);
    story_reads(setup, &mut state);
    call(
        setup,
        &mut state,
        "e1",
        "Edit src/parser.rs",
        ToolKind::Edit,
        ToolStatus::Completed,
        |call| {
            call.locations = location("src/parser.rs");
            call.content = Field::Value(vec![ToolContent::Diff(parser_diff())]);
        },
    );
    call(
        setup,
        &mut state,
        "x1",
        "cargo test",
        ToolKind::Execute,
        ToolStatus::InProgress,
        |call| {
            call.content = Field::Value(vec![ToolContent::Terminal("term1".into())]);
        },
    );
    terminal(
        setup,
        &mut state,
        "term1",
        &[
            "running 12 tests".into(),
            "test parses_a_group ... ok".into(),
            "test parses_a_number ... ok".into(),
        ],
        None,
    );
    state
}

fn tool_running(setup: &Setup) -> State {
    let mut state = setup.session();
    running(setup, &mut state);
    call(
        setup,
        &mut state,
        "x1",
        "cargo test",
        ToolKind::Execute,
        ToolStatus::InProgress,
        |call| {
            call.content = Field::Value(vec![ToolContent::Terminal("term1".into())]);
        },
    );
    terminal(setup, &mut state, "term1", &numbered("test case_", 9), None);
    state
}

fn tool_failed(setup: &Setup) -> State {
    let mut state = setup.session();
    call(
        setup,
        &mut state,
        "x1",
        "cargo test",
        ToolKind::Execute,
        ToolStatus::Failed,
        |call| {
            call.content = Field::Value(vec![ToolContent::Terminal("term1".into())]);
        },
    );
    let mut lines = numbered("test case_", 24);
    lines.push("error: test failed, to rerun pass `--lib`".into());
    terminal(setup, &mut state, "term1", &lines, Some(101));
    state
}

/// A failed edit in compact detail: its diff, cut by a small
/// `transcript.diff_lines` so that the frame shows the review row, and then
/// its error text.
fn tool_failed_edit(setup: &Setup) -> State {
    let mut state = session_with(setup, |settings| settings.transcript.diff_lines = 6);
    let old: String = (1..=14)
        .map(|n| format!("    let value_{n} = read_value({n});\n"))
        .collect();
    let new: String = (1..=14)
        .map(|n| {
            if n % 3 == 0 {
                format!("    let value_{n} = read_checked_value({n})?;\n")
            } else {
                format!("    let value_{n} = read_value({n});\n")
            }
        })
        .collect();
    call(
        setup,
        &mut state,
        "e1",
        "Edit src/parser.rs",
        ToolKind::Edit,
        ToolStatus::Failed,
        |call| {
            call.locations = location("src/parser.rs");
            call.content = Field::Value(vec![
                ToolContent::Diff(Diff {
                    path: format!("{DIRECTORY}/src/parser.rs").into(),
                    old_text: Some(old),
                    new_text: new,
                }),
                ToolContent::Content(text("The old text is not in src/parser.rs")),
            ]);
        },
    );
    state
}

fn tool_statuses(setup: &Setup) -> State {
    let mut state = setup.session();
    // The turn ends on an open call: it gets the local status `stopped`.
    call(
        setup,
        &mut state,
        "t7",
        "Stopped call",
        ToolKind::Execute,
        ToolStatus::InProgress,
        |_| {},
    );
    feed(setup, &mut state, SessionUpdate::StaleToolCalls);
    for (id, title, status) in [
        ("t1", "Pending call", ToolStatus::Pending),
        ("t2", "In progress call", ToolStatus::InProgress),
        ("t3", "Paused call", ToolStatus::Paused),
        ("t4", "Completed call", ToolStatus::Completed),
        ("t5", "Failed call", ToolStatus::Failed),
        ("t6", "Cancelled call", ToolStatus::Cancelled),
    ] {
        call(
            setup,
            &mut state,
            id,
            title,
            ToolKind::Execute,
            status,
            |_| {},
        );
    }
    state
}

fn tool_waits(setup: &Setup) -> State {
    let mut state = setup.session();
    running(setup, &mut state);
    call(
        setup,
        &mut state,
        "x1",
        "rm -rf target",
        ToolKind::Execute,
        ToolStatus::Pending,
        |_| {},
    );
    feed(
        setup,
        &mut state,
        SessionUpdate::RequestWaiting(PendingRequest {
            id: "p1".into(),
            kind: RequestKind::Permission {
                tool_call: Some("x1".into()),
                options: permission_options(),
                details: None,
            },
        }),
    );
    state
}

fn tool_kinds(setup: &Setup) -> State {
    let mut state = setup.session();
    for (id, title, kind) in [
        ("k1", "Delete old.rs", ToolKind::Delete),
        ("k2", "Move lexer.rs", ToolKind::Move),
        ("k3", "Other work", ToolKind::Other),
        ("k4", "Unknown work", ToolKind::Unknown("teleport".into())),
    ] {
        call(
            setup,
            &mut state,
            id,
            title,
            kind,
            ToolStatus::Completed,
            |_| {},
        );
    }
    state
}

fn tool_think(setup: &Setup) -> State {
    let mut state = setup.session();
    running(setup, &mut state);
    call(
        setup,
        &mut state,
        "t1",
        "Think about the fix",
        ToolKind::Think,
        ToolStatus::Completed,
        |call| {
            call.content = text_content(
                "The loop reads one token too far.\nA check before the read is enough.",
            );
        },
    );
    feed(
        setup,
        &mut state,
        SessionUpdate::ConfigOptions(vec![ConfigOption {
            id: "mode".into(),
            name: "Mode".into(),
            description: None,
            category: Some("mode".into()),
            value: ConfigValue::Select {
                current: "code".into(),
                values: ["Plan", "Code"]
                    .into_iter()
                    .map(|name| SelectValue {
                        id: name.to_lowercase(),
                        name: name.into(),
                        description: None,
                        group: None,
                    })
                    .collect(),
            },
        }]),
    );
    call(
        setup,
        &mut state,
        "t2",
        "Switch to plan",
        ToolKind::SwitchMode,
        ToolStatus::InProgress,
        |call| {
            call.content = text_content("plan");
        },
    );
    state
}

fn tool_edit_diff(setup: &Setup) -> State {
    let mut state = session_with(setup, |settings| settings.transcript.detail = Detail::Full);
    let old: String = (1..=14)
        .map(|n| format!("    let value_{n} = read_value({n});\n"))
        .collect();
    let new: String = (1..=14)
        .map(|n| {
            if n % 3 == 0 {
                format!("    let value_{n} = read_checked_value({n})?;\n")
            } else {
                format!("    let value_{n} = read_value({n});\n")
            }
        })
        .collect();
    call(
        setup,
        &mut state,
        "e1",
        "Edit src/parser.rs",
        ToolKind::Edit,
        ToolStatus::Completed,
        |call| {
            call.locations = location("src/parser.rs");
            call.content = Field::Value(vec![ToolContent::Diff(Diff {
                path: format!("{DIRECTORY}/src/parser.rs").into(),
                old_text: Some(old),
                new_text: new,
            })]);
        },
    );
    state
}

fn tool_new_file(setup: &Setup) -> State {
    let mut state = setup.session();
    call(
        setup,
        &mut state,
        "w1",
        "Write src/token.rs",
        ToolKind::Edit,
        ToolStatus::Completed,
        |call| {
            call.locations = location("src/token.rs");
            call.content = Field::Value(vec![ToolContent::Diff(Diff {
                path: format!("{DIRECTORY}/src/token.rs").into(),
                old_text: None,
                new_text: "pub enum Token {\n    Number(f64),\n    Plus,\n    Minus,\n}\n".into(),
            })]);
        },
    );
    state
}

fn tool_diff_cases(setup: &Setup) -> State {
    let mut state = session_with(setup, |settings| settings.transcript.detail = Detail::Full);
    let path = |name: &str| format!("{DIRECTORY}/{name}");
    call(
        setup,
        &mut state,
        "d1",
        "Edit src/parser.rs",
        ToolKind::Edit,
        ToolStatus::Completed,
        |call| {
            call.content = Field::Value(vec![ToolContent::Diff(Diff {
                path: path("src/parser.rs").into(),
                old_text: Some("fn same() {}\n".into()),
                new_text: "fn same() {}\n".into(),
            })]);
        },
    );
    call(
        setup,
        &mut state,
        "d2",
        "Edit src/big.rs",
        ToolKind::Edit,
        ToolStatus::Completed,
        |call| {
            call.content = Field::Value(vec![ToolContent::Diff(Diff {
                path: path("src/big.rs").into(),
                old_text: None,
                new_text: "let x = 1;\n".repeat(100_000),
            })]);
        },
    );
    call(
        setup,
        &mut state,
        "d3",
        "Edit src/parser.rs",
        ToolKind::Edit,
        ToolStatus::Failed,
        |call| {
            call.content = Field::Value(vec![ToolContent::Diff(parser_diff())]);
        },
    );
    state
}

fn tool_v2_changes(setup: &Setup) -> State {
    let mut state = session_with(setup, |settings| settings.transcript.detail = Detail::Full);
    let change = |operation: &str, path: &str, old: Option<&str>| FileChange {
        operation: operation.into(),
        path: path.into(),
        old_path: old.map(Into::into),
        file_type: None,
        mime_type: None,
    };
    call(
        setup,
        &mut state,
        "p1",
        "Apply the patch",
        ToolKind::Edit,
        ToolStatus::Completed,
        |call| {
            call.content = Field::Value(vec![ToolContent::Patch(PatchDiff {
            changes: vec![
                change("add", "src/token.rs", None),
                change("modify", "src/lexer.rs", None),
                change("move", "src/syntax.rs", Some("src/ast.rs")),
            ],
            patch: Some(Patch {
                format: "git_patch".into(),
                text: "--- a/src/lexer.rs\n+++ b/src/lexer.rs\n@@ -1,3 +1,3 @@\n fn lex() {\n-    old();\n+    new();\n }\n".into(),
            }),
        })]);
        },
    );
    state
}

fn tool_permission_fact(setup: &Setup) -> State {
    let mut state = setup.session();
    call(
        setup,
        &mut state,
        "x1",
        "Reject stale lock: rm -f .lock",
        ToolKind::Execute,
        ToolStatus::Failed,
        |_| {},
    );
    feed(
        setup,
        &mut state,
        SessionUpdate::PermissionAnswered {
            tool_call: "x1".into(),
            outcome: PermissionOutcome::Selected {
                name: "Reject".into(),
                kind: OptionKind::RejectOnce,
            },
        },
    );
    state
}

fn tool_content(setup: &Setup) -> State {
    let mut state = session_with(setup, |settings| settings.transcript.detail = Detail::Full);
    call(
        setup,
        &mut state,
        "c1",
        "Inspect the result",
        ToolKind::Other,
        ToolStatus::Completed,
        |call| {
            call.content = Field::Value(vec![
                ToolContent::Content(text("The build wrote 3 files.")),
                ToolContent::Content(ContentBlock::Image {
                    mime_type: "image/png".into(),
                    size: 2048,
                    data: None,
                }),
                ToolContent::Content(ContentBlock::Audio {
                    mime_type: "audio/wav".into(),
                    size: 4096,
                    data: None,
                }),
                ToolContent::Content(ContentBlock::ResourceLink {
                    name: "spec".into(),
                    title: Some("The spec".into()),
                    description: None,
                    uri: "https://example.com/spec".into(),
                    size: Some(2048),
                    mime_type: None,
                }),
                ToolContent::Content(ContentBlock::Resource {
                    uri: format!("file://{DIRECTORY}/notes.txt"),
                    mime_type: None,
                    body: ResourceBody::Text("first line\nsecond line".into()),
                }),
                ToolContent::Terminal("empty".into()),
                ToolContent::Unsupported {
                    type_name: "unsupported".into(),
                },
            ]);
        },
    );
    feed(
        setup,
        &mut state,
        SessionUpdate::Terminal(TerminalUpdate {
            id: "empty".into(),
            command: Field::Value("true".into()),
            ..TerminalUpdate::default()
        }),
    );
    state
}

fn tool_full_detail(setup: &Setup) -> State {
    let mut state = session_with(setup, |settings| settings.transcript.detail = Detail::Full);
    call(
        setup,
        &mut state,
        "x1",
        "Run the tests",
        ToolKind::Execute,
        ToolStatus::Completed,
        |call| {
            call.raw_input = Field::Value(
            r#"{"command":"cargo test","timeout":120,"description":"Run the tests of the parser"}"#.into(),
        );
            call.raw_output = Field::Value(r#"{"exit":0,"output":"12 passed"}"#.into());
        },
    );
    state
}

// ---- Media, subagents, shell ----

fn media(setup: &Setup) -> State {
    let mut state = setup.session();
    for block in [
        text("The checks wrote these files:"),
        ContentBlock::Image {
            mime_type: "image/png".into(),
            size: 2048,
            data: None,
        },
        ContentBlock::Audio {
            mime_type: "audio/wav".into(),
            size: 4096,
            data: None,
        },
        ContentBlock::ResourceLink {
            name: "README.md".into(),
            title: None,
            description: None,
            uri: format!("file://{DIRECTORY}/README.md"),
            size: Some(2048),
            mime_type: None,
        },
    ] {
        feed(
            setup,
            &mut state,
            chunk(MessageKind::Agent, Some("m1"), block),
        );
    }
    state
}

fn subagent(setup: &Setup) -> State {
    let mut state = setup.session();
    running(setup, &mut state);
    let child = |state: &mut State, seconds: u64, edit: &dyn Fn(&mut SubagentUpdate)| {
        let mut update = SubagentUpdate {
            session: "c1".into(),
            title: Field::Value("Explore".into()),
            ..SubagentUpdate::default()
        };
        edit(&mut update);
        state.update_at(
            Event::Agent(AgentEvent::Session(SessionEvent::Update {
                session: SESSION.into(),
                time: Some(setup.wall()),
                update: SessionUpdate::Subagent(Box::new(update)),
            })),
            setup.now() + Duration::from_secs(seconds),
        );
    };
    let reported = |state| {
        Field::Value(ChildState {
            state,
            stop_reason: None,
        })
    };
    child(&mut state, 0, &|u| {
        u.description = Field::Value("Find the callers of parse_expr".into());
        u.state = reported(ReportedState::Running);
    });
    feed_to(
        setup,
        &mut state,
        "c1",
        SessionUpdate::ToolCall(Box::new(ToolCallUpdate {
            id: "ct1".into(),
            title: Field::Value("Run".into()),
            kind: Field::Value(ToolKind::Execute),
            status: Field::Value(ToolStatus::InProgress),
            content: Field::Value(vec![ToolContent::Terminal("cterm".into())]),
            ..ToolCallUpdate::default()
        })),
    );
    feed_to(
        setup,
        &mut state,
        "c1",
        SessionUpdate::Terminal(TerminalUpdate {
            id: "cterm".into(),
            command: Field::Value("rg parse_expr".into()),
            ..TerminalUpdate::default()
        }),
    );
    child(&mut state, 42, &|u| u.state = reported(ReportedState::Idle));
    feed(
        setup,
        &mut state,
        SessionUpdate::SessionMessage(Box::new(SessionMessageUpdate {
            id: "sm1".into(),
            sender: Field::Value("c1".into()),
            recipient: Field::Value(SESSION.into()),
            content: Field::Value(vec![text("Two callers: the group rule and the tests.")]),
            ..SessionMessageUpdate::default()
        })),
    );
    // A second child still works: its act row shows, and the subagents row.
    feed(
        setup,
        &mut state,
        SessionUpdate::Subagent(Box::new(SubagentUpdate {
            session: "c2".into(),
            title: Field::Value("Review".into()),
            description: Field::Value("Check the change".into()),
            state: reported(ReportedState::Running),
            ..SubagentUpdate::default()
        })),
    );
    feed_to(
        setup,
        &mut state,
        "c2",
        SessionUpdate::ToolCall(Box::new(ToolCallUpdate {
            id: "ct2".into(),
            title: Field::Value("Run".into()),
            kind: Field::Value(ToolKind::Execute),
            status: Field::Value(ToolStatus::InProgress),
            content: Field::Value(vec![ToolContent::Terminal("cterm2".into())]),
            ..ToolCallUpdate::default()
        })),
    );
    feed_to(
        setup,
        &mut state,
        "c2",
        SessionUpdate::Terminal(TerminalUpdate {
            id: "cterm2".into(),
            command: Field::Value("cargo test".into()),
            ..TerminalUpdate::default()
        }),
    );
    state
}

fn shell_command(setup: &Setup) -> State {
    let mut state = setup.session();
    let run = |state: &mut State, command: &str| -> u64 {
        for c in format!("!{command}").chars() {
            setup.send(state, Event::Key(Key::plain(KeyCode::Char(c))));
        }
        press(setup, state, "enter");
        match state.take_shell_requests().as_slice() {
            [lott_core::ShellRequest::Start { id, .. }] => *id,
            other => panic!("one start request expected, got {other:?}"),
        }
    };
    let first = run(&mut state, "git status");
    setup.send(
        &mut state,
        Event::Shell(ShellEvent::Output {
            id: first,
            bytes: b"On branch main\nnothing to commit, working tree clean\n".to_vec(),
        }),
    );
    setup.send(
        &mut state,
        Event::Shell(ShellEvent::Ended {
            id: first,
            exit: ShellExit::Code(0),
            duration: Duration::from_millis(80),
        }),
    );
    let missing = run(&mut state, "nosuchshell --version");
    setup.send(
        &mut state,
        Event::Shell(ShellEvent::NotStarted {
            id: missing,
            error: "No such file or directory (os error 2)".into(),
        }),
    );
    let build = run(&mut state, "cargo build");
    setup.send(
        &mut state,
        Event::Shell(ShellEvent::Output {
            id: build,
            bytes: b"   Compiling parser v0.1.0\n".to_vec(),
        }),
    );
    state
}

// ---- Notes, notices, compaction, turn end ----

fn note(setup: &Setup, state: &mut State, kind: NoteKind, value: &str) {
    feed(
        setup,
        state,
        SessionUpdate::Note(Note {
            kind,
            text: value.into(),
        }),
    );
}

fn notes(setup: &Setup) -> State {
    let mut state = setup.session();
    note(
        setup,
        &mut state,
        NoteKind::Information,
        "Session saved to ~/work/parser",
    );
    note(
        setup,
        &mut state,
        NoteKind::Warning,
        "Warning: the agent changed the model",
    );
    note(
        setup,
        &mut state,
        NoteKind::Error,
        "Error: the agent did not answer",
    );
    // A request error comes from the agent through the connection.
    setup.send(
        &mut state,
        Event::Agent(AgentEvent::SessionError {
            session: SESSION.into(),
            text: "Error -32602: unknown value".into(),
        }),
    );
    state
}

fn notices(setup: &Setup) -> State {
    let mut state = setup.session();
    for (severity, title, description) in [
        (
            Severity::Info,
            "Model changed",
            Some("The agent now uses a smaller model."),
        ),
        (
            Severity::Warning,
            "Rate limit",
            Some("The agent waits 30 s before the next call."),
        ),
        (Severity::Error, "Rate limit exceeded", None),
    ] {
        feed(
            setup,
            &mut state,
            SessionUpdate::Notice(Notice {
                severity,
                title: title.into(),
                description: description.map(Into::into),
            }),
        );
    }
    state
}

fn compaction(setup: &Setup) -> State {
    let mut state = setup.session();
    let update = |id: &str, status, error: Option<&str>, summary: Option<&str>| {
        SessionUpdate::Compaction(CompactionUpdate {
            id: CompactionId::from(id),
            status: Field::Value(status),
            summary: summary.map_or(Field::Keep, |s| Field::Value(vec![text(s)])),
            error: error.map_or(Field::Keep, |e| Field::Value(e.into())),
        })
    };
    feed(
        setup,
        &mut state,
        update(
            "c1",
            CompactionStatus::Completed,
            None,
            Some("The user fixes the parser.\n\n- The group rule reads one token too far."),
        ),
    );
    feed(
        setup,
        &mut state,
        update("c2", CompactionStatus::Failed, Some("too large"), None),
    );
    feed(
        setup,
        &mut state,
        update("c3", CompactionStatus::InProgress, None, None),
    );
    state
}

fn turn_end(setup: &Setup) -> State {
    let mut state = setup.session();
    let at = |seconds: u64| setup.now() + Duration::from_secs(seconds);
    let report = |state: &mut State, reported: ReportedState, stop, seconds| {
        state.update_at(
            Event::Agent(AgentEvent::Session(SessionEvent::Update {
                session: SESSION.into(),
                time: Some(setup.wall()),
                update: SessionUpdate::State(StateReport {
                    state: reported,
                    stop_reason: stop,
                    background: None,
                }),
            })),
            at(seconds),
        );
    };
    report(&mut state, ReportedState::Running, None, 0);
    agent(
        setup,
        &mut state,
        "The test passes now. The run used few tokens.",
    );
    feed(
        setup,
        &mut state,
        SessionUpdate::TurnUsage(TokenUse {
            input: Some(12_345),
            output: Some(950),
            total: 13_295,
            thought: None,
            cached_read: None,
            cached_write: None,
        }),
    );
    report(
        &mut state,
        ReportedState::Idle,
        Some(StopReason::EndTurn),
        42,
    );
    report(&mut state, ReportedState::Running, None, 50);
    report(
        &mut state,
        ReportedState::Idle,
        Some(StopReason::Refusal),
        53,
    );
    // The agent does not take the prompt of an idle session.
    feed(
        setup,
        &mut state,
        SessionUpdate::PromptSent {
            prompt: PromptId(2),
            content: vec![text("delete the build directory")],
        },
    );
    feed(
        setup,
        &mut state,
        SessionUpdate::PromptNotSent {
            prompt: PromptId(2),
            cause: "The agent is not ready".into(),
        },
    );
    state
}

fn question_note(setup: &Setup) -> State {
    let mut state = setup.session();
    prompt(setup, &mut state, "run the tests");
    running(setup, &mut state);
    agent(setup, &mut state, "I need to know one thing first.");
    feed(
        setup,
        &mut state,
        SessionUpdate::RequestWaiting(PendingRequest {
            id: "q1".into(),
            kind: RequestKind::Question(Box::new(Question {
                message: "Run the slow tests too?".into(),
                mode: QuestionMode::Form(FormSchema::default()),
                tool_call: None,
                complete: false,
            })),
        }),
    );
    // The user sends the empty form. The dialog ignores a key for its first 400 ms.
    state.update_at(
        Event::Key(Key::parse("enter").expect("a key name")),
        setup.now() + Duration::from_millis(500),
    );
    state
}

// ---- Views ----

fn sticky_prompt(setup: &Setup) -> State {
    let mut state = setup.session();
    prompt(setup, &mut state, "fix the failing parser test");
    let answer: Vec<String> = (1..=30)
        .map(|n| format!("Step {n}: read the rule, check the token and keep the position."))
        .collect();
    agent(setup, &mut state, &answer.join("\n\n"));
    press(setup, &mut state, "pageup");
    press(setup, &mut state, "pageup");
    // New items arrive while the user reads: the row of new items shows.
    agent(setup, &mut state, "\n\nThe last step is the test.");
    call(
        setup,
        &mut state,
        "x1",
        "cargo test",
        ToolKind::Execute,
        ToolStatus::Completed,
        |_| {},
    );
    state
}

fn full_detail(setup: &Setup) -> State {
    let mut state = session_with(setup, |_| {});
    story(setup, &mut state);
    press(setup, &mut state, "ctrl+o");
    state
}

fn child_view(setup: &Setup) -> State {
    let mut state = subagent(setup);
    feed_to(
        setup,
        &mut state,
        "c1",
        chunk(
            MessageKind::User,
            None,
            text("Find the callers of parse_expr"),
        ),
    );
    feed_to(
        setup,
        &mut state,
        "c1",
        chunk(MessageKind::Agent, None, text("I search the tree with rg.")),
    );
    read(
        setup,
        &mut state,
        "ct2",
        "src/parser.rs",
        ToolStatus::Completed,
    );
    setup.send(
        &mut state,
        Event::Run(lott_core::action::action("subagent.view").expect("an action")),
    );
    press(setup, &mut state, "enter");
    state
}

fn unsafe_text(setup: &Setup) -> State {
    let mut state = setup.session();
    call(
        setup,
        &mut state,
        "x1",
        "rm -rf \u{202e}/ sdrawkcab",
        ToolKind::Execute,
        ToolStatus::Completed,
        |_| {},
    );
    agent(
        setup,
        &mut state,
        &format!(
            "The link [the docs](https://exa\u{200b}mple.com) and pass\u{200b}word hide a character.\n\ncolumns:\tone\ttwo\n\n{}",
            "A long line of text with no break for the reader, as an agent can write it, "
                .repeat(4)
        ),
    );
    state
}

// ---- The quiet look ----

/// A state with an open session in quiet detail.
fn quiet_session(setup: &Setup) -> State {
    session_with(setup, |settings| settings.transcript.detail = Detail::Quiet)
}

/// The story in quiet detail, with a message between its runs.
fn quiet_runs(setup: &Setup) -> State {
    let mut state = quiet_session(setup);
    prompt(setup, &mut state, "fix the failing parser test");
    agent(setup, &mut state, "I read the parser and its test.");
    story_reads(setup, &mut state);
    agent(setup, &mut state, "I run the tests to see the failure.");
    story_failed_run(setup, &mut state);
    agent(
        setup,
        &mut state,
        "The loop does not advance. I correct it and run the tests again.",
    );
    story_fix(setup, &mut state);
    agent(setup, &mut state, "All 12 tests pass.");
    state
}

/// One run with 2 edits, 3 commands, 4 reads and 1 search: one read runs and
/// one command failed.
fn quiet_words(setup: &Setup) -> State {
    let mut state = quiet_session(setup);
    running(setup, &mut state);
    let calls = [
        ("e1", "Edit src/parser.rs", ToolKind::Edit),
        ("e2", "Edit src/lexer.rs", ToolKind::Edit),
        ("x1", "cargo build", ToolKind::Execute),
        ("x2", "cargo test", ToolKind::Execute),
        ("x3", "cargo clippy", ToolKind::Execute),
        ("r1", "Read src/ast.rs", ToolKind::Read),
        ("r2", "Read src/lib.rs", ToolKind::Read),
        ("r3", "Read Cargo.toml", ToolKind::Read),
        ("s1", "Search parse_expr", ToolKind::Search),
        ("r4", "Read src/token.rs", ToolKind::Read),
    ];
    for (id, title, kind) in calls {
        let status = match id {
            "x1" => ToolStatus::Failed,
            "r4" => ToolStatus::InProgress,
            _ => ToolStatus::Completed,
        };
        call(setup, &mut state, id, title, kind, status, |_| {});
    }
    state
}

/// The run of the story, opened, with the full detail of the failed command.
fn quiet_open(setup: &Setup) -> State {
    let mut state = quiet_session(setup);
    story(setup, &mut state);
    agent(setup, &mut state, "All 12 tests pass.");
    // Open the run row in the viewer, then the child row of the failed command:
    // it is the fourth child row.
    for name in ["f3", "g", "j", "enter", "j", "j", "j", "j", "enter", "q"] {
        press(setup, &mut state, name);
    }
    state
}

/// A folded run row with a failed command and no open tool call.
fn quiet_failed(setup: &Setup) -> State {
    let mut state = quiet_session(setup);
    prompt(setup, &mut state, "run the tests");
    story_failed_run(setup, &mut state);
    agent(setup, &mut state, "One test fails: `parses_a_group`.");
    state
}

/// A run with a completed read and a command that waits for a permission answer.
fn quiet_waits(setup: &Setup) -> State {
    let mut state = quiet_session(setup);
    running(setup, &mut state);
    read(
        setup,
        &mut state,
        "r1",
        "src/parser.rs",
        ToolStatus::Completed,
    );
    call(
        setup,
        &mut state,
        "x1",
        "rm -rf target",
        ToolKind::Execute,
        ToolStatus::Pending,
        |_| {},
    );
    feed(
        setup,
        &mut state,
        SessionUpdate::RequestWaiting(PendingRequest {
            id: "p1".into(),
            kind: RequestKind::Permission {
                tool_call: Some("x1".into()),
                options: permission_options(),
                details: None,
            },
        }),
    );
    state
}
