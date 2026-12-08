//! Host tests of the `prompt-attachments` capability: file index, ignore rules,
//! symbolic links, index limit, directory read at limit, submit-time file
//! resolution, clipboard image programs and timeout, and pasted image files.

use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

use lott_core::attachments::{
    INDEX_LIMIT, MentionResolution, MentionTarget, PastedPathOutcome, build_prompt_content,
};
use lott_core::composer::Chip;
use lott_core::model::{
    ContentBlock, ReportedState, ResourceBody, SessionEvent, SessionId, SessionUpdate, StateReport,
    StopReason,
};
use lott_core::settings::Embed;
use lott_core::{
    Abilities, AgentEvent, ClipboardImageOutcome, Event, IndexEvent, IndexRequest, Key, KeyCode,
    ModelCommand, ResolvedPrompt, State,
};
use lott_host::{
    Environment, build_file_index, build_file_index_with_limit, inspect_pasted_path,
    read_clipboard_image_linux, read_directory_at_limit, resolve_mention_target,
};
use tempfile::TempDir;

const PNG_BYTES: &[u8] = b"\x89PNG\r\n\x1a\n\x00\x00\x00\rIHDR\x00\x00\x00\x01";
const JPEG_BYTES: &[u8] = &[0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x10, b'J', b'F', b'I', b'F'];

fn clean_env(root: &Path) -> Environment {
    [
        ("HOME", root.join("home").to_string_lossy().into_owned()),
        (
            "XDG_CONFIG_HOME",
            root.join("config").to_string_lossy().into_owned(),
        ),
    ]
    .into_iter()
    .collect()
}

fn write_file(path: &Path, bytes: &[u8]) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(path, bytes).unwrap();
}

