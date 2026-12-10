//! The look of each dialog under the selected identity: the band, its title
//! row, its option rows and the hints of the footer, on a backend in memory.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime};

use lott_core::model::{
    Choice, Diff, Field, FieldKind, FormField, FormSchema, OptionKind, PendingRequest,
    PermissionOption, Question, QuestionMode, ReportedState, RequestKind, SessionEvent,
    SessionUpdate, StateReport, ToolCallUpdate, ToolContent, ToolKind, ToolStatus,
};
use lott_core::settings::Detail;
use lott_core::settings::{Colors, Settings};
use lott_core::{Abilities, AgentEvent, Event, Key, State, StoredSession, action};
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::buffer::Buffer;
use ratatui::style::Modifier;

use crate::rgb_theme;

fn draw(state: &State, columns: u16, rows: u16) -> Buffer {
    let mut terminal = Terminal::new(TestBackend::new(columns, rows)).unwrap();
    terminal
        .draw(|frame| lott_tui::view(state, frame))
        .expect("the screen draws");
    terminal.backend().buffer().clone()
}

fn rows_of(buffer: &Buffer) -> Vec<String> {
    (0..buffer.area.height)
        .map(|y| {
            (0..buffer.area.width)
                .map(|x| buffer[(x, y)].symbol())
                .collect::<String>()
                .trim_end()
                .to_owned()
        })
        .collect()
}

fn screen(state: &State, columns: u16, rows: u16) -> Vec<String> {
    rows_of(&draw(state, columns, rows))
}

/// The cell of the first `needle` on the screen: the column and the row.
fn find(buffer: &Buffer, needle: &str) -> (u16, u16) {
    for (y, row) in rows_of(buffer).iter().enumerate() {
        if let Some(byte) = row.find(needle) {
            let x = row[..byte].chars().count();
            return (u16::try_from(x).unwrap(), u16::try_from(y).unwrap());
        }
    }
    panic!("no {needle:?} on the screen: {:#?}", rows_of(buffer));
}

fn press(state: &mut State, name: &str, at: Instant) {
    state.update_at(Event::Key(Key::parse(name).expect("a key name")), at);
}

fn session_event(update: SessionUpdate) -> Event {
    Event::Agent(AgentEvent::Session(SessionEvent::Update {
        session: "s1".into(),
        time: Some(SystemTime::UNIX_EPOCH),
        update,
    }))
}

fn option(id: &str, name: &str, kind: OptionKind) -> PermissionOption {
    PermissionOption {
        id: id.into(),
        name: name.into(),
        kind,
    }
}

fn base_state(mut settings: Settings, columns: u16, rows: u16, now: Instant) -> State {
    // The default of the setting is quiet detail. A test can select full detail.
    if settings.transcript.detail == lott_core::settings::Detail::Quiet {
        settings.transcript.detail = lott_core::settings::Detail::Compact;
    }
    let mut state = State::new(settings, Vec::new());
    state.update_at(Event::Resize { columns, rows }, now);
    state.update_at(
        Event::Agent(AgentEvent::Connected {
            name: "Fake Agent".to_owned(),
        }),
        now,
    );
    state.update_at(
        Event::Agent(AgentEvent::Session(SessionEvent::Opened {
            id: "s1".into(),
            cwd: PathBuf::from("/work"),
            additional_directories: Vec::new(),
        })),
        now,
    );
    state
}

/// A state with a permission request for the tool call `t1` titled `title`.
fn asking(
    settings: Settings,
    (columns, rows): (u16, u16),
    title: &str,
    diff_lines: usize,
    options: Vec<PermissionOption>,
) -> (State, Instant) {
    let now = Instant::now();
    let mut state = base_state(settings, columns, rows, now);
    let content = if diff_lines == 0 {
        Vec::new()
    } else {
        vec![ToolContent::Diff(Diff {
            path: "/work/a.rs".into(),
            old_text: None,
            new_text: (1..diff_lines)
                .map(|n| format!("line {n}\n"))
                .collect::<String>(),
        })]
    };
    state.update_at(
        session_event(SessionUpdate::ToolCall(Box::new(ToolCallUpdate {
            id: "t1".into(),
            title: Field::Value(title.into()),
            content: Field::Value(content),
            ..ToolCallUpdate::default()
        }))),
        now,
    );
    state.update_at(
        session_event(SessionUpdate::RequestWaiting(PendingRequest {
            id: "r1".into(),
            kind: RequestKind::Permission {
                details: None,
                tool_call: Some("t1".into()),
                options,
            },
        })),
        now,
    );
    (state, now)
}

fn yes_no() -> Vec<PermissionOption> {
    vec![
        option("y", "Yes", OptionKind::AllowOnce),
        option("n", "No", OptionKind::RejectOnce),
    ]
}

fn text_field(name: &str) -> FormField {
    FormField {
        name: name.to_owned(),
        title: None,
        description: None,
        required: false,
        kind: FieldKind::Text {
            choices: None,
            min_length: None,
            max_length: None,
            format: None,
            pattern: None,
        },
        default: None,
    }
}

