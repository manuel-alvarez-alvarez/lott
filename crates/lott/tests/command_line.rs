//! The `command-line` capability, proved on the `lott` binary (pipes and a
//! pseudo-terminal with the fake agent) and on the public `lott::cli` seam.
//!
//! This test binary is also the fake agent. When the script variable is set,
//! `main` runs the script of the fake agent in place of the tests.

// `app_shell.rs` and `crash.rs` use the parts of the module that this file does not use.
#[allow(dead_code)]
mod common;

use std::ffi::{OsStr, OsString};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Output, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use common::{ENTER_ALTERNATE_SCREEN, QUIT, Terminal, Version, VersionTest, in_both_versions};
use libtest_mimic::{Arguments, Trial};
use lott::cli::{self, Action, CommandLine, ResolvedTarget, SessionStart, Target, UnknownAgent};
use lott_core::AgentCommand;
use lott_core::settings::Protocol;
use lott_fake_agent::{Record, SCRIPT_VARIABLE, Script, Step};
use lott_host::{Config, Environment};
use portable_pty::CommandBuilder;

const USAGE_LINE: &str =
    "usage: lott [options] [<agent>] | lott [options] -- <program> [<argument>...]";

fn main() -> ExitCode {
    if std::env::var_os(SCRIPT_VARIABLE).is_some() {
        return lott_fake_agent::run_from_env();
    }
    let tests: &[(&str, fn())] = &[
        (
            "option_before_the_separator_passes_no_argument_to_the_agent",
            option_before_the_separator_passes_no_argument_to_the_agent,
        ),
        (
            "missing_default_agent_reports_unknown_agent_and_exits_2",
            missing_default_agent_reports_unknown_agent_and_exits_2,
        ),
        (
            "no_agent_in_a_terminal_opens_the_agent_picker_without_starting_an_agent",
            no_agent_in_a_terminal_opens_the_agent_picker_without_starting_an_agent,
        ),
        (
            "no_agent_on_a_pipe_exits_1_without_usage",
            no_agent_on_a_pipe_exits_1_without_usage,
        ),
        (
            "option_table_parses_each_option_and_overrides_settings",
            option_table_parses_each_option_and_overrides_settings,
        ),
        (
            "long_option_accepts_value_with_equals_sign",
            long_option_accepts_value_with_equals_sign,
        ),
        (
            "option_that_needs_a_value_accepts_a_leading_hyphen",
            option_that_needs_a_value_accepts_a_leading_hyphen,
        ),
        (
            "resume_takes_session_id_before_the_separator",
            resume_takes_session_id_before_the_separator,
        ),
        (
            "resume_has_no_session_id_before_the_separator",
            resume_has_no_session_id_before_the_separator,
        ),
        (
            "resume_consumes_a_following_word_and_falls_back_to_default_agent",
            resume_consumes_a_following_word_and_falls_back_to_default_agent,
        ),
        (
            "help_on_a_pipe_prints_usage_and_all_options_with_status_0",
            help_on_a_pipe_prints_usage_and_all_options_with_status_0,
        ),
        (
            "help_with_a_broken_configuration_file_prints_help_and_exits_0",
            help_with_a_broken_configuration_file_prints_help_and_exits_0,
        ),
        (
            "version_on_a_pipe_prints_version_and_starts_no_agent",
            version_on_a_pipe_prints_version_and_starts_no_agent,
        ),
        (
            "help_before_a_fault_prints_help_and_exits_0",
            help_before_a_fault_prints_help_and_exits_0,
        ),
        (
            "fault_before_help_reports_the_fault_and_exits_2",
            fault_before_help_reports_the_fault_and_exits_2,
        ),
        (
            "every_usage_error_writes_two_lines_and_exits_2",
            every_usage_error_writes_two_lines_and_exits_2,
        ),
        (
            "usage_error_leaves_terminal_and_agent_untouched",
            usage_error_leaves_terminal_and_agent_untouched,
        ),
        (
            "usage_error_on_a_pipe_writes_the_cause_and_exits_2",
            usage_error_on_a_pipe_writes_the_cause_and_exits_2,
        ),
        (
            "usage_error_happens_before_reading_the_configuration_file",
            usage_error_happens_before_reading_the_configuration_file,
        ),
        (
            "configuration_fault_happens_before_the_terminal_check",
            configuration_fault_happens_before_the_terminal_check,
        ),
        (
            "terminal_check_happens_before_looking_up_an_agent_name",
            terminal_check_happens_before_looking_up_an_agent_name,
        ),
        (
            "unknown_agent_lists_configured_agents_sorted_without_touching_terminal",
            unknown_agent_lists_configured_agents_sorted_without_touching_terminal,
        ),
        (
            "unknown_agent_report_with_no_configured_agents_and_unreachable_registry",
            unknown_agent_report_with_no_configured_agents_and_unreachable_registry,
        ),
        (
            "unknown_agent_with_registry_off_omits_registry_not_reachable",
            unknown_agent_with_registry_off_omits_registry_not_reachable,
        ),
        (
            "add_dir_resolves_relative_path_against_start_directory",
            add_dir_resolves_relative_path_against_start_directory,
        ),
        (
            "add_dir_resolves_symlinks_keeps_order_and_drops_duplicates",
            add_dir_resolves_symlinks_keeps_order_and_drops_duplicates,
        ),
        (
            "exit_status_table_matches_each_implemented_cause",
            exit_status_table_matches_each_implemented_cause,
        ),
        (
            "quit_after_an_agent_start_failure_exits_with_status_0",
            quit_after_an_agent_start_failure_exits_with_status_0,
        ),
        (
            "additional_parse_and_target_resolution_edge_cases",
            additional_parse_and_target_resolution_edge_cases,
        ),
    ];
    // These tests start the fake agent. They run in ACP v1 and in ACP v2.
    let versioned: &[VersionTest] = &[
        (
            "agent_name_starts_the_configured_program",
            agent_name_starts_the_configured_program,
        ),
        (
            "program_after_the_separator_starts_the_agent",
            program_after_the_separator_starts_the_agent,
        ),
        (
            "command_arguments_reach_the_agent_unchanged",
            command_arguments_reach_the_agent_unchanged,
        ),
        (
            "option_names_after_the_separator_reach_the_agent",
            option_names_after_the_separator_reach_the_agent,
        ),
        (
            "default_agent_from_configuration_starts_its_program",
            default_agent_from_configuration_starts_its_program,
        ),
        (
            "agent_name_on_command_line_wins_over_default_agent",
            agent_name_on_command_line_wins_over_default_agent,
        ),
        (
            "help_as_a_prompt_value_starts_the_agent_without_printing_help",
            help_as_a_prompt_value_starts_the_agent_without_printing_help,
        ),
        (
            "config_option_reads_the_given_file_and_rejects_a_missing_file",
            config_option_reads_the_given_file_and_rejects_a_missing_file,
        ),
    ];
    let trials = tests
        .iter()
        .map(|&(name, test)| {
            Trial::test(name, move || {
                test();
                Ok(())
            })
        })
        .chain(in_both_versions(versioned))
        .collect();
    libtest_mimic::run(&Arguments::from_args(), trials).exit_code()
}