fn make_executable(path: &Path, script: &str) {
    write_file(path, script.as_bytes());
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

fn key(name: &str) -> Event {
    Event::Key(Key::parse(name).expect("valid key name"))
}

fn typed(state: &mut State, text: &str) {
    for c in text.chars() {
        state.update(Event::Key(Key::plain(KeyCode::Char(c))));
    }
}

fn state_for_dir(dir: &Path, additional: Vec<PathBuf>, abilities: Abilities) -> State {
    let mut state = State::default();
    state.set_directory(dir.to_path_buf());
    state.update(Event::Agent(AgentEvent::Abilities {
        abilities,
        auth_methods: Vec::new(),
    }));
    state.update(Event::Agent(AgentEvent::Connected {
        name: "Fake".into(),
    }));
    state.update(Event::Agent(AgentEvent::Session(SessionEvent::Opened {
        id: "s1".into(),
        cwd: dir.to_path_buf(),
        additional_directories: additional,
    })));
    let _ = state.take_commands();
    state
}

fn pump_index(state: &mut State, env: &Environment) {
    for req in state.take_index_requests() {
        match req {
            IndexRequest::Build {
                generation,
                run_dir,
                additional_dirs,
            } => {
                let built = build_file_index(&run_dir, &additional_dirs, env, |_| {});
                state.update(Event::Index(IndexEvent::Finished {
                    generation,
                    entries: built.entries,
                    at_limit: built.at_limit,
                }));
            }
            IndexRequest::ReadDir {
                generation,
                run_dir,
                additional_dirs,
                dir_prefix,
            } => {
                let entries = read_directory_at_limit(&run_dir, &additional_dirs, &dir_prefix, env);
                state.update(Event::Index(IndexEvent::DirEntries {
                    generation,
                    dir_prefix,
                    entries,
                }));
            }
        }
    }
}

// Scenario: prompt-attachments > File index > Files of the run directory
#[test]
fn run_directory_entries_include_relative_directories_and_files() {
    let root = TempDir::new().unwrap();
    let app = root.path().join("app");
    write_file(&app.join("src/main.rs"), b"fn main() {}");
    let env = clean_env(root.path());

    let mut state = state_for_dir(&app, Vec::new(), Abilities::default());
    typed(&mut state, "@");
    pump_index(&mut state, &env);

    let paths: Vec<String> = state
        .mention_list()
        .unwrap()
        .rows
        .into_iter()
        .map(|e| e.path)
        .collect();
    assert_eq!(paths, ["src/", "src/main.rs"]);
}

// Scenario: prompt-attachments > File index > File of an additional directory
#[test]
fn additional_directory_entries_use_absolute_paths() {
    let root = TempDir::new().unwrap();
    let app = root.path().join("app");
    let lib = root.path().join("lib");
    write_file(&app.join("main.rs"), b"");
    write_file(&lib.join("util.rs"), b"");
    let env = clean_env(root.path());

    let mut state = state_for_dir(&app, vec![lib.clone()], Abilities::default());
    typed(&mut state, "@util");
    pump_index(&mut state, &env);

    let expected = lib.join("util.rs").to_string_lossy().into_owned();
    let paths: Vec<String> = state
        .mention_list()
        .unwrap()
        .rows
        .into_iter()
        .map(|e| e.path)
        .collect();
    assert_eq!(paths, [expected]);
}

// Scenario: prompt-attachments > Ignore rules of the index > Ignored directory
#[test]
fn gitignore_excludes_ignored_directory_even_outside_git_repo() {
    let root = TempDir::new().unwrap();
    let app = root.path().join("app");
    write_file(&app.join(".gitignore"), b"target/\n");
    write_file(&app.join("target/debug/app"), b"bin");
    write_file(&app.join("src/app.rs"), b"fn main() {}");
    let env = clean_env(root.path());

    let mut state = state_for_dir(&app, Vec::new(), Abilities::default());
    typed(&mut state, "@app");
    pump_index(&mut state, &env);

    let paths: Vec<String> = state
        .mention_list()
        .unwrap()
        .rows
        .into_iter()
        .map(|e| e.path)
        .collect();
    assert!(paths.contains(&"src/app.rs".to_owned()));
    assert!(!paths.iter().any(|p| p.contains("target/debug/app")));
}

// Scenario: prompt-attachments > Ignore rules of the index > Rule of an ignore file
#[test]
fn dot_ignore_file_excludes_matching_files() {
    let root = TempDir::new().unwrap();
    let app = root.path().join("app");
    write_file(&app.join(".ignore"), b"*.log\n");
    write_file(&app.join("run.log"), b"log");
    write_file(&app.join("run.rs"), b"code");
    let env = clean_env(root.path());

    let mut state = state_for_dir(&app, Vec::new(), Abilities::default());
    typed(&mut state, "@run");
    pump_index(&mut state, &env);

    let paths: Vec<String> = state
        .mention_list()
        .unwrap()
        .rows
        .into_iter()
        .map(|e| e.path)
        .collect();
    assert_eq!(paths, ["run.rs"]);
}

// Scenario: prompt-attachments > Ignore rules of the index > Git directory
#[test]
fn git_directory_is_always_excluded() {
    let root = TempDir::new().unwrap();
    let app = root.path().join("app");
    write_file(&app.join(".git/config"), b"[core]\n");
    write_file(&app.join("src/config.rs"), b"");
    let env = clean_env(root.path());

    let mut state = state_for_dir(&app, Vec::new(), Abilities::default());
    typed(&mut state, "@.git/con");
    pump_index(&mut state, &env);

    let paths: Vec<String> = state
        .mention_list()
        .unwrap()
        .rows
        .into_iter()
        .map(|e| e.path)
        .collect();
    assert!(!paths.iter().any(|p| p.contains(".git/config")));
}

// Scenario: prompt-attachments > Symbolic links > Link to a directory outside the tree
#[test]
fn symlinks_to_files_and_directories_are_excluded_and_not_followed() {
    let root = TempDir::new().unwrap();
    let app = root.path().join("app");
    let outside = root.path().join("outside");
    write_file(&app.join("real.txt"), b"ok");
    write_file(&outside.join("secret.txt"), b"nope");
    symlink(&outside, app.join("sys")).unwrap();
    symlink(outside.join("secret.txt"), app.join("sys_file.txt")).unwrap();
    let env = clean_env(root.path());

    let mut state = state_for_dir(&app, Vec::new(), Abilities::default());
    typed(&mut state, "@sys");
    pump_index(&mut state, &env);

    let paths: Vec<String> = state
        .mention_list()
        .unwrap()
        .rows
        .into_iter()
        .map(|e| e.path)
        .collect();
    assert!(paths.iter().all(|p| !p.starts_with("sys")));
}

// Scenario: prompt-attachments > Index limit > Tree with more files than the limit
#[test]
fn index_stops_at_limit_and_sets_at_limit_flag() {
    assert_eq!(INDEX_LIMIT, 100_000);
    let root = TempDir::new().unwrap();
    let app = root.path().join("app");
    for i in 0..150 {
        write_file(&app.join(format!("f{i:03}.txt")), b"x");
    }
    let env = clean_env(root.path());

    let built = build_file_index_with_limit(&app, &[], &env, 100, |_| {});
    assert_eq!(built.entries.len(), 100);
    assert!(built.at_limit);

    let mut state = state_for_dir(&app, Vec::new(), Abilities::default());
    typed(&mut state, "@");
    let generation = match state.take_index_requests().as_slice() {
        [IndexRequest::Build { generation, .. }] => *generation,
        other => panic!("expected Build, got {other:?}"),
    };
    state.update(Event::Index(IndexEvent::Finished {
        generation,
        entries: built.entries,
        at_limit: built.at_limit,
    }));
    let list = state.mention_list().unwrap();
    assert!(list.at_limit);
    assert_eq!(list.rows.len(), 100);
}

// Scenario: prompt-attachments > Directory read at the index limit > File that the index does not hold
#[test]
fn directory_read_at_limit_finds_unindexed_file() {
    let root = TempDir::new().unwrap();
    let app = root.path().join("app");
    write_file(&app.join("deep/dir/last.rs"), b"fn last() {}");
    write_file(&app.join("deep/dir/.hidden.rs"), b"");
    write_file(&app.join(".gitignore"), b"*.ignored\n");
    write_file(&app.join("deep/dir/skip.ignored"), b"");
    let env = clean_env(root.path());

    let mut state = state_for_dir(&app, Vec::new(), Abilities::default());
    typed(&mut state, "@");
    let generation = match state.take_index_requests().as_slice() {
        [IndexRequest::Build { generation, .. }] => *generation,
        other => panic!("expected Build, got {other:?}"),
    };
    // Simulate an index that hit the 100k limit without reaching `deep/dir/last.rs`.
    state.update(Event::Index(IndexEvent::Finished {
        generation,
        entries: Vec::new(),
        at_limit: true,
    }));

    typed(&mut state, "deep/dir/la");
    pump_index(&mut state, &env);

    let paths: Vec<String> = state
        .mention_list()
        .unwrap()
        .rows
        .into_iter()
        .map(|e| e.path)
        .collect();
    assert_eq!(paths, ["deep/dir/last.rs"]);
}

// Scenario: prompt-attachments > Linked file > Cases of a linked file
#[test]
fn all_six_linked_file_cases_produce_resource_link_and_not_resource() {
    let root = TempDir::new().unwrap();
    let app = root.path().join("app");
    let small = app.join("small.txt");
    write_file(&small, b"hello");

    // 1. `attachments.embed` is `link`.
    let res = resolve_mention_target(
        &MentionTarget {
            display_path: "small.txt".into(),
            absolute_path: small.clone(),
            is_dir: false,
        },
        Embed::Link,
        262_144,
        true,
    );
    assert!(matches!(res, MentionResolution::Link { size: Some(5), .. }));

    // 2. Agent cannot take embedded context.
    let res = resolve_mention_target(
        &MentionTarget {
            display_path: "small.txt".into(),
            absolute_path: small.clone(),
            is_dir: false,
        },
        Embed::Auto,
        262_144,
        false,
    );
    assert!(matches!(res, MentionResolution::Link { size: Some(5), .. }));

    // 3. File has 300 000 bytes and `embed_max_bytes` is 262 144.
    let big = app.join("big.txt");
    write_file(&big, &vec![b'a'; 300_000]);
    let res = resolve_mention_target(
        &MentionTarget {
            display_path: "big.txt".into(),
            absolute_path: big,
            is_dir: false,
        },
        Embed::Auto,
        262_144,
        true,
    );
    assert!(matches!(
        res,
        MentionResolution::Link {
            size: Some(300_000),
            ..
        }
    ));

    // 4. Content is not valid UTF-8.
    let bin = app.join("bin.dat");
    write_file(&bin, &[0xFF, 0xFE, 0x00, 0x01]);
    let res = resolve_mention_target(
        &MentionTarget {
            display_path: "bin.dat".into(),
            absolute_path: bin,
            is_dir: false,
        },
        Embed::Auto,
        262_144,
        true,
    );
    assert!(matches!(res, MentionResolution::Link { size: Some(4), .. }));

    // 5. No permission to read the file (skip only if running as root, since root bypasses 0000).
    let locked = app.join("locked.txt");
    write_file(&locked, b"secret");
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).unwrap();
    let unreadable = fs::read(&locked).is_err();
    if unreadable {
        let res = resolve_mention_target(
            &MentionTarget {
                display_path: "locked.txt".into(),
                absolute_path: locked.clone(),
                is_dir: false,
            },
            Embed::Auto,
            262_144,
            true,
        );
        assert!(matches!(res, MentionResolution::Link { size: Some(6), .. }));
    }
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o644)).unwrap();

    // 6. Mention chip is a directory.
    let dir = app.join("src");
    fs::create_dir_all(&dir).unwrap();
    let res = resolve_mention_target(
        &MentionTarget {
            display_path: "src/".into(),
            absolute_path: dir,
            is_dir: true,
        },
        Embed::Auto,
        262_144,
        true,
    );
    assert!(matches!(res, MentionResolution::Directory { .. }));
}