/// A state with a form question of the fields `names`.
fn questioning(settings: Settings, names: &[&str], message: &str) -> (State, Instant) {
    let now = Instant::now();
    let mut state = base_state(settings, 80, 24, now);
    state.update_at(
        session_event(SessionUpdate::RequestWaiting(PendingRequest {
            id: "q1".into(),
            kind: RequestKind::Question(Box::new(Question {
                message: message.to_owned(),
                mode: QuestionMode::Form(FormSchema {
                    title: None,
                    description: None,
                    fields: names.iter().map(|name| text_field(name)).collect(),
                }),
                tool_call: None,
                complete: false,
            })),
        })),
        now,
    );
    (state, now)
}

fn busy_session(now: Instant) -> State {
    let mut state = base_state(Settings::default(), 80, 24, now);
    state.update_at(
        session_event(SessionUpdate::State(StateReport {
            state: ReportedState::Running,
            stop_reason: None,
            background: None,
        })),
        now,
    );
    state
}

fn footer(rows: &[String]) -> &str {
    rows.last().map(String::as_str).unwrap_or_default()
}

// Scenario: app-shell > Dialog bands > Band of a permission request
#[test]
fn a_permission_request_is_a_band_with_a_bar_an_icon_and_a_title() {
    let (state, _) = asking(
        Settings::default(),
        (80, 24),
        "Edit src/parser.rs",
        0,
        yes_no(),
    );
    let buffer = draw(&state, 80, 24);
    let (_, y) = find(&buffer, "Permission · Edit src/parser.rs");
    let row: Vec<&str> = (0..80).map(|x| buffer[(x, y)].symbol()).collect();
    assert_eq!(row[0], "▌");
    assert_eq!(row[1], "⚑");
    let text = rows_of(&buffer);
    assert_eq!(find(&buffer, "Permission · Edit src/parser.rs").0, 4);
    assert!(text[usize::from(y)].ends_with("1 of 1"), "{text:#?}");
    // The band has no border.
    assert!(!text.join("\n").contains('┌'), "{text:#?}");
}

// Scenario: permissions > Title line of the dialog > Title of the tool call
#[test]
fn the_title_row_shows_permission_and_the_title_of_the_tool_call() {
    let (state, _) = asking(Settings::default(), (80, 24), "Write a.txt", 0, yes_no());
    let text = screen(&state, 80, 24).join("\n");
    assert!(text.contains("Permission · Write a.txt"), "{text}");
}

// Scenario: permissions > Title line of the dialog > Long title
#[test]
fn a_long_title_wraps_and_is_not_cut() {
    let command = format!("cargo {}", "x".repeat(194));
    let (state, _) = asking(Settings::default(), (60, 24), &command, 0, yes_no());
    let text = screen(&state, 60, 24);
    // The waiting tool row above the band also has the bar. The band starts at its title row.
    let title = text
        .iter()
        .position(|row| row.contains("Permission ·"))
        .expect("the title row");
    let band: Vec<&String> = text[title..]
        .iter()
        .filter(|row| row.starts_with('▌'))
        .collect();
    let shown: usize = band.iter().map(|row| row.matches('x').count()).sum();
    assert_eq!(shown, 194, "{text:#?}");
    assert!(band.len() >= 4, "{text:#?}");
    assert!(!band.iter().any(|row| row.contains('…')), "{text:#?}");
}

// Scenario: permissions > Option rows > Three options
// Scenario: permissions > Selected option > Selected option without colour
#[test]
fn the_option_rows_have_a_key_and_the_selected_row_is_reversed_without_colour() {
    let mut settings = Settings::default();
    settings.ui.colors = Colors::None;
    let options = vec![
        option("y", "Yes", OptionKind::AllowOnce),
        option(
            "a",
            "Yes, and don't ask again for npm commands",
            OptionKind::AllowAlways,
        ),
        option("n", "No", OptionKind::RejectOnce),
    ];
    let (mut state, now) = asking(settings, (80, 24), "Run npm test", 0, options);
    let text = screen(&state, 80, 24);
    let rows: Vec<&String> = text
        .iter()
        .filter(|row| {
            row.contains("y  Yes") || row.contains("a  Yes, and don't ask again for npm commands")
        })
        .collect();
    assert_eq!(rows.len(), 2, "{text:#?}");
    assert!(text.iter().any(|row| row.ends_with("n  No")), "{text:#?}");
    let buffer = draw(&state, 80, 24);
    let (x, yes) = find(&buffer, "y  Yes");
    assert!(buffer[(x + 5, yes)].modifier.contains(Modifier::REVERSED));
    for step in [10, 20] {
        press(&mut state, "down", now + Duration::from_millis(step));
    }
    let buffer = draw(&state, 80, 24);
    let (x, no) = find(&buffer, "n  No");
    assert!(buffer[(x + 5, no)].modifier.contains(Modifier::REVERSED));
    let (x, yes) = find(&buffer, "y  Yes");
    assert!(!buffer[(x + 5, yes)].modifier.contains(Modifier::REVERSED));
}

