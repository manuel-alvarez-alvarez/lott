//! End-to-end PTY tests of notices and compaction items of `transcript` on
//! the `lott` binary with the fake agent.
//!
//! This test binary is also the fake agent. When `LOTT_FAKE_AGENT_SCRIPT` is
//! set, `main` runs the script of the fake agent in place of the tests.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

use crate::common::{QUIT, Terminal, Version, VersionTest, in_both_versions};
use libtest_mimic::Trial;
use lott_fake_agent::{
    SCRIPT_VARIABLE, Script, Step, compaction_summary_chunk, compaction_update, initialize_result,
    notice_update,
};
use serde_json::{Value, json};

/// The trials of this module.
pub fn trials() -> Vec<Trial> {
    let tests: &[VersionTest] = &[
        (
            "warning_notice_and_compaction_render_live_and_ctrl_o_opens_summary",
            warning_notice_and_compaction_render_live_and_ctrl_o_opens_summary,
        ),
        (
            "quit_with_the_setting_on_prints_the_export_text_on_the_primary_screen",
            quit_with_the_setting_on_prints_the_export_text_on_the_primary_screen,
        ),
        (
            "quit_with_the_setting_off_prints_no_export_text",
            quit_with_the_setting_off_prints_no_export_text,
        ),
    ];
    in_both_versions(module_path!(), tests)
}

struct Fixture {
    dir: tempfile::TempDir,
    version: Version,
}

impl Fixture {
    fn new(version: Version, script: Script) -> Self {
        let dir = tempfile::tempdir().expect("a temporary directory");
        std::fs::create_dir(dir.path().join("bin")).unwrap();
        let test = std::env::current_exe().expect("the test has a path");
        std::os::unix::fs::symlink(test, dir.path().join("bin/fake-agent")).unwrap();
        script.write_to(&dir.path().join("script.json"));
        Fixture { dir, version }
    }

    fn path(&self, name: &str) -> PathBuf {
        self.dir.path().join(name)
    }

    /// Start `lott` with compact detail: the scenarios name no detail.
    fn lott(&self) -> Terminal {
        let config = self.path("config.toml");
        std::fs::write(&config, "[transcript]\ndetail = \"compact\"\n").unwrap();
        self.lott_with(&["--config".as_ref(), config.as_os_str()])
    }

    /// Start `lott` with a configuration file that sets `exit.print_transcript`.
    fn lott_printing(&self, print: bool) -> Terminal {
        std::fs::write(
            self.path("config.toml"),
            format!("[exit]\nprint_transcript = {print}\n"),
        )
        .unwrap();
        let config = self.path("config.toml");
        self.lott_with(&["--config".as_ref(), config.as_os_str()])
    }

    fn lott_with(&self, extra: &[&OsStr]) -> Terminal {
        let agent = self.path("bin/fake-agent");
        let mut command = crate::common::command(env!("CARGO_BIN_EXE_lott"));
        self.version.select(&mut command);
        command.args(extra);
        command.args(["--".as_ref(), agent.as_os_str()]);
        command.cwd(self.dir.path());
        command.env(SCRIPT_VARIABLE, self.path("script.json"));
        let terminal = Terminal::start(command);
        terminal.wait_until("the full screen opens", |terminal| {
            terminal.screen().alternate_screen()
        });
        terminal
    }

    fn wait_for_lines(&self, name: &str) -> Vec<String> {
        let path = self.path(name);
        let start = Instant::now();
        while lines(&path).is_empty() {
            assert!(start.elapsed() < Duration::from_secs(10), "timeout: {name}");
            thread::sleep(Duration::from_millis(10));
        }
        lines(&path)
    }
}

fn lines(path: &Path) -> Vec<String> {
    std::fs::read_to_string(path)
        .map(|text| text.lines().map(str::to_owned).collect())
        .unwrap_or_default()
}

fn wait_for_text(terminal: &Terminal, text: &str) {
    terminal.wait_until(&format!("the screen shows {text:?}"), |terminal| {
        terminal.screen().contents().contains(text)
    });
}

fn quit(terminal: &mut Terminal) -> u32 {
    terminal.press(QUIT);
    terminal.wait_for_exit().exit_code()
}

