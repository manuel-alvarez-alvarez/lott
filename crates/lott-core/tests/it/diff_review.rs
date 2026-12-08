//! State tests of the `diff-review` capability: the file list, the diff, the
//! line cursor, the comments and their submit.

use std::path::PathBuf;
use std::time::SystemTime;

use lott_core::model::{
    Diff, Field, FileChange, OptionKind, Patch, PatchDiff, PermissionOutcome, ReportedState,
    SessionEvent, SessionUpdate, StateReport, SubagentUpdate, ToolCallId, ToolCallUpdate,
    ToolContent, ToolStatus,
};
use lott_core::review::ReviewView;
use lott_core::shell::Overlay;
use lott_core::{AgentEvent, Event, Key, Settings, State};

fn session_event(event: SessionEvent) -> Event {
    Event::Agent(AgentEvent::Session(event))
}

fn opened(id: &str) -> Event {
    session_event(SessionEvent::Opened {
        id: id.into(),
        cwd: PathBuf::from("/work/app"),
        additional_directories: Vec::new(),
    })
}

fn update_of(session: &str, update: SessionUpdate) -> Event {
    session_event(SessionEvent::Update {
        session: session.into(),
        time: Some(SystemTime::UNIX_EPOCH),
        update,
    })
}

fn state() -> State {
    let mut settings = Settings::default();
    settings.ui.animations = false;
    let mut state = State::new(settings, Vec::new());
    state.update(opened("s1"));
    state.update(Event::Resize {
        columns: 100,
        rows: 30,
    });
    state
}

fn diff(path: &str, old: Option<&str>, new: &str) -> ToolContent {
    ToolContent::Diff(Diff {
        path: PathBuf::from(path),
        old_text: old.map(str::to_owned),
        new_text: new.to_owned(),
    })
}

fn send_to(
    state: &mut State,
    session: &str,
    id: &str,
    status: ToolStatus,
    items: Vec<ToolContent>,
) {
    state.update(update_of(
        session,
        SessionUpdate::ToolCall(Box::new(ToolCallUpdate {
            id: ToolCallId::from(id),
            status: Field::Value(status),
            content: Field::Value(items),
            ..ToolCallUpdate::default()
        })),
    ));
}

fn send(state: &mut State, id: &str, status: ToolStatus, items: Vec<ToolContent>) {
    send_to(state, "s1", id, status, items);
}

fn done(state: &mut State, id: &str, items: Vec<ToolContent>) {
    send(state, id, ToolStatus::Completed, items);
}

fn key(state: &mut State, name: &str) {
    state.update(Event::Key(Key::parse(name).expect("a key name")));
}

fn type_text(state: &mut State, text: &str) {
    for c in text.chars() {
        state.update(Event::Key(Key::plain(lott_core::KeyCode::Char(c))));
    }
}

fn view(state: &State) -> ReviewView {
    state.review_view(100, 30)
}

fn files(state: &State) -> Vec<String> {
    view(state)
        .files
        .into_iter()
        .map(|file| file.text.trim_end().to_owned())
        .collect()
}

fn rows(state: &State) -> Vec<String> {
    view(state)
        .rows
        .iter()
        .map(|row| row.plain_text().trim_end().to_owned())
        .collect()
}

fn row_with(state: &State, needle: &str) -> Option<String> {
    rows(state).into_iter().find(|row| row.contains(needle))
}

/// The row of the cursor line, without its gutter.
fn cursor_row(state: &State) -> String {
    let found = rows(state)
        .into_iter()
        .find(|row| row.starts_with('▌'))
        .expect("a cursor row");
    found.chars().skip(3).collect()
}

fn open(state: &mut State) {
    key(state, "f4");
}

fn footer(state: &State) -> String {
    state.footer_message().unwrap_or_default().to_owned()
}

fn is_open(state: &State) -> bool {
    state.views().overlay() == Some(Overlay::Review)
}

fn lines(prefix: &str, count: usize) -> String {
    (1..=count)
        .map(|n| format!("{prefix}{n}"))
        .collect::<Vec<_>>()
        .join("\n")
}

const PORT: &str = "fn a() {}\nlet port = 8080;\nfn b() {}";

/// A review of `src/main.rs` with a change of the middle line.
fn with_main() -> State {
    let mut state = state();
    done(
        &mut state,
        "t1",
        vec![diff(
            "/work/app/src/main.rs",
            Some("fn a() {}\nlet port = 80;\nfn b() {}"),
            PORT,
        )],
    );
    open(&mut state);
    state
}

// Scenario: diff-review > Review overlay > Open the review
#[test]
fn f4_opens_the_review_with_its_keys() {
    let mut state = state();
    assert!(!is_open(&state));
    open(&mut state);
    assert!(is_open(&state));
    assert_eq!(state.focus().context(), lott_core::Context::Review);
}

// Scenario: diff-review > Review overlay > Open the review by its slash name
#[test]
fn the_slash_name_opens_the_review_and_sends_no_prompt() {
    let mut state = state();
    type_text(&mut state, "/diff");
    key(&mut state, "enter");
    assert!(is_open(&state));
    assert!(
        state
            .take_commands()
            .iter()
            .all(|command| !matches!(command, lott_core::ModelCommand::Prompt { .. }))
    );
}

// Scenario: diff-review > Review overlay > No session
#[test]
fn f4_with_no_session_says_so_and_opens_nothing() {
    let mut state = State::new(Settings::default(), Vec::new());
    open(&mut state);
    assert_eq!(footer(&state), "There is no session");
    assert!(!is_open(&state));
}

// Scenario: diff-review > Review header > Header for three files
#[test]
fn the_header_counts_three_files() {
    let mut state = state();
    for name in ["a", "b", "c"] {
        done(
            &mut state,
            name,
            vec![diff(&format!("/work/app/{name}.rs"), Some("x"), "y")],
        );
    }
    open(&mut state);
    let header = view(&state);
    assert!(header.header.contains("Changes that the agent reported"));
    assert!(header.header.contains("3 files"));
    assert_eq!(header.help, "lott does not read your files");
}