// Scenario: permissions > Option rows > Order of the agent
#[test]
fn an_option_with_no_letter_shows_its_digit() {
    let unknown = |id: &str, name: &str| option(id, name, OptionKind::Unknown("_custom".into()));
    let options = vec![
        unknown("a", "Reject"),
        unknown("b", "Allow always"),
        unknown("c", "Allow"),
    ];
    let (state, _) = asking(Settings::default(), (80, 24), "Run it", 0, options);
    let text = screen(&state, 80, 24);
    let at = |needle: &str| text.iter().position(|row| row.contains(needle));
    let (one, two, three) = (at("1  Reject"), at("2  Allow always"), at("3  Allow"));
    assert!(one < two && two < three && one.is_some(), "{text:#?}");
}

// Scenario: permissions > Hint row > One request
#[test]
fn the_footer_shows_the_hints_of_the_band_with_the_keys_of_the_key_map() {
    let (state, _) = asking(Settings::default(), (80, 24), "Edit a.rs", 3, yes_no());
    let text = screen(&state, 80, 24);
    assert!(
        footer(&text).starts_with(" Enter answer  Ctrl+F full request  Esc interrupt"),
        "{text:#?}"
    );
}

// Scenario: permissions > Subject limit > Long diff
#[test]
fn a_long_diff_is_cut_to_half_of_the_screen_with_the_full_request_key() {
    let (state, _) = asking(Settings::default(), (80, 24), "Edit a.rs", 50, yes_no());
    let text = screen(&state, 80, 24);
    let cut = text
        .iter()
        .position(|row| row.contains("… +39 lines · Ctrl+F full request"))
        .unwrap_or_else(|| panic!("{text:#?}"));
    let header = text
        .iter()
        .position(|row| row.contains("a.rs (new file)"))
        .unwrap();
    // The path row and 10 lines of the diff, then the cut row: 12 rows.
    assert_eq!(cut - header + 1, 12, "{text:#?}");
}

// Scenario: permissions > Dialog on a small screen > Smallest screen with a diff
#[test]
fn the_smallest_screen_shows_the_title_one_cut_row_the_options_and_the_hints() {
    let (state, _) = asking(Settings::default(), (40, 10), "Edit a.rs", 31, yes_no());
    let text = screen(&state, 40, 10);
    let joined = text.join("\n");
    assert!(joined.contains("Permission · Edit a.rs"), "{joined}");
    assert!(joined.contains("… +30 lines"), "{joined}");
    assert!(joined.contains("y  Yes"), "{joined}");
    assert!(joined.contains("n  No"), "{joined}");
    assert!(footer(&text).starts_with(" Enter answer"), "{text:#?}");
}

// Scenario: permissions > Full view > Open the full view
#[test]
fn the_full_view_shows_the_back_hint() {
    let (mut state, now) = asking(Settings::default(), (80, 24), "Edit a.rs", 50, yes_no());
    press(&mut state, "ctrl+f", now + Duration::from_millis(10));
    let text = screen(&state, 80, 24);
    assert!(!text.join("\n").contains("lines · "), "{text:#?}");
    assert!(footer(&text).starts_with(" Esc back"), "{text:#?}");
}

// Scenario: composer > Composer under a dialog > Dialog table
#[test]
fn the_composer_row_under_a_band_names_the_dialog_that_waits() {
    let (state, _) = asking(Settings::default(), (80, 24), "Edit a.rs", 0, yes_no());
    let text = screen(&state, 80, 24);
    assert!(text[21].contains("Answer the request above"), "{text:#?}");
    let (state, _) = questioning(Settings::default(), &["name"], "Which?");
    let text = screen(&state, 80, 24);
    assert!(text[21].contains("Answer the question above"), "{text:#?}");
    let now = Instant::now();
    let mut state = busy_session(now);
    state.update_at(Event::Run(action::action("app.quit").unwrap()), now);
    let text = screen(&state, 80, 24);
    assert!(text[21].contains("Answer above"), "{text:#?}");
}

// Scenario: elicitation > Layout of a form > Title row of a question
#[test]
fn a_question_is_a_band_with_the_question_icon_and_the_position_fact() {
    let (state, _) = questioning(Settings::default(), &["name"], "Which database?");
    let buffer = draw(&state, 80, 24);
    let (x, y) = find(&buffer, "Question from Fake Agent");
    assert_eq!(x, 4);
    assert_eq!(buffer[(0, y)].symbol(), "▌");
    assert_eq!(buffer[(1, y)].symbol(), "?");
    assert!(rows_of(&buffer)[usize::from(y)].ends_with("1 of 1"));
}

// Scenario: elicitation > Look of the focus in a form > Focus on a field
#[test]
fn the_label_that_has_the_focus_has_the_marker_in_column_two() {
    let (mut state, now) = questioning(Settings::default(), &["name", "port"], "Fill in");
    press(&mut state, "tab", now + Duration::from_millis(500));
    let buffer = draw(&state, 80, 24);
    let (x, y) = find(&buffer, "port");
    assert_eq!(buffer[(2, y)].symbol(), "❯");
    let (_, name) = find(&buffer, "name");
    assert_ne!(buffer[(2, name)].symbol(), "❯");
    assert_eq!(x, 4);
}

