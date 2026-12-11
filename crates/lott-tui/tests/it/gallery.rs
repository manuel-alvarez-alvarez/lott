//! The `gallery` capability: the scene files that the example program writes,
//! and the scenes that the code draws in memory.

use std::collections::BTreeMap;
use std::fs;
use std::num::NonZeroU16;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use lott_core::model::{
    ContentBlock, MessageKind, ReportedState, SessionEvent, SessionUpdate, StateReport,
};
use lott_core::{AgentEvent, Event, State};
use lott_tui::gallery::{self, Look, Scene, Setup};
use ratatui::buffer::Buffer;
use ratatui::style::{Color, Modifier};

/// The base heading settings, as the spec writes them.
const BASE: &str = "100x30 · dark · truecolor · unicode";

/// The ids of the table of the group `start`, as the spec writes them.
const START_IDS: [&str; 11] = [
    "start-first-screen",
    "start-connecting",
    "start-package-start",
    "start-install-failed",
    "start-connect-failed",
    "start-starting-session",
    "start-session-failed",
    "start-no-sessions",
    "start-login-needed",
    "start-loading-session",
    "start-empty-child",
];

const SHEETS_IDS: [&str; 31] = [
    "sheets-transcript-viewer",
    "sheets-viewer-search",
    "sheets-viewer-fork",
    "sheets-viewer-no-match",
    "sheets-session-list",
    "sheets-session-list-filter",
    "sheets-session-list-archived",
    "sheets-session-list-local",
    "sheets-session-list-failed",
    "sheets-history-search",
    "sheets-palette",
    "sheets-palette-filter",
    "sheets-help",
    "sheets-agent-picker",
    "sheets-agent-picker-loading",
    "sheets-config-list",
    "sheets-value-picker",
    "sheets-theme-picker",
    "sheets-queue",
    "sheets-plan-view",
    "sheets-plan-view-markdown",
    "sheets-login",
    "sheets-review",
    "sheets-review-comment",
    "sheets-review-empty",
    "sheets-subagent-list",
    "sheets-protocol-log",
    "sheets-protocol-log-detail",
    "sheets-error-output",
    "sheets-status",
    "sheets-providers",
];

/// The ids and the text in the frame of the table of the group `dialogs`, as the spec writes them.
const DIALOGS: [(&str, &str); 20] = [
    ("dialogs-permission-edit", "Permission · Edit src/parser.rs"),
    ("dialogs-permission-execute", "cargo test"),
    ("dialogs-permission-queue", "1 of 2"),
    ("dialogs-permission-no-option", "Permission"),
    ("dialogs-permission-full", "Edit src/parser.rs"),
    ("dialogs-permission-aside", "Permission"),
    ("dialogs-question-form", "Question"),
    ("dialogs-question-errors", "required"),
    ("dialogs-question-url", "example.com"),
    ("dialogs-question-unsupported", "Question"),
    ("dialogs-quit", "Quit"),
    ("dialogs-restart", "Restart"),
    ("dialogs-consent", "Fake Agent"),
    ("dialogs-update-choice", "Update available"),
    ("dialogs-login-command", "login"),
    ("dialogs-logout", "Log out"),
    (
        "dialogs-close-session",
        "Close this session? It still works.",
    ),
    ("dialogs-delete-session", "Delete"),
    ("dialogs-archive-session", "Archive"),
    ("dialogs-rename", "Rename"),
];

/// The ids of the table of the group `transcript`, as the spec writes them.
const TRANSCRIPT_IDS: [&str; 41] = [
    "transcript-user-message",
    "transcript-agent-markdown",
    "transcript-agent-streaming",
    "transcript-code-block",
    "transcript-table",
    "transcript-table-stacked",
    "transcript-thoughts",
    "transcript-tool-reads",
    "transcript-tool-opened",
    "transcript-tool-rows",
    "transcript-tool-running",
    "transcript-tool-failed",
    "transcript-tool-failed-edit",
    "transcript-tool-statuses",
    "transcript-tool-waits",
    "transcript-tool-kinds",
    "transcript-tool-think",
    "transcript-tool-edit-diff",
    "transcript-tool-new-file",
    "transcript-tool-diff-cases",
    "transcript-tool-v2-changes",
    "transcript-tool-permission-fact",
    "transcript-tool-content",
    "transcript-tool-full-detail",
    "transcript-media",
    "transcript-subagent",
    "transcript-shell-command",
    "transcript-notes",
    "transcript-notices",
    "transcript-compaction",
    "transcript-turn-end",
    "transcript-question-note",
    "transcript-sticky-prompt",
    "transcript-full-detail",
    "transcript-child-view",
    "transcript-unsafe-text",
    "transcript-quiet-runs",
    "transcript-quiet-words",
    "transcript-quiet-open",
    "transcript-quiet-failed",
    "transcript-quiet-waits",
];

fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The example program. Cargo builds it for the tests of the package. It lies
/// in a directory `examples` of one of the parents of the test binary, which
/// is `deps` or `build/<package>/<hash>/out`, by the layout of Cargo.
fn example() -> PathBuf {
    let exe = std::env::current_exe().expect("the path of the test binary");
    let found = exe
        .ancestors()
        .skip(1)
        .map(|dir| dir.join("examples").join("gallery"))
        .find(|path| path.is_file());
    found.unwrap_or_else(|| panic!("the example is not built, from {exe:?}"))
}

fn run(out: &Path, options: &[&str]) -> Output {
    Command::new(example())
        .args(options)
        .arg("--out")
        .arg(out)
        .output()
        .expect("the example starts")
}

/// Run the command with no error, into a new directory.
fn written(options: &[&str]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let output = run(dir.path(), options);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    dir
}

/// The files of `dir`: the name and the text of each.
fn files(dir: &Path) -> BTreeMap<String, String> {
    fs::read_dir(dir)
        .unwrap()
        .map(|entry| {
            let path = entry.unwrap().path();
            (
                path.file_name().unwrap().to_string_lossy().into_owned(),
                fs::read_to_string(&path).unwrap(),
            )
        })
        .collect()
}

fn scene(id: &str) -> Scene {
    gallery::scenes()
        .into_iter()
        .find(|scene| scene.id == id)
        .unwrap_or_else(|| panic!("no scene {id}"))
}

/// A line of a scene file with its SGR sequences removed.
fn plain(line: &str) -> String {
    let mut text = String::new();
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        if c == '\x1b' {
            for end in chars.by_ref() {
                if end == 'm' {
                    break;
                }
            }
        } else {
            text.push(c);
        }
    }
    text
}

fn rows(buffer: &Buffer) -> Vec<String> {
    (0..buffer.area.height)
        .map(|y| {
            (0..buffer.area.width)
                .map(|x| buffer[(x, y)].symbol())
                .collect::<String>()
        })
        .collect()
}

// Scenario: gallery > Approaches > Current approach is not in git
#[test]
fn the_current_approach_is_ignored_by_git() {
    let root = repository();
    let git = |args: &[&str]| {
        Command::new("git")
            .args(args)
            .current_dir(&root)
            .output()
            .expect("git runs")
    };

    let ignored = git(&["check-ignore", "gallery/current/start-first-screen.ansi"]);
    let status = git(&["status", "--porcelain", "--", "gallery/current"]);

    assert_eq!(
        String::from_utf8_lossy(&ignored.stdout).trim(),
        "gallery/current/start-first-screen.ansi"
    );
    assert!(status.stdout.is_empty(), "{status:?}");
}

// Scenario: gallery > Scene files > One file for each scene
#[test]
fn the_command_writes_one_file_for_each_scene() {
    let dir = written(&[]);

    let names: Vec<String> = files(dir.path()).into_keys().collect();

    let mut expected: Vec<String> = gallery::scenes()
        .iter()
        .map(|scene| format!("{}.ansi", scene.id))
        .collect();
    expected.sort();
    assert_eq!(names, expected);
    for id in START_IDS {
        assert!(names.contains(&format!("{id}.ansi")), "{id}");
    }
}

// Scenario: gallery > Format of a scene file > Heading of a scene file
#[test]
fn the_heading_names_the_id_and_the_settings() {
    let dir = written(&[]);

    let text = &files(dir.path())["start-first-screen.ansi"];

    assert_eq!(
        text.lines().next().unwrap(),
        "start-first-screen · 100x30 · dark · truecolor · unicode"
    );
}

// Scenario: gallery > Format of a scene file > Rows of a frame
#[test]
fn each_frame_row_is_one_line_of_the_full_width() {
    let dir = written(&[]);

    let text = &files(dir.path())["start-first-screen.ansi"];

    assert!(text.ends_with('\n'));
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 31);
    for line in &lines[1..] {
        assert!(line.starts_with("\x1b[0m"), "{line:?}");
        assert!(line.ends_with("\x1b[0m"), "{line:?}");
        assert_eq!(plain(line).chars().count(), 100, "{line:?}");
    }
}

