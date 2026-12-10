# Tasks

Each group is one code task. Each code task ends with a program that works and with `just check` green.
Each code task writes or updates one test for each scenario of its requirements.
It cites the scenario as [spec-workflow.md](../../../docs/spec-workflow.md) tells.
Each requirement of the delta specs is in one group only.
In the test tables, `(new)` marks a test that does not exist yet.
A scenario that the tables do not name keeps its present test.

## 1. Quiet detail and the run row in lott-core

The screen tests are in `lott-tui`, so this task writes most of its tests there.
Quiet detail becomes the default in this task.
So this task also sets `transcript.detail = "compact"` in each test and gallery state that expects a tool row or an Explored row.

- [ ] 1.1 Add the level `quiet` to the detail, to the setting and to `lott-host`. Make it the default. Cycle the three levels with `transcript.detail_toggle`.
- [ ] 1.2 Group the tool calls into run rows with their words, roles, status and updates.
- [ ] 1.3 Add the child rows and their detail, with the opened state, the viewer, the jumps, the search and the actions.
- [ ] 1.4 Print no run row in the screen reader mode. Update the command description.

Requirements:

- `tool-calls`: Rows of a detail level, Run row, Words of a run row, Status of a run row, Folded run row, Opened run row, Detail of a child row, Updates of a run row, Run rows in the viewer, Actions on a folded run row, Row of a tool call, Kinds, Mode switch tool call, Think tool call, Explored row, Output of a failed tool call, Tool row that waits for the user, Body of a tool row
- `transcript`: Detail of a session view, Detail toggle, Items that the user opened or folded, Space between items, Jumps in the viewer, Open and fold in the viewer, Gutter of each item
- `configuration`: Settings
- `commands`: Client commands
- `shell-commands`: Output of a command
- `session-cursors`: Fork fact of a run row
- `accessibility`: Colour is never the only signal, Wording of the screen reader mode
- `themes`: Colour roles

