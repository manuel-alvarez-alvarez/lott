## ADDED Requirements

### Requirement: Explored row
Tool calls of the kinds `read`, `search` and `fetch` that follow each other in the timeline SHALL show as one Explored row.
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

### Requirement: Words of an Explored row
When each tool call of the row has a final status or `stopped`, the words SHALL be `Explored` and the counts, with `, ` between them, in the role `tool_text`.
The counts SHALL be the reads as files, the searches, and the fetches as pages, in this order. A count of 0 SHALL NOT show.
While a tool call is open, the words SHALL be `Exploring` and the name of the newest open tool call, in the role `text`.
Words that do not fit SHALL end with `…`.

#### Scenario: Count table
- **WHEN** an Explored row has the tool calls of a row of this table, each with a final status
- **THEN** the row shows the words of that row

| Tool calls | Words |
| --- | --- |
| One read | `Explored 1 file` |
| Two reads and one search | `Explored 2 files, 1 search` |
| Two reads, one search and one fetch | `Explored 2 files, 1 search, 1 page` |
| Two searches | `Explored 2 searches` |
| Three fetches | `Explored 3 pages` |

#### Scenario: Open read
- **WHEN** an Explored row has a completed read and a read of `/work/src/parser.rs` that is in progress
- **THEN** the row shows `Exploring parser.rs`
- **AND** `Exploring parser.rs` has the role `text`

#### Scenario: Words at 40 columns
- **WHEN** the screen has 40 columns and an open read has a name of 60 characters
- **THEN** the Explored row shows `Exploring`, the start of the name and `…` before its status

### Requirement: Status of an Explored row
The Explored row SHALL show at the right edge the status of the first row of the status table that applies, and then its duration.
The duration SHALL be the time from the first start to the last final status of its tool calls, by the rules `Duration` and `Duration format`.
While a tool call of the row is open, the duration SHALL be the elapsed time since the first start, in whole seconds.

#### Scenario: Status table
- **WHEN** the tool calls of an Explored row are in the case of a row of this table, and no row above it applies
- **THEN** the row shows the status of that row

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

#### Scenario: Explored row in progress
- **WHEN** `ui.animations` is false and an Explored row started 3 seconds before with a read in progress
- **THEN** the row ends with `● 3s`

#### Scenario: Completed Explored row
- **WHEN** the first read of an Explored row started at 0 s and the last one completed at 4.3 s
- **THEN** the row ends with `✓ 4.3s`

#### Scenario: Failed read in an Explored row
- **WHEN** the agent sends 2 completed reads, 1 failed read with the text content `No such file` and 2 completed reads
- **THEN** the transcript shows the one row `Explored 5 files` with the status icon `✗`
- **AND** the row under it is empty, and the row under that row shows `No such file` from column 6

### Requirement: Output of an Explored row
An Explored row SHALL show no content, no diff and no output of its tool calls.
The one exception SHALL be a failed tool call: its content SHALL show as a body under the Explored row, by the rule `Output of a failed tool call`.

#### Scenario: Completed read with text
- **WHEN** the detail is compact and a completed tool call of kind `fetch` has the text content `page body`
- **THEN** the transcript shows the row `Explored 1 page`
- **AND** the transcript does not show `page body`

#### Scenario: Read in full detail
- **WHEN** the detail is full and a completed read has the text content `fn main() {}`
- **THEN** the transcript does not show `fn main() {}`

### Requirement: Opened Explored row
An opened Explored row SHALL show the open item icon in column 1, and then one child row for each of its tool calls, in the order of the timeline.
A child row SHALL have the kind icon in column 4, the title from column 6, and its status and duration at the right edge. A child row SHALL show no body.
In full detail each Explored row SHALL show opened.

#### Scenario: Explored row opened with Enter
- **WHEN** the icon form is `unicode`, the item cursor of the viewer is on an Explored row of a read of `src/parser.rs` and a search, and the user presses `Enter`
- **THEN** the row has `▾` in column 1
- **AND** the next two rows show `≡ Read src/parser.rs` and `⌕ ` and the title of the search, from column 4

