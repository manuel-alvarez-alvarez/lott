//! State tests of the `plans` capability: the plans of a session, the plan
//! row of the live area, the plan view and the keys.

use std::path::PathBuf;
use std::time::SystemTime;

use lott_core::model::{
    ContentBlock, EntryStatus, MessageKind, Plan, PlanEntry, Priority, ReportedState, SessionEvent,
    SessionUpdate, StateReport, SubagentUpdate,
};
use lott_core::shell::Overlay;
use lott_core::{AgentEvent, Event, Key, Settings, State};

fn session_event(event: SessionEvent) -> Event {
    Event::Agent(AgentEvent::Session(event))
}

fn opened(id: &str) -> Event {
    session_event(SessionEvent::Opened {
        id: id.into(),
        cwd: PathBuf::from("/work"),
        additional_directories: Vec::new(),
    })
}

fn update(id: &str, update: SessionUpdate) -> Event {
    session_event(SessionEvent::Update {
        session: id.into(),
        time: Some(SystemTime::UNIX_EPOCH),
        update,
    })
}

fn replayed(id: &str, update: SessionUpdate) -> Event {
    session_event(SessionEvent::Update {
        session: id.into(),
        time: None,
        update,
    })
}

fn reported(id: &str, state: ReportedState) -> Event {
    update(
        id,
        SessionUpdate::State(StateReport {
            state,
            stop_reason: None,
            background: None,
        }),
    )
}

fn running(id: &str) -> Event {
    reported(id, ReportedState::Running)
}

fn idle(id: &str) -> Event {
    reported(id, ReportedState::Idle)
}

fn state() -> State {
    let mut state = State::new(Settings::default(), Vec::new());
    state.set_directory(PathBuf::from("/work"));
    state.update(opened("s1"));
    state
}

fn status(name: &str) -> EntryStatus {
    match name {
        "pending" => EntryStatus::Pending,
        "in_progress" => EntryStatus::InProgress,
        "completed" => EntryStatus::Completed,
        "cancelled" => EntryStatus::Cancelled,
        other => EntryStatus::Unknown(other.to_owned()),
    }
}

fn priority(name: &str) -> Priority {
    match name {
        "high" => Priority::High,
        "medium" => Priority::Medium,
        "low" => Priority::Low,
        other => Priority::Unknown(other.to_owned()),
    }
}

fn entry(content: &str, state: &str) -> PlanEntry {
    PlanEntry {
        content: content.to_owned(),
        priority: Priority::Medium,
        status: status(state),
    }
}

fn entry_with(content: &str, state: &str, prio: &str) -> PlanEntry {
    PlanEntry {
        priority: priority(prio),
        ..entry(content, state)
    }
}

fn items(entries: &[(&str, &str)]) -> Plan {
    Plan::Items(entries.iter().map(|(c, s)| entry(c, s)).collect())
}

fn markdown(content: &str, path: Option<&str>) -> Plan {
    Plan::Markdown {
        content: content.to_owned(),
        path: path.map(PathBuf::from),
    }
}

fn plan(session: &str, id: &str, plan: Plan) -> Event {
    update(
        session,
        SessionUpdate::Plan {
            id: id.into(),
            plan,
        },
    )
}

fn legacy(entries: &[(&str, &str)]) -> Event {
    plan("s1", "default", items(entries))
}

fn removed(id: &str) -> Event {
    update("s1", SessionUpdate::PlanRemoved { id: id.into() })
}

fn key(name: &str) -> Event {
    Event::Key(Key::parse(name).expect("a key name"))
}

fn typed(state: &mut State, text: &str) {
    for c in text.chars() {
        let name = if c == ' ' {
            "space".to_owned()
        } else {
            c.to_string()
        };
        state.update(key(&name));
    }
}

/// The text of the plan rows of the live area, 100 columns wide.
fn live(state: &State) -> Vec<String> {
    live_at(state, 100)
}

fn live_at(state: &State, width: u16) -> Vec<String> {
    state
        .plan_rows(width)
        .iter()
        .map(|row| row.plain_text())
        .collect()
}

/// The text of the plan view, 100 columns wide.
fn view(state: &State) -> Vec<String> {
    view_at(state, 100)
}

