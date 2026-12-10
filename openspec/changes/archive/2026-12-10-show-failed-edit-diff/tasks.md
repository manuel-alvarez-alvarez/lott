# Tasks

The one group is one code task. The code task ends with a program that works and with `just check` green.
The code task writes or updates one test for each scenario of its requirements.
It cites the scenario as [spec-workflow.md](../../../../docs/spec-workflow.md) tells.
In the test table, `(new)` marks a test that does not exist yet.
A scenario that the table does not name keeps its present test.

## 1. Cut diff of a failed tool call in compact detail

- [x] 1.1 Add the setting `transcript.diff_lines` again: an integer from 1 to 1000, with the default 40.
- [x] 1.2 In compact detail, show each diff of a failed tool call under its folded tool row, cut at `transcript.diff_lines`.
- [x] 1.3 Show the row `… +N lines · <key> review` under a cut diff, with the key of `diff.review`.
- [x] 1.4 Add the gallery scene `transcript-tool-failed-edit`.
- [x] 1.5 Archive the change, as [spec-workflow.md](../../../../docs/spec-workflow.md#archive-the-change) tells.

Requirements:

- `tool-calls`: Diff of a failed tool call, Body in compact detail
- `configuration`: Settings
- `permissions`: Diff only in the band
- `gallery`: Scenes of the group transcript

| Scenario | Test file | Test name |
| --- | --- | --- |
| `tool-calls` > Diff of a failed tool call > Failed edit | `crates/lott-core/tests/it/tool_calls.rs` | `a_failed_edit_shows_its_diff_in_compact_detail` (new) |
| `tool-calls` > Diff of a failed tool call > Diff longer than the limit | `crates/lott-core/tests/it/tool_calls.rs` | `a_long_diff_of_a_failed_edit_ends_with_the_review_row` (new) |
| `tool-calls` > Diff of a failed tool call > Smaller limit | `crates/lott-core/tests/it/tool_calls.rs` | `the_diff_of_a_failed_edit_follows_the_setting` (new) |
| `tool-calls` > Diff of a failed tool call > Error text and diff | `crates/lott-core/tests/it/tool_calls.rs` | `a_failed_edit_shows_its_diff_and_then_its_error_text` (new) |
| `tool-calls` > Diff of a failed tool call > Statuses with no diff | `crates/lott-core/tests/it/tool_calls.rs` | `an_edit_that_did_not_fail_shows_no_diff_in_compact_detail` (new) |
| `tool-calls` > Body in compact detail > Status table | `crates/lott-core/tests/it/tool_calls.rs` | `the_compact_body_follows_the_status_table` (new body of the present test) |
| `tool-calls` > Body in compact detail > Failed edit location | `crates/lott-core/tests/it/tool_calls.rs` | `a_failed_edit_shows_its_diff_and_no_location` (new) |
| `configuration` > Settings > Settings table | `crates/lott-host/tests/it/configuration.rs` | the present tests of the table, with the new row |
| `configuration` > Settings > Removed diff setting | `crates/lott-host/tests/it/configuration.rs` | `the_diff_setting_gives_no_note` (new name and new body of `the_removed_diff_setting_gives_an_unknown_setting_note`) |
| `configuration` > Settings > Diff lines from the file | `crates/lott-host/tests/it/configuration.rs` | `diff_lines_from_the_file` (new) |
| `configuration` > Settings > Diff lines out of the range | `crates/lott-host/tests/it/configuration.rs` | `diff_lines_out_of_the_range` (new) |
| `permissions` > Diff only in the band > Compact row of an edit that fails after the answer | `crates/lott-tui/tests/it/dialogs.rs` | `compact_row_of_an_edit_that_fails_after_the_answer` (new) |
| `gallery` > Scenes of the group transcript > Scene table of the group transcript | `crates/lott-tui/tests/it/gallery.rs` | the present tests of the table, with the new row |
| `gallery` > Scenes of the group transcript > Scenes that the change removed | `crates/lott-tui/tests/it/gallery.rs` | the present test, without the check of `F4 review` |
| `gallery` > Scenes of the group transcript > Review row only under a failed edit | `crates/lott-tui/tests/it/gallery.rs` | `only_the_failed_edit_scene_shows_the_review_row` (new) |
