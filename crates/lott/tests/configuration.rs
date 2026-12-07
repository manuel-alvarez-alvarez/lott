//! The `configuration` capability at the start of the `lott` binary.
//!
//! `lott-host` proves the rules of the file. These tests prove that the start
//! path reads the file.

// `crash.rs` uses the parts of the module that this file does not use.
#[allow(dead_code)]
mod common;

use std::fs;
use std::path::{Path, PathBuf};

use common::{ENTER_ALTERNATE_SCREEN, QUIT, Terminal};
use portable_pty::CommandBuilder;
use tempfile::TempDir;

/// A configuration directory and an agent that makes a file when it starts.
struct Setup {
    dir: TempDir,
}

impl Setup {
    fn with_file(text: &str) -> Self {
        let dir = tempfile::tempdir().expect("a temporary directory");
        fs::create_dir_all(dir.path().join("lott")).unwrap();
        fs::write(dir.path().join("lott/config.toml"), text).unwrap();
        Setup { dir }
    }

    fn config(&self) -> PathBuf {
        self.dir.path().join("lott/config.toml")
    }

    fn marker(&self) -> PathBuf {
        self.dir.path().join("agent-started")
    }

    fn command(&self) -> CommandBuilder {
        let mut command = CommandBuilder::new(env!("CARGO_BIN_EXE_lott"));
        command.env("XDG_CONFIG_HOME", self.dir.path());
        command.env_remove("LOTT_CONFIG");
        let start = format!("touch '{}'; sleep 5", self.marker().display());
        command.args(["--", "sh", "-c", &start]);
        command
    }
}

fn exists(path: &Path) -> bool {
    path.try_exists().expect("the file system answers")
}

// Scenario: configuration > File that is not valid TOML at the start > Syntax fault
#[test]
fn a_syntax_fault_stops_lott_before_the_terminal_and_the_agent() {
    let setup = Setup::with_file("[ui]\nascii = true\nui = [\n");

    let mut terminal = Terminal::start(setup.command());
    let status = terminal.wait_for_exit();
    let config_path = setup.config().to_str().unwrap().to_owned();
    terminal.wait_until("syntax fault output appears", |terminal| {
        let output = terminal.output();
        output.contains(&config_path) && output.contains("line 3")
    });

    let output = terminal.output();
    assert!(output.contains(&config_path), "{output:?}");
    assert!(output.contains("line 3"), "{output:?}");
    assert_eq!(status.exit_code(), 2);
    assert!(!exists(&setup.marker()), "no agent process starts");
    assert!(!output.contains(ENTER_ALTERNATE_SCREEN));
    assert!(!terminal.input_mode_changed());
}

#[test]
fn a_missing_file_from_lott_config_stops_lott_with_status_2() {
    let setup = Setup::with_file("");
    let missing = setup.dir.path().join("none.toml");
    let mut command = setup.command();
    command.env("LOTT_CONFIG", &missing);

    let mut terminal = Terminal::start(command);
    let status = terminal.wait_for_exit();
    let missing_path = missing.to_str().unwrap().to_owned();
    terminal.wait_until("missing config path appears", |terminal| {
        terminal.output().contains(&missing_path)
    });

    assert!(terminal.output().contains(&missing_path));
    assert_eq!(status.exit_code(), 2);
    assert!(!exists(&setup.marker()), "no agent process starts");
}

#[test]
fn the_first_screen_shows_the_note_of_an_unknown_setting() {
    let setup = Setup::with_file("[ui]\nsparkle = true\n");

    let mut terminal = Terminal::start(setup.command());
    terminal.wait_for_first_screen();
    terminal.wait_until("the note shows", |terminal| {
        terminal
            .screen()
            .contents()
            .contains("unknown setting ui.sparkle")
    });

    terminal.press(QUIT);
    assert_eq!(terminal.wait_for_exit().exit_code(), 0);
}