// Scenario: transcript > Notices from the agent > Warning notice
// Scenario: transcript > Compaction items > Summary in chunks and then replaced
fn warning_notice_and_compaction_render_live_and_ctrl_o_opens_summary(version: Version) {
    let fixture = Fixture::new(
        version,
        Script::new()
            .then(Step::Read {
                save: Some("init.jsonl".into()),
            })
            .then(Step::Respond {
                result: initialize_result(Some("fake"), Some("Fake Agent")),
            })
            .new_session("s1", None)
            .then(Step::Write {
                line: notice_update(
                    "s1",
                    "warning",
                    "Rate limit near",
                    Some("80% of the hour is used"),
                ),
            })
            .then(Step::Write {
                line: compaction_summary_chunk("s1", "c1", "one"),
            })
            .then(Step::Write {
                line: compaction_summary_chunk("s1", "c1", "two"),
            })
            .then(Step::Write {
                line: compaction_update(
                    "s1",
                    "c1",
                    "completed",
                    Some(json!([{ "type": "text", "text": "final" }])),
                    None,
                ),
            }),
    );

    let mut terminal = fixture.lott();
    wait_for_text(&terminal, "!  Rate limit near");
    wait_for_text(&terminal, "80% of the hour is used");
    wait_for_text(&terminal, "Context compacted");
    wait_for_text(&terminal, "▸ Summary (1 line)");

    // Warning notice: `! Rate limit near` has bold `Rate limit near`, description
    // directly below, and no dialog opens (composer stays focused and accepts typing).
    let screen = terminal.screen();
    let (rows_count, cols_count) = screen.size();
    let screen_rows: Vec<String> = screen
        .rows(0, cols_count.get())
        .map(|row| row.trim_end().to_owned())
        .collect();
    let notice_row = screen_rows
        .iter()
        .position(|row| row == " !  Rate limit near")
        .expect("warning notice title row");
    assert_eq!(
        screen_rows.get(notice_row + 1).map(String::as_str),
        Some("    80% of the hour is used"),
        "description directly below title: {screen_rows:?}"
    );
    let notice_row_u16 = u16::try_from(notice_row).unwrap();
    for col in 4..(4 + "Rate limit near".len() as u16) {
        let cell = screen
            .cell(notice_row_u16, col)
            .expect("title cell in bounds");
        assert!(cell.bold(), "expected bold at ({notice_row_u16}, {col})");
    }
    assert!(
        !screen
            .cell(notice_row_u16 + 1, 4)
            .expect("description cell in bounds")
            .bold(),
        "description must not be bold"
    );
    assert!(
        rows_count.get() > notice_row_u16 + 1,
        "notice rows fit on screen"
    );
    // Typing reaches the composer directly, proving no dialog opened.
    terminal.press(b"ok");
    wait_for_text(&terminal, " »  ok");
    terminal.press(b"\x7f\x7f");

    // D6: the v1 `initialize` advertises `session.notices` and
    // `session.compaction`. The v2 `initialize` declares no capability for
    // them (acp-v2, Updates without a capability).
    let init_line = fixture.wait_for_lines("init.jsonl");
    let init: Value = serde_json::from_str(&init_line[0]).expect("valid JSON");
    let (session, expected) = match version {
        Version::V1 => (&init["params"]["clientCapabilities"]["session"], json!({})),
        Version::V2 => (&init["params"]["capabilities"]["session"], Value::Null),
    };
    assert_eq!(session["notices"], expected);
    assert_eq!(session["compaction"], expected);

    // `Ctrl+O` opens the compaction summary and shows `final`, not `one` or `two`.
    terminal.press(b"\x0f");
    wait_for_text(&terminal, "▾ Summary (1 line)");
    wait_for_text(&terminal, "final");
    let screen = terminal.screen().contents();
    assert!(!screen.contains("one"), "replaced chunk leaked: {screen}");
    assert!(!screen.contains("two"), "replaced chunk leaked: {screen}");

    assert_eq!(quit(&mut terminal), 0);
}

fn one_prompt_session(version: Version) -> Fixture {
    Fixture::new(
        version,
        Script::new()
            .then(Step::Read { save: None })
            .then(Step::Respond {
                result: initialize_result(Some("fake"), Some("Fake Agent")),
            })
            .new_session("s1", None)
            .read_prompt(None)
            .end_turn("end_turn"),
    )
}

/// Send the prompt `fix it` and wait until the turn ends.
fn send_prompt(terminal: &mut Terminal) {
    terminal.wait_until("the session is ready", |terminal| {
        let screen = terminal.screen().contents();
        screen.contains("Fake Agent") && !screen.contains("Starting session")
    });
    terminal.press(b"fix it\r");
    terminal.wait_until("the turn ends", |terminal| {
        terminal.screen().contents().contains("Done in")
    });
}

// Scenario: transcript > Transcript at the exit > Quit with the setting on
fn quit_with_the_setting_on_prints_the_export_text_on_the_primary_screen(version: Version) {
    let fixture = one_prompt_session(version);
    let mut terminal = fixture.lott_printing(true);
    send_prompt(&mut terminal);

    quit(&mut terminal);

    let screen = terminal.screen();
    assert!(!screen.alternate_screen());
    let contents = screen.contents();
    assert!(contents.contains("## You"), "{contents}");
    assert!(contents.contains("fix it"), "{contents}");
}

// Scenario: transcript > Transcript at the exit > Quit with the setting off
fn quit_with_the_setting_off_prints_no_export_text(version: Version) {
    let fixture = one_prompt_session(version);
    let mut terminal = fixture.lott_printing(false);
    send_prompt(&mut terminal);

    quit(&mut terminal);

    let contents = terminal.screen().contents();
    assert!(!contents.contains("## You"), "{contents}");
}
