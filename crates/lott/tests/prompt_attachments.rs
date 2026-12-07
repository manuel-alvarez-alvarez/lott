//! End-to-end tests of the `prompt-attachments` capability and composer
//! history-on-submit on the `lott` binary in a pseudo-terminal with the fake
//! agent.

#[allow(dead_code)]
mod common;

use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::thread;
use std::time::{Duration, Instant};

use common::{QUIT, Terminal, Version, VersionTest, in_both_versions};
use libtest_mimic::Arguments;
use lott_fake_agent::{SCRIPT_VARIABLE, Script, initialize_result_with};
use portable_pty::CommandBuilder;
use serde_json::{Value, json};

fn main() -> ExitCode {
    if std::env::var_os(SCRIPT_VARIABLE).is_some() {
        return lott_fake_agent::run_from_env();
    }
    let tests: &[VersionTest] = &[
        (
            "mention_popup_embeds_file_and_records_history_on_submit",
            mention_popup_embeds_file_and_records_history_on_submit,
        ),
        (
            "dropped_png_file_attaches_image_chip_and_sends_base64_block",
            dropped_png_file_attaches_image_chip_and_sends_base64_block,
        ),
    ];
    libtest_mimic::run(&Arguments::from_args(), in_both_versions(tests)).exit_code()
}

struct Fixture {
    dir: tempfile::TempDir,
    version: Version,
    state_dir: PathBuf,
}

impl Fixture {
    fn new(version: Version, script: Script) -> Self {
        let dir = tempfile::tempdir().expect("a temporary directory");
        let work = dir.path().join("work");
        let bin = dir.path().join("bin");
        let state_dir = dir.path().join("state");
        fs::create_dir_all(&work).unwrap();
        fs::create_dir_all(&bin).unwrap();
        fs::create_dir_all(&state_dir).unwrap();
        let test = std::env::current_exe().expect("the test has a path");
        std::os::unix::fs::symlink(test, bin.join("fake-agent")).unwrap();
        script.write_to(&dir.path().join("script.json"));
        Fixture {
            dir,
            state_dir,
            version,
        }
    }

    fn work(&self) -> PathBuf {
        self.dir.path().join("work")
    }

    fn path(&self, name: &str) -> PathBuf {
        self.dir.path().join(name)
    }

    fn lott(&self) -> Terminal {
        let agent = self.path("bin/fake-agent");
        let args: [&OsStr; 2] = ["--".as_ref(), agent.as_os_str()];
        let mut command = CommandBuilder::new(env!("CARGO_BIN_EXE_lott"));
        self.version.select(&mut command);
        command.args(args);
        command.cwd(self.work());
        command.env(SCRIPT_VARIABLE, self.path("script.json"));
        command.env("XDG_STATE_HOME", &self.state_dir);
        let terminal = Terminal::start(command);
        terminal.wait_until("the full screen opens", |terminal| {
            terminal.screen().alternate_screen()
        });
        terminal
    }
}

fn lines(path: &Path) -> Vec<String> {
    fs::read_to_string(path)
        .map(|text| text.lines().map(str::to_owned).collect())
        .unwrap_or_default()
}

