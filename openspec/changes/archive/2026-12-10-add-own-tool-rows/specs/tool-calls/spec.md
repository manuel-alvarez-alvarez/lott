## ADDED Requirements

### Requirement: Open and fold a tool row
Each tool row SHALL be one item of the viewer. `view.toggle_item` and a click SHALL open a folded tool row and fold an opened one.
An opened tool row SHALL show its full body, by `Full detail`. A folded tool row SHALL show the body of compact detail.
A tool row SHALL start folded in compact detail and opened in full detail. A tool row with no full body SHALL have no detail.

#### Scenario: Open a completed tool row
- **WHEN** the detail is compact, the item cursor of the viewer is on the tool row of a completed `execute` call with the output lines `l1` to `l30`, and the user presses `Enter`
- **THEN** `l1` to `l30` show under the tool row, from column 6

#### Scenario: Open a read
- **WHEN** the detail is compact, the item cursor is on the tool row of a completed read with the text content `fn main() {}`, and the user presses `Enter`
- **THEN** `fn main() {}` shows under the tool row, from column 6

#### Scenario: Fold an opened tool row
- **WHEN** the detail is compact, the item cursor is on the opened tool row of a completed `execute` call with the output lines `l1` to `l30`, and the user presses `Enter`
- **THEN** the transcript shows the tool row and no output line

#### Scenario: Fold a tool row in full detail
- **WHEN** the detail is full, the item cursor is on the tool row of a completed `execute` call with the output lines `l1` to `l30`, and the user presses `Enter`
- **THEN** the transcript shows the tool row and no output line

#### Scenario: Count of the items
- **WHEN** the detail is compact, the timeline has a user message, an agent message, 2 reads, an edit and an agent message, and the item cursor is on the edit
- **THEN** the viewer counts the edit as item 5 of 6 items

#### Scenario: Tool row with no detail
- **WHEN** the configuration changes no key, the detail is compact, the item cursor is on the tool row of a completed `other` call with no content, no location and no raw data, and the user presses `Enter`
- **THEN** the transcript does not change
- **AND** the status row of the viewer does not show `Enter open`

## MODIFIED Requirements

### Requirement: Rows of a detail level
The detail of the session view SHALL select the rows of the tool calls, as the level table tells.
A scenario of a spec that names no detail level and no run row SHALL start with `transcript.detail = "compact"`.
A scenario that checks a part of a body that compact detail does not show, and names no detail level, SHALL start with full detail.

#### Scenario: Level table
- **WHEN** the agent sends a completed read and a completed edit, and the detail is a level of this table
- **THEN** the transcript shows the rows of that level

| Detail | Rows |
| --- | --- |
| `quiet` | One run row |
| `compact` | Two tool rows: the read, then the edit |
| `full` | Two tool rows, each with its full body |

#### Scenario: Default rows
- **WHEN** the configuration file is empty and the agent sends a completed edit
- **THEN** the transcript shows the run row `Edited 1 file` and no tool row

### Requirement: Row of a tool call
In compact and full detail, each tool call of every kind SHALL have its own row, as `Kinds` tells. A tool row SHALL have the kind icon in column 1, and the title and its facts from column 4.
The status icon and the duration SHALL be at the right edge. The title and the facts SHALL have the role `tool_text`.
The facts SHALL be, in this order: the diff counts, the new file fact, the exit status and the permission fact. ` · ` SHALL be before each fact. A fact that does not apply SHALL NOT show.

#### Scenario: Row with two facts
- **WHEN** the icon form is `unicode`, and a completed tool call of kind `edit` has the title `Edit src/main.rs`, one diff with 3 added lines and 1 removed line, and a duration of 2.1 seconds
- **THEN** the tool row shows `✎` in column 1 and `Edit src/main.rs · +3 −1` from column 4
- **AND** the tool row ends with `✓ 2.1s`