// Scenario: elicitation > Look of the focus in a form > Focus on a button without colour
#[test]
fn the_focused_button_is_bold_and_underlined_without_colour() {
    let mut settings = Settings::default();
    settings.ui.colors = Colors::None;
    let (mut state, now) = questioning(settings, &["name"], "Fill in");
    press(&mut state, "tab", now + Duration::from_millis(500));
    let buffer = draw(&state, 80, 24);
    let (x, y) = find(&buffer, "Submit");
    let on = buffer[(x, y)].modifier;
    assert!(on.contains(Modifier::BOLD) && on.contains(Modifier::UNDERLINED));
    let (x, y) = find(&buffer, "Decline");
    let off = buffer[(x, y)].modifier;
    assert!(!off.contains(Modifier::BOLD) && !off.contains(Modifier::UNDERLINED));
}

// Scenario: elicitation > Hints of a form > Hints on the submit button
// Scenario: status-line > Keys in the hints > Last key that runs the action
#[test]
fn the_hints_of_a_form_follow_the_focus() {
    let (mut state, now) = questioning(Settings::default(), &["name"], "Fill in");
    let text = screen(&state, 80, 24);
    assert!(
        footer(&text).starts_with(" Tab next  Enter next  Esc cancel"),
        "{text:#?}"
    );
    press(&mut state, "tab", now + Duration::from_millis(500));
    let text = screen(&state, 80, 24);
    assert!(
        footer(&text).starts_with(" Tab next  Enter submit  Esc cancel"),
        "{text:#?}"
    );
}

// Scenario: app-shell > Quit > Quit while a session works
// Scenario: app-shell > Titles of the dialogs > Title table
#[test]
fn the_quit_confirmation_is_a_band_with_its_title_text_and_hints() {
    let now = Instant::now();
    let mut state = busy_session(now);
    state.update_at(Event::Run(action::action("app.quit").unwrap()), now);
    let buffer = draw(&state, 80, 24);
    let text = rows_of(&buffer);
    let (x, y) = find(&buffer, "Quit");
    assert_eq!(x, 4);
    assert_eq!(buffer[(0, y)].symbol(), "▌");
    assert_eq!(buffer[(1, y)].symbol(), " ", "a confirmation has no icon");
    assert!(
        text.iter()
            .any(|row| row.contains("Sessions that still work: 1")),
        "{text:#?}"
    );
    assert!(
        footer(&text).starts_with(" Enter quit  Esc stay"),
        "{text:#?}"
    );
}

// Scenario: app-shell > Titles of the dialogs > Title table
#[test]
fn the_restart_confirmation_has_its_title_and_hints() {
    let now = Instant::now();
    let mut state = busy_session(now);
    state.update_at(Event::Run(action::action("agent.restart").unwrap()), now);
    let text = screen(&state, 80, 24);
    assert!(
        text.iter()
            .any(|row| row.trim() == "▌   Restart" || row.starts_with("▌   Restart")),
        "{text:#?}"
    );
    assert!(
        footer(&text).starts_with(" Enter restart  Esc keep the agent"),
        "{text:#?}"
    );
}

// Scenario: permissions > Subject limit > Changed key
#[test]
fn a_hint_follows_a_key_that_the_configuration_changes() {
    let mut settings = Settings::default();
    settings.keys.insert(
        "dialog".to_owned(),
        BTreeMap::from([("permission.full_view".to_owned(), vec!["ctrl+e".to_owned()])]),
    );
    let (state, _) = asking(settings, (80, 24), "Edit a.rs", 50, yes_no());
    let text = screen(&state, 80, 24);
    assert!(
        text.iter().any(|row| row.ends_with("Ctrl+E full request")),
        "{text:#?}"
    );
    assert!(footer(&text).contains("Ctrl+E full request"), "{text:#?}");
}

fn with_keys(context: &str, id: &str, keys: &[&str]) -> Settings {
    let mut settings = Settings::default();
    settings.keys.insert(
        context.to_owned(),
        BTreeMap::from([(
            id.to_owned(),
            keys.iter().map(|k| (*k).to_owned()).collect(),
        )]),
    );
    settings
}

// Scenario: permissions > Letter keys > Changed letter key
#[test]
fn a_changed_letter_key_shows_on_the_row_of_its_option() {
    let settings = with_keys("dialog", "permission.allow_once", &["o"]);
    let (state, _) = asking(settings, (80, 24), "Edit a.rs", 0, yes_no());
    let text = screen(&state, 80, 24);
    assert!(text.iter().any(|row| row.ends_with("o  Yes")), "{text:#?}");
}