fn mention_popup_embeds_file_and_records_history_on_submit(version: Version) {
    let script_holder = tempfile::tempdir().unwrap();
    let prompt_log = script_holder.path().join("prompt.jsonl");
    let script = Script::new()
        .handshake(initialize_result_with(json!({
            "promptCapabilities": { "embeddedContext": true }
        })))
        .new_session("s1", None)
        .read_prompt(Some(prompt_log.clone()))
        .end_turn("end_turn");

    let fixture = Fixture::new(version, script);
    fs::write(fixture.work().join("notes.md"), "hello from disk").unwrap();

    let mut terminal = fixture.lott();
    terminal.wait_until("session ready", |t| {
        t.screen().contents().contains("Message fake")
    });

    // Trigger mention popup, wait for `notes.md` to show, accept with Enter, then submit.
    terminal.press(b"Explain @not");
    terminal.wait_until("mention popup shows notes.md", |t| {
        t.screen().contents().contains("notes.md")
    });
    terminal.press(b"\r");
    terminal.wait_until("draft has mention chip", |t| {
        t.screen().contents().contains("Explain @notes.md")
    });
    terminal.press(b"\r");

    // Wait for prompt to arrive at fake agent.
    let start = Instant::now();
    while lines(&prompt_log).is_empty() {
        assert!(start.elapsed() < Duration::from_secs(10), "prompt timeout");
        thread::sleep(Duration::from_millis(10));
    }
    let received: Value = serde_json::from_str(&lines(&prompt_log)[0]).unwrap();
    assert_eq!(received["method"], "session/prompt");
    let blocks = received["params"]["prompt"].as_array().unwrap();
    assert_eq!(blocks.len(), 2);
    assert_eq!(blocks[0], json!({ "type": "text", "text": "Explain " }));
    assert_eq!(blocks[1]["type"], "resource");
    assert_eq!(blocks[1]["resource"]["text"], "hello from disk");
    assert_eq!(blocks[1]["resource"]["mimeType"], "text/markdown");

    // Verify composer cleared and history.jsonl recorded the sent draft with chip text.
    let history_path = fixture.state_dir.join("lott/history.jsonl");
    let start = Instant::now();
    while !history_path.exists() {
        assert!(start.elapsed() < Duration::from_secs(5), "history timeout");
        thread::sleep(Duration::from_millis(10));
    }
    let history_lines = lines(&history_path);
    assert_eq!(history_lines.len(), 1);
    let entry: Value = serde_json::from_str(&history_lines[0]).unwrap();
    assert_eq!(entry["kind"], "prompt");
    assert_eq!(entry["text"], "Explain @notes.md ");

    // The turn must end first. A busy session asks before the quit.
    terminal.wait_until("the turn ended", |t| {
        t.screen().contents().contains("Done in")
    });
    terminal.press(QUIT);
    terminal.wait_for_exit();
}

fn dropped_png_file_attaches_image_chip_and_sends_base64_block(version: Version) {
    let script_holder = tempfile::tempdir().unwrap();
    let prompt_log = script_holder.path().join("prompt.jsonl");
    let script = Script::new()
        .handshake(initialize_result_with(json!({
            "promptCapabilities": { "image": true }
        })))
        .new_session("s1", None)
        .read_prompt(Some(prompt_log.clone()))
        .end_turn("end_turn");

    let fixture = Fixture::new(version, script);
    let img_path = fixture.path("shot.png");
    let png_bytes = b"\x89PNG\r\n\x1a\nA";
    fs::write(&img_path, png_bytes).unwrap();

    let mut terminal = fixture.lott();
    terminal.wait_until("session ready", |t| {
        t.screen().contents().contains("Message fake")
    });

    // Send bracketed paste with the absolute path of the PNG file.
    let paste = format!("\x1b[200~{}\x1b[201~", img_path.display());
    terminal.press(paste.as_bytes());
    terminal.wait_until("image chip shown", |t| {
        t.screen().contents().contains("[Image #1]")
    });
    terminal.press(b"\r");

    let start = Instant::now();
    while lines(&prompt_log).is_empty() {
        assert!(start.elapsed() < Duration::from_secs(10), "prompt timeout");
        thread::sleep(Duration::from_millis(10));
    }
    let received: Value = serde_json::from_str(&lines(&prompt_log)[0]).unwrap();
    let blocks = received["params"]["prompt"].as_array().unwrap();
    assert_eq!(
        blocks,
        &vec![json!({
            "type": "image",
            "mimeType": "image/png",
            "data": "iVBORw0KGgpB",
        })]
    );

    // The turn must end first. A busy session asks before the quit.
    terminal.wait_until("the turn ended", |t| {
        t.screen().contents().contains("Done in")
    });
    terminal.press(QUIT);
    terminal.wait_for_exit();
}