// Scenario: gallery > Format of a scene file > Only SGR sequences
#[test]
fn a_scene_file_holds_only_sgr_sequences() {
    let dir = written(&[]);

    for (name, text) in files(dir.path()) {
        let mut chars = text.chars().peekable();
        while let Some(c) = chars.next() {
            if c == '\x1b' {
                assert_eq!(
                    chars.next(),
                    Some('['),
                    "{name}: a sequence that is not CSI"
                );
                let mut length = 0;
                loop {
                    match chars.next() {
                        Some('m') => break,
                        Some(c) if c.is_ascii_digit() || c == ';' => length += 1,
                        other => panic!("{name}: the sequence ends with {other:?}"),
                    }
                }
                assert!(length <= 40, "{name}: a long sequence");
            } else {
                assert!(c == '\n' || !c.is_control(), "{name}: control {c:?}");
            }
        }
    }
}

/// The style of a cell after the SGR parameters `params`.
type Style = (Color, Color, Modifier);

/// Apply the parameters of one SGR sequence to `style`.
fn apply(style: &mut Style, params: &str) {
    let numbers: Vec<u16> = params
        .split(';')
        .map(|part| part.parse().unwrap_or(0))
        .collect();
    let named = |index: u16| match index {
        0 => Color::Black,
        1 => Color::Red,
        2 => Color::Green,
        3 => Color::Yellow,
        4 => Color::Blue,
        5 => Color::Magenta,
        6 => Color::Cyan,
        7 => Color::Gray,
        8 => Color::DarkGray,
        9 => Color::LightRed,
        10 => Color::LightGreen,
        11 => Color::LightYellow,
        12 => Color::LightBlue,
        13 => Color::LightMagenta,
        14 => Color::LightCyan,
        _ => Color::White,
    };
    let mut at = 0;
    while at < numbers.len() {
        let code = numbers[at];
        at += 1;
        match code {
            0 => *style = (Color::Reset, Color::Reset, Modifier::empty()),
            1 => style.2 |= Modifier::BOLD,
            2 => style.2 |= Modifier::DIM,
            3 => style.2 |= Modifier::ITALIC,
            4 => style.2 |= Modifier::UNDERLINED,
            5 => style.2 |= Modifier::SLOW_BLINK,
            6 => style.2 |= Modifier::RAPID_BLINK,
            7 => style.2 |= Modifier::REVERSED,
            8 => style.2 |= Modifier::HIDDEN,
            9 => style.2 |= Modifier::CROSSED_OUT,
            30..=37 => style.0 = named(code - 30),
            90..=97 => style.0 = named(code - 90 + 8),
            40..=47 => style.1 = named(code - 40),
            100..=107 => style.1 = named(code - 100 + 8),
            38 | 48 => {
                let colour = if numbers[at] == 5 {
                    let index = Color::Indexed(u8::try_from(numbers[at + 1]).unwrap());
                    at += 2;
                    index
                } else {
                    let [r, g, b] = [1, 2, 3].map(|i| u8::try_from(numbers[at + i]).unwrap());
                    at += 4;
                    Color::Rgb(r, g, b)
                };
                if code == 38 {
                    style.0 = colour;
                } else {
                    style.1 = colour;
                }
            }
            other => panic!("SGR {other} is not in a scene file"),
        }
    }
}

// Scenario: gallery > Format of a scene file > Cells of the frame
#[test]
fn the_cells_of_the_file_are_the_cells_of_the_buffer() {
    let dir = written(&[]);
    let text = &files(dir.path())["start-first-screen.ansi"];
    let buffer = gallery::draw(&scene("start-first-screen"), &Look::default());

    for (y, line) in text.lines().skip(1).enumerate() {
        let mut chars = line.chars().peekable();
        let mut style: Style = (Color::Reset, Color::Reset, Modifier::empty());
        let mut x = 0;
        while x < buffer.area.width {
            while chars.peek() == Some(&'\x1b') {
                chars.next();
                chars.next();
                let params: String = chars.by_ref().take_while(|c| *c != 'm').collect();
                apply(&mut style, &params);
            }
            let cell = &buffer[(x, u16::try_from(y).unwrap())];
            let symbol: String = chars.by_ref().take(cell.symbol().chars().count()).collect();
            assert_eq!(symbol, cell.symbol(), "text at {x},{y}");
            assert_eq!(style, (cell.fg, cell.bg, cell.modifier), "style at {x},{y}");
            // A wide symbol covers the cells after it.
            x += u16::try_from(lott_core::safety::display_width(cell.symbol()).max(1)).unwrap();
        }
    }
}

