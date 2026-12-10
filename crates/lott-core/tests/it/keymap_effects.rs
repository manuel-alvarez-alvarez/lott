//! The effect of each key of the key tables of `keymap`, on the public state.
//! Each test presses each key of a table, with its other keys of the same
//! row, and checks what the row says. The tables are copies of the tables of
//! the delta spec `keymap`.

use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime};

use lott_core::auth::KEY_GUARD;
use lott_core::model::{
    ChildState, Choice, ContentBlock, Diff, Field, FieldKind, FormField, FormSchema, MessageKind,
    PendingRequest, Question, QuestionMode, ReportedState, RequestKind, SessionEvent,
    SessionUpdate, StateReport, SubagentUpdate, ToolCallId, ToolCallUpdate, ToolContent,
    ToolStatus,
};
use lott_core::shell::{Dialog, Focus, Overlay};
use lott_core::{
    Abilities, AgentEvent, AuthKind, AuthMethod, Event, Key, KeyCode, ModelCommand, ProviderInfo,
    QuestionAnswer, SessionListRow, SessionScope, Settings, State, StoredSession, action,
};

fn key(name: &str) -> Event {
    Event::Key(Key::parse(name).expect("a valid key name"))
}

fn press(state: &mut State, names: &[&str]) {
    for name in names {
        state.update(key(name));
    }
}

fn typed(state: &mut State, text: &str) {
    for c in text.chars() {
        state.update(Event::Key(Key::plain(KeyCode::Char(c))));
    }
}

fn run(state: &mut State, id: &str) {
    state.update(Event::Run(action::action(id).expect("the action exists")));
}

fn update_of(session: &str, update: SessionUpdate) -> Event {
    Event::Agent(AgentEvent::Session(SessionEvent::Update {
        session: session.into(),
        time: Some(SystemTime::UNIX_EPOCH),
        update,
    }))
}

fn opened(id: &str) -> Event {
    Event::Agent(AgentEvent::Session(SessionEvent::Opened {
        id: id.into(),
        cwd: PathBuf::from("/work"),
        additional_directories: Vec::new(),
    }))
}

fn connected() -> Event {
    Event::Agent(AgentEvent::Connected {
        name: "Fake Agent".into(),
    })
}

fn base() -> State {
    let mut settings = Settings::default();
    settings.transcript.detail = lott_core::settings::Detail::Compact;
    settings.ui.animations = false;
    let mut state = State::new(settings, Vec::new());
    state.update(Event::Resize {
        columns: 80,
        rows: 24,
    });
    state.update(opened("s1"));
    state
}

fn message(state: &mut State, kind: MessageKind, id: &str, text: &str) {
    state.update(update_of(
        "s1",
        SessionUpdate::MessageChunk {
            kind,
            id: Some(id.into()),
            block: ContentBlock::Text(text.to_owned()),
        },
    ));
}

fn tool(state: &mut State, id: &str, title: &str, output: &str) {
    state.update(update_of(
        "s1",
        SessionUpdate::ToolCall(Box::new(ToolCallUpdate {
            id: ToolCallId::from(id),
            title: Field::Value(title.into()),
            status: Field::Value(ToolStatus::Completed),
            // The raw input shows only in full detail.
            raw_input: Field::Value(serde_json::json!({ "text": output }).to_string()),
            ..ToolCallUpdate::default()
        })),
    ));
}

fn commands(state: &mut State) -> Vec<ModelCommand> {
    state.take_commands()
}

// ---- The viewer ----

/// A timeline of 60 items. Item 0 and each tenth item after it is a user
/// message, and each tenth item from item 4 is a tool call.
fn timeline() -> State {
    let mut state = base();
    for n in 0..60 {
        match n % 10 {
            0 => message(
                &mut state,
                MessageKind::User,
                &format!("u{n}"),
                &format!("ask {n}"),
            ),
            4 => tool(&mut state, &format!("t{n}"), &format!("tool {n}"), "output"),
            _ => message(
                &mut state,
                MessageKind::Agent,
                &format!("a{n}"),
                &format!("item {n}"),
            ),
        }
    }
    state
}

fn viewer() -> State {
    let mut state = timeline();
    press(&mut state, &["f3"]);
    state
}

fn cursor(state: &State) -> usize {
    state.viewer_cursor().expect("the viewer is open")
}

fn status(state: &State) -> String {
    state.viewer_frame(80, 24).expect("a frame").status
}

fn frame_text(state: &State) -> String {
    state
        .viewer_frame(80, 24)
        .expect("a frame")
        .rows
        .iter()
        .map(|row| row.row.plain_text())
        .collect::<Vec<_>>()
        .join("\n")
}

