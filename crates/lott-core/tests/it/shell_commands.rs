//! The state rules of the `shell-commands` capability: shell mode, the start
//! of a command, the interrupt and the kill, the chips and the prompt.

use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime};

use lott_core::model::{
    ContentBlock, MessageKind, ReportedState, SessionEvent, SessionUpdate, StateReport,
    SubagentUpdate,
};
use lott_core::settings::Shell;
use lott_core::{
    AgentEvent, AgentFailure, Connection, Event, FailureKind, Key, KeyCode, ModelCommand,
    ProcessEnd, Settings, ShellEvent, ShellExit, ShellRequest, ShellState, State, action,
};

const SESSION: &str = "s1";

fn key(name: &str) -> Event {
    Event::Key(Key::parse(name).expect("valid key name"))
}

fn typed(state: &mut State, text: &str) {
    typed_at(state, text, Instant::now());
}

fn typed_at(state: &mut State, text: &str, at: Instant) {
    for c in text.chars() {
        state.update_at(Event::Key(Key::plain(KeyCode::Char(c))), at);
    }
}

fn session_event(event: SessionEvent) -> Event {
    Event::Agent(AgentEvent::Session(event))
}

fn update(update: SessionUpdate) -> Event {
    session_event(SessionEvent::Update {
        session: SESSION.into(),
        time: Some(SystemTime::UNIX_EPOCH),
        update,
    })
}

fn reported(state: ReportedState) -> Event {
    update(SessionUpdate::State(StateReport {
        state,
        stop_reason: None,
        background: None,
    }))
}

fn with_settings(settings: Settings) -> State {
    let mut state = State::new(settings, Vec::new());
    state.set_directory(PathBuf::from("/work/app"));
    state.update(Event::Agent(AgentEvent::Connected {
        name: "Fake Agent".into(),
    }));
    state.update(session_event(SessionEvent::Opened {
        id: SESSION.into(),
        cwd: PathBuf::from("/work/app"),
        additional_directories: Vec::new(),
    }));
    let _ = state.take_commands();
    state
}

fn session() -> State {
    with_settings(Settings::default())
}

fn labels(state: &State) -> Vec<String> {
    state.border_labels()
}

fn shell_shown(state: &State) -> bool {
    labels(state).iter().any(|label| label == "shell")
}

/// Type `!` and the command, and press `Enter`. Return the requests.
fn run_command(state: &mut State, command: &str) -> Vec<ShellRequest> {
    typed(state, "!");
    typed(state, command);
    state.update(key("enter"));
    state.take_shell_requests()
}

fn started_id(requests: &[ShellRequest]) -> u64 {
    match requests {
        [ShellRequest::Start { id, .. }] => *id,
        other => panic!("one start request expected, got {other:?}"),
    }
}

fn output(state: &mut State, id: u64, text: &str) {
    state.update(Event::Shell(ShellEvent::Output {
        id,
        bytes: text.as_bytes().to_vec(),
    }));
}

fn ended(state: &mut State, id: u64, exit: ShellExit) {
    state.update(Event::Shell(ShellEvent::Ended {
        id,
        exit,
        duration: Duration::from_millis(5),
    }));
}

/// Run a command that writes `text` and exits with `code`.
fn finished(state: &mut State, command: &str, text: &str, code: i32) -> u64 {
    let id = started_id(&run_command(state, command));
    if !text.is_empty() {
        output(state, id, text);
    }
    ended(state, id, ExitCode::of(code));
    id
}

struct ExitCode;

impl ExitCode {
    fn of(code: i32) -> ShellExit {
        ShellExit::Code(code)
    }
}

fn prompt_blocks(state: &mut State) -> Vec<String> {
    let prompts: Vec<Vec<ContentBlock>> = state
        .take_commands()
        .into_iter()
        .filter_map(|command| match command {
            ModelCommand::Prompt { content, .. } => Some(content),
            _ => None,
        })
        .collect();
    assert_eq!(prompts.len(), 1, "one prompt expected");
    prompts[0]
        .iter()
        .map(|block| match block {
            ContentBlock::Text(text) => text.clone(),
            other => panic!("a text block expected, got {other:?}"),
        })
        .collect()
}

fn item(state: &State, id: u64) -> lott_core::ShellCommand {
    state
        .visible()
        .and_then(|session| session.shell_command(id))
        .expect("the command has an item")
        .clone()
}

fn no_session() -> State {
    State::default()
}