// Scenario: permissions > Full view > Changed key of the way back
#[test]
fn the_way_back_hint_follows_the_key_of_the_interrupt() {
    let settings = with_keys("global", "app.interrupt", &["ctrl+q"]);
    let (mut state, now) = asking(settings, (80, 24), "Edit a.rs", 50, yes_no());
    press(&mut state, "ctrl+f", now + Duration::from_millis(10));
    assert!(footer(&screen(&state, 80, 24)).starts_with(" Ctrl+Q back"));
    press(&mut state, "ctrl+q", now + Duration::from_millis(20));
    let text = screen(&state, 80, 24);
    assert!(text.join("\n").contains("… +"), "{text:#?}");
}

// Scenario: permissions > Lead line of the dialog > Lead line table
#[test]
fn the_lead_line_follows_the_kind_of_the_tool_call() {
    let table = [
        (ToolKind::Edit, "Fake Agent asks to change a file."),
        (ToolKind::Delete, "Fake Agent asks to delete a file."),
        (ToolKind::Move, "Fake Agent asks to move a file."),
        (ToolKind::Read, "Fake Agent asks to read a file."),
        (ToolKind::Search, "Fake Agent asks to search the files."),
        (ToolKind::Execute, "Fake Agent asks to run a command."),
        (ToolKind::Fetch, "Fake Agent asks to fetch a page."),
        (ToolKind::Other, "Fake Agent asks to use a tool."),
    ];
    for (kind, line) in table {
        let (mut state, now) = asking(Settings::default(), (80, 24), "Do it", 0, yes_no());
        state.update_at(
            session_event(SessionUpdate::ToolCall(Box::new(ToolCallUpdate {
                id: "t1".into(),
                kind: Field::Value(kind.clone()),
                ..ToolCallUpdate::default()
            }))),
            now,
        );
        let text = screen(&state, 80, 24);
        assert!(
            text.iter().any(|row| row.ends_with(line)),
            "{kind:?}: {text:#?}"
        );
    }
}

// Scenario: elicitation > Hints of a form > Hints on a choice field
#[test]
fn the_hints_on_a_choice_field_name_choose_first() {
    let now = Instant::now();
    let mut state = base_state(Settings::default(), 80, 24, now);
    let choices = ["a", "b"]
        .map(|value| Choice {
            value: value.to_owned(),
            title: None,
        })
        .to_vec();
    let mut field = text_field("db");
    field.kind = FieldKind::Text {
        choices: Some(choices),
        min_length: None,
        max_length: None,
        format: None,
        pattern: None,
    };
    state.update_at(
        session_event(SessionUpdate::RequestWaiting(PendingRequest {
            id: "q1".into(),
            kind: RequestKind::Question(Box::new(Question {
                message: "Which?".to_owned(),
                mode: QuestionMode::Form(FormSchema {
                    title: None,
                    description: None,
                    fields: vec![field],
                }),
                tool_call: None,
                complete: false,
            })),
        })),
        now,
    );
    let text = screen(&state, 80, 24);
    assert!(
        footer(&text).starts_with(" Space choose  Tab next  Enter next  Esc cancel"),
        "{text:#?}"
    );
}

// Scenario: app-shell > Titles of the dialogs > Title table
#[test]
fn the_logout_and_rename_dialogs_have_their_titles_and_hints() {
    let now = Instant::now();
    let abilities = Abilities {
        logout: true,
        rename_session: true,
        ..Abilities::default()
    };
    let mut state = base_state(Settings::default(), 80, 24, now);
    state.update_at(
        Event::Agent(AgentEvent::Abilities {
            abilities,
            auth_methods: Vec::new(),
        }),
        now,
    );
    state.update_at(Event::Run(action::action("agent.logout").unwrap()), now);
    let text = screen(&state, 80, 24);
    assert!(
        text.iter().any(|row| row.starts_with("▌   Log out")),
        "{text:#?}"
    );
    assert!(footer(&text).starts_with(" Enter yes  Esc no"), "{text:#?}");
    press(&mut state, "esc", now);
    state.update_at(Event::Run(action::action("session.rename").unwrap()), now);
    let text = screen(&state, 80, 24);
    assert!(
        text.iter().any(|row| row.starts_with("▌   Rename session")),
        "{text:#?}"
    );
    assert!(
        footer(&text).starts_with(" Enter save  Esc cancel"),
        "{text:#?}"
    );
}

// Scenario: sessions > Confirmation dialog > Title table
// Scenario: app-shell > Dialog bands > Band of a confirmation
#[test]
fn the_close_confirmation_is_a_band_with_the_title_close_session() {
    let now = Instant::now();
    let mut state = busy_session(now);
    state.update_at(Event::Run(action::action("session.close").unwrap()), now);
    let buffer = draw(&state, 80, 24);
    let text = rows_of(&buffer);
    let (x, y) = find(&buffer, "Close session");
    assert_eq!((x, buffer[(0, y)].symbol()), (4, "▌"));
    assert!(
        text.iter()
            .any(|row| row.contains("Close this session? It still works.")),
        "{text:#?}"
    );
    assert!(footer(&text).starts_with(" Enter yes  Esc no"), "{text:#?}");
}