#### Scenario: Row with no fact
- **WHEN** a completed tool call of kind `execute` has the title `Run ls`, no diff, no terminal and a duration of 0.2 seconds
- **THEN** the tool row shows `Run ls` and ends with `✓`

#### Scenario: Row with a permission fact
- **WHEN** the user answers the permission request of an `execute` tool call with the title `rm -rf build` with an option of kind `allow_once`, and the tool call completes
- **THEN** the tool row shows `rm -rf build · allowed once`

#### Scenario: Row at the smallest screen
- **WHEN** the terminal has 40 columns and 10 rows, the icon form is `unicode`, and a completed `edit` tool call has the title `Edit src/lib.rs`, no diff and a duration of 1.2 seconds
- **THEN** the tool row has `✎` in column 1, `Edit src/lib.rs` from column 4, and `✓ 1.2s` in columns 33 to 38

#### Scenario: Reads and a search
- **WHEN** the icon form is `unicode`, and the agent sends the completed reads `Read a.rs` and `Read b.rs` and then the completed search `Search port`, with no item between them
- **THEN** the transcript shows three tool rows: `≡` with `Read a.rs`, `≡` with `Read b.rs`, and `⌕` with `Search port`
- **AND** the transcript does not show `Explored`

#### Scenario: Read in progress
- **WHEN** `ui.animations` is false and the agent sends a read with the title `Read src/parser.rs` and the status `in_progress`
- **THEN** the tool row shows `Read src/parser.rs` and ends with `●`
- **AND** the transcript does not show `Exploring`

### Requirement: Kinds
The kind of a tool call SHALL select the icon of its row, as the kind table tells. An unknown kind SHALL count as `other`.
In compact and full detail, the kind `think` SHALL show as a thought and the kind `switch_mode` as a mode switch row. Each other kind SHALL show as a tool row.

#### Scenario: Kind table
- **WHEN** the icon form is `unicode`, the detail is full and the agent sends a completed tool call with the title `Work` and a kind of this table
- **THEN** the row of the table shows the icon of the row and `Work`

| Kind | Icon | Row |
| --- | --- | --- |
| `read` | `≡` | Tool row |
| `search` | `⌕` | Tool row |
| `fetch` | `⇣` | Tool row |
| `edit` | `✎` | Tool row |
| `delete` | `⌫` | Tool row |
| `move` | `⇄` | Tool row |
| `execute` | `▷` | Tool row |
| `other` | `•` | Tool row |
| `_custom` (unknown) | `•` | Tool row |

#### Scenario: Think tool call with hidden thoughts
- **WHEN** `transcript.thoughts` is `hidden`, the detail is full and the agent sends a tool call of kind `think` with the title `Plan the steps`
- **THEN** the transcript does not show `Plan the steps`
- **AND** the transcript shows no row for that tool call

### Requirement: Full detail
In full detail the tool row of a tool call of every kind SHALL show its full body: in this order, the full title, each content item, the locations, the raw input and the raw output.
Each content item, each diff and each display terminal SHALL show all its lines.
The kinds `read`, `search` and `fetch` SHALL show the same body as the kinds `edit` and `execute`.

#### Scenario: Completed tool call in full detail
- **WHEN** the detail is full and a completed tool call of kind `other` has the text content `page body` and the location `/work/a.rs`
- **THEN** the transcript shows the tool row, then `page body`, then `a.rs`

#### Scenario: Long diff in full detail
- **WHEN** the detail is full and a tool call has a diff of 100 lines
- **THEN** the transcript shows the 100 lines and no `… +`

#### Scenario: Long output in full detail
- **WHEN** the detail is full and a completed `execute` tool call has a display terminal with the output lines `l1` to `l30`
- **THEN** the transcript shows `l1` to `l30` and no `… +`

#### Scenario: Read in full detail
- **WHEN** the detail is full, the session directory is `/work`, and a completed read with the title `Read src/main.rs` has the text content `fn main() {}` and the location `/work/src/main.rs`
- **THEN** the transcript shows the tool row, then `fn main() {}`, then `src/main.rs`