// Scenario: shell-commands > Shell setting > Shell commands turned off
#[test]
fn with_shell_off_the_exclamation_mark_is_text_and_no_process_starts() {
    let mut state = with_settings(Settings {
        shell: Shell {
            enabled: false,
            ..Shell::default()
        },
        ..Settings::default()
    });

    typed(&mut state, "!ls");
    state.update(key("enter"));

    assert!(state.take_shell_requests().is_empty());
    let blocks = prompt_blocks(&mut state);
    assert_eq!(blocks, vec!["!ls".to_owned()]);
}

// Scenario: shell-commands > Start of shell mode > Exclamation mark in an empty draft
#[test]
fn exclamation_mark_in_an_empty_draft_starts_shell_mode() {
    let mut state = session();

    typed(&mut state, "!");
    typed(&mut state, "ls");

    assert_eq!(state.draft(), "ls");
    assert!(shell_shown(&state));
}

// Scenario: shell-commands > Start of shell mode > Exclamation mark in a draft with text
#[test]
fn exclamation_mark_in_a_draft_with_text_is_a_character() {
    let mut state = session();

    typed(&mut state, "wow!");

    assert_eq!(state.draft(), "wow!");
    assert!(!shell_shown(&state));
}

// Scenario: shell-commands > Where shell mode can start > No visible session
#[test]
fn with_no_session_the_exclamation_mark_shows_a_footer_message() {
    let mut state = no_session();

    typed(&mut state, "!");

    assert_eq!(state.footer_message(), Some("There is no session"));
    assert_eq!(state.draft(), "");
    assert!(!shell_shown(&state));
}

// Scenario: shell-commands > Where shell mode can start > Agent exited
#[test]
fn a_command_runs_after_the_agent_exited() {
    let mut state = session();
    state.update(Event::Agent(AgentEvent::Failed(AgentFailure {
        kind: FailureKind::Exit(ProcessEnd::Status(1)),
        error_output: Vec::new(),
    })));
    assert!(matches!(state.connection(), Connection::Failed(_)));

    let requests = run_command(&mut state, "echo hi");
    let id = started_id(&requests);
    output(&mut state, id, "hi\n");

    let command = item(&state, id);
    assert_eq!(command.command, "echo hi");
    assert_eq!(command.full_text(), "hi");
}

// Scenario: shell-commands > Where shell mode can start > Child view
#[test]
fn a_child_view_starts_no_command() {
    let mut state = session();
    state.update(update(SessionUpdate::Subagent(Box::new(SubagentUpdate {
        session: "c1".into(),
        ..SubagentUpdate::default()
    }))));
    state.set_child_view(Some("c1".into()));

    typed(&mut state, "!ls");
    state.update(key("enter"));

    assert!(state.take_shell_requests().is_empty());
}

// Scenario: shell-commands > Leave shell mode > Backspace in an empty shell draft
#[test]
fn backspace_in_an_empty_shell_draft_leaves_shell_mode() {
    let mut state = session();
    typed(&mut state, "!");
    assert!(shell_shown(&state));

    state.update(key("backspace"));

    assert!(!shell_shown(&state));
}

// Scenario: shell-commands > Leave shell mode > Esc keeps the text
#[test]
fn esc_leaves_shell_mode_and_keeps_the_text() {
    let mut state = session();
    state.update(update(SessionUpdate::State(StateReport {
        state: ReportedState::Running,
        stop_reason: None,
        background: None,
    })));
    let _ = state.take_commands();
    typed(&mut state, "!ls");

    state.update(key("esc"));

    assert!(!shell_shown(&state));
    assert_eq!(state.draft(), "ls");
    assert!(
        !state
            .take_commands()
            .iter()
            .any(|command| matches!(command, ModelCommand::Interrupt(_)))
    );
}

// Scenario: shell-commands > Leave shell mode > Ctrl+C in an empty shell draft
#[test]
fn ctrl_c_in_an_empty_shell_draft_leaves_shell_mode() {
    let mut state = session();
    typed(&mut state, "!");

    state.update(key("ctrl+c"));

    assert!(!shell_shown(&state));
    assert!(!state.quit_hint());
}

// Scenario: shell-commands > Leave shell mode > Mode after a command starts
#[test]
fn shell_mode_ends_when_a_command_starts() {
    let mut state = session();
    let _ = run_command(&mut state, "ls");

    typed(&mut state, "hello");

    assert_eq!(state.draft(), "hello");
    assert!(!shell_shown(&state));
}