// Scenario: keymap > Default keys of the viewer > Viewer key table
#[test]
fn each_key_of_the_viewer_key_table_has_its_effect() {
    assert_eq!(cursor(&viewer()), 59, "the viewer opens on the last item");

    // view.down and view.up.
    for (down, up) in [("j", "k"), ("down", "up")] {
        let mut state = viewer();
        press(&mut state, &["g", down]);
        assert_eq!(cursor(&state), 1, "{down}");
        press(&mut state, &[up]);
        assert_eq!(cursor(&state), 0, "{up}");
    }
    // view.half_down and view.half_up scroll the rows by half a page.
    for down in ["ctrl+d", "pagedown", "space"] {
        let mut state = viewer();
        press(&mut state, &["g"]);
        let top = frame_text(&state);
        press(&mut state, &[down]);
        assert!(cursor(&state) > 1, "{down}");
        assert_ne!(frame_text(&state), top, "{down}");
    }
    for up in ["ctrl+u", "pageup"] {
        let mut state = viewer();
        press(&mut state, &["g", "ctrl+d", "ctrl+d", "ctrl+d"]);
        let before = frame_text(&state);
        press(&mut state, &[up]);
        assert_ne!(frame_text(&state), before, "{up}");
        assert!(frame_text(&state).contains("item 1"), "{up}");
    }
    // view.top and view.bottom.
    for top in ["g", "home"] {
        let mut state = viewer();
        press(&mut state, &[top]);
        assert_eq!(cursor(&state), 0, "{top}");
    }
    for bottom in ["shift+g", "end"] {
        let mut state = viewer();
        press(&mut state, &["g", bottom]);
        assert_eq!(cursor(&state), 59, "{bottom}");
    }
    // view.previous_prompt and view.next_prompt.
    let mut state = viewer();
    typed(&mut state, "{");
    assert_eq!(cursor(&state), 50);
    typed(&mut state, "}");
    assert_eq!(
        cursor(&state),
        50,
        "no prompt after the last one: the cursor stays"
    );
    press(&mut state, &["g"]);
    typed(&mut state, "}");
    assert_eq!(cursor(&state), 10);
    // view.previous_tool and view.next_tool.
    let mut state = viewer();
    typed(&mut state, "[");
    assert_eq!(cursor(&state), 54);
    press(&mut state, &["g"]);
    typed(&mut state, "]");
    assert_eq!(cursor(&state), 4);
    // view.toggle_item and view.toggle_all.
    let mut state = base();
    state.update(Event::Resize {
        columns: 80,
        rows: 24,
    });
    tool(&mut state, "t1", "tool one", "first line\nsecond line");
    tool(&mut state, "t2", "tool two", "third line\nfourth line");
    press(&mut state, &["f3", "g"]);
    assert!(!frame_text(&state).contains("second line"));
    // The first stop is the tool row of the first tool call.
    press(&mut state, &["enter"]);
    assert!(frame_text(&state).contains("second line"));
    assert!(!frame_text(&state).contains("fourth line"));
    press(&mut state, &["enter"]);
    assert!(!frame_text(&state).contains("second line"));
    press(&mut state, &["a"]);
    assert!(frame_text(&state).contains("second line"));
    assert!(frame_text(&state).contains("fourth line"));
    press(&mut state, &["a"]);
    assert!(!frame_text(&state).contains("fourth line"));
    // view.search, view.search_next and view.search_previous.
    let mut state = base();
    for n in 1..=5 {
        message(
            &mut state,
            MessageKind::Agent,
            &format!("m{n}"),
            &format!("port {n}"),
        );
    }
    press(&mut state, &["f3", "/"]);
    assert!(state.viewer_frame(80, 24).unwrap().input.is_some());
    typed(&mut state, "port");
    press(&mut state, &["enter"]);
    assert!(status(&state).ends_with("/port 5/5"), "{}", status(&state));
    press(&mut state, &["n"]);
    assert!(status(&state).ends_with("/port 1/5"), "{}", status(&state));
    press(&mut state, &["n"]);
    assert!(status(&state).ends_with("/port 2/5"), "{}", status(&state));
    press(&mut state, &["shift+n"]);
    assert!(status(&state).ends_with("/port 1/5"), "{}", status(&state));
    // view.copy_item and view.copy_code.
    let mut state = base();
    message(
        &mut state,
        MessageKind::Agent,
        "a1",
        "Run:\n```sh\na\nb\n```",
    );
    press(&mut state, &["f3", "y"]);
    assert_eq!(
        state.take_copy().expect("a copy").text,
        "Run:\n```sh\na\nb\n```"
    );
    press(&mut state, &["c"]);
    assert_eq!(state.take_copy().expect("a copy").text, "a\nb");
    // view.open_editor.
    let mut state = viewer();
    press(&mut state, &["v"]);
    assert!(state.take_editor_request().is_some());
    // view.cancel_item and view.open_subagent.
    let mut state = base();
    state.update(update_of(
        "s1",
        SessionUpdate::Subagent(Box::new(SubagentUpdate {
            session: "c1".into(),
            title: Field::Value("Explore".into()),
            can_cancel: Field::Value(true),
            state: Field::Value(ChildState {
                state: ReportedState::Running,
                stop_reason: None,
            }),
            ..SubagentUpdate::default()
        })),
    ));
    state.take_commands();
    press(&mut state, &["f3", "x"]);
    assert_eq!(commands(&mut state), [ModelCommand::Interrupt("c1".into())]);
    press(&mut state, &["o"]);
    assert!(state.child_view_open());
    // view.open_media.
    let mut state = base();
    state.update(update_of(
        "s1",
        SessionUpdate::MessageChunk {
            kind: MessageKind::Agent,
            id: Some("m1".into()),
            block: ContentBlock::Image {
                mime_type: "image/png".into(),
                size: 1,
                data: Some(vec![1u8].into()),
            },
        },
    ));
    press(&mut state, &["f3", "shift+o"]);
    assert_eq!(
        state.take_media_request().map(|request| request.extension),
        Some("png")
    );
    // view.next_section.
    let mut state = base();
    press(&mut state, &["f12"]);
    let section = state.protocol_log().section();
    press(&mut state, &["tab"]);
    assert_ne!(state.protocol_log().section(), section);
    // view.close.
    for close in ["q", "esc"] {
        let mut state = viewer();
        press(&mut state, &[close]);
        assert_eq!(state.focus(), Focus::Composer, "{close}");
    }
}

