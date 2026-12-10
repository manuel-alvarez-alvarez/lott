//! State and layout tests of the `permissions` capability: the dialog, its
//! rows, its keys, the key guard, the queue and the answer. The wire rules
//! have their tests in `lott-acp`.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime};

use lott_core::model::{
    ContentBlock, Diff, Field, Location, OptionKind, PendingRequest, PermissionOption,
    ReportedState, RequestDetails, RequestKind, SessionEvent, SessionUpdate, StateReport,
    SubagentUpdate, TerminalExit, TerminalUpdate, ToolCallUpdate, ToolContent,
};
use lott_core::settings::NotifyEvent;
use lott_core::shell::{Dialog, Focus, Overlay};
use lott_core::{AgentEvent, Event, Key, ModelCommand, Settings, State};

fn opt(id: &str, name: &str, kind: OptionKind) -> PermissionOption {
    PermissionOption {
        id: id.into(),
        name: name.into(),
        kind,
    }
}

fn yes_no() -> Vec<PermissionOption> {
    vec![
        opt("yes", "Yes", OptionKind::AllowOnce),
        opt("no", "No", OptionKind::RejectOnce),
    ]
}

struct Rig {
    state: State,
    base: Instant,
}

impl Rig {
    fn new() -> Rig {
        Rig::sized(80, 24)
    }

    fn sized(columns: u16, rows: u16) -> Rig {
        let mut settings = Settings::default();
        settings.transcript.detail = lott_core::settings::Detail::Compact;
        Rig::with(settings, columns, rows)
    }

    fn with(mut settings: Settings, columns: u16, rows: u16) -> Rig {
        settings.ui.animations = false;
        let base = Instant::now();
        let mut state = State::new(settings, Vec::new());
        state.update_at(Event::Resize { columns, rows }, base);
        state.update_at(
            Event::Agent(AgentEvent::Session(SessionEvent::Opened {
                id: "s1".into(),
                cwd: PathBuf::from("/work"),
                additional_directories: Vec::new(),
            })),
            base,
        );
        Rig { state, base }
    }

    fn at(&self, ms: u64) -> Instant {
        self.base + Duration::from_millis(ms)
    }

    fn send(&mut self, event: Event, ms: u64) {
        self.state.update_at(event, self.at(ms));
    }

    fn key(&mut self, name: &str, ms: u64) {
        self.send(Event::Key(Key::parse(name).expect("a key name")), ms);
    }

    fn update_for(&mut self, session: &str, update: SessionUpdate, ms: u64) {
        let event = Event::Agent(AgentEvent::Session(SessionEvent::Update {
            session: session.into(),
            time: Some(SystemTime::UNIX_EPOCH),
            update,
        }));
        self.send(event, ms);
    }

    fn update(&mut self, update: SessionUpdate) {
        self.update_for("s1", update, 0);
    }

    fn call(&mut self, call: ToolCallUpdate) {
        self.update(SessionUpdate::ToolCall(Box::new(call)));
    }

    fn titled(&mut self, id: &str, title: &str) {
        self.call(ToolCallUpdate {
            id: id.into(),
            title: Field::Value(title.into()),
            ..ToolCallUpdate::default()
        });
    }

    fn ask_for(&mut self, session: &str, id: &str, call: &str, options: Vec<PermissionOption>) {
        self.update_for(
            session,
            SessionUpdate::RequestWaiting(PendingRequest {
                id: id.into(),
                kind: RequestKind::Permission {
                    tool_call: Some(call.into()),
                    options,
                    details: None,
                },
            }),
            0,
        );
    }

    /// A request of `s1` for the tool call `call`, which has a title.
    fn ask(&mut self, id: &str, call: &str, options: Vec<PermissionOption>) {
        self.titled(call, "Run it");
        self.ask_for("s1", id, call, options);
    }

    fn ask_v2(&mut self, id: &str, details: RequestDetails, options: Vec<PermissionOption>) {
        self.update(SessionUpdate::RequestWaiting(PendingRequest {
            id: id.into(),
            kind: RequestKind::Permission {
                tool_call: None,
                options,
                details: Some(Box::new(details)),
            },
        }));
    }

    /// The title row of the band, then the rows under it.
    fn lines(&self) -> Vec<String> {
        self.state
            .permission_layout()
            .map(|layout| {
                let mut lines = vec![layout.title.clone()];
                lines.extend(layout.lines());
                lines
            })
            .unwrap_or_default()
    }

    /// The text of the first row of the selected option.
    fn selected(&self) -> String {
        let layout = self.state.permission_layout().expect("a dialog");
        let row = *layout.planes.first().expect("a selected row");
        layout.lines()[row].clone()
    }

    /// The hints of the footer, as the footer shows them.
    fn hints(&self) -> String {
        self.state
            .permission_layout()
            .map(|layout| lott_core::join_hints(&layout.hints))
            .unwrap_or_default()
    }

    /// The index of the first row that starts with `text`.
    fn row(&self, text: &str) -> usize {
        let lines = self.lines();
        lines
            .iter()
            .position(|line| line.starts_with(text))
            .unwrap_or_else(|| panic!("no row {text:?} in {lines:#?}"))
    }

    fn open(&self) -> bool {
        self.state.permission_layout().is_some()
    }

    /// The `AnswerPermission` commands that the state gave.
    fn answers(&mut self) -> Vec<(String, Option<String>)> {
        self.state
            .take_commands()
            .into_iter()
            .filter_map(|command| match command {
                ModelCommand::AnswerPermission { request, option } => Some((request.0, option)),
                _ => None,
            })
            .collect()
    }

    fn running(&mut self, session: &str) {
        self.update_for(
            session,
            SessionUpdate::State(StateReport {
                state: ReportedState::Running,
                stop_reason: None,
                background: None,
            }),
            0,
        );
    }
}

fn diff_of(path: &str, old: Option<&str>, new: &str) -> ToolContent {
    ToolContent::Diff(Diff {
        path: path.into(),
        old_text: old.map(str::to_owned),
        new_text: new.to_owned(),
    })
}

fn with_content(id: &str, title: &str, content: Vec<ToolContent>) -> ToolCallUpdate {
    ToolCallUpdate {
        id: id.into(),
        title: Field::Value(title.into()),
        content: Field::Value(content),
        ..ToolCallUpdate::default()
    }
}