// Scenario: shell-commands > Run the draft as a command > Run a command
#[test]
fn enter_in_shell_mode_runs_the_draft_and_sends_no_prompt() {
    let mut state = session();

    let requests = run_command(&mut state, "echo hi");

    assert_eq!(
        requests,
        vec![ShellRequest::Start {
            id: 1,
            command: "echo hi".to_owned(),
            directory: PathBuf::from("/work/app"),
        }]
    );
    assert!(state.take_commands().is_empty());
    assert_eq!(state.draft(), "");
}

// Scenario: shell-commands > Run the draft as a command > Empty command
#[test]
fn an_empty_shell_draft_starts_nothing() {
    let mut state = session();
    typed(&mut state, "!");

    state.update(key("enter"));

    assert!(state.take_shell_requests().is_empty());
    assert!(shell_shown(&state));
}

// Scenario: shell-commands > Composer features in shell mode > Slash in shell mode
#[test]
fn a_slash_in_shell_mode_is_a_character_with_no_popup() {
    let mut state = session();
    typed(&mut state, "!");

    typed(&mut state, "/usr/bin/true");

    assert_eq!(state.draft(), "/usr/bin/true");
    assert!(state.slash_list().is_none());
}

// Scenario: shell-commands > Composer features in shell mode > At sign in shell mode
#[test]
fn an_at_sign_in_shell_mode_opens_no_mention_popup() {
    let mut state = session();
    typed(&mut state, "!");

    typed(&mut state, "git show @");

    assert!(state.mention_list().is_none());
    assert!(state.take_index_requests().is_empty());
    assert_eq!(state.draft(), "git show @");
}

// Scenario: shell-commands > Composer features in shell mode > Dropped file in shell mode
#[test]
fn a_dropped_path_in_shell_mode_is_text() {
    let mut state = session();
    typed(&mut state, "!");

    state.update(Event::Paste("/work/app/src/main.rs".to_owned()));

    assert_eq!(state.draft(), "/work/app/src/main.rs");
    assert!(state.take_paste_request().is_none());
}

// Scenario: shell-commands > Composer features in shell mode > Suggestion in shell mode
#[test]
fn shell_mode_shows_its_placeholder_and_no_suggestion() {
    let mut state = session();
    state.update(update(SessionUpdate::Suggestions(vec![vec![
        ContentBlock::Text("Run the tests".into()),
    ]])));
    assert_eq!(state.placeholder().as_deref(), Some("Run the tests"));

    typed(&mut state, "!");

    assert_eq!(state.placeholder().as_deref(), Some("Run a shell command"));
    assert_eq!(state.suggestion(), None);
}

#[test]
fn paste_image_is_unavailable_in_shell_mode() {
    let mut state = session();
    typed(&mut state, "!");

    state.update(Event::Run(action::action("prompt.paste_image").unwrap()));

    assert!(!state.take_clipboard_image_request());
    assert_eq!(state.footer_message(), Some("No images in shell mode"));
}

// Scenario: shell-commands > Shell history > Entry of a command
#[test]
fn a_started_command_is_a_shell_history_entry() {
    let mut state = session();

    let _ = run_command(&mut state, "make test");

    let last = state.history().entries().last().expect("an entry");
    assert_eq!(last.kind, "shell");
    assert_eq!(last.text, "make test");
}

// Scenario: shell-commands > Shell history > Up in shell mode
#[test]
fn up_in_shell_mode_steps_through_shell_entries() {
    let mut state = session();
    typed(&mut state, "fix it");
    state.update(key("enter"));
    let _ = state.take_commands();
    state.update(reported_idle());
    let _ = run_command(&mut state, "make test");

    typed(&mut state, "!");
    state.update(key("up"));

    assert_eq!(state.draft(), "make test");
}

fn reported_idle() -> Event {
    reported(ReportedState::Idle)
}

// Scenario: shell-commands > Shell history > Up outside shell mode
#[test]
fn up_outside_shell_mode_skips_shell_entries() {
    let mut state = session();
    typed(&mut state, "fix it");
    state.update(key("enter"));
    let _ = state.take_commands();
    state.update(reported_idle());
    let _ = run_command(&mut state, "make test");

    state.update(key("up"));

    assert_eq!(state.draft(), "fix it");
}

// Scenario: shell-commands > Shell mode in the stash > Stash a shell draft
#[test]
fn the_stash_keeps_the_shell_mode_of_a_draft() {
    let mut state = session();
    typed(&mut state, "!make test");

    state.update(key("ctrl+s"));
    assert!(!shell_shown(&state));
    assert_eq!(state.draft(), "");
    state.update(key("ctrl+s"));

    assert_eq!(state.draft(), "make test");
    assert!(shell_shown(&state));
}

