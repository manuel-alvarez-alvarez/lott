//! View tests of the `plans` capability on a backend in memory: the style
//! of the plan row and of the entries, the width and the smallest screen.

use std::path::PathBuf;
use std::time::SystemTime;

use lott_core::action;
use lott_core::model::{
    EntryStatus, Plan, PlanEntry, Priority, ReportedState, SessionEvent, SessionUpdate, StateReport,
};
use lott_core::{AgentEvent, Event, Settings, State};
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::buffer::Buffer;
use ratatui::style::Modifier;

fn session_event(event: SessionEvent) -> Event {
    Event::Agent(AgentEvent::Session(event))
}

fn update(update: SessionUpdate) -> Event {
    session_event(SessionEvent::Update {
        session: "s1".into(),
        time: Some(SystemTime::UNIX_EPOCH),
        update,
    })
}

fn entry(content: &str, status: EntryStatus) -> PlanEntry {
    PlanEntry {
        content: content.to_owned(),
        priority: Priority::Medium,
        status,
    }
}

/// A state with a running session `s1` and the plan `default`.
fn state_with(settings: Settings, entries: Vec<PlanEntry>) -> State {
    let mut state = State::new(settings, Vec::new());
    state.set_directory(PathBuf::from("/work"));
    state.update(session_event(SessionEvent::Opened {
        id: "s1".into(),
        cwd: PathBuf::from("/work"),
        additional_directories: Vec::new(),
    }));
    state.update(update(SessionUpdate::State(StateReport {
        state: ReportedState::Running,
        stop_reason: None,
        background: None,
    })));
    state.update(update(SessionUpdate::Plan {
        id: "default".into(),
        plan: Plan::Items(entries),
    }));
    state
}

fn draw(state: &State, columns: u16, rows: u16) -> Terminal<TestBackend> {
    let mut terminal = Terminal::new(TestBackend::new(columns, rows)).unwrap();
    terminal
        .draw(|frame| lott_tui::view(state, frame))
        .expect("the screen draws");
    terminal
}

fn row_text(buffer: &Buffer, y: u16) -> String {
    (0..buffer.area.width)
        .map(|x| buffer[(x, y)].symbol())
        .collect::<String>()
        .trim_end()
        .to_owned()
}

/// The row of the screen that starts with `prefix`.
fn row_with(buffer: &Buffer, prefix: &str) -> Option<u16> {
    (0..buffer.area.height).find(|&y| row_text(buffer, y).trim_start().starts_with(prefix))
}

/// The column of the first cell of `needle` on row `y`.
fn column_of(buffer: &Buffer, y: u16, needle: &str) -> u16 {
    let text: Vec<&str> = (0..buffer.area.width)
        .map(|x| buffer[(x, y)].symbol())
        .collect();
    let line = text.concat();
    let byte = line.find(needle).expect("the text is on the row");
    u16::try_from(line[..byte].chars().count()).unwrap()
}

// Scenario: plans > One line in the plan row > Markdown in an entry
#[test]
fn the_plan_row_shows_inline_markdown() {
    let state = state_with(
        Settings::default(),
        vec![entry("Fix **all** tests", EntryStatus::Pending)],
    );
    let terminal = draw(&state, 60, 12);
    let buffer = terminal.backend().buffer();
    let y = row_with(buffer, "Plan").expect("a plan row");
    assert_eq!(row_text(buffer, y).trim_start(), "Plan 0/1 ▸ Fix all tests");
    // The plan row starts in column 4.
    assert_eq!(column_of(buffer, y, "Plan"), 4);
    let all = column_of(buffer, y, "all");
    assert!(buffer[(all, y)].modifier.contains(Modifier::BOLD));
    let fix = column_of(buffer, y, "Fix");
    assert!(!buffer[(fix, y)].modifier.contains(Modifier::BOLD));
}

// Scenario: plans > One line in the plan row > Long entry
#[test]
fn a_long_entry_gives_one_row_that_ends_with_an_ellipsis() {
    let state = state_with(
        Settings::default(),
        vec![entry(&"x".repeat(200), EntryStatus::Pending)],
    );
    let terminal = draw(&state, 40, 12);
    let buffer = terminal.backend().buffer();
    let rows: Vec<u16> = (0..buffer.area.height)
        .filter(|&y| row_text(buffer, y).contains('x'))
        .collect();
    assert_eq!(rows.len(), 1);
    let text = row_text(buffer, rows[0]);
    assert!(text.starts_with("    Plan 0/1 ▸ x"));
    assert!(text.ends_with('…'));
    // The last column stays empty.
    assert_eq!(text.chars().count(), 39);
}

