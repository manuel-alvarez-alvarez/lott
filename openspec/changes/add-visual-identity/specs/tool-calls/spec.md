## MODIFIED Requirements

### Requirement: Tool call entity
A tool call SHALL be an entity of its session, with the ID from the agent.
It SHALL hold these fields: title, name, kind, status, content list, locations, raw input, raw output, cancel capability and permission outcome.
An update for an unknown ID SHALL make the tool call. An update for a known ID SHALL change only the fields that it gives.

#### Scenario: Update for an unknown ID
- **WHEN** the detail is full and the agent sends `tool_call_update` with `toolCallId` `t7` and `title` `Read a.txt`, and sent no `tool_call` for `t7` before
- **THEN** the transcript shows the tool row of `t7` with `Read a.txt` and the status icon `○`

#### Scenario: Title that arrives later
- **WHEN** the detail is full, and the agent sends `tool_call` with `toolCallId` `t1`, `title` `Terminal` and `status` `pending`, and then `tool_call_update` for `t1` with `title` `ls -la`
- **THEN** the transcript shows one tool row for `t1` with the title `ls -la`
- **AND** the transcript does not show `Terminal`

#### Scenario: Update with one field
- **WHEN** the tool call `t1` has the title `ls -la` and the agent sends `tool_call_update` for `t1` with only `status` `completed`
- **THEN** the tool row of `t1` shows `ls -la` and the status icon `✓`

### Requirement: Row of a tool call
A tool call SHALL show as one tool row in an opened run, in full detail and in the viewer.
The tool row SHALL show the icon of its kind, a space, the title and then its facts. The status icon and the duration SHALL be at the right edge.
The facts after the title SHALL be, in this order: the diff counts and the exit status. ` · ` SHALL be before each fact. A fact that does not apply SHALL NOT show.
The title and the facts SHALL have the role `tool_text`.

#### Scenario: Row with two facts
- **WHEN** the icon form is `unicode`, and a completed tool call of kind `edit` has the title `Edit src/main.rs`, one diff with 3 added lines and 1 removed line, and a duration of 2.1 seconds
- **THEN** the tool row shows `✎ Edit src/main.rs · +3 −1`
- **AND** the tool row ends with `✓ 2.1s`

#### Scenario: Row with no fact
- **WHEN** a completed tool call of kind `read` has the title `Read a.txt`, no diff, no terminal and a duration of 0.2 seconds
- **THEN** the tool row shows `Read a.txt` and ends with `✓`

### Requirement: Status marks
The status icon of a tool call SHALL be the icon of its status in `icons`, at the right edge of its row.
The icon SHALL also have a colour of the theme, and SHALL give the meaning with no colour.
The icon of `in progress` SHALL be the spinner of `prompt-turn`. With no motion it SHALL be the `in progress` icon.
A tool call is open while its status is `pending`, `in progress` or `paused`. The final statuses are `completed`, `failed` and `cancelled`.

#### Scenario: Status table
- **WHEN** the icon form is `unicode` and a tool call has a status of this table
- **THEN** its tool row shows the icon of that status at the right edge

| Status | Icon | ASCII icon |
| --- | --- | --- |
| `pending` | `○` | `o` |
| `in progress` | `●` | `*` |
| `completed` | `✓` | `+` |
| `failed` | `✗` | `x` |
| `cancelled` | `⊘` | `-` |
| `stopped` | `◌` | `.` |
| `paused` | `‖` | `=` |

#### Scenario: No colour
- **WHEN** `ui.colors` is `none`, one tool call is completed and one tool call failed
- **THEN** the tool rows show `✓` and `✗`

### Requirement: Diff counts
A tool call with one or more diffs SHALL show the fact `+A −R`. In ASCII the minus SHALL be `-`.
A SHALL be the number of added lines and R the number of removed lines, as a sum over its diffs.
For a v2 diff, `lott` SHALL count the lines of the `git_patch` text that start with `+` or `-`. It MUST NOT count the lines that start with `+++` or `---`.
A v2 diff with no `git_patch` text SHALL give no fact. `+A` SHALL have the role `diff_added` and `−R` the role `diff_removed`.