// Scenario: prompt-attachments > File content at the submit > File changes before the submit
#[test]
fn file_is_read_at_submit_time_not_when_accepted() {
    let root = TempDir::new().unwrap();
    let app = root.path().join("app");
    let notes = app.join("notes.md");
    write_file(&notes, b"old");
    let env = clean_env(root.path());

    let mut state = state_for_dir(
        &app,
        Vec::new(),
        Abilities {
            embedded_context: true,
            ..Abilities::default()
        },
    );
    typed(&mut state, "@notes");
    pump_index(&mut state, &env);
    state.update(key("enter"));

    // Change the file on disk AFTER accepting the chip and BEFORE pressing Enter to submit.
    write_file(&notes, b"new");
    state.update(key("enter"));

    let pending = state.take_pending_prompt().expect("pending prompt");
    let resolutions: Vec<_> = pending
        .targets
        .iter()
        .map(|t| {
            resolve_mention_target(t, pending.embed, pending.embed_max_bytes, pending.can_embed)
        })
        .collect();
    state.update(Event::PromptResolved(Box::new(ResolvedPrompt {
        session: pending.session,
        draft: pending.draft,
        resolutions,
    })));
    let blocks = state
        .take_commands()
        .into_iter()
        .find_map(|c| match c {
            ModelCommand::Prompt { content, .. } => Some(content),
            _ => None,
        })
        .expect("prompt command");
    assert_eq!(
        blocks,
        vec![ContentBlock::Resource {
            uri: lott_core::attachments::file_uri(&notes, false),
            mime_type: Some("text/markdown".into()),
            body: ResourceBody::Text("new".into()),
        }]
    );
}