fn text_item(text: &str) -> ToolContent {
    ToolContent::Content(ContentBlock::Text(text.into()))
}

fn lines_of(count: usize) -> String {
    (1..=count)
        .map(|n| format!("line {n}\n"))
        .collect::<String>()
}

fn many_options(count: usize) -> Vec<PermissionOption> {
    (1..=count)
        .map(|n| {
            opt(
                &format!("o{n}"),
                &format!("Option {n}"),
                OptionKind::Unknown("x".into()),
            )
        })
        .collect()
}

fn key_settings(context: &str, action: &str, keys: &[&str]) -> Settings {
    let mut settings = Settings::default();
    let entries = [(
        action.to_owned(),
        keys.iter().map(|k| (*k).to_owned()).collect(),
    )]
    .into_iter()
    .collect();
    settings.keys = BTreeMap::from([(context.to_owned(), entries)]);
    settings
}

// Scenario: permissions > Permission dialog > Request of the visible session
#[test]
fn a_request_of_the_visible_session_shows_a_dialog_that_takes_the_keys() {
    let mut rig = Rig::new();
    rig.ask("r1", "t1", yes_no());
    assert!(rig.open());
    assert_eq!(rig.state.focus(), Focus::Dialog(Dialog::Permission));
    assert_eq!(
        lott_core::shell::Dialog::Permission.context(),
        lott_core::Context::Dialog
    );
}

// Scenario: permissions > Permission dialog > Request while a confirmation is open
#[test]
fn a_request_waits_while_a_confirmation_is_open() {
    let mut rig = Rig::new();
    rig.running("s1");
    rig.send(
        Event::Run(lott_core::action::action("app.quit").unwrap()),
        0,
    );
    assert_eq!(
        rig.state.focus(),
        Focus::Dialog(Dialog::Quit { working: 1 })
    );
    rig.ask("r1", "t1", yes_no());
    assert_eq!(
        rig.state.focus(),
        Focus::Dialog(Dialog::Quit { working: 1 })
    );
    assert!(!rig.open());
    rig.key("n", 100);
    assert!(rig.open());
    assert_eq!(rig.state.focus(), Focus::Dialog(Dialog::Permission));
}

// Scenario: permissions > Title line of the dialog > Title of the tool call
#[test]
fn the_title_line_names_the_tool_call() {
    let mut rig = Rig::new();
    rig.titled("t1", "Write a.txt");
    rig.ask_for("s1", "r1", "t1", yes_no());
    assert_eq!(rig.lines()[0], "Permission · Write a.txt");
}

// Scenario: permissions > Title line of the dialog > Long title
#[test]
fn a_long_title_wraps_and_is_not_cut() {
    let mut rig = Rig::sized(60, 24);
    let command = "x".repeat(200);
    rig.titled("t1", &command);
    rig.ask_for("s1", "r1", "t1", yes_no());
    let lines = rig.lines();
    let title: Vec<&String> = lines
        .iter()
        .take_while(|line| !line.contains("asks to"))
        .collect();
    assert!(title.len() >= 4);
    let joined: String = title.iter().map(|line| line.as_str()).collect();
    assert_eq!(joined.matches('x').count(), 200);
    assert!(!joined.contains('…'));
}

// Scenario: permissions > Subject of the request > Edit with a diff
#[test]
fn a_diff_is_the_subject() {
    let mut rig = Rig::new();
    rig.call(with_content(
        "t1",
        "Edit a.rs",
        vec![diff_of("/work/a.rs", Some("old"), "new")],
    ));
    rig.ask_for("s1", "r1", "t1", yes_no());
    let text = rig.lines().join("\n");
    assert!(text.contains("a.rs"));
    assert!(text.contains("- old"));
    assert!(text.contains("+ new"));
}

// Scenario: permissions > Subject of the request > Diff and text
#[test]
fn a_diff_hides_the_text_content() {
    let mut rig = Rig::new();
    rig.call(with_content(
        "t1",
        "Edit a.rs",
        vec![
            diff_of("/work/a.rs", Some("old"), "new"),
            text_item("Apply the patch"),
        ],
    ));
    rig.ask_for("s1", "r1", "t1", yes_no());
    let text = rig.lines().join("\n");
    assert!(text.contains("+ new"));
    assert!(!text.contains("Apply the patch"));
}

// Scenario: permissions > Subject of the request > Only text content
#[test]
fn text_content_is_the_subject_when_nothing_else_is() {
    let mut rig = Rig::new();
    rig.call(with_content(
        "t1",
        "Prune",
        vec![text_item("Delete 3 branches")],
    ));
    rig.ask_for("s1", "r1", "t1", yes_no());
    assert_eq!(
        rig.lines()[rig.row("Delete 3 branches")],
        "Delete 3 branches"
    );
}

// Scenario: permissions > Subject of the request > No subject
#[test]
fn a_request_with_no_subject_shows_the_options_under_the_title() {
    let mut rig = Rig::new();
    rig.titled("t1", "Run it");
    rig.ask_for("s1", "r1", "t1", yes_no());
    assert_eq!(rig.lines()[0], "Permission · Run it");
    // The lead line, one empty row, then the option rows.
    assert_eq!(rig.lines()[2], "");
    assert_eq!(rig.lines()[3], "y  Yes");
}

// Scenario: permissions > Locations in the dialog > Delete with a location
#[test]
fn a_location_shows_above_a_subject_that_is_not_a_diff() {
    let mut rig = Rig::new();
    rig.call(ToolCallUpdate {
        locations: Field::Value(vec![Location {
            path: "/work/src/old.rs".into(),
            line: None,
        }]),
        ..with_content("t1", "Delete file", Vec::new())
    });
    rig.ask_for("s1", "r1", "t1", yes_no());
    assert_eq!(rig.lines()[3], "src/old.rs");
}

fn new_file(lines: usize) -> ToolContent {
    // The header is one line, so a file of `lines - 1` lines shows as `lines`.
    diff_of("/work/big.txt", None, &lines_of(lines - 1))
}