fn view_at(state: &State, width: u16) -> Vec<String> {
    let view = state.plan_view(width, 40);
    match view.message {
        Some(message) => vec![message.to_owned()],
        None => view.rows.iter().map(|row| row.plain_text()).collect(),
    }
}

fn open_view(state: &mut State) {
    typed(state, "/plan");
    state.update(key("enter"));
}

fn footer(state: &State) -> String {
    state.footer_message().unwrap_or_default().to_owned()
}

fn child_announced(state: &mut State) {
    state.update(update(
        "s1",
        SessionUpdate::Subagent(Box::new(SubagentUpdate {
            session: "c1".into(),
            ..SubagentUpdate::default()
        })),
    ));
}

// Scenario: plans > Plans of a session > Legacy plan and a plan with an ID
#[test]
fn a_legacy_plan_and_a_plan_with_an_id_make_two_plans() {
    let mut state = state();
    state.update(legacy(&[("a", "pending"), ("b", "pending")]));
    state.update(plan("s1", "p2", items(&[("c", "pending")])));
    assert_eq!(state.visible().unwrap().plans.len(), 2);
}

// Scenario: plans > Plans of a session > Legacy plan two times
#[test]
fn a_legacy_plan_two_times_makes_one_plan() {
    let mut state = state();
    state.update(legacy(&[("a", "pending"), ("b", "pending")]));
    state.update(legacy(&[
        ("a", "pending"),
        ("b", "pending"),
        ("c", "pending"),
    ]));
    let session = state.visible().unwrap();
    assert_eq!(session.plans.len(), 1);
    assert!(matches!(&session.plans[0].1, Plan::Items(e) if e.len() == 3));
}

// Scenario: plans > An update replaces the plan > Update with fewer entries
#[test]
fn an_update_with_fewer_entries_drops_the_other_entries() {
    let mut state = state();
    state.update(legacy(&[
        ("alpha", "pending"),
        ("beta", "pending"),
        ("gamma", "pending"),
    ]));
    state.update(legacy(&[("beta", "pending")]));
    let text = view(&state).join("\n");
    assert!(text.contains("□ beta"));
    assert!(!text.contains("alpha") && !text.contains("gamma"));
}

// Scenario: plans > An update replaces the plan > Kind changes
#[test]
fn a_plan_of_another_kind_replaces_the_items_plan() {
    let mut state = state();
    state.update(plan("s1", "p1", items(&[("a", "pending")])));
    state.update(plan("s1", "p1", markdown("# Steps", None)));
    assert_eq!(view(&state), ["Plan", "Steps"]);
}

// Scenario: plans > An update replaces the plan > Other plan stays
#[test]
fn an_update_leaves_the_other_plan() {
    let mut state = state();
    state.update(plan("s1", "p1", items(&[("a", "pending")])));
    state.update(plan("s1", "p2", items(&[("b", "completed")])));
    let before = view(&state);
    state.update(plan("s1", "p1", items(&[("a", "completed")])));
    let after = view(&state);
    assert_eq!(&after[3..], &before[3..]);
    assert_eq!(after[1], "✓ a");
}

// Scenario: plans > Plan removed > Remove a plan
#[test]
fn a_removed_plan_leaves_the_row_and_the_view() {
    let mut state = state();
    state.update(plan("s1", "p1", items(&[("a", "pending")])));
    state.update(removed("p1"));
    assert!(live(&state).is_empty());
    open_view(&mut state);
    assert_eq!(footer(&state), "The agent sent no plan");
}

// Scenario: plans > Plan removed > Unknown ID
#[test]
fn the_removal_of_an_unknown_plan_changes_nothing() {
    let mut state = state();
    state.update(plan("s1", "p1", items(&[("a", "pending")])));
    let before = live(&state);
    state.update(removed("zz"));
    assert_eq!(live(&state), before);
    assert_eq!(before, ["Plan 0/1 ▸ a"]);
}

// Scenario: plans > Plans that do not show > Plan with no entries
#[test]
fn a_plan_with_no_entries_does_not_show() {
    let mut state = state();
    state.update(legacy(&[]));
    assert!(live(&state).is_empty());
    open_view(&mut state);
    assert_eq!(footer(&state), "The agent sent no plan");
    assert_eq!(state.views().overlay(), None);
}

