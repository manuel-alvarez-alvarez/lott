//! The `accessibility` capability: the model of the screen reader mode.
//! A state with a permission request gives the menu that the screen reader
//! mode prints.

use std::path::PathBuf;

use lott_core::model::{
    Field, FileChange, OptionKind, Patch, PatchDiff, PendingRequest, PermissionOption, RequestKind,
    SessionEvent, SessionUpdate, ToolCallUpdate, ToolContent,
};
use lott_core::{AgentEvent, Event, State};

/// A state with the session `s1` in `/work` and a permission request for a
/// tool call with `content`.
fn asking(content: ToolContent) -> State {
    let mut state = State::default();
    state.update(Event::Resize {
        columns: 100,
        rows: 30,
    });
    let session = |event| Event::Agent(AgentEvent::Session(event));
    state.update(session(SessionEvent::Opened {
        id: "s1".into(),
        cwd: PathBuf::from("/work"),
        additional_directories: Vec::new(),
    }));
    let update = |update| {
        session(SessionEvent::Update {
            session: "s1".into(),
            time: None,
            update,
        })
    };
    state.update(update(SessionUpdate::ToolCall(Box::new(ToolCallUpdate {
        id: "t1".into(),
        title: Field::Value("Edit".into()),
        content: Field::Value(vec![content]),
        ..ToolCallUpdate::default()
    }))));
    state.update(update(SessionUpdate::RequestWaiting(PendingRequest {
        id: "r1".into(),
        kind: RequestKind::Permission {
            details: None,
            tool_call: Some("t1".into()),
            options: vec![PermissionOption {
                id: "a".into(),
                name: "Allow".into(),
                kind: OptionKind::AllowOnce,
            }],
        },
    })));
    state
}

fn modify(path: &str) -> FileChange {
    FileChange {
        operation: "modify".into(),
        path: PathBuf::from(path),
        old_path: None,
        file_type: None,
        mime_type: None,
    }
}

fn git_patch(changes: Vec<FileChange>, text: &str) -> ToolContent {
    ToolContent::Patch(PatchDiff {
        changes,
        patch: Some(Patch {
            format: "git_patch".into(),
            text: text.into(),
        }),
    })
}

fn diffs(state: &State) -> Vec<(String, Vec<String>)> {
    state.reader_permission().expect("a permission menu").diffs
}

// Scenario: accessibility > Permission requests in the screen reader mode > Request with a diff
#[test]
fn a_changed_line_that_starts_like_a_header_is_a_diff_line() {
    let state = asking(git_patch(
        vec![modify("/work/a.rs")],
        "--- a/a.rs\n+++ b/a.rs\n@@ -1,3 +1,3 @@\n keep\n--value\n---- x\n++value\n++++ y\n",
    ));
    assert_eq!(
        diffs(&state),
        [(
            "a.rs".to_owned(),
            vec![
                "--value".to_owned(),
                "---- x".to_owned(),
                "++value".to_owned(),
                "++++ y".to_owned(),
            ]
        )]
    );
}

// Scenario: accessibility > Permission requests in the screen reader mode > Request with a diff
#[test]
fn each_file_of_a_patch_has_its_path_line_and_its_lines() {
    let text = "diff --git a/a.rs b/a.rs\n\
                index 1..2 100644\n\
                --- a/a.rs\n\
                +++ b/a.rs\n\
                @@ -1 +1 @@\n\
                -x\n\
                +y\n\
                diff --git a/src/b.rs b/src/b.rs\n\
                new file mode 100644\n\
                --- /dev/null\n\
                +++ b/src/b.rs\n\
                @@ -0,0 +1,2 @@\n\
                +z\n\
                +w\n";
    let state = asking(git_patch(
        vec![modify("/work/a.rs"), modify("/work/src/b.rs")],
        text,
    ));
    assert_eq!(
        diffs(&state),
        [
            ("a.rs".to_owned(), vec!["-x".to_owned(), "+y".to_owned()]),
            (
                "src/b.rs".to_owned(),
                vec!["+z".to_owned(), "+w".to_owned()]
            ),
        ]
    );
}

// Scenario: accessibility > Permission requests in the screen reader mode > Request with a diff
#[test]
fn a_patch_with_two_hunks_keeps_the_lines_of_both() {
    let text =
        "--- /work/a.rs\n+++ /work/a.rs\n@@ -1,2 +1,2 @@\n a\n-b\n+B\n@@ -9 +9,2 @@\n-i\n+I\n+J\n";
    let state = asking(git_patch(vec![modify("/work/a.rs")], text));
    assert_eq!(
        diffs(&state),
        [(
            "a.rs".to_owned(),
            ["-b", "+B", "-i", "+I", "+J"].map(str::to_owned).to_vec()
        )]
    );
}

// Scenario: accessibility > Permission requests in the screen reader mode > Request with a diff
#[test]
fn a_diff_without_a_patch_prints_the_path_line_of_each_change() {
    let state = asking(ToolContent::Patch(PatchDiff {
        changes: vec![modify("/work/a.rs"), modify("/work/b.rs")],
        patch: None,
    }));
    assert_eq!(
        diffs(&state),
        [
            ("a.rs".to_owned(), Vec::new()),
            ("b.rs".to_owned(), Vec::new())
        ]
    );
}