#### Scenario: One changed line
- **WHEN** a tool call has a diff with `oldText` of the lines `a`, `b`, `c` and `newText` of the lines `a`, `B`, `c`
- **THEN** the tool row shows `+1 −1`

#### Scenario: New file
- **WHEN** a tool call has a diff with no `oldText` and a `newText` of 3 lines
- **THEN** the tool row shows `+3 −0`

#### Scenario: Patch of a v2 diff
- **WHEN** a v2 tool call has a diff with a `git_patch` text that has the lines `--- /work/a`, `+++ /work/a`, `-x`, `+y` and `+z`
- **THEN** the tool row shows `+2 −1`

#### Scenario: Counts in ASCII
- **WHEN** `ui.ascii` is true and a tool call has a diff with one added line and one removed line
- **THEN** the tool row shows `+1 -1`

### Requirement: Title
The title SHALL show as agent text.
In compact detail the title SHALL be one line. A line break SHALL show as a space. A title that does not fit in the row SHALL end with `…`, and the facts SHALL still show.
In full detail the full title SHALL show and SHALL wrap.
An empty title SHALL show the name of the tool. With no name it SHALL show `Tool call`.

#### Scenario: Long title in compact detail
- **WHEN** the screen is 40 columns wide, a run is open and a completed tool call has a title of 100 characters and the fact `+3 −1`
- **THEN** the tool call shows on one row that has `… · +3 −1` before its status icon

#### Scenario: Long title in full detail
- **WHEN** the detail is full and a tool call has a title of 100 characters at a text width of 40 columns
- **THEN** the title shows on 3 rows or more with no `…`

#### Scenario: Empty title
- **WHEN** the detail is full and the agent sends `tool_call` with `title` `` and `name` `read_file`
- **THEN** the tool row shows `read_file`

#### Scenario: No title and no name
- **WHEN** the detail is full and the agent sends `tool_call_update` for a new ID with only `status` `in_progress`
- **THEN** the tool row shows `Tool call`

### Requirement: Kinds
The kind of a tool call SHALL select the icon of its tool row and its phrase in a run row.
An unknown kind SHALL count as `other`.
A tool call of kind `think` MUST NOT show as a thought and MUST NOT follow the thoughts mode.

#### Scenario: Kind table
- **WHEN** the icon form is `unicode`, the detail is full and the agent sends a completed tool call with the title `Work` and a kind of this table
- **THEN** the tool row shows the icon of the row and `Work`
- **AND** in compact detail the run row uses the phrase of the row

| Kind | Icon | Phrase |
| --- | --- | --- |
| `read` | `≡` | explore |
| `search` | `⌕` | explore |
| `edit` | `✎` | edit |
| `delete` | `⌫` | delete |
| `move` | `⇄` | move |
| `execute` | `▷` | run |
| `think` | `•` | use |
| `fetch` | `⇣` | fetch |
| `switch_mode` | `•` | use |
| `other` | `•` | use |
| `_custom` (unknown) | `•` | use |

#### Scenario: Think tool call with hidden thoughts
- **WHEN** `transcript.thoughts` is `hidden`, the detail is full and the agent sends a tool call of kind `think` with the title `Plan the steps`
- **THEN** the transcript shows the tool row with `Plan the steps`

### Requirement: Compact detail
In compact detail each run of tool calls SHALL show as one run row, folded, and no tool row.
Under the run row SHALL show three exceptions: the content of a failed tool call, the output of a display terminal that runs, and a `session` line. They SHALL start in column 6.
A diff, the locations, the permission outcome, the raw input and the raw output SHALL NOT show under a folded run.

#### Scenario: Completed read
- **WHEN** the detail is compact and a completed tool call of kind `fetch` has the text content `page body`
- **THEN** the transcript shows the run row of the tool call
- **AND** the transcript does not show `page body`

#### Scenario: Folded diff
- **WHEN** the detail is compact and a completed tool call of kind `edit` has a diff of 5 lines
- **THEN** the transcript shows the run row with `+` and `−` counts
- **AND** the transcript shows no line of the diff