// Scenario: plans > Plans that do not show > Unknown kind
#[test]
fn a_plan_of_an_unknown_kind_shows_one_line_in_the_view() {
    let mut state = state();
    state.update(plan(
        "s1",
        "p1",
        Plan::Unknown {
            type_name: "kanban".into(),
        },
    ));
    open_view(&mut state);
    assert_eq!(view(&state), ["Plan of type kanban is not shown"]);
    assert!(live(&state).is_empty());
}

// Scenario: plans > A plan is not a timeline item > Plan update during a turn
#[test]
fn a_plan_update_adds_no_timeline_item() {
    let mut state = state();
    state.update(running("s1"));
    for text in ["one", "two", "three"] {
        state.update(update(
            "s1",
            SessionUpdate::MessageChunk {
                kind: MessageKind::Agent,
                id: Some(text.into()),
                block: ContentBlock::Text(text.into()),
            },
        ));
    }
    let before = state.visible().unwrap().timeline.items().len();
    assert_eq!(before, 3);
    state.update(legacy(&[
        ("a", "pending"),
        ("b", "pending"),
        ("c", "pending"),
        ("d", "pending"),
    ]));
    assert_eq!(state.visible().unwrap().timeline.items().len(), 3);
}

// Scenario: plans > Plan row of an items plan > Entry in progress
#[test]
fn the_row_names_the_entry_in_progress() {
    let mut state = state();
    state.update(legacy(&[
        ("Read the code", "completed"),
        ("Find the bug", "completed"),
        ("Run the tests", "in_progress"),
        ("Write the fix", "pending"),
    ]));
    assert_eq!(live(&state), ["Plan 2/4 ▸ Run the tests"]);
}

// Scenario: plans > Plan row of an items plan > No entry in progress
#[test]
fn the_row_names_the_first_pending_entry() {
    let mut state = state();
    state.update(legacy(&[
        ("Read the code", "completed"),
        ("Write docs", "pending"),
        ("Ship", "pending"),
    ]));
    assert_eq!(live(&state), ["Plan 1/3 ▸ Write docs"]);
}

// Scenario: plans > Plan row of an items plan > All entries completed during a turn
#[test]
fn a_plan_that_is_done_during_a_turn_shows_the_count_only() {
    let mut state = state();
    state.update(running("s1"));
    state.update(legacy(&[
        ("a", "completed"),
        ("b", "completed"),
        ("c", "completed"),
    ]));
    assert_eq!(live(&state), ["Plan 3/3"]);
}

// Scenario: plans > Plan row of an items plan > Cancelled entry
#[test]
fn a_cancelled_entry_is_not_in_the_total() {
    let mut state = state();
    state.update(legacy(&[
        ("a", "completed"),
        ("b", "cancelled"),
        ("c", "pending"),
    ]));
    assert_eq!(live(&state), ["Plan 1/2 ▸ c"]);
}

// Scenario: plans > Plan row of a Markdown plan > Heading as the first line
#[test]
fn the_row_of_a_markdown_plan_is_its_first_line_without_marks() {
    let mut state = state();
    state.update(running("s1"));
    state.update(plan(
        "s1",
        "p1",
        markdown("\n## Fix the port race\nmore", None),
    ));
    assert_eq!(live(&state), ["Plan: Fix the port race"]);
}

// Scenario: plans > Plan row of a Markdown plan > Empty content
#[test]
fn a_markdown_plan_with_no_content_shows_plan() {
    let mut state = state();
    state.update(running("s1"));
    state.update(plan("s1", "p1", markdown("", None)));
    assert_eq!(live(&state), ["Plan"]);
}

// Scenario: plans > More than one plan > Three plans
#[test]
fn the_row_counts_the_other_plans() {
    let mut state = state();
    state.update(plan("s1", "p1", items(&[("a", "pending")])));
    state.update(plan("s1", "p2", items(&[("b", "pending")])));
    state.update(plan(
        "s1",
        "p3",
        items(&[("Done", "completed"), ("Ship", "pending")]),
    ));
    assert_eq!(live(&state), ["Plan 1/2 ▸ Ship (+2 plans)"]);
    state.update(removed("p2"));
    assert_eq!(live(&state), ["Plan 1/2 ▸ Ship (+1 plan)"]);
}

