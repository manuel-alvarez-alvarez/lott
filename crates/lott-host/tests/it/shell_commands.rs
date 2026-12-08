//! Tests of the local processes of the `shell-commands` capability. They run
//! real shells.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::Command;
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use lott_core::{ShellEvent, ShellExit};
use lott_host::{Environment, ShellRunner};

const WAIT: Duration = Duration::from_secs(20);

struct Finished {
    output: String,
    exit: ShellExit,
    duration: Duration,
}

fn runner(shell: Option<&str>) -> ShellRunner {
    let env: Environment = shell
        .map(|shell| ("SHELL", shell.to_owned()))
        .into_iter()
        .collect();
    ShellRunner::new(&env)
}

fn start(runner: &ShellRunner, id: u64, command: &str, directory: &Path) -> Receiver<ShellEvent> {
    let (tx, rx) = channel();
    let tx = std::sync::Mutex::new(tx);
    runner.start(id, command, directory, move |event| {
        let _ = tx.lock().unwrap().send(event);
    });
    rx
}

/// Collect the events until the end of the command.
fn finish(rx: &Receiver<ShellEvent>) -> Result<Finished, String> {
    let mut output = Vec::new();
    let deadline = Instant::now() + WAIT;
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        match rx.recv_timeout(left).map_err(|error| error.to_string())? {
            ShellEvent::Output { bytes, .. } => output.extend(bytes),
            ShellEvent::Ended { exit, duration, .. } => {
                return Ok(Finished {
                    output: String::from_utf8_lossy(&output).into_owned(),
                    exit,
                    duration,
                });
            }
            ShellEvent::NotStarted { error, .. } => return Err(error),
        }
    }
}

fn run(runner: &ShellRunner, command: &str, directory: &Path) -> Finished {
    let deadline = Instant::now() + WAIT;
    loop {
        let rx = start(runner, 1, command, directory);
        match finish(&rx) {
            // A test that just wrote a shell script can race the fork of a
            // parallel test, which holds the script open for a moment.
            Err(error) if error.contains("os error 26") && Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(10));
            }
            outcome => return outcome.expect("the command ends"),
        }
    }
}