#### Scenario: Child row at the smallest screen
- **WHEN** the terminal has 40 columns and 10 rows, the icon form is `unicode`, and an opened Explored row has a completed read with the title `Read src/lib.rs` and a duration of 1.2 seconds
- **THEN** the child row has `≡` in column 4, `Read src/lib.rs` from column 6, and `✓ 1.2s` in columns 33 to 38

#### Scenario: Child row in ASCII
- **WHEN** `ui.ascii` is true and an opened Explored row has a completed read with the title `Read a.txt`
- **THEN** the child row has `r` in column 4 and `Read a.txt` from column 6

### Requirement: Updates of an Explored row
An update for a tool call of an Explored row MUST NOT open the row. The words and the status of the row SHALL follow the update.
A new tool call of the kind `read`, `search` or `fetch` directly after an Explored row SHALL join that row.

#### Scenario: Read that completes
- **WHEN** an Explored row has 2 completed reads and 1 read of `/work/c.rs` in progress, the row shows `Exploring c.rs`, and the agent sends status `completed` for that read
- **THEN** the transcript shows the one row `Explored 3 files`

#### Scenario: New read after an Explored row
- **WHEN** the last item of the timeline is the row `Explored 2 files` and the agent sends a new completed read
- **THEN** the transcript shows the one row `Explored 3 files`

### Requirement: Tool row that waits for the user
While a permission request of a tool call waits for the user, the row of that tool call SHALL have the bar `▌` (ASCII `|`) in column 0, with the role `attention`.
The row SHALL end with the `pending` icon and `waits for you`, with the role `attention`, and no duration. For a tool call of an Explored row, the row SHALL be the Explored row.
When the request ends, the bar SHALL go away.

#### Scenario: Waiting tool row
- **WHEN** the agent asks for the permission of a tool call of kind `execute` with the title `rm -rf build`
- **THEN** the tool row of that tool call has `▌` in column 0 and ends with `○ waits for you`

#### Scenario: Waiting read
- **WHEN** an Explored row has a completed read, and a permission request for a second read of that row opens
- **THEN** the Explored row has `▌` in column 0 and ends with `○ waits for you`

### Requirement: Tool rows in the viewer
In the viewer, each tool row SHALL be one item, and each Explored row SHALL be one item.
`view.toggle_item` on an Explored row SHALL open or fold it. The child rows of an opened Explored row SHALL be items of the viewer.
`view.toggle_item` on a tool row SHALL show or fold the full detail of that tool call. The Explored row SHALL fold again after `transcript.detail_toggle`.

#### Scenario: Open an Explored row
- **WHEN** the item cursor of the viewer is on the row `Explored 2 files` and the user presses `Enter`
- **THEN** the viewer shows the Explored row and under it the two child rows of the reads

#### Scenario: Count of the items
- **WHEN** the timeline has a user message, an agent message, an Explored row of 2 reads, the tool row of an edit and an agent message, and the item cursor is on the edit
- **THEN** the viewer counts the edit as item 4 of 5 items

### Requirement: Name of a tool call
The name of a tool call SHALL be the last part of the path of its first diff, or with no diff of its first location.
For an `execute` tool call it SHALL be the command of its display terminal or of its v2 `command` subject.
With none of them, the name SHALL be the title of the tool call. `lott` MUST NOT read the raw input to find a name.

#### Scenario: Edit with a location and no diff
- **WHEN** an open `edit` tool call has no diff and the location `/work/src/lib.rs`
- **THEN** the name of the tool call is `lib.rs`

#### Scenario: Read with no location
- **WHEN** an open read has the title `Read the docs`, no diff and no location
- **THEN** the Explored row shows `Exploring Read the docs`

### Requirement: Body of a tool row
A body SHALL be the rows that show under one tool row or under one Explored row: its content, diffs, display terminals, `… +N lines` rows, locations, raw data and `session` line.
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

### Requirement: Body in compact detail
In compact detail a tool row SHALL show as its body: its output by `Output of a tool call`, each diff by `Diff in compact detail`, and its `session` line.
The locations, the raw input and the raw output SHALL NOT show in compact detail.

#### Scenario: Compact edit
- **WHEN** the detail is compact and a completed tool call of kind `edit` has a diff of 5 lines and the location `/work/a.rs`
- **THEN** the transcript shows the tool row with `+` and `−` counts and the 5 lines of the diff under it
- **AND** the transcript does not show the line `a.rs` of the location