#### Scenario: Search in full detail
- **WHEN** the detail is full and a completed search has the text content `src/a.rs:3: let port = 80;` and `rawInput` `{"pattern":"port"}`
- **THEN** the transcript shows `src/a.rs:3: let port = 80;`, then `Input`, then `pattern: port`

### Requirement: Tool row that waits for the user
While a permission request of a tool call waits for the user, the row of that tool call SHALL have the bar `▌` (ASCII `|`) in column 0, with the role `attention`.
The row SHALL end with the `pending` icon and `waits for you`, with the role `attention`, and no duration. For a tool call of a run row, the row SHALL be that run row.
When the request ends, the bar SHALL go away.

#### Scenario: Waiting tool row
- **WHEN** the agent asks for the permission of a tool call of kind `execute` with the title `rm -rf build`
- **THEN** the tool row of that tool call has `▌` in column 0 and ends with `○ waits for you`

#### Scenario: Waiting read
- **WHEN** the agent sends the completed read `Read a.rs`, and then a permission request for the read `Read b.rs` opens
- **THEN** the tool row of `Read b.rs` has `▌` in column 0 and ends with `○ waits for you`
- **AND** the tool row of `Read a.rs` has no `▌` and ends with `✓`

#### Scenario: Waiting run row
- **WHEN** the detail is quiet, and the agent asks for the permission of an `execute` call that follows a completed read
- **THEN** the run row has `▌` in column 0 and ends with `○ waits for you`
- **AND** the words have `1 running`

### Requirement: Name of a tool call
The name of a tool call SHALL be the last part of the path of its first diff, or with no diff of its first location.
For an `execute` tool call it SHALL be the command of its display terminal or of its v2 `command` subject.
With none of them, the name SHALL be the title of the tool call. `lott` MUST NOT read the raw input to find a name.

#### Scenario: Edit with a location and no diff
- **WHEN** an open `edit` tool call has no diff and the location `/work/src/lib.rs`
- **THEN** the name of the tool call is `lib.rs`

#### Scenario: Read with no location
- **WHEN** a running turn has one open read, with the title `Read the docs`, no diff and no location
- **THEN** the act of the turn is `Exploring Read the docs`

### Requirement: Body of a tool row
A body SHALL be the rows that show under one tool row or one child row of a run row: its content, diffs, display terminals, `… +N lines` rows, locations, raw data and `session` line.
No cell of a body SHALL be left of column 6 (reason: it is two columns right of the title, which starts in column 4).
One empty row SHALL be above a body and one below it. Rows without a body SHALL touch. A body at the end of the rows SHALL also give the space to the next item.

#### Scenario: Body table
- **WHEN** a tool call shows a part of this table under its tool row
- **THEN** each row of that part is a row of the body, from column 6

| Part |
| --- |
| A content item, with each of its lines |
| A diff |
| A display terminal, with its header, its output and its exit line |
| A line `… +N lines` |
| The locations |
| The heading `Input` or `Output`, with its raw data |
| The `session` line |

#### Scenario: Rows with two bodies
- **WHEN** the screen has 52 columns, the icon form is `unicode`, the detail is full, the session directory is `/work`, and the agent sends these tool calls, with no location, no raw input and no raw output
- **THEN** the transcript shows these rows

| Tool call | Kind | Title | Content | Start | Final status |
| --- | --- | --- | --- | --- | --- |
| 1 | `read` | `Read src/lib.rs` | none | 0.0 s | `completed` at 0.1 s |
| 2 | `read` | `Read src/main.rs` | none | 0.1 s | `completed` at 0.2 s |
| 3 | `edit` | `Edit src/main.rs` | A diff of `/work/src/main.rs` from the lines `let a = 1;` and `let b = 2;` to `let a = 1;` and `let b = 3;` | 0.2 s | `completed` at 2.1 s |
| 4 | `execute` | `Run cargo test` | A display terminal with the command `cargo test`, the output line `test parser::column ... FAILED` and the exit code 1 | 2.1 s | `failed` at 6.1 s |

