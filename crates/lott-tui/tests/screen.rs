//! Snapshots of the screen on a backend in memory.

use insta::assert_snapshot;
use lott_core::State;
use ratatui::Terminal;
use ratatui::backend::TestBackend;

fn draw(terminal: &mut Terminal<TestBackend>) {
    terminal
        .draw(|frame| lott_tui::view(&State::default(), frame))
        .expect("the screen draws");
}

#[test]
fn the_first_screen_shows_the_name_and_the_quit_hint() {
    let mut terminal = Terminal::new(TestBackend::new(30, 5)).unwrap();

    draw(&mut terminal);

    assert_snapshot!(terminal.backend(), @r#"
    "lott                          "
    "                              "
    "                              "
    "                              "
    "Ctrl+C: quit                  "
    "#);
}

#[test]
fn a_smaller_terminal_gets_a_screen_of_its_size() {
    let mut terminal = Terminal::new(TestBackend::new(100, 30)).unwrap();
    draw(&mut terminal);

    terminal.backend_mut().resize(60, 20);
    draw(&mut terminal);

    assert_snapshot!(terminal.backend(), @r#"
    "lott                                                        "
    "                                                            "
    "                                                            "
    "                                                            "
    "                                                            "
    "                                                            "
    "                                                            "
    "                                                            "
    "                                                            "
    "                                                            "
    "                                                            "
    "                                                            "
    "                                                            "
    "                                                            "
    "                                                            "
    "                                                            "
    "                                                            "
    "                                                            "
    "                                                            "
    "Ctrl+C: quit                                                "
    "#);
}
