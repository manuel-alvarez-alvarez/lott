# Tasks

Each group is one code task. Each code task ends with a program that works and with `just check` green.
Each code task writes or updates one test for each scenario of its requirements, and cites the scenario as [spec-workflow.md](../../../../docs/spec-workflow.md) tells.
Each requirement of the delta specs is in one group only. A REMOVED requirement belongs to the group of the requirement that its migration names.
In the test tables, `(new)` marks a test that does not exist yet. A scenario that the table does not name keeps its present test, which the task updates.
The first group adds the icons that its rows draw. The third group proves the full icon table.

## 1. Show the tool rows

Part `tool rows`.

- [x] 1.1 Group the reads, the searches and the fetches into one Explored row, and give each other tool call its own tool row.
- [x] 1.2 Show the output, the failed output and the diff under a tool row, with the new caps and the setting `transcript.failed_output_lines`. Start the body in column 6. Show the fact `new file` on the row of a new file.
- [x] 1.3 Show a `think` call as a thought, a `switch_mode` call as a mode switch row, the input as `key: value` rows, and the permission fact.
- [x] 1.4 Show the Subagent item as a tool-shaped row with its act row, its count and its duration.
- [x] 1.5 Add the icons of the new rows to the icon table of the code, by the table of the `icons` delta.
- [x] 1.6 Show the output of a `!` command by the new setting `shell.output_lines`.

Requirements:

- `tool-calls`: Explored row, Words of an Explored row, Status of an Explored row, Output of an Explored row, Opened Explored row, Updates of an Explored row, Tool row that waits for the user, Tool rows in the viewer, Name of a tool call, Body of a tool row, Body in compact detail, Output of a tool call, Output of a failed tool call, Think tool call, Mode switch tool call, Permission fact, New file fact, Row of a tool call, Title, Kinds, Diff in compact detail, Full detail, Raw input and raw output, Content blocks of a tool call, Header of a diff, Session content, Permission outcome
- `shell-commands`: Output of a command
- `permissions`: Permission request, Diff only in the band, Full view
- `subagents`: Act row of a subagent, Duration of a subagent, Subagent item, Child session that stops
- `prompt-turn`: Act of a turn, Spinner
- `transcript`: Space between items, Jumps in the viewer, Gutter of each item
- `app-shell`: Transcript under a band, Facts at the right edge, Content of the first screen
- `accessibility`: Colour is never the only signal, Wording of the screen reader mode
- `configuration`: Settings

Removed: `tool-calls`: Compact detail, Failed tool call in compact detail, Running terminal in compact detail, Groups of tool calls, Tool calls that are not in a group, Updates of a group, Group in the viewer, Words of a run row, Name in a run phrase, Status of a run, Run that waits for the user, Opened run, Run row on a narrow screen, Body of a tool call.

