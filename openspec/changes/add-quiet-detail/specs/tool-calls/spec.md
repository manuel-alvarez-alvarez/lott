## ADDED Requirements

### Requirement: Rows of a detail level
The detail of the session view SHALL select the rows of the tool calls, as the level table tells.
A scenario of a spec that names no detail level and no run row SHALL start with `transcript.detail = "compact"`.

#### Scenario: Level table
- **WHEN** the agent sends a completed read and a completed edit, and the detail is a level of this table
- **THEN** the transcript shows the rows of that level

| Detail | Rows |
| --- | --- |
| `quiet` | One run row |
| `compact` | One Explored row and one tool row |
| `full` | One opened Explored row and one tool row with its full detail |

#### Scenario: Default rows
- **WHEN** the configuration file is empty and the agent sends a completed edit
- **THEN** the transcript shows the run row `Edited 1 file` and no tool row

### Requirement: Run row
In quiet detail, tool calls of every kind that follow each other in the timeline SHALL show as one run row, and one tool call alone also.
An item that shows no row SHALL NOT separate two tool calls. A row of each other item SHALL separate them.
A `think` tool call is a tool call of its run, not a thought: `transcript.thoughts` SHALL NOT change a run.
A folded run row SHALL have the folded item icon in column 1 and its words from column 4.

#### Scenario: Tool calls of more kinds
- **WHEN** the detail is quiet and the agent sends a completed edit, `execute` call, read and `other` call, with no item between them
- **THEN** the transcript shows the one row `Edited 1 file, ran 1 command, used 1 tool, explored 1 file`

#### Scenario: One tool call alone
- **WHEN** the detail is quiet and the agent sends an agent message, 1 completed `execute` tool call and an agent message
- **THEN** the transcript shows the run row `Ran 1 command` between the two messages

#### Scenario: Hidden thought between two tool calls
- **WHEN** the detail is quiet, `transcript.thoughts` is `hidden` and the agent sends a completed edit, a thought and a completed edit
- **THEN** the transcript shows the one row `Edited 2 files`

#### Scenario: Shown thought between two tool calls
- **WHEN** the detail is quiet, `transcript.thoughts` is `folded` and the agent sends a completed edit, a thought and a completed edit
- **THEN** the transcript shows the row `Edited 1 file`, the thought row and the row `Edited 1 file`, in this order

#### Scenario: Message between two tool calls
- **WHEN** the detail is quiet and the agent sends a completed read, an agent message and a completed read
- **THEN** the transcript shows two rows `Explored 1 file`, with the message between them

#### Scenario: Think tool call after an edit
- **WHEN** the detail is quiet, `transcript.thoughts` is `folded` and the agent sends a completed edit and then a completed `think` tool call
- **THEN** the transcript shows the one row `Edited 1 file, used 1 tool` and no thought row

#### Scenario: Think tool call with shown thoughts
- **WHEN** the detail is quiet, `transcript.thoughts` is `shown` and the agent sends a completed `think` tool call with the title `Plan the steps`
- **THEN** the transcript shows the run row `Used 1 tool` and does not show `Plan the steps`

#### Scenario: Hidden think tool call between two edits
- **WHEN** the detail is quiet, `transcript.thoughts` is `hidden` and the agent sends a completed edit, a `think` tool call and a completed edit
- **THEN** the transcript shows the one row `Edited 2 files, used 1 tool`
- **AND** the opened row has three child rows, the second one for the `think` call

#### Scenario: One hidden think tool call
- **WHEN** the detail is quiet, `transcript.thoughts` is `hidden` and the agent sends one completed `think` tool call between two agent messages
- **THEN** the transcript shows the run row `Used 1 tool` between the two messages

#### Scenario: Run row icon
- **WHEN** the detail is quiet, the icon form is `unicode`, then `ascii`, and the agent sends 1 completed edit
- **THEN** the run row has `▸`, then `>`, in column 1 and `Edited 1 file` from column 4