// Scenario: plans > More than one plan > Newest plan removed
#[test]
fn the_row_goes_back_to_the_plan_that_changed_before() {
    let mut state = state();
    state.update(plan("s1", "p1", items(&[("one", "pending")])));
    state.update(plan("s1", "p2", items(&[("two", "pending")])));
    assert_eq!(live(&state), ["Plan 0/1 ▸ two (+1 plan)"]);
    state.update(removed("p2"));
    assert_eq!(live(&state), ["Plan 0/1 ▸ one"]);
}

// Scenario: plans > Entry priority > High priority
#[test]
fn a_high_priority_entry_shows_a_mark_in_the_row() {
    let mut state = state();
    state.update(plan(
        "s1",
        "p1",
        Plan::Items(vec![
            entry_with("Fix the build", "pending", "high"),
            entry("Other", "pending"),
        ]),
    ));
    assert_eq!(live(&state), ["Plan 0/2 ▸ ! Fix the build"]);
}

// Scenario: plans > Entry priority > Low and unknown priority
#[test]
fn a_low_priority_shows_its_mark_and_an_unknown_priority_shows_none() {
    let mut state = state();
    state.update(plan(
        "s1",
        "p1",
        Plan::Items(vec![
            entry_with("a", "pending", "low"),
            entry_with("b", "pending", "urgent"),
        ]),
    ));
    state.update(key("ctrl+t"));
    assert_eq!(live(&state), ["Plan 0/2", "□ ↓ a", "□ b"]);
}

fn four_entries() -> Event {
    legacy(&[
        ("Read the code", "completed"),
        ("Find the bug", "completed"),
        ("Run the tests", "in_progress"),
        ("Write the fix", "pending"),
    ])
}

// Scenario: plans > Plan toggle > Open a plan of four entries
#[test]
fn ctrl_t_opens_the_plan_with_its_entries() {
    let mut state = state();
    state.update(four_entries());
    assert_eq!(live(&state), ["Plan 2/4 ▸ Run the tests"]);
    state.update(key("ctrl+t"));
    assert_eq!(
        live(&state),
        [
            "Plan 2/4",
            "✓ Read the code",
            "✓ Find the bug",
            "▸ Run the tests",
            "□ Write the fix",
        ]
    );
}

// Scenario: plans > Plan toggle > Fold the plan again
#[test]
fn ctrl_t_again_folds_the_plan() {
    let mut state = state();
    state.update(four_entries());
    state.update(key("ctrl+t"));
    state.update(key("ctrl+t"));
    assert_eq!(live(&state), ["Plan 2/4 ▸ Run the tests"]);
}

// Scenario: plans > Plan toggle > Other session view
#[test]
fn the_open_form_belongs_to_the_session_view() {
    let mut state = state();
    state.update(Event::Agent(AgentEvent::Connected {
        name: "Fake Agent".into(),
    }));
    state.update(four_entries());
    state.update(key("ctrl+t"));
    assert_eq!(live(&state).len(), 5);
    // Session B becomes visible.
    state.update(Event::Run(
        lott_core::action::action("session.new").unwrap(),
    ));
    state.update(session_event(SessionEvent::Started {
        local: lott_core::model::LocalId(1),
        id: "s2".into(),
        cwd: PathBuf::from("/work"),
        additional_directories: Vec::new(),
        config_options: Vec::new(),
    }));
    state.update(plan(
        "s2",
        "default",
        items(&[("x", "pending"), ("y", "pending")]),
    ));
    assert_eq!(state.visible().unwrap().id, "s2".into());
    assert_eq!(live(&state), ["Plan 0/2 ▸ x"]);
}

fn ten_entries(first: usize) -> Event {
    let entries: Vec<PlanEntry> = (1..=10)
        .map(|n| {
            let state = match n.cmp(&first) {
                std::cmp::Ordering::Less => "completed",
                std::cmp::Ordering::Equal => "in_progress",
                std::cmp::Ordering::Greater => "pending",
            };
            entry(&format!("e{n}"), state)
        })
        .collect();
    plan("s1", "default", Plan::Items(entries))
}

