use lott_core::{Event, Exit, Key, Signal, State};

fn after(events: impl IntoIterator<Item = Event>) -> Option<Exit> {
    let mut state = State::default();
    for event in events {
        state.update(event);
    }
    state.exit()
}

#[test]
fn ctrl_c_ends_the_run_with_status_0() {
    let exit = after([Event::Key(Key::Ctrl('c'))]);

    assert_eq!(exit, Some(Exit::Quit));
    assert_eq!(Exit::Quit.status(), 0);
}

#[test]
fn no_other_key_ends_the_run() {
    let keys = [Key::Char('q'), Key::Char('c'), Key::Ctrl('d'), Key::Other];

    assert_eq!(after(keys.map(Event::Key)), None);
}

#[test]
fn each_signal_ends_the_run_with_128_plus_its_number() {
    for (signal, status) in [
        (Signal::Interrupt, 130),
        (Signal::Terminate, 143),
        (Signal::Hangup, 129),
    ] {
        let exit = after([Event::Signal(signal)]).expect("a signal ends the run");

        assert_eq!(exit.status(), status);
    }
}

#[test]
fn the_first_cause_of_the_end_stays() {
    let exit = after([Event::Signal(Signal::Terminate), Event::Key(Key::Ctrl('c'))]);

    assert_eq!(exit, Some(Exit::Signal(Signal::Terminate)));
}
