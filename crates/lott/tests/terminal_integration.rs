//! The `terminal-integration` capability (task 1.6), proved on the `lott`
//! binary in a pseudo-terminal.
//!
//! This test binary also serves as:
//! - the fake agent (when [`SCRIPT_VARIABLE`] is set),
//! - a minimal POSIX job-control parent (when `LOTT_TEST_JOB_CONTROL` is set),
//!   so `SIGTSTP` genuinely stops `lott` in a non-orphaned process group,
//! - the gate that starts `lott` in the foreground (when `LOTT_TEST_JOB_GATE` is set),
//! - a crash harness with terminal modes enabled (when `LOTT_TEST_CRASH_MODES` is set).

#[allow(dead_code)]
mod common;

use std::fs;
use std::os::unix::fs::symlink;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::thread;
use std::time::{Duration, Instant};

use common::{
    ENTER_ALTERNATE_SCREEN, LEAVE_ALTERNATE_SCREEN, NAME_AND_VERSION, QUIT, Terminal, Version,
    VersionTest, in_both_versions, screen_of,
};
use libtest_mimic::Arguments;
use lott_core::State;
use lott_fake_agent::{Record, SCRIPT_VARIABLE, Script, Step, initialize_result};
use lott_tui::{ESC_TIMEOUT, PROBE_TIMEOUT, ProbeResults, QUIT_HINT};
use portable_pty::CommandBuilder;
use rustix::process::{Pid, Signal, WaitOptions, kill_process, waitpid};
use tempfile::TempDir;

const JOB_CONTROL_VAR: &str = "LOTT_TEST_JOB_CONTROL";
const JOB_GATE_VAR: &str = "LOTT_TEST_JOB_GATE";
const CRASH_MODES_VAR: &str = "LOTT_TEST_CRASH_MODES";

const QUERY_KEYBOARD: &str = "\x1b[?u";
const QUERY_SYNC: &str = "\x1b[?2026$p";
const QUERY_BG: &str = "\x1b]11;?\x1b\\";
const QUERY_PROGRAM_STATUS: &str = "\x1b]7501;?\x1b\\";
const QUERY_DA1: &str = "\x1b[c";

const ENABLE_KEYBOARD: &str = "\x1b[>1u";
const DISABLE_KEYBOARD: &str = "\x1b[<u";
const ENABLE_PASTE: &str = "\x1b[?2004h";
const DISABLE_PASTE: &str = "\x1b[?2004l";
const ENABLE_FOCUS: &str = "\x1b[?1004h";
const DISABLE_FOCUS: &str = "\x1b[?1004l";
const BEGIN_SYNC: &str = "\x1b[?2026h";
const END_SYNC: &str = "\x1b[?2026l";
const SHOW_CURSOR: &str = "\x1b[?25h";

const CTRL_C: &[u8] = b"\x03";
const CTRL_L: &[u8] = b"\x0c";
const CTRL_Z: &[u8] = b"\x1a";
const F3: &[u8] = b"\x1bOR";

/// The most runs of the scenario `Split arrow key` that a test makes.
const SPLIT_ARROW_RUNS: usize = 5;