// Scenario: gallery > Frames in a row > Cat of two scenes
#[test]
fn two_scene_files_in_a_row_show_two_whole_frames() {
    let dir = written(&[]);
    let all = files(dir.path());
    let names = ["start-first-screen.ansi", "start-connect-failed.ansi"];
    // A terminal turns each line feed into a carriage return and a line feed.
    let joined: String = names.iter().map(|name| all[*name].as_str()).collect();
    let bytes = joined.replace('\n', "\r\n");
    let mut parser = vt100::Parser::new(
        NonZeroU16::new(80).unwrap(),
        NonZeroU16::new(100).unwrap(),
        0,
    );

    parser.process(bytes.as_bytes());

    let screen = parser.screen();
    let shown: Vec<String> = screen
        .rows(0, 100)
        .map(|row| row.trim_end().to_owned())
        .collect();
    let mut at = 0;
    for name in names {
        for line in all[name].lines() {
            assert_eq!(shown[at], plain(line).trim_end(), "row {at} of {name}");
            at += 1;
        }
    }
    assert_eq!(at, 62);
    assert!(
        shown[62..].iter().all(String::is_empty),
        "{:?}",
        &shown[62..]
    );
}

// Scenario: gallery > Base settings > Base heading
#[test]
fn each_base_scene_has_the_base_settings() {
    let dir = written(&[]);

    for (name, text) in files(dir.path()) {
        if name.starts_with("variants-") {
            continue;
        }
        let heading = text.lines().next().unwrap();
        assert!(heading.ends_with(&format!("· {BASE}")), "{heading}");
    }
}

// Scenario: gallery > Fixed content of the scenes > Same bytes at each run
#[test]
fn two_runs_write_the_same_bytes() {
    let first = written(&[]);
    let second = written(&[]);

    assert_eq!(files(first.path()), files(second.path()));
}

// Scenario: gallery > Fixed content of the scenes > No terminal or environment
#[test]
fn the_environment_does_not_change_a_scene() {
    let plain_run = written(&[]);
    let other = tempfile::tempdir().unwrap();

    let output = Command::new(example())
        .arg("--out")
        .arg(other.path())
        .env("COLORTERM", "24bit")
        .env("TERM", "dumb")
        .env("TERM_PROGRAM", "ghostty")
        .env("HOME", "/nonexistent/home")
        .output()
        .unwrap();

    assert!(output.status.success());
    assert_eq!(files(plain_run.path()), files(other.path()));
}

// Scenario: gallery > Still frame of an animation > Spinner frame
#[test]
fn the_busy_turn_shows_the_first_spinner_frame() {
    fn busy(setup: &Setup) -> State {
        let mut state = setup.session();
        setup.send(
            &mut state,
            Event::Agent(AgentEvent::Session(SessionEvent::Update {
                session: "s1".into(),
                time: None,
                update: SessionUpdate::State(StateReport {
                    state: ReportedState::Running,
                    stop_reason: None,
                    background: None,
                }),
            })),
        );
        state
    }
    let busy = Scene::new("test-busy", "Working", busy);

    let rows = rows(&gallery::draw(&busy, &Look::default()));

    let status = rows.iter().find(|row| row.contains("Working")).unwrap();
    assert!(status.trim_start().starts_with("⠋ "), "{status:?}");
}

// Scenario: gallery > Parts that are not scenes > No hyperlink sequence
#[test]
fn a_link_shows_without_a_hyperlink_sequence() {
    fn linked(setup: &Setup) -> State {
        let mut state = setup.session();
        setup.send(
            &mut state,
            Event::Agent(AgentEvent::Session(SessionEvent::Update {
                session: "s1".into(),
                time: None,
                update: SessionUpdate::MessageChunk {
                    kind: MessageKind::Agent,
                    id: Some("a1".into()),
                    block: ContentBlock::Text(
                        "See [the guide](https://example.com/guide) now.".into(),
                    ),
                },
            })),
        );
        state
    }
    let linked = Scene::new("test-link", "the guide", linked);

    let text = gallery::file(&linked, &Look::default());

    assert!(plain(&text).contains("the guide"), "{text}");
    assert!(!text.contains("\x1b]8"), "{text}");
}

// Scenario: gallery > Gallery command > Run of the command
#[test]
fn the_command_removes_old_files_and_prints_the_count() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("old.ansi"), "old").unwrap();

    let output = run(dir.path(), &[]);

    assert!(output.status.success());
    let names: Vec<String> = files(dir.path()).into_keys().collect();
    assert!(!names.contains(&"old.ansi".to_owned()), "{names:?}");
    assert_eq!(names.len(), gallery::scenes().len());
    let stdout = String::from_utf8_lossy(&output.stdout);
    let last = stdout.lines().last().unwrap();
    assert!(
        last.contains(&gallery::scenes().len().to_string())
            && last.contains(dir.path().to_str().unwrap()),
        "{last}"
    );
}