// Scenario: sessions > Confirmation dialog > Title table
#[test]
fn the_archive_confirmation_is_a_band_with_the_title_archive_session() {
    let now = Instant::now();
    let mut state = busy_session(now);
    state.update(Event::Agent(AgentEvent::Abilities {
        abilities: Abilities {
            archive: true,
            ..Abilities::default()
        },
        auth_methods: Vec::new(),
    }));
    press(&mut state, "f2", now);
    state.update_at(Event::Run(action::action("session.archive").unwrap()), now);
    let buffer = draw(&state, 80, 24);
    let text = rows_of(&buffer);
    let (x, y) = find(&buffer, "Archive session");
    assert_eq!((x, buffer[(0, y)].symbol()), (4, "▌"));
    assert!(
        text.iter()
            .any(|row| row.contains("Archive this session? It still works.")),
        "{text:#?}"
    );
    assert!(footer(&text).starts_with(" Enter yes  Esc no"), "{text:#?}");
}

// Scenario: app-shell > Colours of a band > Colours of a request band
#[test]
fn a_request_band_has_the_attention_bar_on_the_attention_plane() {
    let mut settings = Settings::default();
    settings.ui.theme = Some(rgb_theme::NAME.into());
    settings.ui.colors = Colors::TrueColor;
    let (mut state, _) = questioning(settings, &["name"], "Which?");
    state.set_theme_files(vec![rgb_theme::file()]);
    let buffer = draw(&state, 80, 24);
    let (_, y) = find(&buffer, "Question from");
    let bar = &buffer[(0, y)];
    assert_eq!(bar.fg, ratatui::style::Color::Rgb(0xff, 0xb0, 0x2e));
    assert_eq!(bar.bg, ratatui::style::Color::Rgb(0x20, 0x1a, 0x10));
}

// Scenario: app-shell > Transcript under a band > Waiting row above the band
#[test]
fn the_end_of_the_transcript_shows_above_the_band() {
    let now = Instant::now();
    let mut state = base_state(Settings::default(), 80, 24, now);
    // A long transcript fills the region above the band.
    for n in 0..40 {
        state.update_at(
            session_event(SessionUpdate::MessageChunk {
                kind: lott_core::model::MessageKind::Agent,
                id: Some(format!("m{n}").into()),
                block: lott_core::model::ContentBlock::Text(format!("note {n}")),
            }),
            now,
        );
    }
    state.update_at(
        session_event(SessionUpdate::ToolCall(Box::new(ToolCallUpdate {
            id: "t1".into(),
            title: Field::Value("Run test".into()),
            ..ToolCallUpdate::default()
        }))),
        now,
    );
    state.update_at(
        session_event(SessionUpdate::RequestWaiting(PendingRequest {
            id: "r1".into(),
            kind: RequestKind::Permission {
                details: None,
                tool_call: Some("t1".into()),
                options: yes_no(),
            },
        })),
        now,
    );
    let text = screen(&state, 80, 24);
    let title = text
        .iter()
        .position(|row| row.contains("Permission ·"))
        .unwrap();
    assert_eq!(text[title - 1], "", "{text:#?}");
    assert!(text[title - 2].contains("Run test"), "{text:#?}");
}

// A dialog that opens over an overlay on the smallest screen keeps its hints.
#[test]
fn a_dialog_over_the_session_list_shows_its_hints_on_the_smallest_screen() {
    let now = Instant::now();
    let abilities = Abilities {
        list_sessions: true,
        delete_session: true,
        ..Abilities::default()
    };
    let mut state = base_state(Settings::default(), 40, 10, now);
    state.update_at(
        Event::Agent(AgentEvent::Abilities {
            abilities,
            auth_methods: Vec::new(),
        }),
        now,
    );
    press(&mut state, "f2", now);
    state.update_at(
        Event::Agent(AgentEvent::SessionList {
            sessions: vec![StoredSession {
                id: "s9".into(),
                cwd: PathBuf::from("/work/other"),
                title: Some("Old work".into()),
                updated_at: None,
            }],
            next_cursor: None,
        }),
        now,
    );
    press(&mut state, "down", now);
    press(&mut state, "delete", now);
    let text = screen(&state, 40, 10);
    assert!(footer(&text).starts_with(" Enter yes  Esc no"), "{text:#?}");
    assert!(
        text.iter().any(|row| row.contains("Delete session")),
        "{text:#?}"
    );
}

// A draft of four lines moves the composer: the band still sits on its row.
#[test]
fn a_band_sits_on_the_composer_row_when_the_draft_has_four_lines() {
    let now = Instant::now();
    let mut state = busy_session(now);
    for key in ["a", "alt+enter", "b", "alt+enter", "c", "alt+enter", "d"] {
        press(&mut state, key, now);
    }
    state.update_at(Event::Run(action::action("app.quit").unwrap()), now);
    let text = screen(&state, 80, 24);
    let last = text.len() - 1;
    assert!(text[last - 2].contains("Answer above"), "{text:#?}");
    assert_eq!(text[last - 3], "▌", "{text:#?}");
}