#### Scenario: Compact raw input
- **WHEN** the detail is compact and a tool call of kind `execute` has `rawInput` `{"timeout":30}`
- **THEN** the transcript does not show `timeout`

### Requirement: Output of a tool call
A tool row SHALL show the last `transcript.tool_output_lines` rows of each text content item and of the output of each display terminal.
The rows SHALL show while the tool call runs and SHALL stay after it ends. For N earlier rows, the row `… +N lines` SHALL be above them.
With the value 0, output SHALL show only while the tool call is open, as its last 5 rows (reason: the default of the setting), and after a failure.
A content block that is not text SHALL show as its one display line.

#### Scenario: Command that prints
- **WHEN** `transcript.tool_output_lines` is 5 and a display terminal runs and got the output lines `l1` to `l20`
- **THEN** the transcript shows `… +15 lines` and then `l16` to `l20` under the tool row of its tool call

#### Scenario: Command that ends well
- **WHEN** `transcript.tool_output_lines` is 5, and a display terminal that got the output lines `l1` to `l8` ends with the exit code 0, and its tool call gets the status `completed`
- **THEN** the transcript shows `… +3 lines` and then `l4` to `l8` under the tool row

#### Scenario: Long text content
- **WHEN** `transcript.tool_output_lines` is 5 and a completed tool call of kind `other` has one text content item with the lines `t1` to `t12`
- **THEN** the transcript shows `… +7 lines` and then `t8` to `t12`

#### Scenario: Short text content
- **WHEN** a completed tool call of kind `other` has one text content item with the line `ok`
- **THEN** the transcript shows `ok` under the tool row and no `… +`

#### Scenario: Setting of zero while the command runs
- **WHEN** `transcript.tool_output_lines` is 0 and a display terminal runs and got the output lines `l1` to `l8`
- **THEN** the transcript shows `… +3 lines` and then `l4` to `l8`

#### Scenario: Setting of zero after a good end
- **WHEN** `transcript.tool_output_lines` is 0 and a tool call with a display terminal of 8 output lines gets the status `completed`
- **THEN** the transcript shows the tool row and no output line

### Requirement: Output of a failed tool call
A failed tool call SHALL show the last `transcript.failed_output_lines` rows of each text content item and of the output of each display terminal.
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

### Requirement: Think tool call
A tool call of kind `think` SHALL show as a thought, by the thought rules of the capability `transcript`, and SHALL follow the thoughts mode.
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

### Requirement: Mode switch tool call
A tool call of kind `switch_mode` SHALL show the mode switch icon in column 1 and, from column 4, the name of the mode before the tool call, ` → ` (ASCII ` -> `) and the name of the new mode.
The new mode SHALL be the mode of the first mode update of the session after the tool call started. Until that update arrives, the row SHALL show the old name and ` →`.
The capability `session-config` owns the names of the modes. The status and the duration SHALL be at the right edge.

#### Scenario: Mode switch with an update
- **WHEN** the icon form is `unicode`, the mode is `Plan`, the agent sends a tool call of kind `switch_mode`, then a mode update to `Code`, then the status `completed`
- **THEN** the row shows `◐` in column 1 and `Plan → Code` from column 4

#### Scenario: Mode switch before the update
- **WHEN** the mode is `Plan` and the agent sends a tool call of kind `switch_mode` and no mode update
- **THEN** the row shows `Plan →`

#### Scenario: Mode switch in ASCII
- **WHEN** `ui.ascii` is true, the mode is `Plan`, and a `switch_mode` tool call is followed by a mode update to `Code`
- **THEN** the row shows `%` in column 1 and `Plan -> Code` from column 4

### Requirement: Permission fact
After the user answers a permission request for a tool call, its row SHALL show the fact of the permission table.
With two or more requests for one tool call, the fact SHALL be that of the newest request. A tool call with no request SHALL show no such fact.
For a tool call of an Explored row, the fact SHALL show on its child row, and not on the Explored row.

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
- **WHEN** the user answers the permission request of a read with an option of kind `allow_once`, and the Explored row of the read is opened
- **THEN** the child row of the read shows `allowed once`
- **AND** the Explored row does not show `allowed once`