// Scenario: gallery > Options of the gallery command > Full set in another setting
#[test]
fn the_options_change_the_full_set() {
    let dir = written(&[
        "--theme", "light", "--colors", "256", "--icons", "nerd", "--size", "120x36",
    ]);

    for (name, text) in files(dir.path()) {
        if name.starts_with("variants-") {
            continue;
        }
        let mut lines = text.lines();
        let heading = lines.next().unwrap();
        assert!(
            heading.ends_with("· 120x36 · light · 256 · nerd"),
            "{heading}"
        );
        let frame: Vec<&str> = lines.collect();
        assert_eq!(frame.len(), 36, "{name}");
        assert!(frame.iter().all(|line| plain(line).chars().count() == 120));
    }
}

// Scenario: gallery > Options of the gallery command > Variants keep their settings
#[test]
fn the_options_do_not_change_the_variants() {
    let own = Look::themed("dark-colorblind");
    let variant = Scene::with_look("variants-test", "Connecting", own, |setup| setup.state());
    let options = gallery::Options::parse(["--theme".to_owned(), "light".to_owned()]).unwrap();

    let heading = gallery::heading(&variant, &options.look);

    assert!(
        heading.ends_with("· 100x30 · dark-colorblind · truecolor · unicode"),
        "{heading}"
    );
}

// Scenario: gallery > Options of the gallery command > Value that is not valid
#[test]
fn a_value_that_is_not_valid_changes_no_file() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("old.ansi"), "old").unwrap();

    let output = run(dir.path(), &["--size", "20x5"]);

    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("--size"));
    let kept = files(dir.path());
    assert_eq!(kept.len(), 1);
    assert_eq!(kept["old.ansi"], "old");
}

// Scenario: gallery > Options of the gallery command > Values of the options
#[test]
fn the_command_accepts_each_value_of_the_table() {
    let table: [(&str, &[&str]); 4] = [
        (
            "--theme",
            &[
                "terminal",
                "dark",
                "light",
                "dark-colorblind",
                "light-colorblind",
            ],
        ),
        ("--colors", &["truecolor", "256", "16", "none"]),
        ("--icons", &["nerd", "unicode", "ascii"]),
        ("--size", &["40x10", "100x30", "200x60"]),
    ];
    for (option, values) in table {
        for value in values {
            let dir = tempfile::tempdir().unwrap();

            let output = run(dir.path(), &[option, value]);

            assert!(
                output.status.success(),
                "{option} {value}: {}",
                String::from_utf8_lossy(&output.stderr)
            );
        }
    }
}

// Scenario: gallery > Each scene draws > Scene table check
#[test]
fn each_scene_draws_its_text() {
    let base = Look::default();
    for scene in gallery::scenes() {
        let heading = gallery::heading(&scene, &base);
        let look = scene.look.clone().unwrap_or_else(|| base.clone());
        assert!(
            heading.ends_with(&format!("· {}x{}", look.columns, look.rows))
                || heading.contains(&format!("· {}x{} ·", look.columns, look.rows)),
            "{heading}"
        );

        let buffer = gallery::draw(&scene, &base);

        assert_eq!(
            (buffer.area.width, buffer.area.height),
            (look.columns, look.rows),
            "{}",
            scene.id
        );
        let frame = rows(&buffer).join("\n");
        assert!(frame.contains(scene.text), "{}:\n{frame}", scene.id);
    }
}

// Scenario: gallery > Mock approach > Files of a mock approach
#[test]
fn each_mock_approach_has_each_base_scene() {
    let base = Look::default();
    let Ok(approaches) = fs::read_dir(repository().join("gallery")) else {
        return;
    };
    for approach in approaches {
        let path = approach.unwrap().path();
        if !path.is_dir() || path.file_name().unwrap() == "current" {
            continue;
        }
        for scene in gallery::scenes() {
            if scene.id.starts_with("variants-") {
                continue;
            }
            let file = path.join(format!("{}.ansi", scene.id));
            let text = fs::read_to_string(&file).unwrap_or_else(|_| panic!("no {file:?}"));
            let heading = text.lines().next().unwrap();
            let size = gallery::heading(&scene, &base);
            let size = size.split(" · ").nth(1).unwrap();
            assert_eq!(heading.split(" · ").nth(1), Some(size), "{file:?}");
        }
    }
}