| Scenario | Test file | Test name |
| --- | --- | --- |
| `tool-calls` > Explored row > Reads and a search | `crates/lott-tui/tests/it/transcript.rs` | `reads_and_a_search` (new) |
| `tool-calls` > Explored row > One read alone | `crates/lott-tui/tests/it/transcript.rs` | `one_read_alone` (new) |
| `tool-calls` > Explored row > Hidden thought between two reads | `crates/lott-tui/tests/it/transcript.rs` | `hidden_thought_between_two_reads` (new) |
| `tool-calls` > Explored row > Shown thought between two reads | `crates/lott-tui/tests/it/transcript.rs` | `shown_thought_between_two_reads` (new) |
| `tool-calls` > Explored row > Edit between two reads | `crates/lott-tui/tests/it/transcript.rs` | `edit_between_two_reads` (new) |
| `tool-calls` > Explored row > Explored icon | `crates/lott-tui/tests/it/transcript.rs` | `explored_icon` (new) |
| `tool-calls` > Words of an Explored row > Count table | `crates/lott-tui/tests/it/transcript.rs` | `count_table` (new) |
| `tool-calls` > Words of an Explored row > Open read | `crates/lott-tui/tests/it/transcript.rs` | `open_read` (new) |
| `tool-calls` > Words of an Explored row > Words at 40 columns | `crates/lott-tui/tests/it/transcript.rs` | `words_at_40_columns` (new) |
| `tool-calls` > Status of an Explored row > Status table | `crates/lott-tui/tests/it/transcript.rs` | `status_table` (new) |
| `tool-calls` > Status of an Explored row > Explored row in progress | `crates/lott-tui/tests/it/transcript.rs` | `explored_row_in_progress` (new) |
| `tool-calls` > Status of an Explored row > Completed Explored row | `crates/lott-tui/tests/it/transcript.rs` | `completed_explored_row` (new) |
| `tool-calls` > Status of an Explored row > Failed read in an Explored row | `crates/lott-tui/tests/it/transcript.rs` | `failed_read_in_an_explored_row` (new) |
| `tool-calls` > Output of an Explored row > Completed read with text | `crates/lott-tui/tests/it/transcript.rs` | `completed_read_with_text` (new) |
| `tool-calls` > Output of an Explored row > Read in full detail | `crates/lott-tui/tests/it/transcript.rs` | `read_in_full_detail` (new) |
| `tool-calls` > Opened Explored row > Explored row opened with Enter | `crates/lott-tui/tests/it/viewer.rs` | `explored_row_opened_with_enter` (new) |
| `tool-calls` > Opened Explored row > Child row at the smallest screen | `crates/lott-tui/tests/it/viewer.rs` | `child_row_at_the_smallest_screen` (new) |
| `tool-calls` > Opened Explored row > Child row in ASCII | `crates/lott-tui/tests/it/accessibility.rs` | `child_row_in_ascii` (new) |
| `tool-calls` > Updates of an Explored row > Read that completes | `crates/lott-tui/tests/it/transcript.rs` | `read_that_completes` (new) |
| `tool-calls` > Updates of an Explored row > New read after an Explored row | `crates/lott-tui/tests/it/transcript.rs` | `new_read_after_an_explored_row` (new) |
| `tool-calls` > Tool row that waits for the user > Waiting tool row | `crates/lott-tui/tests/it/transcript.rs` | `waiting_tool_row` (new) |
| `tool-calls` > Tool row that waits for the user > Waiting read | `crates/lott-tui/tests/it/transcript.rs` | `waiting_read` (new) |
| `tool-calls` > Tool rows in the viewer > Open an Explored row | `crates/lott-tui/tests/it/viewer.rs` | `open_an_explored_row` (new) |
| `tool-calls` > Tool rows in the viewer > Count of the items | `crates/lott-tui/tests/it/viewer.rs` | `count_of_the_items` (new) |
| `tool-calls` > Name of a tool call > Edit with a location and no diff | `crates/lott-tui/tests/it/transcript.rs` | `edit_with_a_location_and_no_diff` (new) |
| `tool-calls` > Name of a tool call > Read with no location | `crates/lott-tui/tests/it/transcript.rs` | `read_with_no_location` (new) |
| `tool-calls` > Body of a tool row > Body table | `crates/lott-tui/tests/it/transcript.rs` | `body_table` (new) |
| `tool-calls` > Body of a tool row > Rows with two bodies | `crates/lott-tui/tests/it/transcript.rs` | `rows_with_two_bodies` (new) |
| `tool-calls` > Body of a tool row > Rows that touch | `crates/lott-tui/tests/it/transcript.rs` | `rows_that_touch` (new) |
| `tool-calls` > Body of a tool row > Body at the end of the rows | `crates/lott-tui/tests/it/transcript.rs` | `body_at_the_end_of_the_rows` (new) |
| `tool-calls` > Body of a tool row > Body at the smallest screen | `crates/lott-tui/tests/it/transcript.rs` | `body_at_the_smallest_screen` (new) |
| `tool-calls` > Body of a tool row > Body at 16 colours | `crates/lott-tui/tests/it/themes.rs` | `body_at_16_colours` (new) |
| `tool-calls` > Body of a tool row > Body in the screen reader mode | `crates/lott-tui/tests/it/screen_reader.rs` | `body_in_the_screen_reader_mode` (new) |
| `tool-calls` > Body in compact detail > Compact edit | `crates/lott-tui/tests/it/transcript.rs` | `compact_edit` (new) |
| `tool-calls` > Body in compact detail > Compact raw input | `crates/lott-tui/tests/it/transcript.rs` | `compact_raw_input` (new) |
| `tool-calls` > Output of a tool call > Command that prints | `crates/lott-tui/tests/it/transcript.rs` | `command_that_prints` (new) |
| `tool-calls` > Output of a tool call > Command that ends well | `crates/lott-tui/tests/it/transcript.rs` | `command_that_ends_well` (new) |
| `tool-calls` > Output of a tool call > Long text content | `crates/lott-tui/tests/it/transcript.rs` | `long_text_content` (new) |
| `tool-calls` > Output of a tool call > Short text content | `crates/lott-tui/tests/it/transcript.rs` | `short_text_content` (new) |
| `tool-calls` > Output of a tool call > Setting of zero while the command runs | `crates/lott-tui/tests/it/transcript.rs` | `setting_of_zero_while_the_command_runs` (new) |
| `tool-calls` > Output of a tool call > Setting of zero after a good end | `crates/lott-tui/tests/it/transcript.rs` | `setting_of_zero_after_a_good_end` (new) |
| `tool-calls` > Output of a failed tool call > Long error text | `crates/lott-tui/tests/it/transcript.rs` | `long_error_text` (new) |
| `tool-calls` > Output of a failed tool call > Failed command | `crates/lott-tui/tests/it/transcript.rs` | `failed_command` (new) |
| `tool-calls` > Output of a failed tool call > Short error text | `crates/lott-tui/tests/it/transcript.rs` | `short_error_text` (new) |
| `tool-calls` > Output of a failed tool call > Failure with the setting of zero | `crates/lott-tui/tests/it/transcript.rs` | `failure_with_the_setting_of_zero` (new) |
| `tool-calls` > Think tool call > Folded think tool call | `crates/lott-tui/tests/it/transcript.rs` | `folded_think_tool_call` (new) |
| `tool-calls` > Think tool call > Long think tool call | `crates/lott-tui/tests/it/transcript.rs` | `long_think_tool_call` (new) |
| `tool-calls` > Think tool call > Shown think tool call | `crates/lott-tui/tests/it/transcript.rs` | `shown_think_tool_call` (new) |
| `tool-calls` > Mode switch tool call > Mode switch with an update | `crates/lott-tui/tests/it/transcript.rs` | `mode_switch_with_an_update` (new) |
| `tool-calls` > Mode switch tool call > Mode switch before the update | `crates/lott-tui/tests/it/transcript.rs` | `mode_switch_before_the_update` (new) |
| `tool-calls` > Mode switch tool call > Mode switch in ASCII | `crates/lott-tui/tests/it/accessibility.rs` | `mode_switch_in_ascii` (new) |
| `tool-calls` > Permission fact > Permission table | `crates/lott-tui/tests/it/transcript.rs` | `permission_table` (new) |
| `tool-calls` > Permission fact > Fact of a read | `crates/lott-tui/tests/it/transcript.rs` | `fact_of_a_read` (new) |
| `tool-calls` > New file fact > New file named by the title | `crates/lott-tui/tests/it/transcript.rs` | `new_file_named_by_the_title` (new) |
| `tool-calls` > New file fact > New file with a path row | `crates/lott-tui/tests/it/transcript.rs` | `new_file_with_a_path_row` (new) |
| `tool-calls` > Row of a tool call > Row with a permission fact | `crates/lott-tui/tests/it/transcript.rs` | `row_with_a_permission_fact` (new) |
| `tool-calls` > Row of a tool call > Row at the smallest screen | `crates/lott-tui/tests/it/transcript.rs` | `row_at_the_smallest_screen` (new) |
| `tool-calls` > Full detail > Long output in full detail | `crates/lott-tui/tests/it/transcript.rs` | `long_output_in_full_detail` (new) |
| `tool-calls` > Raw input and raw output > Raw input with a nested value | `crates/lott-tui/tests/it/transcript.rs` | `raw_input_with_a_nested_value` (new) |
| `tool-calls` > Header of a diff > Title names the path | `crates/lott-tui/tests/it/transcript.rs` | `title_names_the_path` (new) |
| `tool-calls` > Header of a diff > Title names a new file | `crates/lott-tui/tests/it/transcript.rs` | `title_names_a_new_file` (new) |
| `tool-calls` > Header of a diff > Path inside a longer word | `crates/lott-tui/tests/it/transcript.rs` | `path_inside_a_longer_word` (new) |
| `permissions` > Diff only in the band > Diff after the answer | `crates/lott-tui/tests/it/dialogs.rs` | `diff_after_the_answer` (new) |
| `subagents` > Act row of a subagent > Child that runs a command | `crates/lott-tui/tests/it/subagents.rs` | `child_that_runs_a_command` (new) |
| `subagents` > Act row of a subagent > Child that waits for the user | `crates/lott-tui/tests/it/subagents.rs` | `child_that_waits_for_the_user` (new) |
| `subagents` > Act row of a subagent > Child with an unknown state | `crates/lott-tui/tests/it/subagents.rs` | `child_with_an_unknown_state` (new) |
| `subagents` > Act row of a subagent > Child that ended | `crates/lott-tui/tests/it/subagents.rs` | `child_that_ended` (new) |
| `subagents` > Duration of a subagent > Ended child | `crates/lott-tui/tests/it/subagents.rs` | `ended_child` (new) |
| `subagents` > Duration of a subagent > Running child | `crates/lott-tui/tests/it/subagents.rs` | `running_child` (new) |
| `subagents` > Duration of a subagent > Child after the agent exits | `crates/lott-tui/tests/it/subagents.rs` | `child_after_the_agent_exits` (new) |
| `subagents` > Subagent item > Child with no description | `crates/lott-tui/tests/it/subagents.rs` | `child_with_no_description` (new) |
| `subagents` > Subagent item > Item in ASCII | `crates/lott-tui/tests/it/accessibility.rs` | `item_in_ascii` (new) |
| `prompt-turn` > Act of a turn > Act table | `crates/lott-tui/tests/it/prompt_turn.rs` | `act_table` (new) |
| `prompt-turn` > Act of a turn > Command that runs | `crates/lott-tui/tests/it/prompt_turn.rs` | `command_that_runs` (new) |
| `prompt-turn` > Act of a turn > Edit of a file | `crates/lott-tui/tests/it/prompt_turn.rs` | `edit_of_a_file` (new) |
| `prompt-turn` > Act of a turn > Open tool call of a different kind | `crates/lott-tui/tests/it/prompt_turn.rs` | `open_tool_call_of_a_different_kind` (new) |
| `configuration` > Settings > Setting of zero | `crates/lott-host/tests/it/configuration.rs` | `setting_of_zero` (new) |
| `configuration` > Settings > Output lines of a command | `crates/lott-host/tests/it/configuration.rs` | `output_lines_of_a_command` (new) |
| `shell-commands` > Output of a command > Setting for the output of a command | `crates/lott-tui/tests/it/shell_commands.rs` | `setting_for_the_output_of_a_command` (new) |
| `shell-commands` > Output of a command > Setting of the tool calls at zero | `crates/lott-tui/tests/it/shell_commands.rs` | `setting_of_the_tool_calls_at_zero` (new) |