/// An isolated test directory with `bin/fake-agent`, an isolated config home,
/// and the fake-agent script file.
struct Fixture {
    dir: tempfile::TempDir,
    version: Version,
}

impl Fixture {
    /// A fixture for a test that starts no agent, or that selects the version itself.
    fn new(script: Script) -> Self {
        Self::in_version(Version::V1, script)
    }

    fn in_version(version: Version, script: Script) -> Self {
        let dir = tempfile::tempdir().expect("a temporary directory");
        fs::create_dir(dir.path().join("bin")).unwrap();
        let test = std::env::current_exe().expect("the test has a path");
        std::os::unix::fs::symlink(test, dir.path().join("bin/fake-agent")).unwrap();
        script.write_to(&dir.path().join("script.json"));
        Fixture { dir, version }
    }

    fn path(&self, name: &str) -> PathBuf {
        self.dir.path().join(name)
    }

    fn config_path(&self) -> PathBuf {
        self.path("config/lott/config.toml")
    }

    fn write_config(&self, text: &str) {
        let path = self.config_path();
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    /// `PATH` with the directory of `fake-agent` first.
    fn search_path(&self) -> std::ffi::OsString {
        let mut paths = vec![self.path("bin")];
        paths.extend(std::env::split_paths(
            &std::env::var_os("PATH").unwrap_or_default(),
        ));
        std::env::join_paths(paths).unwrap()
    }

    fn lott(&self, args: &[&OsStr]) -> Terminal {
        let terminal = self.lott_without_wait(args);
        terminal.wait_for_first_screen();
        terminal
    }

    fn lott_without_wait(&self, args: &[&OsStr]) -> Terminal {
        let mut command = CommandBuilder::new(env!("CARGO_BIN_EXE_lott"));
        self.version.select(&mut command);
        command.args(args);
        command.cwd(self.dir.path());
        command.env(SCRIPT_VARIABLE, self.path("script.json"));
        command.env("PATH", self.search_path());
        command.env("XDG_CONFIG_HOME", self.path("config"));
        command.env_remove("LOTT_CONFIG");
        Terminal::start(command)
    }

    fn lott_on_a_pipe(&self, args: &[&OsStr]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_lott"))
            .args(args)
            .current_dir(self.dir.path())
            .env(SCRIPT_VARIABLE, self.path("script.json"))
            .env("PATH", self.search_path())
            .env("XDG_CONFIG_HOME", self.path("config"))
            .env_remove("LOTT_CONFIG")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .output()
            .expect("the lott binary runs")
    }

    fn records(&self, name: &str) -> Vec<Record> {
        lines(&self.path(name))
            .iter()
            .map(|line| serde_json::from_str(line).expect("a record is JSON"))
            .collect()
    }

    fn wait_for_lines(&self, name: &str, count: usize) -> Vec<String> {
        let path = self.path(name);
        wait_for(&format!("{count} lines in {name}"), || {
            lines(&path).len() >= count
        });
        lines(&path)
    }
}

fn lines(path: &Path) -> Vec<String> {
    fs::read_to_string(path)
        .map(|text| text.lines().map(str::to_owned).collect())
        .unwrap_or_default()
}

fn wait_for(claim: &str, holds: impl Fn() -> bool) {
    let start = Instant::now();
    while !holds() {
        assert!(
            start.elapsed() < Duration::from_secs(10),
            "timeout: {claim}"
        );
        thread::sleep(Duration::from_millis(10));
    }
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

fn record(path: &str) -> Step {
    Step::Record { path: path.into() }
}

fn os_args<'a>(args: &'a [&'a str]) -> Vec<&'a OsStr> {
    args.iter().map(OsStr::new).collect()
}

fn parse_run(args: &[&str], cwd: &Path) -> CommandLine {
    match cli::parse(args.iter().map(OsString::from), cwd).expect("valid command line") {
        Action::Run(cli) => cli,
        other => panic!("expected Action::Run, got {other:?}"),
    }
}

fn stdout_of(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn stderr_of(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

// Scenario: command-line > Command forms > Agent name
fn agent_name_starts_the_configured_program(version: Version) {
    let fixture = Fixture::in_version(version, Script::new().then(record("start.jsonl")));
    fixture.write_config("[agents.fake]\ncommand = \"fake-agent\"\n");

    let mut terminal = fixture.lott(&os_args(&["fake"]));

    fixture.wait_for_lines("start.jsonl", 1);
    assert_eq!(quit(&mut terminal), 0);
}

// Scenario: command-line > Command forms > Program after the separator
fn program_after_the_separator_starts_the_agent(version: Version) {
    let fixture = Fixture::in_version(version, Script::new().then(record("start.jsonl")));

    let mut terminal = fixture.lott(&os_args(&["--", "fake-agent"]));

    fixture.wait_for_lines("start.jsonl", 1);
    assert!(fixture.records("start.jsonl")[0].args.is_empty());
    assert_eq!(quit(&mut terminal), 0);
}

// Scenario: command-line > Command forms > Option before the separator
fn option_before_the_separator_passes_no_argument_to_the_agent() {
    let fixture = Fixture::new(Script::new().then(record("start.jsonl")));
    fixture.write_config("protocol = 1\n");

    let parsed = parse_run(&["--protocol", "2", "--", "fake-agent"], fixture.dir.path());
    assert_eq!(parsed.protocol, Some(Protocol::V2));
    assert_eq!(
        parsed.target,
        Target::Program(AgentCommand {
            program: "fake-agent".into(),
            args: Vec::new(),
            ..AgentCommand::default()
        })
    );
    let env: Environment = [("XDG_CONFIG_HOME", fixture.path("config").as_os_str())]
        .into_iter()
        .collect();
    let loaded = Config::load(parsed.config.as_deref(), parsed.overrides(), &env).unwrap();
    assert_eq!(loaded.config.settings().protocol, Protocol::V2);

    let mut terminal = fixture.lott(&os_args(&["--protocol", "2", "--", "fake-agent"]));

    fixture.wait_for_lines("start.jsonl", 1);
    assert!(fixture.records("start.jsonl")[0].args.is_empty());
    assert_eq!(quit(&mut terminal), 0);
}

// Scenario: command-line > Agent program after the separator > Command with arguments
fn command_arguments_reach_the_agent_unchanged(version: Version) {
    let fixture = Fixture::in_version(version, Script::new().then(record("start.jsonl")));

    let args = ["--", "fake-agent", "--flag", "two words", "$HOME"];
    let mut terminal = fixture.lott(&os_args(&args));

    fixture.wait_for_lines("start.jsonl", 1);
    assert_eq!(
        fixture.records("start.jsonl")[0].args,
        ["--flag", "two words", "$HOME"]
    );
    quit(&mut terminal);
}

// Scenario: command-line > Agent program after the separator > Option name after the separator
fn option_names_after_the_separator_reach_the_agent(version: Version) {
    let fixture = Fixture::in_version(version, Script::new().then(record("start.jsonl")));

    let args = ["--", "fake-agent", "--help", "--config", "x"];
    let mut terminal = fixture.lott(&os_args(&args));

    fixture.wait_for_lines("start.jsonl", 1);
    assert_eq!(
        fixture.records("start.jsonl")[0].args,
        ["--help", "--config", "x"]
    );
    assert!(!terminal.output().contains(USAGE_LINE));
    quit(&mut terminal);
}

// Scenario: command-line > Default agent > Default agent from the configuration
fn default_agent_from_configuration_starts_its_program(version: Version) {
    let fixture = Fixture::in_version(version, Script::new().then(record("start.jsonl")));
    fixture.write_config("default_agent = \"fake\"\n[agents.fake]\ncommand = \"fake-agent\"\n");

    let mut terminal = fixture.lott(&[]);

    fixture.wait_for_lines("start.jsonl", 1);
    assert_eq!(quit(&mut terminal), 0);
}

// Scenario: command-line > Default agent > Agent name wins over the default
fn agent_name_on_command_line_wins_over_default_agent(version: Version) {
    let fixture = Fixture::in_version(version, Script::new().then(record("start.jsonl")));
    fixture.write_config(
        "default_agent = \"fake\"\n[agents.fake]\ncommand = \"fake-agent\"\nargs = [\"--fake\"]\n[agents.other]\ncommand = \"fake-agent\"\nargs = [\"--other\"]\n",
    );

    let mut terminal = fixture.lott(&os_args(&["other"]));

    fixture.wait_for_lines("start.jsonl", 1);
    assert_eq!(fixture.records("start.jsonl")[0].args, ["--other"]);
    assert_eq!(quit(&mut terminal), 0);
}

// Scenario: command-line > Default agent > Default agent that does not exist
fn missing_default_agent_reports_unknown_agent_and_exits_2() {
    let fixture = Fixture::new(Script::new());
    fixture.write_config("default_agent = \"gone\"\n[registry]\nenabled = false\n");

    let mut terminal = fixture.lott_without_wait(&[]);
    let status = terminal.wait_for_exit();

    assert_eq!(status.exit_code(), 2);
    terminal.wait_until("unknown agent message appears", |terminal| {
        terminal.output().contains("lott: unknown agent gone")
    });
    assert!(!terminal.output().contains(ENTER_ALTERNATE_SCREEN));
    assert!(!terminal.input_mode_changed());
}

// Scenario: command-line > Run with no agent > No agent in a terminal
fn no_agent_in_a_terminal_opens_the_agent_picker_without_starting_an_agent() {
    let fixture = Fixture::new(Script::new().then(record("start.jsonl")));
    fixture.write_config("");

    let mut terminal = fixture.lott_without_wait(&[]);
    wait_for_text(&terminal, "Agents");
    assert!(fixture.records("start.jsonl").is_empty());

    terminal.press(b"\x1b");
    assert_eq!(terminal.wait_for_exit().exit_code(), 0);
    assert!(fixture.records("start.jsonl").is_empty());
}

// Scenario: command-line > Run with no agent > No agent and output on a pipe
fn no_agent_on_a_pipe_exits_1_without_usage() {
    let fixture = Fixture::new(Script::new());

    let output = fixture.lott_on_a_pipe(&[]);
    let stderr = stderr_of(&output);

    assert_eq!(output.status.code(), Some(1));
    assert!(!stderr.contains("usage:"), "stderr: {stderr:?}");
}

// Scenario: command-line > Options > Option table
fn option_table_parses_each_option_and_overrides_settings() {
    let fixture = Fixture::new(Script::new());
    let extra1 = fixture.path("extra1");
    let extra2 = fixture.path("extra2");
    fs::create_dir(&extra1).unwrap();
    fs::create_dir(&extra2).unwrap();
    let cfg = fixture.path("custom.toml");
    fs::write(
        &cfg,
        "protocol = 1\n[ui]\nscreen_reader = false\n[log]\nfile = \"/tmp/from-file.jsonl\"\n",
    )
    .unwrap();
    let log_file = fixture.path("proto.jsonl");

    let cli_continue = parse_run(
        &[
            "-c",
            "--add-dir",
            extra1.to_str().unwrap(),
            "--add-dir",
            extra2.to_str().unwrap(),
            "--prompt",
            "hello",
            "--protocol",
            "2",
            "--config",
            cfg.to_str().unwrap(),
            "--log",
            log_file.to_str().unwrap(),
            "--screen-reader",
            "--",
            "fake-agent",
        ],
        fixture.dir.path(),
    );
    assert_eq!(cli_continue.session, SessionStart::Continue);
    assert_eq!(
        cli_continue.add_dirs,
        vec![
            extra1.canonicalize().unwrap(),
            extra2.canonicalize().unwrap()
        ]
    );
    assert_eq!(cli_continue.prompt.as_deref(), Some("hello"));
    assert_eq!(cli_continue.protocol, Some(Protocol::V2));
    assert_eq!(cli_continue.config.as_deref(), Some(cfg.as_path()));
    assert_eq!(cli_continue.log.as_deref(), Some(log_file.as_path()));
    assert!(cli_continue.screen_reader);

    let env: Environment = [("HOME", fixture.dir.path().as_os_str())]
        .into_iter()
        .collect();
    let loaded = Config::load(
        cli_continue.config.as_deref(),
        cli_continue.overrides(),
        &env,
    )
    .unwrap();
    let settings = loaded.config.settings();
    assert_eq!(settings.protocol, Protocol::V2);
    assert!(settings.ui.screen_reader);
    assert_eq!(settings.log.file.as_deref(), Some(log_file.as_path()));

    let cli_long_continue = parse_run(&["--continue"], fixture.dir.path());
    assert_eq!(cli_long_continue.session, SessionStart::Continue);

    let cli_resume = parse_run(&["--resume=s-1"], fixture.dir.path());
    assert_eq!(cli_resume.session, SessionStart::Resume(Some("s-1".into())));

    assert_eq!(
        cli::parse([OsString::from("-h")], fixture.dir.path()),
        Ok(Action::Help)
    );
    assert_eq!(
        cli::parse([OsString::from("--help")], fixture.dir.path()),
        Ok(Action::Help)
    );
    assert_eq!(
        cli::parse([OsString::from("-V")], fixture.dir.path()),
        Ok(Action::Version)
    );
    assert_eq!(
        cli::parse([OsString::from("--version")], fixture.dir.path()),
        Ok(Action::Version)
    );
}

// Scenario: command-line > Options > Value with an equals sign
fn long_option_accepts_value_with_equals_sign() {
    let fixture = Fixture::new(Script::new());
    fixture.write_config("protocol = 1\n");

    let parsed = parse_run(&["--protocol=2", "--", "fake-agent"], fixture.dir.path());
    let env: Environment = [("XDG_CONFIG_HOME", fixture.path("config").as_os_str())]
        .into_iter()
        .collect();
    let loaded = Config::load(parsed.config.as_deref(), parsed.overrides(), &env).unwrap();

    assert_eq!(parsed.protocol, Some(Protocol::V2));
    assert_eq!(loaded.config.settings().protocol, Protocol::V2);
    assert_eq!(
        parsed.target,
        Target::Program(AgentCommand {
            program: "fake-agent".into(),
            args: Vec::new(),
            ..AgentCommand::default()
        })
    );
}

// Scenario: command-line > Options > Value that starts with a hyphen
fn option_that_needs_a_value_accepts_a_leading_hyphen() {
    let fixture = Fixture::new(Script::new());

    let parsed = parse_run(
        &["--prompt", "-1 is wrong", "--", "fake-agent"],
        fixture.dir.path(),
    );

    assert_eq!(parsed.prompt.as_deref(), Some("-1 is wrong"));
}

// Scenario: command-line > Session ID of the resume option > Session ID before the separator
fn resume_takes_session_id_before_the_separator() {
    let fixture = Fixture::new(Script::new());

    let parsed = parse_run(
        &["--resume", "s-42", "--", "fake-agent"],
        fixture.dir.path(),
    );

    assert_eq!(parsed.session, SessionStart::Resume(Some("s-42".into())));
    assert_eq!(
        parsed.target,
        Target::Program(AgentCommand {
            program: "fake-agent".into(),
            args: Vec::new(),
            ..AgentCommand::default()
        })
    );
}

// Scenario: command-line > Session ID of the resume option > No session ID before the separator
fn resume_has_no_session_id_before_the_separator() {
    let fixture = Fixture::new(Script::new());

    let parsed = parse_run(&["-r", "--", "fake-agent"], fixture.dir.path());

    assert_eq!(parsed.session, SessionStart::Resume(None));
    assert_eq!(
        parsed.target,
        Target::Program(AgentCommand {
            program: "fake-agent".into(),
            args: Vec::new(),
            ..AgentCommand::default()
        })
    );
}

// Scenario: command-line > Session ID of the resume option > One word after the resume option
fn resume_consumes_a_following_word_and_falls_back_to_default_agent() {
    let fixture = Fixture::new(Script::new());

    let parsed = parse_run(&["-r", "abc"], fixture.dir.path());

    assert_eq!(parsed.session, SessionStart::Resume(Some("abc".into())));
    assert_eq!(parsed.target, Target::Default);
    assert_eq!(
        parsed.resolve_target(Some("fake")),
        ResolvedTarget::Agent("fake".into())
    );
}

// Scenario: command-line > Help option > Help on a pipe
fn help_on_a_pipe_prints_usage_and_all_options_with_status_0() {
    let fixture = Fixture::new(Script::new().then(record("start.jsonl")));

    let output = fixture.lott_on_a_pipe(&os_args(&["--help"]));
    let stdout = stdout_of(&output);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(stdout.lines().next(), Some(USAGE_LINE));
    for option in [
        "--continue",
        "--resume",
        "--add-dir",
        "--prompt",
        "--protocol",
        "--config",
        "--log",
        "--screen-reader",
        "--help",
        "--version",
    ] {
        assert!(stdout.contains(option), "missing {option} in:\n{stdout}");
    }
    assert!(fixture.records("start.jsonl").is_empty());
}

// Scenario: command-line > Help option > Help with a broken configuration file
fn help_with_a_broken_configuration_file_prints_help_and_exits_0() {
    let fixture = Fixture::new(Script::new());
    fixture.write_config("ui = [\n");

    let output = fixture.lott_on_a_pipe(&os_args(&["-h"]));
    let stdout = stdout_of(&output);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(stdout.lines().next(), Some(USAGE_LINE));
}

// Scenario: command-line > Version option > Version on a pipe
fn version_on_a_pipe_prints_version_and_starts_no_agent() {
    let fixture = Fixture::new(Script::new().then(record("start.jsonl")));

    let output = fixture.lott_on_a_pipe(&os_args(&["--version"]));
    let stdout = stdout_of(&output);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(stdout, format!("lott {}\n", env!("CARGO_PKG_VERSION")));
    assert_eq!(cli::version_line("0.3.0"), "lott 0.3.0");
    assert!(fixture.records("start.jsonl").is_empty());

    let short = fixture.lott_on_a_pipe(&os_args(&["-V"]));
    assert_eq!(short.status.code(), Some(0));
    assert_eq!(
        stdout_of(&short),
        format!("lott {}\n", env!("CARGO_PKG_VERSION"))
    );
}

// Scenario: command-line > Arguments from left to right > Help before a fault
fn help_before_a_fault_prints_help_and_exits_0() {
    let fixture = Fixture::new(Script::new());

    let output = fixture.lott_on_a_pipe(&os_args(&["--help", "--frob"]));

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(stdout_of(&output).lines().next(), Some(USAGE_LINE));
}

// Scenario: command-line > Arguments from left to right > Fault before help
fn fault_before_help_reports_the_fault_and_exits_2() {
    let fixture = Fixture::new(Script::new());

    let output = fixture.lott_on_a_pipe(&os_args(&["--frob", "--help"]));
    let stderr = stderr_of(&output);

    assert_eq!(output.status.code(), Some(2));
    assert!(stderr.contains("lott: unknown option --frob"), "{stderr:?}");
}

// Scenario: command-line > Arguments from left to right > Help as a value
fn help_as_a_prompt_value_starts_the_agent_without_printing_help(version: Version) {
    let fixture = Fixture::in_version(version, Script::new().then(record("start.jsonl")));

    let parsed = parse_run(
        &["--prompt", "--help", "--", "fake-agent"],
        fixture.dir.path(),
    );
    assert_eq!(parsed.prompt.as_deref(), Some("--help"));

    let mut terminal = fixture.lott(&os_args(&["--prompt", "--help", "--", "fake-agent"]));

    fixture.wait_for_lines("start.jsonl", 1);
    assert!(!terminal.output().contains(USAGE_LINE));
    assert_eq!(quit(&mut terminal), 0);
}

// Scenario: command-line > Usage error > Usage error table
fn every_usage_error_writes_two_lines_and_exits_2() {
    let fixture = Fixture::new(Script::new());
    let missing_dir = fixture.path("none");
    let missing_dir_str = missing_dir.to_str().unwrap().to_owned();
    let missing_cause = format!("--add-dir: not a directory: {missing_dir_str}");

    let cases: Vec<(Vec<&str>, String)> = vec![
        (
            vec!["--frob", "--", "fake-agent"],
            "unknown option --frob".into(),
        ),
        (vec!["-cV"], "unknown option -cV".into()),
        (vec!["--config"], "option --config needs a value".into()),
        (
            vec!["--continue=1"],
            "option --continue takes no value".into(),
        ),
        (
            vec!["-c", "--continue"],
            "option --continue given two times".into(),
        ),
        (
            vec!["-c", "-r"],
            "--continue and --resume exclude each other".into(),
        ),
        (vec!["--protocol", "3"], "--protocol must be 1 or 2".into()),
        (vec!["--"], "no program after --".into()),
        (vec!["fake", "other"], "unexpected argument other".into()),
        (
            vec!["fake", "--continue"],
            "unexpected argument --continue".into(),
        ),
        (
            vec!["fake", "--", "fake-agent"],
            "an agent name and -- exclude each other".into(),
        ),
        (vec!["--add-dir", &missing_dir_str], missing_cause),
        (vec!["--prompt", ""], "--prompt needs a text".into()),
        (vec!["--prompt", "   \t\n"], "--prompt needs a text".into()),
    ];

    for (args, cause) in cases {
        let output = fixture.lott_on_a_pipe(&os_args(&args));
        let stderr = stderr_of(&output);
        let err_lines: Vec<&str> = stderr.lines().collect();

        assert_eq!(
            output.status.code(),
            Some(2),
            "args={args:?}, stderr={stderr:?}"
        );
        assert_eq!(
            err_lines,
            vec![format!("lott: {cause}"), USAGE_LINE.to_owned()],
            "args={args:?}"
        );
    }
}

// Scenario: command-line > Usage error > Terminal and agent stay untouched
fn usage_error_leaves_terminal_and_agent_untouched() {
    let fixture = Fixture::new(Script::new().then(record("start.jsonl")));

    let mut terminal = fixture.lott_without_wait(&os_args(&["--frob", "--", "fake-agent"]));
    let status = terminal.wait_for_exit();

    assert_eq!(status.exit_code(), 2);
    terminal.wait_until("usage appears", |terminal| {
        terminal.output().contains("-- <program> [<argument>...]")
    });
    assert!(!terminal.output().contains(ENTER_ALTERNATE_SCREEN));
    assert!(!terminal.input_mode_changed());
    thread::sleep(Duration::from_millis(300));
    assert!(fixture.records("start.jsonl").is_empty());
}

// Scenario: command-line > Usage error > Usage error and output on a pipe
fn usage_error_on_a_pipe_writes_the_cause_and_exits_2() {
    let fixture = Fixture::new(Script::new());

    let output = fixture.lott_on_a_pipe(&os_args(&["--"]));
    let stderr = stderr_of(&output);

    assert_eq!(output.status.code(), Some(2));
    assert!(
        stderr.contains("lott: no program after --"),
        "stderr: {stderr:?}"
    );
    assert!(stderr.contains(USAGE_LINE), "stderr: {stderr:?}");
}

// Scenario: command-line > Order of the checks at the start > Usage error before the configuration file
fn usage_error_happens_before_reading_the_configuration_file() {
    let fixture = Fixture::new(Script::new());
    fixture.write_config("ui = [\n");

    let output = fixture.lott_on_a_pipe(&os_args(&["--frob"]));
    let stderr = stderr_of(&output);

    assert_eq!(output.status.code(), Some(2));
    assert!(stderr.contains("lott: unknown option --frob"), "{stderr:?}");
    assert!(
        !stderr.contains(fixture.config_path().to_str().unwrap()),
        "{stderr:?}"
    );
}

// Scenario: command-line > Order of the checks at the start > Configuration fault before the terminal check
fn configuration_fault_happens_before_the_terminal_check() {
    let fixture = Fixture::new(Script::new());
    fixture.write_config("ui = [\n");

    let output = fixture.lott_on_a_pipe(&os_args(&["--", "fake-agent"]));
    let stderr = stderr_of(&output);

    assert_eq!(output.status.code(), Some(2));
    assert!(
        stderr.contains(fixture.config_path().to_str().unwrap()),
        "{stderr:?}"
    );
}

// Scenario: command-line > Order of the checks at the start > Terminal check before the agent name
fn terminal_check_happens_before_looking_up_an_agent_name() {
    let fixture = Fixture::new(Script::new());
    fixture.write_config("[registry]\nenabled = false\n");

    let output = fixture.lott_on_a_pipe(&os_args(&["gone"]));
    let stderr = stderr_of(&output);

    assert_eq!(output.status.code(), Some(1));
    assert!(!stderr.contains("unknown agent"), "{stderr:?}");
}

// Scenario: command-line > Unknown agent name > Name that nobody has
fn unknown_agent_lists_configured_agents_sorted_without_touching_terminal() {
    let fixture = Fixture::new(Script::new());
    fixture.write_config(
        "[registry]\nenabled = false\n[agents.zed]\ncommand = \"z\"\n[agents.fake]\ncommand = \"f\"\n",
    );

    let mut terminal = fixture.lott_without_wait(&os_args(&["gone"]));
    let status = terminal.wait_for_exit();

    assert_eq!(status.exit_code(), 2);
    terminal.wait_until("unknown agent lines appear", |terminal| {
        let out = terminal.output();
        out.contains("lott: unknown agent gone") && out.contains("configured agents: fake, zed")
    });
    assert!(!terminal.output().contains(ENTER_ALTERNATE_SCREEN));
    assert!(!terminal.input_mode_changed());
}

// Scenario: command-line > Unknown agent name > No configured agent and no registry
fn unknown_agent_report_with_no_configured_agents_and_unreachable_registry() {
    let report = UnknownAgent::new("gone", Vec::new(), true);

    assert_eq!(report.status(), 2);
    assert_eq!(
        report.to_string(),
        "lott: unknown agent gone\nconfigured agents: none\nregistry not reachable"
    );
}

// Scenario: command-line > Unknown agent name > Registry is off
fn unknown_agent_with_registry_off_omits_registry_not_reachable() {
    let fixture = Fixture::new(Script::new());
    fixture.write_config("[registry]\nenabled = false\n");

    let mut terminal = fixture.lott_without_wait(&os_args(&["claude-acp"]));
    let status = terminal.wait_for_exit();

    assert_eq!(status.exit_code(), 2);
    terminal.wait_until("unknown agent line appears", |terminal| {
        terminal.output().contains("lott: unknown agent claude-acp")
    });
    let out = terminal.output();
    assert!(out.contains("configured agents: none"), "{out:?}");
    assert!(!out.contains("registry not reachable"), "{out:?}");
    assert!(!out.contains(ENTER_ALTERNATE_SCREEN));
    assert!(!terminal.input_mode_changed());
}

// Scenario: command-line > Additional directories > Relative path
fn add_dir_resolves_relative_path_against_start_directory() {
    let fixture = Fixture::new(Script::new());
    let app = fixture.path("work/app");
    let lib = fixture.path("work/lib");
    fs::create_dir_all(&app).unwrap();
    fs::create_dir_all(&lib).unwrap();

    let parsed = parse_run(&["--add-dir", "../lib", "--", "fake-agent"], &app);

    assert_eq!(parsed.add_dirs, vec![lib.canonicalize().unwrap()]);
}

// Scenario: command-line > Additional directories > Same directory two times
fn add_dir_resolves_symlinks_keeps_order_and_drops_duplicates() {
    let fixture = Fixture::new(Script::new());
    let app = fixture.path("work/app");
    let docs = fixture.path("work/docs");
    let lib = fixture.path("work/lib");
    let docs_link = fixture.path("work/docs-link");
    fs::create_dir_all(&app).unwrap();
    fs::create_dir_all(&docs).unwrap();
    fs::create_dir_all(&lib).unwrap();
    std::os::unix::fs::symlink(&docs, &docs_link).unwrap();

    let docs_dot = docs.join(".");
    let parsed = parse_run(
        &[
            "--add-dir",
            docs.to_str().unwrap(),
            "--add-dir",
            "../lib",
            "--add-dir",
            docs_dot.to_str().unwrap(),
            "--add-dir",
            docs_link.to_str().unwrap(),
            "--",
            "fake-agent",
        ],
        &app,
    );

    assert_eq!(
        parsed.add_dirs,
        vec![docs.canonicalize().unwrap(), lib.canonicalize().unwrap()]
    );
}

fn config_option_reads_the_given_file_and_rejects_a_missing_file(version: Version) {
    let fixture = Fixture::in_version(version, Script::new());
    let custom = fixture.path("custom.toml");
    fs::write(&custom, "[ui]\nsparkle = true\n").unwrap();

    let mut terminal = fixture.lott(&[
        OsStr::new("--config"),
        custom.as_os_str(),
        OsStr::new("--"),
        OsStr::new("fake-agent"),
    ]);
    wait_for_text(&terminal, "unknown setting ui.sparkle");
    assert_eq!(quit(&mut terminal), 0);

    let missing = fixture.path("none.toml");
    let output = fixture.lott_on_a_pipe(&[
        OsStr::new("--config"),
        missing.as_os_str(),
        OsStr::new("--"),
        OsStr::new("fake-agent"),
    ]);
    assert_eq!(output.status.code(), Some(2));
    assert!(stderr_of(&output).contains(missing.to_str().unwrap()));
}

// Scenario: command-line > Exit statuses > Exit status table
fn exit_status_table_matches_each_implemented_cause() {
    let fixture = Fixture::new(Script::new());

    // 0: help and version.
    assert_eq!(
        fixture.lott_on_a_pipe(&os_args(&["--help"])).status.code(),
        Some(0)
    );
    assert_eq!(
        fixture
            .lott_on_a_pipe(&os_args(&["--version"]))
            .status
            .code(),
        Some(0)
    );

    // 1: not a terminal.
    assert_eq!(
        fixture
            .lott_on_a_pipe(&os_args(&["--", "fake-agent"]))
            .status
            .code(),
        Some(1)
    );

    // 2: usage error, configuration fault, unknown agent.
    assert_eq!(
        fixture.lott_on_a_pipe(&os_args(&["--"])).status.code(),
        Some(2)
    );

    fixture.write_config("ui = [\n");
    assert_eq!(
        fixture
            .lott_on_a_pipe(&os_args(&["--", "fake-agent"]))
            .status
            .code(),
        Some(2)
    );

    fixture.write_config("[registry]\nenabled = false\n");
    let mut terminal = fixture.lott_without_wait(&os_args(&["gone"]));
    assert_eq!(terminal.wait_for_exit().exit_code(), 2);
}

// Scenario: command-line > Exit statuses > Quit after an agent failure
fn quit_after_an_agent_start_failure_exits_with_status_0() {
    let fixture = Fixture::new(Script::new());
    let mut terminal = fixture.lott(&os_args(&["--", "no-such-program"]));
    wait_for_text(&terminal, "Agent failed to start");

    assert_eq!(quit(&mut terminal), 0);
}

fn additional_parse_and_target_resolution_edge_cases() {
    let fixture = Fixture::new(Script::new());
    let cwd = fixture.dir.path();
    let regular_file = fixture.path("not-a-dir");
    fs::write(&regular_file, "hi").unwrap();

    // Target resolution with default_agent and agent picker.
    let agent = parse_run(&["other"], cwd);
    assert_eq!(
        agent.resolve_target(Some("fake")),
        ResolvedTarget::Agent("other".into())
    );
    let default = parse_run(&[], cwd);
    assert_eq!(
        default.resolve_target(Some("fake")),
        ResolvedTarget::Agent("fake".into())
    );
    assert_eq!(default.resolve_target(None), ResolvedTarget::Picker);

    // Reverse conflict order, duplicates, empty/file add-dir, and value-for-flag errors.
    let errors: &[(&[&str], &str)] = &[
        (&["-r", "-c"], "--continue and --resume exclude each other"),
        (&["-r", "s1", "-r", "s2"], "option --resume given two times"),
        (
            &["--prompt", "a", "--prompt", "b"],
            "option --prompt given two times",
        ),
        (
            &["--protocol", "1", "--protocol", "2"],
            "option --protocol given two times",
        ),
        (
            &["--config", "a", "--config", "b"],
            "option --config given two times",
        ),
        (
            &["--log", "a", "--log", "b"],
            "option --log given two times",
        ),
        (
            &["--screen-reader", "--screen-reader"],
            "option --screen-reader given two times",
        ),
        (
            &["--screen-reader=1"],
            "option --screen-reader takes no value",
        ),
        (&["--help=1"], "option --help takes no value"),
        (&["--version=1"], "option --version takes no value"),
        (&["--frob=1"], "unknown option --frob"),
        (&["--add-dir", ""], "--add-dir: not a directory: "),
        (
            &["--add-dir", regular_file.to_str().unwrap()],
            &format!("--add-dir: not a directory: {}", regular_file.display()),
        ),
    ];
    for &(args, expected) in errors {
        let err = cli::parse(args.iter().map(OsString::from), cwd).unwrap_err();
        assert_eq!(err.cause(), expected, "args={args:?}");
    }

    // Left-to-right stop for --add-dir vs --help.
    assert_eq!(
        cli::parse(
            ["--help", "--add-dir", "/no-such-dir-lott"].map(OsString::from),
            cwd
        ),
        Ok(Action::Help)
    );
    assert!(
        cli::parse(
            ["--add-dir", "/no-such-dir-lott", "--help"].map(OsString::from),
            cwd
        )
        .is_err()
    );
}