fn main() -> ExitCode {
    if std::env::var_os(JOB_GATE_VAR).is_some() {
        run_job_gate();
    }
    if let Some(dir) = std::env::var_os(JOB_CONTROL_VAR) {
        return run_job_control(Path::new(&dir));
    }
    if std::env::var_os(CRASH_MODES_VAR).is_some() {
        return run_crash_with_modes();
    }
    if std::env::var_os(SCRIPT_VARIABLE).is_some() {
        return lott_fake_agent::run_from_env();
    }

    // Each test starts the fake agent. It runs in ACP v1 and in ACP v2.
    let tests: &[VersionTest] = &[
        (
            "probe_table_order_and_program_status_toggle",
            probe_table_order_and_program_status_toggle,
        ),
        (
            "terminal_answers_only_the_last_probe",
            terminal_answers_only_the_last_probe,
        ),
        (
            "synchronized_output_is_not_known",
            synchronized_output_is_not_known,
        ),
        (
            "terminal_that_does_not_answer_draws_within_100_ms",
            terminal_that_does_not_answer_draws_within_100_ms,
        ),
        (
            "late_background_answer_is_dropped",
            late_background_answer_is_dropped,
        ),
        (
            "shift_and_enter_with_the_protocol",
            shift_and_enter_with_the_protocol,
        ),
        (
            "shift_and_enter_without_the_protocol",
            shift_and_enter_without_the_protocol,
        ),
        (
            "focus_report_does_not_reach_draft",
            focus_report_does_not_reach_draft,
        ),
        (
            "frame_with_synchronized_output_support",
            frame_with_synchronized_output_support,
        ),
        (
            "frame_without_synchronized_output_support",
            frame_without_synchronized_output_support,
        ),
        (
            "one_footer_change_writes_no_transcript_cell",
            one_footer_change_writes_no_transcript_cell,
        ),
        (
            "redraw_action_writes_each_cell_of_the_screen",
            redraw_action_writes_each_cell_of_the_screen,
        ),
        (
            "suspend_and_resume_restores_and_keeps_draft",
            suspend_and_resume_restores_and_keeps_draft,
        ),
        (
            "agent_writes_while_lott_is_stopped",
            agent_writes_while_lott_is_stopped,
        ),
        (
            "unknown_sequence_is_dropped_as_a_whole",
            unknown_sequence_is_dropped_as_a_whole,
        ),
        (
            "escape_key_alone_runs_after_50_ms",
            escape_key_alone_runs_after_50_ms,
        ),
        (
            "split_arrow_key_reads_up_and_not_escape",
            split_arrow_key_reads_up_and_not_escape,
        ),
        (
            "restore_table_on_exit_and_crash",
            restore_table_on_exit_and_crash,
        ),
        (
            "vim_cursor_shape_and_its_restore",
            vim_cursor_shape_and_its_restore,
        ),
        ("protocol_off_at_the_exit", protocol_off_at_the_exit),
        ("no_flags_without_support", no_flags_without_support),
        ("paste_with_a_line_break", paste_with_a_line_break),
        ("cursor_in_the_composer", cursor_in_the_composer),
        ("cursor_in_a_viewer", cursor_in_a_viewer),
        ("quit_on_a_small_screen", quit_on_a_small_screen),
        (
            "a_dumb_terminal_refuses_the_full_screen",
            a_dumb_terminal_refuses_the_full_screen,
        ),
    ];

    let args = Arguments::from_args();
    if libtest_mimic::run(&args, in_both_versions(tests)).has_failed() {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}

/// Minimal POSIX job-control parent: runs `lott` in its own non-orphaned
/// process group, makes it the foreground pgrp of the PTY, waits for
/// `SIGTSTP`, signals the test via files, sends `SIGCONT` when told, and
/// waits for `lott` to exit.
fn run_job_control(dir: &Path) -> ExitCode {
    let mut args = std::env::args_os().skip(1);
    let program = args.next().expect("job control expects a program");
    let rest: Vec<_> = args.collect();

    // The gate becomes `lott` after the call to `tcsetpgrp` below.
    let gate = std::env::current_exe().expect("test binary path");
    let mut child = Command::new(gate)
        .arg(program)
        .args(rest)
        .env_remove(JOB_CONTROL_VAR)
        .env(JOB_GATE_VAR, "1")
        .process_group(0)
        .spawn()
        .expect("lott spawns under job control");
    let pid = Pid::from_child(&child);
    let _ = rustix::termios::tcsetpgrp(rustix::stdio::stdin(), pid);
    fs::write(dir.join("pid"), child.id().to_string()).expect("pid file written");

    let (_, status) = waitpid(Some(pid), WaitOptions::UNTRACED)
        .expect("waitpid works")
        .expect("child status exists");
    if status.stopping_signal() == Some(Signal::TSTP.as_raw()) {
        fs::write(dir.join("stopped"), "SIGTSTP").expect("stopped file written");
        while !dir.join("continue").exists() {
            thread::sleep(Duration::from_millis(10));
        }
        let _ = rustix::termios::tcsetpgrp(rustix::stdio::stdin(), pid);
        kill_process(pid, Signal::CONT).expect("SIGCONT sent");
        let exit = child.wait().expect("final wait works");
        let code = exit.code().unwrap_or(1);
        ExitCode::from(u8::try_from(code).unwrap_or(1))
    } else {
        let code = status.exit_status().unwrap_or(1);
        let _ = child.try_wait();
        ExitCode::from(u8::try_from(code).unwrap_or(1))
    }
}

/// Wait until the process group of this process is the foreground group of
/// the terminal, then become the program of the arguments.
///
/// A background process group stops with `SIGTTOU` when it changes the
/// terminal modes. So without the gate, `lott` can stop at its start under
/// load, before the job-control parent gives it the terminal.
fn run_job_gate() -> ! {
    let mut args = std::env::args_os().skip(1);
    let program = args.next().expect("the gate expects a program");
    let group = rustix::process::getpgrp();
    while rustix::termios::tcgetpgrp(rustix::stdio::stdin()).ok() != Some(group) {
        thread::sleep(Duration::from_millis(1));
    }
    let error = Command::new(program)
        .args(args)
        .env_remove(JOB_GATE_VAR)
        .exec();
    panic!("the gate starts the program: {error}");
}

fn run_crash_with_modes() -> ExitCode {
    let _ = lott_tui::with_terminal(|terminal| -> std::io::Result<()> {
        let probes = ProbeResults {
            extended_keyboard: true,
            synchronized_output: true,
            ..ProbeResults::default()
        };
        lott_tui::enable_modes(&probes)?;
        lott_tui::enable_mouse(lott_core::settings::Mouse::On)?;
        terminal.draw(|frame| lott_tui::view(&State::default(), frame))?;
        panic!("intentional crash with modes enabled");
    });
    ExitCode::FAILURE
}

/// A temporary directory holding a fake-agent symlink, optional script and
/// optional configuration file.
struct Env {
    dir: TempDir,
    version: Version,
}

impl Env {
    fn new(version: Version) -> Self {
        let dir = tempfile::tempdir().expect("tempdir opens");
        let self_exe = std::env::current_exe().expect("test binary path");
        symlink(&self_exe, dir.path().join("fake-agent")).expect("fake-agent symlink");
        Env { dir, version }
    }

    fn path(&self, name: &str) -> PathBuf {
        self.dir.path().join(name)
    }

    fn write_script(&self, script: &Script) -> PathBuf {
        let path = self.path("script.json");
        script.write_to(&path);
        path
    }

    fn write_config(&self, toml: &str) -> PathBuf {
        let path = self.path("config.toml");
        fs::write(&path, toml).expect("config written");
        path
    }

    fn lott_command(&self, script: &Script, config: Option<&Path>) -> CommandBuilder {
        let script_path = self.write_script(script);
        let mut command = CommandBuilder::new(env!("CARGO_BIN_EXE_lott"));
        self.version.select(&mut command);
        command.env(SCRIPT_VARIABLE, script_path);
        command.env_remove("LOTT_CONFIG");
        if let Some(config) = config {
            command.args(["--config", config.to_str().unwrap()]);
        } else {
            // Isolate from any user config on the machine.
            command.env("XDG_CONFIG_HOME", self.dir.path());
        }
        command.args(["--", self.path("fake-agent").to_str().unwrap()]);
        command
    }

    fn job_control_command(&self, script: &Script) -> CommandBuilder {
        let script_path = self.write_script(script);
        let self_exe = std::env::current_exe().expect("test binary path");
        let mut command = CommandBuilder::new(self_exe);
        command.env(JOB_CONTROL_VAR, self.dir.path());
        command.env(SCRIPT_VARIABLE, script_path);
        command.env("XDG_CONFIG_HOME", self.dir.path());
        command.env_remove("LOTT_CONFIG");
        command.arg(env!("CARGO_BIN_EXE_lott"));
        // The option of the version goes after the program, which is `lott`.
        self.version.select(&mut command);
        command.args(["--", self.path("fake-agent").to_str().unwrap()]);
        command
    }
}

fn silent_agent() -> Script {
    Script::new().then(Step::ReadAll { save: None })
}

fn wait_for_probes(terminal: &Terminal) {
    terminal.wait_until("the start probes are written", |t| {
        t.output().contains(QUERY_DA1)
    });
}

fn rows(terminal: &Terminal) -> Vec<String> {
    let screen = terminal.screen();
    let (_, columns) = screen.size();
    screen
        .rows(0, columns.get())
        .map(|row| row.trim_end().to_owned())
        .collect()
}

fn composer_lines(terminal: &Terminal) -> Vec<String> {
    let all = rows(terminal);
    let mut lines = Vec::new();
    let mut inside = false;
    for row in all {
        if row.starts_with('┌') && !row.starts_with("┌Transcript") && !row.starts_with("┌Sessions")
        {
            inside = true;
            continue;
        }
        if inside {
            if row.starts_with('└') {
                break;
            }
            let inner = row
                .strip_prefix('│')
                .unwrap_or(&row)
                .strip_suffix('│')
                .unwrap_or(&row)
                .trim_end()
                .to_owned();
            lines.push(inner);
        }
    }
    lines
}

// Scenario: terminal-integration > Start probes > Probe table
fn probe_table_order_and_program_status_toggle(version: Version) {
    let env = Env::new(version);
    let mut terminal = Terminal::start(env.lott_command(&silent_agent(), None));
    terminal.wait_for_first_screen();

    let output = terminal.output();
    let alt = output
        .find(ENTER_ALTERNATE_SCREEN)
        .expect("alternate screen");
    let kb = output.find(QUERY_KEYBOARD).expect("keyboard query");
    let sync = output.find(QUERY_SYNC).expect("sync query");
    let bg = output.find(QUERY_BG).expect("background query");
    let ps = output
        .find(QUERY_PROGRAM_STATUS)
        .expect("program status query");
    let da1 = output.find(QUERY_DA1).expect("DA1 query");
    assert!(
        alt < kb && kb < sync && sync < bg && bg < ps && ps < da1,
        "{output:?}"
    );
    // Unanswered probes keep their defaults: no extended keyboard, no sync frames.
    assert!(!output.contains(ENABLE_KEYBOARD));
    assert!(!output.contains(BEGIN_SYNC));
    terminal.press(QUIT);
    assert_eq!(terminal.wait_for_exit().exit_code(), 0);

    // With `terminal.program_status = false`, the program status query is omitted.
    let cfg = env.write_config("[terminal]\nprogram_status = false\n");
    let mut terminal = Terminal::start(env.lott_command(&silent_agent(), Some(&cfg)));
    terminal.wait_for_first_screen();
    let output = terminal.output();
    assert!(
        !output.contains("7501"),
        "unexpected program status probe: {output:?}"
    );
    assert!(output.contains(QUERY_DA1));
    terminal.press(QUIT);
    assert_eq!(terminal.wait_for_exit().exit_code(), 0);
}

// Scenario: terminal-integration > Start probes > Terminal answers only the last probe
fn terminal_answers_only_the_last_probe(version: Version) {
    let env = Env::new(version);
    let mut terminal = Terminal::start(env.lott_command(&silent_agent(), None));
    terminal.wait_until_fast("DA1 query arrives", |t| t.output().contains(QUERY_DA1));

    let probes_seen = Instant::now();
    thread::sleep(Duration::from_millis(5));
    terminal.press(b"\x1b[?62;c");

    terminal.wait_until_fast("first screen appears after DA1", |t| {
        t.screen().contents().contains(NAME_AND_VERSION)
    });
    let elapsed = probes_seen.elapsed();
    assert!(
        elapsed < Duration::from_millis(75),
        "expected probes to end promptly after DA1, took {elapsed:?}"
    );
    let output = terminal.output();
    assert!(!output.contains(ENABLE_KEYBOARD));
    assert!(!output.contains(BEGIN_SYNC));

    terminal.press(QUIT);
    assert_eq!(terminal.wait_for_exit().exit_code(), 0);
}

// Scenario: terminal-integration > Start probes > Synchronized output is not known
fn synchronized_output_is_not_known(version: Version) {
    let env = Env::new(version);
    let mut terminal = Terminal::start(env.lott_command(&silent_agent(), None));
    wait_for_probes(&terminal);
    terminal.press(b"\x1b[?2026;0$y\x1b[?62;c");
    terminal.wait_for_first_screen();

    let output = terminal.output();
    let after_da1 = &output[output.find(QUERY_DA1).unwrap() + QUERY_DA1.len()..];
    assert!(
        !after_da1.contains("2026"),
        "sync output must stay off when status is 0: {after_da1:?}"
    );

    terminal.press(QUIT);
    assert_eq!(terminal.wait_for_exit().exit_code(), 0);
}

// Scenario: terminal-integration > Time limit of the probes > Terminal that does not answer
fn terminal_that_does_not_answer_draws_within_100_ms(version: Version) {
    assert!(PROBE_TIMEOUT <= Duration::from_millis(100));
    let env = Env::new(version);
    let mut terminal = Terminal::start(env.lott_command(&silent_agent(), None));
    terminal.wait_until_fast("probes written", |t| t.output().contains(QUERY_DA1));
    let probes_at = Instant::now();

    terminal.wait_until_fast("first screen appears without answers", |t| {
        t.screen().contents().contains(NAME_AND_VERSION)
    });
    let elapsed = probes_at.elapsed();
    // Allow modest OS scheduler slack around the 100 ms probe timeout.
    assert!(
        elapsed <= Duration::from_millis(250),
        "first screen took too long without probe answers: {elapsed:?}"
    );
    let output = terminal.output();
    assert!(!output.contains(ENABLE_KEYBOARD));
    assert!(!output.contains(BEGIN_SYNC));

    terminal.press(QUIT);
    assert_eq!(terminal.wait_for_exit().exit_code(), 0);
}

// Scenario: terminal-integration > Late answers to the probes > Late background answer
fn late_background_answer_is_dropped(version: Version) {
    let env = Env::new(version);
    let mut terminal = Terminal::start(env.lott_command(&silent_agent(), None));
    terminal.wait_for_first_screen();

    thread::sleep(Duration::from_millis(300));
    // Send late background probe answers with both BEL and ST terminators.
    terminal.press(b"\x1b]11;rgb:ffff/ffff/ffff\x07\x1b]11;rgb:0000/0000/0000\x1b\\");
    // Send a sentinel character so we know the loop processed the late answers.
    terminal.press(b"x");
    terminal.wait_until("sentinel x reaches the composer", |t| {
        composer_lines(t) == vec!["x"]
    });

    terminal.press(CTRL_C);
    terminal.press(QUIT);
    assert_eq!(terminal.wait_for_exit().exit_code(), 0);
}

// Scenario: terminal-integration > Extended keyboard protocol > Shift and Enter with the protocol
fn shift_and_enter_with_the_protocol(version: Version) {
    let env = Env::new(version);
    let saved = env.path("agent-stdin.jsonl");
    let script = Script::new()
        .then(Step::Read {
            save: Some(saved.clone()),
        })
        .then(Step::Respond {
            result: initialize_result(Some("Echo"), None),
        })
        .then(Step::ReadAll {
            save: Some(saved.clone()),
        });
    let mut terminal = Terminal::start(env.lott_command(&script, None));
    wait_for_probes(&terminal);
    terminal.press(b"\x1b[?0u\x1b[?62;c");
    terminal.wait_for_first_screen();
    assert!(terminal.output().contains(ENABLE_KEYBOARD));

    terminal.press(b"a\x1b[13;2ub");
    terminal.wait_until("draft has two lines a and b", |t| {
        composer_lines(t) == vec!["a", "b"]
    });

    // The agent saves its input after it read the request, so wait for its answer.
    terminal.wait_until("the agent connects", |t| {
        t.screen().contents().contains("Connected: Echo")
    });
    terminal.press(CTRL_C);
    terminal.press(QUIT);
    assert_eq!(terminal.wait_for_exit().exit_code(), 0);

    let agent_lines = fs::read_to_string(&saved).expect("agent stdin saved");
    assert!(
        !agent_lines.contains("session/prompt"),
        "no prompt should be sent: {agent_lines:?}"
    );
}

// Scenario: terminal-integration > Extended keyboard protocol > Protocol off at the exit
fn protocol_off_at_the_exit(version: Version) {
    let env = Env::new(version);
    let mut terminal = Terminal::start(env.lott_command(&silent_agent(), None));
    wait_for_probes(&terminal);
    terminal.press(b"\x1b[?0u\x1b[?62;c");
    terminal.wait_for_first_screen();

    terminal.press(QUIT);
    assert_eq!(terminal.wait_for_exit().exit_code(), 0);

    let output = terminal.output();
    let on = output.find(ENABLE_KEYBOARD).expect("CSI > 1 u written");
    let off = output.find(DISABLE_KEYBOARD).expect("CSI < u written");
    assert!(on < off, "{output:?}");
}

// Scenario: terminal-integration > Terminal without the extended keyboard protocol > Shift and Enter without the protocol
fn shift_and_enter_without_the_protocol(version: Version) {
    let env = Env::new(version);
    // Bind `enter` in composer to `transcript.view` so running the action of
    // `enter` is directly observable on screen.
    let cfg = env.write_config("[keys.composer]\n\"transcript.view\" = [\"enter\"]\n");
    let mut terminal = Terminal::start(env.lott_command(&silent_agent(), Some(&cfg)));
    wait_for_probes(&terminal);
    // Answer only DA1: extended keyboard protocol is not supported.
    terminal.press(b"\x1b[?62;c");
    terminal.wait_for_first_screen();

    // Terminal sends byte 0x0D for Shift+Enter without the protocol -> runs `enter`.
    terminal.press(b"\r");
    terminal.wait_until("enter action runs", |t| {
        t.screen().contents().contains("Transcript")
    });
    // The composer shows its placeholder on one row: Enter added no line break.
    assert_eq!(
        composer_lines(&terminal).len(),
        1,
        "{:?}",
        composer_lines(&terminal)
    );

    terminal.press(CTRL_C);
    terminal.press(QUIT);
    assert_eq!(terminal.wait_for_exit().exit_code(), 0);
}

// Scenario: terminal-integration > Terminal without the extended keyboard protocol > No flags without support
fn no_flags_without_support(version: Version) {
    let env = Env::new(version);
    let mut terminal = Terminal::start(env.lott_command(&silent_agent(), None));
    wait_for_probes(&terminal);
    terminal.press(b"\x1b[?62;c");
    terminal.wait_for_first_screen();

    terminal.press(QUIT);
    assert_eq!(terminal.wait_for_exit().exit_code(), 0);

    let output = terminal.output();
    assert!(!output.contains(ENABLE_KEYBOARD), "{output:?}");
    assert!(!output.contains(DISABLE_KEYBOARD), "{output:?}");
}

// Scenario: terminal-integration > Paste and focus modes > Paste with a line break
fn paste_with_a_line_break(version: Version) {
    let env = Env::new(version);
    let saved = env.path("agent-stdin.jsonl");
    let script = Script::new()
        .then(Step::Read {
            save: Some(saved.clone()),
        })
        .then(Step::Respond {
            result: initialize_result(Some("PasteAgent"), None),
        })
        .then(Step::ReadAll {
            save: Some(saved.clone()),
        });
    let mut terminal = Terminal::start(env.lott_command(&script, None));
    terminal.wait_for_first_screen();

    let output = terminal.output();
    assert!(output.contains(ENABLE_PASTE));
    assert!(output.contains(ENABLE_FOCUS));

    // Bracketed paste with a line break and embedded Ctrl+C / escape sequence
    // must stay text and never run an action or send a prompt.
    terminal.press(b"\x1b[200~a\nb\x1b[201~");
    terminal.wait_until("composer shows pasted two lines", |t| {
        composer_lines(t) == vec!["a", "b"]
    });
    terminal.press(b"\x1b[200~\x03\x03\x1b[201~");
    assert!(terminal.is_running());

    // The agent saves its input after it read the request, so wait for its answer.
    terminal.wait_until("the agent connects", |t| {
        t.screen().contents().contains("Connected: PasteAgent")
    });
    terminal.press(CTRL_C);
    terminal.press(QUIT);
    assert_eq!(terminal.wait_for_exit().exit_code(), 0);

    let agent_lines = fs::read_to_string(&saved).expect("agent stdin saved");
    assert!(!agent_lines.contains("session/prompt"), "{agent_lines:?}");
}

// Scenario: terminal-integration > Paste and focus modes > Focus report
fn focus_report_does_not_reach_draft(version: Version) {
    let env = Env::new(version);
    let mut terminal = Terminal::start(env.lott_command(&silent_agent(), None));
    terminal.wait_for_first_screen();

    terminal.press(b"\x1b[O\x1b[I");
    terminal.press(b"z");
    terminal.wait_until("only sentinel z reaches draft", |t| {
        composer_lines(t) == vec!["z"]
    });

    terminal.press(CTRL_C);
    terminal.press(QUIT);
    assert_eq!(terminal.wait_for_exit().exit_code(), 0);
}

// Scenario: terminal-integration > Synchronized output > Frame with support
fn frame_with_synchronized_output_support(version: Version) {
    let env = Env::new(version);
    let go = env.path("go");
    let script = Script::new()
        .then(Step::Read { save: None })
        .then(Step::WaitForFile { path: go.clone() })
        .then(Step::Respond {
            result: initialize_result(Some("SyncAgent"), None),
        });
    let mut terminal = Terminal::start(env.lott_command(&script, None));
    wait_for_probes(&terminal);
    terminal.press(b"\x1b[?2026;2$y\x1b[?62;c");
    terminal.wait_for_first_screen();

    let seen = terminal.mark();
    fs::write(&go, "").expect("trigger agent");
    // The terminal can show the cells before the end of the frame arrives.
    terminal.wait_until("agent update draws and the frame ends", |t| {
        let delta = t.output_since(seen);
        t.screen().contents().contains("Connected: SyncAgent")
            && delta.rfind(END_SYNC) > delta.find("SyncAgent")
    });

    let delta = &terminal.output_since(seen);
    let begin = delta.find(BEGIN_SYNC).expect("CSI ? 2026 h before frame");
    let cells = delta.find("SyncAgent").expect("changed cells in frame");
    let end = delta.rfind(END_SYNC).expect("CSI ? 2026 l after frame");
    assert!(begin < cells && cells < end, "delta: {delta:?}");

    terminal.press(QUIT);
    assert_eq!(terminal.wait_for_exit().exit_code(), 0);
}

// Scenario: terminal-integration > Synchronized output > Frame without support
fn frame_without_synchronized_output_support(version: Version) {
    let env = Env::new(version);
    let go = env.path("go");
    let script = Script::new()
        .then(Step::Read { save: None })
        .then(Step::WaitForFile { path: go.clone() })
        .then(Step::Respond {
            result: initialize_result(Some("PlainAgent"), None),
        });
    let mut terminal = Terminal::start(env.lott_command(&script, None));
    terminal.wait_for_first_screen();

    let seen = terminal.mark();
    fs::write(&go, "").expect("trigger agent");
    terminal.wait_until("agent update draws", |t| {
        t.screen().contents().contains("Connected: PlainAgent")
    });

    let delta = &terminal.output_since(seen);
    assert!(!delta.contains("2026"), "unexpected sync output: {delta:?}");

    terminal.press(QUIT);
    assert_eq!(terminal.wait_for_exit().exit_code(), 0);
}

// Scenario: terminal-integration > Changed cells only > One footer change
fn one_footer_change_writes_no_transcript_cell(version: Version) {
    let env = Env::new(version);
    let mut terminal = Terminal::start(env.lott_command(&silent_agent(), None));
    terminal.wait_for_first_screen();

    let seen = terminal.mark();
    terminal.press(CTRL_C);
    terminal.wait_until("footer shows quit hint", |t| {
        rows(t).last().map(String::as_str) == Some(QUIT_HINT)
    });

    let delta = &terminal.output_since(seen);
    let fresh = screen_of(delta.as_bytes(), 100, 30);
    // Transcript occupies rows 0..26 on a 100x30 terminal with empty draft.
    for row in 0..26 {
        let line: String = (0..100)
            .map(|col| fresh.cell(row, col).unwrap().contents())
            .collect();
        assert!(
            line.trim().is_empty(),
            "transcript row {row} was unexpectedly rewritten: {line:?}\ndelta: {delta:?}"
        );
    }

    terminal.press(CTRL_C);
    assert_eq!(terminal.wait_for_exit().exit_code(), 0);
}

// Scenario: terminal-integration > Changed cells only > Redraw action
fn redraw_action_writes_each_cell_of_the_screen(version: Version) {
    let env = Env::new(version);
    let mut terminal = Terminal::start(env.lott_command(&silent_agent(), None));
    terminal.wait_for_first_screen();
    terminal.press(b"hello");
    terminal.wait_until("draft shows hello", |t| composer_lines(t) == vec!["hello"]);

    let seen = terminal.mark();
    terminal.press(CTRL_L);
    terminal.wait_until("full redraw writes screen again", |t| {
        let fresh = screen_of(t.output_since(seen).as_bytes(), 100, 30);
        let text = fresh.contents();
        text.contains(NAME_AND_VERSION) && text.contains("hello")
    });

    terminal.press(CTRL_C);
    terminal.press(QUIT);
    assert_eq!(terminal.wait_for_exit().exit_code(), 0);
}

// Scenario: terminal-integration > Cursor > Cursor in the composer
fn cursor_in_the_composer(version: Version) {
    let env = Env::new(version);
    let mut terminal = Terminal::start(env.lott_command(&silent_agent(), None));
    terminal.wait_for_first_screen();

    terminal.press(b"abc\x1b[D");
    terminal.wait_until("cursor sits visibly on c", |t| {
        let screen = t.screen();
        let (row, col) = screen.cursor_position();
        !screen.hide_cursor()
            && screen
                .cell(row, col)
                .is_some_and(|cell| cell.contents() == "c")
    });

    terminal.press(CTRL_C);
    terminal.press(QUIT);
    assert_eq!(terminal.wait_for_exit().exit_code(), 0);
}

// Scenario: terminal-integration > Cursor > Cursor in a viewer
fn cursor_in_a_viewer(version: Version) {
    let env = Env::new(version);
    let mut terminal = Terminal::start(env.lott_command(&silent_agent(), None));
    terminal.wait_for_first_screen();

    terminal.press(F3);
    terminal.wait_until("viewer opens with hidden cursor", |t| {
        let screen = t.screen();
        screen.contents().contains("Transcript") && screen.hide_cursor()
    });

    terminal.press(CTRL_C);
    terminal.press(QUIT);
    assert_eq!(terminal.wait_for_exit().exit_code(), 0);
}

// Scenario: terminal-integration > Suspend > Suspend and resume
// Scenario: terminal-integration > Suspend > Mouse after a resume
fn suspend_and_resume_restores_and_keeps_draft(version: Version) {
    let env = Env::new(version);
    let mut terminal = Terminal::start(env.job_control_command(&silent_agent()));
    wait_for_probes(&terminal);
    terminal.press(b"\x1b[?0u\x1b[?2026;2$y\x1b[?62;c");
    terminal.wait_for_first_screen();

    terminal.press(b"fix the test");
    terminal.wait_until("draft shows fix the test", |t| {
        composer_lines(t) == vec!["fix the test"]
    });
    assert_eq!(terminal.output().matches(QUERY_DA1).count(), 1);

    let before_suspend = terminal.mark();
    terminal.press(CTRL_Z);

    // Wait until the job-control parent observes `SIGTSTP`.
    // The file can exist before the parent writes the signal.
    terminal.wait_until("lott stops with SIGTSTP", |_| {
        fs::read_to_string(env.path("stopped")).is_ok_and(|text| !text.is_empty())
    });
    assert_eq!(fs::read_to_string(env.path("stopped")).unwrap(), "SIGTSTP");

    // While stopped: primary screen, visible cursor, restored modes and termios.
    terminal.assert_restored();
    let suspend_out = &terminal.output_since(before_suspend);
    assert!(suspend_out.contains(DISABLE_KEYBOARD), "{suspend_out:?}");
    assert!(suspend_out.contains(DISABLE_PASTE), "{suspend_out:?}");
    assert!(suspend_out.contains(DISABLE_FOCUS), "{suspend_out:?}");
    assert!(suspend_out.contains("\x1b[?1002l"), "{suspend_out:?}");
    assert!(suspend_out.contains("\x1b[?1006l"), "{suspend_out:?}");

    // Send SIGCONT via the job-control parent.
    let before_resume = terminal.mark();
    fs::write(env.path("continue"), "").expect("continue trigger written");

    terminal.wait_until("lott resumes with the same draft", |t| {
        let screen = t.screen();
        screen.alternate_screen() && composer_lines(t) == vec!["fix the test"]
    });

    // Must not probe again, and must turn features back on.
    let resume_out = &terminal.output_since(before_resume);
    assert_eq!(terminal.output().matches(QUERY_DA1).count(), 1);
    assert!(resume_out.contains(ENABLE_KEYBOARD), "{resume_out:?}");
    assert!(resume_out.contains(ENABLE_PASTE), "{resume_out:?}");
    assert!(resume_out.contains(ENABLE_FOCUS), "{resume_out:?}");
    assert!(resume_out.contains("\x1b[?1002h"), "{resume_out:?}");
    assert!(resume_out.contains("\x1b[?1006h"), "{resume_out:?}");

    terminal.press(CTRL_C);
    terminal.press(QUIT);
    assert_eq!(terminal.wait_for_exit().exit_code(), 0);
}

// Scenario: terminal-integration > Agent during a suspend > Agent writes while lott is stopped
fn agent_writes_while_lott_is_stopped(version: Version) {
    let env = Env::new(version);
    let record_path = env.path("agent.record");
    let go = env.path("agent.go");
    let alive = env.path("agent.alive");
    let written = env.path("agent.written");
    let request = env.path("agent.request");
    // While `lott` is stopped, the agent stays running, writes three chunks
    // (two JSON-RPC notifications + handshake response) in order, and stays alive.
    let script = Script::new()
        .then(Step::Record {
            path: record_path.clone(),
        })
        .then(Step::Read {
            save: Some(request.clone()),
        })
        .then(Step::WaitForFile { path: go.clone() })
        .then(Step::Touch {
            path: alive.clone(),
        })
        .then(Step::Write {
            line: r#"{"jsonrpc":"2.0","method":"test/chunk","params":{"text":"a"}}"#.into(),
        })
        .then(Step::Write {
            line: r#"{"jsonrpc":"2.0","method":"test/chunk","params":{"text":"b"}}"#.into(),
        })
        .then(Step::Respond {
            result: initialize_result(Some("abc"), None),
        })
        .then(Step::Touch {
            path: written.clone(),
        });

    let mut terminal = Terminal::start(env.job_control_command(&script));
    terminal.wait_for_first_screen();
    // The file can exist before the agent writes its line.
    terminal.wait_until("agent recorded its pid", |_| {
        fs::read_to_string(&record_path).is_ok_and(|text| text.ends_with('\n'))
    });
    let rec: Record =
        serde_json::from_str(fs::read_to_string(&record_path).unwrap().trim()).unwrap();

    // `lott` must send its request before it stops: a stopped `lott` sends
    // nothing, and the agent would wait for the request.
    terminal.wait_until("agent read the request", |_| {
        fs::read_to_string(&request).is_ok_and(|text| text.ends_with('\n'))
    });

    // Suspend `lott`.
    terminal.press(CTRL_Z);
    terminal.wait_until("lott stops with SIGTSTP", |_| env.path("stopped").exists());

    // Trigger the agent while `lott` is stopped; prove it keeps running and writes.
    fs::write(&go, "").expect("go written");
    terminal.wait_until("agent runs while lott is stopped", |_| alive.exists());
    let agent_pid = Pid::from_raw(i32::try_from(rec.pid).unwrap()).expect("valid pid");
    assert!(
        rustix::process::test_kill_process(agent_pid).is_ok(),
        "agent process must stay running while lott is stopped"
    );

    terminal.wait_until("agent writes all chunks while lott is stopped", |_| {
        written.exists()
    });
    fs::write(env.path("continue"), "").expect("continue written");

    terminal.wait_until("lott reads agent messages after SIGCONT", |t| {
        t.screen().contents().contains("Connected: abc")
    });
    assert!(
        rustix::process::test_kill_process(agent_pid).is_ok(),
        "agent process still runs after SIGCONT"
    );

    terminal.press(QUIT);
    assert_eq!(terminal.wait_for_exit().exit_code(), 0);
}

// Scenario: terminal-integration > Input decoding > Unknown sequence
fn unknown_sequence_is_dropped_as_a_whole(version: Version) {
    let env = Env::new(version);
    let mut terminal = Terminal::start(env.lott_command(&silent_agent(), None));
    terminal.wait_for_first_screen();

    terminal.press(b"\x1b[1;2;3;4~");
    terminal.press(b"x");
    terminal.wait_until("draft has only sentinel x", |t| {
        composer_lines(t) == vec!["x"]
    });

    terminal.press(CTRL_C);
    terminal.press(QUIT);
    assert_eq!(terminal.wait_for_exit().exit_code(), 0);
}

// Scenario: terminal-integration > Input decoding > Escape key alone
fn escape_key_alone_runs_after_50_ms(version: Version) {
    let env = Env::new(version);
    let mut terminal = Terminal::start(env.lott_command(&silent_agent(), None));
    wait_for_probes(&terminal);
    terminal.press(b"\x1b[?62;c");
    terminal.wait_for_first_screen();

    terminal.press(F3);
    terminal.wait_until("viewer opens", |t| {
        t.screen().contents().contains("Transcript")
    });

    // Send bare ESC and nothing else; after 50 ms `esc` closes the viewer.
    terminal.press(b"\x1b");
    terminal.wait_until("viewer closes on lone ESC", |t| {
        !t.screen().contents().contains("Transcript")
    });

    terminal.press(QUIT);
    assert_eq!(terminal.wait_for_exit().exit_code(), 0);
}

// Scenario: terminal-integration > Input decoding > Split arrow key
fn split_arrow_key_reads_up_and_not_escape(version: Version) {
    // A busy host can stop the test thread for longer than `ESC_TIMEOUT`
    // between `ESC` and `[A`, also with a spin. Then `lott` must read a lone `esc`, so that run
    // does not test this scenario. The test starts the run again.
    for _ in 0..SPLIT_ARROW_RUNS {
        if split_arrow_run(version) {
            return;
        }
    }
    panic!("no run wrote `[A` within {ESC_TIMEOUT:?} of `ESC`");
}

/// One run of the scenario `Split arrow key`. It is false if the test did
/// not write a split arrow key within [`ESC_TIMEOUT`].
fn split_arrow_run(version: Version) -> bool {
    let env = Env::new(version);
    // Bind `up` in composer to `transcript.view` so reading `up` is visible,
    // and verify that with the viewer open, split `ESC` + 10 ms + `[A` does
    // not run `esc` (does not close the viewer).
    let cfg = env.write_config("[keys.composer]\n\"transcript.view\" = [\"up\"]\n");
    let mut terminal = Terminal::start(env.lott_command(&silent_agent(), Some(&cfg)));
    wait_for_probes(&terminal);
    terminal.press(b"\x1b[?62;c");
    terminal.wait_for_first_screen();

    if !press_split_arrow(&mut terminal) {
        return false;
    }
    terminal.wait_until("split arrow opens transcript via up", |t| {
        t.screen().contents().contains("Transcript")
    });

    // Now with the viewer open, another split arrow must NOT run `esc`.
    if !press_split_arrow(&mut terminal) {
        return false;
    }
    // `lott` reads the keys in order, so the redraw shows the state after the
    // split arrow key. Only an open viewer writes `Transcript`.
    let seen = terminal.mark();
    terminal.press(CTRL_L);
    terminal.wait_until(
        "split arrow does not run esc: the redraw shows the viewer",
        |t| {
            screen_of(t.output_since(seen).as_bytes(), 100, 30)
                .contents()
                .contains("Transcript")
        },
    );

    terminal.press(CTRL_C);
    terminal.press(QUIT);
    assert_eq!(terminal.wait_for_exit().exit_code(), 0);
    true
}

/// Write `ESC`, and `[A` 10 ms later. It is true if `[A` went out within
/// [`ESC_TIMEOUT`] of the start of `ESC`.
///
/// `lott` reads `ESC` after the test starts to write it. Thus with a true
/// result, `[A` waits for `lott` before the timeout of `ESC` ends.
fn press_split_arrow(terminal: &mut Terminal) -> bool {
    let start = Instant::now();
    terminal.press(b"\x1b");
    // macOS groups the timers of a process. Then `thread::sleep` of 10 ms
    // can wake after more than 50 ms. A spin uses no timer.
    let sent = Instant::now();
    while sent.elapsed() < Duration::from_millis(10) {
        std::hint::spin_loop();
    }
    terminal.press(b"[A");
    let gap = start.elapsed();
    if gap >= ESC_TIMEOUT {
        eprintln!("the split arrow key took {gap:?}, so the run starts again");
        return false;
    }
    true
}

// Scenario: terminal-integration > Restore of each terminal feature > Restore table
// Scenario: terminal-integration > Restore of each terminal feature > Restore after a crash
fn restore_table_on_exit_and_crash(version: Version) {
    let env = Env::new(version);
    let mut terminal = Terminal::start(env.lott_command(&silent_agent(), None));
    wait_for_probes(&terminal);
    terminal.press(b"\x1b[?0u\x1b[?2026;2$y\x1b[?62;c");
    terminal.wait_for_first_screen();

    let before_quit = terminal.mark();
    terminal.press(QUIT);
    assert_eq!(terminal.wait_for_exit().exit_code(), 0);

    terminal.assert_restored();
    let restore = &terminal.output_since(before_quit);
    assert!(restore.contains(DISABLE_KEYBOARD), "{restore:?}");
    assert!(restore.contains(DISABLE_PASTE), "{restore:?}");
    assert!(restore.contains(DISABLE_FOCUS), "{restore:?}");
    assert!(restore.contains(SHOW_CURSOR), "{restore:?}");
    assert!(restore.contains(LEAVE_ALTERNATE_SCREEN), "{restore:?}");

    // Crash with modes enabled restores them before printing the panic message.
    let self_exe = std::env::current_exe().expect("test binary path");
    let mut crash_cmd = CommandBuilder::new(self_exe);
    crash_cmd.env(CRASH_MODES_VAR, "1");
    let mut crashed = Terminal::start(crash_cmd);
    assert_ne!(crashed.wait_for_exit().exit_code(), 0);
    crashed.wait_until("panic message appears", |t| {
        t.output().contains("intentional crash with modes enabled")
    });
    crashed.assert_restored();
    let out = crashed.output();
    assert!(out.contains(DISABLE_KEYBOARD), "{out:?}");
    assert!(out.contains(DISABLE_PASTE), "{out:?}");
    assert!(out.contains(DISABLE_FOCUS), "{out:?}");
    assert!(out.contains("\x1b[?1002l"), "{out:?}");
    assert!(out.contains("\x1b[?1006l"), "{out:?}");
    assert!(out.contains(LEAVE_ALTERNATE_SCREEN), "{out:?}");
}

/// The vim mode sets the cursor shape, and the restore gives the terminal
/// its default shape back.
fn vim_cursor_shape_and_its_restore(version: Version) {
    const BAR: &str = "\x1b[6 q";
    const BLOCK: &str = "\x1b[2 q";
    const DEFAULT_SHAPE: &str = "\x1b[0 q";
    let env = Env::new(version);
    let cfg = env.write_config("[composer]\nvim = true\n");
    let mut terminal = Terminal::start(env.lott_command(&silent_agent(), Some(&cfg)));
    terminal.wait_for_first_screen();
    terminal.wait_until("the bar shape of insert mode", |t| t.output().contains(BAR));

    terminal.press(b"\x1b");
    terminal.wait_until("the block shape of normal mode", |t| {
        t.output().contains(BLOCK)
    });

    let before_quit = terminal.output().len();
    terminal.press(QUIT);
    assert_eq!(terminal.wait_for_exit().exit_code(), 0);
    let restore = &terminal.output()[before_quit..];
    assert!(restore.contains(DEFAULT_SHAPE), "{restore:?}");

    // Without the vim mode, `lott` does not change the shape.
    let mut terminal = Terminal::start(env.lott_command(&silent_agent(), None));
    terminal.wait_for_first_screen();
    terminal.press(QUIT);
    assert_eq!(terminal.wait_for_exit().exit_code(), 0);
    let output = terminal.output();
    for shape in [BAR, BLOCK, DEFAULT_SHAPE] {
        assert!(!output.contains(shape), "{output:?}");
    }
}

// Scenario: terminal-integration > Screen that is too small > Quit on a small screen
fn quit_on_a_small_screen(version: Version) {
    let env = Env::new(version);
    let mut terminal = Terminal::start(env.lott_command(&silent_agent(), None));
    terminal.wait_for_first_screen();
    terminal.resize(30, 8);
    terminal.wait_until("the screen shows only the small-screen line", |t| {
        rows(t).iter().any(|row| row.trim() == "Terminal too small")
    });

    terminal.press(QUIT);

    assert_eq!(terminal.wait_for_exit().exit_code(), 0);
}

// Scenario: terminal-integration > Terminal that cannot show the screen > Dumb terminal
fn a_dumb_terminal_refuses_the_full_screen(version: Version) {
    let env = Env::new(version);
    let agent = Script::new().then(Step::Record {
        path: "started.jsonl".into(),
    });
    let mut command = env.lott_command(&agent, None);
    command.cwd(env.dir.path());
    command.env("TERM", "dumb");
    let mut terminal = Terminal::start(command);

    assert_eq!(terminal.wait_for_exit().exit_code(), 1);
    let output = terminal.output();
    assert!(
        output.contains("This terminal cannot show lott. Use --screen-reader."),
        "{output:?}"
    );
    assert!(!output.contains(ENTER_ALTERNATE_SCREEN), "{output:?}");
    assert!(
        !env.path("started.jsonl").exists(),
        "no agent process starts"
    );
}