// Scenario: diff-review > Review header > Header for one file
#[test]
fn the_header_counts_one_file() {
    let state = with_main();
    assert!(view(&state).header.contains("1 file"));
    assert!(!view(&state).header.contains("1 files"));
}

// Scenario: diff-review > Reported changes only > File on the disk is different
#[test]
fn the_review_shows_the_reported_text_and_reads_no_file() {
    let dir = std::env::temp_dir().join(format!("lott-review-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("a.txt");
    std::fs::write(&path, "a = 3").unwrap();
    let mut state = state();
    done(
        &mut state,
        "t1",
        vec![diff(path.to_str().unwrap(), Some("a = 1"), "a = 2")],
    );
    open(&mut state);
    assert!(row_with(&state, "a = 2").is_some());
    assert!(row_with(&state, "a = 3").is_none());
    std::fs::remove_dir_all(&dir).unwrap();
}

// Scenario: diff-review > Tool calls that count > Completed and failed tool calls
#[test]
fn a_failed_tool_call_has_no_row() {
    let mut state = state();
    done(
        &mut state,
        "t1",
        vec![diff("/work/app/a.rs", Some("x"), "y")],
    );
    send(
        &mut state,
        "t2",
        ToolStatus::Failed,
        vec![diff("/work/app/b.rs", Some("x"), "y")],
    );
    open(&mut state);
    let list = files(&state);
    assert_eq!(list.len(), 1);
    assert!(list[0].contains("a.rs"));
}

// Scenario: diff-review > Tool calls that count > Tool call that is not final
#[test]
fn an_open_tool_call_gives_no_change() {
    let mut state = state();
    send(
        &mut state,
        "t1",
        ToolStatus::InProgress,
        vec![diff("/work/app/a.rs", Some("x"), "y")],
    );
    open(&mut state);
    assert_eq!(
        view(&state).message,
        Some("The agent reported no file change")
    );
}

// Scenario: diff-review > Tool calls that count > Stopped tool call
#[test]
fn a_stopped_tool_call_has_no_row() {
    let mut state = state();
    send(
        &mut state,
        "t1",
        ToolStatus::InProgress,
        vec![diff("/work/app/a.rs", Some("x"), "y")],
    );
    state.update(update_of("s1", SessionUpdate::StaleToolCalls));
    open(&mut state);
    assert!(files(&state).is_empty());
}

// A tool call that the user rejected does not count.
#[test]
fn a_rejected_tool_call_has_no_row() {
    let mut state = state();
    done(
        &mut state,
        "t1",
        vec![diff("/work/app/a.rs", Some("x"), "y")],
    );
    state.update(update_of(
        "s1",
        SessionUpdate::PermissionAnswered {
            tool_call: ToolCallId::from("t1"),
            outcome: PermissionOutcome::Selected {
                name: "Reject".into(),
                kind: OptionKind::RejectOnce,
            },
        },
    ));
    open(&mut state);
    assert!(files(&state).is_empty());
}

// Scenario: diff-review > Base and current text > Two edits of one file
#[test]
fn two_edits_of_one_file_make_one_diff() {
    let mut state = state();
    done(
        &mut state,
        "t1",
        vec![diff("/work/app/a.rs", Some("one"), "two")],
    );
    done(
        &mut state,
        "t2",
        vec![diff("/work/app/a.rs", Some("two"), "three")],
    );
    open(&mut state);
    assert_eq!(files(&state).len(), 1);
    assert!(row_with(&state, "-one").is_some());
    assert!(row_with(&state, "+three").is_some());
    assert!(row_with(&state, "two").is_none());
}

// Scenario: diff-review > Base and current text > Texts that do not join
#[test]
fn texts_that_do_not_join_use_the_first_base_and_the_last_text() {
    let mut state = state();
    done(
        &mut state,
        "t1",
        vec![diff("/work/app/a.rs", Some("one"), "two")],
    );
    done(
        &mut state,
        "t2",
        vec![diff("/work/app/a.rs", Some("other"), "three")],
    );
    open(&mut state);
    assert!(row_with(&state, "-one").is_some());
    assert!(row_with(&state, "+three").is_some());
}

// Scenario: diff-review > File list > New file and changed file
#[test]
fn the_list_has_the_new_file_and_the_changed_file_in_order() {
    let mut state = state();
    done(
        &mut state,
        "t1",
        vec![diff("/work/app/new.rs", None, "1\n2\n3")],
    );
    done(
        &mut state,
        "t2",
        vec![diff("/work/app/old.rs", Some("a\nb\nc"), "a\nx\nc")],
    );
    open(&mut state);
    let list = files(&state);
    assert_eq!(list, ["> A new.rs +3 -0", "  M old.rs +1 -1"]);
}

// Scenario: diff-review > File list > Change that the agent took back
#[test]
fn a_change_that_was_taken_back_has_no_row() {
    let mut state = state();
    done(
        &mut state,
        "t1",
        vec![diff("/work/app/a.rs", Some("one"), "two")],
    );
    done(
        &mut state,
        "t2",
        vec![diff("/work/app/a.rs", Some("two"), "one")],
    );
    open(&mut state);
    assert!(files(&state).is_empty());
}

// Scenario: diff-review > Paths in the review > Path inside and outside the session directory
#[test]
fn paths_show_relative_inside_the_session_directory() {
    let mut state = state();
    done(
        &mut state,
        "t1",
        vec![diff("/work/app/src/main.rs", Some("a"), "b")],
    );
    done(&mut state, "t2", vec![diff("/etc/hosts", Some("a"), "b")]);
    open(&mut state);
    let list = files(&state);
    assert!(list[0].contains(" src/main.rs "));
    assert!(list[1].contains(" /etc/hosts "));
}

// Scenario: diff-review > Paths in the review > Long path on a narrow screen
#[test]
fn a_long_path_is_cut_at_its_start() {
    let mut state = state();
    let path = format!("/elsewhere/{}/config.toml", "d".repeat(80));
    done(&mut state, "t1", vec![diff(&path, Some("a"), "b")]);
    open(&mut state);
    let narrow = state.review_view(40, 30);
    let row = narrow.files[0].text.trim_end().to_owned();
    assert!(row.chars().count() <= 40);
    assert!(row.starts_with("> M …"));
    assert!(row.contains("/config.toml"));
    assert!(row.ends_with("+1 -1"));
}

// Scenario: diff-review > Size of the file list > Many files
#[test]
fn the_list_takes_a_third_of_the_rows_and_keeps_the_selection_in_view() {
    let mut state = state();
    for n in 0..25 {
        done(
            &mut state,
            &format!("t{n}"),
            vec![diff(&format!("/work/app/f{n:02}.rs"), Some("a"), "b")],
        );
    }
    open(&mut state);
    assert_eq!(state.review_view(100, 30).files.len(), 10);
    for _ in 0..20 {
        key(&mut state, "n");
    }
    let shown = state.review_view(100, 30);
    assert_eq!(shown.files.len(), 10);
    assert!(shown.files.iter().any(|file| file.selected));
    assert!(shown.files.iter().any(|file| file.text.starts_with("> ")));
}

// Scenario: diff-review > Review with no change > Session with no diff
#[test]
fn a_session_with_no_diff_shows_one_line() {
    let mut state = state();
    open(&mut state);
    let shown = view(&state);
    assert_eq!(shown.message, Some("The agent reported no file change"));
    assert!(shown.header.contains("0 files"));
}

#[test]
fn the_actions_that_need_a_file_do_nothing_with_no_change() {
    let mut state = state();
    open(&mut state);
    key(&mut state, "c");
    key(&mut state, "j");
    assert!(is_open(&state));
    assert_eq!(footer(&state), "");
}

// Scenario: diff-review > Diff of the selected file > Line numbers of the two sides
#[test]
fn each_line_has_its_number_of_its_side() {
    let mut state = state();
    done(
        &mut state,
        "t1",
        vec![diff("/work/app/a.rs", Some("a\nb\nc"), "a\nx\nc")],
    );
    open(&mut state);
    let removed = row_with(&state, "-b").unwrap();
    assert!(removed.contains("2 -b"), "{removed}");
    let added = row_with(&state, "+x").unwrap();
    assert!(added.contains("2 +x"), "{added}");
    let context = row_with(&state, " c").unwrap();
    assert!(context.contains("3  c"), "{context}");
}

// Scenario: diff-review > Large diff > Diff of 5000 lines
#[test]
fn a_diff_of_5000_lines_scrolls_to_its_last_line() {
    let mut state = state();
    state.update(Event::Resize {
        columns: 100,
        rows: 1000,
    });
    done(
        &mut state,
        "t1",
        vec![diff("/work/app/big.txt", None, &lines("line ", 5000))],
    );
    open(&mut state);
    for _ in 0..40 {
        key(&mut state, "ctrl+d");
    }
    let shown = state.review_view(100, 1000);
    assert!(
        shown
            .rows
            .iter()
            .any(|row| row.plain_text().trim_end().ends_with("+line 5000"))
    );
}

/// A two-hunk diff: the lines 1 and 20 change.
fn two_hunks() -> State {
    let old = lines("l", 20);
    let new = old.replace("l1\n", "L1\n").replace("l20", "L20");
    let mut state = state();
    done(
        &mut state,
        "t1",
        vec![diff("/work/app/a.rs", Some(&old), &new)],
    );
    open(&mut state);
    state
}

// Scenario: diff-review > Line cursor > Move down over a hunk header
#[test]
fn the_cursor_skips_the_gap_between_hunks() {
    let mut state = two_hunks();
    // The first hunk is the lines -l1 +L1 and the context l2..l4.
    for _ in 0..4 {
        key(&mut state, "j");
    }
    assert!(cursor_row(&state).contains(" l4"), "{}", cursor_row(&state));
    key(&mut state, "j");
    assert!(
        cursor_row(&state).contains(" l17"),
        "{}",
        cursor_row(&state)
    );
}

// Scenario: diff-review > Line cursor > Last line
#[test]
fn the_cursor_stops_at_the_last_line() {
    let mut state = two_hunks();
    for _ in 0..40 {
        key(&mut state, "j");
    }
    let last = cursor_row(&state);
    assert!(last.contains("+L20"));
    key(&mut state, "j");
    assert_eq!(cursor_row(&state), last);
}

// The cursor starts on the first changed line and stops at the first line.
#[test]
fn the_cursor_stops_at_the_first_line() {
    let mut state = two_hunks();
    for _ in 0..40 {
        key(&mut state, "k");
    }
    let first = cursor_row(&state);
    key(&mut state, "k");
    assert_eq!(cursor_row(&state), first);
}

// Scenario: diff-review > Movement between hunks > Next hunk
#[test]
fn the_next_hunk_key_goes_to_the_first_line_of_the_second_hunk() {
    let mut state = two_hunks();
    key(&mut state, "]");
    assert!(
        cursor_row(&state).contains(" l17"),
        "{}",
        cursor_row(&state)
    );
    key(&mut state, "[");
    assert!(cursor_row(&state).contains("-l1"), "{}", cursor_row(&state));
}

// Scenario: diff-review > Movement between hunks > No next hunk
#[test]
fn there_is_no_hunk_after_the_last() {
    let mut state = two_hunks();
    key(&mut state, "]");
    let at = cursor_row(&state);
    key(&mut state, "]");
    assert_eq!(cursor_row(&state), at);
}

fn two_files() -> State {
    let mut state = state();
    done(
        &mut state,
        "t1",
        vec![diff("/work/app/a.rs", Some("x"), "y")],
    );
    done(
        &mut state,
        "t2",
        vec![diff("/work/app/b.rs", Some("x"), "z")],
    );
    open(&mut state);
    state
}

fn selected(state: &State) -> String {
    files(state)
        .into_iter()
        .find(|row| row.starts_with('>'))
        .expect("a selected row")
}

// Scenario: diff-review > Movement between files > Wrap at the last file
#[test]
fn the_next_file_key_wraps_to_the_first_file() {
    let mut state = two_files();
    key(&mut state, "n");
    assert!(selected(&state).contains("b.rs"));
    assert!(row_with(&state, "+z").is_some());
    key(&mut state, "n");
    assert!(selected(&state).contains("a.rs"));
    assert!(row_with(&state, "+y").is_some());
    assert!(cursor_row(&state).contains("-x"));
}

// Scenario: diff-review > Movement between files > Wrap at the first file
#[test]
fn the_previous_file_key_wraps_to_the_last_file() {
    let mut state = two_files();
    key(&mut state, "p");
    assert!(selected(&state).contains("b.rs"));
}

fn change(operation: &str, path: &str, old: Option<&str>) -> FileChange {
    FileChange {
        operation: operation.into(),
        path: PathBuf::from(path),
        old_path: old.map(PathBuf::from),
        file_type: None,
        mime_type: None,
    }
}

fn patch_content(changes: Vec<FileChange>, patch: Option<(&str, &str)>) -> ToolContent {
    ToolContent::Patch(PatchDiff {
        changes,
        patch: patch.map(|(format, text)| Patch {
            format: format.into(),
            text: text.into(),
        }),
    })
}

// Scenario: diff-review > Changes of ACP v2 > Operation table
#[test]
fn each_operation_has_its_row() {
    let mut state = state();
    done(
        &mut state,
        "t1",
        vec![patch_content(
            vec![
                change("add", "/work/app/a.rs", None),
                change("modify", "/work/app/m.rs", None),
                change("delete", "/work/app/d.rs", None),
                change("move", "/work/app/to.rs", Some("/work/app/from.rs")),
                change("copy", "/work/app/cp.rs", Some("/work/app/src.rs")),
                change("chmod", "/work/app/x.sh", None),
            ],
            None,
        )],
    );
    open(&mut state);
    let list: Vec<String> = files(&state)
        .into_iter()
        .map(|row| row.chars().skip(2).collect())
        .collect();
    assert_eq!(
        list,
        [
            "A a.rs",
            "M m.rs",
            "delete d.rs",
            "move from.rs → to.rs",
            "copy src.rs → cp.rs",
            "chmod x.sh",
        ]
    );
}

// Scenario: diff-review > Changes of ACP v2 > Two tool calls for one path
#[test]
fn two_tool_calls_for_one_path_make_two_rows_in_v2() {
    let mut state = state();
    for id in ["t1", "t2"] {
        done(
            &mut state,
            id,
            vec![patch_content(
                vec![change("modify", "/work/app/a.rs", None)],
                Some(("git_patch", "@@ -1 +1 @@\n-a\n+b")),
            )],
        );
    }
    open(&mut state);
    let list = files(&state);
    assert_eq!(list, ["> M a.rs", "  M a.rs"]);
}

const GIT_PATCH: &str = "diff --git a/a.rs b/a.rs\nindex 111..222 100644\n--- a/a.rs\n+++ b/a.rs\n@@ -1,2 +1,2 @@\n keep\n-x = 0\n+x = 1";

// Scenario: diff-review > Text of a change of ACP v2 > Patch of one tool call
#[test]
fn a_git_patch_shows_its_added_line() {
    let mut state = state();
    done(
        &mut state,
        "t1",
        vec![patch_content(
            vec![change("modify", "/work/app/a.rs", None)],
            Some(("git_patch", GIT_PATCH)),
        )],
    );
    open(&mut state);
    assert!(row_with(&state, "+x = 1").is_some());
}

// Only the section of the path of the row shows.
#[test]
fn a_patch_of_two_files_shows_only_the_section_of_the_row() {
    let mut state = state();
    let patch = format!(
        "{GIT_PATCH}\ndiff --git a/b.rs b/b.rs\n--- a/b.rs\n+++ b/b.rs\n@@ -1 +1 @@\n-p\n+q"
    );
    done(
        &mut state,
        "t1",
        vec![patch_content(
            vec![
                change("modify", "/work/app/a.rs", None),
                change("modify", "/work/app/b.rs", None),
            ],
            Some(("git_patch", &patch)),
        )],
    );
    open(&mut state);
    assert!(row_with(&state, "+x = 1").is_some());
    assert!(row_with(&state, "+q").is_none());
}

// Scenario: diff-review > Text of a change of ACP v2 > Change with no text
#[test]
fn a_delete_with_no_patch_has_no_text() {
    let mut state = state();
    done(
        &mut state,
        "t1",
        vec![patch_content(
            vec![change("delete", "/work/app/old.rs", None)],
            None,
        )],
    );
    open(&mut state);
    assert_eq!(files(&state), ["> delete old.rs"]);
    assert!(row_with(&state, "No text for this change").is_some());
}

// Scenario: diff-review > Text of a change of ACP v2 > Unknown patch format
#[test]
fn an_unknown_patch_format_is_not_shown() {
    let mut state = state();
    done(
        &mut state,
        "t1",
        vec![patch_content(
            vec![change("modify", "/work/app/a.rs", None)],
            Some(("fancy", "whatever")),
        )],
    );
    open(&mut state);
    assert!(row_with(&state, "Patch format fancy is not shown").is_some());
}

/// The line that the cursor is on, with a comment typed on it.
fn comment_on_cursor(state: &mut State, text: &str) {
    key(state, "c");
    type_text(state, text);
    key(state, "enter");
}

// Scenario: diff-review > Comment input > Write a comment
#[test]
fn a_comment_is_saved_with_enter() {
    let mut state = with_main();
    key(&mut state, "j");
    assert!(cursor_row(&state).contains("+let port = 8080;"));
    comment_on_cursor(&mut state, "Read it from the config");
    assert!(row_with(&state, "Read it from the config").is_some());
    assert!(cursor_row(&state).contains("+let port = 8080;"));
    // The input is closed: `j` moves the cursor again.
    key(&mut state, "k");
    assert!(cursor_row(&state).contains("-let port = 80;"));
}

// Scenario: diff-review > Comment input > Letters in the input
#[test]
fn letters_go_into_the_input_and_run_no_action() {
    let mut state = with_main();
    key(&mut state, "c");
    type_text(&mut state, "quit soon");
    assert!(is_open(&state));
    assert!(row_with(&state, "quit soon").is_some());
    assert!(state.take_commands().is_empty());
}

// Scenario: diff-review > Comment input > Cancel the input
#[test]
fn escape_closes_the_input_and_keeps_the_state() {
    let mut state = with_main();
    key(&mut state, "c");
    type_text(&mut state, "half");
    key(&mut state, "esc");
    assert!(is_open(&state));
    assert!(row_with(&state, "half").is_none());
    key(&mut state, "j");
    assert!(cursor_row(&state).contains("+let port = 8080;"));
}

// Scenario: diff-review > Comment input > Comment of two lines
#[test]
fn ctrl_j_adds_a_line_break() {
    let mut state = with_main();
    key(&mut state, "c");
    type_text(&mut state, "one");
    key(&mut state, "ctrl+j");
    type_text(&mut state, "two");
    key(&mut state, "enter");
    let list = rows(&state);
    let at = list.iter().position(|row| row.ends_with("one")).unwrap();
    assert!(list[at + 1].ends_with("two"));
    key(&mut state, "s");
    assert!(state.draft().ends_with("one\ntwo"));
}

// Scenario: diff-review > Editing in the comment input > Delete a word in the input
#[test]
fn ctrl_w_deletes_a_word_in_the_input() {
    let mut state = with_main();
    key(&mut state, "c");
    type_text(&mut state, "one two");
    key(&mut state, "ctrl+w");
    let input = view(&state)
        .rows
        .iter()
        .map(|row| row.plain_text())
        .find(|row| row.ends_with("one "))
        .is_some();
    assert!(input);
    key(&mut state, "enter");
    key(&mut state, "s");
    let text = state.draft();
    assert!(text.ends_with("\none"), "{text:?}");
    assert!(!text.contains("two"));
}

// A paste makes no chip, and a long paste stays plain text.
#[test]
fn a_paste_goes_into_the_input_as_text() {
    let mut state = with_main();
    key(&mut state, "c");
    state.update(Event::Paste(lines("p", 50)));
    key(&mut state, "enter");
    key(&mut state, "s");
    assert!(state.draft().contains("p50"));
    assert!(state.composer().chips().is_empty());
}

// Scenario: diff-review > Comment on a line > Comment shows below its line
#[test]
fn a_comment_shows_below_its_line_with_a_mark() {
    let mut state = with_main();
    key(&mut state, "j");
    comment_on_cursor(&mut state, "Read it from the config");
    let list = rows(&state);
    let at = list
        .iter()
        .position(|row| row.contains("+let port = 8080;"))
        .unwrap();
    assert_eq!(list[at].chars().nth(1), Some('▎'));
    assert!(list[at + 1].contains("Read it from the config"));
}

// Scenario: diff-review > Comment on a line > Change a comment
#[test]
fn enter_changes_the_comment_of_a_line() {
    let mut state = with_main();
    key(&mut state, "j");
    comment_on_cursor(&mut state, "old");
    key(&mut state, "enter");
    for _ in 0..3 {
        key(&mut state, "backspace");
    }
    type_text(&mut state, "new");
    key(&mut state, "enter");
    assert!(row_with(&state, "new").is_some());
    assert!(row_with(&state, "old").is_none());
    key(&mut state, "s");
    let text = state.draft();
    assert_eq!(text.matches("new").count(), 1);
}

// Scenario: diff-review > Comment on a line > Save an empty text
#[test]
fn an_empty_text_removes_the_comment() {
    let mut state = with_main();
    key(&mut state, "j");
    comment_on_cursor(&mut state, "old");
    key(&mut state, "c");
    for _ in 0..3 {
        key(&mut state, "backspace");
    }
    key(&mut state, "enter");
    assert!(row_with(&state, "old").is_none());
    assert!(row_with(&state, "▎").is_none());
}

// Scenario: diff-review > Delete a comment > Remove a comment
#[test]
fn d_removes_the_comment_and_its_mark() {
    let mut state = with_main();
    key(&mut state, "j");
    comment_on_cursor(&mut state, "note");
    key(&mut state, "d");
    assert!(row_with(&state, "note").is_none());
    assert!(row_with(&state, "▎").is_none());
}

// Scenario: diff-review > Delete a comment > Line with no comment
#[test]
fn d_on_a_line_with_no_comment_changes_nothing() {
    let mut state = with_main();
    key(&mut state, "j");
    comment_on_cursor(&mut state, "note");
    key(&mut state, "k");
    let before = rows(&state);
    key(&mut state, "d");
    assert_eq!(rows(&state), before);
}

// Scenario: diff-review > Anchor of a comment > Comment on a removed line
// Scenario: diff-review > Text of the submitted comments > Comment on a removed line
#[test]
fn a_comment_on_a_removed_line_keeps_the_base_side() {
    let mut state = state();
    let old = format!("{}\nold_call();\n{}", lines("a", 29), "z");
    let new = format!("{}\n{}", lines("a", 29), "z");
    done(
        &mut state,
        "t1",
        vec![diff("/work/app/src/main.rs", Some(&old), &new)],
    );
    open(&mut state);
    assert!(cursor_row(&state).contains("-old_call();"));
    comment_on_cursor(&mut state, "Why?");
    key(&mut state, "s");
    assert!(
        state
            .draft()
            .contains("src/main.rs:30 (removed line)\n> old_call();\nWhy?")
    );
}

const PATCH_WITH_HEADERS: &str =
    "diff --git a/a.rs b/a.rs\n--- a/a.rs\n+++ b/a.rs\n@@ -10,2 +10,2 @@\n keep\n-x = 0\n+x = 1";

#[test]
fn the_line_numbers_of_a_patch_come_from_its_hunk_headers() {
    let mut state = state();
    done(
        &mut state,
        "t1",
        vec![patch_content(
            vec![change("modify", "/work/app/a.rs", None)],
            Some(("git_patch", PATCH_WITH_HEADERS)),
        )],
    );
    open(&mut state);
    assert!(cursor_row(&state).contains("-x = 0"));
    comment_on_cursor(&mut state, "no");
    key(&mut state, "s");
    assert!(
        state
            .draft()
            .contains("a.rs:11 (removed line)\n> x = 0\nno")
    );
}

// Scenario: diff-review > Lines that take no comment > Header line of a patch
#[test]
fn the_cursor_never_reaches_a_header_line_of_a_patch() {
    let mut state = state();
    done(
        &mut state,
        "t1",
        vec![patch_content(
            vec![change("modify", "/work/app/a.rs", None)],
            Some(("git_patch", PATCH_WITH_HEADERS)),
        )],
    );
    open(&mut state);
    for _ in 0..5 {
        key(&mut state, "k");
    }
    assert!(row_with(&state, "diff --git a/a.rs b/a.rs").is_some());
    let at = cursor_row(&state);
    assert!(at.contains(" keep"), "{at}");
    let header = view(&state)
        .rows
        .into_iter()
        .find(|row| row.plain_text().contains("diff --git"))
        .unwrap();
    assert!(header.spans.iter().any(|span| span.style.dim));
}

// Scenario: diff-review > Lines that take no comment > Change with no text
#[test]
fn a_row_with_no_text_takes_no_comment() {
    let mut state = state();
    done(
        &mut state,
        "t1",
        vec![patch_content(
            vec![change("delete", "/work/app/old.rs", None)],
            None,
        )],
    );
    open(&mut state);
    key(&mut state, "c");
    assert_eq!(footer(&state), "No comment on this line");
    type_text(&mut state, "typed");
    assert!(row_with(&state, "typed").is_none());
}

// Scenario: diff-review > Life of the comments > Comments across a close of the review
#[test]
fn the_comments_stay_after_a_close() {
    let mut state = with_main();
    key(&mut state, "j");
    comment_on_cursor(&mut state, "keep me");
    key(&mut state, "q");
    assert!(!is_open(&state));
    open(&mut state);
    assert!(row_with(&state, "keep me").is_some());
}

// The comments go with their session.
#[test]
fn the_comments_go_with_their_session() {
    let mut state = with_main();
    key(&mut state, "j");
    comment_on_cursor(&mut state, "keep me");
    key(&mut state, "q");
    state.update(session_event(SessionEvent::Closed { id: "s1".into() }));
    state.update(opened("s2"));
    done_in(&mut state, "s2");
    open(&mut state);
    assert!(row_with(&state, "keep me").is_none());
}

fn done_in(state: &mut State, session: &str) {
    send_to(
        state,
        session,
        "t1",
        ToolStatus::Completed,
        vec![diff(
            "/work/app/src/main.rs",
            Some("fn a() {}\nlet port = 80;\nfn b() {}"),
            PORT,
        )],
    );
}

// Scenario: diff-review > Outdated comments > Line that stays
#[test]
fn a_comment_stays_when_its_line_stays() {
    let mut state = state();
    let old = lines("l", 40);
    let new = old.replace("l12\n", "let port = 8080;\n");
    done(
        &mut state,
        "t1",
        vec![diff("/work/app/a.rs", Some(&old), &new)],
    );
    open(&mut state);
    key(&mut state, "j");
    assert!(cursor_row(&state).contains("+let port = 8080;"));
    comment_on_cursor(&mut state, "Read it");
    let changed = new.replace("l40", "L40");
    done(
        &mut state,
        "t2",
        vec![diff("/work/app/a.rs", Some(&new), &changed)],
    );
    let list = rows(&state);
    assert!(list.iter().any(|row| row.contains("Read it")));
    assert!(!list.iter().any(|row| row.contains("outdated")));
}

// Scenario: diff-review > Outdated comments > Line that changes
#[test]
fn a_comment_of_a_changed_line_becomes_outdated() {
    let mut state = state();
    let old = lines("l", 40);
    let new = old.replace("l12\n", "let port = 8080;\n");
    done(
        &mut state,
        "t1",
        vec![diff("/work/app/a.rs", Some(&old), &new)],
    );
    open(&mut state);
    key(&mut state, "j");
    comment_on_cursor(&mut state, "Read it");
    let changed = new.replace("let port = 8080;", "let port = cfg.port;");
    done(
        &mut state,
        "t2",
        vec![diff("/work/app/a.rs", Some(&new), &changed)],
    );
    let outdated = row_with(&state, "outdated").expect("an outdated comment");
    assert!(outdated.contains("12"));
    assert!(outdated.contains("let port = 8080;"));
    // The cursor reaches it.
    for _ in 0..60 {
        key(&mut state, "j");
    }
    assert!(cursor_row(&state).contains("outdated"));
}

// Scenario: diff-review > Path with comments stays > Agent takes back a commented change
#[test]
fn a_path_with_a_comment_stays_in_the_list() {
    let mut state = state();
    done(
        &mut state,
        "t1",
        vec![diff("/work/app/a.rs", Some("one"), "two")],
    );
    open(&mut state);
    comment_on_cursor(&mut state, "why two");
    done(
        &mut state,
        "t2",
        vec![diff("/work/app/a.rs", Some("two"), "one")],
    );
    assert_eq!(files(&state).len(), 1);
    assert!(row_with(&state, "No change").is_some());
    assert!(row_with(&state, "outdated").is_some());
}

// Scenario: diff-review > Submit of the comments > Submit into an empty draft
#[test]
fn submit_puts_the_comments_in_an_empty_draft_and_sends_nothing() {
    let mut state = with_main();
    key(&mut state, "j");
    comment_on_cursor(&mut state, "Read it from the config");
    key(&mut state, "s");
    assert!(!is_open(&state));
    assert!(state.draft().starts_with("Review comments:"));
    assert_eq!(state.focus(), lott_core::shell::Focus::Composer);
    assert!(
        state
            .take_commands()
            .iter()
            .all(|command| !matches!(command, lott_core::ModelCommand::Prompt { .. }))
    );
}

// Scenario: diff-review > Submit of the comments > Submit into a draft with text
#[test]
fn submit_adds_an_empty_line_after_a_draft_with_text() {
    let mut state = state();
    type_text(&mut state, "Please fix these.");
    done(
        &mut state,
        "t1",
        vec![diff("/work/app/src/main.rs", Some("a\nb"), "a\nc")],
    );
    open(&mut state);
    comment_on_cursor(&mut state, "hm");
    key(&mut state, "s");
    assert_eq!(
        state.draft(),
        "Please fix these.\n\nReview comments:\n\nsrc/main.rs:2 (removed line)\n> b\nhm"
    );
    assert_eq!(state.composer().cursor(), state.composer().text().len());
}

// Scenario: diff-review > Submit of the comments > Comments after a submit
#[test]
fn submit_removes_the_comments() {
    let mut state = with_main();
    key(&mut state, "j");
    comment_on_cursor(&mut state, "one");
    key(&mut state, "k");
    comment_on_cursor(&mut state, "two");
    key(&mut state, "s");
    open(&mut state);
    assert!(row_with(&state, "one").is_none());
    assert!(row_with(&state, "two").is_none());
    assert!(row_with(&state, "▎").is_none());
}

// Scenario: diff-review > Text of the submitted comments > One comment
#[test]
fn the_text_of_one_comment() {
    let mut state = state();
    let old = lines("l", 20);
    let new = old.replace("l12\n", "let port = 8080;\n");
    done(
        &mut state,
        "t1",
        vec![diff("/work/app/src/main.rs", Some(&old), &new)],
    );
    open(&mut state);
    key(&mut state, "j");
    assert!(cursor_row(&state).contains("+let port = 8080;"));
    comment_on_cursor(&mut state, "Read it from the config");
    key(&mut state, "s");
    assert_eq!(
        state.draft(),
        "Review comments:\n\nsrc/main.rs:12\n> let port = 8080;\nRead it from the config"
    );
}

// Scenario: diff-review > Text of the submitted comments > Outdated comment
#[test]
fn an_outdated_comment_submits_its_old_line() {
    let mut state = state();
    let old = lines("l", 20);
    let new = old.replace("l12\n", "let port = 8080;\n");
    done(
        &mut state,
        "t1",
        vec![diff("/work/app/src/main.rs", Some(&old), &new)],
    );
    open(&mut state);
    key(&mut state, "j");
    comment_on_cursor(&mut state, "Use the config");
    let changed = new.replace("let port = 8080;", "let port = cfg.port;");
    done(
        &mut state,
        "t2",
        vec![diff("/work/app/src/main.rs", Some(&old), &changed)],
    );
    key(&mut state, "s");
    assert_eq!(
        state.draft(),
        "Review comments:\n\nsrc/main.rs:12\n> let port = 8080;\nUse the config"
    );
}

// Scenario: diff-review > Order of the submitted comments > Comments in two files
#[test]
fn the_comments_follow_the_file_list_then_the_diff_lines() {
    let mut state = state();
    done(
        &mut state,
        "t1",
        vec![diff("/work/app/a.rs", Some("p\nq"), "p2\nq2")],
    );
    done(
        &mut state,
        "t2",
        vec![diff("/work/app/b.rs", Some("r"), "r2")],
    );
    open(&mut state);
    key(&mut state, "n");
    comment_on_cursor(&mut state, "in b");
    key(&mut state, "n");
    key(&mut state, "j");
    key(&mut state, "j");
    comment_on_cursor(&mut state, "a second");
    key(&mut state, "k");
    key(&mut state, "k");
    comment_on_cursor(&mut state, "a first");
    key(&mut state, "s");
    let text = state.draft();
    let first = text.find("a first").unwrap();
    let second = text.find("a second").unwrap();
    let b = text.find("in b").unwrap();
    assert!(first < second && second < b, "{text}");
}

// Scenario: diff-review > Submit with no comment > Nothing to submit
#[test]
fn submit_with_no_comment_leaves_the_draft_as_it_was() {
    let mut state = state();
    type_text(&mut state, "abc");
    done(
        &mut state,
        "t1",
        vec![diff("/work/app/a.rs", Some("x"), "y")],
    );
    open(&mut state);
    key(&mut state, "s");
    assert_eq!(footer(&state), "No comment to submit");
    assert!(is_open(&state));
    assert_eq!(state.draft(), "abc");
}

// Scenario: diff-review > Live update of the review > Tool call completes while the review is open
#[test]
fn a_new_tool_call_adds_a_row_and_keeps_the_selection() {
    let mut state = state();
    done(
        &mut state,
        "t1",
        vec![diff("/work/app/a.rs", Some("x"), "y")],
    );
    done(
        &mut state,
        "t2",
        vec![diff("/work/app/b.rs", Some("x"), "y")],
    );
    open(&mut state);
    key(&mut state, "n");
    assert!(selected(&state).contains("b.rs"));
    send(
        &mut state,
        "t3",
        ToolStatus::InProgress,
        vec![diff("/work/app/c.rs", Some("x"), "y")],
    );
    done(
        &mut state,
        "t3",
        vec![diff("/work/app/c.rs", Some("x"), "y")],
    );
    let list = files(&state);
    assert_eq!(list.len(), 3);
    assert!(list[2].contains("c.rs"));
    assert!(selected(&state).contains("b.rs"));
}

// The cursor stays on its line when the diff has it.
#[test]
fn the_cursor_stays_on_its_line_after_a_live_update() {
    let mut state = two_hunks();
    key(&mut state, "]");
    let before = cursor_row(&state);
    let old = lines("l", 20);
    let new = old
        .replace("l1\n", "L1\n")
        .replace("l20", "L20")
        .replace("l10\n", "l10x\n");
    done(
        &mut state,
        "t2",
        vec![diff("/work/app/a.rs", Some(&old), &new)],
    );
    assert_eq!(cursor_row(&state).trim(), before.trim());
}

// Scenario: diff-review > Copy of a diff > Copy a changed file
#[test]
fn y_copies_the_diff_of_the_selected_file() {
    let mut state = state();
    done(
        &mut state,
        "t1",
        vec![diff("/work/app/src/main.rs", Some("one"), "two")],
    );
    open(&mut state);
    key(&mut state, "y");
    let copy = state.take_copy().expect("a copy request");
    let text = copy.text;
    let mut lines = text.lines();
    assert_eq!(lines.next(), Some("--- src/main.rs"));
    assert_eq!(lines.next(), Some("+++ src/main.rs"));
    assert!(lines.next().unwrap().starts_with("@@"));
    assert!(text.lines().any(|line| line == "-one"));
    assert!(text.lines().any(|line| line == "+two"));
    assert_eq!(copy.label, format!("Copied {} lines", text.lines().count()));
}

// A new file copies from `/dev/null`.
#[test]
fn a_new_file_copies_from_dev_null() {
    let mut state = state();
    done(
        &mut state,
        "t1",
        vec![diff("/work/app/new.rs", None, "a\nb")],
    );
    open(&mut state);
    key(&mut state, "y");
    let text = state.take_copy().unwrap().text;
    assert!(text.starts_with("--- /dev/null\n+++ new.rs\n"));
}

// Scenario: diff-review > Copy of a diff > Copy a change with no text
#[test]
fn a_change_with_no_text_copies_nothing() {
    let mut state = state();
    done(
        &mut state,
        "t1",
        vec![patch_content(
            vec![change("delete", "/work/app/old.rs", None)],
            None,
        )],
    );
    open(&mut state);
    key(&mut state, "y");
    assert_eq!(footer(&state), "No text to copy");
    assert!(state.take_copy().is_none());
}

fn with_child() -> State {
    let mut state = state();
    state.update(update_of(
        "s1",
        SessionUpdate::Subagent(Box::new(SubagentUpdate {
            session: "c1".into(),
            ..SubagentUpdate::default()
        })),
    ));
    send_to(
        &mut state,
        "c1",
        "ct",
        ToolStatus::Completed,
        vec![diff("/work/app/c.rs", Some("x"), "y")],
    );
    done(
        &mut state,
        "pt",
        vec![diff("/work/app/p.rs", Some("x"), "y")],
    );
    state.set_child_view(Some("c1".into()));
    state
}

// Scenario: diff-review > Review of a child session > Changes of a child
#[test]
fn the_review_of_a_child_shows_only_its_changes() {
    let mut state = with_child();
    open(&mut state);
    let list = files(&state);
    assert_eq!(list.len(), 1);
    assert!(list[0].contains("c.rs"));
}

// The review of the parent shows no change of the child.
#[test]
fn the_review_of_a_parent_leaves_out_its_children() {
    let mut state = with_child();
    state.set_child_view(None);
    open(&mut state);
    let list = files(&state);
    assert_eq!(list.len(), 1);
    assert!(list[0].contains("p.rs"));
}

// Scenario: diff-review > Review of a child session > Comment in a child review
#[test]
fn a_child_review_takes_no_comment() {
    let mut state = with_child();
    open(&mut state);
    key(&mut state, "c");
    assert_eq!(footer(&state), "Not possible for a subagent");
    type_text(&mut state, "typed");
    assert!(row_with(&state, "typed").is_none());
    key(&mut state, "s");
    assert_eq!(footer(&state), "Not possible for a subagent");
}

// Scenario: diff-review > Review of a loaded session > Replay with a diff
#[test]
fn a_replayed_diff_has_a_row() {
    let mut state = state();
    state.update(session_event(SessionEvent::Update {
        session: "s1".into(),
        time: None,
        update: SessionUpdate::ToolCall(Box::new(ToolCallUpdate {
            id: ToolCallId::from("t1"),
            status: Field::Value(ToolStatus::Completed),
            content: Field::Value(vec![diff("/work/app/a.rs", Some("x"), "y")]),
            ..ToolCallUpdate::default()
        })),
    }));
    state.update(update_of("s1", SessionUpdate::StaleToolCalls));
    open(&mut state);
    assert_eq!(files(&state).len(), 1);
    assert!(files(&state)[0].contains("a.rs"));
}

// Scenario: diff-review > Close and open again > Selection across a close
#[test]
fn the_review_opens_with_the_path_of_the_last_close() {
    let mut state = two_files();
    key(&mut state, "n");
    key(&mut state, "q");
    open(&mut state);
    assert!(selected(&state).contains("b.rs"));
}

// Scenario: diff-review > Close and open again > Session switch
#[test]
fn a_session_switch_closes_the_review() {
    let mut state = two_files();
    state.update(opened("s2"));
    open(&mut state);
    assert!(is_open(&state));
    key(&mut state, "alt+.");
    assert!(!is_open(&state));
    assert_eq!(state.visible().unwrap().id.0.as_str(), "s2");
}

// A state that is reported running keeps the review working.
#[test]
fn the_review_works_while_a_turn_runs() {
    let mut state = state();
    state.update(update_of(
        "s1",
        SessionUpdate::State(StateReport {
            state: ReportedState::Running,
            stop_reason: None,
            background: None,
        }),
    ));
    done(
        &mut state,
        "t1",
        vec![diff("/work/app/a.rs", Some("x"), "y")],
    );
    open(&mut state);
    assert_eq!(files(&state).len(), 1);
}
