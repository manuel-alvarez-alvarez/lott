//! File and process tests of the `transcript` capability: the export to a
//! file and the transcript in the external editor.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use jiff::civil::date;
use lott_core::model::{ContentBlock, MessageKind, SessionEvent, SessionUpdate};
use lott_core::{AgentEvent, Event, ExportRequest, Key, State};
use lott_host::{Environment, ProcessEditor, write_export_at};
use tempfile::TempDir;

fn request(dir: &Path, path: Option<&str>, session_id: &str) -> ExportRequest {
    ExportRequest {
        text: "# Port race\n".to_owned(),
        path: path.map(str::to_owned),
        session_id: session_id.to_owned(),
        directory: dir.to_path_buf(),
        home: Some(dir.join("home")),
    }
}

fn noon() -> jiff::civil::DateTime {
    date(2026, 12, 6).at(14, 5, 9, 0)
}

// Scenario: transcript > Export to a file > Export to a path
#[test]
fn the_export_writes_the_text_to_a_relative_path_and_says_so() {
    let root = TempDir::new().unwrap();
    fs::create_dir(root.path().join("notes")).unwrap();

    let message = write_export_at(&request(root.path(), Some("notes/a.md"), "s1"), noon());

    assert_eq!(message, "Wrote notes/a.md");
    assert_eq!(
        fs::read_to_string(root.path().join("notes/a.md")).unwrap(),
        "# Port race\n"
    );
}

#[test]
fn a_path_that_starts_with_a_tilde_starts_at_the_home_directory() {
    let root = TempDir::new().unwrap();
    fs::create_dir(root.path().join("home")).unwrap();

    let message = write_export_at(&request(root.path(), Some("~/b.md"), "s1"), noon());

    assert_eq!(message, "Wrote ~/b.md");
    assert!(root.path().join("home/b.md").exists());
}

// Scenario: transcript > Export to a file > File that exists
#[test]
fn the_export_does_not_write_over_a_file() {
    let root = TempDir::new().unwrap();
    fs::write(root.path().join("a.md"), "mine").unwrap();

    let message = write_export_at(&request(root.path(), Some("a.md"), "s1"), noon());

    assert_eq!(message, "File exists");
    assert_eq!(
        fs::read_to_string(root.path().join("a.md")).unwrap(),
        "mine"
    );
}

// Scenario: transcript > Export to a file > Directory that does not exist
#[test]
fn the_export_to_a_missing_directory_shows_the_system_error() {
    let root = TempDir::new().unwrap();

    let message = write_export_at(
        &request(root.path(), Some("/no/such/dir/a.md"), "s1"),
        noon(),
    );

    assert!(
        message.starts_with("Cannot write /no/such/dir/a.md: "),
        "{message}"
    );
    assert!(message.contains("No such file or directory"), "{message}");
}

// Scenario: transcript > Default export file > Default name
#[test]
fn the_default_file_has_the_session_and_the_local_time_in_its_name() {
    let root = TempDir::new().unwrap();

    let message = write_export_at(&request(root.path(), None, "sess_abc123456"), noon());

    assert_eq!(message, "Wrote lott-sess_abc-20261206-140509.md");
    assert!(
        root.path()
            .join("lott-sess_abc-20261206-140509.md")
            .exists()
    );
}

// Scenario: transcript > Default export file > Session ID with a path separator
#[test]
fn a_session_id_with_path_separators_cannot_leave_the_directory() {
    let root = TempDir::new().unwrap();

    let message = write_export_at(&request(root.path(), None, "../../etc/x"), noon());

    assert!(message.starts_with("Wrote lott-______et-"), "{message}");
    let names: Vec<String> = fs::read_dir(root.path())
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    assert!(
        names.iter().any(|name| name.starts_with("lott-______et-")),
        "{names:?}"
    );
}

fn script(root: &Path, body: &str) -> PathBuf {
    let path = root.join("ed");
    fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    path
}

