//! State and layout tests of the `elicitation` capability: the form and the
//! URL dialog, the keys, the checks, the answers and the notes. The wire
//! rules have their tests in `lott-acp`.

use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime};

use lott_core::model::{
    Choice, FieldKind, FormField, FormSchema, FormValue, OptionKind, PendingRequest,
    PermissionOption, Question, QuestionMode, ReportedState, RequestKind, SessionEvent,
    SessionMark, SessionUpdate, StateReport, SubagentUpdate, ToolCallUpdate,
};
use lott_core::settings::NotifyEvent;
use lott_core::shell::{Dialog, Focus, Overlay};
use lott_core::{
    AgentEvent, Event, Key, KeyCode, ModelCommand, OpenOutcome, QuestionAnswer, Settings, State,
};

struct Rig {
    state: State,
    base: Instant,
}

fn text_kind() -> FieldKind {
    FieldKind::Text {
        choices: None,
        min_length: None,
        max_length: None,
        format: None,
        pattern: None,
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

fn text(name: &str) -> FormField {
    field(name, text_kind())
}

fn required(mut field: FormField) -> FormField {
    field.required = true;
    field
}

fn choices(values: &[&str]) -> Vec<Choice> {
    values
        .iter()
        .map(|v| Choice {
            value: (*v).to_owned(),
            title: None,
        })
        .collect()
}

fn single(name: &str, values: &[&str]) -> FormField {
    field(
        name,
        FieldKind::Text {
            choices: Some(choices(values)),
            min_length: None,
            max_length: None,
            format: None,
            pattern: None,
        },
    )
}

fn multi(name: &str, values: &[&str]) -> FormField {
    field(
        name,
        FieldKind::MultiChoice {
            choices: choices(values),
            min_items: None,
            max_items: None,
        },
    )
}

fn schema(fields: Vec<FormField>) -> FormSchema {
    FormSchema {
        title: None,
        description: None,
        fields,
    }
}

impl Rig {
    fn new() -> Rig {
        Rig::sized(80, 24)
    }

    fn sized(columns: u16, rows: u16) -> Rig {
        let mut settings = Settings::default();
        settings.ui.animations = false;
        let base = Instant::now();
        let mut state = State::new(settings, Vec::new());
        state.update_at(Event::Resize { columns, rows }, base);
        state.update_at(
            Event::Agent(AgentEvent::Connected {
                name: "Fake Agent".to_owned(),
            }),
            base,
        );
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

    fn keys(&mut self, names: &[&str]) {
        for name in names {
            self.key(name, 500);
        }
    }

    fn typed(&mut self, text: &str) {
        for c in text.chars() {
            self.send(Event::Key(Key::plain(KeyCode::Char(c))), 500);
        }
    }

    fn update_for(&mut self, session: &str, update: SessionUpdate) {
        self.send(
            Event::Agent(AgentEvent::Session(SessionEvent::Update {
                session: session.into(),
                time: Some(SystemTime::UNIX_EPOCH),
                update,
            })),
            0,
        );
    }

    fn ask_in(&mut self, session: &str, id: &str, question: Question) {
        self.update_for(
            session,
            SessionUpdate::RequestWaiting(PendingRequest {
                id: id.into(),
                kind: RequestKind::Question(Box::new(question)),
            }),
        );
    }

    fn form_of(message: &str, schema: FormSchema) -> Question {
        Question {
            message: message.to_owned(),
            mode: QuestionMode::Form(schema),
            tool_call: None,
            complete: false,
        }
    }

    fn url_of(message: &str, id: &str, url: &str) -> Question {
        Question {
            message: message.to_owned(),
            mode: QuestionMode::Url {
                elicitation_id: id.to_owned(),
                url: url.to_owned(),
            },
            tool_call: None,
            complete: false,
        }
    }

    /// A form question of `s1` with the request ID `q1`.
    fn form(&mut self, message: &str, schema: FormSchema) {
        self.ask_in("s1", "q1", Rig::form_of(message, schema));
    }

    fn url(&mut self, url: &str) {
        self.ask_in("s1", "q1", Rig::url_of("Sign in to continue", "e1", url));
    }

    fn permission(&mut self, session: &str, id: &str) {
        self.update_for(
            session,
            SessionUpdate::RequestWaiting(PendingRequest {
                id: id.into(),
                kind: RequestKind::Permission {
                    tool_call: None,
                    options: vec![PermissionOption {
                        id: "yes".into(),
                        name: "Yes".into(),
                        kind: OptionKind::AllowOnce,
                    }],
                    details: None,
                },
            }),
        );
    }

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

    /// The hints of the footer, as the footer shows them.
    fn hints(&self) -> String {
        self.state
            .permission_layout()
            .map(|layout| lott_core::join_hints(&layout.hints))
            .unwrap_or_default()
    }

    /// The position fact of the title row.
    fn fact(&self) -> Option<String> {
        self.state
            .permission_layout()
            .and_then(|layout| layout.fact)
    }

    fn shows(&self, text: &str) -> bool {
        self.lines().iter().any(|line| line.contains(text))
    }

    fn open(&self) -> bool {
        self.state.permission_layout().is_some()
    }

    fn focus(&self) -> String {
        self.state.question_focus().expect("a question shows")
    }

    fn answers(&mut self) -> Vec<(String, QuestionAnswer)> {
        self.state
            .take_commands()
            .into_iter()
            .filter_map(|command| match command {
                ModelCommand::AnswerQuestion { request, answer } => Some((request.0, answer)),
                _ => None,
            })
            .collect()
    }

    fn transcript(&self) -> Vec<String> {
        self.state
            .transcript_frame(80, 100)
            .rows
            .into_iter()
            .map(|row| row.plain_text().trim().to_owned())
            .filter(|line| !line.is_empty())
            .collect()
    }

    /// Submit the form that shows, after the key guard.
    fn submit(&mut self) {
        while self.focus() != "Submit" {
            self.key("tab", 500);
        }
        self.key("enter", 500);
    }
}

fn accepted(content: Vec<(&str, FormValue)>) -> Vec<(String, QuestionAnswer)> {
    vec![(
        "q1".to_owned(),
        QuestionAnswer::Form(
            content
                .into_iter()
                .map(|(n, v)| (n.to_owned(), v))
                .collect(),
        ),
    )]
}

fn position(lines: &[String], text: &str) -> usize {
    lines
        .iter()
        .position(|line| line.contains(text))
        .unwrap_or_else(|| panic!("no line has {text:?}: {lines:#?}"))
}

// Scenario: elicitation > Question > Form question of the visible session
#[test]
fn a_form_question_of_the_visible_session_shows_a_form_with_the_keys() {
    let mut rig = Rig::new();
    rig.form("Which database?", schema(vec![text("name")]));

    assert!(rig.shows("Which database?"));
    assert_eq!(rig.state.focus(), Focus::Dialog(Dialog::Question));
    assert_eq!(rig.state.focus().context(), lott_core::Context::Form);
}

// Scenario: elicitation > Questions in the queue of requests > Permission request before a question
#[test]
fn a_question_waits_for_the_permission_request_that_came_first() {
    let mut rig = Rig::new();
    rig.permission("s1", "p1");
    rig.form("Which database?", schema(vec![]));

    assert_eq!(rig.state.focus(), Focus::Dialog(Dialog::Permission));
    assert_eq!(rig.fact().as_deref(), Some("1 of 2"));
    rig.key("enter", 500);

    assert_eq!(rig.state.focus(), Focus::Dialog(Dialog::Question));
    assert!(rig.shows("Which database?"));
}

// Scenario: elicitation > Questions in the queue of requests > Question of a session that is not visible
#[test]
fn a_question_of_a_session_that_is_not_visible_shows_when_it_becomes_visible() {
    let mut rig = Rig::new();
    rig.send(
        Event::Agent(AgentEvent::Session(SessionEvent::Opened {
            id: "s2".into(),
            cwd: PathBuf::from("/work"),
            additional_directories: Vec::new(),
        })),
        0,
    );
    rig.ask_in("s2", "q1", Rig::form_of("Which database?", schema(vec![])));
    assert_eq!(rig.state.visible().unwrap().id.0, "s1");

    assert!(!rig.open());
    rig.state.update(Event::Run(
        lott_core::action::action("session.next").unwrap(),
    ));
    assert!(rig.shows("Which database?"));
}

fn announce_child(rig: &mut Rig, child: &str, title: &str) {
    rig.update_for(
        "s1",
        SessionUpdate::Subagent(Box::new(SubagentUpdate {
            session: child.into(),
            title: lott_core::model::Field::Value(title.into()),
            state: lott_core::model::Field::Value(lott_core::model::ChildState {
                state: ReportedState::Running,
                stop_reason: None,
            }),
            ..SubagentUpdate::default()
        })),
    );
}

// Scenario: elicitation > Questions in the queue of requests > Question of a child session
#[test]
fn a_question_of_a_child_session_starts_with_the_subagent_line() {
    let mut rig = Rig::new();
    announce_child(&mut rig, "c1", "Review the tests");

    rig.ask_in("c1", "q1", Rig::form_of("Which database?", schema(vec![])));

    let lines = rig.lines();
    assert_eq!(lines[0], "Question from Fake Agent");
    assert_eq!(lines[1], "Subagent Review the tests");
}

#[test]
fn a_question_of_a_child_shows_in_the_dialog_of_the_root_session_over_a_child_view() {
    let mut rig = Rig::new();
    announce_child(&mut rig, "c1", "Explore");
    rig.state.update(Event::Run(
        lott_core::action::action("subagent.view").unwrap(),
    ));
    rig.key("enter", 0);
    assert!(rig.state.child_view_open());

    rig.ask_in("c1", "q1", Rig::form_of("Which one?", schema(vec![])));

    assert_eq!(rig.lines()[1], "Subagent Explore");
    assert_eq!(rig.state.focus(), Focus::Dialog(Dialog::Question));
    rig.key("enter", 500);
    assert_eq!(rig.answers(), accepted(vec![]));
}

#[test]
fn a_question_of_a_child_marks_the_root_session_that_is_not_visible() {
    let mut rig = Rig::new();
    announce_child(&mut rig, "c1", "Explore");
    rig.send(
        Event::Agent(AgentEvent::Session(SessionEvent::Opened {
            id: "s2".into(),
            cwd: PathBuf::from("/work"),
            additional_directories: Vec::new(),
        })),
        0,
    );
    rig.state.update(Event::Run(
        lott_core::action::action("session.next").unwrap(),
    ));
    assert_eq!(rig.state.visible().unwrap().id.0, "s2");

    rig.ask_in("c1", "q1", Rig::form_of("Which one?", schema(vec![])));

    assert!(!rig.open());
    assert_eq!(
        rig.state.sessions().mark(&"s1".into()),
        Some(SessionMark::NeedsUser)
    );
}

// Scenario: elicitation > Questions in the queue of requests > Viewer over a form
#[test]
fn a_viewer_sets_the_form_aside_and_the_form_comes_back() {
    let mut rig = Rig::new();
    rig.form("Which database?", schema(vec![text("name")]));
    rig.typed("abc");

    rig.key("f3", 500);
    assert_eq!(rig.state.focus(), Focus::Overlay(Overlay::TranscriptViewer));
    assert!(rig.state.permission_aside());
    assert_eq!(
        lott_core::permission::ASIDE_TEXT,
        "A request waits. Close this view to answer."
    );
    assert!(!rig.open());

    rig.key("q", 600);
    assert!(rig.shows("Which database?"));
    assert!(rig.shows("abc"));
}

// Scenario: elicitation > Key guard of a question > Enter during the guard
#[test]
fn enter_on_open_during_the_guard_starts_no_program_and_sends_no_response() {
    let mut rig = Rig::new();
    rig.url("https://auth.example.com/x");
    assert_eq!(rig.focus(), "Open");

    rig.key("enter", 100);

    assert_eq!(rig.state.take_open_request(), None);
    assert!(rig.answers().is_empty());
}

// Scenario: elicitation > Key guard of a question > Enter after the guard
#[test]
fn enter_after_the_guard_answers_a_form_with_no_field() {
    let mut rig = Rig::new();
    rig.form("Continue?", schema(vec![]));

    rig.key("enter", 500);

    assert_eq!(rig.answers(), accepted(vec![]));
}

// Scenario: elicitation > Question that ends without the user > Agent cancels the question
#[test]
fn the_form_closes_when_the_agent_ends_the_request() {
    let mut rig = Rig::new();
    rig.form("Which database?", schema(vec![text("name")]));
    assert!(rig.open());

    rig.update_for("s1", SessionUpdate::RequestEnded("q1".into()));

    assert!(!rig.open());
    assert_eq!(
        rig.state.footer_message(),
        Some("The agent withdrew the question")
    );
}

// Scenario: elicitation > Question that ends without the user > Interrupt with a question that waits
#[test]
fn esc_in_a_permission_dialog_leaves_no_form_and_interrupts_the_turn() {
    let mut rig = Rig::new();
    rig.update_for(
        "s1",
        SessionUpdate::State(StateReport {
            state: ReportedState::Running,
            stop_reason: None,
            background: None,
        }),
    );
    rig.permission("s1", "p1");
    rig.form("Which database?", schema(vec![]));
    rig.state.take_commands();

    rig.key("esc", 500);

    assert!(
        rig.state
            .take_commands()
            .contains(&ModelCommand::Interrupt("s1".into()))
    );
    assert!(!rig.open());
}

// Scenario: elicitation > Layout of a form > Form with one field
#[test]
fn a_form_shows_its_parts_in_order() {
    let mut rig = Rig::new();
    rig.form("Which database?", schema(vec![text("name")]));

    let lines = rig.lines();
    let order = [
        position(&lines, "Question from Fake Agent"),
        position(&lines, "Which database?"),
        position(&lines, "name"),
        position(&lines, "Submit"),
    ];
    assert!(order.windows(2).all(|w| w[0] < w[1]), "{lines:#?}");
    assert!(lines[order[3]].contains("Decline"));
    assert!(lines[order[3]].find("Submit") < lines[order[3]].find("Decline"));
}

// Scenario: elicitation > Layout of a form > Markdown marks in the message
#[test]
fn the_message_of_a_form_is_plain_text() {
    let mut rig = Rig::new();
    rig.form("Pick **one**", schema(vec![]));

    assert!(rig.shows("Pick **one**"));
}

// Scenario: elicitation > Layout of a form > Schema with a title and a description
#[test]
fn the_title_of_the_schema_shows_above_the_message_and_the_description_under_it() {
    let mut rig = Rig::new();
    let mut schema = schema(vec![]);
    schema.title = Some("Database".to_owned());
    schema.description = Some("Used for the tests".to_owned());
    rig.form("Which database?", schema);

    let lines = rig.lines();
    assert!(position(&lines, "Database") < position(&lines, "Which database?"));
    assert!(position(&lines, "Which database?") < position(&lines, "Used for the tests"));
}

// Scenario: elicitation > No links in a question > URL in the message of a form
#[test]
fn a_url_in_the_message_of_a_form_shows_as_text() {
    let mut rig = Rig::new();
    rig.form("Read https://a.example first", schema(vec![]));

    assert!(rig.shows("Read https://a.example first"));
    // No span of the dialog carries a hyperlink.
    let layout = rig.state.permission_layout().unwrap();
    assert!(
        layout
            .rows
            .iter()
            .flat_map(|row| &row.spans)
            .all(|span| span.style.link.is_none())
    );
}

// Scenario: elicitation > Order of the fields > Keys that are not in alphabetical order
#[test]
fn the_fields_keep_the_order_of_the_agent() {
    let mut rig = Rig::new();
    rig.form(
        "Set",
        schema(vec![text("zeta"), text("alpha"), text("mid")]),
    );

    let lines = rig.lines();
    assert!(position(&lines, "zeta") < position(&lines, "alpha"));
    assert!(position(&lines, "alpha") < position(&lines, "mid"));
}

// Scenario: elicitation > Order of the fields > No property
#[test]
fn a_form_with_no_property_shows_the_buttons_and_focuses_submit() {
    let mut rig = Rig::new();
    rig.form("Continue with the deploy?", schema(vec![]));

    assert!(rig.shows("Continue with the deploy?"));
    assert!(rig.shows("Submit"));
    assert!(rig.shows("Decline"));
    assert_eq!(rig.focus(), "Submit");
}

// Scenario: elicitation > Label of a field > Required field with a title
#[test]
fn a_required_field_shows_its_title_a_star_and_its_description() {
    let mut rig = Rig::new();
    let mut db = required(text("db_name"));
    db.title = Some("Database name".to_owned());
    db.description = Some("Lower case".to_owned());
    rig.form("Set", schema(vec![db]));

    let lines = rig.lines();
    assert!(lines.iter().any(|l| l.contains("Database name *")));
    assert!(position(&lines, "Database name *") < position(&lines, "Lower case"));
}

// Scenario: elicitation > Label of a field > Field with no title
#[test]
fn a_field_with_no_title_shows_its_name_without_a_star() {
    let mut rig = Rig::new();
    rig.form("Set", schema(vec![text("port")]));

    let lines = rig.lines();
    let line = &lines[position(&lines, "port")];
    assert!(line.contains("port") && !line.contains('*'));
}

/// A single or multi choice with one titled entry: `eu` shown as `Europe`.
fn titled(name: &str, multiple: bool) -> FormField {
    let entries = vec![Choice {
        value: "eu".into(),
        title: Some("Europe".into()),
    }];
    let kind = if multiple {
        FieldKind::MultiChoice {
            choices: entries,
            min_items: None,
            max_items: None,
        }
    } else {
        FieldKind::Text {
            choices: Some(entries),
            min_length: None,
            max_length: None,
            format: None,
            pattern: None,
        }
    };
    field(name, kind)
}

// Scenario: elicitation > Field types > Field table
#[test]
fn each_property_type_has_its_field_and_its_value_in_the_answer() {
    let mut rig = Rig::sized(80, 60);
    let number = |integer| FieldKind::Number {
        integer,
        minimum: None,
        maximum: None,
    };
    rig.form(
        "Set",
        schema(vec![
            text("name"),
            single("kind", &["a", "b"]),
            titled("region", false),
            field("ratio", number(false)),
            field("port", number(true)),
            field("tls", FieldKind::Boolean),
            multi("tags", &["x", "y"]),
            titled("zones", true),
        ]),
    );

    // The field of each row.
    assert!(rig.shows("( ) a") && rig.shows("( ) b"));
    assert!(rig.shows("( ) Europe"));
    assert!(rig.shows("( ) Yes") && rig.shows("( ) No"));
    assert!(rig.shows("[ ] x") && rig.shows("[ ] y"));
    assert!(rig.shows("[ ] Europe"));
    for name in ["name", "ratio", "port"] {
        let lines = rig.lines();
        let at = position(&lines, name);
        // A text field has one input row and no entry under its label.
        assert!(!lines[at + 1].contains("( )") && !lines[at + 1].contains("[ ]"));
    }

    // The value of each row in the answer.
    rig.typed("n");
    rig.keys(&["tab", "space", "tab", "space", "tab"]);
    rig.typed("1.5");
    rig.key("tab", 500);
    rig.typed("7");
    rig.keys(&["tab", "space", "tab", "space", "tab", "space"]);
    rig.submit();
    assert_eq!(
        rig.answers(),
        accepted(vec![
            ("name", FormValue::Text("n".into())),
            ("kind", FormValue::Text("a".into())),
            ("region", FormValue::Text("eu".into())),
            ("ratio", FormValue::Number(1.5)),
            ("port", FormValue::Number(7.0)),
            ("tls", FormValue::Boolean(true)),
            ("tags", FormValue::List(vec!["x".into()])),
            ("zones", FormValue::List(vec!["eu".into()])),
        ])
    );
}

#[test]
fn the_input_row_of_a_focused_field_shows_under_a_tall_description() {
    let mut rig = Rig::sized(40, 12);
    let mut first = text("first");
    first.description = Some(
        (1..=30)
            .map(|n| format!("note {n}"))
            .collect::<Vec<_>>()
            .join("\n"),
    );
    rig.form("Set", schema(vec![first]));
    rig.typed("hunter2");

    let lines = rig.lines();
    assert!(lines.len() <= 8, "{lines:#?}");
    assert!(lines.iter().any(|l| l.contains("hunter2")), "{lines:#?}");
    assert!(lines.iter().any(|l| l.contains("Submit")));
}

#[test]
fn a_tall_url_question_scrolls_and_keeps_its_buttons() {
    let mut rig = Rig::sized(40, 12);
    let message = (1..=30)
        .map(|n| format!("line {n}"))
        .collect::<Vec<_>>()
        .join("\n");
    let blocks: String = (0..30).map(|n| format!("{n:04}")).collect();
    let url = format!("https://a.example/{blocks}");
    rig.ask_in("s1", "q1", Rig::url_of(&message, "e1", &url));

    let lines = rig.lines();
    assert!(lines.len() <= 8, "{lines:#?}");
    assert_eq!(lines[0], "Question from Fake Agent");
    assert!(lines.iter().any(|l| l.contains("Open")), "{lines:#?}");
    assert!(rig.hints().contains("Ctrl+D"));
    assert!(lines.iter().any(|l| l.contains("line 1")));

    // Page down to the end. Each page keeps its rows in the dialog, and the
    // pages together show the whole URL.
    let mut parts: Vec<String> = Vec::new();
    for _ in 0..40 {
        rig.key("ctrl+d", 500);
        let lines = rig.lines();
        assert!(lines.len() <= 8, "{lines:#?}");
        assert!(lines.iter().any(|l| l.contains("Open")));
        for line in lines {
            let line = line.trim_end().to_owned();
            if !line.is_empty() && url.contains(&line) && !parts.contains(&line) {
                parts.push(line);
            }
        }
    }
    assert!(rig.shows("Host: a.example"));
    parts.sort_by_key(|part| url.find(part.as_str()));
    assert_eq!(parts.concat(), url);
    for _ in 0..40 {
        rig.key("ctrl+u", 500);
    }
    assert!(rig.shows("line 1"));
}

// Scenario: elicitation > Question that lott cannot show > Property of an unknown type
#[test]
fn a_property_of_an_unknown_type_gets_cancel_and_a_warning_and_no_form() {
    let mut rig = Rig::new();
    let kind = FieldKind::Unsupported {
        type_name: "object".to_owned(),
    };
    rig.form("Set", schema(vec![field("o", kind)]));

    assert_eq!(
        rig.answers(),
        vec![("q1".to_owned(), QuestionAnswer::Cancel)]
    );
    assert!(!rig.open());
    assert!(
        rig.transcript()
            .contains(&"The agent asked a question that lott cannot show".to_owned())
    );
    assert!(rig.state.take_notifications().is_empty());
}

// Scenario: elicitation > Question that lott cannot show > Array of numbers
#[test]
fn an_array_of_numbers_gets_cancel() {
    let mut rig = Rig::new();
    let kind = FieldKind::Unsupported {
        type_name: "array".to_owned(),
    };
    rig.form("Set", schema(vec![field("a", kind)]));

    assert_eq!(
        rig.answers(),
        vec![("q1".to_owned(), QuestionAnswer::Cancel)]
    );
}

// Scenario: elicitation > Text fields > Text shows as typed
#[test]
fn a_text_field_shows_what_the_user_types() {
    let mut rig = Rig::new();
    let mut token = text("token");
    token.title = Some("Token name".to_owned());
    rig.form("Set", schema(vec![token]));

    rig.typed("hunter2");

    assert!(rig.shows("hunter2"));
}

// Scenario: elicitation > Text fields > Paste with two lines
#[test]
fn a_paste_with_two_lines_goes_in_with_a_space() {
    let mut rig = Rig::new();
    rig.form("Set", schema(vec![text("name")]));

    rig.send(Event::Paste("a\nb".to_owned()), 500);

    assert!(rig.shows("a b"));
}

#[test]
fn the_edit_keys_change_the_text_of_a_field() {
    let mut rig = Rig::new();
    rig.form("Set", schema(vec![text("name")]));
    rig.typed("abcd");
    rig.keys(&["left", "backspace", "home", "delete", "end"]);
    rig.typed("z");

    assert!(rig.shows("bdz"));
}

#[test]
fn a_text_wider_than_the_field_scrolls_with_the_caret() {
    let mut rig = Rig::sized(40, 24);
    rig.form("Set", schema(vec![text("name")]));
    rig.typed(&"x".repeat(80));
    rig.typed("END");

    let lines = rig.lines();
    assert!(lines.iter().any(|l| l.contains("END")));
    assert!(lines.iter().all(|l| l.chars().count() <= 40));
}

#[test]
fn a_text_of_wide_characters_scrolls_by_terminal_cells() {
    let mut rig = Rig::sized(40, 24);
    rig.form("Set", schema(vec![text("name")]));
    // Thirty characters of two cells each are 60 cells.
    let wide = "\u{6f22}".repeat(29) + "\u{5b57}";
    rig.typed(&wide);

    let layout = rig.state.permission_layout().unwrap();
    let input = layout
        .rows
        .iter()
        .find(|row| {
            row.spans
                .iter()
                .any(|span| span.style.reverse && span.text == " ")
        })
        .expect("the row with the caret");
    let cells: usize = input
        .spans
        .iter()
        .map(|span| lott_core::safety::display_width(&span.text))
        .sum();
    assert!(cells <= 38, "{cells} cells");
    let text = input.plain_text();
    assert!(text.contains('\u{5b57}'), "{text}");

    // The caret moves left over a wide character: it shows as the reversed cell.
    rig.key("left", 500);
    let layout = rig.state.permission_layout().unwrap();
    let input = layout
        .rows
        .iter()
        .find(|row| {
            row.spans
                .iter()
                .any(|span| span.style.reverse && span.text == "\u{5b57}")
        })
        .expect("the caret is on the last character");
    let cells: usize = input
        .spans
        .iter()
        .map(|span| lott_core::safety::display_width(&span.text))
        .sum();
    assert!(cells <= 38, "{cells} cells");
}

// Scenario: elicitation > Choice fields > Single choice
#[test]
fn a_single_choice_moves_its_selection() {
    let mut rig = Rig::new();
    let mut pick = single("pick", &["a", "b"]);
    pick.default = Some(FormValue::Text("a".into()));
    rig.form("Set", schema(vec![pick]));

    rig.keys(&["down", "space"]);

    assert!(rig.shows("( ) a"));
    assert!(rig.shows("(x) b"));
}

// Scenario: elicitation > Choice fields > Multi choice
#[test]
fn a_multi_choice_adds_and_removes_entries() {
    let mut rig = Rig::new();
    rig.form("Set", schema(vec![multi("tags", &["a", "b", "c"])]));

    rig.keys(&["space", "down", "down", "space"]);

    assert!(rig.shows("[x] a"));
    assert!(rig.shows("[ ] b"));
    assert!(rig.shows("[x] c"));
}

// Scenario: elicitation > Choice fields > Clear a single choice
#[test]
fn space_on_the_selected_entry_clears_it() {
    let mut rig = Rig::new();
    let mut pick = single("pick", &["a", "b"]);
    pick.default = Some(FormValue::Text("a".into()));
    rig.form("Set", schema(vec![pick]));
    assert!(rig.shows("(x) a"));

    rig.keys(&["space"]);

    assert!(rig.shows("( ) a"));
}

// Scenario: elicitation > Leave a choice list > Down on the last entry
#[test]
fn down_on_the_last_entry_moves_to_the_next_field() {
    let mut rig = Rig::new();
    rig.form(
        "Set",
        schema(vec![single("pick", &["a", "b"]), text("after")]),
    );

    rig.keys(&["down", "down"]);

    assert_eq!(rig.focus(), "after");
}

// Scenario: elicitation > Leave a choice list > Tab in the middle of a list
#[test]
fn tab_leaves_a_list_from_each_entry() {
    let mut rig = Rig::new();
    rig.form(
        "Set",
        schema(vec![
            single("pick", &["a", "b", "c", "d", "e"]),
            text("after"),
        ]),
    );

    rig.key("tab", 500);

    assert_eq!(rig.focus(), "after");
}

// Scenario: elicitation > Default values > Defaults of three fields
#[test]
fn the_fields_start_with_their_defaults() {
    let mut rig = Rig::new();
    let mut name = text("branch");
    name.default = Some(FormValue::Text("main".into()));
    let mut tls = field("tls", FieldKind::Boolean);
    tls.default = Some(FormValue::Boolean(true));
    let mut tags = multi("tags", &["a", "b"]);
    tags.default = Some(FormValue::List(vec!["a".into()]));
    rig.form("Set", schema(vec![name, tls, tags]));

    assert!(rig.shows("main"));
    assert!(rig.shows("(x) Yes"));
    assert!(rig.shows("[x] a"));
}

// Scenario: elicitation > Default values > Boolean with no default
#[test]
fn a_boolean_with_no_default_has_no_selection() {
    let mut rig = Rig::new();
    rig.form("Set", schema(vec![field("tls", FieldKind::Boolean)]));

    assert!(rig.shows("( ) Yes"));
    assert!(rig.shows("( ) No"));
}

// Scenario: elicitation > Default values > Default that is not an entry
#[test]
fn a_default_that_is_not_an_entry_is_ignored() {
    let mut rig = Rig::new();
    let mut pick = single("pick", &["a", "b"]);
    pick.default = Some(FormValue::Text("z".into()));
    rig.form("Set", schema(vec![pick]));

    assert!(rig.shows("( ) a"));
    assert!(rig.shows("( ) b"));
}

// Scenario: elicitation > Focus in a form > Enter goes to the next field
#[test]
fn enter_on_a_field_goes_to_the_next_field_and_sends_nothing() {
    let mut rig = Rig::new();
    rig.form("Set", schema(vec![text("name"), text("port")]));
    assert_eq!(rig.focus(), "name");

    rig.key("enter", 500);

    assert_eq!(rig.focus(), "port");
    assert!(rig.answers().is_empty());
}

// Scenario: elicitation > Focus in a form > Focus goes round
#[test]
fn tab_after_decline_goes_to_the_first_field() {
    let mut rig = Rig::new();
    rig.form("Set", schema(vec![text("name")]));
    rig.keys(&["tab", "tab"]);
    assert_eq!(rig.focus(), "Decline");

    rig.key("tab", 500);

    assert_eq!(rig.focus(), "name");
    rig.key("shift+tab", 500);
    assert_eq!(rig.focus(), "Decline");
}

fn rule(kind: FieldKind, required_field: bool) -> FormField {
    let mut field = field("f", kind);
    field.required = required_field;
    field
}

fn text_with(
    edit: impl FnOnce(&mut Vec<Option<u64>>, &mut Option<String>, &mut Option<String>),
) -> FieldKind {
    let mut lengths = vec![None, None];
    let mut format = None;
    let mut pattern = None;
    edit(&mut lengths, &mut format, &mut pattern);
    FieldKind::Text {
        choices: None,
        min_length: lengths[0],
        max_length: lengths[1],
        format,
        pattern,
    }
}

fn number(integer: bool, minimum: Option<f64>, maximum: Option<f64>) -> FieldKind {
    FieldKind::Number {
        integer,
        minimum,
        maximum,
    }
}

fn fault_of(field: FormField, value: &str) -> Vec<String> {
    let mut rig = Rig::new();
    rig.form("Set", schema(vec![field]));
    rig.typed(value);
    rig.submit();
    assert!(rig.answers().is_empty(), "no response for {value:?}");
    rig.lines()
}

// Scenario: elicitation > Checks at submit > Check table
#[test]
fn each_rule_of_the_check_table_shows_its_fault() {
    let rows: Vec<(FormField, &str, &str)> = vec![
        (rule(text_kind(), true), "", "Required"),
        (
            rule(number(false, None, None), false),
            "abc",
            "Not a number",
        ),
        (
            rule(number(true, None, None), false),
            "1.5",
            "Not an integer",
        ),
        (
            rule(text_with(|l, _, _| l[0] = Some(3)), false),
            "ab",
            "Too short (min 3)",
        ),
        (
            rule(text_with(|l, _, _| l[1] = Some(5)), false),
            "abcdef",
            "Too long (max 5)",
        ),
        (
            rule(number(false, Some(1.0), None), false),
            "0",
            "Too small (min 1)",
        ),
        (
            rule(number(false, None, Some(10.0)), false),
            "11",
            "Too large (max 10)",
        ),
        (
            rule(text_with(|_, f, _| *f = Some("email".into())), false),
            "a.example",
            "Not an email address",
        ),
        (
            rule(text_with(|_, f, _| *f = Some("uri".into())), false),
            "not a uri",
            "Not a URI",
        ),
        (
            rule(text_with(|_, f, _| *f = Some("date".into())), false),
            "2026-02-30",
            "Not a date (YYYY-MM-DD)",
        ),
        (
            rule(text_with(|_, f, _| *f = Some("date-time".into())), false),
            "tomorrow",
            "Not a date and time",
        ),
        (
            rule(text_with(|_, _, p| *p = Some("^[a-z]+$".into())), false),
            "ABC",
            "Does not match the pattern",
        ),
    ];
    for (field, value, fault) in rows {
        let lines = fault_of(field, value);
        assert!(
            lines.iter().any(|l| l.trim() == fault),
            "{fault:?} for {value:?}: {lines:#?}"
        );
    }

    // The two rules of a multi choice.
    for (selected, fault, min, max) in [
        (1, "Select 2 or more", Some(2), None),
        (3, "Select 2 or fewer", None, Some(2)),
    ] {
        let mut rig = Rig::new();
        rig.form(
            "Set",
            schema(vec![field(
                "tags",
                FieldKind::MultiChoice {
                    choices: choices(&["a", "b", "c"]),
                    min_items: min,
                    max_items: max,
                },
            )]),
        );
        for _ in 1..selected {
            rig.keys(&["space", "down"]);
        }
        rig.keys(&["space"]);
        rig.submit();
        assert!(rig.answers().is_empty());
        assert!(rig.lines().iter().any(|l| l.trim() == fault), "{fault}");
    }
}

// Scenario: elicitation > Checks at submit > Two fields with a fault
#[test]
fn two_empty_required_fields_show_a_fault_and_the_first_gets_the_focus() {
    let mut rig = Rig::new();
    rig.form(
        "Set",
        schema(vec![required(text("name")), required(text("port"))]),
    );
    rig.submit();

    let lines = rig.lines();
    assert_eq!(lines.iter().filter(|l| l.trim() == "Required").count(), 2);
    assert_eq!(rig.focus(), "name");
    assert!(rig.answers().is_empty());
}

// Scenario: elicitation > Checks at submit > Fault goes away
#[test]
fn the_fault_of_a_field_goes_away_when_the_user_changes_it() {
    let mut rig = Rig::new();
    rig.form("Set", schema(vec![required(text("name"))]));
    rig.submit();
    assert!(rig.shows("Required"));

    rig.typed("a");

    assert!(!rig.shows("Required"));
}

// Scenario: elicitation > Rules of the checks > Empty optional field
#[test]
fn an_empty_optional_field_passes_each_check() {
    let mut rig = Rig::new();
    let kind = text_with(|l, f, _| {
        l[0] = Some(3);
        *f = Some("email".into());
    });
    rig.form("Set", schema(vec![field("mail", kind)]));
    rig.submit();

    assert_eq!(rig.answers(), accepted(vec![]));
}

// Scenario: elicitation > Rules of the checks > Pattern that is not valid
#[test]
fn a_pattern_that_is_not_valid_passes_each_value() {
    let mut rig = Rig::new();
    let kind = text_with(|_, _, p| *p = Some("[".into()));
    rig.form("Set", schema(vec![field("x", kind)]));
    rig.typed("abc");
    rig.submit();

    assert_eq!(
        rig.answers(),
        accepted(vec![("x", FormValue::Text("abc".into()))])
    );
}

#[test]
fn a_pattern_with_a_lookahead_is_checked() {
    // `^(?=a)b` matches no text: each value must fail.
    for value in ["b", "a", "ab"] {
        let mut rig = Rig::new();
        let kind = text_with(|_, _, p| *p = Some("^(?=a)b".into()));
        rig.form("Set", schema(vec![field("x", kind)]));
        rig.typed(value);
        rig.submit();
        assert!(rig.answers().is_empty(), "{value}");
        assert!(rig.shows("Does not match the pattern"), "{value}");
    }
}

#[test]
fn a_digit_class_of_a_pattern_is_ascii_only() {
    let mut rig = Rig::new();
    let kind = text_with(|_, _, p| *p = Some("^\\d+$".into()));
    rig.form("Set", schema(vec![field("x", kind)]));
    rig.typed("\u{661}");
    rig.submit();

    assert!(rig.answers().is_empty());
    assert!(rig.shows("Does not match the pattern"));
}

#[test]
fn a_negated_class_inside_a_class_is_ascii_only() {
    for (pattern, value, matches) in [
        ("^[\\D]+$", "\u{661}", true),
        ("^[\\W]+$", "\u{e9}", true),
        ("^[\\D]+$", "5", false),
    ] {
        let mut rig = Rig::new();
        let kind = text_with(|_, _, p| *p = Some(pattern.into()));
        rig.form("Set", schema(vec![field("x", kind)]));
        rig.typed(value);
        rig.submit();
        assert_eq!(rig.answers().len() == 1, matches, "{pattern} {value}");
    }
}

#[test]
fn the_other_classes_of_a_pattern_follow_ecma_262() {
    // (pattern, value, the form is accepted)
    for (pattern, value, accepted) in [
        ("^[\\b]+$", "a", false),
        ("^\\s+$", "\u{feff}", true),
        ("^\\S+$", "\u{feff}", false),
        ("^.+$", "a\u{2028}b", false),
        ("^.+$", "a b", true),
        ("^\\bab\\b$", "ab", true),
    ] {
        let mut rig = Rig::new();
        let kind = text_with(|_, _, p| *p = Some(pattern.into()));
        rig.form("Set", schema(vec![required(field("x", kind))]));
        rig.send(Event::Paste(value.to_owned()), 500);
        rig.submit();
        assert_eq!(rig.answers().len() == 1, accepted, "{pattern} {value:?}");
    }
}

#[test]
fn lookbehind_control_escapes_and_unicode_escapes_follow_ecma_262() {
    // (pattern, value, the form is accepted)
    for (pattern, value, accepted) in [
        ("(?<=a+)b", "c", false),
        ("^(?<=a+)b", "ab", false),
        ("^[a-z]+(?<=a+)b$", "aab", true),
        ("^\\u{1F600}$", "\u{1F600}", true),
        ("^\\u{1F600}$", "x", false),
        ("^.$", "\u{1F600}", true),
        ("^\\cJ$", "x", false),
        ("^\\101$", "A", true),
    ] {
        let mut rig = Rig::new();
        let kind = text_with(|_, _, p| *p = Some(pattern.into()));
        rig.form("Set", schema(vec![required(field("x", kind))]));
        rig.send(Event::Paste(value.to_owned()), 500);
        rig.submit();
        assert_eq!(rig.answers().len() == 1, accepted, "{pattern} {value:?}");
    }
}

// Scenario: elicitation > Rules of the checks > Valid values
#[test]
fn valid_values_show_no_fault() {
    let mut rig = Rig::new();
    let with = |format: &str| text_with(|_, f, _| *f = Some(format.into()));
    rig.form(
        "Set",
        schema(vec![
            field("mail", with("email")),
            field("link", with("uri")),
            field("day", with("date")),
            field("moment", with("date-time")),
        ]),
    );
    for value in [
        "a@b.example",
        "https://a.example",
        "2026-12-06",
        "2026-12-06T14:05:09Z",
    ] {
        rig.typed(value);
        rig.key("tab", 500);
    }
    rig.key("enter", 500);

    let answers = rig.answers();
    assert_eq!(answers.len(), 1, "{:#?}", rig.lines());
}

// Scenario: elicitation > Accept answer of a form > Answer with each type
#[test]
fn the_accept_answer_has_a_member_for_each_field_with_a_value() {
    let mut rig = Rig::new();
    rig.form(
        "Set",
        schema(vec![
            text("name"),
            field("port", number(true, None, None)),
            field("tls", FieldKind::Boolean),
            multi("tags", &["a", "b", "c"]),
            text("note"),
        ]),
    );
    rig.typed("db");
    rig.keys(&["tab"]);
    rig.typed("5432");
    rig.keys(&["tab", "space", "tab", "space", "down", "down", "space"]);
    rig.submit();

    assert_eq!(
        rig.answers(),
        accepted(vec![
            ("name", FormValue::Text("db".into())),
            ("port", FormValue::Number(5432.0)),
            ("tls", FormValue::Boolean(true)),
            ("tags", FormValue::List(vec!["a".into(), "c".into()])),
        ])
    );
    assert!(!rig.open());
}

// Scenario: elicitation > Accept answer of a form > Titled single choice
#[test]
fn a_titled_choice_answers_with_its_const_value() {
    let mut rig = Rig::new();
    let mut region = single("region", &[]);
    region.kind = FieldKind::Text {
        choices: Some(vec![Choice {
            value: "eu".into(),
            title: Some("Europe".into()),
        }]),
        min_length: None,
        max_length: None,
        format: None,
        pattern: None,
    };
    rig.form("Set", schema(vec![region]));
    rig.keys(&["space"]);
    rig.submit();

    assert_eq!(
        rig.answers(),
        accepted(vec![("region", FormValue::Text("eu".into()))])
    );
}

// Scenario: elicitation > Decline and cancel > Decline with an empty required field
#[test]
fn decline_answers_without_the_checks() {
    let mut rig = Rig::new();
    rig.form("Set", schema(vec![required(text("name"))]));
    rig.keys(&["tab", "tab"]);
    assert_eq!(rig.focus(), "Decline");

    rig.key("enter", 500);

    assert_eq!(
        rig.answers(),
        vec![("q1".to_owned(), QuestionAnswer::Decline)]
    );
}

// Scenario: elicitation > Decline and cancel > Esc in a form
#[test]
fn esc_in_a_form_answers_cancel_and_interrupts_nothing() {
    let mut rig = Rig::new();
    rig.form("Set", schema(vec![required(text("name"))]));
    rig.state.take_commands();
    rig.form_noop();

    rig.key("esc", 500);

    let commands = rig.state.take_commands();
    assert_eq!(
        commands,
        vec![ModelCommand::AnswerQuestion {
            request: "q1".into(),
            answer: QuestionAnswer::Cancel
        }]
    );
}

impl Rig {
    fn form_noop(&mut self) {}
}

// Scenario: elicitation > Question of a tool call > Question tied to a tool call
#[test]
fn a_question_names_the_tool_call_that_it_is_about() {
    let mut rig = Rig::new();
    rig.update_for(
        "s1",
        SessionUpdate::ToolCall(Box::new(ToolCallUpdate {
            id: "t4".into(),
            title: lott_core::model::Field::Value("Deploy to staging".into()),
            ..ToolCallUpdate::default()
        })),
    );
    let mut question = Rig::form_of("Which one?", schema(vec![]));
    question.tool_call = Some("t4".into());
    rig.ask_in("s1", "q1", question);

    let lines = rig.lines();
    assert!(position(&lines, "Which one?") < position(&lines, "For: Deploy to staging"));
}

// Scenario: elicitation > Question of a tool call > Unknown tool call
#[test]
fn an_unknown_tool_call_adds_no_for_line() {
    let mut rig = Rig::new();
    let mut question = Rig::form_of("Which one?", schema(vec![]));
    question.tool_call = Some("zz".into());
    rig.ask_in("s1", "q1", question);

    assert!(!rig.lines().iter().any(|l| l.starts_with("For:")));
}

fn connection_question(rig: &mut Rig, id: &str, url: &str) {
    rig.send(
        Event::Agent(AgentEvent::RequestWaiting(PendingRequest {
            id: id.into(),
            kind: RequestKind::Question(Box::new(Rig::url_of("Sign in", "e3", url))),
        })),
        0,
    );
}

// Scenario: elicitation > Question with no session > Question during a login
#[test]
fn a_question_with_no_session_shows_over_the_login_view() {
    let mut settings = Settings::default();
    settings.ui.animations = false;
    let mut state = State::new(settings, Vec::new());
    let base = Instant::now();
    state.update_at(
        Event::Resize {
            columns: 80,
            rows: 24,
        },
        base,
    );
    state.update_at(
        Event::Agent(AgentEvent::Connected {
            name: "Fake Agent".to_owned(),
        }),
        base,
    );
    state.update_at(
        Event::Run(lott_core::action::action("agent.login").unwrap()),
        base,
    );
    let mut rig = Rig { state, base };
    assert_eq!(rig.state.focus(), Focus::Overlay(Overlay::Login));

    connection_question(&mut rig, "3", "https://auth.example.com/device?code=ABCD");

    assert!(rig.shows("Question from Fake Agent"));
    assert_eq!(rig.state.focus(), Focus::Dialog(Dialog::Question));
}

// Scenario: elicitation > Question with no session > Note of a question with no session
#[test]
fn a_note_of_a_question_with_no_session_shows_in_the_footer() {
    let mut rig = Rig::new();
    connection_question(&mut rig, "3", "https://auth.example.com/x");
    assert_eq!(rig.focus(), "Open");
    rig.key("enter", 500);
    assert!(rig.state.take_open_request().is_some());
    rig.send(
        Event::UrlOpen {
            request: "3".into(),
            outcome: OpenOutcome::Started,
        },
        600,
    );

    assert_eq!(
        rig.state.footer_message(),
        Some("Waiting for the browser step")
    );
}

#[test]
fn a_tall_message_and_description_do_not_push_the_controls_off_the_screen() {
    let mut rig = Rig::sized(40, 12);
    let long = (1..=30)
        .map(|n| format!("line {n}"))
        .collect::<Vec<_>>()
        .join("\n");
    let mut schema = schema(vec![text("first"), text("second")]);
    schema.description = Some(long.clone());
    rig.form(&long, schema);
    rig.key("tab", 500);

    let lines = rig.lines();
    // The screen has 12 rows: the footer and the border use 4 of them.
    assert!(lines.len() <= 8, "{} rows: {lines:#?}", lines.len());
    assert_eq!(lines[0], "Question from Fake Agent");
    assert!(lines.iter().any(|l| l.contains("second")), "{lines:#?}");
    assert!(
        lines
            .iter()
            .any(|l| l.contains("Submit") && l.contains("Decline"))
    );
    assert!(rig.hints().contains("Ctrl+D"));
    assert_eq!(rig.focus(), "second");
}

#[test]
fn the_whole_message_and_description_of_a_form_are_reachable_by_scrolling() {
    let mut rig = Rig::sized(40, 12);
    let message = (1..=30)
        .map(|n| format!("line {n}"))
        .collect::<Vec<_>>()
        .join("\n");
    let description = (1..=30)
        .map(|n| format!("note {n}"))
        .collect::<Vec<_>>()
        .join("\n");
    let mut schema = schema(vec![text("first")]);
    schema.description = Some(description);
    rig.form(&message, schema);

    let mut seen = std::collections::BTreeSet::new();
    for _ in 0..100 {
        for line in rig.lines() {
            seen.insert(line.trim_end().to_owned());
        }
        rig.key("ctrl+d", 500);
    }
    for n in 1..=30 {
        assert!(seen.contains(&format!("line {n}")), "line {n}");
        assert!(seen.contains(&format!("note {n}")), "note {n}");
    }
    // The page keys do not move the focus or send an answer.
    assert_eq!(rig.focus(), "first");
    assert!(rig.answers().is_empty());
}

#[test]
fn a_long_agent_name_and_child_title_keep_the_controls_on_the_screen() {
    let mut rig = Rig::sized(40, 12);
    rig.state.update_at(
        Event::Agent(AgentEvent::Connected {
            name: "A".repeat(500),
        }),
        rig.base,
    );
    announce_child(&mut rig, "c1", &"T".repeat(500));
    rig.ask_in("c1", "q1", Rig::form_of("Set", schema(vec![text("first")])));

    let lines = rig.lines();
    assert!(lines.len() <= 8, "{lines:#?}");
    assert!(lines[1].starts_with("Subagent TTT") && lines[1].ends_with('…'));
    assert!(lines[0].starts_with("Question from AAA") && lines[0].ends_with('…'));
    assert!(lines.iter().any(|l| l.contains("first")));
    assert!(
        lines
            .iter()
            .any(|l| l.contains("Submit") && l.contains("Decline"))
    );
}

#[test]
fn the_full_child_title_and_agent_name_are_reachable_by_scrolling() {
    let mut rig = Rig::sized(40, 12);
    let name: String = (0..125).map(|n| format!("A{n:03}")).collect();
    let title: String = (0..125).map(|n| format!("T{n:03}")).collect();
    rig.state.update_at(
        Event::Agent(AgentEvent::Connected { name: name.clone() }),
        rig.base,
    );
    announce_child(&mut rig, "c1", &title);
    rig.ask_in("c1", "q1", Rig::form_of("Set", schema(vec![text("first")])));

    let mut rows = std::collections::BTreeSet::new();
    for _ in 0..300 {
        for line in rig.lines() {
            rows.insert(line.trim_end().to_owned());
        }
        rig.key("ctrl+d", 500);
    }
    for full in [format!("Question from {name}"), format!("Subagent {title}")] {
        let mut parts: Vec<&String> = rows
            .iter()
            .filter(|row| row.len() >= 12 && full.contains(row.as_str()))
            .collect();
        parts.sort_by_key(|part| full.find(part.as_str()));
        let joined: String = parts.iter().map(|p| p.as_str()).collect();
        assert_eq!(joined, full);
    }
}

#[test]
fn a_user_binding_of_a_page_key_runs_its_action() {
    let mut settings = Settings::default();
    settings.ui.animations = false;
    settings.keys = std::collections::BTreeMap::from([(
        "form".to_owned(),
        std::collections::BTreeMap::from([("form.cancel".to_owned(), vec!["pagedown".to_owned()])]),
    )]);
    let base = Instant::now();
    let mut state = State::new(settings, Vec::new());
    state.update_at(
        Event::Resize {
            columns: 40,
            rows: 12,
        },
        base,
    );
    state.update_at(
        Event::Agent(AgentEvent::Session(SessionEvent::Opened {
            id: "s1".into(),
            cwd: PathBuf::from("/work"),
            additional_directories: Vec::new(),
        })),
        base,
    );
    let mut rig = Rig { state, base };
    let long = (1..=30)
        .map(|n| format!("line {n}"))
        .collect::<Vec<_>>()
        .join("\n");
    rig.form(&long, schema(vec![text("first")]));

    rig.key("pagedown", 500);

    assert_eq!(
        rig.answers(),
        vec![("q1".to_owned(), QuestionAnswer::Cancel)]
    );
}

fn rig_with_keys(context: &str, action: &str, keys: &[&str]) -> Rig {
    let mut settings = Settings::default();
    settings.ui.animations = false;
    settings.keys = std::collections::BTreeMap::from([(
        context.to_owned(),
        std::collections::BTreeMap::from([(
            action.to_owned(),
            keys.iter().map(|k| (*k).to_owned()).collect(),
        )]),
    )]);
    let base = Instant::now();
    let mut state = State::new(settings, Vec::new());
    state.update_at(
        Event::Resize {
            columns: 40,
            rows: 12,
        },
        base,
    );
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

#[test]
fn a_global_binding_of_a_page_key_runs_its_action() {
    let mut rig = rig_with_keys("global", "app.help", &["pagedown"]);
    let long = (1..=30)
        .map(|n| format!("line {n}"))
        .collect::<Vec<_>>()
        .join("\n");
    rig.form(&long, schema(vec![text("first")]));

    rig.key("pagedown", 500);

    assert_eq!(rig.state.focus(), Focus::Overlay(Overlay::Help));
}

#[test]
fn the_heading_still_scrolls_when_the_page_keys_are_bound() {
    let mut rig = rig_with_keys("form", "form.cancel", &["pagedown", "pageup"]);
    let long = (1..=30)
        .map(|n| format!("line {n}"))
        .collect::<Vec<_>>()
        .join("\n");
    rig.form(&long, schema(vec![text("first")]));
    let mut seen = std::collections::BTreeSet::new();
    // The hint names the keys that do scroll.
    assert!(
        rig.hints().contains("Ctrl+U Ctrl+D scroll"),
        "{}",
        rig.hints()
    );

    for _ in 0..40 {
        for line in rig.lines() {
            seen.insert(line.trim_end().to_owned());
        }
        rig.key("ctrl+d", 500);
    }

    for n in 1..=30 {
        assert!(seen.contains(&format!("line {n}")), "line {n}");
    }
    assert!(rig.answers().is_empty());
    rig.key("ctrl+u", 500);
    assert!(rig.open());
}

#[test]
fn the_heading_scrolls_when_the_viewer_keys_are_cleared() {
    let mut settings = Settings::default();
    settings.ui.animations = false;
    settings.keys = std::collections::BTreeMap::from([(
        "viewer".to_owned(),
        std::collections::BTreeMap::from([
            ("view.half_down".to_owned(), Vec::new()),
            ("view.half_up".to_owned(), Vec::new()),
        ]),
    )]);
    let base = Instant::now();
    let mut state = State::new(settings, Vec::new());
    state.update_at(
        Event::Resize {
            columns: 40,
            rows: 12,
        },
        base,
    );
    state.update_at(
        Event::Agent(AgentEvent::Session(SessionEvent::Opened {
            id: "s1".into(),
            cwd: PathBuf::from("/work"),
            additional_directories: Vec::new(),
        })),
        base,
    );
    let mut rig = Rig { state, base };
    let long = (1..=30)
        .map(|n| format!("line {n}"))
        .collect::<Vec<_>>()
        .join("\n");
    rig.form(&long, schema(vec![text("first")]));
    assert!(
        rig.hints().contains("Ctrl+U Ctrl+D scroll"),
        "{}",
        rig.hints()
    );

    let mut seen = std::collections::BTreeSet::new();
    for _ in 0..40 {
        for line in rig.lines() {
            seen.insert(line.trim_end().to_owned());
        }
        rig.key("ctrl+d", 500);
    }

    for n in 1..=30 {
        assert!(seen.contains(&format!("line {n}")), "line {n}");
    }
}

// Scenario: elicitation > Long forms > Thirty fields
#[test]
fn a_long_form_scrolls_and_keeps_the_focus_and_the_buttons_in_view() {
    let mut rig = Rig::new();
    let fields: Vec<FormField> = (1..=30).map(|n| text(&format!("field{n}"))).collect();
    rig.form("Set", schema(fields));

    for _ in 0..20 {
        rig.key("tab", 500);
    }

    assert_eq!(rig.focus(), "field21");
    let lines = rig.lines();
    assert!(lines.iter().any(|l| l.contains("field21")));
    assert!(
        lines
            .iter()
            .any(|l| l.contains("Submit") && l.contains("Decline"))
    );
    assert!(lines.iter().any(|l| l.contains("Question from")));
    assert!(lines.len() <= 20);
}

// Scenario: elicitation > Layout of a URL question > Device login
#[test]
fn a_url_question_shows_the_url_and_its_host() {
    let mut rig = Rig::new();
    rig.url("https://auth.example.com/device?code=ABCD");

    let lines = rig.lines();
    let order = [
        position(&lines, "Question from Fake Agent"),
        position(&lines, "Sign in to continue"),
        position(&lines, "https://auth.example.com/device?code=ABCD"),
        position(&lines, "Host: auth.example.com"),
        position(&lines, "Open"),
    ];
    assert!(order.windows(2).all(|w| w[0] < w[1]), "{lines:#?}");
    assert_eq!(rig.state.take_open_request(), None);
}

// Scenario: elicitation > Layout of a URL question > Long URL
#[test]
fn a_long_url_wraps_and_is_not_cut() {
    let mut rig = Rig::sized(40, 24);
    let url = format!("https://a.example/{}", "x".repeat(150 - 18));
    assert_eq!(url.len(), 150);
    rig.url(&url);

    let lines = rig.lines();
    let first = position(&lines, "https://");
    let last = position(&lines, "Host:");
    let rows = &lines[first..last];
    assert_eq!(rows.len(), 5, "{lines:#?}");
    let joined: String = rows.iter().map(|l| l.trim_end().to_owned()).collect();
    assert_eq!(joined, url);
}

fn host_lines(url: &str) -> Vec<String> {
    let mut rig = Rig::new();
    rig.url(url);
    rig.lines()
        .into_iter()
        .filter(|l| l.starts_with("Host:") || l.starts_with("! "))
        .collect()
}

// Scenario: elicitation > Host of the URL > Host with a character that is not ASCII
#[test]
fn a_host_with_a_character_that_is_not_ascii_shows_its_punycode_and_a_warning() {
    assert_eq!(
        host_lines("https://exämple.com/login"),
        [
            "Host: exämple.com (xn--exmple-cua.com)",
            "! The host name has characters that are not ASCII"
        ]
    );
}

// Scenario: elicitation > Host of the URL > Host in Punycode
#[test]
fn a_host_in_punycode_shows_the_warning() {
    assert_eq!(
        host_lines("https://xn--exmple-cua.com/login"),
        [
            "Host: xn--exmple-cua.com",
            "! The host name has characters that are not ASCII"
        ]
    );
}

// Scenario: elicitation > Host of the URL > User name that looks like a host
#[test]
fn the_user_name_of_a_url_is_not_its_host() {
    assert_eq!(
        host_lines("https://good.example@evil.example:8443/login"),
        ["Host: evil.example"]
    );
}

#[test]
fn a_url_with_no_host_shows_host_none() {
    assert_eq!(host_lines("file:///etc/passwd"), ["Host: none"]);
}

// Scenario: elicitation > Buttons of a URL question > Web address
#[test]
fn a_web_address_has_open_copy_and_decline() {
    let mut rig = Rig::new();
    rig.url("HTTPS://auth.example.com/x");

    assert!(rig.shows("Open  Copy URL  Decline"));
    assert_eq!(rig.focus(), "Open");
}

// Scenario: elicitation > Buttons of a URL question > Other scheme
#[test]
fn another_scheme_has_no_open_button() {
    let mut rig = Rig::new();
    rig.url("file:///etc/passwd");

    assert!(rig.shows("Copy URL  Decline"));
    assert!(!rig.shows("Open"));
    assert_eq!(rig.focus(), "Copy URL");
}

// Scenario: elicitation > Open the URL > Opener works
#[test]
fn open_asks_the_host_for_the_opener_and_a_started_opener_answers_accept() {
    let mut rig = Rig::new();
    rig.url("https://auth.example.com/device?code=A&B");

    rig.key("enter", 500);
    assert_eq!(
        rig.state
            .take_open_request()
            .map(|open| open.url)
            .as_deref(),
        Some("https://auth.example.com/device?code=A&B")
    );
    assert!(rig.answers().is_empty());
    rig.send(
        Event::UrlOpen {
            request: "q1".into(),
            outcome: OpenOutcome::Started,
        },
        700,
    );

    assert_eq!(
        rig.answers(),
        vec![("q1".to_owned(), QuestionAnswer::AcceptUrl)]
    );
}

fn open_pressed(rig: &mut Rig, id: &str, ms: u64) {
    rig.ask_in(
        "s1",
        id,
        Rig::url_of("Sign in", id, "https://auth.example.com/x"),
    );
    rig.key("enter", ms);
}

#[test]
fn the_result_of_a_closed_question_does_not_reach_the_next_one() {
    for outcome in [OpenOutcome::Started, OpenOutcome::Failed] {
        let mut rig = Rig::new();
        open_pressed(&mut rig, "qa", 500);
        let first = rig.state.take_open_request().expect("an open request");
        assert_eq!(first.request, "qa".into());
        // The user cancels A before its opener reports, and B opens.
        rig.key("esc", 600);
        open_pressed(&mut rig, "qb", 1200);
        assert_eq!(
            rig.state.take_open_request().map(|open| open.request),
            Some("qb".into())
        );
        rig.state.take_commands();

        // The result of A arrives late.
        rig.send(
            Event::UrlOpen {
                request: "qa".into(),
                outcome,
            },
            1300,
        );

        assert!(rig.answers().is_empty(), "{outcome:?}");
        assert!(!rig.shows("Open it in your browser"), "{outcome:?}");
        // B still waits for its own opener.
        rig.send(
            Event::UrlOpen {
                request: "qb".into(),
                outcome: OpenOutcome::Started,
            },
            1400,
        );
        assert_eq!(
            rig.answers(),
            vec![("qb".to_owned(), QuestionAnswer::AcceptUrl)]
        );
    }
}

// Scenario: elicitation > Opener that fails > No opener
#[test]
fn a_failed_opener_keeps_the_url_and_replaces_open_with_continue() {
    let mut rig = Rig::new();
    rig.url("https://auth.example.com/x");
    rig.key("enter", 500);
    rig.state.take_open_request();

    rig.send(
        Event::UrlOpen {
            request: "q1".into(),
            outcome: OpenOutcome::Failed,
        },
        700,
    );

    assert!(rig.shows("Open it in your browser"));
    assert!(rig.shows("Continue"));
    assert!(!rig.shows("[ Open ]"));
    assert!(rig.shows("https://auth.example.com/x"));
    assert!(rig.answers().is_empty());
}

// Scenario: elicitation > Opener that fails > User confirms
#[test]
fn continue_answers_accept() {
    let mut rig = Rig::new();
    rig.url("https://auth.example.com/x");
    rig.key("enter", 500);
    rig.state.take_open_request();
    rig.send(
        Event::UrlOpen {
            request: "q1".into(),
            outcome: OpenOutcome::Failed,
        },
        700,
    );

    rig.key("enter", 900);

    assert_eq!(
        rig.answers(),
        vec![("q1".to_owned(), QuestionAnswer::AcceptUrl)]
    );
}

// Scenario: elicitation > Copy the URL > Copy and continue
#[test]
fn copy_url_copies_asks_the_footer_and_leaves_the_question_open_with_continue() {
    let mut rig = Rig::new();
    rig.url("https://auth.example.com/x");

    rig.keys(&["tab", "enter"]);

    let copy = rig.state.take_copy().expect("a copy request");
    assert_eq!(copy.text, "https://auth.example.com/x");
    assert!(copy.label.starts_with("Copied the URL"));
    assert!(rig.answers().is_empty());
    assert!(rig.shows("Open it in your browser"));
    assert!(rig.shows("Continue"));
}

// Scenario: elicitation > Copy the URL > Copy a URL of a different scheme
#[test]
fn copy_url_of_another_scheme_adds_no_continue() {
    let mut rig = Rig::new();
    rig.url("file:///etc/passwd");

    rig.key("enter", 500);

    assert_eq!(rig.state.take_copy().unwrap().text, "file:///etc/passwd");
    assert!(!rig.shows("Continue"));
}

fn accept_url(rig: &mut Rig, id: &str, elicitation: &str) {
    rig.ask_in("s1", id, Rig::url_of("Sign in", elicitation, "file:///x"));
    rig.keys(&["tab", "enter"]);
    // `Copy URL` is the first button of a URL with another scheme: go back.
    let _ = rig.state.take_copy();
}

// Scenario: elicitation > Browser step > Browser step ends
#[test]
fn the_notes_of_the_browser_step_come_in_order() {
    let mut rig = Rig::new();
    rig.url("https://auth.example.com/x");
    rig.key("enter", 500);
    rig.state.take_open_request();
    rig.send(
        Event::UrlOpen {
            request: "q1".into(),
            outcome: OpenOutcome::Started,
        },
        700,
    );
    rig.update_for("s1", SessionUpdate::QuestionComplete("q1".into()));

    let lines = rig.transcript();
    assert!(
        position(&lines, "Waiting for the browser step") < position(&lines, "Browser step done")
    );
}

// Scenario: elicitation > Browser step > Unknown and repeated ID
#[test]
fn a_repeated_completion_writes_no_new_note() {
    let mut rig = Rig::new();
    rig.url("https://auth.example.com/x");
    rig.key("enter", 500);
    rig.state.take_open_request();
    rig.send(
        Event::UrlOpen {
            request: "q1".into(),
            outcome: OpenOutcome::Started,
        },
        700,
    );
    rig.update_for("s1", SessionUpdate::QuestionComplete("q1".into()));
    let before = rig.transcript();

    rig.update_for("s1", SessionUpdate::QuestionComplete("q1".into()));
    rig.update_for("s1", SessionUpdate::QuestionComplete("zz".into()));

    assert_eq!(rig.transcript(), before);
}

// Scenario: elicitation > Browser step > Declined question
#[test]
fn a_declined_question_gets_no_browser_note() {
    let mut rig = Rig::new();
    rig.url("https://auth.example.com/x");
    rig.keys(&["tab", "tab", "enter"]);
    assert_eq!(
        rig.answers(),
        vec![("q1".to_owned(), QuestionAnswer::Decline)]
    );

    rig.update_for("s1", SessionUpdate::QuestionComplete("q1".into()));

    assert!(!rig.transcript().iter().any(|l| l.contains("browser step")));
    let _ = accept_url;
}

// Scenario: elicitation > Event for a question > Question of a session that is not visible
#[test]
fn a_question_raises_needs_you_once() {
    let mut rig = Rig::new();
    rig.send(
        Event::Agent(AgentEvent::Session(SessionEvent::Opened {
            id: "s2".into(),
            cwd: PathBuf::from("/work"),
            additional_directories: Vec::new(),
        })),
        0,
    );
    rig.state.take_notifications();

    rig.ask_in("s2", "q1", Rig::form_of("Which one?", schema(vec![])));
    let events = rig.state.take_notifications();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].event, NotifyEvent::NeedsYou);
    assert!(!rig.open());

    rig.state.update(Event::Run(
        lott_core::action::action("session.next").unwrap(),
    ));
    assert!(rig.open());
    assert!(rig.state.take_notifications().is_empty());
}

#[test]
fn a_question_of_the_connection_raises_needs_you_once() {
    let mut rig = Rig::new();
    rig.state.take_notifications();

    connection_question(&mut rig, "3", "https://auth.example.com/x");

    let events = rig.state.take_notifications();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].event, NotifyEvent::NeedsYou);
    assert_eq!(events[0].session, None);
    rig.key("tab", 500);
    assert!(rig.state.take_notifications().is_empty());
}