// The warning row and the selected environment row of the login command
// confirmation keep their style inside the band.
#[test]
fn the_login_confirmation_styles_its_warning_and_selected_rows() {
    use lott_core::{AgentCommand, AuthKind, AuthMethod};
    let now = Instant::now();
    let mut state = State::default();
    state.set_directory(PathBuf::from("/work/app"));
    state.set_agent_command(AgentCommand {
        program: "fake-agent".into(),
        args: Vec::new(),
        env: Default::default(),
        protocol: Default::default(),
    });
    state.update_at(
        Event::Resize {
            columns: 80,
            rows: 24,
        },
        now,
    );
    state.update_at(
        Event::Agent(AgentEvent::Abilities {
            abilities: Abilities::default(),
            auth_methods: vec![AuthMethod {
                id: "login".into(),
                name: "Log in".into(),
                description: None,
                kind: AuthKind::Terminal {
                    args: vec!["--login".into()],
                    env: vec![("TOKEN".into(), "x".into())],
                },
            }],
        }),
        now,
    );
    state.update_at(
        Event::Agent(AgentEvent::Connected {
            name: "Fake Agent".into(),
        }),
        now,
    );
    state.update_at(
        Event::Agent(AgentEvent::Session(SessionEvent::Opened {
            id: "s1".into(),
            cwd: PathBuf::from("/work/app"),
            additional_directories: Vec::new(),
        })),
        now,
    );
    state.update_at(Event::Run(action::action("agent.login").unwrap()), now);
    press(&mut state, "enter", now);
    let buffer = draw(&state, 80, 24);
    let (_, warning) = find(&buffer, "This ends 1 live session");
    let (x, env) = find(&buffer, "TOKEN");
    let plain = &buffer[(4, find(&buffer, "fake-agent").1)];
    assert_ne!(
        buffer[(4, warning)].fg,
        plain.fg,
        "the warning has its role"
    );
    let selected = &buffer[(x, env)];
    assert!(
        selected.bg != plain.bg || selected.modifier.contains(Modifier::REVERSED),
        "the selected row has its plane or reverse"
    );
}

// Scenario: status-line > Keys in the hints > Changed key of a confirmation
#[test]
fn the_quit_confirmation_names_the_changed_keys() {
    let now = Instant::now();
    let mut settings = Settings::default();
    settings.keys.insert(
        "confirm".to_owned(),
        BTreeMap::from([
            ("confirm.yes".to_owned(), vec!["f5".to_owned()]),
            ("confirm.no".to_owned(), vec!["f6".to_owned()]),
        ]),
    );
    let mut state = base_state(settings, 80, 24, now);
    state.update_at(
        session_event(SessionUpdate::State(StateReport {
            state: ReportedState::Running,
            stop_reason: None,
            background: None,
        })),
        now,
    );
    state.update_at(Event::Run(action::action("app.quit").unwrap()), now);
    let text = screen(&state, 80, 24);
    assert!(footer(&text).starts_with(" F5 quit  F6 stay"), "{text:#?}");
}

// Scenario: accessibility > ASCII symbols > Permission band in ASCII
#[test]
fn an_ascii_permission_band_has_the_bar_and_the_icon_in_ascii() {
    let mut settings = Settings::default();
    settings.ui.ascii = true;
    let (state, _) = asking(settings, (80, 24), "Edit a.rs", 3, yes_no());
    let text = screen(&state, 80, 24);
    let title = text
        .iter()
        .position(|row| row.contains("Permission - Edit a.rs"))
        .unwrap_or_else(|| panic!("{text:#?}"));
    assert!(text[title].starts_with("|!"), "{text:#?}");
    let band: Vec<&String> = text[title..]
        .iter()
        .take_while(|row| row.starts_with('|'))
        .collect();
    assert!(band.len() >= 8, "{text:#?}");
    assert!(!text.join("").contains('▌'), "{text:#?}");
}

// Scenario: app-shell > Dialog bands > Band of a confirmation
#[test]
fn the_bar_of_a_confirmation_is_not_amber() {
    let mut settings = Settings::default();
    settings.ui.theme = Some(rgb_theme::NAME.into());
    settings.ui.colors = Colors::TrueColor;
    let now = Instant::now();
    let mut state = base_state(settings, 80, 24, now);
    state.set_theme_files(vec![rgb_theme::file()]);
    state.update_at(
        session_event(SessionUpdate::State(StateReport {
            state: ReportedState::Running,
            stop_reason: None,
            background: None,
        })),
        now,
    );
    state.update_at(Event::Run(action::action("session.close").unwrap()), now);
    let buffer = draw(&state, 80, 24);
    let (_, y) = find(&buffer, "Close session");
    let bar = &buffer[(0, y)];
    assert_ne!(bar.fg, ratatui::style::Color::Rgb(0xff, 0xb0, 0x2e));
    assert_ne!(bar.fg, ratatui::style::Color::Reset);
}