fn window(first: usize) -> Vec<String> {
    let mut state = state();
    state.update(ten_entries(first));
    state.update(key("ctrl+t"));
    live(&state)[1..]
        .iter()
        .map(|row| row[4..].to_owned())
        .collect()
}

// Scenario: plans > Open plan with many entries > Entry in the middle
#[test]
fn the_window_starts_one_entry_before_the_focus() {
    assert_eq!(window(6), ["e5", "e6", "e7", "e8", "e9"]);
}

// Scenario: plans > Open plan with many entries > Entry at the end
#[test]
fn the_window_moves_back_at_the_end() {
    assert_eq!(window(10), ["e6", "e7", "e8", "e9", "e10"]);
}

// Scenario: plans > Open plan with many entries > Entry at the start
#[test]
fn the_window_starts_at_the_first_entry() {
    assert_eq!(window(1), ["e1", "e2", "e3", "e4", "e5"]);
}

// Scenario: plans > Open form of a Markdown plan > Long Markdown plan
#[test]
fn a_long_markdown_plan_shows_four_rows_and_a_count() {
    let mut state = state();
    state.update(running("s1"));
    let content: Vec<String> = (1..=20).map(|n| format!("- item {n}")).collect();
    state.update(plan("s1", "p1", markdown(&content.join("\n"), None)));
    state.update(key("ctrl+t"));
    let rows = live(&state);
    assert_eq!(rows.len(), 6);
    assert_eq!(rows[0], "Plan");
    for (row, n) in rows[1..5].iter().zip(1..) {
        assert!(row.contains(&format!("item {n}")), "{row}");
    }
    assert!(!rows.join("\n").contains("item 5"));
    assert_eq!(rows[5], "… +16 lines");
}

// Scenario: plans > Plan toggle with no plan row > No plan
#[test]
fn ctrl_t_with_no_plan_says_so() {
    let mut state = state();
    state.update(key("ctrl+t"));
    assert_eq!(footer(&state), "The agent sent no plan");
}

// Scenario: plans > Plan toggle with no plan row > Plan that is done
#[test]
fn ctrl_t_with_a_plan_that_is_done_points_to_the_view() {
    let mut state = state();
    state.update(legacy(&[("a", "completed")]));
    assert!(live(&state).is_empty());
    state.update(key("ctrl+t"));
    assert_eq!(footer(&state), "The plan view shows the plan");
}

// Scenario: plans > Plan row goes away > Plan done at the end of the turn
#[test]
fn a_plan_that_is_done_leaves_the_row_at_the_end_of_the_turn() {
    let mut state = state();
    state.update(running("s1"));
    state.update(legacy(&[("a", "completed"), ("b", "completed")]));
    assert_eq!(live(&state), ["Plan 2/2"]);
    state.update(idle("s1"));
    assert!(live(&state).is_empty());
    open_view(&mut state);
    assert_eq!(view(&state), ["Plan · 2/2 done", "✓ a", "✓ b"]);
}

// Scenario: plans > Plan row goes away > Plan with work left
#[test]
fn a_plan_with_a_pending_entry_keeps_its_row_at_the_end_of_the_turn() {
    let mut state = state();
    state.update(running("s1"));
    state.update(legacy(&[("a", "completed"), ("b", "pending")]));
    state.update(idle("s1"));
    assert_eq!(live(&state), ["Plan 1/2 ▸ b"]);
}

// Scenario: plans > Plan row goes away > Next turn with no plan update
#[test]
fn the_row_stays_away_in_the_next_turn() {
    let mut state = state();
    state.update(running("s1"));
    state.update(legacy(&[("a", "completed")]));
    state.update(idle("s1"));
    state.update(running("s1"));
    assert!(live(&state).is_empty());
}

// Scenario: plans > Plan row goes away > New plan update
#[test]
fn a_plan_update_brings_the_row_back() {
    let mut state = state();
    state.update(running("s1"));
    state.update(legacy(&[("a", "completed")]));
    state.update(idle("s1"));
    state.update(running("s1"));
    state.update(legacy(&[("a", "completed"), ("Next step", "pending")]));
    assert_eq!(live(&state), ["Plan 1/2 ▸ Next step"]);
}