// Scenario: permissions > Subject limit > Long diff
#[test]
fn a_long_subject_is_cut_with_a_row_that_counts_the_rest() {
    let mut rig = Rig::sized(80, 24);
    rig.call(with_content("t1", "Write", vec![new_file(50)]));
    rig.ask_for(
        "s1",
        "r1",
        "t1",
        vec![opt("yes", "Yes", OptionKind::AllowOnce)],
    );
    let lines = rig.lines();
    let subject = &lines[3..lines.len() - 2];
    assert_eq!(subject.len(), 12);
    assert_eq!(subject[11], "… +39 lines · Ctrl+F full request");
    assert!(subject[..11].iter().all(|line| !line.contains("+39")));
}

// Scenario: permissions > Subject limit > Changed key
#[test]
fn the_cut_row_names_the_key_of_the_full_view() {
    let mut rig = Rig::with(
        key_settings("dialog", "permission.full_view", &["ctrl+e"]),
        80,
        24,
    );
    rig.call(with_content("t1", "Write", vec![new_file(50)]));
    rig.ask_for("s1", "r1", "t1", yes_no());
    let lines = rig.lines();
    assert!(
        lines
            .iter()
            .any(|l| l.starts_with("… +") && l.ends_with("Ctrl+E full request"))
    );
}

// Scenario: permissions > Option rows > Three options
#[test]
fn each_option_has_a_row_with_its_number_and_letter() {
    let mut rig = Rig::new();
    rig.ask(
        "r1",
        "t1",
        vec![
            opt("a", "Yes", OptionKind::AllowOnce),
            opt(
                "b",
                "Yes, and don't ask again for npm commands",
                OptionKind::AllowAlways,
            ),
            opt("c", "No", OptionKind::RejectOnce),
        ],
    );
    let lines = rig.lines();
    let first = rig.row("y  Yes");
    assert_eq!(
        lines[first..first + 3],
        [
            "y  Yes",
            "a  Yes, and don't ask again for npm commands",
            "n  No"
        ]
    );
}

// Scenario: permissions > Option rows > Order of the agent
#[test]
fn the_rows_keep_the_order_of_the_agent() {
    let mut rig = Rig::new();
    rig.ask(
        "r1",
        "t1",
        vec![
            opt("r", "Reject", OptionKind::Unknown("_custom".into())),
            opt("aa", "Allow always", OptionKind::Unknown("_custom".into())),
            opt("a", "Allow", OptionKind::Unknown("_custom".into())),
        ],
    );
    let lines = rig.lines();
    let first = rig.row("1  Reject");
    assert_eq!(lines[first], "1  Reject");
    assert_eq!(lines[first + 1], "2  Allow always");
    assert_eq!(lines[first + 2], "3  Allow");
}

// Scenario: permissions > Hint row > One request
#[test]
fn one_request_shows_the_two_hints() {
    let mut rig = Rig::new();
    rig.ask("r1", "t1", yes_no());
    let hint = rig.hints();
    assert_eq!(hint, "Enter answer  Ctrl+F full request  Esc interrupt");
    assert_eq!(
        rig.state.permission_layout().unwrap().fact.as_deref(),
        Some("1 of 1")
    );
}

// Scenario: permissions > Hint row > Three requests
#[test]
fn three_requests_show_one_of_three() {
    let mut rig = Rig::new();
    for n in 1..=3 {
        rig.ask(&format!("r{n}"), &format!("t{n}"), yes_no());
    }
    assert_eq!(
        rig.state.permission_layout().unwrap().fact.as_deref(),
        Some("1 of 3")
    );
}

// Scenario: permissions > Selection of an option > Select with the arrow keys
#[test]
fn the_arrow_keys_select_and_enter_answers() {
    let mut rig = Rig::new();
    rig.ask("r1", "t1", yes_no());
    rig.key("down", 500);
    rig.key("enter", 600);
    assert_eq!(rig.answers(), [("r1".to_owned(), Some("no".to_owned()))]);
}

// Scenario: permissions > Selection of an option > Down at the last option
#[test]
fn down_stops_at_the_last_option() {
    let mut rig = Rig::new();
    rig.ask("r1", "t1", yes_no());
    rig.key("down", 500);
    rig.key("down", 600);
    assert!(rig.selected().starts_with("n  "));
}

// Scenario: permissions > Digit keys > Digit with no option
#[test]
fn a_digit_with_no_option_does_nothing() {
    let mut rig = Rig::new();
    rig.ask("r1", "t1", many_options(3));
    rig.key("5", 500);
    assert!(rig.answers().is_empty());
    assert!(rig.open());
}

// Scenario: permissions > Digit keys > Eleventh option
#[test]
fn an_option_after_the_ninth_needs_the_arrow_keys() {
    let mut rig = Rig::new();
    rig.ask("r1", "t1", many_options(12));
    for n in 0..10 {
        rig.key("down", 500 + n);
    }
    rig.key("enter", 600);
    assert_eq!(rig.answers(), [("r1".to_owned(), Some("o11".to_owned()))]);
}

// Scenario: permissions > Letter keys > One option for each kind
#[test]
fn a_letter_answers_with_the_option_of_its_kind() {
    let mut rig = Rig::new();
    rig.ask("r1", "t1", yes_no());
    rig.key("n", 500);
    assert_eq!(rig.answers(), [("r1".to_owned(), Some("no".to_owned()))]);
}

// Scenario: permissions > Letter keys > Three options of one kind
#[test]
fn a_kind_with_many_options_has_no_letter() {
    let mut rig = Rig::new();
    rig.ask(
        "r1",
        "t1",
        vec![
            opt("a", "Yes, manually approve edits", OptionKind::AllowOnce),
            opt("b", "Always one", OptionKind::AllowAlways),
            opt("c", "Always two", OptionKind::AllowAlways),
            opt("d", "Always three", OptionKind::AllowAlways),
            opt("e", "No, keep planning", OptionKind::RejectOnce),
        ],
    );
    let lines = rig.lines();
    let first = rig.row("y  ");
    assert_eq!(rig.row("n  "), first + 4);
    for (offset, digit) in ["2  ", "3  ", "4  "].into_iter().enumerate() {
        assert!(lines[first + 1 + offset].starts_with(digit), "{lines:#?}");
    }
    rig.key("a", 500);
    assert!(rig.answers().is_empty());
}