#[test]
fn the_registry_start_scenes_name_the_fake_agent_in_the_title() {
    for id in ["start-package-start", "start-install-failed"] {
        let frame = rows(&gallery::draw(&scene(id), &Look::default())).join("\n");

        assert!(
            frame.contains("lott 0.1.0  ·  Fake Agent  ·  ~/work/parser"),
            "{id}:\n{frame}"
        );
    }
}

// Scenario: gallery > Scenes of the group start > Scene table of the group start
#[test]
fn each_start_scene_draws() {
    let base = Look::default();
    for id in START_IDS {
        let scene = scene(id);

        let frame = rows(&gallery::draw(&scene, &base)).join("\n");

        assert!(frame.contains(scene.text), "{id}:\n{frame}");
    }
}

/// The ids and the texts of the table of the group `chrome`, as the spec writes them.
const CHROME_SCENES: [(&str, &str); 22] = [
    ("chrome-busy-turn", "12s"),
    ("chrome-plan-items", "Fix the parser"),
    ("chrome-plan-open", "Plan 3/12"),
    ("chrome-plan-markdown", "Plan"),
    ("chrome-subagents-row", "Subagent"),
    ("chrome-queue", "queued"),
    ("chrome-queue-paused", "Queue paused"),
    ("chrome-composer-placeholder", "Write a request"),
    ("chrome-composer-suggestion", "Run the tests"),
    ("chrome-composer-draft", "Pasted"),
    ("chrome-composer-not-ready", "session"),
    ("chrome-shell-mode", "shell"),
    ("chrome-vim-normal", "NORMAL"),
    ("chrome-vim-visual", "VISUAL"),
    ("chrome-slash-list", "/web"),
    ("chrome-mention-list", "src/parser.rs"),
    ("chrome-mention-no-match", "No file matches"),
    ("chrome-footer-items", "Fake Agent"),
    ("chrome-footer-pending", "%"),
    ("chrome-footer-message", "No image in the clipboard"),
    ("chrome-quit-hint", "Ctrl+C again to quit"),
    ("chrome-session-marks", "Sessions"),
];

// Scenario: gallery > Scenes of the group chrome > Scene table of the group chrome
#[test]
fn each_chrome_scene_draws() {
    let base = Look::default();
    for (id, text) in CHROME_SCENES {
        let scene = scene(id);

        let frame = rows(&gallery::draw(&scene, &base)).join("\n");

        assert_eq!(scene.text, text, "{id}");
        assert!(frame.contains(text), "{id}:\n{frame}");
    }
}

// Scenario: gallery > Scenes of the group dialogs > Scene table of the group dialogs
#[test]
fn each_dialog_scene_draws() {
    let base = Look::default();
    for (id, text) in DIALOGS {
        let scene = scene(id);

        let frame = rows(&gallery::draw(&scene, &base)).join("\n");

        assert_eq!(scene.text, text, "{id}");
        assert!(frame.contains(text), "{id}:\n{frame}");
    }
}

// Scenario: gallery > Scenes of the group sheets > Scene table of the group sheets
#[test]
fn each_sheet_scene_draws() {
    let base = Look::default();
    let ids: Vec<String> = gallery::scenes()
        .into_iter()
        .map(|scene| scene.id)
        .filter(|id| id.starts_with("sheets-"))
        .collect();
    assert_eq!(
        ids, SHEETS_IDS,
        "the scenes of the group, in the order of the table"
    );
    for id in SHEETS_IDS {
        let scene = scene(id);

        let frame = rows(&gallery::draw(&scene, &base)).join("\n");

        assert!(frame.contains(scene.text), "{id}:\n{frame}");
    }
}

// Scenario: gallery > Scenes of the group transcript > Scene table of the group transcript
#[test]
fn each_transcript_scene_draws() {
    let base = Look::default();
    for id in TRANSCRIPT_IDS {
        let scene = scene(id);

        let frame = rows(&gallery::draw(&scene, &base)).join("\n");

        assert!(frame.contains(scene.text), "{id}:\n{frame}");
    }
}