### Requirement: New file fact
A tool row SHALL show the fact `new file` after the diff counts when the file of its diff is new and the path row of that diff does not show, by the rule `Header of a diff`.
When the path row shows, it SHALL keep its mark `(new file)`, and the tool row SHALL NOT show the fact.

#### Scenario: New file named by the title
- **WHEN** the icon form is `unicode`, the session directory is `/work`, and a completed tool call of kind `edit` has the title `Write src/lexer.rs` and a diff with the `path` `/work/src/lexer.rs`, `oldText` `null` and 3 added lines
- **THEN** the tool row shows `Write src/lexer.rs · +3 −0 · new file` from column 4
- **AND** the diff shows no path row

#### Scenario: New file with a path row
- **WHEN** the session directory is `/work` and a completed tool call of kind `edit` has the title `Write` and a diff with the `path` `/work/notes.txt`, `oldText` `null` and 2 added lines
- **THEN** the diff shows the path row `notes.txt (new file)`
- **AND** the tool row does not show `new file`

## MODIFIED Requirements

### Requirement: Row of a tool call
Each tool call that is not in an Explored row and not a thought SHALL show as its own tool row: the kind icon in column 1, and the title and its facts from column 4.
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

### Requirement: Title
The title SHALL show as agent text.
In compact detail the title SHALL be one line. A line break SHALL show as a space. A title that does not fit in the row SHALL end with `…`, and the facts SHALL still show.
In full detail the full title SHALL show and SHALL wrap.
An empty title SHALL show the name of the tool. With no name it SHALL show `Tool call`.

#### Scenario: Long title in compact detail
- **WHEN** the screen is 40 columns wide and a completed tool call of kind `edit` has a title of 100 characters and the fact `+3 −1`
- **THEN** the tool call shows on one row that has `… · +3 −1` before its status icon

#### Scenario: Long title in full detail
- **WHEN** the detail is full and a tool call of kind `execute` has a title of 100 characters at a text width of 40 columns
- **THEN** the title shows on 3 rows or more with no `…`

#### Scenario: Empty title
- **WHEN** the detail is full and the agent sends `tool_call` with `title` ``, `kind` `execute` and `name` `run_shell`
- **THEN** the tool row shows `run_shell`

#### Scenario: No title and no name
- **WHEN** the detail is full and the agent sends `tool_call_update` for a new ID with only `status` `in_progress`
- **THEN** the tool row shows `Tool call`

### Requirement: Kinds
The kind of a tool call SHALL select the icon of its row, as the kind table tells. An unknown kind SHALL count as `other`.
The kinds `read`, `search` and `fetch` SHALL show in an Explored row. The kind `think` SHALL show as a thought. The kind `switch_mode` SHALL show as a mode switch row.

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

### Requirement: Diff in compact detail
In compact detail each diff SHALL show under its tool row, with its path row and up to `transcript.diff_lines` lines.
When the diff has more lines, the row `… +N lines · <key> review` SHALL follow. N SHALL be the number of lines that do not show. The key SHALL be the key of `diff.review` from the key map.
A diff SHALL show for each status of the tool call.

#### Scenario: Diff longer than the limit
- **WHEN** the configuration changes no key, `transcript.diff_lines` is 40 and a tool call has a diff of 100 lines
- **THEN** the transcript shows the first 40 lines of the diff and then `… +60 lines · F4 review`

#### Scenario: Diff of a pending tool call
- **WHEN** a tool call with the status `pending` has a diff of 5 lines
- **THEN** the transcript shows the 5 lines of the diff under the tool row

### Requirement: Full detail
In full detail each tool row SHALL show, in this order: the full title, each content item, the locations, the raw input and the raw output.
Each content item, each diff and each display terminal SHALL show all its lines.
Each Explored row SHALL show opened, by the rule `Opened Explored row`.

#### Scenario: Completed tool call in full detail
- **WHEN** the detail is full and a completed tool call of kind `other` has the text content `page body` and the location `/work/a.rs`
- **THEN** the transcript shows the tool row, then `page body`, then `a.rs`

#### Scenario: Long diff in full detail
- **WHEN** the detail is full and a tool call has a diff of 100 lines
- **THEN** the transcript shows the 100 lines and no `… +`