## 2. Show the new transcript items

Part `transcript items`.

- [x] 2.1 Draw the plane and the half rows of a user message, the sticky prompt and the prompt rows of the live area from column 0 to the last column.
- [x] 2.2 Fold the thoughts by default, with `Thinking` and `Thought`, the duration and one line.
- [x] 2.3 Write the Question note, the one turn end row and the note of a request error.
- [x] 2.4 Keep the media data, show the media labels and the resource links, and add `view.open_media`.

Requirements:

- `transcript`: Look of a user message, Half rows of a user message, Time of a user message, Attachments in a user message, Plane of the sticky prompt, Thought modes, Duration of a thought, Folded thoughts, Blocks that are not text, Blocks of one message, Media data, Open a media item, Viewer actions with no target, Note of a request error
- `prompt-turn`: Note at the turn end, Time and tokens of the turn end row, Refusal in v1, Prompt that the agent did not take, Plane of the prompt rows of the live area
- `elicitation`: Note after a question
- `app-shell`: Gutter and text column
- `keymap`: Default keys of the viewer
- `configuration`: State and cache directories

Removed: `transcript`: Shown and hidden thoughts. `prompt-turn`: Turn summary.

| Scenario | Test file | Test name |
| --- | --- | --- |
| `transcript` > Look of a user message > Selected user message in the viewer | `crates/lott-tui/tests/it/transcript.rs` | `selected_user_message_in_the_viewer` (new) |
| `transcript` > Thought modes > Shown thought | `crates/lott-tui/tests/it/transcript.rs` | `shown_thought` (new) |
| `transcript` > Thought modes > Hidden thought | `crates/lott-tui/tests/it/transcript.rs` | `hidden_thought` (new) |
| `transcript` > Thought modes > Thoughts fold by default | `crates/lott-tui/tests/it/transcript.rs` | `thoughts_fold_by_default` (new) |
| `transcript` > Duration of a thought > Duration of an ended thought | `crates/lott-tui/tests/it/transcript.rs` | `duration_of_an_ended_thought` (new) |
| `transcript` > Duration of a thought > Short thought | `crates/lott-tui/tests/it/transcript.rs` | `short_thought` (new) |
| `transcript` > Duration of a thought > Long thought | `crates/lott-tui/tests/it/transcript.rs` | `long_thought` (new) |
| `transcript` > Duration of a thought > Replayed thought | `crates/lott-tui/tests/it/transcript.rs` | `replayed_thought` (new) |
| `transcript` > Folded thoughts > Thought with no text yet | `crates/lott-tui/tests/it/transcript.rs` | `thought_with_no_text_yet` (new) |
| `transcript` > Blocks that are not text > Resource link in full detail | `crates/lott-tui/tests/it/transcript.rs` | `resource_link_in_full_detail` (new) |
| `transcript` > Blocks that are not text > Media in ASCII | `crates/lott-tui/tests/it/accessibility.rs` | `media_in_ascii` (new) |
| `transcript` > Media data > Data over the limit | `crates/lott-core/tests/it/transcript.rs` | `data_over_the_limit` (new) |
| `transcript` > Open a media item > Media table | `crates/lott-tui/tests/it/viewer.rs` | `media_table` (new) |
| `transcript` > Open a media item > Open an image | `crates/lott-tui/tests/it/viewer.rs` | `open_an_image` (new) |
| `transcript` > Open a media item > Two media blocks | `crates/lott-tui/tests/it/viewer.rs` | `two_media_blocks` (new) |
| `transcript` > Open a media item > Data that lott dropped | `crates/lott-tui/tests/it/viewer.rs` | `data_that_lott_dropped` (new) |
| `transcript` > Open a media item > Type with no extension | `crates/lott-tui/tests/it/viewer.rs` | `type_with_no_extension` (new) |
| `transcript` > Open a media item > Opener that fails | `crates/lott-tui/tests/it/viewer.rs` | `opener_that_fails` (new) |
| `transcript` > Viewer actions with no target > Open media on a message with no media | `crates/lott-tui/tests/it/viewer.rs` | `open_media_on_a_message_with_no_media` (new) |
| `transcript` > Note of a request error > Error of a config option | `crates/lott/tests/agent/transcript.rs` | `error_of_a_config_option` (new) |
| `transcript` > Note of a request error > Error of a stop request | `crates/lott/tests/agent/transcript.rs` | `error_of_a_stop_request` (new) |
| `transcript` > Note of a request error > Error with no footer message | `crates/lott/tests/agent/transcript.rs` | `error_with_no_footer_message` (new) |
| `transcript` > Note of a request error > Error that already has a note | `crates/lott/tests/agent/transcript.rs` | `error_that_already_has_a_note` (new) |
| `transcript` > Note of a request error > Error with no session | `crates/lott/tests/agent/transcript.rs` | `error_with_no_session` (new) |
| `prompt-turn` > Time and tokens of the turn end row > Summary with no token use | `crates/lott-tui/tests/it/prompt_turn.rs` | `summary_with_no_token_use` (new) |
| `prompt-turn` > Time and tokens of the turn end row > Summary with token use | `crates/lott-tui/tests/it/prompt_turn.rs` | `summary_with_token_use` (new) |
| `prompt-turn` > Time and tokens of the turn end row > Summary after an interrupt | `crates/lott-tui/tests/it/prompt_turn.rs` | `summary_after_an_interrupt` (new) |
| `prompt-turn` > Time and tokens of the turn end row > Row with input tokens only | `crates/lott-tui/tests/it/prompt_turn.rs` | `row_with_input_tokens_only` (new) |
| `prompt-turn` > Time and tokens of the turn end row > Error with token use | `crates/lott-tui/tests/it/prompt_turn.rs` | `error_with_token_use` (new) |
| `elicitation` > Note after a question > Result table | `crates/lott-tui/tests/it/dialogs.rs` | `result_table` (new) |
| `elicitation` > Note after a question > No field value | `crates/lott-tui/tests/it/dialogs.rs` | `no_field_value` (new) |
| `elicitation` > Note after a question > Long question | `crates/lott-tui/tests/it/dialogs.rs` | `long_question` (new) |
| `elicitation` > Note after a question > Question that lott cannot show | `crates/lott-tui/tests/it/dialogs.rs` | `question_that_lott_cannot_show` (new) |
| `elicitation` > Note after a question > Question that the agent withdrew | `crates/lott-tui/tests/it/dialogs.rs` | `question_that_the_agent_withdrew` (new) |
| `app-shell` > Gutter and text column > Plane in the last column | `crates/lott-tui/tests/it/main_screen.rs` | `plane_in_the_last_column` (new) |