fn entry_table() -> Vec<PlanEntry> {
    vec![
        entry("Step", EntryStatus::Pending),
        entry("Step", EntryStatus::InProgress),
        entry("Step", EntryStatus::Completed),
        entry("Step", EntryStatus::Cancelled),
        entry("Step", EntryStatus::Unknown("blocked".into())),
    ]
}

fn open_plan_rows(settings: Settings) -> (Vec<String>, Vec<Modifier>, Vec<Modifier>) {
    let mut state = state_with(settings, entry_table());
    state.update(Event::Run(action::action("plan.toggle").unwrap()));
    let terminal = draw(&state, 60, 20);
    let buffer = terminal.backend().buffer();
    let head = row_with(buffer, "Plan 1/4").expect("the open plan");
    let rows = (head + 1..head + 6).collect::<Vec<u16>>();
    let text = rows
        .iter()
        .map(|&y| row_text(buffer, y).trim_start().to_owned())
        .collect();
    // The modifiers of the mark and of the content of each entry.
    let marks = rows.iter().map(|&y| buffer[(4, y)].modifier).collect();
    let contents = rows
        .iter()
        .map(|&y| {
            let x = column_of(buffer, y, "Step");
            buffer[(x, y)].modifier
        })
        .collect();
    (text, marks, contents)
}

// Scenario: plans > Entry marks > Entry table
#[test]
fn each_status_has_its_mark_and_its_style() {
    let (text, marks, contents) = open_plan_rows(Settings::default());
    assert_eq!(text, ["□ Step", "▸ Step", "✓ Step", "⊘ Step", "□ Step"]);
    assert!(!contents[0].contains(Modifier::DIM));
    assert!(!contents[1].contains(Modifier::DIM));
    assert!(contents[2].contains(Modifier::DIM));
    assert!(!contents[2].contains(Modifier::CROSSED_OUT));
    assert!(marks[3].contains(Modifier::DIM));
    assert!(contents[3].contains(Modifier::DIM));
    assert!(contents[3].contains(Modifier::CROSSED_OUT));
    assert!(!contents[4].contains(Modifier::DIM));
}

// Scenario: plans > Entry marks > Entry table
#[test]
fn the_ascii_setting_gives_the_ascii_marks() {
    let mut settings = Settings::default();
    settings.ui.ascii = true;
    let (text, _, _) = open_plan_rows(settings);
    assert_eq!(
        text,
        ["[ ] Step", "[>] Step", "[x] Step", "[-] Step", "[ ] Step"]
    );
}

// Scenario: plans > Plan rows are optional > Smallest screen
#[test]
fn the_smallest_screen_keeps_the_composer_and_the_plan_stays_in_the_view() {
    let entries = ["a", "b", "c", "d"]
        .iter()
        .map(|c| entry(c, EntryStatus::Pending))
        .collect();
    let mut state = state_with(Settings::default(), entries);
    state.update(Event::Resize {
        columns: 40,
        rows: 10,
    });
    let terminal = draw(&state, 40, 10);
    let buffer = terminal.backend().buffer();
    let regions = lott_tui::regions(&state, buffer.area);
    assert!(regions.transcript.height >= 1);
    assert!(regions.composer.height >= 2);
    assert_eq!(regions.footer.height, 1);

    // The plan view shows the four entries.
    let view = state.plan_view(38, 40);
    let rows: Vec<String> = view.rows.iter().map(|r| r.plain_text()).collect();
    assert_eq!(rows, ["Plan · 0/4 done", "□ a", "□ b", "□ c", "□ d"]);
    state.update(Event::Run(action::action("plan.view").unwrap()));
    let terminal = draw(&state, 40, 10);
    let buffer = terminal.backend().buffer();
    // The rows start in column 4, after the gutter. The head row is selected.
    let head = row_with(buffer, "▌   Plan · 0/4 done").expect("the head row shows");
    for (offset, name) in ["a", "b", "c", "d"].iter().enumerate() {
        let row = head + 1 + u16::try_from(offset).unwrap();
        assert_eq!(row_text(buffer, row), format!("    □ {name}"));
    }
}