// Scenario: prompt-attachments > File content at the submit > File changes while the prompt is in the queue
#[test]
fn file_content_is_frozen_when_prompt_enters_queue() {
    let root = TempDir::new().unwrap();
    let app = root.path().join("app");
    let notes = app.join("notes.md");
    write_file(&notes, b"one");
    let env = clean_env(root.path());

    let mut state = state_for_dir(
        &app,
        Vec::new(),
        Abilities {
            embedded_context: true,
            ..Abilities::default()
        },
    );
    // Start a turn so the next submitted prompt goes into the queue.
    state.update(Event::Agent(AgentEvent::Session(SessionEvent::Update {
        session: SessionId("s1".into()),
        time: Some(SystemTime::now()),
        update: SessionUpdate::State(StateReport {
            state: ReportedState::Running,
            stop_reason: None,
            background: None,
        }),
    })));
    state.take_commands();

    typed(&mut state, "@notes");
    pump_index(&mut state, &env);
    state.update(key("enter"));
    state.update(key("enter"));

    let pending = state.take_pending_prompt().expect("pending prompt");
    let resolutions: Vec<_> = pending
        .targets
        .iter()
        .map(|t| {
            resolve_mention_target(t, pending.embed, pending.embed_max_bytes, pending.can_embed)
        })
        .collect();
    state.update(Event::PromptResolved(Box::new(ResolvedPrompt {
        session: pending.session,
        draft: pending.draft,
        resolutions,
    })));
    assert!(
        state.take_commands().is_empty(),
        "prompt must stay queued while session is busy"
    );
    assert_eq!(state.visible().unwrap().queue.len(), 1);

    // Change the file on disk while the prompt is waiting in the queue.
    write_file(&notes, b"two");

    // End the turn so the queued prompt is sent.
    state.update(Event::Agent(AgentEvent::Session(SessionEvent::Update {
        session: SessionId("s1".into()),
        time: Some(SystemTime::now()),
        update: SessionUpdate::State(StateReport {
            state: ReportedState::Idle,
            stop_reason: Some(StopReason::EndTurn),
            background: None,
        }),
    })));
    let blocks = state
        .take_commands()
        .into_iter()
        .find_map(|c| match c {
            ModelCommand::Prompt { content, .. } => Some(content),
            _ => None,
        })
        .expect("queued prompt command");
    assert_eq!(
        blocks,
        vec![ContentBlock::Resource {
            uri: lott_core::attachments::file_uri(&notes, false),
            mime_type: Some("text/markdown".into()),
            body: ResourceBody::Text("one".into()),
        }]
    );
}