// ---- The review ----

fn diff(path: &str, old: &str, new: &str) -> ToolContent {
    ToolContent::Diff(Diff {
        path: PathBuf::from(path),
        old_text: Some(old.to_owned()),
        new_text: new.to_owned(),
    })
}

fn change(state: &mut State, id: &str, content: ToolContent) {
    state.update(update_of(
        "s1",
        SessionUpdate::ToolCall(Box::new(ToolCallUpdate {
            id: ToolCallId::from(id),
            status: Field::Value(ToolStatus::Completed),
            content: Field::Value(vec![content]),
            ..ToolCallUpdate::default()
        })),
    ));
}

fn numbered(prefix: &str, count: usize) -> String {
    (1..=count)
        .map(|n| format!("{prefix}{n}"))
        .collect::<Vec<_>>()
        .join("\n")
}

/// A review of two files. The first file has two hunks: the lines 1 and 60
/// change.
fn review() -> State {
    let mut state = base();
    state.update(Event::Resize {
        columns: 100,
        rows: 30,
    });
    let old = numbered("l", 60);
    let new = old.replace("l1\n", "L1\n").replace("l60", "L60");
    change(&mut state, "t1", diff("/work/a.rs", &old, &new));
    change(&mut state, "t2", diff("/work/b.rs", "x", "y"));
    press(&mut state, &["f4"]);
    state
}

fn cursor_row(state: &State) -> String {
    state
        .review_view(100, 30)
        .rows
        .iter()
        .map(|row| row.plain_text().trim_end().to_owned())
        .find(|row| row.starts_with('▌'))
        .map(|row| row.chars().skip(3).collect())
        .expect("a cursor row")
}

fn selected_file(state: &State) -> String {
    state
        .review_view(100, 30)
        .files
        .into_iter()
        .map(|file| file.text.trim_end().to_owned())
        .find(|row| row.starts_with('>'))
        .expect("a selected file")
}

fn review_open(state: &State) -> bool {
    state.views().overlay() == Some(Overlay::Review)
}

/// The number at the end of the cursor row, such as `l17`.
fn line_number(state: &State) -> usize {
    let row = cursor_row(state);
    row.trim_end()
        .rsplit(|c: char| !c.is_ascii_digit())
        .next()
        .and_then(|digits| digits.parse().ok())
        .unwrap_or_else(|| panic!("no number in {row:?}"))
}