#[test]
fn the_command_runs_in_the_directory_of_the_run() {
    let mut state = session();

    let requests = run_command(&mut state, "pwd");

    assert!(matches!(
        &requests[..],
        [ShellRequest::Start { directory, .. }] if directory == &PathBuf::from("/work/app")
    ));
}

// Scenario: shell-commands > One command for each session > Second command
#[test]
fn a_second_command_waits_while_one_runs() {
    let mut state = session();
    let _ = run_command(&mut state, "sleep 60");

    typed(&mut state, "!ls");
    state.update(key("enter"));

    assert_eq!(state.footer_message(), Some("A command still runs"));
    assert_eq!(state.draft(), "ls");
    assert!(shell_shown(&state));
    assert!(state.take_shell_requests().is_empty());
}

// Scenario: shell-commands > Commands and the agent > Command during a turn
#[test]
fn a_command_starts_while_the_agent_works_and_leaves_the_turn_alone() {
    let mut state = session();
    state.update(reported(ReportedState::Running));
    let _ = state.take_commands();

    let id = started_id(&run_command(&mut state, "echo hi"));
    output(&mut state, id, "hi\n");

    assert_eq!(item(&state, id).full_text(), "hi");
    assert!(state.take_commands().is_empty());
    assert_ne!(
        state.visible().map(|session| session.activity()),
        Some(lott_core::model::Activity::Idle)
    );
}

// Scenario: shell-commands > Commands and the agent > Prompt during a command
#[test]
fn a_prompt_goes_out_while_a_command_runs() {
    let mut state = session();
    let _ = run_command(&mut state, "sleep 60");

    typed(&mut state, "hello");
    state.update(key("enter"));

    assert_eq!(prompt_blocks(&mut state), vec!["hello".to_owned()]);
    assert!(state.take_shell_requests().is_empty());
    assert!(state.visible().unwrap().running_shell().is_some());
}

#[test]
fn a_command_of_a_session_that_is_not_visible_continues_to_update() {
    let mut state = session();
    let id = started_id(&run_command(&mut state, "echo hi"));
    state.update(Event::Run(action::action("session.new").unwrap()));
    assert_ne!(state.visible().unwrap().id.0.as_str(), SESSION);

    output(&mut state, id, "late\n");

    let command = state
        .sessions()
        .get(&SESSION.into())
        .and_then(|session| session.shell_command(id))
        .unwrap();
    assert_eq!(command.full_text(), "late");
}

// Scenario: shell-commands > Interrupt of a command > Esc stops a command
#[test]
fn esc_sends_sigint_to_the_command_and_no_cancel() {
    let mut state = session();
    state.update(reported(ReportedState::Running));
    let _ = state.take_commands();
    let id = started_id(&run_command(&mut state, "sleep 60"));

    state.update(key("esc"));

    assert_eq!(
        state.take_shell_requests(),
        vec![ShellRequest::Interrupt(id)]
    );
    assert!(state.take_commands().is_empty());
    ended(&mut state, id, ShellExit::Signal("SIGINT".to_owned()));
    assert_eq!(
        item(&state, id).state,
        ShellState::Signaled("SIGINT".to_owned())
    );
}

// Scenario: shell-commands > Interrupt of a command > Ctrl+C with a draft
#[test]
fn ctrl_c_interrupts_the_command_and_keeps_the_draft() {
    let mut state = session();
    let id = started_id(&run_command(&mut state, "sleep 60"));
    typed(&mut state, "abc");

    state.update(key("ctrl+c"));

    assert_eq!(
        state.take_shell_requests(),
        vec![ShellRequest::Interrupt(id)]
    );
    assert_eq!(state.draft(), "abc");
    assert!(state.exit().is_none());
}

#[test]
fn sigkill_follows_after_two_seconds() {
    let mut state = session();
    let t0 = Instant::now();
    typed_at(&mut state, "!trap '' INT; sleep 60", t0);
    state.update_at(key("enter"), t0);
    let id = started_id(&state.take_shell_requests());

    state.update_at(key("esc"), t0);
    assert_eq!(
        state.take_shell_requests(),
        vec![ShellRequest::Interrupt(id)]
    );
    assert!(
        state
            .deadline()
            .is_some_and(|at| at <= t0 + Duration::from_secs(2))
    );
    state.update_at(Event::Tick, t0 + Duration::from_millis(1999));
    assert!(state.take_shell_requests().is_empty());
    state.update_at(Event::Tick, t0 + Duration::from_secs(2));

    assert_eq!(state.take_shell_requests(), vec![ShellRequest::Kill(id)]);
    ended(&mut state, id, ShellExit::Signal("SIGKILL".to_owned()));
    assert_eq!(
        item(&state, id).state,
        ShellState::Signaled("SIGKILL".to_owned())
    );
}

