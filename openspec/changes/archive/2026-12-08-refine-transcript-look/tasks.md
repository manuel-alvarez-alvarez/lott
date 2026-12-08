# Tasks

Each group is one code task. Each code task ends with a program that works and with `just check` green.
Each code task writes or updates one test for each scenario of its requirements, and cites the scenario as [spec-workflow.md](../../../../docs/spec-workflow.md) tells.
Each requirement of the delta specs is in one group only.
In the test tables, `(new)` marks a test that does not exist yet. A scenario that the table does not name keeps its present test, which the task updates.

## 1. Show the user message as a block

- [x] 1.1 Draw the plane of a user message from column 1 to the column before the last, with its icon, text, attachments and time on it.
- [x] 1.2 Draw the half rows, and their empty form in ASCII and with no colour.
- [x] 1.3 Draw the sticky prompt, the sending row and the queue rows on the plane, with no half row.

Requirements:

- `transcript`: Look of a user message, Half rows of a user message, Attachments in a user message, Time of a user message, Plane of the sticky prompt, Space between items
- `prompt-turn`: Queue rows, Prompt that waits for the agent, Plane of the prompt rows of the live area

| Scenario | Test file | Test name |
| --- | --- | --- |
| `transcript` > Look of a user message > Plane under each row of a wrapped message | `crates/lott-tui/tests/transcript.rs` | `the_plane_is_under_each_row_of_a_wrapped_message` (new) |
| `transcript` > Look of a user message > Block at the smallest screen | `crates/lott-tui/tests/transcript.rs` | `the_block_fits_the_smallest_screen` (new) |
| `transcript` > Look of a user message > Block at 16 colours | `crates/lott-tui/tests/themes.rs` | `the_block_uses_only_ansi_colours_at_16_colours` (new) |
| `transcript` > Look of a user message > Block with no colour | `crates/lott-tui/tests/themes.rs` | `the_block_has_no_plane_and_bold_text_with_no_colour` (new) |
| `transcript` > Attachments in a user message > Attachments on the plane | `crates/lott-tui/tests/transcript.rs` | `the_attachments_are_on_the_plane` (new) |
| `transcript` > Time of a user message > Time on the plane | `crates/lott-tui/tests/transcript.rs` | `the_time_is_on_the_plane` (new) |
| `transcript` > Plane of the sticky prompt > Sticky row on the plane | `crates/lott-tui/tests/transcript.rs` | `the_sticky_row_is_on_the_plane_with_no_half_row` (new) |
| `transcript` > Plane of the sticky prompt > Sticky row at the smallest screen | `crates/lott-tui/tests/transcript.rs` | `the_sticky_row_fits_the_smallest_screen` (new) |
| `transcript` > Space between items > User message between two agent messages | `crates/lott-tui/tests/transcript.rs` | `the_half_rows_take_the_place_of_the_empty_rows` (new) |
| `transcript` > Space between items > User message after a body | `crates/lott-tui/tests/transcript.rs` | `the_half_row_follows_a_body_with_no_empty_row` (new) |
| `transcript` > Half rows of a user message > Block at 60 columns | `crates/lott-tui/tests/transcript.rs` | `the_block_at_60_columns_matches_the_sketch` (new) |
| `transcript` > Half rows of a user message > Half rows at the smallest screen | `crates/lott-tui/tests/transcript.rs` | `the_half_rows_fit_the_smallest_screen` (new) |
| `transcript` > Half rows of a user message > Half rows at 16 colours | `crates/lott-tui/tests/themes.rs` | `the_half_rows_use_the_ansi_plane_colour` (new) |
| `transcript` > Half rows of a user message > Half rows with no colour | `crates/lott-tui/tests/themes.rs` | `the_half_rows_are_empty_rows_with_no_colour` (new) |
| `transcript` > Half rows of a user message > Half rows in ASCII | `crates/lott-tui/tests/accessibility.rs` | `the_half_rows_are_empty_rows_in_ascii` (new) |
| `transcript` > Half rows of a user message > Block in the screen reader mode | `crates/lott-tui/tests/screen_reader.rs` | `the_screen_reader_mode_prints_no_half_row` (new) |
| `prompt-turn` > Plane of the prompt rows of the live area > Queue rows on the plane | `crates/lott-tui/tests/prompt_turn.rs` | `the_queue_rows_are_on_the_plane` (new) |
| `prompt-turn` > Plane of the prompt rows of the live area > Sending row on the plane | `crates/lott-tui/tests/prompt_turn.rs` | `the_sending_row_is_on_the_plane` (new) |
| `prompt-turn` > Plane of the prompt rows of the live area > Queue rows at the smallest screen | `crates/lott-tui/tests/prompt_turn.rs` | `the_queue_rows_fit_the_smallest_screen` (new) |
| `prompt-turn` > Plane of the prompt rows of the live area > Queue rows at 16 colours | `crates/lott-tui/tests/themes.rs` | `the_queue_rows_use_only_ansi_colours_at_16_colours` (new) |
| `prompt-turn` > Plane of the prompt rows of the live area > Queue rows with no colour | `crates/lott-tui/tests/themes.rs` | `the_queue_rows_have_no_plane_with_no_colour` (new) |
| `prompt-turn` > Plane of the prompt rows of the live area > Queue in the screen reader mode | `crates/lott-tui/tests/screen_reader.rs` | `the_screen_reader_mode_prints_no_half_row_for_the_queue` (new) |