// Scenario: permissions > Letter keys > Unknown kind
#[test]
fn an_unknown_kind_has_a_digit_and_no_letter() {
    let mut rig = Rig::new();
    rig.ask(
        "r1",
        "t1",
        vec![opt(
            "s",
            "Allow for this session",
            OptionKind::Unknown("allow_session".into()),
        )],
    );
    assert_eq!(rig.selected(), "1  Allow for this session");
    rig.key("1", 500);
    assert_eq!(rig.answers(), [("r1".to_owned(), Some("s".to_owned()))]);
}

// Scenario: permissions > Key guard > Key during the guard
#[test]
fn a_key_during_the_guard_is_dropped() {
    let mut rig = Rig::new();
    rig.ask("r1", "t1", yes_no());
    rig.key("1", 100);
    assert!(rig.answers().is_empty());
    assert!(rig.open());
}

// Scenario: permissions > Key guard > Key after the guard
#[test]
fn a_key_after_the_guard_answers() {
    let mut rig = Rig::new();
    rig.ask("r1", "t1", yes_no());
    rig.key("1", 500);
    assert_eq!(rig.answers(), [("r1".to_owned(), Some("yes".to_owned()))]);
}

// Scenario: permissions > Key guard > Two fast keys with two requests
#[test]
fn the_guard_starts_again_for_the_next_request() {
    let mut rig = Rig::new();
    rig.ask("r1", "t1", yes_no());
    rig.ask("r2", "t2", yes_no());
    rig.key("1", 500);
    rig.key("1", 600);
    assert_eq!(rig.answers(), [("r1".to_owned(), Some("yes".to_owned()))]);
    assert_eq!(
        rig.state.permission_request().map(|id| id.0.as_str()),
        Some("r2")
    );
}

// Scenario: permissions > Key guard > Full view during the guard
#[test]
fn the_full_view_opens_during_the_guard() {
    let mut rig = Rig::new();
    rig.ask("r1", "t1", yes_no());
    rig.key("ctrl+f", 100);
    assert!(rig.state.permission_full());
}

// Scenario: permissions > Answer > Next request
#[test]
fn the_next_request_shows_with_no_of_in_its_hint() {
    let mut rig = Rig::new();
    rig.ask("r1", "t1", yes_no());
    rig.ask("r2", "t2", yes_no());
    rig.key("1", 500);
    assert_eq!(
        rig.state.permission_request().map(|id| id.0.as_str()),
        Some("r2")
    );
    assert_eq!(
        rig.state.permission_layout().unwrap().fact.as_deref(),
        Some("1 of 1")
    );
    assert_eq!(
        rig.hints(),
        "Enter answer  Ctrl+F full request  Esc interrupt"
    );
}

// Scenario: permissions > Full view > Open the full view
#[test]
fn the_full_view_shows_the_whole_subject() {
    let mut rig = Rig::new();
    rig.call(with_content("t1", "Write", vec![new_file(50)]));
    rig.ask_for("s1", "r1", "t1", yes_no());
    rig.key("ctrl+f", 100);
    let lines = rig.lines();
    assert!(lines.iter().all(|line| !line.contains("lines · Ctrl+F")));
    assert_eq!(lines.len(), 21, "the subject takes the screen");
    assert!(
        lines.iter().any(|line| line.contains("line 14")),
        "{lines:#?}"
    );
    assert_eq!(rig.hints(), "Esc back");
}

// Scenario: permissions > Full view > Esc in the full view
#[test]
fn esc_in_the_full_view_goes_back_and_does_not_interrupt() {
    let mut rig = Rig::new();
    rig.ask("r1", "t1", yes_no());
    rig.key("ctrl+f", 100);
    rig.state.take_commands();
    rig.key("esc", 200);
    assert!(!rig.state.permission_full());
    assert!(rig.open());
    assert!(
        !rig.state
            .take_commands()
            .iter()
            .any(|command| matches!(command, ModelCommand::Interrupt(_)))
    );
}