```text
 ≡  Read src/lib.rs                               ✓
 ≡  Read src/main.rs                              ✓
 ✎  Edit src/main.rs · +1 −1                 ✓ 1.9s

      1 1   let a = 1;
      2   - let b = 2;
        2 + let b = 3;

 ▷  Run cargo test · exit 1                  ✗ 4.0s

      $ cargo test
      test parser::column ... FAILED
      exit 1
```

#### Scenario: Rows that touch
- **WHEN** the detail is compact and the agent sends a completed read, a completed `other` tool call with no content and a completed `execute` tool call with no content
- **THEN** the three tool rows follow each other with no empty row between them

#### Scenario: Body at the end of the rows
- **WHEN** a tool row with a body is the last tool row before an agent message
- **THEN** exactly one empty row is between the last row of the body and the agent message

#### Scenario: Body at the smallest screen
- **WHEN** the terminal has 40 columns and 10 rows and a display terminal runs with the output line `compiling lott-core`
- **THEN** the row of the output has `compiling lott-core` from column 6
- **AND** column 39 of the row is empty

#### Scenario: Body at 16 colours
- **WHEN** `ui.theme` is `terminal`, `ui.colors` is `16`, the detail is full, and the transcript shows an edit with a diff of 3 lines
- **THEN** each row of the diff starts in column 6 or deeper
- **AND** the terminal receives no sequence that starts with `CSI 38 ; 2`, `CSI 48 ; 2`, `CSI 38 ; 5` or `CSI 48 ; 5`

#### Scenario: Body in the screen reader mode
- **WHEN** the screen reader mode runs and a tool call with the title `cargo test` fails with the output `error: 2 tests failed`
- **THEN** the line after `Tool: cargo test — failed` is `error: 2 tests failed`, with no space before it

#### Scenario: Body of a child row
- **WHEN** a shown child row of a run row has a diff
- **THEN** one empty row is above the diff, each row of the diff starts in column 6 or deeper, and one empty row is below it

### Requirement: Permission fact
After the user answers a permission request for a tool call, its row SHALL show the fact of the permission table.
With two or more requests for one tool call, the fact SHALL be that of the newest request. A tool call with no request SHALL show no such fact.

#### Scenario: Permission table
- **WHEN** a permission request of a tool call ends as in a row of this table
- **THEN** the row of the tool call shows the fact of that row

| End of the request | Fact |
| --- | --- |
| An option of kind `allow_once` | `allowed once` |
| An option of kind `allow_always` | `allowed always` |
| An option of kind `reject_once` | `rejected` |
| An option of kind `reject_always` | `rejected always` |
| The option `Ask me later` of the unknown kind `_later` | `Ask me later` |
| The outcome `cancelled` | `cancelled` |

#### Scenario: Fact of a read
- **WHEN** the user answers the permission request of a read with the title `Read a.rs` with an option of kind `allow_once`
- **THEN** the tool row of the read shows `Read a.rs · allowed once`

### Requirement: Words of a run row
The words of a run row SHALL be the segments of the segment table that count 1 or more, in its order, with `, ` between them.
The first letter SHALL be a capital letter. Each tool call SHALL count in the segment of its kind, at each status.
The explored segment SHALL be `explored` and the counts of the count table.
`N running` SHALL have the role `accent`, `N failed` the role `error`, and each other character the role `tool_text`.
Words that do not fit SHALL end with `…`.

#### Scenario: Segment table
- **WHEN** a run row has the tool calls of a row of this table
- **THEN** its words have the segment of that row