### Requirement: Diff in compact detail
In an opened run, each diff SHALL show under its tool row, with its header and up to `transcript.diff_lines` lines.
When the diff has more lines, the line `… +N lines` SHALL follow. N SHALL be the number of lines that do not show.
A diff SHALL show for each status of the tool call.

#### Scenario: Diff longer than the limit
- **WHEN** `transcript.diff_lines` is 40, the run is open and a tool call has a diff of 100 lines
- **THEN** the transcript shows the first 40 lines of the diff and then `… +60 lines`

#### Scenario: Diff of a pending tool call
- **WHEN** the run is open and a tool call with the status `pending` has a diff of 5 lines
- **THEN** the transcript shows the 5 lines of the diff under the tool row

### Requirement: Failed tool call in compact detail
In compact detail a failed tool call SHALL show each of its content items under its run row, or under its tool row in an opened run.
A text content item SHALL show up to `transcript.tool_output_lines` lines and then `… +N lines`.
The output of a display terminal SHALL show `… +N lines` and then its last `transcript.tool_output_lines` lines. The reason is that the fault of a command is at the end.
A content block that is not text SHALL show as its one display line.

#### Scenario: Long error text
- **WHEN** `transcript.tool_output_lines` is 5 and a failed tool call has one text content item with the lines `e1` to `e12`
- **THEN** the transcript shows `e1` to `e5` and then `… +7 lines`

#### Scenario: Failed command
- **WHEN** a failed tool call has a display terminal with the output lines `l1` to `l30` and the exit code 1
- **THEN** the transcript shows `… +25 lines` and then `l26` to `l30`

#### Scenario: Short error text
- **WHEN** a failed tool call has one text content item with the line `Permission denied: rm`
- **THEN** the transcript shows `Permission denied: rm` under the run row and no `… +`

### Requirement: Running terminal in compact detail
In compact detail a display terminal that runs SHALL show its last `transcript.tool_output_lines` lines of output under its run row, or under its tool row in an opened run.
When the terminal ends and the tool call did not fail, the output SHALL NOT show.

#### Scenario: Command that prints
- **WHEN** a display terminal runs and got the output lines `l1` to `l20`
- **THEN** the transcript shows `l16` to `l20` under the run row of its tool call

#### Scenario: Command that ends well
- **WHEN** a display terminal that showed 5 output lines ends with the exit code 0, and its tool call gets the status `completed`
- **THEN** the transcript shows the run row of the tool call and no output line

### Requirement: Full detail
In full detail each run SHALL show open, and each tool call SHALL show, in this order: the full title, each content item, the locations, the permission outcome, the raw input and the raw output.
Each content item SHALL show all its lines.
Full detail SHALL show each tool call as its own tool row.

#### Scenario: Completed tool call in full detail
- **WHEN** the detail is full and a completed tool call has the text content `page body` and the location `/work/a.rs`
- **THEN** the transcript shows the tool row, then `page body`, then `a.rs`

#### Scenario: Long diff in full detail
- **WHEN** the detail is full and a tool call has a diff of 100 lines
- **THEN** the transcript shows the 100 lines and no `… +`

### Requirement: Groups of tool calls
A run is the group of all tool calls that follow each other in the timeline, with no item that shows a row between them.
An item that shows no row SHALL NOT separate two tool calls. A run SHALL hold tool calls of each kind and each status.
In compact detail a run SHALL show as one run row: the run icon in column 1, its words from column 4, and its status and duration at the right edge.

#### Scenario: Reads and a search
- **WHEN** the agent sends 3 completed tool calls of kind `read` and then 1 completed tool call of kind `search`, with no item between them
- **THEN** the transcript shows the one run row `explored 4 files`

#### Scenario: Only reads
- **WHEN** the agent sends 2 completed tool calls of kind `read`
- **THEN** the transcript shows the run row `explored 2 files`