// Scenario: keymap > Default keys of the review > Review key table
#[test]
fn each_key_of_the_review_key_table_has_its_effect() {
    assert!(cursor_row(&review()).contains("-l1"));
    // review.down and review.up.
    for (down, up) in [("j", "k"), ("down", "up")] {
        let mut state = review();
        press(&mut state, &[down]);
        assert!(cursor_row(&state).contains("+L1"), "{down}");
        press(&mut state, &[up]);
        assert!(cursor_row(&state).contains("-l1"), "{up}");
    }
    // review.half_down and review.half_up.
    for down in ["ctrl+d", "pagedown"] {
        let mut state = review();
        press(&mut state, &[down]);
        let after = line_number(&state);
        assert!(after > 5, "{down}: {}", cursor_row(&state));
        for up in ["ctrl+u", "pageup"] {
            let mut state = review();
            press(&mut state, &[down, up]);
            assert!(line_number(&state) < after, "{down} then {up}");
        }
    }
    // review.next_hunk and review.previous_hunk.
    let mut state = review();
    press(&mut state, &["]"]);
    assert!(
        cursor_row(&state).contains(" l57"),
        "{}",
        cursor_row(&state)
    );
    press(&mut state, &["["]);
    assert!(cursor_row(&state).contains("-l1"), "{}", cursor_row(&state));
    // review.next_file and review.previous_file.
    let mut state = review();
    assert!(selected_file(&state).contains("a.rs"));
    press(&mut state, &["n"]);
    assert!(selected_file(&state).contains("b.rs"));
    press(&mut state, &["p"]);
    assert!(selected_file(&state).contains("a.rs"));
    // review.comment with `c` and with `enter`, and review.delete_comment.
    for open in ["c", "enter"] {
        let mut state = review();
        press(&mut state, &["j", open]);
        typed(&mut state, "Check it");
        press(&mut state, &["enter"]);
        let text = |state: &State| {
            state
                .review_view(100, 30)
                .rows
                .iter()
                .any(|row| row.plain_text().contains("Check it"))
        };
        assert!(text(&state), "{open}");
        press(&mut state, &["d"]);
        assert!(!text(&state), "{open}");
    }
    // review.submit.
    let mut state = review();
    press(&mut state, &["j", "c"]);
    typed(&mut state, "Check it");
    press(&mut state, &["enter", "s"]);
    assert!(!review_open(&state));
    assert!(state.draft().starts_with("Review comments:"));
    assert!(state.draft().contains("Check it"));
    // review.copy.
    let mut state = review();
    press(&mut state, &["y"]);
    let copy = state.take_copy().expect("a copy");
    assert!(copy.text.contains("+L60"), "{}", copy.text);
    // review.close keeps the comments.
    for close in ["q", "esc"] {
        let mut state = review();
        press(&mut state, &["j", "c"]);
        typed(&mut state, "Keep me");
        press(&mut state, &["enter", close]);
        assert!(!review_open(&state), "{close}");
        press(&mut state, &["f4"]);
        assert!(
            state
                .review_view(100, 30)
                .rows
                .iter()
                .any(|row| row.plain_text().contains("Keep me")),
            "{close}"
        );
    }
}

// ---- The confirmations ----

fn busy() -> State {
    let mut state = base();
    state.update(update_of(
        "s1",
        SessionUpdate::State(StateReport {
            state: ReportedState::Running,
            stop_reason: None,
            background: None,
        }),
    ));
    state
}

/// The login command confirmation, with two environment entries, after the
/// key guard. It is the confirmation that has a list.
fn login_confirm() -> (State, Instant) {
    let mut state = State::default();
    state.set_directory(PathBuf::from("/work"));
    state.update(Event::Agent(AgentEvent::Abilities {
        abilities: Abilities::default(),
        auth_methods: vec![AuthMethod {
            id: "login".into(),
            name: "Log in".into(),
            description: None,
            kind: AuthKind::Terminal {
                args: vec!["--login".into()],
                env: vec![
                    ("NO_BROWSER".into(), "1".into()),
                    ("OTHER".into(), "2".into()),
                ],
            },
        }],
    }));
    state.update(connected());
    state.update(Event::Resize {
        columns: 80,
        rows: 24,
    });
    state.take_commands();
    let t0 = Instant::now();
    state.update_at(Event::Run(action::action("agent.login").unwrap()), t0);
    state.update_at(key("enter"), t0);
    assert_eq!(state.focus(), Focus::Dialog(Dialog::LoginCommand));
    (state, t0 + KEY_GUARD)
}