| Segment | Tool calls | Words for 1 | Words for 2 |
| --- | --- | --- | --- |
| Edits | Kind `edit` | `edited 1 file` | `edited 2 files` |
| Deletes | Kind `delete` | `deleted 1 file` | `deleted 2 files` |
| Moves | Kind `move` | `moved 1 file` | `moved 2 files` |
| Commands | Kind `execute` | `ran 1 command` | `ran 2 commands` |
| Other tools | Kinds `other`, `switch_mode` and `think`, and unknown kinds | `used 1 tool` | `used 2 tools` |
| Explored | Kinds `read`, `search` and `fetch` | `explored 1 file` | `explored 2 files` |
| Running | An open status | `1 running` | `2 running` |
| Failed | Status `failed` | `1 failed` | `2 failed` |

#### Scenario: All segments
- **WHEN** a run row has 2 edits, 3 `execute` calls, 4 reads and 1 search, one read is in progress and one `execute` call failed
- **THEN** the row shows `Edited 2 files, ran 3 commands, explored 4 files, 1 search, 1 running, 1 failed`

#### Scenario: Only reads and searches
- **WHEN** a run row has only 2 completed reads and 1 completed search
- **THEN** the row shows `Explored 2 files, 1 search`

#### Scenario: Read in progress
- **WHEN** a run row has a completed read and a read of `/work/src/parser.rs` that is in progress
- **THEN** the row shows `Explored 2 files, 1 running` and does not show `parser.rs`

#### Scenario: Roles of the segments
- **WHEN** a run row shows `Ran 2 commands, 1 running, 1 failed`
- **THEN** `1 running` has the role `accent` and `1 failed` has the role `error`
- **AND** `Ran 2 commands` and each `, ` have the role `tool_text`

#### Scenario: Words at 40 columns
- **WHEN** the screen has 40 columns and a run row has the tool calls of the scenario `All segments`
- **THEN** the words end with `…` before the status of the row

#### Scenario: Count table
- **WHEN** the detail is quiet and a run row has only the tool calls of a row of this table, each with a final status
- **THEN** the run row shows the words of that row
- **AND** a count of 0 does not show

| Tool calls | Words |
| --- | --- |
| One read | `Explored 1 file` |
| Two reads and one search | `Explored 2 files, 1 search` |
| Two reads, one search and one fetch | `Explored 2 files, 1 search, 1 page` |
| Two searches | `Explored 2 searches` |
| Three fetches | `Explored 3 pages` |

### Requirement: Status of a run row
The run row SHALL show at the right edge the status of the first row of the status table that applies, and then its duration.
The duration SHALL be the time from the first start to the last final status of its tool calls, by the rules `Duration` and `Duration format`.
While a tool call of the row is open, the duration SHALL be the elapsed time since the first start, in whole seconds.

#### Scenario: Status table
- **WHEN** the tool calls of a run row are in the case of a row of this table, and no row above it applies
- **THEN** the run row shows the status of that row

| Case | Status |
| --- | --- |
| A permission request of a tool call waits for the user | The `pending` icon and `waits for you`, with the role `attention` |
| A tool call is `in progress` | The `in progress` icon |
| A tool call is `pending` | The `pending` icon |
| A tool call is `paused` | The `paused` icon |
| A tool call is `failed` | The `failed` icon |
| A tool call is `cancelled` | The `cancelled` icon |
| A tool call is `stopped` | The `stopped` icon |
| Each tool call is `completed` | The `completed` icon |

#### Scenario: Running run row
- **WHEN** `ui.animations` is false and a run row started 3 seconds before with an `execute` call in progress
- **THEN** the row ends with `● 3s`

#### Scenario: Completed run row
- **WHEN** the first tool call of a run row started at 0 s and the last one completed at 4.3 s
- **THEN** the row ends with `✓ 4.3s`

#### Scenario: Failed tool call and no open one
- **WHEN** the icon form is `unicode` and a run row has a failed edit and a completed read
- **THEN** the row ends with `✗`

#### Scenario: Failed and open tool calls
- **WHEN** `ui.animations` is false and a run row has a failed `execute` call and a read in progress
- **THEN** the row has the status icon `●` and shows `1 failed`

