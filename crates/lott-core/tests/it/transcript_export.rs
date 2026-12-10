//! State tests of the copy of the last agent message, the export text, the
//! request to write it, the external editor of the viewer and the find action.

use std::path::PathBuf;
use std::time::{Duration, SystemTime};

use lott_core::model::{
    CompactionStatus, CompactionUpdate, ContentBlock, Diff, Field, MessageKind, Note, NoteKind,
    Notice, SessionEvent, SessionMessageUpdate, SessionUpdate, Severity, TerminalUpdate,
    ToolCallId, ToolCallUpdate, ToolContent, ToolStatus,
};
use lott_core::settings::Thoughts;
use lott_core::{
    AgentEvent, EditorOutcome, Event, Key, KeyCode, Settings, ShellEvent, ShellExit, ShellRequest,
    State,
};

fn session_event(event: SessionEvent) -> Event {
    Event::Agent(AgentEvent::Session(event))
}

fn update(update: SessionUpdate) -> Event {
    session_event(SessionEvent::Update {
        session: "sess_abc123456".into(),
        time: Some(SystemTime::UNIX_EPOCH),
        update,
    })
}

fn started(edit: impl FnOnce(&mut Settings)) -> State {
    let mut settings = Settings::default();
    edit(&mut settings);
    let mut state = State::new(settings, Vec::new());
    state.update(session_event(SessionEvent::Opened {
        id: "sess_abc123456".into(),
        cwd: PathBuf::from("/work"),
        additional_directories: Vec::new(),
    }));
    state.update(Event::Resize {
        columns: 80,
        rows: 24,
    });
    state
}

fn chunk(state: &mut State, kind: MessageKind, id: &str, block: ContentBlock) {
    state.update(update(SessionUpdate::MessageChunk {
        kind,
        id: Some(id.into()),
        block,
    }));
}

fn text(state: &mut State, kind: MessageKind, id: &str, text: &str) {
    chunk(state, kind, id, ContentBlock::Text(text.into()));
}

fn press(state: &mut State, name: &str) {
    state.update(Event::Key(Key::parse(name).expect("valid key name")));
}

fn typed(state: &mut State, text: &str) {
    for c in text.chars() {
        state.update(Event::Key(Key::plain(KeyCode::Char(c))));
    }
}

fn titled(state: &mut State, title: &str) {
    state.update(update(SessionUpdate::Info {
        title: Field::Value(title.into()),
        updated_at: Field::Keep,
    }));
}

/// The lines of the export text.
fn export_lines(state: &State) -> Vec<String> {
    state
        .export_text()
        .expect("a visible session")
        .lines()
        .map(str::to_owned)
        .collect()
}

fn position(lines: &[String], line: &str) -> usize {
    lines
        .iter()
        .position(|candidate| candidate == line)
        .unwrap_or_else(|| panic!("the line {line:?} is in {lines:?}"))
}

// Scenario: transcript > Copy the last agent message > Copy from the composer
#[test]
fn alt_c_copies_the_markdown_source_of_the_last_agent_message() {
    let mut state = started(|_| {});
    text(&mut state, MessageKind::Agent, "a1", "earlier");
    let twelve: Vec<String> = (1..=12).map(|n| format!("line {n}")).collect();
    text(&mut state, MessageKind::Agent, "a2", &twelve.join("\n"));

    press(&mut state, "alt+c");

    let copy = state.take_copy().expect("a copy");
    assert_eq!(copy.text, twelve.join("\n"));
    assert!(copy.label.starts_with("Copied 12 lines"));
}

// Scenario: transcript > Copy the last agent message > No agent message
#[test]
fn the_copy_command_with_no_agent_message_says_so() {
    let mut state = started(|_| {});
    text(&mut state, MessageKind::User, "u1", "hi");
    typed(&mut state, "/copy");
    press(&mut state, "enter");

    assert_eq!(state.footer_message(), Some("No agent message to copy"));
    assert!(state.take_copy().is_none());
}