## 3. Show the new chrome, and archive the change

Part `chrome`.

- [x] 3.1 Show the act and the turn time in the status row.
- [x] 3.2 Give the viewer its title rule and the gutter, make the code-block list a sheet, and move the hints of the viewer and the dialogs to column 1.
- [x] 3.3 Show the second row of the session list, with the new keys of the local index.
- [x] 3.4 Set the planes of the fixed themes, remove the fade-in, add the skills, the audience rule, the note of ignored messages and the low priority mark.
- [x] 3.5 Check the full icon table.
- [x] 3.6 Archive the change and validate the tree.

Requirements:

- `prompt-turn`: Status row, Interrupt of a turn
- `app-shell`: Look of the live area, Column of the dialog hints, Overlays
- `transcript`: Transcript viewer, Viewer keeps its position, Copy a code block, Hints of the viewer, Audience of content
- `sessions`: Row of the session list, Local session index, Format of the local index, Second row of the session list
- `themes`: Planes of the fixed themes, No plane for code and diffs in the terminal theme, Colour roles, Fixed themes, New roles in the fixed themes
- `accessibility`: No animation
- `commands`: Slash list
- `acp-v2`: Agent commands of version 2
- `plans`: Entry priority
- `diagnostics`: Note of ignored messages, Log is not in the transcript
- `icons`: Icon set