// Scenario: plans > Plan view > Items plan in the plan view
#[test]
fn slash_plan_opens_the_view_and_sends_no_prompt() {
    let mut state = state();
    state.update(legacy(&[
        ("Read the code", "completed"),
        ("Write the fix", "pending"),
    ]));
    state.take_commands();
    open_view(&mut state);
    assert_eq!(state.views().overlay(), Some(Overlay::PlanView));
    assert_eq!(
        view(&state),
        ["Plan · 1/2 done", "✓ Read the code", "□ Write the fix"]
    );
    assert!(state.take_commands().is_empty());
}

// Scenario: plans > Plan view > Markdown plan in the plan view
#[test]
fn a_markdown_plan_shows_as_markdown_in_the_view() {
    let mut state = state();
    state.update(plan("s1", "p1", markdown("# Steps\n1. Find the bug", None)));
    state.update(Event::Run(lott_core::action::action("plan.view").unwrap()));
    let rows = state.plan_view(100, 40).rows;
    let text: Vec<String> = rows.iter().map(|r| r.plain_text()).collect();
    assert_eq!(text[0], "Plan");
    assert_eq!(text[1], "Steps");
    assert!(rows[1].spans.iter().all(|span| span.style.bold));
    assert_eq!(text[2], "1. Find the bug");
}

// Scenario: plans > Plan view > Long entry
#[test]
fn a_long_entry_wraps_in_the_view() {
    let mut state = state();
    let long = format!("{} end", "word ".repeat(19));
    state.update(legacy(&[(long.as_str(), "pending")]));
    let rows = view_at(&state, 40);
    assert!(rows.len() >= 4, "{rows:?}");
    assert!(rows.iter().all(|row| !row.contains('…')));
}

// Scenario: plans > Path of a Markdown plan > Plan with a path
#[test]
fn a_path_in_the_session_directory_shows_relative() {
    let mut state = state();
    state.update(plan(
        "s1",
        "p1",
        markdown("# Fix", Some("/work/.plans/fix.md")),
    ));
    assert_eq!(view(&state), ["Plan", ".plans/fix.md", "Fix"]);
}

// Scenario: plans > Path of a Markdown plan > Plan with a path that does not exist
#[test]
fn a_path_that_does_not_exist_shows_as_it_is() {
    let mut state = state();
    state.update(plan(
        "s1",
        "p1",
        markdown("# Fix", Some("/no/such/file.md")),
    ));
    assert_eq!(view(&state), ["Plan", "/no/such/file.md", "Fix"]);
}

// Scenario: plans > Keys of the plan view > Close the plan view
#[test]
fn q_closes_the_plan_view() {
    let mut state = state();
    state.update(legacy(&[("a", "pending")]));
    open_view(&mut state);
    state.update(key("q"));
    assert_eq!(state.views().overlay(), None);
}

// Scenario: plans > Keys of the plan view > Key with no effect
#[test]
fn another_viewer_key_does_nothing_in_the_plan_view() {
    let mut state = state();
    state.update(legacy(&[("a", "pending")]));
    open_view(&mut state);
    state.take_commands();
    let before = view(&state);
    state.update(key("x"));
    assert_eq!(state.views().overlay(), Some(Overlay::PlanView));
    assert_eq!(view(&state), before);
    assert!(state.take_commands().is_empty());
}

// Scenario: plans > Copy a plan > Copy an items plan
#[test]
fn y_copies_an_items_plan_as_a_task_list() {
    let mut state = state();
    state.update(legacy(&[
        ("a", "completed"),
        ("b", "in_progress"),
        ("c", "pending"),
    ]));
    open_view(&mut state);
    state.update(key("y"));
    let copy = state.take_copy().expect("a copy request");
    assert_eq!(copy.text, "- [x] a\n- [ ] b (in progress)\n- [ ] c");
    assert!(copy.label.starts_with("Copied 3 lines"));
}

// Scenario: plans > Copy a plan > Copy a Markdown plan
#[test]
fn y_copies_the_content_of_a_markdown_plan() {
    let mut state = state();
    state.update(plan("s1", "p1", markdown("# Fix", None)));
    open_view(&mut state);
    state.update(key("y"));
    let copy = state.take_copy().expect("a copy request");
    assert_eq!(copy.text, "# Fix");
    assert!(copy.label.starts_with("Copied 1 line"));
    assert!(!copy.label.starts_with("Copied 1 lines"));
}

