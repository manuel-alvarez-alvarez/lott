//! The `session-config` capability, proved on the `lott` binary in a
//! pseudo-terminal, with the fake agent.
//!
//! This test binary is also the fake agent. When the script variable is set,
//! `main` runs the script of the fake agent in place of the tests.

// Other test files use the parts of the module that this file does not use.
#[allow(dead_code)]
mod common;

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::thread;
use std::time::{Duration, Instant};

use common::{QUIT, Terminal, Version, VersionTest, in_both_versions, in_v1_only};
use libtest_mimic::Arguments;
use lott_fake_agent::{SCRIPT_VARIABLE, Script, Step, config_option_update, initialize_result};
use portable_pty::CommandBuilder;
use serde_json::{Value, json};

fn main() -> ExitCode {
    if std::env::var_os(SCRIPT_VARIABLE).is_some() {
        return lott_fake_agent::run_from_env();
    }
    let tests: &[VersionTest] = &[
        (
            "shift_tab_cycles_mode_and_updates_footer",
            shift_tab_cycles_mode_and_updates_footer,
        ),
        (
            "mode_change_sends_before_running_turn_ends",
            mode_change_sends_before_running_turn_ends,
        ),
        (
            "refused_set_request_shows_error_in_footer_and_keeps_mode",
            refused_set_request_shows_error_in_footer_and_keeps_mode,
        ),
        (
            "named_agent_defaults_apply_in_order_and_hold_prompt",
            named_agent_defaults_apply_in_order_and_hold_prompt,
        ),
    ];
    let mut trials = in_both_versions(tests);
    // Only v1: v2 has no `modes` and no `session/set_mode` (acp-v2, Methods
    // that version 2 does not have).
    trials.extend(in_v1_only(&[(
        "legacy_modes_use_set_mode_until_config_options_arrive",
        legacy_modes_use_set_mode_until_config_options_arrive,
    )]));
    libtest_mimic::run(&Arguments::from_args(), trials).exit_code()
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

    fn lott(&self) -> Terminal {
        let agent = self.path("bin/fake-agent");
        let args: [&OsStr; 2] = ["--".as_ref(), agent.as_os_str()];
        self.lott_args(&args)
    }

    fn lott_args(&self, args: &[&OsStr]) -> Terminal {
        let mut command = CommandBuilder::new(env!("CARGO_BIN_EXE_lott"));
        self.version.select(&mut command);
        command.args(args);
        command.cwd(self.dir.path());
        command.env(SCRIPT_VARIABLE, self.path("script.json"));
        let terminal = Terminal::start(command);
        terminal.wait_until("the full screen opens", |terminal| {
            terminal.screen().alternate_screen()
        });
        terminal
    }

    fn wait_for_lines(&self, name: &str, count: usize) -> Vec<String> {
        let path = self.path(name);
        let start = Instant::now();
        while lines(&path).len() < count {
            assert!(
                start.elapsed() < Duration::from_secs(10),
                "timeout waiting for {count} lines in {name}, got {:?}",
                lines(&path)
            );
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

fn quit(terminal: &mut Terminal) {
    terminal.press(QUIT);
    // The last turn of a test can still run: then `lott` asks first.
    let start = Instant::now();
    while terminal.is_running() && start.elapsed() < Duration::from_secs(10) {
        if terminal
            .screen()
            .contents()
            .contains("Quit? Sessions that still work")
        {
            terminal.press(b"y");
            break;
        }
        thread::sleep(Duration::from_millis(10));
    }
    terminal.wait_for_exit();
}

fn agent() -> Value {
    initialize_result(Some("fake"), Some("Fake Agent"))
}

fn mode_option(id: &str, current: &str) -> Value {
    json!({
        "id": id,
        "name": "Mode",
        "category": "mode",
        "type": "select",
        "currentValue": current,
        "options": [
            { "value": "default", "name": "Default" },
            { "value": "plan", "name": "Plan" }
        ]
    })
}

/// The option `approval` with the value `plan`, named `Plan mode`.
fn renamed_plan() -> Value {
    let mut option = mode_option("approval", "plan");
    option["options"][1]["name"] = json!("Plan mode");
    option
}

fn thought_option(current: &str) -> Value {
    json!({
        "id": "effort",
        "name": "Thought level",
        "category": "thought_level",
        "type": "select",
        "currentValue": current,
        "options": [
            { "value": "low", "name": "low" },
            { "value": "high", "name": "high" }
        ]
    })
}

fn ready(fixture: &Fixture) -> Terminal {
    let terminal = fixture.lott();
    terminal.wait_until("the session is ready", |terminal| {
        let screen = terminal.screen().contents();
        screen.contains("Fake Agent") && !screen.contains("Starting session")
    });
    terminal
}

fn shift_tab_cycles_mode_and_updates_footer(version: Version) {
    let fixture = Fixture::new(
        version,
        Script::new()
            .handshake(agent())
            .new_session_with(
                json!({
                    "sessionId": "s1",
                    "configOptions": [mode_option("mode", "default")]
                }),
                None,
            )
            .read_and_respond(
                Some("set.jsonl".into()),
                json!({ "configOptions": [mode_option("mode", "plan")] }),
            ),
    );
    let mut terminal = ready(&fixture);
    wait_for_text(&terminal, "Default");

    // Shift+Tab (backtab)
    terminal.press(b"\x1b[Z");

    let req: Value = serde_json::from_str(&fixture.wait_for_lines("set.jsonl", 1)[0]).unwrap();
    assert_eq!(req["method"], "session/set_config_option");
    assert_eq!(
        req["params"],
        json!({ "sessionId": "s1", "configId": "mode", "value": "plan" })
    );
    wait_for_text(&terminal, "Plan");
    quit(&mut terminal);
}

fn legacy_modes_use_set_mode_until_config_options_arrive(version: Version) {
    let fixture = Fixture::new(
        version,
        Script::new()
            .handshake(agent())
            .new_session_with(
                json!({
                    "sessionId": "s1",
                    "modes": {
                        "currentModeId": "default",
                        "availableModes": [
                            { "id": "default", "name": "Default" },
                            { "id": "plan", "name": "Plan" }
                        ]
                    }
                }),
                None,
            )
            .read_and_respond(Some("requests.jsonl".into()), json!({}))
            .then(Step::Write {
                line: config_option_update("s1", json!([renamed_plan()])),
            })
            .read_and_respond(
                Some("requests.jsonl".into()),
                json!({ "configOptions": [mode_option("approval", "default")] }),
            ),
    );
    let mut terminal = ready(&fixture);
    wait_for_text(&terminal, "Default");

    terminal.press(b"\x1b[Z");
    let first: Value =
        serde_json::from_str(&fixture.wait_for_lines("requests.jsonl", 1)[0]).unwrap();
    assert_eq!(first["method"], "session/set_mode");
    assert_eq!(
        first["params"],
        json!({ "sessionId": "s1", "modeId": "plan" })
    );
    wait_for_text(&terminal, "Plan");
    // The new name shows only after the update is applied: the key must not
    // come earlier, or `lott` still has the legacy modes.
    wait_for_text(&terminal, "Plan mode");

    // After config_option_update arrives, Shift+Tab sends session/set_config_option.
    terminal.press(b"\x1b[Z");
    let second: Value =
        serde_json::from_str(&fixture.wait_for_lines("requests.jsonl", 2)[1]).unwrap();
    assert_eq!(second["method"], "session/set_config_option");
    assert_eq!(
        second["params"],
        json!({ "sessionId": "s1", "configId": "approval", "value": "default" })
    );
    wait_for_text(&terminal, "Default");
    quit(&mut terminal);
}

fn mode_change_sends_before_running_turn_ends(version: Version) {
    let fixture = Fixture::new(
        version,
        Script::new()
            .handshake(agent())
            .new_session_with(
                json!({
                    "sessionId": "s1",
                    "configOptions": [mode_option("mode", "default")]
                }),
                None,
            )
            .read_prompt(Some("wire.jsonl".into()))
            .then(Step::Read {
                save: Some("wire.jsonl".into()),
            })
            .then(Step::RespondFor {
                method: "session/set_config_option".into(),
                result: json!({ "configOptions": [mode_option("mode", "plan")] }),
            })
            .then(Step::WaitForFile {
                path: "gate".into(),
            })
            .then(Step::RespondFor {
                method: "session/prompt".into(),
                result: json!({ "stopReason": "end_turn" }),
            }),
    );
    let mut terminal = ready(&fixture);
    terminal.press(b"work\r");
    wait_for_text(&terminal, "Working");

    terminal.press(b"\x1b[Z");

    let recorded = fixture.wait_for_lines("wire.jsonl", 2);
    let set_req: Value = serde_json::from_str(&recorded[1]).unwrap();
    assert_eq!(set_req["method"], "session/set_config_option");
    assert_eq!(set_req["params"]["value"], "plan");
    wait_for_text(&terminal, "Plan");
    std::fs::write(fixture.path("gate"), "").unwrap();
    terminal.wait_until("turn finishes", |t| {
        !t.screen().contents().contains("Working")
    });
    quit(&mut terminal);
}

fn refused_set_request_shows_error_in_footer_and_keeps_mode(version: Version) {
    let fixture = Fixture::new(
        version,
        Script::new()
            .handshake(agent())
            .new_session_with(
                json!({
                    "sessionId": "s1",
                    "configOptions": [mode_option("mode", "default")]
                }),
                None,
            )
            .read_and_respond_error(None, -32602, "unknown value"),
    );
    let mut terminal = ready(&fixture);
    wait_for_text(&terminal, "Default");

    terminal.press(b"\x1b[Z");

    wait_for_text(&terminal, "Error -32602: unknown value");
    wait_for_text(&terminal, "Default");
    quit(&mut terminal);
}

fn named_agent_defaults_apply_in_order_and_hold_prompt(version: Version) {
    let fixture = Fixture::new(
        version,
        Script::new()
            .handshake(agent())
            .new_session_with(
                json!({
                    "sessionId": "s1",
                    "configOptions": [mode_option("mode", "default"), thought_option("low")]
                }),
                None,
            )
            .then(Step::Read {
                save: Some("wire.jsonl".into()),
            })
            .then(Step::WaitForFile {
                path: "gate".into(),
            })
            .then(Step::RespondFor {
                method: "session/set_config_option".into(),
                result: json!({
                    "configOptions": [mode_option("mode", "plan"), thought_option("low")]
                }),
            })
            .read_and_respond(
                Some("wire.jsonl".into()),
                json!({
                    "configOptions": [mode_option("mode", "plan"), thought_option("high")]
                }),
            )
            .read_prompt(Some("wire.jsonl".into()))
            .end_turn("end_turn"),
    );
    let agent_path = fixture.path("bin/fake-agent");
    let config_path = fixture.path("config.toml");
    std::fs::write(
        &config_path,
        format!(
            "[agents.claude]\ncommand = {:?}\n\n[agents.claude.session_defaults]\nthought_level = \"high\"\nmode = \"plan\"\n",
            agent_path.to_string_lossy()
        ),
    )
    .unwrap();
    let args: [&OsStr; 3] = [
        "--config".as_ref(),
        config_path.as_os_str(),
        "claude".as_ref(),
    ];
    let mut terminal = fixture.lott_args(&args);

    // First default request (mode = plan) arrives while session is still starting.
    let first = fixture.wait_for_lines("wire.jsonl", 1);
    let req1: Value = serde_json::from_str(&first[0]).unwrap();
    assert_eq!(req1["method"], "session/set_config_option");
    assert_eq!(req1["params"]["configId"], "mode");
    assert_eq!(req1["params"]["value"], "plan");

    // Submit a prompt while the default is pending; it must wait until defaults finish.
    terminal.press(b"hello\r");
    thread::sleep(Duration::from_millis(100));
    assert_eq!(lines(&fixture.path("wire.jsonl")).len(), 1);

    // Release the gate so both defaults finish and the queued prompt sends.
    std::fs::write(fixture.path("gate"), "").unwrap();

    let all = fixture.wait_for_lines("wire.jsonl", 3);
    let req2: Value = serde_json::from_str(&all[1]).unwrap();
    assert_eq!(req2["method"], "session/set_config_option");
    assert_eq!(req2["params"]["configId"], "effort");
    assert_eq!(req2["params"]["value"], "high");

    let req3: Value = serde_json::from_str(&all[2]).unwrap();
    assert_eq!(req3["method"], "session/prompt");
    assert_eq!(req3["params"]["prompt"][0]["text"], "hello");

    wait_for_text(&terminal, "Plan");
    wait_for_text(&terminal, "high");
    quit(&mut terminal);
}
