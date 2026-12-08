//! File and process tests of the `composer` capability: the history file and
//! the external editor.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, UNIX_EPOCH};

use lott_core::composer::rfc3339_utc;
use lott_core::model::SessionEvent;
use lott_core::{AgentEvent, Chip, Event, Key, Settings, State};
use lott_host::{Dirs, Environment, LottFile, ProcessEditor, read_history, write_history};
use tempfile::TempDir;

fn key(name: &str) -> Event {
    Event::Key(Key::parse(name).expect("valid key name"))
}

fn typed(state: &mut State, text: &str) {
    for c in text.chars() {
        state.update(Event::Key(Key::plain(lott_core::KeyCode::Char(c))));
    }
}

fn dirs(root: &Path) -> Dirs {
    Dirs {
        state: root.join("state"),
        cache: root.join("cache"),
    }
}

fn state_with_history_size(size: u32) -> State {
    let mut settings = Settings::default();
    settings.composer.history_size = size;
    State::new(settings, Vec::new())
}

fn lines(count: usize) -> String {
    (1..=count)
        .map(|n| format!("l{n}"))
        .collect::<Vec<_>>()
        .join("\n")
}

fn file_lines(dirs: &Dirs) -> Vec<String> {
    fs::read_to_string(dirs.path(LottFile::History))
        .expect("the history file exists")
        .lines()
        .map(str::to_owned)
        .collect()
}

#[test]
fn the_time_of_an_entry_is_rfc_3339_in_utc() {
    // 1 700 000 000 seconds after the epoch, from `date -u -d @1700000000`.
    let time = UNIX_EPOCH + Duration::from_secs(1_700_000_000);
    assert_eq!(rfc3339_utc(time), "2023-11-14T22:13:20Z");
    let leap_day = UNIX_EPOCH + Duration::from_secs(1_709_164_800);
    assert_eq!(rfc3339_utc(leap_day), "2024-02-29T00:00:00Z");
}

fn return_to_idle(state: &mut State) {
    state.update(Event::Agent(AgentEvent::Session(SessionEvent::Update {
        session: "s1".into(),
        time: None,
        update: lott_core::model::SessionUpdate::State(lott_core::model::StateReport {
            state: lott_core::model::ReportedState::Idle,
            stop_reason: None,
            background: None,
        }),
    })));
}

// Scenario: composer > History entry > Fields of an entry
#[test]
fn the_history_file_has_one_json_object_for_each_entry() {
    let root = TempDir::new().unwrap();
    let dirs = dirs(root.path());
    let mut state = State::default();
    state.update(Event::Agent(AgentEvent::Session(SessionEvent::Opened {
        id: "s1".into(),
        cwd: PathBuf::from("/work/app"),
        additional_directories: Vec::new(),
    })));
    typed(&mut state, "fix the test");
    state.update(key("enter"));
    assert!(state.take_history_dirty());
    write_history(&dirs, state.history().entries()).unwrap();

    let last = file_lines(&dirs).pop().expect("a line");
    let object: serde_json::Value = serde_json::from_str(&last).expect("a JSON object");
    assert_eq!(object["kind"], "prompt");
    assert_eq!(object["text"], "fix the test");
    assert_eq!(object["cwd"], "/work/app");
    let time = object["time"].as_str().expect("a time");
    let shape: Vec<bool> = time.chars().map(|c| c.is_ascii_digit()).collect();
    assert_eq!(time.len(), 20);
    assert!(time.ends_with('Z') && time.as_bytes()[10] == b'T');
    assert!(shape[..4].iter().all(|d| *d));
}

// Scenario: composer > History limits > Full history
#[test]
fn a_full_history_drops_the_oldest_entry_from_the_file() {
    let root = TempDir::new().unwrap();
    let dirs = dirs(root.path());
    let mut state = state_with_history_size(3);
    state.update(Event::Agent(AgentEvent::Session(SessionEvent::Opened {
        id: "s1".into(),
        cwd: PathBuf::from("/work/app"),
        additional_directories: Vec::new(),
    })));
    for prompt in ["p1", "p2", "p3", "p4"] {
        typed(&mut state, prompt);
        state.update(key("enter"));
        assert!(state.take_history_dirty());
        write_history(&dirs, state.history().entries()).unwrap();
        return_to_idle(&mut state);
    }
    let texts: Vec<String> = file_lines(&dirs)
        .iter()
        .map(|line| {
            let object: serde_json::Value = serde_json::from_str(line).unwrap();
            object["text"].as_str().unwrap().to_owned()
        })
        .collect();
    assert_eq!(texts, ["p2", "p3", "p4"]);
}