// Scenario: prompt-attachments > Image from the clipboard > Clipboard does not answer
#[test]
fn hanging_clipboard_program_times_out_after_two_seconds_and_is_killed() {
    let root = TempDir::new().unwrap();
    let bin = root.path().join("bin");
    let pid_file = root.path().join("clip.pid");
    make_executable(
        &bin.join("xclip"),
        &format!(
            "#!/bin/sh\necho $$ > '{}'\nexec sleep 60\n",
            pid_file.display()
        ),
    );
    let env: Environment = [("PATH", bin.to_string_lossy().into_owned())]
        .into_iter()
        .collect();

    let start = Instant::now();
    let outcome = read_clipboard_image_linux(&env, Duration::from_secs(2));
    let elapsed = start.elapsed();

    assert_eq!(outcome, ClipboardImageOutcome::NoImage);
    assert!(
        elapsed >= Duration::from_millis(1900) && elapsed < Duration::from_secs(5),
        "expected ~2s wait, got {elapsed:?}"
    );
    // Verify the hanging process was stopped.
    let pid: u32 = fs::read_to_string(&pid_file)
        .expect("pid written")
        .trim()
        .parse()
        .expect("numeric pid");
    let alive = std::process::Command::new("kill")
        .args(["-0", &pid.to_string()])
        .status()
        .is_ok_and(|s| s.success());
    assert!(!alive, "clipboard child process {pid} should be stopped");
}

// Scenario: prompt-attachments > Clipboard programs on Linux > Wayland session
#[test]
fn wayland_session_runs_wl_paste() {
    let root = TempDir::new().unwrap();
    let bin = root.path().join("bin");
    let marker = root.path().join("wl_called");
    let png_file = root.path().join("img.png");
    write_file(&png_file, PNG_BYTES);
    make_executable(
        &bin.join("wl-paste"),
        &format!(
            "#!/bin/sh\necho \"$@\" >> '{}'\nif [ \"$1\" = \"--list-types\" ]; then\n  echo image/png\nelse\n  cat '{}'\nfi\n",
            marker.display(),
            png_file.display()
        ),
    );
    let env: Environment = [
        ("WAYLAND_DISPLAY", "wayland-0".to_owned()),
        ("PATH", bin.to_string_lossy().into_owned()),
    ]
    .into_iter()
    .collect();

    let outcome = read_clipboard_image_linux(&env, Duration::from_secs(2));
    assert_eq!(outcome, ClipboardImageOutcome::Image(PNG_BYTES.into()));
    assert!(marker.exists());
}

