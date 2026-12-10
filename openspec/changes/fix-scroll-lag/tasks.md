# Tasks

Each group is one code task. Each code task ends with a program that works and with `just check` green.
Each code task writes one test for each scenario of its requirements.
It cites the scenario as [spec-workflow.md](../../../docs/spec-workflow.md) tells.
In the test table, `(new)` marks a test that does not exist yet.

## 1. Rows that a scroll builds

- [ ] 1.1 Keep the built rows of the items in view, in the transcript and in the viewer.
- [ ] 1.2 Give the tests of `lott-core` a way to see which items `lott` builds.

Requirements:

- `transcript`: Rows that a scroll builds, Scroll of a long timeline

## 2. Burst of events and frame pacing

- [ ] 2.1 Apply all events that wait before a frame.
- [ ] 2.2 Pace the frames of the wheel steps.

Requirements:

- `terminal-integration`: Burst of events, Wheel steps in a burst, Frame pacing

## Tests

| Scenario | Test file | Test name |
| --- | --- | --- |
| `transcript` > Rows that a scroll builds > Step in a long timeline | `crates/lott-core/tests/it/transcript.rs` | `a_wheel_step_builds_only_the_items_that_come_into_view` (new) |
| `transcript` > Rows that a scroll builds > Step inside one long item | `crates/lott-core/tests/it/transcript.rs` | `a_wheel_step_inside_one_item_builds_no_item` (new) |
| `transcript` > Rows that a scroll builds > Half a page in the viewer | `crates/lott-core/tests/it/transcript.rs` | `a_viewer_scroll_builds_only_the_items_that_come_into_view` (new) |
| `transcript` > Rows that a scroll builds > Chunk of an item in view | `crates/lott-core/tests/it/transcript.rs` | `a_scroll_shows_the_new_chunk_of_an_item_in_view` (new) |
| `transcript` > Scroll of a long timeline > Sticky prompt after a burst | `crates/lott-core/tests/it/transcript.rs` | `a_burst_of_steps_keeps_the_sticky_prompt` (new) |
| `transcript` > Scroll of a long timeline > New items after a burst | `crates/lott-tui/tests/it/terminal_integration.rs` | `new_items_after_a_burst_of_steps_show_in_the_new_row` (new) |
| `transcript` > Scroll of a long timeline > Viewer cursor after a burst | `crates/lott-tui/tests/it/terminal_integration.rs` | `a_burst_of_steps_keeps_the_viewer_cursor_in_view` (new) |
| `terminal-integration` > Burst of events > Wheel steps in one write | `crates/lott-tui/tests/it/terminal_integration.rs` | `wheel_steps_in_one_write_give_few_frames` (new) |
| `terminal-integration` > Burst of events > Click after a wheel step in one write | `crates/lott-tui/tests/it/terminal_integration.rs` | `a_click_after_a_wheel_step_hits_the_scrolled_row` (new) |
| `terminal-integration` > Burst of events > Key after wheel steps in one write | `crates/lott-tui/tests/it/terminal_integration.rs` | `a_key_after_wheel_steps_in_one_write_reaches_the_draft` (new) |
| `terminal-integration` > Wheel steps in a burst > Steps past the top | `crates/lott-tui/tests/it/terminal_integration.rs` | `steps_past_the_top_are_not_kept` (new) |
| `terminal-integration` > Wheel steps in a burst > Change of direction | `crates/lott-tui/tests/it/terminal_integration.rs` | `a_change_of_direction_in_one_write_adds_each_step` (new) |
| `terminal-integration` > Wheel steps in a burst > Steps past the end | `crates/lott-tui/tests/it/terminal_integration.rs` | `steps_past_the_end_follow_the_end` (new) |
| `terminal-integration` > Frame pacing > One step after a quiet time | `crates/lott-tui/tests/it/terminal_integration.rs` | `one_step_after_a_quiet_time_draws` (new) |
| `terminal-integration` > Frame pacing > Steps with short times between them | `crates/lott-tui/tests/it/terminal_integration.rs` | `steps_with_short_times_give_one_frame_for_each_16_ms` (new) |
| `terminal-integration` > Frame pacing > Steps with no pause | `crates/lott-tui/tests/it/terminal_integration.rs` | `steps_with_no_pause_still_give_frames` (new) |