// Scenario: shell-commands > Kill of a command > Second Esc
#[test]
fn a_second_esc_sends_sigkill_at_once() {
    let mut state = session();
    let t0 = Instant::now();
    typed_at(&mut state, "!trap '' INT; sleep 60", t0);
    state.update_at(key("enter"), t0);
    let id = started_id(&state.take_shell_requests());

    state.update_at(key("esc"), t0);
    state.update_at(key("esc"), t0 + Duration::from_millis(900));

    assert_eq!(
        state.take_shell_requests(),
        vec![ShellRequest::Interrupt(id), ShellRequest::Kill(id)]
    );
}

// Scenario: shell-commands > Shell chip > Chip of a short command
#[test]
fn an_ended_command_adds_its_chip() {
    let mut state = session();

    finished(&mut state, "git status", "", 0);

    assert_eq!(state.shell_chips(), vec!["[Shell: git status]".to_owned()]);
}

// Scenario: shell-commands > Shell chip > Chip of a long command
#[test]
fn a_long_command_shows_30_characters_and_an_ellipsis_in_its_chip() {
    let mut state = session();

    finished(&mut state, &"a".repeat(50), "", 0);

    assert_eq!(
        state.shell_chips(),
        vec![format!("[Shell: {}\u{2026}]", "a".repeat(30))]
    );
}

// Scenario: shell-commands > Shell chip > Two commands
#[test]
fn two_commands_show_two_chips_oldest_first() {
    let mut state = session();

    finished(&mut state, "echo 1", "1\n", 0);
    finished(&mut state, "echo 2", "2\n", 0);

    assert_eq!(
        state.shell_chips(),
        vec!["[Shell: echo 1]".to_owned(), "[Shell: echo 2]".to_owned()]
    );
}

#[test]
fn a_shell_that_did_not_start_makes_no_chip() {
    let mut state = session();
    let id = started_id(&run_command(&mut state, "ls"));

    state.update(Event::Shell(ShellEvent::NotStarted {
        id,
        error: "No such file or directory (os error 2)".to_owned(),
    }));

    assert_eq!(
        item(&state, id).state,
        ShellState::NotStarted("No such file or directory (os error 2)".to_owned())
    );
    assert!(state.shell_chips().is_empty());
}

// Scenario: shell-commands > Shell chips and the draft > Slash list with a shell chip
#[test]
fn a_shell_chip_does_not_stop_the_slash_list() {
    let mut state = session();
    finished(&mut state, "ls", "", 0);

    typed(&mut state, "/");

    assert!(state.slash_list().is_some());
}

// Scenario: shell-commands > Shell chips and the draft > Remove a chip
#[test]
fn backspace_at_the_start_removes_the_newest_chip() {
    let mut state = session();
    finished(&mut state, "echo 1", "", 0);
    finished(&mut state, "echo 2", "", 0);

    state.update(key("backspace"));

    assert_eq!(state.shell_chips(), vec!["[Shell: echo 1]".to_owned()]);
}

// Scenario: shell-commands > Shell chips and the draft > Chip across a clear
#[test]
fn a_clear_of_the_draft_keeps_the_chips() {
    let mut state = session();
    finished(&mut state, "ls", "", 0);
    typed(&mut state, "abc");

    state.update(key("ctrl+c"));

    assert_eq!(state.draft(), "");
    assert_eq!(state.shell_chips(), vec!["[Shell: ls]".to_owned()]);
}

// Scenario: shell-commands > Shell output in the prompt > Prompt after a command
#[test]
fn the_next_prompt_starts_with_the_output_of_the_command() {
    let mut state = session();
    finished(&mut state, "echo hi", "hi\n", 0);

    typed(&mut state, "explain");
    state.update(key("enter"));

    assert_eq!(
        prompt_blocks(&mut state),
        vec![
            "Shell command: echo hi\nExit status: 0\n```\nhi\n```".to_owned(),
            "explain".to_owned()
        ]
    );
    assert!(state.shell_chips().is_empty());
}

// Scenario: shell-commands > Shell output in the prompt > Command that a signal ended
#[test]
fn the_status_of_a_signalled_command_is_its_signal() {
    let mut state = session();
    let id = started_id(&run_command(&mut state, "sleep 60"));
    state.update(key("esc"));
    ended(&mut state, id, ShellExit::Signal("SIGINT".to_owned()));

    typed(&mut state, "why");
    state.update(key("enter"));

    let blocks = prompt_blocks(&mut state);
    assert!(blocks[0].lines().nth(1) == Some("Exit status: signal SIGINT"));
}