// Scenario: permissions > Full view > Raw input in the full view
#[test]
fn the_full_view_shows_the_raw_input() {
    let mut rig = Rig::new();
    rig.call(ToolCallUpdate {
        raw_input: Field::Value(r#"{"command":"rm -rf build"}"#.into()),
        ..with_content("t1", "Run", Vec::new())
    });
    rig.ask_for("s1", "r1", "t1", yes_no());
    assert!(!rig.lines().iter().any(|l| l == "Input"));
    rig.key("ctrl+f", 100);
    let lines = rig.lines();
    assert!(lines.iter().any(|l| l == "Input"));
    assert!(lines.iter().any(|l| l.trim() == "command: rm -rf build"));
}

// Scenario: permissions > Keys of the full view > Scroll in the full view
#[test]
fn the_view_keys_scroll_the_subject_of_the_full_view() {
    let mut rig = Rig::new();
    rig.call(with_content("t1", "Write", vec![new_file(200)]));
    rig.ask_for("s1", "r1", "t1", yes_no());
    rig.key("ctrl+f", 100);
    let top = rig.lines();
    // The title row, the lead line and one empty row come first.
    let first = 3;
    let viewport = top.len() - first - 3;
    rig.key("j", 200);
    let one = rig.lines();
    assert_eq!(one[first], top[first + 1]);
    rig.key("ctrl+d", 300);
    let half = rig.lines();
    assert_eq!(half[first], top[first + 1 + viewport / 2]);
}

// Scenario: permissions > Keys of the full view > Answer in the full view
#[test]
fn a_digit_answers_in_the_full_view() {
    let mut rig = Rig::new();
    rig.ask("r1", "t1", yes_no());
    rig.key("ctrl+f", 100);
    rig.key("2", 500);
    assert_eq!(rig.answers(), [("r1".to_owned(), Some("no".to_owned()))]);
    assert!(!rig.open());
    assert!(!rig.state.permission_full());
}

// Scenario: permissions > Queue of requests > Two requests of the visible session
#[test]
fn requests_show_one_at_a_time_in_order() {
    let mut rig = Rig::new();
    rig.ask("a", "t1", yes_no());
    rig.ask("b", "t2", yes_no());
    assert_eq!(
        rig.state.permission_request().map(|id| id.0.as_str()),
        Some("a")
    );
    assert_eq!(
        rig.state.permission_layout().unwrap().fact.as_deref(),
        Some("1 of 2")
    );
    rig.key("1", 500);
    assert_eq!(
        rig.state.permission_request().map(|id| id.0.as_str()),
        Some("b")
    );
}

fn second_session(rig: &mut Rig) {
    rig.send(
        Event::Agent(AgentEvent::Session(SessionEvent::Opened {
            id: "s2".into(),
            cwd: PathBuf::from("/work"),
            additional_directories: Vec::new(),
        })),
        0,
    );
}

// Scenario: permissions > Queue of requests > Request of a session that is not visible
#[test]
fn a_request_of_a_session_that_is_not_visible_waits() {
    let mut rig = Rig::new();
    second_session(&mut rig);
    rig.titled("t1", "Run it");
    rig.update_for(
        "s2",
        SessionUpdate::RequestWaiting(PendingRequest {
            id: "rb".into(),
            kind: RequestKind::Permission {
                tool_call: None,
                options: yes_no(),
                details: None,
            },
        }),
        0,
    );
    assert!(!rig.open());
    rig.send(
        Event::Run(lott_core::action::action("session.next").unwrap()),
        100,
    );
    assert!(rig.open());
}

// Scenario: permissions > Dialog and a change of the visible session > Leave and come back
#[test]
fn a_dialog_closes_when_another_session_shows_and_comes_back() {
    let mut rig = Rig::new();
    second_session(&mut rig);
    rig.ask("r1", "t1", yes_no());
    rig.key("down", 500);
    rig.send(
        Event::Run(lott_core::action::action("session.next").unwrap()),
        600,
    );
    assert!(!rig.open());
    assert!(rig.answers().is_empty());
    rig.send(
        Event::Run(lott_core::action::action("session.previous").unwrap()),
        700,
    );
    assert!(rig.selected().starts_with("y  "));
    rig.key("1", 800);
    assert!(rig.answers().is_empty(), "a new key guard starts");
}

fn child_request(rig: &mut Rig) {
    rig.update(SessionUpdate::Subagent(Box::new(SubagentUpdate {
        session: "c1".into(),
        title: Field::Value("Review the tests".into()),
        ..SubagentUpdate::default()
    })));
    rig.update_for(
        "c1",
        SessionUpdate::ToolCall(Box::new(ToolCallUpdate {
            id: "ct".into(),
            title: Field::Value("Run cargo test".into()),
            ..ToolCallUpdate::default()
        })),
        0,
    );
    rig.ask_for("c1", "rc", "ct", yes_no());
}

// Scenario: permissions > Request of a child session > Request from a subagent
#[test]
fn a_request_of_a_child_shows_the_subagent_line() {
    let mut rig = Rig::new();
    child_request(&mut rig);
    let lines = rig.lines();
    assert_eq!(lines[0], "Permission · Run cargo test");
    assert_eq!(lines[1], "Subagent Review the tests");
}

// Scenario: permissions > Request of a child session > Answer for a subagent
#[test]
fn the_answer_for_a_child_request_goes_to_that_request() {
    let mut rig = Rig::new();
    child_request(&mut rig);
    rig.key("1", 500);
    assert_eq!(rig.answers(), [("rc".to_owned(), Some("yes".to_owned()))]);
}

// Scenario: permissions > Withdrawn request > Request that waited
#[test]
fn a_request_that_waited_leaves_with_no_message() {
    let mut rig = Rig::new();
    rig.ask("a", "t1", yes_no());
    rig.ask("b", "t2", yes_no());
    assert_eq!(
        rig.state.permission_layout().unwrap().fact.as_deref(),
        Some("1 of 2")
    );
    rig.update(SessionUpdate::RequestEnded("b".into()));
    assert_eq!(
        rig.state.permission_layout().unwrap().fact.as_deref(),
        Some("1 of 1")
    );
    assert_eq!(rig.state.footer_message(), None);
}

// Scenario: permissions > Requests when the agent exits > Agent exits with an open dialog
#[test]
fn the_agent_exit_closes_the_dialog_with_no_message() {
    let mut rig = Rig::new();
    rig.ask("r1", "t1", yes_no());
    rig.send(
        Event::Agent(AgentEvent::Failed(lott_core::AgentFailure {
            kind: lott_core::FailureKind::Exit(lott_core::ProcessEnd::Status(1)),
            error_output: Vec::new(),
        })),
        100,
    );
    assert!(!rig.open());
    assert_eq!(rig.state.footer_message(), None);
}

// Scenario: permissions > Views over a dialog > Viewer over a dialog
#[test]
fn the_viewer_takes_the_keys_over_a_dialog() {
    let mut rig = Rig::new();
    rig.call(with_content(
        "t1",
        "Prune",
        vec![text_item("Delete 3 branches")],
    ));
    rig.ask_for("s1", "r1", "t1", yes_no());
    rig.key("f3", 1000);
    assert_eq!(rig.state.views().overlay(), Some(Overlay::TranscriptViewer));
    rig.key("y", 1100);
    let copy = rig.state.take_copy().expect("the viewer copies its item");
    assert_eq!(copy.text, "Delete 3 branches");
    assert_eq!(copy.label, "Copied 1 line");
    assert_eq!(rig.state.focus(), Focus::Overlay(Overlay::TranscriptViewer));
    assert!(rig.answers().is_empty());
    assert!(rig.state.permission_aside());
    assert_eq!(
        lott_core::permission::ASIDE_TEXT,
        "A request waits. Close this view to answer."
    );
}

// Scenario: permissions > Views over a dialog > Back to the dialog
#[test]
fn the_dialog_shows_again_with_a_new_guard() {
    let mut rig = Rig::new();
    rig.ask("r1", "t1", yes_no());
    rig.key("f3", 1000);
    rig.key("q", 2000);
    rig.key("1", 2100);
    assert!(rig.open());
    assert!(rig.answers().is_empty());
}

// Scenario: permissions > Views over a dialog > Session list over a dialog
#[test]
fn the_session_list_opens_over_a_dialog() {
    let mut rig = Rig::new();
    rig.ask("r1", "t1", yes_no());
    rig.key("f2", 1000);
    assert_eq!(rig.state.views().overlay(), Some(Overlay::SessionList));
    assert_eq!(rig.state.focus(), Focus::Overlay(Overlay::SessionList));
}

// Scenario: permissions > Views over a dialog > Request that arrives under an overlay
#[test]
fn a_request_under_an_overlay_waits_for_the_overlay() {
    let mut rig = Rig::new();
    rig.key("f2", 100);
    rig.ask("r1", "t1", yes_no());
    assert!(rig.state.permission_aside());
    assert!(!rig.open());
    rig.key("esc", 1000);
    assert!(rig.open());
    rig.key("1", 1100);
    assert!(rig.answers().is_empty());
}

// Scenario: permissions > Draft during a dialog > User types while a dialog opens
#[test]
fn a_dialog_does_not_change_the_draft() {
    let mut rig = Rig::new();
    for c in "fix the te".chars() {
        rig.send(Event::Key(Key::plain(lott_core::KeyCode::Char(c))), 0);
    }
    rig.ask("r1", "t1", yes_no());
    for (n, c) in "st".chars().enumerate() {
        rig.send(
            Event::Key(Key::plain(lott_core::KeyCode::Char(c))),
            10 + n as u64,
        );
    }
    assert!(rig.answers().is_empty());
    rig.key("1", 500);
    assert_eq!(rig.answers().len(), 1);
    assert_eq!(rig.state.draft(), "fix the te");
}

// Scenario: permissions > Request with no option > Empty option list
#[test]
fn a_request_with_no_option_answers_to_no_key() {
    let mut rig = Rig::new();
    rig.ask("r1", "t1", Vec::new());
    assert!(rig.lines().iter().any(|l| l == "The agent gave no option"));
    rig.key("enter", 500);
    rig.key("1", 600);
    assert!(rig.answers().is_empty());
    assert!(rig.open());
}

// Scenario: permissions > Request with no option > Esc with no option
#[test]
fn esc_cancels_a_request_with_no_option() {
    let mut rig = Rig::new();
    rig.running("s1");
    rig.ask("r1", "t1", Vec::new());
    rig.key("esc", 100);
    assert!(!rig.open());
    assert!(
        rig.state
            .take_commands()
            .iter()
            .any(|command| matches!(command, ModelCommand::Interrupt(_)))
    );
}

// Scenario: permissions > No answer without the user > Same request after an allow always answer
#[test]
fn a_repeated_request_shows_again() {
    let mut rig = Rig::new();
    let options = vec![opt("aa", "Always", OptionKind::AllowAlways)];
    rig.ask("r1", "t1", options.clone());
    rig.key("1", 500);
    rig.answers();
    rig.ask("r2", "t2", options);
    assert!(rig.open());
    assert!(rig.answers().is_empty());
}

// Scenario: permissions > No answer without the user > Long wait
#[test]
fn a_request_waits_with_no_time_limit() {
    let mut rig = Rig::new();
    rig.ask("r1", "t1", yes_no());
    rig.send(Event::Tick, 600_000);
    assert!(rig.open());
    assert!(rig.answers().is_empty());
}

// Scenario: permissions > Agent text in the dialog > Long command
#[test]
fn a_long_command_wraps_in_full() {
    let mut rig = Rig::sized(60, 24);
    let command = "c".repeat(150);
    rig.ask_v2(
        "r1",
        RequestDetails {
            title: "Run a command".into(),
            description: None,
            command: Some((command, None)),
        },
        yes_no(),
    );
    let lines = rig.lines();
    let subject: Vec<&String> = lines
        .iter()
        .filter(|line| line.chars().all(|c| matches!(c, 'c' | '$' | ' ')) && line.contains('c'))
        .collect();
    assert_eq!(subject.len(), 3);
    let joined: String = subject.iter().map(|l| l.as_str()).collect();
    assert_eq!(joined.matches('c').count(), 150);
    assert!(lines.iter().all(|line| !line.ends_with('…')));
}

// Scenario: permissions > Agent text in the dialog > Escape sequence in an option name
#[test]
fn an_escape_sequence_in_an_option_name_does_not_reach_the_terminal() {
    let mut rig = Rig::new();
    rig.ask(
        "r1",
        "t1",
        vec![opt("a", "Yes\u{1b}[31m red", OptionKind::AllowOnce)],
    );
    let text = rig.lines().join("\n");
    assert!(!text.contains('\u{1b}'));
}

// Scenario: permissions > Dialog on a small screen > Smallest screen with a diff
#[test]
fn the_subject_gives_up_its_rows_on_the_smallest_screen() {
    let mut rig = Rig::sized(40, 10);
    rig.call(with_content("t1", "Write a.rs", vec![new_file(30)]));
    rig.ask_for(
        "s1",
        "r1",
        "t1",
        vec![
            opt("a", "Yes", OptionKind::AllowOnce),
            opt("b", "Always", OptionKind::AllowAlways),
            opt("c", "No", OptionKind::RejectOnce),
        ],
    );
    let lines = rig.lines();
    // The band has 9 rows: the title row, 7 rows here and the empty row.
    assert_eq!(lines.len(), 8, "{lines:#?}");
    assert_eq!(lines[0], "Permission · Write a.rs");
    assert!(lines[rig.row("… +30 lines")].starts_with("… +30 lines"));
    assert_eq!(rig.selected(), "y  Yes");
    assert!(lines[rig.row("n  ")].ends_with("No"));
    assert_eq!(
        rig.hints(),
        "Enter answer  Ctrl+F full request  Esc interrupt"
    );
}

// Scenario: permissions > Dialog on a small screen > More options than rows
#[test]
fn the_option_list_scrolls_to_the_selected_option() {
    let mut rig = Rig::sized(40, 10);
    rig.ask("r1", "t1", many_options(12));
    for n in 0..11 {
        rig.key("down", 10 + n);
    }
    let lines = rig.lines();
    assert!(rig.selected().starts_with("  ") || rig.selected().contains("Option 12"));
    assert!(lines.iter().any(|l| l.contains("Option 12")));
}

// Scenario: permissions > Event for a request > Request of a session that is not visible
#[test]
fn a_request_raises_needs_you_one_time() {
    let mut rig = Rig::new();
    second_session(&mut rig);
    rig.update_for(
        "s2",
        SessionUpdate::RequestWaiting(PendingRequest {
            id: "rb".into(),
            kind: RequestKind::Permission {
                tool_call: None,
                options: yes_no(),
                details: None,
            },
        }),
        0,
    );
    let first = rig.state.take_notifications();
    assert_eq!(first.len(), 1);
    assert_eq!(first[0].event, NotifyEvent::NeedsYou);
    rig.send(
        Event::Run(lott_core::action::action("session.next").unwrap()),
        100,
    );
    assert!(rig.open());
    assert!(rig.state.take_notifications().is_empty());
}

// Scenario: permissions > Subjects of a v2 request > Command subject
#[test]
fn a_command_subject_shows_the_command_and_its_directory() {
    let mut rig = Rig::new();
    rig.ask_v2(
        "r1",
        RequestDetails {
            title: "Run a command".into(),
            description: Some("Needs **network**".into()),
            command: Some(("npm install".into(), Some("/work".into()))),
        },
        yes_no(),
    );
    let layout = rig.state.permission_layout().unwrap();
    let lines = layout.lines();
    assert_eq!(layout.title, "Permission · Run a command");
    assert_eq!(lines[0], "agent asks to run a command.");
    assert_eq!(lines[1], "Needs network");
    assert!(
        layout.rows[1]
            .spans
            .iter()
            .any(|span| span.text == "network" && span.style.bold)
    );
    let command = lines.iter().position(|l| l == "$ npm install").unwrap();
    assert_eq!(lines[command + 1], "in /work");
}

// Scenario: permissions > Subjects of a v2 request > No subject
#[test]
fn a_v2_request_with_no_subject_shows_the_title_and_the_options() {
    let mut rig = Rig::new();
    rig.ask_v2(
        "r1",
        RequestDetails {
            title: "Use the network".into(),
            description: None,
            command: None,
        },
        yes_no(),
    );
    let lines = rig.lines();
    assert_eq!(lines[0], "Permission · Use the network");
    assert_eq!(lines[1], "y  Yes");
}

// Scenario: permissions > Subjects of a v2 request > Unknown subject
#[test]
fn a_v2_request_with_an_unknown_subject_shows_the_title_and_the_options() {
    // The adapter drops a subject of an unknown type, so the model holds none.
    let mut rig = Rig::new();
    rig.ask_v2(
        "r1",
        RequestDetails {
            title: "Open a port".into(),
            description: None,
            command: None,
        },
        yes_no(),
    );
    let lines = rig.lines();
    assert_eq!(lines[0], "Permission · Open a port");
    assert_eq!(lines[1], "y  Yes");
}

// The test creates the tool call first. It proves only the dialog of the diff. The test
// `a_tool_call_subject_with_a_diff_shows_the_diff_in_the_dialog` of `lott-acp` proves the
// scenario `permissions > Subjects of a v2 request > Tool call subject` on the whole v2 path.
#[test]
fn a_tool_call_subject_is_shown_as_a_v1_tool_call() {
    let mut rig = Rig::new();
    rig.call(with_content(
        "t3",
        "Edit a.rs",
        vec![diff_of("/work/a.rs", Some("old"), "new")],
    ));
    rig.update(SessionUpdate::RequestWaiting(PendingRequest {
        id: "r1".into(),
        kind: RequestKind::Permission {
            tool_call: Some("t3".into()),
            options: yes_no(),
            details: Some(Box::new(RequestDetails {
                title: "Edit a file".into(),
                description: None,
                command: None,
            })),
        },
    }));
    let items = rig.state.visible().unwrap().timeline.items().len();
    assert_eq!(items, 1);
    assert!(rig.lines().join("\n").contains("+ new"));
}

// Scenario: permissions > One response for each request > Two fast keys with one request
#[test]
fn two_fast_keys_send_one_answer() {
    let mut rig = Rig::new();
    rig.ask("r1", "t1", yes_no());
    rig.key("1", 500);
    rig.key("1", 550);
    assert_eq!(rig.answers().len(), 1);
}

// Scenario: tool-calls > Permission outcome > Cancelled request
#[test]
fn an_interrupt_shows_cancelled_in_the_full_detail_of_the_tool_call() {
    let mut settings = Settings::default();
    settings.transcript.detail = lott_core::settings::Detail::Full;
    let mut rig = Rig::with(settings, 80, 24);
    rig.running("s1");
    rig.titled("t1", "Run");
    rig.ask_for("s1", "r1", "t1", yes_no());
    rig.key("esc", 100);
    let rows: Vec<String> = rig
        .state
        .transcript_frame(80, 100)
        .rows
        .iter()
        .map(|row| row.plain_text().trim().to_owned())
        .collect();
    assert!(rows.contains(&"Run · cancelled".to_owned()), "{rows:?}");
}

#[test]
fn a_v2_request_with_a_tool_call_records_the_outcome() {
    let mut settings = Settings::default();
    settings.transcript.detail = lott_core::settings::Detail::Full;
    let mut rig = Rig::with(settings, 80, 24);
    rig.titled("t1", "Run");
    rig.update(SessionUpdate::RequestWaiting(PendingRequest {
        id: "r1".into(),
        kind: RequestKind::Permission {
            tool_call: Some("t1".into()),
            options: yes_no(),
            details: Some(Box::new(RequestDetails {
                title: "Run it".into(),
                description: None,
                command: None,
            })),
        },
    }));
    rig.key("1", 500);
    let rows: Vec<String> = rig
        .state
        .transcript_frame(80, 100)
        .rows
        .iter()
        .map(|row| row.plain_text().trim().to_owned())
        .collect();
    assert!(rows.contains(&"Run · allowed once".to_owned()), "{rows:?}");
}

#[test]
fn the_full_view_keeps_the_text_that_a_diff_subject_hides() {
    let mut rig = Rig::new();
    rig.call(with_content(
        "t1",
        "Edit a.rs",
        vec![
            diff_of("/work/a.rs", Some("old"), "new"),
            text_item("Apply the patch"),
        ],
    ));
    rig.ask_for("s1", "r1", "t1", yes_no());
    assert!(!rig.lines().join("\n").contains("Apply the patch"));
    rig.key("ctrl+f", 100);
    assert!(rig.lines().join("\n").contains("Apply the patch"));
}

fn with_terminal(rig: &mut Rig, command: &str, extra: Vec<ToolContent>) {
    let mut content = extra;
    content.push(ToolContent::Terminal("term1".into()));
    rig.call(with_content("t1", "Run", content));
    rig.update(SessionUpdate::Terminal(TerminalUpdate {
        id: "term1".into(),
        command: Field::Value(command.into()),
        exit: Field::Value(TerminalExit {
            code: Some(3),
            signal: None,
        }),
        ..TerminalUpdate::default()
    }));
    rig.update(SessionUpdate::TerminalOutput {
        id: "term1".into(),
        data: b"build output\n".to_vec(),
    });
    rig.ask_for("s1", "r1", "t1", yes_no());
}

#[test]
fn the_full_view_keeps_the_output_and_exit_of_a_terminal_subject() {
    let mut rig = Rig::new();
    with_terminal(&mut rig, "cargo build", Vec::new());
    let dialog = rig.lines();
    assert!(dialog.iter().any(|l| l == "$ cargo build"));
    rig.key("ctrl+f", 100);
    let lines = rig.lines();
    assert_eq!(lines.iter().filter(|l| *l == "$ cargo build").count(), 1);
    assert!(lines.iter().any(|l| l == "build output"));
    assert!(lines.iter().any(|l| l == "exit 3"));
}

#[test]
fn the_full_view_keeps_the_command_when_a_diff_is_the_subject() {
    let mut rig = Rig::new();
    let command = format!("cargo {}", "x".repeat(150));
    with_terminal(
        &mut rig,
        &command,
        vec![diff_of("/work/a.rs", Some("old"), "new")],
    );
    rig.key("ctrl+f", 100);
    let lines = rig.lines();
    assert!(lines.iter().any(|l| l.contains("+ new")));
    let joined: String = lines
        .iter()
        .filter(|l| l.starts_with("$ cargo") || l.chars().all(|c| c == 'x'))
        .map(String::as_str)
        .collect();
    assert_eq!(joined.matches('x').count(), 150);
    assert!(lines.iter().any(|l| l == "build output"));
    assert!(lines.iter().any(|l| l == "exit 3"));
}

// The transcript hides the diff of the tool call that the band shows.
#[test]
fn the_band_names_the_tool_call_whose_diff_it_shows() {
    let mut rig = Rig::new();
    rig.call(with_content(
        "t1",
        "Edit a.rs",
        vec![diff_of("/work/a.rs", Some("old"), "new")],
    ));
    assert!(rig.state.band_diff_call().is_none(), "no request waits");
    rig.ask_for("s1", "r1", "t1", yes_no());
    assert_eq!(
        rig.state.band_diff_call().map(|id| id.0.as_str()),
        Some("t1")
    );
    rig.key("1", 500);
    assert!(rig.state.band_diff_call().is_none(), "the request ended");
}

#[test]
fn the_band_of_a_tool_call_with_no_diff_names_no_tool_call() {
    let mut rig = Rig::new();
    rig.call(with_content(
        "t1",
        "Prune",
        vec![text_item("Delete 3 branches")],
    ));
    rig.ask_for("s1", "r1", "t1", yes_no());
    assert!(rig.state.band_diff_call().is_none());
}

/// The text of each row of the transcript of the visible session.
fn transcript_rows(rig: &Rig) -> Vec<String> {
    rig.state
        .transcript_frame(80, 100)
        .rows
        .iter()
        .map(|row| row.plain_text())
        .collect()
}

// Scenario: permissions > Diff only in the band > Open run during a request
#[test]
fn the_transcript_shows_no_line_of_the_diff_that_the_band_shows() {
    let mut rig = Rig::new();
    rig.call(with_content(
        "t1",
        "Edit a.rs",
        vec![diff_of("/work/a.rs", Some("old"), "one\ntwo\nthree")],
    ));
    // The user opens the run in the viewer, and the tool row shows the diff.
    rig.key("f3", 10);
    rig.key("enter", 20);
    rig.key("esc", 30);
    let rows = transcript_rows(&rig);
    assert!(rows.iter().any(|row| row.contains("+ three")), "{rows:?}");
    rig.ask_for("s1", "r1", "t1", yes_no());
    let rows = transcript_rows(&rig);
    for line in ["one", "two", "three", "old"] {
        assert!(
            !rows.iter().any(|row| row.contains(line)),
            "the transcript shows `{line}`: {rows:?}"
        );
    }
    // The tool row stays, and the counts of the diff stay with it.
    assert!(rows.iter().any(|row| row.contains("Edit a.rs")), "{rows:?}");
    // The request ends: the diff shows in the tool row again.
    rig.key("1", 500);
    let rows = transcript_rows(&rig);
    assert!(rows.iter().any(|row| row.contains("+ three")), "{rows:?}");
}

// Scenario: permissions > Diff only in the band > Open run during a request
#[test]
fn the_transcript_shows_the_diff_of_a_tool_call_whose_band_shows_no_diff() {
    let mut settings = Settings::default();
    settings.transcript.detail = lott_core::settings::Detail::Full;
    let mut rig = Rig::with(settings, 80, 24);
    rig.call(with_content(
        "t1",
        "Edit a.rs",
        vec![diff_of("/work/a.rs", Some("old"), "one\ntwo\nthree")],
    ));
    rig.call(with_content(
        "t2",
        "Prune",
        vec![text_item("Delete 3 branches")],
    ));
    // The request is for the tool call with no diff: the diff of `t1` shows.
    rig.ask_for("s1", "r1", "t2", yes_no());
    let rows = transcript_rows(&rig);
    assert!(rows.iter().any(|row| row.contains("+ three")), "{rows:?}");
}

// Scenario: permissions > Diff only in the band > Open run during a request
#[test]
fn the_full_detail_shows_no_line_of_the_diff_that_the_band_shows() {
    let mut settings = Settings::default();
    settings.transcript.detail = lott_core::settings::Detail::Full;
    let mut rig = Rig::with(settings, 80, 24);
    rig.call(with_content(
        "t1",
        "Edit a.rs",
        vec![diff_of("/work/a.rs", Some("old"), "one\ntwo\nthree")],
    ));
    rig.ask_for("s1", "r1", "t1", yes_no());
    let rows = transcript_rows(&rig);
    assert!(!rows.iter().any(|row| row.contains("three")), "{rows:?}");
}