## 2. Show an opened run without the hairline, and archive the change

- [x] 2.1 Draw a tool row with its kind icon in column 4 and its title from column 6, with no hairline.
- [x] 2.2 Draw each body from column 6, with one empty row above it and one below it, under a tool row and under a folded run row.
- [x] 2.3 Archive the change and validate the tree.

Requirements:

- `tool-calls`: Opened run, Body of a tool call, Compact detail
- `accessibility`: ASCII symbols

| Scenario | Test file | Test name |
| --- | --- | --- |
| `tool-calls` > Opened run > Opened run at the smallest screen | `crates/lott-tui/tests/viewer.rs` | `the_opened_run_fits_the_smallest_screen` (new) |
| `tool-calls` > Opened run > Opened run in ASCII | `crates/lott-tui/tests/accessibility.rs` | `the_opened_run_has_no_hairline_in_ascii` (new) |
| `tool-calls` > Body of a tool call > Body table | `crates/lott-tui/tests/transcript.rs` | `each_part_of_the_body_table_starts_in_column_6` (new) |
| `tool-calls` > Body of a tool call > Opened run with two bodies | `crates/lott-tui/tests/viewer.rs` | `the_opened_run_matches_the_sketch` (new) |
| `tool-calls` > Body of a tool call > Tool rows that touch | `crates/lott-tui/tests/viewer.rs` | `the_tool_rows_without_a_body_touch` (new) |
| `tool-calls` > Body of a tool call > Body under a folded run | `crates/lott-tui/tests/transcript.rs` | `the_body_under_a_folded_run_has_empty_rows_around_it` (new) |
| `tool-calls` > Body of a tool call > Body at the end of a run | `crates/lott-tui/tests/transcript.rs` | `one_empty_row_follows_the_body_at_the_end_of_a_run` (new) |
| `tool-calls` > Body of a tool call > Body at the smallest screen | `crates/lott-tui/tests/transcript.rs` | `the_body_fits_the_smallest_screen` (new) |
| `tool-calls` > Body of a tool call > Body at 16 colours | `crates/lott-tui/tests/themes.rs` | `the_body_uses_only_ansi_colours_at_16_colours` (new) |
| `tool-calls` > Body of a tool call > Body in the screen reader mode | `crates/lott-tui/tests/screen_reader.rs` | `the_screen_reader_mode_prints_the_body_with_no_indent` (new) |