// Scenario: prompt-attachments > Clipboard programs on Linux > No clipboard program
#[test]
fn missing_clipboard_program_returns_no_program_and_install_hint() {
    let root = TempDir::new().unwrap();
    let empty_bin = root.path().join("empty-bin");
    fs::create_dir_all(&empty_bin).unwrap();
    let env: Environment = [("PATH", empty_bin.to_string_lossy().into_owned())]
        .into_iter()
        .collect();

    let outcome = read_clipboard_image_linux(&env, Duration::from_secs(2));
    assert_eq!(outcome, ClipboardImageOutcome::NoProgram);

    let mut state = State::default();
    state.update(Event::ClipboardImage(outcome));
    assert_eq!(
        state.footer_message(),
        Some("Install wl-paste or xclip to paste images")
    );
}

// Scenario: prompt-attachments > Image formats > Format from the content
#[test]
fn image_format_comes_from_magic_bytes_not_file_extension() {
    let root = TempDir::new().unwrap();
    let shot = root.path().join("shot.dat");
    write_file(&shot, JPEG_BYTES);

    let outcome = inspect_pasted_path(&shot.to_string_lossy(), &shot, 5_242_880);
    assert_eq!(
        outcome,
        PastedPathOutcome::Image {
            mime_type: "image/jpeg".into(),
            size: JPEG_BYTES.len() as u64,
            data: Some(JPEG_BYTES.into()),
        }
    );

    let mut state = state_for_dir(
        root.path(),
        Vec::new(),
        Abilities {
            image_prompt: true,
            ..Abilities::default()
        },
    );
    state.update(Event::PastedPath(outcome));
    state.update(key("enter"));

    let blocks = state
        .take_commands()
        .into_iter()
        .find_map(|c| match c {
            ModelCommand::Prompt { content, .. } => Some(content),
            _ => None,
        })
        .expect("prompt command");
    assert_eq!(
        blocks,
        vec![ContentBlock::Image {
            mime_type: "image/jpeg".into(),
            size: JPEG_BYTES.len() as u64,
            data: Some(JPEG_BYTES.into()),
        }]
    );
}

// Scenario: prompt-attachments > Image chip > Image file changes after the attach
#[test]
fn attached_image_keeps_bytes_from_attach_time_after_file_removal() {
    let root = TempDir::new().unwrap();
    let path = root.path().join("a.png");
    write_file(&path, PNG_BYTES);

    let outcome = inspect_pasted_path(&path.to_string_lossy(), &path, 5_242_880);
    let mut state = state_for_dir(
        root.path(),
        Vec::new(),
        Abilities {
            image_prompt: true,
            ..Abilities::default()
        },
    );
    state.update(Event::PastedPath(outcome));

    // Remove the file on disk before submitting.
    fs::remove_file(&path).unwrap();
    assert!(!path.exists());

    state.update(key("enter"));
    let blocks = state
        .take_commands()
        .into_iter()
        .find_map(|c| match c {
            ModelCommand::Prompt { content, .. } => Some(content),
            _ => None,
        })
        .expect("prompt command");
    assert_eq!(
        blocks,
        vec![ContentBlock::Image {
            mime_type: "image/png".into(),
            size: PNG_BYTES.len() as u64,
            data: Some(PNG_BYTES.into()),
        }]
    );
}

#[test]
fn parent_gitignore_and_global_ignore_apply_inside_git_repo() {
    let root = TempDir::new().unwrap();
    let repo = root.path().join("repo");
    let sub = repo.join("packages/app");
    fs::create_dir_all(repo.join(".git")).unwrap();
    write_file(&repo.join(".gitignore"), b"*.parent_ignored\n");
    write_file(
        &root.path().join("config/git/ignore"),
        b"*.global_ignored\n",
    );
    write_file(&sub.join("keep.rs"), b"");
    write_file(&sub.join("a.parent_ignored"), b"");
    write_file(&sub.join("b.global_ignored"), b"");
    let env = clean_env(root.path());

    let built = build_file_index(&sub, &[], &env, |_| {});
    let paths: Vec<&str> = built.entries.iter().map(|e| e.path.as_str()).collect();
    assert_eq!(paths, ["keep.rs"]);

    // Verify `build_prompt_content` sanity with Chip::mention_entry.
    let mut draft = lott_core::Draft::default();
    draft.insert_chip(Chip::mention_entry("keep.rs", sub.join("keep.rs"), false));
    let built_prompt = build_prompt_content(&draft, &[MentionResolution::NotFound]);
    assert_eq!(built_prompt.missing_files, ["keep.rs"]);
}