// Scenario: elicitation > No answer without the user > Long wait
#[test]
fn a_form_waits_with_no_time_limit() {
    let mut rig = Rig::new();
    rig.form("Set", schema(vec![text("name")]));

    for minute in 1..=10 {
        rig.send(Event::Tick, minute * 60_000);
    }

    assert!(rig.answers().is_empty());
    assert!(rig.open());
}

// ---- The note after a question ----

// Scenario: elicitation > Note after a question > Result table
#[test]
fn each_answer_writes_the_note_of_its_row() {
    for (answer, note) in [
        ("accept", "Answered · Which database?"),
        ("decline", "Declined · Which database?"),
        ("cancel", "Cancelled · Which database?"),
    ] {
        let mut rig = Rig::new();
        rig.form("Which database?", schema(vec![text("name")]));
        match answer {
            "accept" => rig.submit(),
            "decline" => {
                rig.keys(&["tab", "tab"]);
                rig.key("enter", 500);
            }
            _ => rig.key("esc", 500),
        }

        let transcript = rig.transcript();
        assert_eq!(
            transcript
                .iter()
                .filter(|line| line.as_str() == note)
                .count(),
            1,
            "{answer}: {transcript:?}"
        );
    }
}

// Scenario: elicitation > Note after a question > No field value
#[test]
fn the_note_has_no_field_value() {
    let mut rig = Rig::new();
    rig.form("Which database?", schema(vec![text("name")]));
    rig.typed("prod-db");

    rig.submit();

    let transcript = rig.transcript();
    assert!(transcript.contains(&"Answered · Which database?".to_owned()));
    assert!(transcript.iter().all(|line| !line.contains("prod-db")));
}