### Requirement: Words of a run row
The words of a run row SHALL be the segments of the segment table that count 1 or more, in its order, with `, ` between them.
The first letter SHALL be a capital letter. Each tool call SHALL count in the segment of its kind, at each status.
The explored segment SHALL be `explored` and the counts of `Words of an Explored row`.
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
- **THEN** the row shows `Explored 2 files, 1 search`, as an Explored row does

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

### Requirement: Status of a run row
The run row SHALL show at the right edge the status and the duration of its tool calls, by the rules `Status of an Explored row`, `Duration` and `Duration format`.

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

### Requirement: Folded run row
A folded run row SHALL show no child row, no content, no diff, no output, no terminal and no `session` line.
This SHALL also apply to a failed tool call and to a tool call that runs.

#### Scenario: Edit and command
- **WHEN** the detail is quiet and the agent sends a completed edit with a diff and a completed `execute` call with 8 output lines
- **THEN** the transcript shows the one row `Edited 1 file, ran 1 command`
- **AND** the transcript shows no line of the diff and no line of the output

#### Scenario: Failed command
- **WHEN** the detail is quiet and an `execute` call fails with the output `error: 2 tests failed`
- **THEN** the transcript shows `Ran 1 command, 1 failed` and does not show `error: 2 tests failed`

### Requirement: Opened run row
An opened run row SHALL show the open item icon in column 1, and then one child row for each of its tool calls, in the order of the timeline.
A child row SHALL be folded: the kind icon in column 4, the title and the facts from column 6, and the status and the duration at the right edge. It SHALL show no body.
The title of a `switch_mode` child row SHALL be the words of `Mode switch tool call`.
A `think` child row SHALL have the thought icon.

#### Scenario: Open a run row
- **WHEN** the icon form is `unicode`, the cursor of the viewer is on a run row of the edit `Edit src/a.rs` and the read `Read src/b.rs`, and the user presses `Enter`
- **THEN** the run row has `▾` in column 1
- **AND** the next two rows show `✎` in column 4 with `Edit src/a.rs` from column 6, and then `≡` with `Read src/b.rs`

#### Scenario: Facts of a child row
- **WHEN** an opened run row has a completed edit of a new file with 3 lines, with the title `Write src/lexer.rs`
- **THEN** the child row shows `Write src/lexer.rs · +3 −0 · new file`
- **AND** no line of the diff shows

#### Scenario: Child row at the smallest screen
- **WHEN** the terminal has 40 columns and 10 rows, the icon form is `unicode`, and an opened run row has a completed edit with the title `Edit src/lib.rs`, no diff and a duration of 1.2 seconds
- **THEN** the child row has `✎` in column 4, `Edit src/lib.rs` from column 6, and `✓ 1.2s` in columns 33 to 38

#### Scenario: Mode switch child row
- **WHEN** the icon form is `unicode`, and an opened run row has a `switch_mode` call that changed the mode from `Plan` to `Code`
- **THEN** its child row shows `◐` in column 4 and `Plan → Code` from column 6

#### Scenario: Think child row
- **WHEN** the icon form is `unicode`, and an opened run row has a `think` call with the title `Plan the steps`
- **THEN** its child row shows `∴` in column 4 and `Plan the steps` from column 6

### Requirement: Detail of a child row
A shown child row SHALL show the full detail of its tool call as a body under it, by the rules `Full detail`, `Raw input and raw output` and `Body of a tool row`. Its full title SHALL show and wrap.

#### Scenario: Show a child row
- **WHEN** the cursor of the viewer is on the child row of a completed `execute` call with 30 output lines, and the user presses `Enter`
- **THEN** the 30 lines show under the child row, from column 6

#### Scenario: Fold a child row
- **WHEN** the cursor of the viewer is on a shown child row and the user presses `Enter`
- **THEN** the child row shows no body
- **AND** the run row stays opened

### Requirement: Updates of a run row
An update of a tool call MUST NOT open a run row. The words and the status of the run row SHALL follow the update.
A new tool call directly after a run row SHALL join that row.