// Scenario: keymap > Default keys of confirmations > Confirmation key table
#[test]
fn each_key_of_the_confirmation_key_table_has_its_effect() {
    // confirm.yes: `y` and `enter`.
    for yes in ["y", "enter"] {
        let mut state = busy();
        run(&mut state, "app.quit");
        press(&mut state, &[yes]);
        assert_eq!(state.exit().map(|exit| exit.status()), Some(0), "{yes}");
    }
    // confirm.no: `n` and `esc` close the confirmation and answer no.
    for no in ["n", "esc"] {
        let mut state = busy();
        run(&mut state, "app.quit");
        press(&mut state, &[no]);
        assert_eq!(state.focus(), Focus::Composer, "{no}");
        assert_eq!(state.exit(), None, "{no}");
    }
    // confirm.toggle, list.up and list.down in the confirmation with a list.
    let (mut state, later) = login_confirm();
    assert_eq!(state.login_confirm().unwrap().selected, 0);
    state.update_at(key("down"), later);
    assert_eq!(state.login_confirm().unwrap().selected, 1);
    let before: Vec<bool> = state
        .login_confirm()
        .unwrap()
        .env
        .iter()
        .map(|e| e.enabled)
        .collect();
    state.update_at(key("space"), later);
    let after: Vec<bool> = state
        .login_confirm()
        .unwrap()
        .env
        .iter()
        .map(|e| e.enabled)
        .collect();
    assert_eq!(after[0], before[0], "only the selected entry changes");
    assert_ne!(after[1], before[1]);
    state.update_at(key("up"), later);
    assert_eq!(state.login_confirm().unwrap().selected, 0);
    state.update_at(key("space"), later);
    assert_ne!(state.login_confirm().unwrap().env[0].enabled, before[0]);
    // `y` answers yes in the login command confirmation.
    state.update_at(key("y"), later);
    assert!(state.take_login_command().is_some());
    // `n` answers no.
    let (mut state, later) = login_confirm();
    state.update_at(key("n"), later);
    assert_ne!(state.focus(), Focus::Dialog(Dialog::LoginCommand));
    assert!(state.take_login_command().is_none());
    // `space` does nothing in a confirmation with no list.
    let mut state = busy();
    run(&mut state, "app.quit");
    press(&mut state, &["space"]);
    assert_eq!(state.focus(), Focus::Dialog(Dialog::Quit { working: 1 }));
}

// ---- The forms ----

fn choice(value: &str) -> Choice {
    Choice {
        value: value.to_owned(),
        title: None,
    }
}

fn field(name: &str, kind: FieldKind) -> FormField {
    FormField {
        name: name.to_owned(),
        title: None,
        description: None,
        required: false,
        kind,
        default: None,
    }
}

/// A form with the fields `pick` (two entries to select), `name` (text) and
/// `later` (text), after the key guard.
fn form(message: &str) -> (State, Instant) {
    let mut state = base();
    let text = || FieldKind::Text {
        choices: None,
        min_length: None,
        max_length: None,
        format: None,
        pattern: None,
    };
    state.update(update_of(
        "s1",
        SessionUpdate::RequestWaiting(PendingRequest {
            id: "q1".into(),
            kind: RequestKind::Question(Box::new(Question {
                message: message.to_owned(),
                mode: QuestionMode::Form(FormSchema {
                    title: None,
                    description: None,
                    fields: vec![
                        field(
                            "pick",
                            FieldKind::MultiChoice {
                                choices: vec![choice("a"), choice("b")],
                                min_items: None,
                                max_items: None,
                            },
                        ),
                        field("name", text()),
                        field("later", text()),
                    ],
                }),
                tool_call: None,
                complete: false,
            })),
        }),
    ));
    assert_eq!(state.focus(), Focus::Dialog(Dialog::Question));
    (state, Instant::now() + Duration::from_secs(1))
}

fn at(state: &mut State, names: &[&str], time: Instant) {
    for name in names {
        state.update_at(key(name), time);
    }
}

fn form_lines(state: &State) -> Vec<String> {
    state.permission_layout().expect("the form shows").lines()
}