### Requirement: Body in compact detail
In compact detail the body of a folded tool row SHALL follow the status of its tool call, as the status table tells.
A compact body MUST NOT show a diff, the locations, the raw input or the raw output, at each status.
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
| `failed` | The failed output, by `Output of a failed tool call` |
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

### Requirement: Output of a tool call
In compact detail, a tool call with an open status SHALL show the last `transcript.tool_output_lines` rows of each text content item and of the output of each display terminal.
For N earlier rows, the row `… +N lines` SHALL be above them. A content block that is not text SHALL show as its one display line.
These rows SHALL go away when the tool call gets a status that is not open. With the value 0, no rows SHALL show.

#### Scenario: Command that prints
- **WHEN** `transcript.tool_output_lines` is 5 and a display terminal runs and got the output lines `l1` to `l20`
- **THEN** the transcript shows `… +15 lines` and then `l16` to `l20` under the tool row of its tool call

#### Scenario: Command that ends well
- **WHEN** `transcript.tool_output_lines` is 5, and a display terminal that got the output lines `l1` to `l8` ends with the exit code 0, and its tool call gets the status `completed`
- **THEN** the transcript shows the tool row and no output line

#### Scenario: Long text content
- **WHEN** `transcript.tool_output_lines` is 5 and a tool call of kind `other` in progress has one text content item with the lines `t1` to `t12`
- **THEN** the transcript shows `… +7 lines` and then `t8` to `t12`

#### Scenario: Short text content
- **WHEN** a tool call of kind `other` in progress has one text content item with the line `ok`
- **THEN** the transcript shows `ok` under the tool row and no `… +`

#### Scenario: Setting of zero while the command runs
- **WHEN** `transcript.tool_output_lines` is 0 and a display terminal runs and got the output lines `l1` to `l8`
- **THEN** the transcript shows the tool row and no output line

#### Scenario: Setting of zero after a good end
- **WHEN** `transcript.tool_output_lines` is 0 and a tool call with a display terminal of 8 output lines gets the status `completed`
- **THEN** the transcript shows the tool row and no output line

#### Scenario: Pending and paused tool calls
- **WHEN** `transcript.tool_output_lines` is 5, and one `other` tool call is `pending` and one is `paused`, each with the text content `wait`
- **THEN** the transcript shows `wait` under each of the two tool rows

## REMOVED Requirements

### Requirement: Explored row
**Reason**: Each tool call of the kinds `read`, `search` and `fetch` now has its own tool row in compact and full detail.
**Migration**: Cite the scenarios `Reads and a search` and `Read in progress` of `Row of a tool call`.

### Requirement: Words of an Explored row
**Reason**: No Explored row remains. The run row keeps the counts in its own requirement.
**Migration**: Cite the scenario `Count table` of `Words of a run row`. The act `Exploring <name>` of `prompt-turn` stays.

### Requirement: Status of an Explored row
**Reason**: No Explored row remains. The run row keeps the status table in its own requirement.
**Migration**: Cite the scenario `Status table` of `Status of a run row`.

### Requirement: Output of an Explored row
**Reason**: A read, a search and a fetch now have the body of each other tool row.
**Migration**: Cite the scenarios of `Full detail` and of the compact body.

### Requirement: Opened Explored row
**Reason**: No Explored row remains, so no Explored row opens.
**Migration**: Cite the scenarios of `Open and fold a tool row`.

### Requirement: Updates of an Explored row
**Reason**: No Explored row remains. A new read shows its own tool row.
**Migration**: Cite the scenarios of `Row of a tool call`.

### Requirement: Tool rows in the viewer
**Reason**: The requirement named the Explored row. `Open and fold a tool row` replaces it.
**Migration**: Cite the scenarios of `Open and fold a tool row`.

### Requirement: Diff in compact detail
**Reason**: Compact detail shows no diff at any status. Full detail and an opened tool row show each diff in full.
**Migration**: Cite the scenarios `Compact edit` and `Edit in progress` of `Body in compact detail`. The setting `transcript.diff_lines` goes away.
