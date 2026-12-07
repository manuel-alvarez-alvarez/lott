//! View tests of the `vim-mode` capability: the cursor shape sequences, the
//! mode label and the selection on a backend in memory.

use lott_core::composer::CursorShape;
use lott_core::{Event, Key, KeyCode, Settings, State};
use lott_tui::CursorShaper;
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::layout::Rect;
use ratatui::style::Modifier;

fn vim_state() -> State {
    let mut settings = Settings::default();
    settings.composer.vim = true;
    State::new(settings, Vec::new())
}

fn press(state: &mut State, name: &str) {
    state.update(Event::Key(Key::parse(name).expect("valid key name")));
}

fn typed(state: &mut State, text: &str) {
    for c in text.chars() {
        state.update(Event::Key(Key::plain(KeyCode::Char(c))));
    }
}

fn screen_of(state: &State) -> Terminal<TestBackend> {
    let mut terminal = Terminal::new(TestBackend::new(40, 12)).unwrap();
    terminal
        .draw(|frame| lott_tui::view(state, frame))
        .expect("the screen draws");
    terminal
}

fn shapes_written(shaper: &mut CursorShaper, wanted: Option<CursorShape>) -> Vec<u8> {
    let mut out = Vec::new();
    shaper.update(&mut out, wanted).expect("the write works");
    out
}

#[test]
fn the_cursor_shape_sequence_changes_with_the_mode() {
    let mut state = vim_state();
    let mut shaper = CursorShaper::default();
    assert_eq!(
        shapes_written(&mut shaper, state.cursor_shape()),
        b"\x1b[6 q"
    );
    // No new sequence while the shape stays.
    assert_eq!(shapes_written(&mut shaper, state.cursor_shape()), b"");
    press(&mut state, "esc");
    assert_eq!(
        shapes_written(&mut shaper, state.cursor_shape()),
        b"\x1b[2 q"
    );
    typed(&mut state, "i");
    assert_eq!(
        shapes_written(&mut shaper, state.cursor_shape()),
        b"\x1b[6 q"
    );
    // Without the vim mode, the terminal gets its default shape back.
    assert_eq!(shapes_written(&mut shaper, None), b"\x1b[0 q");
}

#[test]
fn without_the_vim_mode_lott_writes_no_cursor_shape() {
    let state = State::default();
    let mut shaper = CursorShaper::default();
    assert_eq!(shapes_written(&mut shaper, state.cursor_shape()), b"");
}

#[test]
fn the_top_border_shows_the_vim_label() {
    let mut state = vim_state();
    typed(&mut state, "ab");
    press(&mut state, "esc");
    let terminal = screen_of(&state);
    let area = terminal.backend().buffer().area;
    let composer = lott_tui::regions(&state, area).composer;
    let buffer = terminal.backend().buffer();
    let border: String = (composer.x..composer.right())
        .map(|x| buffer[(x, composer.y)].symbol())
        .collect();
    assert!(border.contains("NORMAL"), "{border}");
}

// Scenario: vim-mode > Change of the vim setting > Turn the vim mode on with a draft
#[test]
fn a_reload_that_turns_the_vim_mode_on_keeps_the_draft_and_shows_insert() {
    let mut state = State::default();
    typed(&mut state, "half done");
    state.update(Event::Run(
        lott_core::action::action("config.reload").expect("the action exists"),
    ));
    assert!(state.take_reload(), "the loop reads the file again");
    let mut settings = Settings::default();
    settings.composer.vim = true;
    state.apply_reload(settings, Vec::new(), None);

    assert_eq!(state.draft(), "half done");
    let terminal = screen_of(&state);
    let area = terminal.backend().buffer().area;
    let composer = lott_tui::regions(&state, area).composer;
    let buffer = terminal.backend().buffer();
    let border: String = (composer.x..composer.right())
        .map(|x| buffer[(x, composer.y)].symbol())
        .collect();
    assert!(border.contains("INSERT"), "{border}");
}

#[test]
fn the_selection_shows_in_reverse_video() {
    let mut state = vim_state();
    typed(&mut state, "abcd");
    press(&mut state, "esc");
    typed(&mut state, "0lvl");
    let terminal = screen_of(&state);
    let area = terminal.backend().buffer().area;
    let composer = lott_tui::regions(&state, area).composer;
    let inner = Rect::new(composer.x + 1, composer.y + 1, 4, 1);
    let buffer = terminal.backend().buffer();
    let reversed: Vec<bool> = (inner.x..inner.right())
        .map(|x| buffer[(x, inner.y)].modifier.contains(Modifier::REVERSED))
        .collect();
    assert_eq!(reversed, [false, true, true, false]);
}