// Scenario: transcript > Export text > Small session
#[test]
fn the_export_text_has_the_title_and_each_item_in_order() {
    let mut state = started(|_| {});
    titled(&mut state, "Port race");
    text(&mut state, MessageKind::User, "u1", "fix it");
    text(&mut state, MessageKind::Agent, "a1", "Done");

    let lines = export_lines(&state);

    let order =
        ["# Port race", "## You", "fix it", "## Agent", "Done"].map(|line| position(&lines, line));
    assert!(order.windows(2).all(|pair| pair[0] < pair[1]), "{lines:?}");
}

#[test]
fn a_session_with_no_title_has_the_id_in_the_title_line() {
    let mut state = started(|_| {});
    text(&mut state, MessageKind::Agent, "a1", "Done");

    assert_eq!(export_lines(&state)[0], "# lott session sess_abc123456");
}

// Scenario: transcript > Export text > Export table
#[test]
fn the_export_text_has_the_heading_and_the_content_of_each_row_of_the_table() {
    let mut state = started(|settings| settings.transcript.thoughts = Thoughts::Folded);
    chunk(
        &mut state,
        MessageKind::User,
        "u1",
        ContentBlock::Text("fix it".into()),
    );
    chunk(
        &mut state,
        MessageKind::User,
        "u1",
        ContentBlock::Image {
            mime_type: "image/png".into(),
            size: 10,
            data: None,
        },
    );
    text(&mut state, MessageKind::Agent, "a1", "**Done**");
    chunk(
        &mut state,
        MessageKind::Agent,
        "a1",
        ContentBlock::Audio {
            mime_type: "audio/wav".into(),
            size: 2048,
            data: None,
        },
    );
    text(&mut state, MessageKind::Thought, "k1", "pondering\nmore");
    state.update(update(SessionUpdate::Terminal(TerminalUpdate {
        id: "term1".into(),
        command: Field::Value("cargo test".into()),
        ..TerminalUpdate::default()
    })));
    state.update(update(SessionUpdate::TerminalOutput {
        id: "term1".into(),
        data: b"ok\n".to_vec(),
    }));
    state.update(update(SessionUpdate::ToolCall(Box::new(ToolCallUpdate {
        id: ToolCallId::from("t1"),
        title: Field::Value("Edit main".into()),
        status: Field::Value(ToolStatus::Completed),
        content: Field::Value(vec![
            ToolContent::Content(ContentBlock::Text("changed it".into())),
            ToolContent::Diff(Diff {
                path: PathBuf::from("/work/main.rs"),
                old_text: Some("a\nb\n".into()),
                new_text: "a\nc\n".into(),
            }),
            ToolContent::Terminal("term1".into()),
        ]),
        ..ToolCallUpdate::default()
    }))));
    state.update(update(SessionUpdate::Compaction(CompactionUpdate {
        id: "c1".into(),
        status: Field::Value(CompactionStatus::Completed),
        summary: Field::Value(vec![ContentBlock::Text("the summary".into())]),
        error: Field::Keep,
    })));
    state.update(update(SessionUpdate::Notice(Notice {
        severity: Severity::Warning,
        title: "Rate limit near".into(),
        description: Some("80% used".into()),
    })));
    state.update(update(SessionUpdate::Note(Note {
        kind: NoteKind::Information,
        text: "a note".into(),
    })));
    state.update(update(SessionUpdate::SessionMessage(Box::new(
        SessionMessageUpdate {
            id: "sm1".into(),
            sender: Field::Value("agent-a".into()),
            recipient: Field::Value("agent-b".into()),
            sender_message: Field::Keep,
            recipient_message: Field::Keep,
            content: Field::Value(vec![ContentBlock::Text("**hi**".into())]),
        },
    ))));
    typed(&mut state, "!echo hi");
    press(&mut state, "enter");
    let requests = state.take_shell_requests();
    let [ShellRequest::Start { id, .. }] = requests.as_slice() else {
        panic!("one start request expected: {requests:?}");
    };
    state.update(Event::Shell(ShellEvent::Output {
        id: *id,
        bytes: b"hi\n".to_vec(),
    }));
    state.update(Event::Shell(ShellEvent::Ended {
        id: *id,
        exit: ShellExit::Code(0),
        duration: Duration::from_millis(5),
    }));

    let export = state.export_text().expect("a visible session");

    let expected = [
        "## You\n\nfix it\n[Image #1]",
        "## Agent\n\n**Done**\n♪ Audio · audio/wav · 2.0 KiB",
        "## Thought\n\npondering\nmore",
        "## Tool: Edit main\n\nStatus: completed\nchanged it\n```diff\n--- a/main.rs\n+++ b/main.rs\n@@ -1,2 +1,2 @@\n a\n-b\n+c\n```\n$ cargo test\n```\nok\n```",
        "## Compaction\n\nContext compacted\nthe summary",
        "## Notice\n\nwarning: Rate limit near\n80% used",
        "## Note\n\na note",
        "## Message\n\nFrom agent-a to agent-b\n**hi**",
        "## Shell: echo hi\n\n```\nhi\n```",
    ];
    for part in expected {
        assert!(export.contains(part), "{part:?} is in\n{export}");
    }
}