// Scenario: composer > History turned off > No history file
#[test]
fn a_history_size_of_zero_writes_no_file() {
    let root = TempDir::new().unwrap();
    let dirs = dirs(root.path());
    let mut state = state_with_history_size(0);
    state.update(Event::Agent(AgentEvent::Session(SessionEvent::Opened {
        id: "s1".into(),
        cwd: PathBuf::from("/work/app"),
        additional_directories: Vec::new(),
    })));
    typed(&mut state, "hello");
    state.update(key("enter"));
    assert!(!state.take_history_dirty());
    write_history(&dirs, state.history().entries()).unwrap();
    assert!(!dirs.path(LottFile::History).exists());

    state.update(key("up"));
    assert_eq!(state.draft(), "");
}

fn write_file(dirs: &Dirs, content: &str) {
    dirs.write(LottFile::History, content.as_bytes()).unwrap();
}

// Scenario: composer > History of earlier runs > Entry of an earlier run in a different directory
#[test]
fn an_entry_of_another_directory_is_in_the_history() {
    let root = TempDir::new().unwrap();
    let dirs = dirs(root.path());
    write_file(
        &dirs,
        "{\"kind\":\"prompt\",\"text\":\"old prompt\",\"cwd\":\"/other\",\"time\":\"2026-01-01T00:00:00Z\"}\n",
    );
    let mut state = State::default();
    state.load_history(read_history(&dirs));
    state.update(key("up"));
    assert_eq!(state.draft(), "old prompt");
}

// Scenario: composer > History of earlier runs > Broken line
#[test]
fn a_broken_line_is_skipped() {
    let root = TempDir::new().unwrap();
    let dirs = dirs(root.path());
    write_file(
        &dirs,
        "not json\n[1]\n{\"kind\":\"prompt\"}\n{\"text\":\"good\"}\n",
    );
    let entries = read_history(&dirs);
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].text, "good");
    // A line with no `kind` has the kind `prompt`.
    assert_eq!(entries[0].kind, "prompt");
}

#[test]
fn the_history_uses_only_the_newest_entries_of_the_file() {
    let root = TempDir::new().unwrap();
    let dirs = dirs(root.path());
    let content: String = (1..=5)
        .map(|n| format!("{{\"text\":\"p{n}\"}}\n"))
        .collect();
    write_file(&dirs, &content);
    let mut state = state_with_history_size(2);
    state.load_history(read_history(&dirs));
    let texts: Vec<_> = state
        .history()
        .entries()
        .iter()
        .map(|e| e.text.clone())
        .collect();
    assert_eq!(texts, ["p4", "p5"]);
}

/// A shell script that works as an editor. `body` can use `$1`, the file.
fn script(root: &Path, name: &str, body: &str) -> PathBuf {
    let path = root.join(name);
    fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    path
}

fn editor(root: &Path, visual: Option<&str>, editor: Option<&str>) -> ProcessEditor {
    let variables = [("VISUAL", visual), ("EDITOR", editor)]
        .into_iter()
        .filter_map(|(name, value)| Some((name, value?)));
    let temp = root.join("tmp");
    fs::create_dir_all(&temp).unwrap();
    ProcessEditor::in_dir(variables.collect::<Environment>(), temp)
}

/// Press `Ctrl+G`, run the editor and give the outcome to the state.
/// Return whether the terminal was suspended and resumed.
fn edit(state: &mut State, editor: &ProcessEditor) -> (bool, bool) {
    state.update(key("ctrl+g"));
    let draft = state.take_editor_request().expect("an editor request");
    let (mut suspended, mut resumed) = (false, false);
    let outcome = editor.edit(&draft, &mut || suspended = true, &mut || resumed = true);
    state.update(Event::Editor(outcome));
    (suspended, resumed)
}

// Scenario: composer > External editor program > Editor with an argument
#[test]
fn the_editor_gets_its_arguments_and_the_path_of_the_file() {
    let root = TempDir::new().unwrap();
    let log = root.path().join("args");
    let program = script(
        root.path(),
        "code",
        &format!("printf '%s\\n' \"$@\" > '{}'", log.display()),
    );
    let visual = format!("{} --wait", program.display());
    let editor = editor(root.path(), Some(&visual), Some("vi"));
    let mut state = State::default();
    edit(&mut state, &editor);

    let args: Vec<String> = fs::read_to_string(log)
        .unwrap()
        .lines()
        .map(str::to_owned)
        .collect();
    assert_eq!(args.len(), 2);
    assert_eq!(args[0], "--wait");
    assert!(args[1].starts_with(root.path().join("tmp").to_str().unwrap()));
}

#[test]
fn an_empty_visual_gives_the_value_of_editor() {
    let root = TempDir::new().unwrap();
    let log = root.path().join("ran");
    let program = script(root.path(), "ed", &format!("touch '{}'", log.display()));
    let editor = editor(root.path(), Some(""), Some(program.to_str().unwrap()));
    let mut state = State::default();
    edit(&mut state, &editor);
    assert!(log.exists());
}