// Scenario: keymap > Default keys of forms > Form key table
#[test]
fn each_key_of_the_form_key_table_has_its_effect() {
    // form.next: `tab` and `down`.
    for next in ["tab", "down"] {
        let (mut state, later) = form("Set");
        assert_eq!(state.question_focus().as_deref(), Some("pick"));
        // `down` moves inside the choice list first, and `tab` leaves it.
        at(&mut state, &["tab"], later);
        assert_eq!(state.question_focus().as_deref(), Some("name"), "{next}");
        at(&mut state, &[next], later);
        assert_eq!(state.question_focus().as_deref(), Some("later"), "{next}");
        // form.previous: `shift+tab` and `up`.
        for previous in ["shift+tab", "up"] {
            let (mut state, later) = form("Set");
            at(&mut state, &["tab", "tab", previous], later);
            assert_eq!(
                state.question_focus().as_deref(),
                Some("name"),
                "{previous}"
            );
        }
    }
    // form.toggle: `space` changes one entry of a choice field.
    let (mut state, later) = form("Set");
    at(&mut state, &["space"], later);
    assert!(form_lines(&state).iter().any(|line| line.contains("[x] a")));
    at(&mut state, &["space"], later);
    assert!(form_lines(&state).iter().any(|line| line.contains("[ ] a")));
    // form.accept: `enter` goes to the next field.
    let (mut state, later) = form("Set");
    at(&mut state, &["tab", "enter"], later);
    assert_eq!(state.question_focus().as_deref(), Some("later"));
    // form.accept: `enter` presses the button that has the focus.
    let (mut state, later) = form("Set");
    state.take_commands();
    while state.question_focus().as_deref() != Some("Submit") {
        at(&mut state, &["tab"], later);
    }
    at(&mut state, &["enter"], later);
    assert!(state.permission_layout().is_none());
    assert!(matches!(
        state.take_commands().as_slice(),
        [ModelCommand::AnswerQuestion {
            answer: QuestionAnswer::Form(_),
            ..
        }]
    ));
    let (mut state, later) = form("Set");
    state.take_commands();
    while state.question_focus().as_deref() != Some("Decline") {
        at(&mut state, &["tab"], later);
    }
    at(&mut state, &["enter"], later);
    assert!(matches!(
        state.take_commands().as_slice(),
        [ModelCommand::AnswerQuestion {
            answer: QuestionAnswer::Decline,
            ..
        }]
    ));
    // form.cancel: `esc` dismisses the form.
    let (mut state, later) = form("Set");
    state.take_commands();
    at(&mut state, &["esc"], later);
    assert!(state.permission_layout().is_none());
    assert!(
        state
            .take_commands()
            .iter()
            .any(|command| matches!(command, ModelCommand::AnswerQuestion { .. }))
    );
    // form.scroll_down and form.scroll_up scroll a long message.
    let long = numbered("line ", 80);
    let (mut state, later) = form(&long);
    let top = form_lines(&state);
    at(&mut state, &["ctrl+d"], later);
    let scrolled = form_lines(&state);
    assert_ne!(scrolled, top);
    at(&mut state, &["ctrl+u"], later);
    assert_eq!(form_lines(&state), top);
}

// ---- The lists ----

/// A busy session with the queued prompts `p1` to `p{count}`, and the queue open.
fn queue(count: usize) -> State {
    let mut state = busy();
    state.take_commands();
    for n in 1..=count {
        typed(&mut state, &format!("p{n}"));
        press(&mut state, &["enter"]);
    }
    state.take_commands();
    run(&mut state, "queue.open");
    assert_eq!(state.focus(), Focus::Overlay(Overlay::Queue));
    state
}

fn selected(state: &State) -> usize {
    state.queue_view().expect("the queue is open").selected
}

fn queued(state: &State) -> Vec<String> {
    state
        .queue_view()
        .expect("the queue is open")
        .rows
        .into_iter()
        .map(|row| row.text.rsplit(": ").next().unwrap_or_default().to_owned())
        .collect()
}

// Scenario: keymap > Default keys of lists and popups > List key table
#[test]
fn each_key_of_the_list_key_table_has_its_effect() {
    // list.up, list.down, list.first, list.last.
    let mut state = queue(30);
    assert_eq!(selected(&state), 0);
    press(&mut state, &["down", "down"]);
    assert_eq!(selected(&state), 2);
    press(&mut state, &["up"]);
    assert_eq!(selected(&state), 1);
    press(&mut state, &["end"]);
    assert_eq!(selected(&state), 29);
    press(&mut state, &["home"]);
    assert_eq!(selected(&state), 0);
    // list.page_down and list.page_up.
    press(&mut state, &["pagedown"]);
    let page = selected(&state);
    assert!(page > 1, "a page down goes over more than one row");
    press(&mut state, &["pagedown", "pageup"]);
    assert_eq!(selected(&state), page);
    press(&mut state, &["pageup"]);
    assert_eq!(selected(&state), 0);
    // list.accept uses the selected row, and list.cancel closes with no effect.
    let mut state = queue(3);
    press(&mut state, &["down", "enter"]);
    assert_eq!(state.focus(), Focus::Composer);
    assert_eq!(state.draft(), "p2");
    let mut state = queue(3);
    press(&mut state, &["esc"]);
    assert_eq!(state.focus(), Focus::Composer);
    assert_eq!(state.draft(), "");
    // queue.remove, queue.move_up and queue.move_down.
    let mut state = queue(3);
    press(&mut state, &["down", "delete"]);
    assert_eq!(queued(&state), ["p1", "p3"]);
    let mut state = queue(3);
    press(&mut state, &["down", "alt+up"]);
    assert_eq!(queued(&state), ["p2", "p1", "p3"]);
    press(&mut state, &["alt+down"]);
    assert_eq!(queued(&state), ["p1", "p2", "p3"]);
    // subagent.cancel stops the selected subagent.
    let mut state = base();
    state.update(update_of(
        "s1",
        SessionUpdate::Subagent(Box::new(SubagentUpdate {
            session: "c1".into(),
            title: Field::Value("Explore".into()),
            can_cancel: Field::Value(true),
            state: Field::Value(ChildState {
                state: ReportedState::Running,
                stop_reason: None,
            }),
            ..SubagentUpdate::default()
        })),
    ));
    state.take_commands();
    run(&mut state, "subagent.view");
    press(&mut state, &["ctrl+x"]);
    assert_eq!(commands(&mut state), [ModelCommand::Interrupt("c1".into())]);
}

