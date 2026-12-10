# Tasks

Each group is one code task. Each code task ends with a program that works and with `just check` green.
Each code task writes or updates one test for each scenario of its requirements.
It cites the scenario as [spec-workflow.md](../../../../docs/spec-workflow.md) tells.
Each requirement of the delta specs is in one group only.
In the test tables, `(new)` marks a test that does not exist yet.
A scenario that the tables do not name keeps its present test.

## 1. Quiet detail and the run row in lott-core

The screen tests are in `lott-tui`, so this task writes most of its tests there.
Quiet detail becomes the default in this task.
So this task also sets `transcript.detail = "compact"` in each test and gallery state that expects a tool row or an Explored row.

- [x] 1.1 Add the level `quiet` to the detail, to the setting and to `lott-host`. Make it the default. Cycle the three levels with `transcript.detail_toggle`.
- [x] 1.2 Group the tool calls into run rows with their words, roles, status and updates.
- [x] 1.3 Add the child rows and their detail, with the opened state, the viewer, the jumps, the search and the actions.
- [x] 1.4 Print no run row in the screen reader mode. Update the command description.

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
| `accessibility` > Wording of the screen reader mode > Quiet detail in the screen reader mode | `crates/lott-tui/tests/it/screen_reader.rs` | `quiet_detail_in_the_screen_reader_mode` |
| `commands` > Client commands > Client command table | `crates/lott-core/tests/it/commands.rs` | `the_palette_and_the_slash_list_have_each_client_command` |
| `configuration` > Settings > Settings table | `crates/lott-host/tests/it/configuration.rs` | `an_empty_file_gives_the_default_of_each_row` |
| `configuration` > Settings > Settings table | `crates/lott-host/tests/it/configuration.rs` | `transcript_detail_reads_quiet_compact_and_full` |
| `configuration` > Settings > Defaults of the look | `crates/lott-tui/tests/it/status_line.rs` | `an_empty_configuration_on_a_truecolor_terminal_has_the_defaults_of_the_look` |
| `session-cursors` > Fork fact of a run row > Folded run row with a cursor | `crates/lott-core/tests/it/session_cursors.rs` | `a_folded_run_row_shows_no_fork_fact` |
| `session-cursors` > Fork fact of a run row > Child row with a cursor | `crates/lott-core/tests/it/session_cursors.rs` | `the_child_row_of_a_tool_call_with_a_cursor_shows_its_fork_fact` |
| `shell-commands` > Output of a command > Long output in full detail | `crates/lott-tui/tests/it/shell_commands.rs` | `full_detail_shows_all_the_kept_output` |
| `themes` > Colour roles > Role table | `crates/lott-core/tests/it/themes.rs` | `the_roles_are_the_rows_of_the_role_table` |
| `tool-calls` > Rows of a detail level > Level table | `crates/lott-core/tests/it/tool_calls.rs` | `each_detail_level_shows_the_rows_of_the_level_table` |
| `tool-calls` > Rows of a detail level > Default rows | `crates/lott-core/tests/it/tool_calls.rs` | `the_default_settings_show_a_run_row_and_no_tool_row` |
| `tool-calls` > Run row > Tool calls of more kinds | `crates/lott-core/tests/it/tool_calls.rs` | `tool_calls_of_more_kinds_make_one_run_row` |
| `tool-calls` > Run row > One tool call alone | `crates/lott-core/tests/it/tool_calls.rs` | `one_tool_call_alone_is_a_run_row_between_two_messages` |
| `tool-calls` > Run row > Hidden thought between two tool calls | `crates/lott-core/tests/it/tool_calls.rs` | `a_hidden_thought_does_not_end_a_run` |
| `tool-calls` > Run row > Shown thought between two tool calls | `crates/lott-core/tests/it/tool_calls.rs` | `a_shown_thought_ends_a_run` |
| `tool-calls` > Run row > Message between two tool calls | `crates/lott-core/tests/it/tool_calls.rs` | `a_message_ends_a_run` |
| `tool-calls` > Run row > Think tool call after an edit | `crates/lott-core/tests/it/tool_calls.rs` | `a_think_tool_call_after_an_edit_joins_its_run` |
| `tool-calls` > Run row > Think tool call with shown thoughts | `crates/lott-core/tests/it/tool_calls.rs` | `a_think_tool_call_with_shown_thoughts_is_a_run_row` |
| `tool-calls` > Run row > Hidden think tool call between two edits | `crates/lott-core/tests/it/tool_calls.rs` | `a_hidden_think_tool_call_between_two_edits_is_in_the_run` |
| `tool-calls` > Run row > One hidden think tool call | `crates/lott-core/tests/it/tool_calls.rs` | `one_hidden_think_tool_call_is_a_run_row` |
| `tool-calls` > Run row > Run row icon | `crates/lott-core/tests/it/tool_calls.rs` | `a_folded_run_row_has_the_folded_item_icon` |
| `tool-calls` > Words of a run row > Segment table | `crates/lott-core/tests/it/tool_calls.rs` | `each_segment_of_the_segment_table_has_its_words` |
| `tool-calls` > Words of a run row > All segments | `crates/lott-core/tests/it/tool_calls.rs` | `a_run_row_shows_each_segment_in_the_order_of_the_table` |
| `tool-calls` > Words of a run row > Only reads and searches | `crates/lott-core/tests/it/tool_calls.rs` | `a_run_of_reads_and_a_search_has_the_words_of_an_explored_row` |
| `tool-calls` > Words of a run row > Read in progress | `crates/lott-core/tests/it/tool_calls.rs` | `a_read_in_progress_counts_and_its_name_does_not_show` |
| `tool-calls` > Words of a run row > Roles of the segments | `crates/lott-core/tests/it/tool_calls.rs` | `the_running_count_has_the_role_accent_and_the_failed_count_the_role_error` |
| `tool-calls` > Words of a run row > Words at 40 columns | `crates/lott-core/tests/it/tool_calls.rs` | `words_that_do_not_fit_end_with_an_ellipsis_before_the_status` |
| `tool-calls` > Status of a run row > Running run row | `crates/lott-core/tests/it/tool_calls.rs` | `a_running_run_row_shows_the_seconds_since_its_start` |
| `tool-calls` > Status of a run row > Completed run row | `crates/lott-core/tests/it/tool_calls.rs` | `a_completed_run_row_shows_the_time_from_the_first_start_to_the_last_end` |
| `tool-calls` > Status of a run row > Failed tool call and no open one | `crates/lott-core/tests/it/tool_calls.rs` | `a_run_row_with_a_failed_tool_call_and_no_open_one_ends_with_the_failed_icon` |
| `tool-calls` > Status of a run row > Failed and open tool calls | `crates/lott-core/tests/it/tool_calls.rs` | `a_run_row_with_failed_and_open_tool_calls_has_the_running_icon_and_the_failed_count` |
| `tool-calls` > Folded run row > Edit and command | `crates/lott-core/tests/it/tool_calls.rs` | `a_folded_run_row_shows_no_diff_and_no_output` |
| `tool-calls` > Folded run row > Failed command | `crates/lott-core/tests/it/tool_calls.rs` | `a_folded_run_row_shows_no_output_of_a_failed_command` |
| `tool-calls` > Opened run row > Open a run row | `crates/lott-core/tests/it/tool_calls.rs` | `enter_on_a_run_row_opens_it_with_one_folded_child_row_for_each_tool_call` |
| `tool-calls` > Opened run row > Facts of a child row | `crates/lott-core/tests/it/tool_calls.rs` | `a_child_row_shows_the_facts_of_its_tool_call_and_no_diff` |
| `tool-calls` > Opened run row > Child row at the smallest screen | `crates/lott-tui/tests/it/transcript.rs` | `child_row_at_the_smallest_screen` |
| `tool-calls` > Opened run row > Mode switch child row | `crates/lott-core/tests/it/tool_calls.rs` | `a_mode_switch_child_row_shows_the_two_modes` |
| `tool-calls` > Opened run row > Think child row | `crates/lott-core/tests/it/tool_calls.rs` | `a_think_child_row_has_the_thought_icon` |
| `tool-calls` > Detail of a child row > Show a child row | `crates/lott-core/tests/it/tool_calls.rs` | `enter_on_a_child_row_shows_the_full_detail_of_its_tool_call` |
| `tool-calls` > Detail of a child row > Fold a child row | `crates/lott-core/tests/it/tool_calls.rs` | `enter_on_a_shown_child_row_folds_it_and_the_run_row_stays_open` |
| `tool-calls` > Updates of a run row > Command that completes | `crates/lott-core/tests/it/tool_calls.rs` | `a_command_that_completes_changes_the_words_and_the_run_row_stays_folded` |
| `tool-calls` > Updates of a run row > New tool call after a run row | `crates/lott-core/tests/it/tool_calls.rs` | `a_new_tool_call_after_a_run_row_joins_it` |
| `tool-calls` > Updates of a run row > New tool call in an opened run row | `crates/lott-core/tests/it/tool_calls.rs` | `a_new_tool_call_in_an_opened_run_row_adds_a_folded_child_row` |
| `tool-calls` > Run rows in the viewer > Count of the items in quiet detail | `crates/lott-core/tests/it/tool_calls.rs` | `the_viewer_counts_a_folded_run_row_as_one_item` |
| `tool-calls` > Run rows in the viewer > Child row state of a folded run | `crates/lott-core/tests/it/tool_calls.rs` | `a_shown_child_row_shows_again_after_its_run_row_folds_and_opens` |
| `tool-calls` > Run rows in the viewer > Search match in a folded run row | `crates/lott-core/tests/it/tool_calls.rs` | `a_search_match_in_a_folded_run_row_opens_the_run_row_and_the_child_row` |
| `tool-calls` > Run rows in the viewer (requirement coverage, not a scenario) | `crates/lott-core/tests/it/tool_calls.rs` | `a_search_match_in_a_hidden_think_call_of_a_run_opens_its_child_row` |
| `tool-calls` > Actions on a folded run row > Stop from a folded run row | `crates/lott-core/tests/it/tool_calls.rs` | `x_on_a_folded_run_row_stops_its_open_tool_call` |
| `tool-calls` > Actions on a folded run row > Copy of a folded run row | `crates/lott-core/tests/it/tool_calls.rs` | `y_on_a_folded_run_row_copies_the_content_of_each_tool_call_in_order` |
| `tool-calls` > Actions on a folded run row > Media on a folded run row | `crates/lott-core/tests/it/tool_calls.rs` | `shift_o_on_a_folded_run_row_shows_no_media_here` |
| `tool-calls` > Tool row that waits for the user > Waiting run row | `crates/lott-core/tests/it/tool_calls.rs` | `a_run_row_with_a_waiting_tool_call_has_the_bar_and_waits_for_you` |
| `tool-calls` > Body of a tool row > Body of a child row | `crates/lott-core/tests/it/tool_calls.rs` | `the_body_of_a_shown_child_row_has_one_empty_row_above_and_below` |
| `transcript` > Detail of a session view > Default detail of a new view | `crates/lott-core/tests/it/transcript.rs` | `a_new_session_view_has_quiet_detail_with_an_empty_configuration` |
| `transcript` > Detail of a session view > Quiet detail folds a thought | `crates/lott-core/tests/it/transcript.rs` | `quiet_detail_folds_a_thought` |
| `transcript` > Detail toggle > Other session keeps its detail | `crates/lott-core/tests/it/transcript.rs` | `toggling_detail_in_session_a_leaves_session_b_quiet` |
| `transcript` > Detail toggle > Cycle of the three levels | `crates/lott-core/tests/it/transcript.rs` | `ctrl_o_cycles_quiet_compact_and_full` |
| `transcript` > Items that the user opened or folded > Detail toggle clears the state | `crates/lott-tui/tests/it/viewer.rs` | `the_detail_toggle_clears_the_opened_state` |
| `transcript` > Items that the user opened or folded > Opened run row stays open | `crates/lott-core/tests/it/transcript.rs` | `a_run_row_that_the_user_opened_stays_open_after_the_viewer_closes` |
| `transcript` > Items that the user opened or folded > Detail toggle folds a run row | `crates/lott-core/tests/it/transcript.rs` | `the_detail_toggle_folds_a_run_row_and_its_child_row` |
| `transcript` > Space between items > Run row between messages | `crates/lott-core/tests/it/transcript.rs` | `a_run_row_has_one_empty_row_above_and_one_below` |
| `transcript` > Space between items > Child rows touch | `crates/lott-core/tests/it/transcript.rs` | `the_child_rows_of_an_opened_run_row_touch_it` |
| `transcript` > Jumps in the viewer > Next run row | `crates/lott-core/tests/it/transcript.rs` | `the_next_tool_key_moves_from_a_user_message_to_a_run_row` |
| `transcript` > Jumps in the viewer > Next child row of a run | `crates/lott-core/tests/it/transcript.rs` | `the_next_tool_key_moves_from_an_opened_run_row_to_its_first_child_row` |
| `transcript` > Open and fold in the viewer > Open all in quiet detail | `crates/lott-core/tests/it/transcript.rs` | `open_all_opens_each_run_row_and_each_child_row_and_folds_them_again` |
| `transcript` > Open and fold in the viewer > Open all in quiet detail | `crates/lott-core/tests/it/transcript.rs` | `open_all_in_quiet_detail_also_opens_a_thought_and_a_compaction_summary` |
| `transcript` > Open and fold in the viewer > Open all in quiet detail | `crates/lott-core/tests/it/transcript.rs` | `open_all_in_quiet_detail_opens_the_text_resource_of_a_user_message` |
| `transcript` > Gutter of each item > Gutter table | `crates/lott-core/tests/it/transcript.rs` | `the_first_row_of_each_item_has_the_icon_of_its_row_with_the_role_of_its_row` |
| `transcript` > Gutter of each item > Gutter table | `crates/lott-core/tests/it/transcript.rs` | `the_first_row_of_an_opened_run_has_the_open_item_icon_with_the_role_accent` |
| `transcript` > Gutter of each item > Gutter table | `crates/lott-core/tests/it/transcript.rs` | `a_folded_run_row_has_the_folded_item_icon_and_an_opened_one_the_open_item_icon` |
| `transcript` > Gutter of each item > Gutter of a child row | `crates/lott-core/tests/it/transcript.rs` | `a_child_row_has_an_empty_gutter_and_the_edit_icon_with_the_role_gutter` |

## 2. Mouse, gallery and archive in lott-tui

- [x] 2.1 Open and fold a run row and a child row with a mouse click.
- [x] 2.2 Add the scenes of the quiet look to the gallery.
- [x] 2.3 Archive the change, as [spec-workflow.md](../../../../docs/spec-workflow.md#archive-the-change) tells.

Requirements:

- `terminal-integration`: Mouse click
- `gallery`: Base settings, Scenes of the quiet look

| Scenario | Test file | Test name |
| --- | --- | --- |
| `gallery` > Scenes of the quiet look > Scene table of the quiet look | `crates/lott-tui/tests/it/gallery.rs` | `scene_table_of_the_quiet_look` (new) |
| `gallery` > Base settings > Detail of a scene | `crates/lott-tui/tests/it/gallery.rs` | `detail_of_a_scene` (new) |
| `terminal-integration` > Mouse click > Click table | `crates/lott/tests/agent/terminal_features.rs` | `the_click_table_has_its_effects` |
| `terminal-integration` > Mouse click > Click on a run row | `crates/lott/tests/agent/terminal_features.rs` | `click_on_a_run_row` (new) |