#[test]
fn the_export_text_has_no_thought_while_the_thoughts_mode_is_hidden() {
    let mut state = started(|settings| settings.transcript.thoughts = Thoughts::Hidden);
    text(&mut state, MessageKind::Thought, "k1", "secret");
    text(&mut state, MessageKind::Agent, "a1", "Done");

    let export = state.export_text().unwrap();

    assert!(!export.contains("secret") && !export.contains("## Thought"));
}

// Scenario: transcript > Export to a file > Export to a path
#[test]
fn the_export_command_asks_the_host_to_write_the_export_text_to_the_path() {
    let mut state = started(|_| {});
    state.set_directory(PathBuf::from("/work"));
    titled(&mut state, "Port race");
    text(&mut state, MessageKind::Agent, "a1", "Done");

    typed(&mut state, "/export notes/a.md");
    press(&mut state, "enter");

    let request = state.take_export_request().expect("a request");
    assert_eq!(request.path.as_deref(), Some("notes/a.md"));
    assert_eq!(request.directory, PathBuf::from("/work"));
    assert_eq!(Some(request.text), state.export_text());
}

// Scenario: transcript > Default export file > Default name
#[test]
fn the_export_command_with_no_path_asks_for_the_default_name() {
    let mut state = started(|_| {});
    text(&mut state, MessageKind::Agent, "a1", "Done");

    typed(&mut state, "/export");
    press(&mut state, "enter");

    let request = state.take_export_request().expect("a request");
    assert_eq!(request.path, None);
    assert_eq!(request.session_id, "sess_abc123456");
}

// Scenario: transcript > Transcript in the external editor > Open and close the editor
#[test]
fn v_opens_the_export_text_in_the_editor_and_the_changes_do_not_reach_the_timeline() {
    let mut state = started(|_| {});
    text(&mut state, MessageKind::Agent, "a1", "Done");
    let before = state.export_text();
    press(&mut state, "f3");

    press(&mut state, "v");

    let sent = state.take_editor_request().expect("an editor request");
    assert_eq!(Some(sent), before);
    state.update(Event::Editor(EditorOutcome::Saved(b"changed".to_vec())));
    assert_eq!(state.export_text(), before);
    assert_eq!(
        state.composer().text(),
        "",
        "the composer is not the target"
    );
}

// Requirement accessibility > Wording of the screen reader mode: the plain text
// source has each tool call and no run row, at each detail level.
#[test]
fn the_export_text_of_quiet_detail_has_each_tool_call_and_no_run_row() {
    let mut state = started(|settings| {
        settings.transcript.detail = lott_core::settings::Detail::Quiet;
    });
    for (id, title) in [("t1", "Edit a.rs"), ("t2", "Edit b.rs")] {
        state.update(update(SessionUpdate::ToolCall(Box::new(ToolCallUpdate {
            id: ToolCallId::from(id),
            title: Field::Value(title.into()),
            kind: Field::Value(lott_core::model::ToolKind::Edit),
            status: Field::Value(ToolStatus::Completed),
            ..ToolCallUpdate::default()
        }))));
    }

    let lines = export_lines(&state);

    assert!(position(&lines, "## Tool: Edit a.rs") < position(&lines, "## Tool: Edit b.rs"));
    assert!(
        lines.iter().all(|line| !line.contains("Edited")),
        "{lines:?}"
    );
}