// Scenario: shell-commands > Shell output in the prompt > Client command keeps the chips
#[test]
fn a_client_command_keeps_the_chips() {
    let mut state = session();
    finished(&mut state, "ls", "", 0);

    typed(&mut state, "/sessions");
    state.update(key("enter"));

    assert_eq!(state.shell_chips(), vec!["[Shell: ls]".to_owned()]);
}

// Scenario: shell-commands > Fence of the attached output > Output with a code fence
#[test]
fn the_fence_is_one_backtick_longer_than_the_longest_run() {
    let mut state = session();
    finished(&mut state, "cat README", "a\n```\nb\n", 0);

    typed(&mut state, "go");
    state.update(key("enter"));

    let blocks = prompt_blocks(&mut state);
    assert_eq!(
        blocks[0],
        "Shell command: cat README\nExit status: 0\n````\na\n```\nb\n````"
    );
}

// Scenario: shell-commands > Fence of the attached output > Attached command with no output
#[test]
fn a_command_with_no_output_attaches_no_output_text() {
    let mut state = session();
    finished(&mut state, "true", "", 0);

    typed(&mut state, "next");
    state.update(key("enter"));

    let blocks = prompt_blocks(&mut state);
    assert_eq!(
        blocks[0],
        "Shell command: true\nExit status: 0\n(no output)"
    );
}

// Scenario: shell-commands > Size of the attached output > Output over the limit
#[test]
fn output_over_the_limit_is_cut_to_its_last_characters() {
    let mut state = session();
    let id = started_id(&run_command(&mut state, "yes"));
    let text: String = (0..50_000u32)
        .map(|n| char::from(b'a' + u8::try_from(n % 26).unwrap()))
        .collect();
    output(&mut state, id, &text);
    ended(&mut state, id, ShellExit::Code(0));

    typed(&mut state, "go");
    state.update(key("enter"));

    let blocks = prompt_blocks(&mut state);
    let mut lines = blocks[0].lines();
    assert_eq!(lines.nth(3), Some("[output cut]"));
    let kept = lines.next().unwrap();
    assert_eq!(kept.chars().count(), 30_000);
    assert_eq!(kept, &text[20_000..]);
    assert!(blocks[0].len() < 30_200);
}

// Scenario: shell-commands > Size of the attached output > Colour in attached output
#[test]
fn attached_output_has_no_colour_sequence() {
    let mut state = session();
    finished(&mut state, "printf ok", "\x1b[32mok\x1b[0m\n", 0);

    typed(&mut state, "go");
    state.update(key("enter"));

    let blocks = prompt_blocks(&mut state);
    assert!(blocks[0].contains("\nok\n"));
    assert!(!blocks[0].contains('\u{1b}'));
}

// Scenario: shell-commands > Command that runs at the submit > Prompt during a long command
#[test]
fn a_running_command_is_not_part_of_the_prompt_and_adds_its_chip_at_its_end() {
    let mut state = session();
    let id = started_id(&run_command(&mut state, "sleep 60"));

    typed(&mut state, "hello");
    state.update(key("enter"));
    assert_eq!(prompt_blocks(&mut state), vec!["hello".to_owned()]);
    assert!(state.shell_chips().is_empty());
    ended(&mut state, id, ShellExit::Code(0));

    assert_eq!(state.shell_chips(), vec!["[Shell: sleep 60]".to_owned()]);
}

// Scenario: shell-commands > Attach turned off > No chip
#[test]
fn with_attach_off_a_command_adds_no_chip() {
    let mut state = with_settings(Settings {
        shell: Shell {
            attach_output: false,
            ..Shell::default()
        },
        ..Settings::default()
    });

    finished(&mut state, "echo hi", "hi\n", 0);
    assert!(state.shell_chips().is_empty());
    typed(&mut state, "explain");
    state.update(key("enter"));

    assert_eq!(prompt_blocks(&mut state), vec!["explain".to_owned()]);
}

// Scenario: shell-commands > Commands at a quit and at a close > Close of the session
#[test]
fn closing_a_session_kills_its_command() {
    let mut state = session();
    let id = started_id(&run_command(&mut state, "sleep 600"));

    state.update(session_event(SessionEvent::Closed { id: SESSION.into() }));

    assert_eq!(state.take_shell_requests(), vec![ShellRequest::Kill(id)]);
}

