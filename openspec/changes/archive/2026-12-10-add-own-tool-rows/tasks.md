# Tasks

Each group is one code task. Each code task ends with a program that works and with `just check` green.
Each code task writes or updates one test for each scenario of its requirements.
It cites the scenario as [spec-workflow.md](../../../../docs/spec-workflow.md) tells.
Each requirement of the delta specs is in one group only.
In the test tables, `(new)` marks a test that does not exist yet.
A scenario that the tables do not name keeps its present test.
A test that cites a removed requirement goes away, or cites the scenario that the `Migration` line of that requirement names.

## 1. Own rows in compact and full detail, and no Explored row

Group 1 keeps the compact body and the open and fold of today. Group 2 changes them.

- [x] 1.1 Give each tool call of every kind its own tool row in compact and full detail. Remove the `Explored` row, its words, its status, its child rows and its updates.
- [x] 1.2 Show the full body of a read, a search and a fetch in full detail.
- [x] 1.3 Move the counts and the status table of the `Explored` row into the run row, with no change of its look.
- [x] 1.4 Remove the `Explored` row from the gutter, the jumps, the hints, the space rule, the icon meaning, the role `tool_text` and the screen reader wording.

Requirements:

- `tool-calls`: Rows of a detail level, Row of a tool call, Kinds, Full detail, Tool row that waits for the user, Name of a tool call, Body of a tool row, Permission fact, Words of a run row, Status of a run row, and the removed Explored row, Words of an Explored row, Status of an Explored row, Output of an Explored row, Opened Explored row, Updates of an Explored row and Tool rows in the viewer
- `transcript`: Space between items, Jumps in the viewer, Gutter of each item, Hints of the viewer
- `icons`: Icon set
- `themes`: Colour roles
- `accessibility`: Colour is never the only signal, Wording of the screen reader mode

