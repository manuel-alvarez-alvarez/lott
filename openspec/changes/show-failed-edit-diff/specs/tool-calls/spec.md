## ADDED Requirements

### Requirement: Diff of a failed tool call
In compact detail, each diff of a failed tool call SHALL show under its folded tool row, with its path row and up to `transcript.diff_lines` lines.
When the diff has more lines, the row `… +N lines · <key> review` SHALL follow. N SHALL be the number of lines that do not show. The key SHALL be the key of `diff.review` from the key map.
The diff SHALL show dim, by `Diff of a change that did not happen`. At each other status, a folded tool row MUST NOT show a diff in compact detail.

#### Scenario: Failed edit
- **WHEN** the detail is compact and an `edit` tool call with a diff of 5 lines gets the status `failed`
- **THEN** the transcript shows the tool row and the 5 lines of the diff under it

#### Scenario: Diff longer than the limit
- **WHEN** the detail is compact, the configuration changes no key, `transcript.diff_lines` is 40 and a failed tool call has a diff of 100 lines
- **THEN** the transcript shows the first 40 lines of the diff and then `… +60 lines · F4 review`

#### Scenario: Smaller limit
- **WHEN** the detail is compact, `transcript.diff_lines` is 3 and a failed tool call has a diff of 5 lines
- **THEN** the transcript shows the first 3 lines of the diff and then a row that starts with `… +2 lines`

#### Scenario: Error text and diff
- **WHEN** the detail is compact and a failed `edit` tool call has a diff of 5 lines and then the text content `old text not found`
- **THEN** the transcript shows the 5 lines of the diff and then `old text not found` under the tool row

#### Scenario: Statuses with no diff
- **WHEN** the detail is compact and an `edit` tool call with a diff of 5 lines has a status of this table
- **THEN** the transcript shows the tool row and no line of the diff

| Status |
| --- |
| `pending` |
| `in progress` |
| `paused` |
| `completed` |
| `cancelled` |
| `stopped` |

## MODIFIED Requirements

### Requirement: Body in compact detail
In compact detail the body of a folded tool row SHALL follow the status of its tool call, as the status table tells.
A compact body MUST NOT show the locations, the raw input or the raw output, at each status.
It SHALL show a diff only for a failed tool call, by `Diff of a failed tool call`.
The `session` line SHALL show at each status, by the rule `Session content`.

#### Scenario: Compact edit
- **WHEN** the detail is compact and a completed tool call of kind `edit` has a diff of 5 lines and the location `/work/a.rs`
- **THEN** the transcript shows the tool row with `+` and `−` counts
- **AND** the transcript shows no line of the diff and not the line `a.rs` of the location

#### Scenario: Compact raw input
- **WHEN** the detail is compact and a tool call of kind `execute` has `rawInput` `{"timeout":30}`
- **THEN** the transcript does not show `timeout`

#### Scenario: Status table
- **WHEN** the detail is compact and a tool call has a status of this table
- **THEN** its folded tool row shows the body of that row

| Status | Body |
| --- | --- |
| `pending`, `in progress` or `paused` | The running output, by `Output of a tool call` |
| `failed` | The failed output, by `Output of a failed tool call`, and each diff, by `Diff of a failed tool call` |
| `completed`, `cancelled` or `stopped` | No body |

#### Scenario: Completed command
- **WHEN** the detail is compact and a completed `execute` call has a display terminal with the output lines `l1` to `l8`, and a completed `other` call follows it
- **THEN** the transcript shows the two tool rows with no row between them
- **AND** the transcript does not show `l8`

#### Scenario: Edit in progress
- **WHEN** the detail is compact and an `edit` tool call in progress has a diff of 5 lines
- **THEN** the transcript shows the tool row and no line of the diff

#### Scenario: Cancelled command
- **WHEN** the detail is compact and a cancelled `execute` call has a display terminal with the output lines `l1` to `l3`
- **THEN** the transcript shows the tool row and no output line

#### Scenario: Subagent line of a completed tool call
- **WHEN** the detail is compact and a completed tool call of kind `other` has the content item `session` for a child session with the title `Review the tests`
- **THEN** the transcript shows `→ Subagent Review the tests` under the tool row

#### Scenario: Failed edit location
- **WHEN** the detail is compact and a failed tool call of kind `edit` has a diff of 5 lines and the location `/work/a.rs`
- **THEN** the transcript shows the 5 lines of the diff under the tool row and not the line `a.rs` of the location