// Scenario: composer > External editor program > No editor
#[test]
fn without_an_editor_no_process_starts() {
    let root = TempDir::new().unwrap();
    let editor = editor(root.path(), None, None);
    let mut state = State::default();
    let (suspended, resumed) = edit(&mut state, &editor);
    assert_eq!(state.footer_message(), Some("Set VISUAL or EDITOR"));
    assert!(!suspended && !resumed);
    assert_eq!(fs::read_dir(root.path().join("tmp")).unwrap().count(), 0);
}

// Scenario: composer > External editor run > Editor program does not exist
#[test]
fn an_editor_that_does_not_exist_shows_the_system_error() {
    let root = TempDir::new().unwrap();
    let editor = editor(root.path(), None, Some("no-such-editor"));
    let mut state = State::default();
    typed(&mut state, "old");
    edit(&mut state, &editor);
    let message = state.footer_message().expect("a message");
    assert!(
        message.starts_with("Could not start the editor: "),
        "{message}"
    );
    assert!(message.len() > "Could not start the editor: ".len());
    assert_eq!(state.draft(), "old");
    assert_eq!(fs::read_dir(root.path().join("tmp")).unwrap().count(), 0);
}

#[test]
fn the_terminal_is_released_while_the_editor_runs() {
    let root = TempDir::new().unwrap();
    let program = script(root.path(), "ed", "true");
    let editor = editor(root.path(), Some(program.to_str().unwrap()), None);
    let mut state = State::default();
    assert_eq!(edit(&mut state, &editor), (true, true));
}

// Scenario: composer > Draft in the external editor > Content of the file
#[test]
fn the_editor_gets_a_private_markdown_file_with_the_text_of_the_chips() {
    let root = TempDir::new().unwrap();
    let copy = root.path().join("copy");
    let name = root.path().join("name");
    let program = script(
        root.path(),
        "ed",
        &format!(
            "cp -p \"$1\" '{}'; printf '%s' \"$1\" > '{}'",
            copy.display(),
            name.display()
        ),
    );
    let editor = editor(root.path(), Some(program.to_str().unwrap()), None);
    let mut state = State::default();
    typed(&mut state, "see ");
    state.insert_chip(Chip::mention("@src/main.rs"));
    state.update(Event::Paste(lines(10)));
    edit(&mut state, &editor);

    assert!(fs::read_to_string(name).unwrap().ends_with(".md"));
    let mode = fs::metadata(&copy).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, 0o600);
    assert_eq!(
        fs::read_to_string(copy).unwrap(),
        format!("see @src/main.rs{}", lines(10))
    );
}

// Scenario: composer > Draft in the external editor > File after a failed editor
#[test]
fn the_file_is_gone_after_an_editor_that_fails() {
    let root = TempDir::new().unwrap();
    let name = root.path().join("name");
    let program = script(
        root.path(),
        "ed",
        &format!("printf '%s' \"$1\" > '{}'; exit 1", name.display()),
    );
    let editor = editor(root.path(), Some(program.to_str().unwrap()), None);
    let mut state = State::default();
    edit(&mut state, &editor);
    let path = fs::read_to_string(name).unwrap();
    assert!(!Path::new(&path).exists());
}

// Scenario: composer > Result of the external editor > Editor fails
#[test]
fn an_editor_with_status_1_leaves_the_draft() {
    let root = TempDir::new().unwrap();
    let program = script(root.path(), "ed", "printf 'new text' > \"$1\"; exit 1");
    let editor = editor(root.path(), Some(program.to_str().unwrap()), None);
    let mut state = State::default();
    typed(&mut state, "old");
    edit(&mut state, &editor);
    assert_eq!(state.draft(), "old");
    assert_eq!(state.footer_message(), Some("Editor exited with status 1"));
}

// Scenario: composer > Result of the external editor > Editor is killed
#[test]
fn an_editor_that_a_signal_stops_leaves_the_draft() {
    let root = TempDir::new().unwrap();
    let program = script(root.path(), "ed", "kill -9 $$");
    let editor = editor(root.path(), Some(program.to_str().unwrap()), None);
    let mut state = State::default();
    typed(&mut state, "old");
    edit(&mut state, &editor);
    assert_eq!(state.draft(), "old");
    assert_eq!(
        state.footer_message(),
        Some("Editor stopped by signal SIGKILL")
    );
}

#[test]
fn an_editor_that_saves_text_replaces_the_draft() {
    let root = TempDir::new().unwrap();
    let program = script(root.path(), "ed", "printf 'new text\\n' > \"$1\"");
    let editor = editor(root.path(), Some(program.to_str().unwrap()), None);
    let mut state = State::default();
    typed(&mut state, "old");
    edit(&mut state, &editor);
    assert_eq!(state.draft(), "new text");
}