fn waits_for(claim: &str, holds: impl Fn() -> bool) {
    let deadline = Instant::now() + WAIT;
    while !holds() {
        assert!(Instant::now() < deadline, "timeout: {claim}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// The numbers of the processes whose command line is `text`.
fn processes(text: &str) -> Vec<String> {
    let listing = Command::new("ps")
        .args(["-A", "-o", "pid=,args="])
        .output()
        .unwrap();
    String::from_utf8_lossy(&listing.stdout)
        .lines()
        .filter_map(|line| {
            let (pid, args) = line.trim_start().split_once(' ')?;
            (args.trim() == text).then(|| pid.to_owned())
        })
        .collect()
}

/// Whether a process with the command line `text` runs.
fn process_runs(text: &str) -> bool {
    !processes(text).is_empty()
}

fn cleanup(text: &str) {
    for pid in processes(text) {
        let _ = Command::new("kill").arg(pid).status();
    }
}

// Scenario: shell-commands > Shell program > Shell of the user
#[test]
fn the_command_runs_as_the_shell_with_c_and_the_text() {
    let dir = tempfile::tempdir().unwrap();
    let arguments = dir.path().join("arguments");
    let shell = dir.path().join("zsh");
    fs::write(
        &shell,
        format!(
            "#!/bin/sh\nfor argument in \"$@\"; do printf '%s\\n' \"$argument\" >> '{}'; done\nexec /bin/sh \"$@\"\n",
            arguments.display()
        ),
    )
    .unwrap();
    fs::set_permissions(&shell, fs::Permissions::from_mode(0o755)).unwrap();
    let runner = runner(Some(shell.to_str().unwrap()));

    let finished = run(&runner, "echo \"a b\" | wc -w", dir.path());

    assert_eq!(
        fs::read_to_string(&arguments).unwrap(),
        "-c\necho \"a b\" | wc -w\n"
    );
    assert_eq!(finished.output.trim(), "2");
}

// Scenario: shell-commands > Shell program > No shell variable
#[test]
fn without_the_shell_variable_the_program_is_bin_sh() {
    let runner = runner(None);

    let finished = run(&runner, "echo $0", Path::new("/"));

    assert_eq!(finished.output.trim(), "/bin/sh");
    assert_eq!(finished.exit, ShellExit::Code(0));
}

// Scenario: shell-commands > Shell program > Working directory
#[test]
fn the_process_runs_in_the_directory_of_the_run() {
    let dir = tempfile::tempdir().unwrap();
    let directory = dir.path().canonicalize().unwrap();

    let finished = run(&runner(None), "pwd", &directory);

    assert_eq!(finished.output.trim(), directory.to_str().unwrap());
}

#[test]
fn the_process_has_the_environment_of_lott() {
    let finished = run(&runner(None), "echo $PATH", Path::new("/"));

    assert_eq!(
        finished.output.trim(),
        std::env::var("PATH").unwrap_or_default()
    );
}

// Scenario: shell-commands > Streams and process group > Command that reads its input
#[test]
fn a_command_that_reads_its_input_ends_at_once() {
    let finished = run(&runner(None), "cat", Path::new("/"));

    assert_eq!(finished.exit, ShellExit::Code(0));
    assert!(finished.duration < Duration::from_secs(5));
}

// Scenario: shell-commands > Streams and process group > Output and error output
#[test]
fn output_and_error_output_keep_their_order() {
    let finished = run(
        &runner(None),
        "echo out; echo err >&2; echo end",
        Path::new("/"),
    );

    assert_eq!(finished.output, "out\nerr\nend\n");
}

// Scenario: shell-commands > Streams and process group > Command that tests for a terminal
#[test]
fn no_stream_of_the_process_is_a_terminal() {
    let finished = run(&runner(None), "test -t 1", Path::new("/"));
    assert_eq!(finished.exit, ShellExit::Code(1));
    let finished = run(&runner(None), "test -t 0 || test -t 2", Path::new("/"));
    assert_eq!(finished.exit, ShellExit::Code(1));
}

// Scenario: shell-commands > Interrupt of a command > Children of the command
#[test]
fn the_interrupt_reaches_the_children_of_the_command() {
    let runner = runner(None);
    let rx = start(&runner, 1, "sh -c 'sleep 60.1; true'", Path::new("/"));
    waits_for("the child runs", || process_runs("sleep 60.1"));

    runner.interrupt(1);

    let finished = finish(&rx).expect("the command ends");
    assert_eq!(finished.exit, ShellExit::Signal("SIGINT".to_owned()));
    waits_for("the child is gone", || !process_runs("sleep 60.1"));
}

#[test]
fn sigkill_ends_a_command_that_ignores_the_interrupt() {
    let runner = runner(None);
    let rx = start(&runner, 1, "trap '' INT; sleep 60.2", Path::new("/"));
    waits_for("the command runs", || process_runs("sleep 60.2"));

    runner.interrupt(1);
    std::thread::sleep(Duration::from_millis(300));
    assert!(process_runs("sleep 60.2"), "the interrupt did not stop it");
    runner.kill(1);

    let finished = finish(&rx).expect("the command ends");
    assert_eq!(finished.exit, ShellExit::Signal("SIGKILL".to_owned()));
    waits_for("the child is gone", || !process_runs("sleep 60.2"));
}

// Scenario: shell-commands > End of a command > Command with a background process
#[test]
fn a_background_process_does_not_hold_the_command() {
    let runner = runner(None);
    let started = Instant::now();

    let finished = run(&runner, "sleep 60.3 & echo started", Path::new("/"));

    assert_eq!(finished.output, "started\n");
    assert_eq!(finished.exit, ShellExit::Code(0));
    assert!(started.elapsed() < Duration::from_secs(10));
    assert!(process_runs("sleep 60.3"), "the background process stays");
    cleanup("sleep 60.3");
}

#[test]
fn each_command_that_runs_gets_sigkill_at_a_quit() {
    // `process_runs` sees each process of the machine, so the command line is the own one of this run.
    let sleep = format!("sleep 600.4{}", std::process::id());
    let runner = runner(None);
    let rx = start(&runner, 1, &sleep, Path::new("/"));
    waits_for("the command runs", || process_runs(&sleep));

    runner.kill_all();

    let finished = finish(&rx).expect("the command ends");
    assert_eq!(finished.exit, ShellExit::Signal("SIGKILL".to_owned()));
    waits_for("the process is gone", || !process_runs(&sleep));
}

#[test]
fn a_shell_that_does_not_exist_does_not_start() {
    let runner = runner(Some("/no/such/shell"));
    let rx = start(&runner, 1, "ls", Path::new("/"));

    let error = finish(&rx).err().expect("the shell does not start");

    assert!(error.contains("No such file or directory"), "{error}");
}

#[test]
fn a_command_has_no_time_limit_and_reports_its_duration() {
    let finished = run(&runner(None), "sleep 1.2", Path::new("/"));

    assert!(finished.duration >= Duration::from_millis(1200));
}

#[test]
fn bytes_that_are_not_utf8_arrive_unchanged() {
    let rx = start(&runner(None), 1, "printf 'a\\377b'", Path::new("/"));
    let mut bytes = Vec::new();
    loop {
        match rx.recv_timeout(WAIT).unwrap() {
            ShellEvent::Output { bytes: chunk, .. } => bytes.extend(chunk),
            ShellEvent::Ended { .. } => break,
            ShellEvent::NotStarted { error, .. } => panic!("{error}"),
        }
    }

    assert_eq!(bytes, b"a\xffb");
}

#[test]
fn a_background_process_that_keeps_writing_does_not_hold_the_command() {
    let dir = tempfile::tempdir().unwrap();
    let flag = dir.path().join("flag");
    fs::write(&flag, "").unwrap();
    let runner = runner(None);
    let started = Instant::now();

    let rx = start(
        &runner,
        1,
        &format!(
            "(while [ -e '{}' ]; do echo spam; done) & echo started",
            flag.display()
        ),
        dir.path(),
    );
    let mut output = Vec::new();
    let exit = loop {
        match rx.recv_timeout(WAIT).expect("the command ends") {
            ShellEvent::Output { bytes, .. } => output.extend(bytes),
            ShellEvent::Ended { exit, .. } => break exit,
            ShellEvent::NotStarted { error, .. } => panic!("{error}"),
        }
    };
    // The writer stops when its flag file goes.
    fs::remove_file(&flag).unwrap();

    assert_eq!(exit, ShellExit::Code(0));
    assert!(String::from_utf8_lossy(&output).contains("started\n"));
    assert!(started.elapsed() < Duration::from_secs(5));
}

#[test]
fn a_background_writer_stays_alive_after_the_command_ends() {
    let dir = tempfile::tempdir().unwrap();
    let flag = dir.path().join("flag");
    fs::write(&flag, "").unwrap();
    let alive = dir.path().join("alive");
    // The writer writes to the pipe until the flag goes, and then it leaves a
    // mark. A `SIGPIPE` would end it before the mark.
    let command = format!(
        "(while [ -e '{}' ]; do echo spam; sleep 0.05; done; touch '{}') & echo started",
        flag.display(),
        alive.display()
    );

    let finished = run(&runner(None), &command, dir.path());
    assert_eq!(finished.exit, ShellExit::Code(0));
    std::thread::sleep(Duration::from_millis(500));
    fs::remove_file(&flag).unwrap();

    waits_for("the writer lived to the end", || alive.exists());
}