// Scenario: transcript > Transcript in the external editor > Open and close the editor
#[test]
fn the_viewer_editor_gets_a_private_markdown_file_that_is_gone_after_the_editor() {
    let root = TempDir::new().unwrap();
    let copy = root.path().join("copy");
    let name = root.path().join("name");
    let program = script(
        root.path(),
        &format!(
            "cp -p \"$1\" '{}'; printf '%s' \"$1\" > '{}'; printf 'changed' > \"$1\"",
            copy.display(),
            name.display()
        ),
    );
    let temp = root.path().join("tmp");
    fs::create_dir_all(&temp).unwrap();
    let editor = ProcessEditor::in_dir(
        [("VISUAL", program.to_str().unwrap())]
            .into_iter()
            .collect::<Environment>(),
        temp,
    );
    let mut state = State::default();
    state.update(Event::Agent(AgentEvent::Session(SessionEvent::Opened {
        id: "s1".into(),
        cwd: PathBuf::from("/work"),
        additional_directories: Vec::new(),
    })));
    state.update(Event::Agent(AgentEvent::Session(SessionEvent::Update {
        session: "s1".into(),
        time: None,
        update: SessionUpdate::MessageChunk {
            kind: MessageKind::Agent,
            id: Some("a1".into()),
            block: ContentBlock::Text("Done".into()),
        },
    })));
    let before = state.export_text();
    state.update(Event::Key(Key::parse("f3").unwrap()));
    state.update(Event::Key(Key::parse("v").unwrap()));

    let text = state.take_editor_request().expect("an editor request");
    let outcome = editor.edit(&text, &mut || {}, &mut || {});
    state.update(Event::Editor(outcome));

    assert!(fs::read_to_string(&name).unwrap().ends_with(".md"));
    assert_eq!(
        fs::metadata(&copy).unwrap().permissions().mode() & 0o777,
        0o600
    );
    assert_eq!(fs::read_to_string(&copy).unwrap(), before.clone().unwrap());
    assert!(!Path::new(&fs::read_to_string(&name).unwrap()).exists());
    assert_eq!(state.export_text(), before, "the timeline is the same");
}

// ---- The system viewer of a media item ----

/// A program named like the opener that writes its argument to `args`.
fn fake_opener(bin: &Path, args: &Path) {
    fs::create_dir_all(bin).unwrap();
    let program = bin.join(lott_host::opener_name());
    fs::write(
        &program,
        format!("#!/bin/sh\nprintf '%s' \"$1\" > '{}'\n", args.display()),
    )
    .unwrap();
    fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
}

// Scenario: transcript > Open a media item > Open an image
#[test]
fn an_image_goes_to_a_file_in_the_media_directory_and_the_opener_gets_its_path() {
    let root = TempDir::new().unwrap();
    let args = root.path().join("args");
    fake_opener(&root.path().join("bin"), &args);
    let env: Environment = [
        ("PATH", root.path().join("bin").into_os_string()),
        ("XDG_CACHE_HOME", root.path().join("c").into_os_string()),
        ("HOME", root.path().join("home").into_os_string()),
    ]
    .into_iter()
    .collect();

    let outcome = lott_host::open_media(&env, b"\x89PNG", "png");

    assert_eq!(outcome, lott_core::OpenOutcome::Started);
    let opened = PathBuf::from(fs::read_to_string(&args).unwrap());
    assert_eq!(opened.parent().unwrap(), root.path().join("c/lott/media"));
    assert_eq!(opened.extension().unwrap(), "png");
    assert_eq!(fs::read(&opened).unwrap(), b"\x89PNG");
    let mode = fs::metadata(&opened).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, 0o600);
}

// Scenario: transcript > Open a media item > Opener that fails
#[test]
fn a_missing_opener_fails() {
    let root = TempDir::new().unwrap();
    let env: Environment = [
        ("PATH", root.path().join("empty").into_os_string()),
        ("XDG_CACHE_HOME", root.path().join("c").into_os_string()),
    ]
    .into_iter()
    .collect();

    assert_eq!(
        lott_host::open_media(&env, b"x", "png"),
        lott_core::OpenOutcome::Failed
    );
}