| Scenario | Test file | Test name |
| --- | --- | --- |
| `tool-calls` > Rows of a detail level > Level table | `crates/lott-core/tests/it/tool_calls.rs` | `each_detail_level_shows_the_rows_of_the_level_table` |
| `tool-calls` > Row of a tool call > Reads and a search | `crates/lott-tui/tests/it/transcript.rs` | `reads_and_a_search` (new) |
| `tool-calls` > Row of a tool call > Read in progress | `crates/lott-tui/tests/it/transcript.rs` | `read_in_progress` (new) |
| `tool-calls` > Kinds > Kind table | `crates/lott-core/tests/it/tool_calls.rs` | `each_kind_shows_its_icon_in_its_row` |
| `tool-calls` > Kinds > Think tool call with hidden thoughts | `crates/lott-tui/tests/it/transcript.rs` | `a_hidden_think_call_between_two_reads_shows_no_row` (new name of `a_hidden_think_call_between_two_reads_is_not_in_the_explored_row`) |
| `tool-calls` > Full detail > Read in full detail | `crates/lott-tui/tests/it/transcript.rs` | `read_in_full_detail` (new body of the present test) |
| `tool-calls` > Full detail > Search in full detail | `crates/lott-tui/tests/it/transcript.rs` | `search_in_full_detail` (new) |
| `tool-calls` > Tool row that waits for the user > Waiting read | `crates/lott-tui/tests/it/transcript.rs` | `waiting_read` |
| `tool-calls` > Tool row that waits for the user > Waiting read | `crates/lott-core/tests/it/tool_calls.rs` | `only_the_tool_row_of_the_waiting_read_has_the_bar_of_attention` (new name of `only_the_explored_row_of_the_waiting_read_has_the_bar_of_attention`) |
| `tool-calls` > Name of a tool call > Read with no location | `crates/lott-tui/tests/it/transcript.rs` | `read_with_no_location` |
| `tool-calls` > Body of a tool row > Rows with two bodies | `crates/lott-tui/tests/it/transcript.rs` | `rows_with_two_bodies` |
| `tool-calls` > Body of a tool row > Rows that touch | `crates/lott-tui/tests/it/transcript.rs` | `rows_that_touch` |
| `tool-calls` > Body of a tool row > Body at 16 colours | `crates/lott-tui/tests/it/themes.rs` | `body_at_16_colours` |
| `tool-calls` > Permission fact > Fact of a read | `crates/lott-tui/tests/it/transcript.rs` | `fact_of_a_read` |
| `tool-calls` > Words of a run row > Only reads and searches | `crates/lott-core/tests/it/tool_calls.rs` | `a_run_of_reads_and_a_search_has_the_explored_words` (new name of `a_run_of_reads_and_a_search_has_the_words_of_an_explored_row`) |
| `tool-calls` > Words of a run row > Count table | `crates/lott-tui/tests/it/transcript.rs` | `count_table` (new body of the present test) |
| `tool-calls` > Status of a run row > Status table | `crates/lott-tui/tests/it/transcript.rs` | `status_table` (new body of the present test) |
| `tool-calls` > Status of a run row > Status table | `crates/lott-core/tests/it/tool_calls.rs` | `the_run_row_shows_the_first_status_of_the_table_that_applies` (new) |
| `transcript` > Jumps in the viewer > Next tool row of an open run | `crates/lott-core/tests/it/tool_calls.rs` | `the_next_tool_key_moves_from_a_child_row_to_the_next_child_row` |
| `transcript` > Gutter of each item > Gutter table | `crates/lott-core/tests/it/transcript.rs` | `the_first_row_of_each_item_has_the_icon_of_its_row_with_the_role_of_its_row` |
| `transcript` > Hints of the viewer > Hints of the viewer | `crates/lott-tui/tests/it/viewer.rs` | `the_status_row_of_the_viewer_shows_its_hints_on_an_opened_tool_row` |
| `transcript` > Hints of the viewer > Hint of a folded item | `crates/lott-tui/tests/it/viewer.rs` | `the_status_row_of_the_viewer_offers_open_on_a_folded_tool_row` |
| `icons` > Icon set > Icon table | `crates/lott-core/tests/it/icons.rs` | `each_icon_has_the_character_of_its_row_in_each_form` |
| `icons` > Icon set > Icons of the new rows | `crates/lott-core/tests/it/icons.rs` | `icons_of_the_new_rows` |
| `themes` > Colour roles > Role table | `crates/lott-core/tests/it/themes.rs` | `the_roles_are_the_rows_of_the_role_table` |
| `accessibility` > Colour is never the only signal > Signal table | `crates/lott-tui/tests/it/accessibility.rs` | `each_state_of_the_signal_table_has_its_signal_without_colour` |
| `accessibility` > Wording of the screen reader mode > Run in the screen reader mode | `crates/lott-tui/tests/it/screen_reader.rs` | `each_tool_call_of_a_run_prints_its_own_line` |

## 2. Compact body, open and fold, and archive