#### Scenario: One read alone
- **WHEN** the agent sends an agent message, 1 completed tool call of kind `read` with the title `Read a.txt`, and an agent message
- **THEN** the transcript shows the run row `explored 1 file`

#### Scenario: Hidden thought between two reads
- **WHEN** `transcript.thoughts` is `hidden` and the agent sends a completed read, a thought and a completed read
- **THEN** the transcript shows the one run row `explored 2 files`

#### Scenario: Run of four kinds
- **WHEN** the agent sends a read, a search, an edit of `/work/src/parser.rs` with one added and one removed line, and an `execute` tool call with the terminal command `cargo test`, all completed
- **THEN** the transcript shows the one run row `explored 2 files · edited parser.rs +1 −1 · ran cargo test`

### Requirement: Tool calls that are not in a group
A thought or a message that shows a row SHALL separate the tool calls before it from the tool calls after it.
Full detail SHALL show each run open, with each of its tool rows.

#### Scenario: Failed read between reads
- **WHEN** the agent sends 2 completed reads, 1 failed read with the title `Read b.txt` and 2 completed reads
- **THEN** the transcript shows the one run row `explored 5 files` with the status icon `✗`

#### Scenario: Full detail
- **WHEN** the detail is full and the agent sends 3 completed reads
- **THEN** the transcript shows the run row and 3 tool rows under it

#### Scenario: Shown thought between two reads
- **WHEN** `transcript.thoughts` is `shown` and the agent sends a completed read, a thought and a completed read
- **THEN** the transcript shows two run rows `explored 1 file`, with the thought between them

### Requirement: Updates of a group
An update for a tool call of a run MUST NOT open the run. The words and the status of the run row SHALL follow the update.
A new tool call directly after a run SHALL join that run.

#### Scenario: Read that completes
- **WHEN** a run has 2 completed reads and 1 read in progress, the transcript shows the run row `explores 3 files`, and the agent sends status `completed` for the read in progress
- **THEN** the transcript shows the one run row `explored 3 files`

#### Scenario: New content for a read of a group
- **WHEN** the transcript shows the run row `explored 2 files` and the agent sends new content for one of the reads
- **THEN** the transcript shows the one run row `explored 2 files`

### Requirement: Group in the viewer
In the viewer, a folded run SHALL be one item. `view.toggle_item` on it SHALL open the run in place: the run row and, under it, one tool row for each tool call.
The tool rows of an open run SHALL be items of the viewer. `view.toggle_item` on a tool row SHALL show or fold the full detail of that tool call.
The run SHALL fold again when `view.toggle_all` folds each item, and after `transcript.detail_toggle`.

#### Scenario: Open a group
- **WHEN** the item cursor of the viewer is on the run row `explored 2 files` and the user presses `Enter`
- **THEN** the viewer shows the run row and under it the two tool rows of the reads

#### Scenario: Count of the items
- **WHEN** the timeline has a user message, an agent message, a run of 4 tool calls and an agent message, and the item cursor is on the run
- **THEN** the status row of the viewer shows `item 3 of 4`

### Requirement: Diff from two texts
For a diff with an old text and a new text, `lott` SHALL compute a line diff, and compare lines without their line ends.
The diff SHALL show in hunks with 3 context lines, the common default of diff tools.
Each line SHALL show its old number, its new number, its sign and its text, with one space between them. A missing number SHALL show as spaces.
The sign SHALL be `+` for an added line, `-` for a removed line and a space for a context line. A row `⋮` (ASCII `...`) SHALL be between two hunks.

#### Scenario: One changed line in a long file
- **WHEN** a diff has an `oldText` with the lines `l1` to `l20`, and a `newText` that is the same with `L10` as line 10
- **THEN** the diff shows `l7` to `l9` with the numbers 7 to 9 in the two columns, then `- l10` with the old number 10, then `+ L10` with the new number 10, then `l11` to `l13`
- **AND** the diff does not show `l6` or `l14`

#### Scenario: Two hunks
- **WHEN** a diff of a file of 40 lines changes line 2 and line 38
- **THEN** the diff shows two hunks with a row `⋮` between them