| Scenario | Test file | Test name |
| --- | --- | --- |
| `accessibility` > Colour is never the only signal > Signal table | `crates/lott-tui/tests/it/accessibility.rs` | `each_state_of_the_signal_table_has_its_signal_without_colour` |
| `accessibility` > Wording of the screen reader mode > Quiet detail in the screen reader mode | `crates/lott-tui/tests/it/screen_reader.rs` | `quiet_detail_in_the_screen_reader_mode` (new) |
| `commands` > Client commands > Client command table | `crates/lott-core/tests/it/commands.rs` | `the_palette_and_the_slash_list_have_each_client_command` |
| `configuration` > Settings > Settings table | `crates/lott-host/tests/it/configuration.rs` | `an_empty_file_gives_the_default_of_each_row` |
| `configuration` > Settings > Defaults of the look | `crates/lott-tui/tests/it/status_line.rs` | `an_empty_configuration_on_a_truecolor_terminal_has_the_defaults_of_the_look` |
| `session-cursors` > Fork fact of a run row > Folded run row with a cursor | `crates/lott-tui/tests/it/viewer.rs` | `folded_run_row_with_a_cursor` (new) |
| `session-cursors` > Fork fact of a run row > Child row with a cursor | `crates/lott-tui/tests/it/viewer.rs` | `child_row_with_a_cursor` (new) |
| `shell-commands` > Output of a command > Long output in full detail | `crates/lott-tui/tests/it/shell_commands.rs` | `full_detail_shows_all_the_kept_output` |
| `themes` > Colour roles > Role table | `crates/lott-core/tests/it/themes.rs` | `the_roles_are_the_rows_of_the_role_table` |
| `tool-calls` > Rows of a detail level > Level table | `crates/lott-tui/tests/it/transcript.rs` | `level_table` (new) |
| `tool-calls` > Rows of a detail level > Default rows | `crates/lott-tui/tests/it/transcript.rs` | `default_rows` (new) |
| `tool-calls` > Run row > Tool calls of more kinds | `crates/lott-tui/tests/it/transcript.rs` | `tool_calls_of_more_kinds` (new) |
| `tool-calls` > Run row > One tool call alone | `crates/lott-tui/tests/it/transcript.rs` | `one_tool_call_alone` (new) |
| `tool-calls` > Run row > Hidden thought between two tool calls | `crates/lott-tui/tests/it/transcript.rs` | `hidden_thought_between_two_tool_calls` (new) |
| `tool-calls` > Run row > Shown thought between two tool calls | `crates/lott-tui/tests/it/transcript.rs` | `shown_thought_between_two_tool_calls` (new) |
| `tool-calls` > Run row > Message between two tool calls | `crates/lott-tui/tests/it/transcript.rs` | `message_between_two_tool_calls` (new) |
| `tool-calls` > Run row > Think tool call after an edit | `crates/lott-tui/tests/it/transcript.rs` | `think_tool_call_after_an_edit` (new) |
| `tool-calls` > Run row > Think tool call with shown thoughts | `crates/lott-tui/tests/it/transcript.rs` | `think_tool_call_with_shown_thoughts` (new) |
| `tool-calls` > Run row > Hidden think tool call between two edits | `crates/lott-tui/tests/it/transcript.rs` | `hidden_think_tool_call_between_two_edits` (new) |
| `tool-calls` > Run row > One hidden think tool call | `crates/lott-tui/tests/it/transcript.rs` | `one_hidden_think_tool_call` (new) |
| `tool-calls` > Run row > Run row icon | `crates/lott-tui/tests/it/transcript.rs` | `run_row_icon` (new) |
| `tool-calls` > Words of a run row > Segment table | `crates/lott-tui/tests/it/transcript.rs` | `segment_table` (new) |
| `tool-calls` > Words of a run row > All segments | `crates/lott-tui/tests/it/transcript.rs` | `all_segments` (new) |
| `tool-calls` > Words of a run row > Only reads and searches | `crates/lott-tui/tests/it/transcript.rs` | `only_reads_and_searches` (new) |
| `tool-calls` > Words of a run row > Read in progress | `crates/lott-tui/tests/it/transcript.rs` | `read_in_progress` (new) |
| `tool-calls` > Words of a run row > Roles of the segments | `crates/lott-tui/tests/it/transcript.rs` | `roles_of_the_segments` (new) |
| `tool-calls` > Words of a run row > Words at 40 columns | `crates/lott-tui/tests/it/transcript.rs` | `words_of_a_run_row_words_at_40_columns` (new) |
| `tool-calls` > Status of a run row > Running run row | `crates/lott-tui/tests/it/transcript.rs` | `running_run_row` (new) |
| `tool-calls` > Status of a run row > Completed run row | `crates/lott-tui/tests/it/transcript.rs` | `completed_run_row` (new) |
| `tool-calls` > Status of a run row > Failed tool call and no open one | `crates/lott-tui/tests/it/transcript.rs` | `failed_tool_call_and_no_open_one` (new) |
| `tool-calls` > Status of a run row > Failed and open tool calls | `crates/lott-tui/tests/it/transcript.rs` | `failed_and_open_tool_calls` (new) |
| `tool-calls` > Folded run row > Edit and command | `crates/lott-tui/tests/it/transcript.rs` | `edit_and_command` (new) |
| `tool-calls` > Folded run row > Failed command | `crates/lott-tui/tests/it/transcript.rs` | `folded_run_row_failed_command` (new) |
| `tool-calls` > Opened run row > Open a run row | `crates/lott-tui/tests/it/transcript.rs` | `open_a_run_row` (new) |
| `tool-calls` > Opened run row > Facts of a child row | `crates/lott-tui/tests/it/transcript.rs` | `facts_of_a_child_row` (new) |
| `tool-calls` > Opened run row > Child row at the smallest screen | `crates/lott-tui/tests/it/transcript.rs` | `child_row_at_the_smallest_screen` (new) |
| `tool-calls` > Opened run row > Mode switch child row | `crates/lott-tui/tests/it/transcript.rs` | `mode_switch_child_row` (new) |
| `tool-calls` > Opened run row > Think child row | `crates/lott-tui/tests/it/transcript.rs` | `think_child_row` (new) |
| `tool-calls` > Detail of a child row > Show a child row | `crates/lott-tui/tests/it/viewer.rs` | `show_a_child_row` (new) |
| `tool-calls` > Detail of a child row > Fold a child row | `crates/lott-tui/tests/it/viewer.rs` | `fold_a_child_row` (new) |
| `tool-calls` > Updates of a run row > Command that completes | `crates/lott-tui/tests/it/transcript.rs` | `command_that_completes` (new) |
| `tool-calls` > Updates of a run row > New tool call after a run row | `crates/lott-tui/tests/it/transcript.rs` | `new_tool_call_after_a_run_row` (new) |
| `tool-calls` > Updates of a run row > New tool call in an opened run row | `crates/lott-tui/tests/it/transcript.rs` | `new_tool_call_in_an_opened_run_row` (new) |
| `tool-calls` > Run rows in the viewer > Count of the items in quiet detail | `crates/lott-tui/tests/it/viewer.rs` | `count_of_the_items_in_quiet_detail` (new) |
| `tool-calls` > Run rows in the viewer > Child row state of a folded run | `crates/lott-tui/tests/it/viewer.rs` | `child_row_state_of_a_folded_run` (new) |
| `tool-calls` > Run rows in the viewer > Search match in a folded run row | `crates/lott-tui/tests/it/viewer.rs` | `search_match_in_a_folded_run_row` (new) |
| `tool-calls` > Actions on a folded run row > Stop from a folded run row | `crates/lott-tui/tests/it/viewer.rs` | `stop_from_a_folded_run_row` (new) |
| `tool-calls` > Actions on a folded run row > Copy of a folded run row | `crates/lott-tui/tests/it/viewer.rs` | `copy_of_a_folded_run_row` (new) |
| `tool-calls` > Actions on a folded run row > Media on a folded run row | `crates/lott-tui/tests/it/viewer.rs` | `media_on_a_folded_run_row` (new) |
| `tool-calls` > Tool row that waits for the user > Waiting run row | `crates/lott-tui/tests/it/transcript.rs` | `waiting_run_row` (new) |
| `tool-calls` > Body of a tool row > Body of a child row | `crates/lott-tui/tests/it/transcript.rs` | `body_of_a_child_row` (new) |
| `transcript` > Detail of a session view > Default detail of a new view | `crates/lott-tui/tests/it/transcript.rs` | `default_detail_of_a_new_view` (new) |
| `transcript` > Detail of a session view > Quiet detail folds a thought | `crates/lott-tui/tests/it/transcript.rs` | `quiet_detail_folds_a_thought` (new) |
| `transcript` > Detail toggle > Other session keeps its detail | `crates/lott-core/tests/it/transcript.rs` | `toggling_detail_in_session_a_leaves_session_b_compact` |
| `transcript` > Detail toggle > Cycle of the three levels | `crates/lott-tui/tests/it/transcript.rs` | `cycle_of_the_three_levels` (new) |
| `transcript` > Items that the user opened or folded > Detail toggle clears the state | `crates/lott-tui/tests/it/viewer.rs` | `the_detail_toggle_clears_the_opened_state` |
| `transcript` > Items that the user opened or folded > Opened run row stays open | `crates/lott-tui/tests/it/viewer.rs` | `opened_run_row_stays_open` (new) |
| `transcript` > Items that the user opened or folded > Detail toggle folds a run row | `crates/lott-tui/tests/it/viewer.rs` | `detail_toggle_folds_a_run_row` (new) |
| `transcript` > Space between items > Run row between messages | `crates/lott-tui/tests/it/transcript.rs` | `run_row_between_messages` (new) |
| `transcript` > Space between items > Child rows touch | `crates/lott-tui/tests/it/transcript.rs` | `child_rows_touch` (new) |
| `transcript` > Jumps in the viewer > Next run row | `crates/lott-tui/tests/it/viewer.rs` | `next_run_row` (new) |
| `transcript` > Jumps in the viewer > Next child row of a run | `crates/lott-tui/tests/it/viewer.rs` | `next_child_row_of_a_run` (new) |
| `transcript` > Open and fold in the viewer > Open all in quiet detail | `crates/lott-tui/tests/it/viewer.rs` | `open_all_in_quiet_detail` (new) |
| `transcript` > Gutter of each item > Gutter table | `crates/lott-core/tests/it/transcript.rs` | `the_first_row_of_each_item_has_the_icon_of_its_row_with_the_role_of_its_row` |
| `transcript` > Gutter of each item > Gutter of a child row | `crates/lott-tui/tests/it/transcript.rs` | `gutter_of_a_child_row` (new) |

## 2. Mouse, gallery and archive in lott-tui

- [ ] 2.1 Open and fold a run row and a child row with a mouse click.
- [ ] 2.2 Add the scenes of the quiet look to the gallery.
- [ ] 2.3 Archive the change, as [spec-workflow.md](../../../docs/spec-workflow.md#archive-the-change) tells.

Requirements:

- `terminal-integration`: Mouse click
- `gallery`: Base settings, Scenes of the quiet look

| Scenario | Test file | Test name |
| --- | --- | --- |
| `gallery` > Scenes of the quiet look > Scene table of the quiet look | `crates/lott-tui/tests/it/gallery.rs` | `scene_table_of_the_quiet_look` (new) |
| `gallery` > Base settings > Detail of a scene | `crates/lott-tui/tests/it/gallery.rs` | `detail_of_a_scene` (new) |
| `terminal-integration` > Mouse click > Click table | `crates/lott/tests/agent/terminal_features.rs` | `the_click_table_has_its_effects` |
| `terminal-integration` > Mouse click > Click on a run row | `crates/lott/tests/agent/terminal_features.rs` | `click_on_a_run_row` (new) |