// Scenario: elicitation > Note after a question > Long question
#[test]
fn a_long_question_is_one_row_that_ends_with_an_ellipsis() {
    let mut rig = Rig::sized(40, 24);
    rig.form(&"q".repeat(100), schema(vec![text("name")]));

    rig.submit();

    let frame = rig.state.transcript_frame(40, 24);
    let notes: Vec<String> = frame
        .rows
        .iter()
        .map(|row| row.plain_text())
        .filter(|line| line.starts_with("Answered"))
        .collect();
    assert_eq!(notes.len(), 1);
    assert!(notes[0].ends_with('…'));
    assert!(lott_core::safety::display_width(&notes[0]) <= 36);
}

// Scenario: elicitation > Note after a question > Question that lott cannot show
#[test]
fn a_question_that_lott_cannot_show_writes_no_question_note() {
    let mut rig = Rig::new();
    let kind = FieldKind::Unsupported {
        type_name: "object".to_owned(),
    };
    rig.form("Set", schema(vec![field("o", kind)]));

    let transcript = rig.transcript();
    assert!(transcript.contains(&"The agent asked a question that lott cannot show".to_owned()));
    assert!(
        transcript
            .iter()
            .all(|line| !line.starts_with("Cancelled · "))
    );
}

// Scenario: elicitation > Note after a question > Question that the agent withdrew
#[test]
fn a_question_that_the_agent_withdrew_writes_no_note() {
    let mut rig = Rig::new();
    rig.form("Which database?", schema(vec![text("name")]));

    rig.update_for("s1", SessionUpdate::RequestEnded("q1".into()));

    assert!(
        rig.transcript()
            .iter()
            .all(|line| !line.contains("Which database?"))
    );
}