#### Scenario: Command that completes
- **WHEN** the detail is quiet, a run row shows `Ran 1 command, 1 running`, and the agent sends status `completed` for that call
- **THEN** the row shows `Ran 1 command` and stays folded

#### Scenario: New tool call after a run row
- **WHEN** the last item of the timeline is the row `Edited 1 file` and the agent sends a new completed edit
- **THEN** the transcript shows the one row `Edited 2 files`

#### Scenario: New tool call in an opened run row
- **WHEN** the user opened the last run row and the agent sends a new completed read
- **THEN** the run row stays opened and has one more child row, which is folded

### Requirement: Run rows in the viewer
In the viewer, each run row SHALL be one item, and each child row of an opened run row SHALL be an item.
`view.toggle_item` SHALL open or fold a run row, and show or fold the detail of a child row. The state of a child row SHALL stay while its run row is folded.
A search match in a tool call of a folded run row SHALL open the run row and the child row.

#### Scenario: Count of the items in quiet detail
- **WHEN** the timeline has a user message, an agent message, 2 reads, an edit and an agent message, the detail is quiet and the cursor is on the run row
- **THEN** the viewer counts the run row as item 3 of 4 items

#### Scenario: Child row state of a folded run
- **WHEN** the user shows the detail of a child row, folds its run row and opens it again
- **THEN** the child row shows its detail

#### Scenario: Search match in a folded run row
- **WHEN** the detail is quiet, the output of a command in a folded run row has the line `bind: port in use`, and the user searches `bind:`
- **THEN** the run row is opened, the child row shows its detail and the match has the role `match_current_background`

### Requirement: Actions on a folded run row
On a folded run row, `view.cancel_item` and `view.open_subagent` SHALL act for its tool calls, the open ones first.
`view.copy_item` SHALL copy the content of each of its tool calls. `view.open_media` SHALL show `No media here`.
On a child row, each action SHALL act on its tool call.

#### Scenario: Stop from a folded run row
- **WHEN** a folded run row has a completed read and a running `execute` call with the cancel capability, and the user presses `x`
- **THEN** `lott` sends `tool_call/cancel` for the `execute` call

#### Scenario: Copy of a folded run row
- **WHEN** a folded run row has two tool calls with the text contents `one` and `two`, and the user presses `y`
- **THEN** the clipboard holds `one` and `two`, in this order

#### Scenario: Media on a folded run row
- **WHEN** a folded run row has a tool call with an image, and the user presses `Shift+O`
- **THEN** the footer shows `No media here`

## MODIFIED Requirements

### Requirement: Row of a tool call
In compact and full detail, each tool call that is not in an Explored row and not a thought SHALL show as its own tool row: the kind icon in column 1, and the title and its facts from column 4.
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

### Requirement: Kinds
The kind of a tool call SHALL select the icon of its row, as the kind table tells. An unknown kind SHALL count as `other`.
In compact and full detail, the kinds `read`, `search` and `fetch` SHALL show in an Explored row. There, the kind `think` SHALL show as a thought and the kind `switch_mode` as a mode switch row.

#### Scenario: Kind table
- **WHEN** the icon form is `unicode`, the detail is full and the agent sends a completed tool call with the title `Work` and a kind of this table
- **THEN** the row of the table shows the icon of the row and `Work`

| Kind | Icon | Row |
| --- | --- | --- |
| `read` | `≡` | Child row of an opened Explored row |
| `search` | `⌕` | Child row of an opened Explored row |
| `fetch` | `⇣` | Child row of an opened Explored row |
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

### Requirement: Mode switch tool call
In compact and full detail, a tool call of kind `switch_mode` SHALL show the mode switch icon in column 1 and, from column 4, the name of the mode before the tool call, ` → ` (ASCII ` -> `) and the name of the new mode.
The new mode SHALL be the mode of the first mode update of the session after the tool call started. Until then, the row SHALL show the old name and ` →`.
`session-config` owns the mode names. The status and the duration SHALL be at the right edge.

