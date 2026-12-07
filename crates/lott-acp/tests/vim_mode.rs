//! The wire rules of the `vim-mode` capability, on the whole path: the state
//! of `lott-core` with vim mode on sends the commands, the machine of each
//! version answers with lines and events. This test plays the part of the
//! terminal loop.

#[macro_use]
mod common;

use common::{Machine, Output, Version};

use lott_core::composer::VimMode;
use lott_core::{Event, Key, KeyCode, Settings, State};
use lott_fake_agent::initialize_result;
use serde_json::{Value, json};

struct Loop {
    machine: Machine,
    state: State,
    /// Each message that `lott` sent, in order.
    lines: Vec<Value>,
}

impl Loop {
    /// A connected agent with vim mode on and the session `s1`, which works
    /// on the prompt `go`. The composer is in insert mode with an empty draft.
    fn working(version: Version) -> Self {
        let mut settings = Settings::default();
        settings.composer.vim = true;
        let mut machine = Machine::new(version, "fake-agent");
        let start = machine.start();
        let mut this = Loop {
            machine,
            state: State::new(settings, Vec::new()),
            lines: Vec::new(),
        };
        this.absorb(start);
        this.state.set_directory("/work".into());
        this.respond(1, initialize_result(Some("fake"), None));
        let id = this.id_of("session/new");
        this.respond(id, json!({ "sessionId": "s1" }));
        this.type_text("go");
        this.key("enter");
        assert_eq!(this.count("session/prompt"), 1);
        assert_eq!(this.state.vim_mode(), Some(VimMode::Insert));
        this
    }

    fn absorb(&mut self, outputs: Vec<Output>) {
        for output in outputs {
            match output {
                Output::Line(line) => self.lines.push(serde_json::from_str(&line).unwrap()),
                Output::Event(event) => self.state.update(Event::Agent(event)),
                Output::Ignored(_) => {}
                Output::HandshakeFailed(cause) => panic!("the handshake failed: {cause}"),
            }
        }
        self.pump();
    }

    fn pump(&mut self) {
        for command in self.state.take_commands() {
            let outputs = self.machine.command(command);
            self.absorb(outputs);
        }
    }

    fn respond(&mut self, id: u64, result: Value) {
        let line = json!({ "jsonrpc": "2.0", "id": id, "result": result }).to_string();
        let outputs = self.machine.receive(&line);
        self.absorb(outputs);
    }

    fn key(&mut self, name: &str) {
        let key = Key::parse(name).expect("a key name");
        self.state.update(Event::Key(key));
        self.pump();
    }

    fn type_text(&mut self, text: &str) {
        for c in text.chars() {
            self.state.update(Event::Key(Key::plain(KeyCode::Char(c))));
            self.pump();
        }
    }

    fn count(&self, method: &str) -> usize {
        self.lines
            .iter()
            .filter(|line| line["method"] == method)
            .count()
    }

    fn id_of(&self, method: &str) -> u64 {
        self.lines
            .iter()
            .rev()
            .find(|line| line["method"] == method)
            .and_then(|line| line["id"].as_u64())
            .expect("a request with an ID")
    }
}

// Scenario: vim-mode > Escape key > One Esc does not interrupt
fn one_esc_in_insert_mode_changes_the_mode_and_sends_no_cancel(version: Version) {
    let mut run = Loop::working(version);

    run.key("esc");

    assert_eq!(run.state.vim_mode(), Some(VimMode::Normal));
    assert_eq!(run.count("session/cancel"), 0);
}

// Scenario: vim-mode > Escape key > Esc in normal mode interrupts
fn esc_in_normal_mode_interrupts_the_turn(version: Version) {
    let mut run = Loop::working(version);
    run.key("esc");
    assert_eq!(run.state.vim_mode(), Some(VimMode::Normal));
    assert_eq!(run.count("session/cancel"), 0);

    run.key("esc");

    // The interrupt table of a busy session: `lott` interrupts the turn.
    assert_eq!(run.count("session/cancel"), 1);
}

// Scenario: vim-mode > Escape key > Esc drops a pending count
fn esc_drops_a_pending_count_and_sends_no_cancel(version: Version) {
    let mut run = Loop::working(version);
    run.type_text("one two three four");
    run.key("esc");
    run.type_text("0");
    assert_eq!(run.state.composer().cursor(), 0);

    run.type_text("3");
    run.key("esc");

    assert_eq!(run.count("session/cancel"), 0);
    run.type_text("w");
    assert_eq!(run.state.composer().cursor(), "one ".len());
}

in_both_versions!(
    one_esc_in_insert_mode_changes_the_mode_and_sends_no_cancel,
    esc_in_normal_mode_interrupts_the_turn,
    esc_drops_a_pending_count_and_sends_no_cancel,
);