#### Scenario: Only the line ends differ
- **WHEN** a diff has an `oldText` with the line end `CR LF` and a `newText` with the same lines and the line end `LF`
- **THEN** the diff shows `No change`

#### Scenario: Aligned number columns
- **WHEN** a diff changes line 12 of a file, and the hunk shows the lines 9 to 15
- **THEN** each number column is 2 columns wide
- **AND** the signs of all lines of the hunk are in one column

### Requirement: Colours of a diff
An added line SHALL have the theme role `diff_added_background`. A removed line SHALL have `diff_removed_background`.
A run of removed lines can be before a run of added lines with the same number of lines. `lott` SHALL then pair the lines in order.
In each pair, the words that differ SHALL have the roles `diff_added_word_background` and `diff_removed_word_background`.

#### Scenario: Changed word
- **WHEN** a diff changes the line `let port = 80;` to `let port = 8080;`
- **THEN** `80` in the removed line and `8080` in the added line have the word background roles
- **AND** `let port = ` does not have it

#### Scenario: Diff with no colour
- **WHEN** `ui.colors` is `none` and a diff has one added line `b` and one removed line `a`
- **THEN** the diff shows `- a` and `+ b`

### Requirement: Header of a diff
A diff SHALL start with a header line that shows the path.
A path inside the session directory SHALL show relative to that directory. Each other path SHALL show in full.
When the agent gives no old text, the header SHALL be `<path> (new file)`. Each line SHALL then show as an added line.

#### Scenario: Path inside the session directory
- **WHEN** the session directory is `/work` and a diff has the `path` `/work/src/a.rs`
- **THEN** the header of the diff is `src/a.rs`

#### Scenario: Path outside the session directory
- **WHEN** the session directory is `/work` and a diff has the `path` `/etc/hosts`
- **THEN** the header of the diff is `/etc/hosts`

#### Scenario: New file
- **WHEN** the session directory is `/work` and a diff has the `path` `/work/notes.txt`, `oldText` `null` and a `newText` with the lines `a` and `b`
- **THEN** the diff shows `notes.txt (new file)`, then `+ a` with the new number 1 and `+ b` with the new number 2

### Requirement: Session content
A content item of type `session` SHALL show as the line `→ Subagent <title>` (ASCII `->`). The title SHALL be that of the child session.
With no title the line SHALL be `→ Subagent`.
The line SHALL show in compact and in full detail, under the run row of a folded run and under the tool row of an open run.
The capability `subagents` owns the action that opens the child session.

#### Scenario: Tool call that starts a subagent
- **WHEN** the detail is compact and a tool call has the content item `session` for a child session with the title `Review the tests`
- **THEN** the transcript shows `→ Subagent Review the tests` under the run row of the tool call

#### Scenario: Child session with no title
- **WHEN** a tool call has the content item `session` for a child session with no title
- **THEN** the transcript shows `→ Subagent`

### Requirement: Stale tool calls at the end of a v1 turn
When a v1 turn ends, each open tool call of that session SHALL get the status `stopped`.
When the user interrupted that turn, the status SHALL be `cancelled`.
`lott` sets these statuses by itself, because v1 agents do not always report an end.
A later update from the agent SHALL change the tool call again.

#### Scenario: Turn ends with a tool call in progress
- **WHEN** the tool call `t1` is in progress and the agent answers `session/prompt` with `stopReason` `end_turn`
- **THEN** the tool row of `t1` shows the status icon `◌`

#### Scenario: Interrupted turn
- **WHEN** the tool call `t1` is in progress, the user interrupts the turn and the agent answers `session/prompt` with `stopReason` `cancelled`
- **THEN** the tool row of `t1` shows the status icon `⊘`

#### Scenario: Update after the end of the turn
- **WHEN** the tool row of `t1` shows `◌` and the agent sends `tool_call_update` for `t1` with status `completed`
- **THEN** the tool row of `t1` shows the status icon `✓`

### Requirement: Tool calls when the agent exits
When the agent process exits, each open tool call of each session SHALL get the status `stopped`.
Each display terminal that still runs SHALL then show the exit line `ended`.