// ---- The session list ----

/// The session list with the live session `s1` and the stored session `old`.
fn sessions() -> State {
    let mut state = State::default();
    state.set_directory(PathBuf::from("/work"));
    state.update(Event::Agent(AgentEvent::Abilities {
        abilities: Abilities {
            list_sessions: true,
            delete_session: true,
            fork_session: true,
            rename_session: true,
            close_session: true,
            archive: true,
            ..Abilities::default()
        },
        auth_methods: Vec::new(),
    }));
    state.update(connected());
    state.update(opened("s1"));
    state.take_commands();
    press(&mut state, &["f2"]);
    state.take_commands();
    state.update(Event::Agent(AgentEvent::SessionList {
        sessions: vec![StoredSession {
            id: "old".into(),
            cwd: PathBuf::from("/work"),
            title: Some("Old one".to_owned()),
            updated_at: Some(SystemTime::UNIX_EPOCH + Duration::from_secs(1_796_464_800)),
        }],
        next_cursor: None,
    }));
    state
}

/// Move the selection to the first row that `wanted` accepts.
fn select(state: &mut State, wanted: impl Fn(&SessionListRow) -> bool) {
    for _ in 0..10 {
        let view = state.session_list().expect("the list is open");
        if wanted(&view.rows[view.selected]) {
            return;
        }
        press(state, &["down"]);
    }
    panic!("no such row");
}

fn live(row: &SessionListRow) -> bool {
    matches!(row, SessionListRow::Live { .. })
}

fn stored(row: &SessionListRow) -> bool {
    matches!(row, SessionListRow::Stored { .. })
}

// Scenario: keymap > Default keys of the session list > Session list key table
#[test]
fn each_key_of_the_session_list_key_table_has_its_effect() {
    // sessions.scope: `tab` changes between this directory and all directories,
    // and with the archive capability also to `Archived`.
    let mut state = sessions();
    assert_eq!(
        state.session_list().unwrap().scope,
        SessionScope::ThisDirectory
    );
    press(&mut state, &["tab"]);
    assert_eq!(
        state.session_list().unwrap().scope,
        SessionScope::AllDirectories
    );
    press(&mut state, &["tab"]);
    assert_eq!(state.session_list().unwrap().scope, SessionScope::Archived);
    press(&mut state, &["tab"]);
    assert_eq!(
        state.session_list().unwrap().scope,
        SessionScope::ThisDirectory
    );
    // session.new makes a new session.
    let mut state = sessions();
    press(&mut state, &["ctrl+n"]);
    assert!(
        commands(&mut state)
            .iter()
            .any(|command| matches!(command, ModelCommand::NewSession { .. }))
    );
    // session.rename opens the input of the title.
    let mut state = sessions();
    select(&mut state, live);
    press(&mut state, &["ctrl+r"]);
    assert_eq!(state.focus(), Focus::Dialog(Dialog::Rename));
    press(&mut state, &["ctrl+u"]);
    typed(&mut state, "New title");
    press(&mut state, &["enter"]);
    assert_eq!(
        commands(&mut state),
        [ModelCommand::SetTitle {
            session: "s1".into(),
            title: "New title".to_owned(),
        }]
    );
    let mut state = sessions();
    select(&mut state, stored);
    press(&mut state, &["ctrl+r"]);
    press(&mut state, &["ctrl+u"]);
    typed(&mut state, "Other title");
    press(&mut state, &["enter"]);
    assert_eq!(
        commands(&mut state),
        [ModelCommand::SetTitle {
            session: "old".into(),
            title: "Other title".to_owned(),
        }]
    );
    // session.fork forks the selected session.
    let mut state = sessions();
    select(&mut state, live);
    press(&mut state, &["ctrl+f"]);
    assert!(
        commands(&mut state)
            .iter()
            .any(|command| matches!(command, ModelCommand::ForkSession { id, .. } if id.0 == "s1"))
    );
    // session.close closes the selected live session.
    let mut state = sessions();
    select(&mut state, live);
    press(&mut state, &["ctrl+w"]);
    assert!(
        commands(&mut state)
            .iter()
            .any(|command| matches!(command, ModelCommand::CloseSession(id) if id.0 == "s1"))
    );
    // session.delete deletes the selected stored session, after a confirmation.
    for delete in ["delete", "ctrl+d"] {
        let mut state = sessions();
        select(&mut state, stored);
        press(&mut state, &[delete]);
        assert_eq!(state.focus(), Focus::Dialog(Dialog::Confirm), "{delete}");
        assert_eq!(
            state.confirmation_text(),
            Some("Delete this session for ever?"),
            "{delete}"
        );
        press(&mut state, &["y"]);
        assert!(
            commands(&mut state)
                .iter()
                .any(|command| matches!(command, ModelCommand::DeleteSession(id) if id.0 == "old")),
            "{delete}"
        );
    }
    // session.archive archives the selected stored session, with no confirmation.
    let mut state = sessions();
    select(&mut state, stored);
    press(&mut state, &["ctrl+a"]);
    assert!(
        commands(&mut state)
            .iter()
            .any(|command| matches!(command, ModelCommand::ArchiveSession(id) if id.0 == "old"))
    );
    // The keys of the list context: `down` and `up` select, `esc` closes.
    let mut state = sessions();
    let first = state.session_list().unwrap().selected;
    press(&mut state, &["down"]);
    assert_eq!(state.session_list().unwrap().selected, first + 1);
    press(&mut state, &["up"]);
    assert_eq!(state.session_list().unwrap().selected, first);
    press(&mut state, &["esc"]);
    assert_eq!(state.focus(), Focus::Composer);
}

