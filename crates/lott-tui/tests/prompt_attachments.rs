//! View tests of the mention popup for the `prompt-attachments` capability.

use std::path::PathBuf;

use lott_core::{
    AgentEvent, Event, IndexEntry, IndexEvent, IndexRequest, Key, KeyCode, State,
    model::SessionEvent,
};
use lott_tui::view;
use ratatui::Terminal;
use ratatui::backend::TestBackend;

fn screen_of(state: &State, width: u16, height: u16) -> Terminal<TestBackend> {
    let backend = TestBackend::new(width, height);
    let mut terminal = Terminal::new(backend).expect("in-memory terminal");
    terminal
        .draw(|frame| view(state, frame))
        .expect("draw succeeds");
    terminal
}

/// The rows of the screen from column 4, the text column, with no trailing space.
fn rows_of(terminal: &Terminal<TestBackend>) -> Vec<String> {
    let buf = terminal.backend().buffer();
    (0..buf.area.height)
        .map(|y| {
            let line: String = (4..buf.area.width).map(|x| buf[(x, y)].symbol()).collect();
            line.trim_end().to_owned()
        })
        .collect()
}

/// The text of each row that has the selection bar `▌` in column 0.
fn reversed_rows(terminal: &Terminal<TestBackend>) -> Vec<String> {
    let buf = terminal.backend().buffer();
    (0..buf.area.height)
        .filter(|&y| buf[(0, y)].symbol() == "▌")
        .map(|y| {
            let line: String = (4..buf.area.width).map(|x| buf[(x, y)].symbol()).collect();
            line.trim_end().to_owned()
        })
        .collect()
}

fn key(name: &str) -> Event {
    Event::Key(Key::parse(name).expect("valid key"))
}

fn typed(state: &mut State, text: &str) {
    for c in text.chars() {
        state.update(Event::Key(Key::plain(KeyCode::Char(c))));
    }
}

fn state_with_entries(paths: &[String], at_limit: bool) -> State {
    let mut state = State::default();
    state.set_directory(PathBuf::from("/work/app"));
    state.update(Event::Agent(AgentEvent::Connected {
        name: "Fake".into(),
    }));
    state.update(Event::Agent(AgentEvent::Session(SessionEvent::Opened {
        id: "s1".into(),
        cwd: PathBuf::from("/work/app"),
        additional_directories: Vec::new(),
    })));
    typed(&mut state, "@");
    let generation = match state.take_index_requests().as_slice() {
        [IndexRequest::Build { generation, .. }] => *generation,
        other => panic!("expected Build, got {other:?}"),
    };
    let entries = paths
        .iter()
        .map(|p| IndexEntry {
            path: p.clone(),
            absolute_path: PathBuf::from("/work/app").join(p),
            is_dir: p.ends_with('/'),
            hidden: lott_core::attachments::is_hidden_path(p),
        })
        .collect();
    state.update(Event::Index(IndexEvent::Finished {
        generation,
        entries,
        at_limit,
    }));
    state
}

// Scenario: prompt-attachments > Rows of the mention popup > More than 8 matches
#[test]
fn popup_shows_eight_rows_and_down_eight_times_selects_ninth_match() {
    let paths: Vec<String> = (1..=20).map(|n| format!("file_{n:02}.rs")).collect();
    let mut state = state_with_entries(&paths, false);

    let initial = screen_of(&state, 60, 24);
    let initial_rows = rows_of(&initial);
    let shown: Vec<&String> = initial_rows
        .iter()
        .filter(|r| r.starts_with("file_"))
        .collect();
    assert_eq!(shown.len(), 8);
    assert_eq!(shown[0], "file_01.rs");
    assert_eq!(shown[7], "file_08.rs");
    assert_eq!(reversed_rows(&initial), vec!["file_01.rs"]);

    for _ in 0..8 {
        state.update(key("down"));
    }
    let after = screen_of(&state, 60, 24);
    let after_rows = rows_of(&after);
    let shown_after: Vec<&String> = after_rows
        .iter()
        .filter(|r| r.starts_with("file_"))
        .collect();
    assert_eq!(shown_after.len(), 8);
    assert!(shown_after.iter().any(|r| *r == "file_09.rs"));
    assert_eq!(reversed_rows(&after), vec!["file_09.rs"]);
}

// Scenario: prompt-attachments > Rows of the mention popup > Long path on a narrow screen
#[test]
fn long_path_on_narrow_screen_is_cut_at_start_with_ellipsis() {
    let prefix = "a/".repeat(34);
    let path = format!("{prefix}config.toml");
    assert_eq!(path.len(), 79);
    let path80 = format!("x{path}");
    assert_eq!(path80.len(), 80);

    let state = state_with_entries(&[path80], false);
    let terminal = screen_of(&state, 40, 24);
    let selected = reversed_rows(&terminal);
    assert_eq!(selected.len(), 1);
    assert!(selected[0].starts_with('…'), "row was: {}", selected[0]);
    assert!(
        selected[0].ends_with("/config.toml"),
        "row was: {}",
        selected[0]
    );
    // The text column ends before the last column.
    assert_eq!(selected[0].chars().count(), 35);
}

#[test]
fn popup_renders_indexing_no_match_and_too_many_files_banners() {
    // 1. Indexing during first build.
    let mut state = State::default();
    state.set_directory(PathBuf::from("/work/app"));
    typed(&mut state, "@");
    let indexing_rows = rows_of(&screen_of(&state, 60, 24));
    assert!(
        indexing_rows.iter().any(|r| r == "Indexing"),
        "{indexing_rows:#?}"
    );

    // 2. No file matches after build completes with empty matches.
    let generation = match state.take_index_requests().as_slice() {
        [IndexRequest::Build { generation, .. }] => *generation,
        other => panic!("expected Build, got {other:?}"),
    };
    state.update(Event::Index(IndexEvent::Finished {
        generation,
        entries: vec![IndexEntry {
            path: "a.rs".into(),
            absolute_path: PathBuf::from("/work/app/a.rs"),
            is_dir: false,
            hidden: false,
        }],
        at_limit: false,
    }));
    typed(&mut state, "zzzz");
    let no_match_rows = rows_of(&screen_of(&state, 60, 24));
    assert!(no_match_rows.iter().any(|r| r == "No file matches"));

    // 3. Too many files banner takes one of the 8 rows below the matches.
    let paths: Vec<String> = (1..=20).map(|n| format!("m{n:02}.rs")).collect();
    let limited = state_with_entries(&paths, true);
    let limited_rows = rows_of(&screen_of(&limited, 60, 24));
    let file_rows: Vec<_> = limited_rows.iter().filter(|r| r.starts_with("m")).collect();
    assert_eq!(file_rows.len(), 7);
    assert!(
        limited_rows
            .iter()
            .any(|r| r == "Too many files · type a longer path")
    );
}
