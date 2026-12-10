# Tasks

Each group is one code task. Each code task ends with a program that works and with `just check` green.
Each code task writes one test for each scenario of its requirements.
It cites the scenario as [spec-workflow.md](../../../../docs/spec-workflow.md) tells.

## 1. Rows that a scroll builds

- [x] 1.1 Keep the built rows of the items in view, in the transcript and in the viewer.
- [x] 1.2 Give the tests of `lott-core` a way to see which items `lott` builds.

Requirements:

- `transcript`: Rows that a scroll builds, Scroll of a long timeline

## 2. Burst of events and frame pacing

- [x] 2.1 Apply all events that wait before a frame.
- [x] 2.2 Pace the frames of the wheel steps.

Requirements:

- `terminal-integration`: Burst of events, Wheel steps in a burst, Frame pacing

## Tests

| Scenario | Test file | Test name |
| --- | --- | --- |
| `transcript` > Rows that a scroll builds > Step in a long timeline | `crates/lott-core/tests/it/transcript.rs` | `a_wheel_step_builds_only_the_items_that_come_into_view` |
| `transcript` > Rows that a scroll builds > Step inside one long item | `crates/lott-core/tests/it/transcript.rs` | `a_wheel_step_inside_one_item_builds_no_item` |
| `transcript` > Rows that a scroll builds > Half a page in the viewer | `crates/lott-core/tests/it/transcript.rs` | `a_viewer_scroll_builds_only_the_items_that_come_into_view` |
| `transcript` > Rows that a scroll builds > Chunk of an item in view | `crates/lott-core/tests/it/transcript.rs` | `a_scroll_shows_the_new_chunk_of_an_item_in_view` |
| `transcript` > Scroll of a long timeline > Sticky prompt after a burst | `crates/lott-core/tests/it/transcript.rs` | `a_burst_of_steps_keeps_the_sticky_prompt` |
| `transcript` > Scroll of a long timeline > New items after a burst | `crates/lott-core/tests/it/transcript.rs` | `new_items_after_a_burst_of_steps_show_in_the_new_row` |
| `transcript` > Scroll of a long timeline > Viewer cursor after a burst | `crates/lott-core/tests/it/transcript.rs` | `a_burst_of_steps_keeps_the_viewer_cursor_in_view` |
| `terminal-integration` > Burst of events > Wheel steps in one write | `crates/lott/tests/agent/terminal_features.rs` | `wheel_steps_in_one_write_give_few_frames` |
| `terminal-integration` > Burst of events > Click after a wheel step in one write | `crates/lott/tests/agent/terminal_features.rs` | `a_click_after_a_wheel_step_hits_the_scrolled_row` |
| `terminal-integration` > Burst of events > Key after wheel steps in one write | `crates/lott/tests/agent/terminal_features.rs` | `a_key_after_wheel_steps_in_one_write_reaches_the_draft` |
| `terminal-integration` > Wheel steps in a burst > Steps past the top | `crates/lott/tests/agent/terminal_features.rs` | `steps_past_the_top_are_not_kept` |
| `terminal-integration` > Wheel steps in a burst > Change of direction | `crates/lott/tests/agent/terminal_features.rs` | `a_change_of_direction_in_one_write_adds_each_step` |
| `terminal-integration` > Wheel steps in a burst > Steps past the end | `crates/lott/tests/agent/terminal_features.rs` | `steps_past_the_end_follow_the_end` |
| `terminal-integration` > Frame pacing > One step after a quiet time | `crates/lott/tests/agent/terminal_features.rs` | `one_step_after_a_quiet_time_draws` |
| `terminal-integration` > Frame pacing > Steps with short times between them | `crates/lott/tests/agent/terminal_features.rs` | `steps_with_short_times_give_one_frame_for_each_16_ms` |
| `terminal-integration` > Frame pacing > Steps with no pause | `crates/lott/tests/agent/terminal_features.rs` | `steps_with_no_pause_still_give_frames` |