// ---- The provider sheet ----

fn provider_info(id: &str, required: bool, enabled: bool) -> ProviderInfo {
    ProviderInfo {
        id: id.to_owned(),
        required,
        current: enabled.then(|| ("anthropic".to_owned(), "https://llm.example".to_owned())),
    }
}

/// The provider sheet, open on the rows `main` and `alt`.
fn provider_sheet(main_required: bool) -> State {
    let mut state = State::default();
    state.update(Event::Agent(AgentEvent::Abilities {
        abilities: Abilities {
            providers: true,
            ..Abilities::default()
        },
        auth_methods: Vec::new(),
    }));
    state.update(connected());
    state.update(opened("s1"));
    state.take_commands();
    run(&mut state, "providers.view");
    assert_eq!(commands(&mut state), [ModelCommand::ListProviders]);
    state.update(Event::Agent(AgentEvent::ProviderList(vec![
        provider_info("main", main_required, true),
        provider_info("alt", false, true),
    ])));
    state
}

// Scenario: keymap > Default keys of the provider sheet > Provider key table
#[test]
fn each_key_of_the_provider_key_table_has_its_effect() {
    // providers.disable: `x` disables the selected provider.
    let mut state = provider_sheet(false);
    press(&mut state, &["x"]);
    assert_eq!(
        commands(&mut state),
        [ModelCommand::DisableProvider("main".to_owned())]
    );
    let mut state = provider_sheet(false);
    press(&mut state, &["down", "x"]);
    assert_eq!(
        commands(&mut state),
        [ModelCommand::DisableProvider("alt".to_owned())]
    );
    // The keys of `list.up` to `list.cancel` work, and `list.accept` has no effect.
    let mut state = provider_sheet(false);
    press(&mut state, &["down"]);
    assert_eq!(state.provider_sheet().unwrap().selected, 1);
    press(&mut state, &["up"]);
    assert_eq!(state.provider_sheet().unwrap().selected, 0);
    press(&mut state, &["end"]);
    assert_eq!(state.provider_sheet().unwrap().selected, 1);
    press(&mut state, &["home"]);
    assert_eq!(state.provider_sheet().unwrap().selected, 0);
    press(&mut state, &["enter"]);
    assert_eq!(state.focus(), Focus::Overlay(Overlay::Providers));
    assert!(commands(&mut state).is_empty());
    press(&mut state, &["esc"]);
    assert_eq!(state.focus(), Focus::Composer);
}

// Scenario: keymap > Default keys of the provider sheet > Letter x elsewhere
#[test]
fn the_letter_x_in_the_palette_is_filter_text() {
    let mut state = provider_sheet(false);
    press(&mut state, &["esc"]);
    press(&mut state, &["ctrl+p"]);

    typed(&mut state, "x");

    assert_eq!(state.palette().unwrap().filter, "x");
    assert!(commands(&mut state).is_empty());
}
