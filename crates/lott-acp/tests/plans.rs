//! Wire and state loop tests of the `plans` capability in both versions of
//! ACP: the plan messages of the fake agent reach the plans of the session.

use std::path::PathBuf;

#[macro_use]
mod common;

use common::{Machine, Output, Version};
use lott_core::model::Session;
use lott_core::{Event, Settings, State};
use lott_fake_agent::{
    initialize_result, items_plan, legacy_plan, markdown_plan, other_plan, plan_entry, plan_removed,
};
use serde_json::{Value, json};

struct Loop {
    machine: Machine,
    state: State,
}

impl Loop {
    /// A state that has connected and opened the session `s1`.
    fn new(version: Version) -> Self {
        let mut machine = Machine::new(version, "fake-agent");
        let start = machine.start();
        let mut state = State::new(Settings::default(), Vec::new());
        state.set_directory(PathBuf::from("/work/app"));
        let mut this = Loop { machine, state };
        this.absorb(start);
        this.respond(1, initialize_result(Some("fake"), None));
        this.respond(2, json!({ "sessionId": "s1" }));
        this
    }

    fn absorb(&mut self, outputs: Vec<Output>) {
        for output in outputs {
            if let Output::Event(event) = output {
                self.state.update(Event::Agent(event));
            }
        }
        for command in self.state.take_commands() {
            let outputs = self.machine.command(command);
            self.absorb(outputs);
        }
    }

    fn line(&mut self, line: &str) {
        let outputs = self.machine.receive(line);
        self.absorb(outputs);
    }

    fn respond(&mut self, id: u64, result: Value) {
        self.line(&json!({ "jsonrpc": "2.0", "id": id, "result": result }).to_string());
    }

    fn session(&self) -> &Session {
        self.state.sessions().get(&"s1".into()).expect("a session")
    }

    fn rows(&self) -> Vec<String> {
        self.state
            .plan_rows(100)
            .iter()
            .map(|row| row.plain_text())
            .collect()
    }

    fn view(&self) -> Vec<String> {
        self.state
            .plan_view(100, 40)
            .rows
            .iter()
            .map(|row| row.plain_text())
            .collect()
    }
}

// Only v1: the legacy update `plan` does not exist in v2 (acp-v2, Plans of version 2).
#[test]
fn an_entry_with_an_unknown_status_and_priority_shows_as_pending_and_medium() {
    let mut lp = Loop::new(Version::V1);
    lp.line(&legacy_plan(
        "s1",
        vec![plan_entry("Step", "urgent", "blocked")],
    ));
    assert_eq!(lp.rows(), ["Plan 0/1 ▸ Step"]);
    assert_eq!(lp.view(), ["Plan · 0/1 done", "□ Step"]);
}

// Only v1: the legacy update `plan` does not exist in v2 (acp-v2, Plans of version 2).
#[test]
fn a_legacy_plan_and_a_named_plan_are_two_plans_that_a_removal_ends() {
    let mut lp = Loop::new(Version::V1);
    lp.line(&legacy_plan("s1", vec![plan_entry("a", "high", "pending")]));
    lp.line(&items_plan(
        "s1",
        "p2",
        vec![plan_entry("b", "low", "in_progress")],
    ));
    assert_eq!(lp.session().plans.len(), 2);
    assert_eq!(lp.rows(), ["Plan 0/1 ▸ b (+1 plan)"]);
    lp.line(&plan_removed("s1", "p2"));
    assert_eq!(lp.rows(), ["Plan 0/1 ▸ ! a"]);
}

fn a_markdown_plan_keeps_its_path_and_a_plan_of_an_unknown_type_shows_in_the_view_only(
    version: Version,
) {
    let mut lp = Loop::new(version);
    lp.line(&markdown_plan(
        "s1",
        "p1",
        "# Fix",
        Some("/work/app/fix.md"),
    ));
    lp.line(&other_plan("s1", "p2", "kanban"));
    assert_eq!(
        lp.view(),
        [
            "Plan",
            "fix.md",
            "Fix",
            "",
            "Plan of type kanban is not shown"
        ]
    );
}

in_both_versions!(
    a_markdown_plan_keeps_its_path_and_a_plan_of_an_unknown_type_shows_in_the_view_only,
);