#### Scenario: Agent exits during a command
- **WHEN** a tool call with a display terminal is in progress and the agent process exits
- **THEN** the tool row of the tool call shows the status icon `◌`
- **AND** in full detail the terminal shows `ended`

### Requirement: Result of a stop request
A successful response to `tool_call/cancel` or `terminal/cancel` SHALL change nothing on the screen. The status SHALL change only with an update from the agent.
An error `-32602` SHALL show the footer message `The agent cannot stop this tool call` for `tool_call/cancel`, and `The agent cannot stop this terminal` for `terminal/cancel`.
Each other error response SHALL show the footer message `Error <code>: <message>`.

#### Scenario: Agent accepts the stop
- **WHEN** `ui.animations` is false, and the agent answers `tool_call/cancel` for `t1` with a result and then sends `tool_call_update` for `t1` with status `cancelled`
- **THEN** the tool row of `t1` shows the status icon `●` after the response and `⊘` after the update

#### Scenario: Agent refuses the stop
- **WHEN** the agent answers `tool_call/cancel` with the error code -32602 and the message `already final`
- **THEN** the footer shows `The agent cannot stop this tool call`

#### Scenario: Agent refuses the stop of a terminal
- **WHEN** the agent answers `terminal/cancel` with the error code -32602 and the message `already ended`
- **THEN** the footer shows `The agent cannot stop this terminal`

#### Scenario: Other error of a stop
- **WHEN** the agent answers `tool_call/cancel` with the error code -32603 and the message `busy`
- **THEN** the footer shows `Error -32603: busy`

### Requirement: Tool calls of a session that loads
While a session loads, an open tool call SHALL show the icon of its status with no motion.
When a v1 load ends, each open tool call from the replay SHALL get the status `stopped`.

#### Scenario: Replay with an open tool call
- **WHEN** the replay of `session/load` has `tool_call` `t1` with status `in_progress` and no later update for `t1`, and the agent answers the request
- **THEN** the tool row of `t1` shows the status icon `◌`
- **AND** the row shows no duration

#### Scenario: Replay with a completed tool call
- **WHEN** the replay has `tool_call` `t2` with status `pending` and then `tool_call_update` for `t2` with status `completed`
- **THEN** the tool row of `t2` shows the status icon `✓` and no duration

## ADDED Requirements

### Requirement: Words of a run row
The words of a run row SHALL be one phrase for each phrase of the kind table that its tool calls have, with ` · ` between them.
The phrases SHALL be in the order of the first tool call of each phrase. The phrase of an edit SHALL end with the diff counts of its tool calls.
A phrase SHALL use the past verb when each of its tool calls has a final status or `stopped`, and the present verb if not.
The phrase in the present SHALL have the role `text`. Each other phrase SHALL have the role `tool_text`.

#### Scenario: Phrase table
- **WHEN** a run has the tool calls of a row of this table, each with a final status
- **THEN** the phrase of that kind is the text of the row

| Tool calls | Phrase |
| --- | --- |
| One read | `explored 1 file` |
| Two reads and one search | `explored 3 files` |
| One edit of `/work/src/parser.rs` with 1 added and 1 removed line | `edited parser.rs +1 −1` |
| Two edits of two files with 5 added and 2 removed lines | `edited 2 files +5 −2` |
| One delete of `/work/old.rs` | `deleted old.rs` |
| One move of `/work/a.rs` | `moved a.rs` |
| One `execute` with the terminal command `cargo test` | `ran cargo test` |
| One `execute` with the title `Terminal` and no reported command | `ran Terminal` |
| Three `execute` tool calls | `ran 3 commands` |
| One `fetch` with the title `Fetch docs.rs` | `fetched Fetch docs.rs` |
| Two `fetch` tool calls | `fetched 2 pages` |
| One `other` with the title `Ask the user` | `used Ask the user` |
| Two `think` tool calls | `used 2 tools` |