// Scenario: gallery > Scenes of the group transcript > Scene table of the group transcript
#[test]
fn the_tool_scenes_show_each_read_on_its_own_row_and_an_opened_read() {
    let reads = frame_of("transcript-tool-reads");
    assert!(reads.contains("≡  Read src/lexer.rs"), "{reads}");
    assert!(reads.contains("⌕  Search parse_expr"), "{reads}");
    assert!(reads.contains("⇣  Fetch https://docs.rs/nom"), "{reads}");
    assert!(reads.contains("≡  Read src/parser.rs"), "{reads}");
    let opened = frame_of("transcript-tool-opened");
    assert!(opened.contains("▷  cargo build"), "{opened}");
    assert!(opened.contains("≡  Read src/parser.rs"), "{opened}");
    assert!(opened.contains("fn parse_expr"), "{opened}");
    assert!(opened.contains("Input"), "{opened}");
    assert!(opened.contains("path: src/parser.rs"), "{opened}");
    let story = frame_of("transcript-tool-rows");
    assert!(story.contains("≡  Read src/parser.rs"), "{story}");
    assert!(story.contains("≡  Read tests/parser.rs"), "{story}");
    assert!(story.contains("⌕  Search parse_expr"), "{story}");
    assert!(story.contains("✎  Edit src/parser.rs · +2 −1"), "{story}");
    assert!(story.contains("test parses_a_number ... ok"), "{story}");
    let kinds = frame_of("transcript-tool-kinds");
    assert!(!kinds.contains("Fetch"), "{kinds}");
    let diff = frame_of("transcript-tool-edit-diff");
    assert!(diff.contains("read_value(14)"), "the whole diff: {diff}");
}

// Scenario: gallery > Scenes of the group transcript > Scenes that the change removed
#[test]
fn scenes_that_the_change_removed() {
    let ids: Vec<String> = gallery::scenes()
        .into_iter()
        .map(|scene| scene.id)
        .collect();
    assert!(!ids.iter().any(|id| id == "transcript-explored"), "{ids:?}");
    assert!(
        !ids.iter().any(|id| id == "transcript-exploring"),
        "{ids:?}"
    );
}

// Scenario: gallery > Scenes of the group transcript > Review row only under a failed edit
#[test]
fn only_the_failed_edit_scene_shows_the_review_row() {
    let ids: Vec<String> = gallery::scenes()
        .into_iter()
        .map(|scene| scene.id)
        .collect();
    for id in ids.iter().filter(|id| id.starts_with("transcript-")) {
        let frame = frame_of(id);
        assert_eq!(
            frame.contains("F4 review"),
            id == "transcript-tool-failed-edit",
            "{id}:\n{frame}"
        );
    }
    let frame = frame_of("transcript-tool-failed-edit");
    assert!(frame.contains("✎  Edit src/parser.rs"), "{frame}");
    assert!(frame.contains("lines · F4 review"), "{frame}");
    assert!(
        frame.contains("The old text is not in src/parser.rs"),
        "{frame}"
    );
}

/// The table of the quiet look, as the spec writes it: the id of each scene
/// and the text in its frame.
const QUIET_TABLE: [(&str, &str); 5] = [
    ("transcript-quiet-runs", "Ran 1 command"),
    (
        "transcript-quiet-words",
        "explored 4 files, 1 search, 1 running, 1 failed",
    ),
    ("transcript-quiet-open", "cargo test"),
    ("transcript-quiet-failed", "1 failed"),
    ("transcript-quiet-waits", "waits for you"),
];

/// The frame of the scene `id` with the base settings.
fn frame_of(id: &str) -> String {
    rows(&gallery::draw(&scene(id), &Look::default())).join("\n")
}

// Scenario: gallery > Scenes of the quiet look > Scene table of the quiet look
#[test]
fn scene_table_of_the_quiet_look() {
    let dir = written(&[]);
    let files = files(dir.path());

    for (id, text) in QUIET_TABLE {
        assert!(files.contains_key(&format!("{id}.ansi")), "{id}");
        let frame = frame_of(id);
        assert!(frame.contains(text), "{id}:\n{frame}");
    }
    // Folded run rows between the messages: nothing of a tool call shows.
    let runs = frame_of("transcript-quiet-runs");
    assert!(runs.contains("▸  Explored 2 files, 1 search"), "{runs}");
    assert!(runs.contains("▸  Ran 1 command, 1 failed"), "{runs}");
    assert!(runs.contains("▸  Edited 1 file, ran 1 command"), "{runs}");
    assert!(!runs.contains("cargo test"), "{runs}");
    // An opened run row, its child rows and one full detail.
    let open = frame_of("transcript-quiet-open");
    assert!(open.contains("▾  Edited 1 file"), "{open}");
    assert!(open.contains("✎ Edit src/parser.rs"), "{open}");
    assert!(open.contains("test parses_a_group ... FAILED"), "{open}");
    assert!(!open.contains("advance(input)"), "{open}");
    // One run with each part of the words, and a run that waits.
    let words = frame_of("transcript-quiet-words");
    let all = "▸  Edited 2 files, ran 3 commands, explored 4 files, 1 search, 1 running, 1 failed";
    assert!(words.contains(all), "{words}");
    let waits = frame_of("transcript-quiet-waits");
    let waiting = "▌▸  Ran 1 command, explored 1 file, 1 running";
    assert!(waits.contains(waiting), "{waits}");
    // A failed command and no open tool call.
    let failed = frame_of("transcript-quiet-failed");
    assert!(failed.contains("▸  Ran 1 command, 1 failed"), "{failed}");
    assert!(!failed.contains("running"), "{failed}");
}