// Scenario: plans > Plan view with no plan > Agent sent no plan
#[test]
fn slash_plan_with_no_plan_opens_no_overlay() {
    let mut state = state();
    open_view(&mut state);
    assert_eq!(state.views().overlay(), None);
    assert_eq!(footer(&state), "The agent sent no plan");
}

// Scenario: plans > Plan view with no plan > Plan removed while the view is open
#[test]
fn the_view_shows_a_message_when_its_last_plan_goes() {
    let mut state = state();
    state.update(plan("s1", "p1", items(&[("a", "pending")])));
    open_view(&mut state);
    state.update(removed("p1"));
    assert_eq!(state.views().overlay(), Some(Overlay::PlanView));
    assert_eq!(view(&state), ["The agent sent no plan"]);
}

// Scenario: plans > Plan view follows the updates > Entry completes while the view is open
#[test]
fn the_view_changes_at_once_when_an_entry_completes() {
    let mut state = state();
    state.update(legacy(&[("Write the fix", "pending")]));
    open_view(&mut state);
    assert_eq!(view(&state)[1], "□ Write the fix");
    state.update(legacy(&[("Write the fix", "completed")]));
    assert_eq!(view(&state)[1], "✓ Write the fix");
}

// The item cursor stays on its plan, and goes to the plan before it when that plan goes.
#[test]
fn the_cursor_stays_on_its_plan_and_moves_back_when_it_goes() {
    let mut state = state();
    for id in ["p1", "p2", "p3"] {
        state.update(plan("s1", id, items(&[(id, "pending")])));
    }
    open_view(&mut state);
    state.update(key("j"));
    state.update(key("j"));
    state.update(plan("s1", "p1", items(&[("p1", "completed")])));
    state.update(key("y"));
    assert_eq!(state.take_copy().unwrap().text, "- [ ] p3");
    state.update(removed("p3"));
    state.update(key("y"));
    assert_eq!(state.take_copy().unwrap().text, "- [ ] p2");
}

// Scenario: plans > Plans from a replay > Two plan updates in a replay
#[test]
fn a_replay_leaves_the_last_state_of_the_plan() {
    let mut state = state();
    state.update(replayed(
        "s1",
        SessionUpdate::Plan {
            id: "default".into(),
            plan: items(&[("first", "pending"), ("second", "pending")]),
        },
    ));
    state.update(replayed(
        "s1",
        SessionUpdate::Plan {
            id: "default".into(),
            plan: items(&[("first", "completed"), ("second", "pending")]),
        },
    ));
    assert_eq!(live(&state), ["Plan 1/2 ▸ second"]);
}

// Scenario: plans > Plans of a child session > Plan from a subagent
#[test]
fn a_plan_of_a_child_stays_out_of_the_parent() {
    let mut state = state();
    child_announced(&mut state);
    state.update(plan(
        "c1",
        "default",
        items(&[("a", "pending"), ("b", "pending")]),
    ));
    assert!(live(&state).is_empty());
    open_view(&mut state);
    assert_eq!(footer(&state), "The agent sent no plan");
}

// Scenario: plans > Plans of a child session > Child view
#[test]
fn the_plan_of_a_child_shows_in_the_view_of_the_child() {
    let mut state = state();
    child_announced(&mut state);
    state.update(plan(
        "c1",
        "default",
        items(&[("a", "pending"), ("b", "pending")]),
    ));
    state.set_child_view(Some("c1".into()));
    assert_eq!(live(&state), ["Plan 0/2 ▸ a"]);
}

// A plan that is done stays away when another plan updates in an idle session.
#[test]
fn an_update_of_another_plan_leaves_a_done_plan_away() {
    let mut state = state();
    state.update(running("s1"));
    state.update(plan("s1", "p1", items(&[("a", "completed")])));
    state.update(idle("s1"));
    assert!(live(&state).is_empty());
    state.update(plan("s1", "p2", items(&[("Next step", "pending")])));
    assert_eq!(live(&state), ["Plan 0/1 ▸ Next step"]);
}