#### Scenario: Present verb
- **WHEN** a run has a completed read and an `execute` tool call in progress with the terminal command `cargo test`
- **THEN** the run row shows `explored 1 file · runs cargo test`
- **AND** `runs cargo test` has the role `text`

#### Scenario: Present verb table
- **WHEN** the phrase of a row of this table has an open tool call
- **THEN** the phrase starts with the verb of the row

| Past verb | Present verb |
| --- | --- |
| `explored` | `explores` |
| `edited` | `edits` |
| `deleted` | `deletes` |
| `moved` | `moves` |
| `ran` | `runs` |
| `fetched` | `fetches` |
| `used` | `uses` |

### Requirement: Name in a run phrase
The name in a phrase of one tool call SHALL be the last part of the path of its first diff, or with no diff of its first location.
For an `execute` tool call it SHALL be the command of its display terminal or of its v2 `command` subject.
With none of them, the name SHALL be the title of the tool call. `lott` MUST NOT read the raw input to find a name.

#### Scenario: Edit with a location and no diff
- **WHEN** a run has one completed `edit` tool call with no diff and the location `/work/src/lib.rs`
- **THEN** the run row shows `edited lib.rs`

### Requirement: Status of a run
The run row SHALL show at the right edge the status of the first row of the run status table that applies, and then the duration of the run.
The duration of the run SHALL be the time from the first start to the last final status of its tool calls, by the rules `Duration` and `Duration format`.
While a tool call of the run is open, the duration SHALL be the elapsed time since the first start, in whole seconds. A run that waits for the user SHALL show `waits for you` and no duration.

#### Scenario: Run status table
- **WHEN** the tool calls of a run are in the case of a row of this table, and no row above it applies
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

#### Scenario: Run in progress
- **WHEN** `ui.animations` is false and a run started 3 seconds before with a tool call in progress
- **THEN** the run row ends with `● 3s`

#### Scenario: Waiting run with no duration
- **WHEN** a run started 5 seconds before and a permission request of one of its tool calls waits for the user
- **THEN** the run row ends with `○ waits for you`
- **AND** the run row shows no `5s`

#### Scenario: Completed run
- **WHEN** the first tool call of a run started at 0 s and the last one completed at 4.3 s
- **THEN** the run row ends with `✓ 4.3s`

### Requirement: Run that waits for the user
While a permission request of a tool call of a run waits for the user, the run row SHALL have the bar `▌` (ASCII `|`) in column 0 with the role `attention`.
This row SHALL be the only run row with the role `attention`.
When the request ends, the bar SHALL go away.

#### Scenario: Waiting run
- **WHEN** a permission request for a tool call of the last run of the visible session opens
- **THEN** the run row has `▌` in column 0 and ends with `○ waits for you`

### Requirement: Opened run
An opened run SHALL show its run row with the open item icon in column 1, and then one tool row for each tool call, in the order of the timeline.
Each tool row SHALL have the hairline `│` (ASCII `|`) in column 4, with the role `border`, the kind icon in column 6 and the title from column 8.
The detail of a tool row SHALL show under it, behind the same hairline. No empty row SHALL be between the rows of an opened run.

#### Scenario: Run opened with Enter
- **WHEN** the icon form is `unicode`, the item cursor of the viewer is on a run of a read of `src/parser.rs` and a search, and the user presses `Enter`
- **THEN** the next two rows show `│ ≡ Read src/parser.rs` and `│ ⌕ ` and the title of the search, from column 4
- **AND** each of the three rows has the bar `▌` in column 0

### Requirement: Run row on a narrow screen
When the words of a run row do not fit before its status, the words SHALL be `<N> tool calls`, and the sum of the diff counts of the run when it has a diff.
For one tool call the words SHALL be `1 tool call`.
When these words also do not fit, they SHALL end with `…`.

#### Scenario: Run at 40 columns
- **WHEN** the screen has 40 columns, and a run of 4 tool calls completed with a duration of 4.3 seconds and has the words `explored 2 files · edited parser.rs +1 −1 · ran cargo test`
- **THEN** the run row shows `4 tool calls +1 −1` and ends with `✓ 4.3s`