#### Scenario: Long output in full detail
- **WHEN** the detail is full and a completed `execute` tool call has a display terminal with the output lines `l1` to `l30`
- **THEN** the transcript shows `l1` to `l30` and no `… +`

### Requirement: Raw input and raw output
In full detail the raw input SHALL show under the heading `Input`, and the raw output under `Output`. A raw value that the agent did not give SHALL show no heading.
A raw input object SHALL show one row `<key>: <value>` for each member. An object or a list as a value SHALL show as indented JSON under `<key>:`.
Each other raw value SHALL show as JSON with 2 spaces of indent. `lott` SHALL cut each at 100 lines with `… +N lines`, because raw data can be megabytes.

#### Scenario: Small raw input
- **WHEN** the detail is full and a tool call has `rawInput` `{"path":"a.txt"}` and no `rawOutput`
- **THEN** the transcript shows the lines `Input` and `path: a.txt`
- **AND** the transcript shows no `Output` heading

#### Scenario: Large raw output
- **WHEN** the detail is full and the `rawOutput` of a tool call has 500 lines as indented JSON
- **THEN** the transcript shows 100 lines under `Output` and then `… +400 lines`

#### Scenario: Raw input with a nested value
- **WHEN** the detail is full and a tool call has `rawInput` `{"command":"ls","env":{"A":"1"},"timeout":30}`
- **THEN** the transcript shows the lines `Input`, `command: ls`, `env:`, `{`, `  "A": "1"`, `}` and `timeout: 30`

### Requirement: Content blocks of a tool call
A content item of type `content` SHALL show its content block.
A text block SHALL show as Markdown. Each other block SHALL show as the capability `transcript` tells for blocks that are not text.
A content item of a type that `lott` does not know SHALL show the line `[Unsupported content: <type>]`.

#### Scenario: Markdown text
- **WHEN** the detail is full and a tool call of kind `other` has a text content item with the source `**ok**`
- **THEN** the transcript shows `ok` in bold

#### Scenario: Image content
- **WHEN** the icon form is `unicode`, the detail is full and a tool call of kind `other` has a content item with an `image` block of type `image/png` and 2048 bytes
- **THEN** the transcript shows `▣ Image · image/png · 2.0 KiB`

#### Scenario: Unknown content type
- **WHEN** the detail is full and a v2 tool call of kind `other` has a content item of the type `chart`
- **THEN** the transcript shows `[Unsupported content: chart]`

### Requirement: Header of a diff
A diff SHALL start with a path row that shows the path.
A path inside the session directory SHALL show relative to that directory. Each other path SHALL show in full.
When the agent gives no old text, the path row SHALL be `<path> (new file)`. Each line SHALL then show as an added line.
The path row SHALL NOT show when the title has the path in this form as a whole word: with the start of the title or a space before it, and a space or the end after it. In each other case it SHALL show.

#### Scenario: Path inside the session directory
- **WHEN** the session directory is `/work` and a tool call with the title `Apply the patch` has a diff with the `path` `/work/src/a.rs`
- **THEN** the path row of the diff is `src/a.rs`

#### Scenario: Path outside the session directory
- **WHEN** the session directory is `/work` and a tool call with the title `Apply the patch` has a diff with the `path` `/etc/hosts`
- **THEN** the path row of the diff is `/etc/hosts`

#### Scenario: New file
- **WHEN** the session directory is `/work` and a tool call with the title `Write` has a diff with the `path` `/work/notes.txt`, `oldText` `null` and a `newText` with the lines `a` and `b`
- **THEN** the diff shows `notes.txt (new file)`, then `+ a` with the new number 1 and `+ b` with the new number 2

#### Scenario: Title names the path
- **WHEN** the session directory is `/work` and a tool call with the title `Edit src/a.rs` has a diff with the `path` `/work/src/a.rs`
- **THEN** the diff shows no row `src/a.rs`
- **AND** the first row of the diff is a line of the diff

#### Scenario: Title names a new file
- **WHEN** the session directory is `/work` and a tool call with the title `Write notes.txt` has a diff with the `path` `/work/notes.txt` and `oldText` `null`
- **THEN** the diff shows no row `notes.txt (new file)`