// Scenario: shell-commands > Shell commands stay local > Nothing on the wire
#[test]
fn a_command_and_its_end_send_nothing_to_the_agent() {
    let mut state = session();

    let id = started_id(&run_command(&mut state, "echo hi"));
    output(&mut state, id, "hi\n");
    ended(&mut state, id, ShellExit::Code(0));

    assert!(state.take_commands().is_empty());
}

// Scenario: shell-commands > Shell commands stay local > User removes the chip
#[test]
fn a_removed_chip_is_not_in_the_prompt() {
    let mut state = session();
    finished(&mut state, "cat secrets.txt", "secret\n", 0);
    state.update(key("backspace"));

    typed(&mut state, "hello");
    state.update(key("enter"));

    assert_eq!(prompt_blocks(&mut state), vec!["hello".to_owned()]);
}

// Scenario: shell-commands > Only the user starts a command > Agent message with a command
#[test]
fn agent_text_starts_no_command() {
    let mut state = session();

    state.update(update(SessionUpdate::MessageChunk {
        kind: MessageKind::Agent,
        id: None,
        block: ContentBlock::Text("!rm -rf build".into()),
    }));

    assert!(state.take_shell_requests().is_empty());
    assert!(!shell_shown(&state));
}

// Scenario: shell-commands > Only the user starts a command > Suggestion with an exclamation mark
#[test]
fn a_suggestion_with_an_exclamation_mark_is_a_prompt() {
    let mut state = session();
    state.update(update(SessionUpdate::Suggestions(vec![vec![
        ContentBlock::Text("!rm -rf build".into()),
    ]])));

    state.update(key("tab"));
    state.update(key("enter"));

    assert!(state.take_shell_requests().is_empty());
    assert_eq!(prompt_blocks(&mut state), vec!["!rm -rf build".to_owned()]);
}

// Scenario: shell-commands > Only the user starts a command > Pasted command
#[test]
fn a_pasted_command_starts_no_shell_mode() {
    let mut state = session();

    state.update(Event::Paste("!ls\n".to_owned()));

    assert!(state.take_shell_requests().is_empty());
    assert!(!shell_shown(&state));
}

// Scenario: shell-commands > Kept output > Output of 3 MiB
#[test]
fn only_the_last_mebibyte_of_output_stays() {
    let mut state = session();
    let id = started_id(&run_command(&mut state, "seq 1 400000"));
    // 3 MiB of lines: three chunks of 1 MiB, each of 65 536 lines of 16 bytes.
    let chunk: String = (0..65_536).map(|n| format!("line {n:010}\n")).collect();
    assert_eq!(chunk.len(), 1 << 20);
    let mut last = String::new();
    for n in 0..3 {
        last = format!("chunk {n}\n");
        output(&mut state, id, &chunk);
        output(&mut state, id, &last);
    }
    ended(&mut state, id, ShellExit::Code(0));

    let text = item(&state, id).full_text();
    assert_eq!(text.lines().next(), Some("\u{2026} earlier output dropped"));
    assert_eq!(text.lines().last(), Some(last.trim_end()));
    assert!(text.len() <= (1 << 20) + 200);
}

// A quit confirmation counts a command that runs as work.
#[test]
fn a_quit_asks_while_a_command_runs() {
    let mut state = session();
    let _ = run_command(&mut state, "sleep 60");

    state.update(Event::Run(action::action("app.quit").unwrap()));

    assert!(state.exit().is_none());
}

#[test]
fn a_command_that_starts_during_the_setup_stays_after_it() {
    let mut state = session();
    state.update(Event::Run(action::action("session.new").unwrap()));
    let local = lott_core::model::LocalId(2);
    let id = started_id(&run_command(&mut state, "echo hi"));
    state.update(session_event(SessionEvent::Started {
        local,
        id: "s2".into(),
        cwd: PathBuf::from("/work/app"),
        additional_directories: Vec::new(),
        config_options: Vec::new(),
    }));

    output(&mut state, id, "hi\n");
    ended(&mut state, id, ShellExit::Code(0));

    assert_eq!(state.visible().unwrap().id.0.as_str(), "s2");
    assert_eq!(item(&state, id).full_text(), "hi");
    assert_eq!(state.shell_chips(), vec!["[Shell: echo hi]".to_owned()]);
}

