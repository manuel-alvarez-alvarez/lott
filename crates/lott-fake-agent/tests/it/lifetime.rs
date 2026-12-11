//! The fake agent never outlives its test.

use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use lott_fake_agent::{SCRIPT_VARIABLE, Script, Step, TIMEOUT_STATUS, WAIT_LIMIT_VARIABLE};

/// The time that a test gives the agent to show an effect.
const TIMEOUT: Duration = Duration::from_secs(10);

/// A command for the fake agent that runs `script`, with its files in `dir`.
fn agent(dir: &Path, script: Script) -> Command {
    let path = dir.join("script.json");
    script.write_to(&path);
    let mut command = Command::new(env!("CARGO_BIN_EXE_fake-agent"));
    command.current_dir(dir).env(SCRIPT_VARIABLE, path);
    command
}

// Scenario: test-fixtures > Fake agent lifetime > File wait reaches its limit
#[test]
fn a_file_wait_ends_at_its_limit() {
    let dir = tempfile::tempdir().expect("a temporary directory");
    let mut command = agent(
        dir.path(),
        Script::new().then(Step::WaitForFile {
            path: "never".into(),
        }),
    );
    command.env(WAIT_LIMIT_VARIABLE, "200");
    let start = Instant::now();

    let output = command
        .stdin(Stdio::null())
        .output()
        .expect("the agent runs");

    assert!(start.elapsed() < TIMEOUT, "{:?}", start.elapsed());
    assert_eq!(output.status.code(), Some(i32::from(TIMEOUT_STATUS)));
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(
        error.contains("fake-agent: timeout: never did not appear in 200 ms"),
        "{error}"
    );
}

// Scenario: test-fixtures > Fake agent lifetime > Starting thread ends on Linux
#[cfg(target_os = "linux")]
#[test]
fn the_end_of_the_starting_thread_kills_a_reading_agent() {
    use std::os::unix::process::ExitStatusExt;

    let dir = tempfile::tempdir().expect("a temporary directory");
    let started = dir.path().join("started");
    let mut command = agent(
        dir.path(),
        Script::new()
            .then(Step::Touch {
                path: started.clone(),
            })
            .then(Step::Read { save: None }),
    );
    // The test keeps the input open, so the read of the agent does not end.
    // The thread ends after the agent runs its script, so after the agent
    // asked for the signal.
    let starter = std::thread::spawn(move || {
        let child = command
            .stdin(Stdio::piped())
            .spawn()
            .expect("the agent starts");
        let start = Instant::now();
        while !started.exists() && start.elapsed() < TIMEOUT {
            std::thread::sleep(Duration::from_millis(10));
        }
        child
    });
    let mut child = starter.join().expect("the starter thread ends");

    let start = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait().expect("the state is readable") {
            break status;
        }
        if start.elapsed() > TIMEOUT {
            let _ = child.kill();
            let _ = child.wait();
            panic!("timeout: the agent stops after its starting thread ends");
        }
        std::thread::sleep(Duration::from_millis(10));
    };

    assert_eq!(status.signal(), Some(9));
}