#### Scenario: Path inside a longer word
- **WHEN** the session directory is `/work` and a tool call with the title `Edit beta.rs` has a diff with the `path` `/work/a.rs`
- **THEN** the path row of the diff is `a.rs`

### Requirement: Session content
A content item of type `session` SHALL show as the line `→ Subagent <title>` (ASCII `->`). The title SHALL be that of the child session.
With no title the line SHALL be `→ Subagent`.
The line SHALL show in compact and in full detail, in the body of the tool row.
The capability `subagents` owns the action that opens the child session.

#### Scenario: Tool call that starts a subagent
- **WHEN** the detail is compact and a tool call of kind `other` has the content item `session` for a child session with the title `Review the tests`
- **THEN** the transcript shows `→ Subagent Review the tests` under the tool row of the tool call

#### Scenario: Child session with no title
- **WHEN** a tool call has the content item `session` for a child session with no title
- **THEN** the transcript shows `→ Subagent`

### Requirement: Permission outcome
`lott` SHALL record the outcome of each permission request on its tool call: the kind and the name of the selected option, or `cancelled`.
The row of the tool call SHALL show the outcome as the permission fact. `lott` SHALL show no other line for the outcome.

#### Scenario: Selected option
- **WHEN** the user answers the permission request of the tool call `t1` with the option `Yes, and don't ask again` of kind `allow_always` and the detail is full
- **THEN** the row of `t1` shows the fact `allowed always`
- **AND** the transcript does not show `Permission:`

#### Scenario: Cancelled request
- **WHEN** a permission request of the tool call `t1` waits, the user interrupts the turn and the detail is full
- **THEN** the row of `t1` shows the fact `cancelled`

## REMOVED Requirements

### Requirement: Compact detail
**Reason**: No run row remains. Each tool call has its own tool row or a place in an Explored row.
**Migration**: Cite the scenarios of `Body in compact detail` and `Output of an Explored row`.

### Requirement: Failed tool call in compact detail
**Reason**: A failed tool call now keeps a larger cap that its own setting sets.
**Migration**: Cite the scenarios of `Output of a failed tool call`.

### Requirement: Running terminal in compact detail
**Reason**: Output now stays after the end of the tool call, for text content and for terminal output.
**Migration**: Cite the scenarios of `Output of a tool call`.

### Requirement: Groups of tool calls
**Reason**: No run row remains. Only reads, searches and fetches make a group.
**Migration**: Cite the scenarios of `Explored row`.

### Requirement: Tool calls that are not in a group
**Reason**: Each tool call that is not in an Explored row has its own tool row.
**Migration**: Cite the scenarios of `Explored row` and `Status of an Explored row`.

### Requirement: Updates of a group
**Reason**: The group is now the Explored row.
**Migration**: Cite the scenarios of `Updates of an Explored row`.

### Requirement: Group in the viewer
**Reason**: The group is now the Explored row.
**Migration**: Cite the scenarios of `Tool rows in the viewer`.

### Requirement: Words of a run row
**Reason**: No run row remains.
**Migration**: Cite the scenarios of `Words of an Explored row`.

### Requirement: Name in a run phrase
**Reason**: The name is now used by the Explored row and by the act of a turn.
**Migration**: Cite the scenarios of `Name of a tool call`.

### Requirement: Status of a run
**Reason**: No run row remains.
**Migration**: Cite the scenarios of `Status of an Explored row`.

### Requirement: Run that waits for the user
**Reason**: The row of the tool call now waits, not a run row.
**Migration**: Cite the scenarios of `Tool row that waits for the user`.

### Requirement: Opened run
**Reason**: No run row remains. Only an Explored row opens to child rows.
**Migration**: Cite the scenarios of `Opened Explored row`.

### Requirement: Run row on a narrow screen
**Reason**: No run row remains. The rule `Title` cuts a tool row, and `Words of an Explored row` cuts an Explored row.
**Migration**: Cite the scenarios of `Title` and `Words of an Explored row`.

### Requirement: Body of a tool call
**Reason**: The body now starts in column 6, two columns right of the title of a tool row.
**Migration**: Cite the scenarios of `Body of a tool row`.