#### Scenario: Mode switch with an update
- **WHEN** the icon form is `unicode`, the mode is `Plan`, the agent sends a tool call of kind `switch_mode`, then a mode update to `Code`, then the status `completed`
- **THEN** the row shows `◐` in column 1 and `Plan → Code` from column 4

#### Scenario: Mode switch before the update
- **WHEN** the mode is `Plan` and the agent sends a tool call of kind `switch_mode` and no mode update
- **THEN** the row shows `Plan →`

#### Scenario: Mode switch in ASCII
- **WHEN** `ui.ascii` is true, the mode is `Plan`, and a `switch_mode` tool call is followed by a mode update to `Code`
- **THEN** the row shows `%` in column 1 and `Plan -> Code` from column 4

### Requirement: Think tool call
In compact and full detail, a `think` tool call SHALL show as a thought, by the rules of `transcript`, and SHALL follow the thoughts mode.
The first line of the thought SHALL be the title of the tool call. Its full text SHALL be the title and then the text content items.
The thought SHALL stream while the tool call is open. Its duration SHALL be the time of the tool call by the rule `Duration`, in the form of `Duration of a thought` of `transcript`.

#### Scenario: Folded think tool call
- **WHEN** the thoughts mode is `folded` and the agent sends a tool call of kind `think` with the title `Plan the steps`, which completes after 2.1 seconds
- **THEN** the transcript shows the thought row `Thought 2s · Plan the steps`
- **AND** the transcript shows no tool row for that tool call

#### Scenario: Long think tool call
- **WHEN** the thoughts mode is `folded` and a tool call of kind `think` with the title `Plan the steps` completes after 65.4 seconds
- **THEN** the transcript shows the thought row `Thought 1m 05s · Plan the steps`

#### Scenario: Shown think tool call
- **WHEN** the thoughts mode is `shown` and a tool call of kind `think` has the title `Plan the steps` and the text content `Read the parser first`
- **THEN** the thought card shows `Plan the steps` and `Read the parser first`

### Requirement: Explored row
In compact and full detail, tool calls of the kinds `read`, `search` and `fetch` that follow each other in the timeline SHALL show as one Explored row.
An item that shows no row SHALL NOT separate two of these tool calls. A row of each other item SHALL separate them.
One such tool call alone SHALL also show as an Explored row.
The row SHALL have the Explored icon in column 1, its words from column 4, and its status and duration at the right edge.

#### Scenario: Reads and a search
- **WHEN** the agent sends 2 completed tool calls of kind `read` and then 1 completed tool call of kind `search`, with no item between them
- **THEN** the transcript shows the one row `Explored 2 files, 1 search`

#### Scenario: One read alone
- **WHEN** the agent sends an agent message, 1 completed tool call of kind `read` with the title `Read a.txt`, and an agent message
- **THEN** the transcript shows the Explored row `Explored 1 file`

#### Scenario: Hidden thought between two reads
- **WHEN** `transcript.thoughts` is `hidden` and the agent sends a completed read, a thought and a completed read
- **THEN** the transcript shows the one row `Explored 2 files`

#### Scenario: Shown thought between two reads
- **WHEN** `transcript.thoughts` is `shown` and the agent sends a completed read, a thought and a completed read
- **THEN** the transcript shows two rows `Explored 1 file`, with the thought between them

#### Scenario: Edit between two reads
- **WHEN** the agent sends a completed read, a completed edit and a completed read
- **THEN** the transcript shows the row `Explored 1 file`, the tool row of the edit and the row `Explored 1 file`, in this order

#### Scenario: Explored icon
- **WHEN** the icon form is `unicode` and the agent sends 1 completed read
- **THEN** the Explored row has `⌕` in column 1 and `Explored 1 file` from column 4