// Scenario: gallery > Base settings > Detail of a scene
#[test]
fn detail_of_a_scene() {
    let compact = frame_of("transcript-tool-rows");
    assert!(compact.contains("▷  cargo test"), "{compact}");
    assert!(!compact.contains("ran 1 command"), "{compact}");

    let quiet = frame_of("transcript-quiet-runs");
    assert!(quiet.contains("▸  Ran 1 command"), "{quiet}");
    assert!(!quiet.contains("▷"), "{quiet}");
}

/// The variant table of the group `variants`, as the spec writes it: the id
/// of each variant, and the heading label that its setting gives.
const VARIANT_TABLE: [(&str, &str); 11] = [
    ("terminal", "100x30 · terminal · truecolor · unicode"),
    ("light", "100x30 · light · truecolor · unicode"),
    (
        "dark-colorblind",
        "100x30 · dark-colorblind · truecolor · unicode",
    ),
    (
        "light-colorblind",
        "100x30 · light-colorblind · truecolor · unicode",
    ),
    ("256", "100x30 · dark · 256 · unicode"),
    ("16", "100x30 · dark · 16 · unicode"),
    ("none", "100x30 · dark · none · unicode"),
    ("nerd", "100x30 · dark · truecolor · nerd"),
    ("ascii", "100x30 · dark · truecolor · ascii"),
    ("40x10", "40x10 · dark · truecolor · unicode"),
    ("120x36", "120x36 · dark · truecolor · unicode"),
];

/// The scenes of the group `variants` that repeat a base scene, with the base
/// scene id and the text of the frame.
const VARIANT_BASES: [(&str, &str, &str); 4] = [
    ("tool-rows", "transcript-tool-rows", "cargo test"),
    ("permission-edit", "dialogs-permission-edit", "Permission"),
    ("busy-turn", "chrome-busy-turn", "12s"),
    ("palette", "sheets-palette", "Commands"),
];

// Scenario: gallery > Scenes of the group variants > Variant table
#[test]
fn each_variant_scene_draws_with_its_setting() {
    let base = Look::default();
    let mut ids: Vec<String> = gallery::scenes()
        .into_iter()
        .map(|scene| scene.id)
        .filter(|id| id.starts_with("variants-"))
        .collect();
    let mut expected: Vec<String> = Vec::new();
    for (short, _, _) in VARIANT_BASES {
        for (variant, _) in VARIANT_TABLE {
            expected.push(format!("variants-{short}-{variant}"));
        }
    }
    expected.push("variants-too-small".to_owned());
    ids.sort();
    expected.sort();
    assert_eq!(ids, expected, "the scenes of the group, in the table");

    for (short, base_id, text) in VARIANT_BASES {
        let base_scene = scene(base_id);
        for (variant, label) in VARIANT_TABLE {
            let id = format!("variants-{short}-{variant}");
            let scene = scene(&id);

            assert_eq!(scene.text, text, "{id}");
            assert_eq!(gallery::heading(&scene, &base), format!("{id} · {label}"));
            let buffer = gallery::draw(&scene, &base);
            let frame = rows(&buffer).join("\n");
            assert!(frame.contains(text), "{id}:\n{frame}");
            let size = label.split(" · ").next().unwrap();
            assert_eq!(
                format!("{}x{}", buffer.area.width, buffer.area.height),
                size,
                "{id}"
            );
            // A colour depth changes the drawing of each scene. A theme does not: a
            // scene that draws no role of the theme draws the same.
            if ["256", "16", "none"].contains(&variant) {
                assert_ne!(
                    buffer,
                    gallery::draw(&base_scene, &base),
                    "{id} draws the same as {base_id}"
                );
            }
        }
    }
}

// Scenario: gallery > Scenes of the group variants > Screen that is too small
#[test]
fn the_too_small_scene_has_one_line() {
    let base = Look::default();
    let scene = scene("variants-too-small");

    assert_eq!(
        gallery::heading(&scene, &base),
        "variants-too-small · 39x9 · dark · truecolor · unicode"
    );
    let shown: Vec<String> = rows(&gallery::draw(&scene, &base))
        .iter()
        .map(|row| row.trim().to_owned())
        .filter(|row| !row.is_empty())
        .collect();
    assert_eq!(shown, ["Terminal too small"]);
}