#[test]
fn a_setting_above_30000_and_many_commands_stay_within_30000_characters() {
    let mut state = with_settings(Settings {
        shell: Shell {
            attach_max_chars: 100_000,
            ..Shell::default()
        },
        ..Settings::default()
    });
    for name in ["first", "second"] {
        let id = started_id(&run_command(&mut state, name));
        output(&mut state, id, &"q".repeat(20_000));
        ended(&mut state, id, ShellExit::Code(0));
    }

    typed(&mut state, "go");
    state.update(key("enter"));

    let blocks = prompt_blocks(&mut state);
    let x_total: usize = blocks.iter().map(|b| b.matches('q').count()).sum();
    assert_eq!(x_total, 30_000);
    assert!(blocks[0].contains("Shell command: first"));
    assert!(blocks[1].contains("Shell command: second"));
    // The newest command keeps all its output. The older one keeps the last
    // part that is left of the budget, and marks the cut.
    assert_eq!(blocks[1].matches('q').count(), 20_000);
    assert!(!blocks[1].contains("[output cut]"));
    assert_eq!(blocks[0].matches('q').count(), 10_000);
    assert!(blocks[0].contains("```\n[output cut]\n"));
}

#[test]
fn the_setting_limits_each_command_before_the_total_limit() {
    let mut state = with_settings(Settings {
        shell: Shell {
            attach_max_chars: 1_000,
            ..Shell::default()
        },
        ..Settings::default()
    });
    for name in ["first", "second"] {
        let id = started_id(&run_command(&mut state, name));
        output(&mut state, id, &"q".repeat(1_000));
        ended(&mut state, id, ShellExit::Code(0));
    }

    typed(&mut state, "go");
    state.update(key("enter"));

    let blocks = prompt_blocks(&mut state);
    for block in &blocks[..2] {
        assert_eq!(block.matches('q').count(), 1_000);
        assert!(!block.contains("[output cut]"));
    }
}

#[test]
fn a_running_command_keeps_exactly_the_last_mebibyte() {
    let mut state = session();
    let id = started_id(&run_command(&mut state, "yes"));
    let chunk = "a".repeat(1 << 19);
    for _ in 0..3 {
        output(&mut state, id, &chunk);
    }
    output(&mut state, id, "\nend\n");

    // The command still runs, 1.5 MiB and a bit have come.
    let command = item(&state, id);
    assert!(command.running());
    let text = command.full_text();
    let mut lines = text.lines();
    assert_eq!(lines.next(), Some("\u{2026} earlier output dropped"));
    // A newline near the end does not cost the long partial line.
    let kept_line = lines.next().unwrap();
    assert_eq!(kept_line.len(), (1 << 20) - "\nend\n".len());
    assert_eq!(lines.next(), Some("end"));
}

#[test]
fn a_command_that_ends_while_the_mentions_resolve_waits_for_the_next_prompt() {
    let mut state = session();
    let id = started_id(&run_command(&mut state, "sleep 60"));
    state.insert_chip(lott_core::Chip::mention_entry(
        "a.rs",
        PathBuf::from("/work/app/a.rs"),
        false,
    ));
    state.update(key("enter"));
    let pending = state.take_pending_prompt().expect("the mention waits");

    // The command ends before the host resolved the mention.
    ended(&mut state, id, ShellExit::Code(0));
    state.update(Event::PromptResolved(Box::new(lott_core::ResolvedPrompt {
        session: pending.session,
        draft: pending.draft,
        resolutions: vec![lott_core::MentionResolution::NotFound],
    })));

    let blocks = state
        .take_commands()
        .into_iter()
        .find_map(|command| match command {
            ModelCommand::Prompt { content, .. } => Some(content),
            _ => None,
        });
    let text = format!("{blocks:?}");
    assert!(!text.contains("Shell command"), "{text}");
    assert_eq!(state.shell_chips(), vec!["[Shell: sleep 60]".to_owned()]);
}

#[test]
fn a_prompt_queued_in_a_starting_session_carries_the_chip() {
    let mut state = session();
    state.update(Event::Run(action::action("session.new").unwrap()));
    let local = lott_core::model::LocalId(2);
    let id = started_id(&run_command(&mut state, "echo hi"));
    output(&mut state, id, "hi\n");
    ended(&mut state, id, ShellExit::Code(0));

    // The session is still starting. The prompt waits in its queue.
    typed(&mut state, "explain");
    state.update(key("enter"));
    assert!(state.shell_chips().is_empty());
    state.update(session_event(SessionEvent::Started {
        local,
        id: "s2".into(),
        cwd: PathBuf::from("/work/app"),
        additional_directories: Vec::new(),
        config_options: Vec::new(),
    }));

    let text = format!("{:?}", state.take_commands());
    assert!(text.contains("Shell command: echo hi"), "{text}");
    assert!(text.contains("explain"), "{text}");
}