### Requirement: Output of a failed tool call
In compact detail, a failed tool call SHALL show the last `transcript.failed_output_lines` rows of each text content item and of the output of each display terminal.
For N earlier rows, the row `… +N lines` SHALL be above them. The reason for the larger cap is that the fault of a command is often in its last rows.
This rule SHALL apply at each value of `transcript.tool_output_lines`.

#### Scenario: Long error text
- **WHEN** `transcript.failed_output_lines` is 20 and a failed tool call has one text content item with the lines `e1` to `e30`
- **THEN** the transcript shows `… +10 lines` and then `e11` to `e30`

#### Scenario: Failed command
- **WHEN** `transcript.failed_output_lines` is 20 and a failed tool call has a display terminal with the output lines `l1` to `l30` and the exit code 1
- **THEN** the transcript shows `… +10 lines` and then `l11` to `l30`

#### Scenario: Short error text
- **WHEN** a failed tool call has one text content item with the line `Permission denied: rm`
- **THEN** the transcript shows `Permission denied: rm` under the tool row and no `… +`

#### Scenario: Failure with the setting of zero
- **WHEN** `transcript.tool_output_lines` is 0 and a failed tool call has a display terminal with the output lines `l1` to `l3`
- **THEN** the transcript shows `l1` to `l3` under the tool row

### Requirement: Tool row that waits for the user
While a permission request of a tool call waits for the user, the row of that tool call SHALL have the bar `▌` (ASCII `|`) in column 0, with the role `attention`.
The row SHALL end with the `pending` icon and `waits for you`, with the role `attention`, and no duration. For a tool call of an Explored row or of a run row, the row SHALL be that row.
When the request ends, the bar SHALL go away.

#### Scenario: Waiting tool row
- **WHEN** the agent asks for the permission of a tool call of kind `execute` with the title `rm -rf build`
- **THEN** the tool row of that tool call has `▌` in column 0 and ends with `○ waits for you`

#### Scenario: Waiting read
- **WHEN** an Explored row has a completed read, and a permission request for a second read of that row opens
- **THEN** the Explored row has `▌` in column 0 and ends with `○ waits for you`

#### Scenario: Waiting run row
- **WHEN** the detail is quiet, and the agent asks for the permission of an `execute` call that follows a completed read
- **THEN** the run row has `▌` in column 0 and ends with `○ waits for you`
- **AND** the words have `1 running`

### Requirement: Body of a tool row
A body SHALL be the rows that show under one tool row, one Explored row or one child row of a run row: its content, diffs, display terminals, `… +N lines` rows, locations, raw data and `session` line.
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
 ▾  Explored 2 files                              ✓
    ≡ Read src/lib.rs                             ✓
    ≡ Read src/main.rs                            ✓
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
- **THEN** the Explored row and the two tool rows follow each other with no empty row between them

#### Scenario: Body at the end of the rows
- **WHEN** a tool row with a body is the last tool row before an agent message
- **THEN** exactly one empty row is between the last row of the body and the agent message

#### Scenario: Body at the smallest screen
- **WHEN** the terminal has 40 columns and 10 rows and a display terminal runs with the output line `compiling lott-core`
- **THEN** the row of the output has `compiling lott-core` from column 6
- **AND** column 39 of the row is empty

#### Scenario: Body at 16 colours
- **WHEN** `ui.theme` is `terminal`, `ui.colors` is `16`, and the transcript shows an edit with a diff of 3 lines
- **THEN** each row of the diff starts in column 6 or deeper
- **AND** the terminal receives no sequence that starts with `CSI 38 ; 2`, `CSI 48 ; 2`, `CSI 38 ; 5` or `CSI 48 ; 5`

#### Scenario: Body in the screen reader mode
- **WHEN** the screen reader mode runs and a tool call with the title `cargo test` fails with the output `error: 2 tests failed`
- **THEN** the line after `Tool: cargo test — failed` is `error: 2 tests failed`, with no space before it

#### Scenario: Body of a child row
- **WHEN** a shown child row of a run row has a diff
- **THEN** one empty row is above the diff, each row of the diff starts in column 6 or deeper, and one empty row is below it