Removed: `app-shell`: Fade in.

| Scenario | Test file | Test name |
| --- | --- | --- |
| `prompt-turn` > Status row > Status row during an interrupt | `crates/lott-tui/tests/it/prompt_turn.rs` | `status_row_during_an_interrupt` (new) |
| `app-shell` > Column of the dialog hints > Hints of the quit band | `crates/lott-tui/tests/it/main_screen.rs` | `hints_of_the_quit_band` (new) |
| `app-shell` > Column of the dialog hints > Hints of a permission band | `crates/lott-tui/tests/it/main_screen.rs` | `hints_of_a_permission_band` (new) |
| `transcript` > Transcript viewer > Gutter of the viewer | `crates/lott-tui/tests/it/viewer.rs` | `gutter_of_the_viewer` (new) |
| `transcript` > Copy a code block > Sheet of the code blocks | `crates/lott-tui/tests/it/viewer.rs` | `sheet_of_the_code_blocks` (new) |
| `transcript` > Hints of the viewer > Status row with no count | `crates/lott-tui/tests/it/viewer.rs` | `status_row_with_no_count` (new) |
| `transcript` > Audience of content > Audience table | `crates/lott-core/tests/it/transcript.rs` | `audience_table` (new) |
| `transcript` > Audience of content > Hidden tool content | `crates/lott-core/tests/it/transcript.rs` | `hidden_tool_content` (new) |
| `sessions` > Local session index > Entry after a turn | `crates/lott-host/tests/it/sessions.rs` | `entry_after_a_turn` (new) |
| `sessions` > Format of the local index > Entry with no optional keys | `crates/lott-host/tests/it/sessions.rs` | `entry_with_no_optional_keys` (new) |
| `sessions` > Second row of the session list > Session that lott opened before | `crates/lott-tui/tests/it/sessions.rs` | `session_that_lott_opened_before` (new) |
| `sessions` > Second row of the session list > Session that lott did not open | `crates/lott-tui/tests/it/sessions.rs` | `session_that_lott_did_not_open` (new) |
| `sessions` > Second row of the session list > Long first prompt | `crates/lott-tui/tests/it/sessions.rs` | `long_first_prompt` (new) |
| `themes` > Planes of the fixed themes > Plane table | `crates/lott-core/tests/it/themes.rs` | `plane_table` (new) |
| `themes` > Planes of the fixed themes > Contrast on the planes | `crates/lott-core/tests/it/themes.rs` | `contrast_on_the_planes` (new) |
| `themes` > Planes of the fixed themes > Band of a request in a fixed theme | `crates/lott-tui/tests/it/themes.rs` | `band_of_a_request_in_a_fixed_theme` (new) |
| `themes` > No plane for code and diffs in the terminal theme > Code block in the terminal theme | `crates/lott-tui/tests/it/themes.rs` | `code_block_in_the_terminal_theme` (new) |
| `commands` > Slash list > Skill in the slash list | `crates/lott-tui/tests/it/overlays.rs` | `skill_in_the_slash_list` (new) |
| `commands` > Slash list > Enter on a skill | `crates/lott-tui/tests/it/overlays.rs` | `enter_on_a_skill` (new) |
| `plans` > Entry priority > Low priority in ASCII | `crates/lott-tui/tests/it/accessibility.rs` | `low_priority_in_ascii` (new) |
| `diagnostics` > Note of ignored messages > Three ignored messages in a turn | `crates/lott/tests/agent/diagnostics.rs` | `three_ignored_messages_in_a_turn` (new) |
| `diagnostics` > Note of ignored messages > One ignored message | `crates/lott/tests/agent/diagnostics.rs` | `one_ignored_message` (new) |
| `diagnostics` > Note of ignored messages > Log action with no key | `crates/lott/tests/agent/diagnostics.rs` | `log_action_with_no_key` (new) |
| `diagnostics` > Note of ignored messages > Two turns | `crates/lott/tests/agent/diagnostics.rs` | `two_turns` (new) |
| `diagnostics` > Note of ignored messages > Messages outside a turn | `crates/lott/tests/agent/diagnostics.rs` | `messages_outside_a_turn` (new) |
| `icons` > Icon set > Icons of the new rows | `crates/lott-core/tests/it/icons.rs` | `icons_of_the_new_rows` (new) |
| `icons` > Icon set > No icon of a run | `crates/lott-core/tests/it/icons.rs` | `no_icon_of_a_run` (new) |
