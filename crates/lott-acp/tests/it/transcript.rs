//! Wire and state tests of notices and compaction items of the `transcript`
//! capability in both versions of ACP, using `lott-fake-agent` message builders.

use std::path::PathBuf;

use crate::common::{Machine, Output, Version};
use lott_core::model::Activity;
use lott_core::{Event, Key, ModelCommand, Settings, State};
use lott_fake_agent::{
    compaction_summary_chunk, compaction_update, initialize_result, initialize_result_with,
    notice_update, session_update,
};
use serde_json::{Value, json};

struct Loop {
    machine: Machine,
    state: State,
    lines: Vec<Value>,
}

impl Loop {
    fn new(version: Version, init: Value) -> Self {
        let mut machine = Machine::new(version, "fake-agent");
        let start = machine.start();
        let mut settings = Settings::default();
        settings.transcript.detail = lott_core::settings::Detail::Compact;
        let mut state = State::new(settings, Vec::new());
        state.set_directory(PathBuf::from("/work/app"));
        let mut this = Loop {
            machine,
            state,
            lines: Vec::new(),
        };
        this.absorb(start);
        this.respond(1, init);
        let id = this.id_of("session/new");
        this.respond(id, json!({ "sessionId": "s1" }));
        this
    }

    fn restart(&mut self, init: Value) {
        self.machine = Machine::new(self.machine.version(), "fake-agent");
        self.lines.clear();
        self.state.update(Event::AgentStarting);
        let start = self.machine.start();
        self.absorb(start);
        self.respond(1, init);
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

    fn command(&mut self, command: ModelCommand) {
        let outputs = self.machine.command(command);
        self.absorb(outputs);
    }

    fn line(&mut self, line: &str) {
        let outputs = self.machine.receive(line);
        self.absorb(outputs);
    }

    fn respond(&mut self, id: u64, result: Value) {
        self.line(&json!({ "jsonrpc": "2.0", "id": id, "result": result }).to_string());
    }

    fn id_of(&self, method: &str) -> u64 {
        self.lines
            .iter()
            .rev()
            .find(|line| line.get("method").and_then(Value::as_str) == Some(method))
            .and_then(|line| line.get("id"))
            .and_then(Value::as_u64)
            .unwrap_or_else(|| panic!("no request for {method}: {:?}", self.lines))
    }

    fn key(&mut self, name: &str) {
        self.state
            .update(Event::Key(Key::parse(name).expect("valid key")));
        self.pump();
    }

    fn rows(&self) -> Vec<String> {
        self.state
            .transcript_frame(80, 20)
            .rows
            .into_iter()
            .map(|r| r.plain_text())
            .collect()
    }
}

// Only v1: v2 has no `clientCapabilities` for notices and compaction (acp-v2,
// Updates without a capability).
#[test]
fn v1_initialize_advertises_notices_and_compaction_capabilities() {
    let run = Loop::new(Version::V1, initialize_result(Some("fake"), None));
    let init = run
        .lines
        .iter()
        .find(|line| line.get("method").and_then(Value::as_str) == Some("initialize"))
        .expect("initialize sent");
    let session = &init["params"]["clientCapabilities"]["session"];
    assert_eq!(session["notices"], json!({}));
    assert_eq!(session["compaction"], json!({}));
}

// Scenario: transcript > Notices from the agent > Warning notice
fn wire_warning_notice_renders_bold_title_description_and_opens_no_dialog(version: Version) {
    let mut run = Loop::new(version, initialize_result(Some("fake"), None));
    run.line(&notice_update(
        "s1",
        "warning",
        "Rate limit near",
        Some("80% of the hour is used"),
    ));

    let frame = run.state.transcript_frame(80, 20);
    let rows: Vec<String> = frame.rows.iter().map(|r| r.plain_text()).collect();
    assert_eq!(rows, ["Rate limit near", "80% of the hour is used"]);
    assert!(
        frame.rows[0]
            .spans
            .iter()
            .any(|s| s.text == "Rate limit near" && s.style.bold)
    );
    assert!(run.state.views().dialog().is_none());
}

// Scenario: transcript > Notices from the agent > Unknown severity and Markdown marks
fn wire_unknown_severity_notice_shows_info_mark_and_literal_markdown(version: Version) {
    let mut run = Loop::new(version, initialize_result(Some("fake"), None));
    run.line(&notice_update("s1", "debug", "**x**", None));

    assert_eq!(run.rows(), ["**x**"]);
}

// Scenario: transcript > Notices from the agent > Error notice during a turn
fn wire_error_notice_during_pending_prompt_keeps_session_running(version: Version) {
    let mut run = Loop::new(version, initialize_result(Some("fake"), None));
    run.state.update(Event::Paste("work".into()));
    run.key("enter");
    assert_eq!(run.state.visible().unwrap().activity(), Activity::Running);

    run.line(&notice_update("s1", "error", "Quota low", None));

    assert_eq!(run.state.visible().unwrap().activity(), Activity::Running);
    assert!(run.rows().contains(&"Quota low".to_owned()));
}

// Scenario: transcript > Notices are not history > Session opened again
fn wire_reloading_session_after_restart_without_notice_in_replay_removes_notice(version: Version) {
    let init = initialize_result_with(json!({ "loadSession": true }));
    let mut run = Loop::new(version, init.clone());
    run.line(&notice_update(
        "s1",
        "warning",
        "Rate limit near",
        Some("80% of the hour is used"),
    ));
    assert_eq!(run.rows(), ["Rate limit near", "80% of the hour is used"]);

    // Agent restarts and `lott` loads `s1` with a replay that has no `notice`.
    run.restart(init);
    run.command(ModelCommand::OpenSession {
        id: "s1".into(),
        cwd: PathBuf::from("/work/app"),
        additional_directories: Vec::new(),
    });
    // In v2, `lott` opens a stored session with `session/resume`.
    let load = match version {
        Version::V1 => "session/load",
        Version::V2 => "session/resume",
    };
    let load_id = run.id_of(load);
    run.line(&session_update(
        "s1",
        json!({
            "sessionUpdate": "agent_message_chunk",
            "content": { "type": "text", "text": "History message" },
        }),
    ));
    run.respond(load_id, json!(null));

    let rows = run.rows();
    assert_eq!(rows, ["History message"]);
    assert!(rows.iter().all(|r| !r.contains("Rate limit")));
}

// Scenario: transcript > Compaction items > Compaction table
fn wire_compaction_statuses_match_compaction_table(version: Version) {
    let cases = [
        ("in_progress", None, "⠋ Compacting context"),
        ("completed", None, "Context compacted"),
        ("failed", Some("too large"), "Compaction failed: too large"),
        ("failed", None, "Compaction failed"),
        ("cancelled", None, "Compaction cancelled"),
        ("archived", None, "⠋ Compacting context"),
    ];
    for (status, error, expected) in cases {
        let mut run = Loop::new(version, initialize_result(Some("fake"), None));
        run.line(&compaction_update("s1", "c1", status, None, error));
        assert_eq!(run.rows(), [expected], "status {status:?}");
    }
}

// Scenario: transcript > Compaction items > Summary in chunks and then replaced
fn wire_compaction_summary_chunks_replaced_on_completion_and_opened_with_detail(version: Version) {
    let mut run = Loop::new(version, initialize_result(Some("fake"), None));
    run.line(&compaction_summary_chunk("s1", "c1", "one"));
    run.line(&compaction_summary_chunk("s1", "c1", "two"));
    run.line(&compaction_update(
        "s1",
        "c1",
        "completed",
        Some(json!([{ "type": "text", "text": "final" }])),
        None,
    ));

    assert_eq!(run.rows(), ["Context compacted", "▸ Summary (1 line)"]);
    run.key("ctrl+o");
    let open = run.rows();
    assert_eq!(open, ["Context compacted", "▾ Summary (1 line)", "final"]);
    assert!(open.iter().all(|r| !r.contains("one")));
}

// Scenario: transcript > Compaction items > Earlier items stay
fn wire_compaction_keeps_ten_earlier_items_and_places_compaction_after_them(version: Version) {
    let mut run = Loop::new(version, initialize_result(Some("fake"), None));
    for i in 1..=10 {
        run.line(&session_update(
            "s1",
            json!({
                "sessionUpdate": "agent_message_chunk",
                "messageId": format!("m{i}"),
                "content": { "type": "text", "text": format!("msg {i}") },
            }),
        ));
    }
    run.line(&compaction_update("s1", "c1", "completed", None, None));

    let items = run.state.visible().unwrap().timeline.items();
    assert_eq!(items.len(), 11);
    let full_rows: Vec<String> = run
        .state
        .transcript_frame(80, 30)
        .rows
        .into_iter()
        .map(|r| r.plain_text())
        .collect();
    for i in 1..=10 {
        assert_eq!(full_rows[(i - 1) * 2], format!("msg {i}"));
    }
    assert_eq!(full_rows[20], "Context compacted");
}

in_both_versions!(
    wire_warning_notice_renders_bold_title_description_and_opens_no_dialog,
    wire_unknown_severity_notice_shows_info_mark_and_literal_markdown,
    wire_error_notice_during_pending_prompt_keeps_session_running,
    wire_reloading_session_after_restart_without_notice_in_replay_removes_notice,
    wire_compaction_statuses_match_compaction_table,
    wire_compaction_summary_chunks_replaced_on_completion_and_opened_with_detail,
    wire_compaction_keeps_ten_earlier_items_and_places_compaction_after_them,
);