// Scenario: accessibility > Colour is never the only signal > Signal table
#[test]
fn the_dialog_rows_of_the_signal_table_show_without_colour() {
    let mut settings = Settings::default();
    settings.ui.colors = Colors::None;
    let now = Instant::now();
    let mut state = base_state(settings, 80, 24, now);
    let mut field = text_field("name");
    field.required = true;
    state.update_at(
        session_event(SessionUpdate::RequestWaiting(PendingRequest {
            id: "q1".into(),
            kind: RequestKind::Question(Box::new(Question {
                message: "Fill in".to_owned(),
                mode: QuestionMode::Form(FormSchema {
                    title: None,
                    description: None,
                    fields: vec![field],
                }),
                tool_call: None,
                complete: false,
            })),
        })),
        now,
    );
    // Submit with the field empty: the fault shows under the field.
    let later = now + Duration::from_millis(500);
    press(&mut state, "tab", later);
    press(&mut state, "enter", later);
    let buffer = draw(&state, 80, 24);
    let text = rows_of(&buffer);
    let (_, bar) = find(&buffer, "Question from");
    assert_eq!(buffer[(0, bar)].symbol(), "▌");
    assert_eq!(buffer[(1, bar)].symbol(), "?");
    let (_, label) = find(&buffer, "name *");
    assert_eq!(buffer[(2, label)].symbol(), "❯");
    assert!(text.iter().any(|row| row.contains("Required")), "{text:#?}");
}

// Scenario: permissions > Diff only in the band > Diff after the answer
#[test]
fn diff_after_the_answer() {
    let mut full = Settings::default();
    full.transcript.detail = Detail::Full;
    let (mut state, now) = asking(full, (80, 30), "Write a.rs", 4, yes_no());
    let count = |state: &State| {
        screen(state, 80, 30)
            .iter()
            .filter(|row| row.contains("+ line "))
            .count()
    };
    assert_eq!(count(&state), 3, "the band shows the diff one time");
    // The user answers after the key guard.
    press(&mut state, "1", now + Duration::from_millis(500));
    let rows = screen(&state, 80, 30);
    let tool_row = rows
        .iter()
        .position(|row| row.contains("Write a.rs"))
        .unwrap_or_else(|| panic!("no tool row in {rows:?}"));
    let diff: Vec<&String> = rows[tool_row..]
        .iter()
        .filter(|row| row.contains("+ line "))
        .collect();
    assert_eq!(diff.len(), 3, "{rows:#?}");
}

// Scenario: permissions > Diff only in the band > Compact row after the answer
#[test]
fn compact_row_after_the_answer() {
    let mut compact = Settings::default();
    compact.transcript.detail = Detail::Compact;
    let (mut state, now) = asking(compact, (80, 30), "Write a.rs", 4, yes_no());
    press(&mut state, "1", now + Duration::from_millis(500));
    let rows = screen(&state, 80, 30);
    assert!(
        rows.iter().any(|row| row.contains("Write a.rs")),
        "{rows:#?}"
    );
    assert!(!rows.iter().any(|row| row.contains("+ line ")), "{rows:#?}");
}

// Scenario: permissions > Diff only in the band > Compact row of an edit that fails after the answer
#[test]
fn compact_row_of_an_edit_that_fails_after_the_answer() {
    let mut compact = Settings::default();
    compact.transcript.detail = Detail::Compact;
    let (mut state, now) = asking(compact, (80, 30), "Write a.rs", 4, yes_no());
    let answered = now + Duration::from_millis(500);
    press(&mut state, "1", answered);
    state.update_at(
        session_event(SessionUpdate::ToolCall(Box::new(ToolCallUpdate {
            id: "t1".into(),
            status: Field::Value(ToolStatus::Failed),
            ..ToolCallUpdate::default()
        }))),
        answered,
    );
    let rows = screen(&state, 80, 30);
    let tool_row = rows
        .iter()
        .position(|row| row.contains("Write a.rs"))
        .unwrap_or_else(|| panic!("no tool row in {rows:?}"));
    let diff: Vec<&String> = rows[tool_row..]
        .iter()
        .filter(|row| row.contains("+ line "))
        .collect();
    assert_eq!(diff.len(), 3, "{rows:#?}");
}

// Scenario: app-shell > Column of the dialog hints > Hints of the quit band
#[test]
fn hints_of_the_quit_band() {
    let now = Instant::now();
    let mut state = busy_session(now);
    state.update_at(Event::Run(action::action("app.quit").unwrap()), now);
    let text = screen(&state, 80, 24);
    let last = footer(&text);
    assert!(last.starts_with(" Enter quit  Esc stay"), "{text:#?}");
    assert_eq!(last.chars().next(), Some(' '), "column 0 is empty");
}

// Scenario: app-shell > Column of the dialog hints > Hints of a permission band
#[test]
fn hints_of_a_permission_band() {
    let (state, _) = asking(Settings::default(), (80, 24), "Edit a.rs", 3, yes_no());
    let text = screen(&state, 80, 24);
    assert!(footer(&text).starts_with(" Enter answer"), "{text:#?}");
}