- [x] 2.1 Show the compact body by the status of the tool call: the running output, the failed output, or no body. Show no diff in compact detail.
- [x] 2.2 Remove the setting `transcript.diff_lines`. Give `transcript.tool_output_lines = 0` its new meaning.
- [x] 2.3 Open and fold each tool row with `Enter` in the viewer and with a click. Show the full body under an opened tool row.
- [x] 2.4 Show the diff after a permission answer only in full detail and under an opened tool row.
- [x] 2.5 Add, change and remove the gallery scenes of the delta of `gallery`.
- [x] 2.6 Archive the change, as [spec-workflow.md](../../../../docs/spec-workflow.md#archive-the-change) tells.
- [x] 2.7 After the archive, edit the `## Purpose` of `openspec/specs/tool-calls/spec.md`: remove `the Explored rows and`. The archive does not change a purpose.

Requirements:

- `tool-calls`: Open and fold a tool row, Body in compact detail, Output of a tool call, and the removed Diff in compact detail
- `configuration`: Settings
- `permissions`: Diff only in the band
- `terminal-integration`: Mouse click
- `gallery`: Scenes of the group transcript

| Scenario | Test file | Test name |
| --- | --- | --- |
| `tool-calls` > Open and fold a tool row > Open a completed tool row | `crates/lott-core/tests/it/tool_calls.rs` | `enter_on_a_completed_tool_row_shows_its_full_body` (new) |
| `tool-calls` > Open and fold a tool row > Open a read | `crates/lott-core/tests/it/tool_calls.rs` | `enter_on_a_read_shows_its_text_content` (new) |
| `tool-calls` > Open and fold a tool row > Fold an opened tool row | `crates/lott-core/tests/it/tool_calls.rs` | `enter_on_an_opened_tool_row_folds_it_to_the_compact_body` (new) |
| `tool-calls` > Open and fold a tool row > Fold a tool row in full detail | `crates/lott-core/tests/it/tool_calls.rs` | `a_folded_tool_row_in_full_detail_shows_the_compact_body` (new) |
| `tool-calls` > Open and fold a tool row > Count of the items | `crates/lott-core/tests/it/tool_calls.rs` | `the_viewer_counts_each_read_as_one_item` (new) |
| `tool-calls` > Open and fold a tool row > Tool row with no detail | `crates/lott-tui/tests/it/viewer.rs` | `a_tool_row_with_no_full_body_does_not_open` (new) |
| `tool-calls` > Body in compact detail > Compact edit | `crates/lott-tui/tests/it/transcript.rs` | `compact_edit` |
| `tool-calls` > Body in compact detail > Compact edit | `crates/lott-core/tests/it/tool_calls.rs` | `an_edit_row_shows_the_diff_counts_and_no_line_of_the_diff` (new name of `an_edit_row_shows_the_diff_counts_and_the_lines_of_the_diff`) |
| `tool-calls` > Body in compact detail > Status table | `crates/lott-core/tests/it/tool_calls.rs` | `the_compact_body_follows_the_status_table` (new) |
| `tool-calls` > Body in compact detail > Completed command | `crates/lott-tui/tests/it/transcript.rs` | `completed_command` (new) |
| `tool-calls` > Body in compact detail > Edit in progress | `crates/lott-tui/tests/it/transcript.rs` | `edit_in_progress` (new) |
| `tool-calls` > Body in compact detail > Cancelled command | `crates/lott-tui/tests/it/transcript.rs` | `cancelled_command` (new) |
| `tool-calls` > Body in compact detail > Subagent line of a completed tool call | `crates/lott-tui/tests/it/transcript.rs` | `subagent_line_of_a_completed_tool_call` (new) |
| `tool-calls` > Output of a tool call > Command that ends well | `crates/lott-tui/tests/it/transcript.rs` | `command_that_ends_well` |
| `tool-calls` > Output of a tool call > Command that ends well | `crates/lott-core/tests/it/tool_calls.rs` | `a_terminal_that_ended_well_shows_no_output` (new name of `a_terminal_that_ended_well_keeps_its_last_lines`) |
| `tool-calls` > Output of a tool call > Long text content | `crates/lott-tui/tests/it/transcript.rs` | `long_text_content` |
| `tool-calls` > Output of a tool call > Short text content | `crates/lott-tui/tests/it/transcript.rs` | `short_text_content` |
| `tool-calls` > Output of a tool call > Setting of zero while the command runs | `crates/lott-tui/tests/it/transcript.rs` | `setting_of_zero_while_the_command_runs` |
| `tool-calls` > Output of a tool call > Pending and paused tool calls | `crates/lott-tui/tests/it/transcript.rs` | `pending_and_paused_tool_calls` (new) |
| `configuration` > Settings > Settings table | `crates/lott-host/tests/it/configuration.rs` | `an_empty_file_gives_the_default_of_each_row` |
| `configuration` > Settings > Removed diff setting | `crates/lott-host/tests/it/configuration.rs` | `the_removed_diff_setting_gives_an_unknown_setting_note` (new) |
| `permissions` > Diff only in the band > Diff after the answer | `crates/lott-tui/tests/it/dialogs.rs` | `diff_after_the_answer` |
| `permissions` > Diff only in the band > Compact row after the answer | `crates/lott-tui/tests/it/dialogs.rs` | `compact_row_after_the_answer` (new) |
| `terminal-integration` > Mouse click > Click table | `crates/lott/tests/agent/terminal_features.rs` | `the_click_table_has_its_effects` |
| `terminal-integration` > Mouse click > Click on a tool row | `crates/lott/tests/agent/terminal_features.rs` | `click_on_a_tool_row` (new) |
| `gallery` > Scenes of the group transcript > Scene table of the group transcript | `crates/lott-tui/tests/it/gallery.rs` | `each_transcript_scene_draws` |
| `gallery` > Scenes of the group transcript > Scenes that the change removed | `crates/lott-tui/tests/it/gallery.rs` | `scenes_that_the_change_removed` (new) |
