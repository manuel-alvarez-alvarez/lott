# tool-calls Specification

## Purpose

The tool-calls capability shows what the agent does: the row of each tool call, its status, its diffs, its terminal output, and the groups of small tool calls.

## Requirements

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

### Requirement: Exit status fact
When a display terminal of the tool call ended, the row SHALL show its exit status as the exit table tells.
The exit code 0 SHALL show no fact, because the mark `✓` is enough.
With two or more terminals, the fact SHALL be that of the last terminal in the content list.

#### Scenario: Exit table
- **WHEN** the display terminal of a tool call ends with the values of a row of this table
- **THEN** the row of the tool call shows the fact of that row

| Exit code | Signal | Fact |
| --- | --- | --- |
| 0 | none | no fact |
| 2 | none | `exit 2` |
| none | `SIGKILL` | `signal SIGKILL` |
| none | none | no fact |

### Requirement: Duration
The row SHALL show the duration of a tool call that got a final status from the agent. A duration under 1 second SHALL NOT show.
`lott` SHALL measure with its own clock, from the first status that is not `pending` to the final status.
When no such status came before the final status, the start SHALL be the first update of the tool call.
The time while a permission request of the tool call waits for the user SHALL NOT count.

#### Scenario: Duration from the start of the work
- **WHEN** the agent sends `tool_call` `t1` with status `pending`, 5 seconds later status `in_progress`, and 3 seconds later status `completed`
- **THEN** the row of `t1` shows `3.0s`

#### Scenario: Tool call with no in progress status
- **WHEN** the agent sends `tool_call` `t1` with status `pending` and 2 seconds later status `completed`
- **THEN** the row of `t1` shows `2.0s`

#### Scenario: Time of a permission request
- **WHEN** the agent sends `tool_call` `t1` with status `pending`, a permission request for `t1` waits 30 seconds for the user, and the agent sends status `completed` 2 seconds after the answer
- **THEN** the row of `t1` shows `2.0s`

### Requirement: Duration format
A duration SHALL show as the duration table tells.
A tool call from a replay SHALL show no duration. A tool call whose status `lott` set by itself SHALL show no duration.

#### Scenario: Duration table
- **WHEN** the duration of a completed tool call is a value of this table
- **THEN** the row shows the fact of that row

| Duration | Fact |
| --- | --- |
| 0.4 seconds | no fact |
| 2.14 seconds | `2.1s` |
| 59.96 seconds | `59.9s` |
| 62 seconds | `1m 02s` |
| 3662 seconds | `1h 01m 02s` |

#### Scenario: Stopped tool call
- **WHEN** a tool call is in progress for 10 seconds and the agent process exits
- **THEN** the row shows the mark `◌` and no duration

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
Under the run row SHALL show three exceptions: the content of a failed tool call, the output of a display terminal that runs, and a `session` line. They SHALL show as a body of the run row, by the rule `Body of a tool call`.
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

### Requirement: Raw input and raw output
In full detail the raw input SHALL show under the heading `Input`, and the raw output under the heading `Output`.
Each SHALL show as JSON with 2 spaces of indent.
`lott` SHALL cut each of them at 100 lines with `… +N lines`, because raw data can be megabytes.
A raw value that the agent did not give SHALL show no heading.

#### Scenario: Small raw input
- **WHEN** the detail is full and a tool call has `rawInput` `{"path":"a.txt"}` and no `rawOutput`
- **THEN** the transcript shows the lines `Input`, `{`, `  "path": "a.txt"` and `}`
- **AND** the transcript shows no `Output` heading

#### Scenario: Large raw output
- **WHEN** the detail is full and the `rawOutput` of a tool call has 500 lines as indented JSON
- **THEN** the transcript shows 100 lines under `Output` and then `… +400 lines`

### Requirement: Raw data is not parsed
`lott` MUST NOT read the raw input or the raw output to find a command, a path or a diff.
`lott` SHALL show only what the title, the content and the locations say.

#### Scenario: Command only in the raw input
- **WHEN** the detail is compact and the agent sends a tool call of kind `execute` with `title` `Terminal` and `rawInput` `{"command":"rm -rf /tmp/x"}`
- **THEN** the row shows `Terminal`
- **AND** the transcript does not show `rm -rf /tmp/x`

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

### Requirement: Order of content
The content items of a tool call SHALL show in the order of the agent.
A new content list from the agent SHALL replace the content that shows.

#### Scenario: Three content items
- **WHEN** the detail is full and a tool call has the content items text `A`, a diff and text `B`, in this order
- **THEN** the transcript shows `A`, then the diff, then `B`

#### Scenario: New content list
- **WHEN** a tool call shows the text `A` and the agent sends `tool_call_update` with a content list that has only the text `C`
- **THEN** the tool call shows `C` and does not show `A`

### Requirement: Content blocks of a tool call
A content item of type `content` SHALL show its content block.
A text block SHALL show as Markdown. Each other block SHALL show as the capability `transcript` tells for blocks that are not text.
A content item of a type that `lott` does not know SHALL show the line `[Unsupported content: <type>]`.

#### Scenario: Markdown text
- **WHEN** the detail is full and a tool call has a text content item with the source `**ok**`
- **THEN** the transcript shows `ok` in bold

#### Scenario: Image content
- **WHEN** the detail is full and a tool call has a content item with an `image` block of type `image/png` and 2048 bytes
- **THEN** the transcript shows `[Image: image/png, 2.0 KiB]`

#### Scenario: Unknown content type
- **WHEN** the detail is full and a v2 tool call has a content item of the type `chart`
- **THEN** the transcript shows `[Unsupported content: chart]`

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

### Requirement: Syntax colour of a diff
When `transcript.syntax_highlight` is true, the file extension of the path SHALL select the syntax colour of the lines of a diff.
The capability `themes` has the language table.
A path with an extension that is not in the table SHALL give no syntax colour.

#### Scenario: Rust file
- **WHEN** `transcript.syntax_highlight` is true and a diff for the path `/work/a.rs` has the added line `let x = "a";`
- **THEN** `let` and `"a"` have different colours

#### Scenario: Unknown extension
- **WHEN** a diff has the path `/work/data.xyz`
- **THEN** its lines have no syntax colour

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

### Requirement: Diff with no change
A diff whose two texts have the same lines SHALL show its header and the line `No change`.
A v2 diff with no change entry and no patch SHALL show only the line `No change`.

#### Scenario: Equal texts
- **WHEN** the session directory is `/work` and a diff has the `path` `/work/a.rs` and the same `oldText` and `newText`
- **THEN** the diff shows `a.rs` and `No change`

### Requirement: Diff that is too large
When the old text and the new text together are larger than 1 MiB, `lott` MUST NOT compute the line diff.
The reason is that one draw must stay short.
The diff SHALL then show its header and the line `Diff too large to show (<size>)`, and SHALL give no diff counts.

#### Scenario: Two large texts
- **WHEN** a diff has an `oldText` of 1 MiB and a `newText` of 1 MiB
- **THEN** the diff shows its header and `Diff too large to show (2.0 MiB)`
- **AND** the row of the tool call shows no `+A -R` fact

### Requirement: Changes of a v2 diff
A v2 diff SHALL show one header line for each change: `<operation> <path>`.
A `move` or a `copy` SHALL show `<operation> <old path> → <path>` (ASCII `->`).
The file type `binary`, `directory` or `symlink` SHALL show in parentheses after the path.
An unknown operation SHALL show its name as the agent sent it.
Each path SHALL follow the path rule of the header of a diff.

#### Scenario: Change table
- **WHEN** the session directory is `/work` and a v2 diff has a change of a row of this table
- **THEN** the diff shows the header line of that row

| Change | Header line |
| --- | --- |
| `operation` `add`, `path` `/work/a.rs` | `add a.rs` |
| `operation` `move`, `oldPath` `/work/a.rs`, `path` `/work/b.rs` | `move a.rs → b.rs` |
| `operation` `modify`, `path` `/work/logo.png`, `fileType` `binary` | `modify logo.png (binary)` |
| `operation` `delete`, `path` `/work/old`, `fileType` `directory` | `delete old (directory)` |
| `operation` `chmod` (unknown), `path` `/work/run.sh` | `chmod run.sh` |

### Requirement: Patch of a v2 diff
A v2 diff can have a patch of the format `git_patch`. The lines of that patch text SHALL show under the header lines.
A line that starts with `+` SHALL show as an added line. A line that starts with `-` SHALL show as a removed line.
The lines that start with `diff`, `index`, `---`, `+++` or `@@` SHALL show dim.
With no patch, only the header lines SHALL show.
With a patch of a different format, the line `Patch format <name> is not shown` SHALL show under the header lines.

#### Scenario: Git patch
- **WHEN** a v2 diff has one `modify` change and a `git_patch` text with the lines `@@ -1 +1 @@`, `-old` and `+new`
- **THEN** the diff shows the header line, `@@ -1 +1 @@` dim, `-old` with the removed background and `+new` with the added background

#### Scenario: No patch
- **WHEN** a v2 diff has the change `add` for `/work/a.rs` and no `patch`
- **THEN** the diff shows only `add a.rs`

#### Scenario: Unknown patch format
- **WHEN** a v2 diff has one change and a patch of the format `bsdiff`
- **THEN** the diff shows the header line and `Patch format bsdiff is not shown`

### Requirement: Diff of a change that did not happen
The diff of a tool call SHALL show dim in two cases.
The first case is a tool call with the status `failed` or `cancelled`.
The second case is a permission request of the tool call that the user answered with a reject option.
A reject option has the kind `reject_once` or `reject_always`.

#### Scenario: Rejected edit
- **WHEN** a tool call has a diff and the user answers its permission request with the option `No` of kind `reject_once`
- **THEN** the diff of that tool call shows dim

#### Scenario: Failed edit
- **WHEN** a tool call with a diff gets the status `failed`
- **THEN** the diff shows dim

#### Scenario: Completed edit
- **WHEN** a tool call with a diff gets the status `completed`
- **THEN** the diff does not show dim

### Requirement: Display terminal
A content item of type `terminal` SHALL show the display terminal with that ID: a header, the output and an exit line.
The header SHALL be `$ <command>` when the agent reports the command of the terminal.
With no command, no header SHALL show: the title of the tool call names the work.
The capability `content-safety` owns the colours and the control characters of the output.
A terminal that ended SHALL show a last line: `exit <code>`, `signal <name>`, or `ended` with no code and no signal.

#### Scenario: Terminal of a v2 agent
- **WHEN** the detail is full and a v2 agent sends `terminal_update` with `command` `cargo test`, the output `ok` and `exitStatus` with `exitCode` 0
- **THEN** the tool call with that terminal shows `$ cargo test`, then `ok`, then `exit 0`

#### Scenario: Terminal of the v1 extension
- **WHEN** the detail is full and a v1 tool call with the title `ls -la` has a display terminal with the output `a.ts` and the exit code 1
- **THEN** the tool call shows `a.ts` and then `exit 1`
- **AND** the tool call shows no line that starts with `$`

#### Scenario: Terminal that a signal ended
- **WHEN** the detail is full and a display terminal ends with the signal `SIGTERM`
- **THEN** its last line is `signal SIGTERM`

### Requirement: Working directory of a terminal
When the agent reports the working directory of a display terminal, full detail SHALL show the line `in <directory>` above the output.
The directory SHALL follow the path rule of the header of a diff. The session directory itself SHALL show as `.`.

#### Scenario: Directory inside the session directory
- **WHEN** the detail is full, the session directory is `/work` and a display terminal has the working directory `/work/api`
- **THEN** the tool call shows `in api`

### Requirement: Limit of terminal output
`lott` SHALL keep up to 1 MiB of output for each display terminal, to bound its memory.
When more output arrives, the oldest bytes SHALL drop, up to the end of a line.
The first line of the output SHALL then be `… earlier output dropped`.

#### Scenario: Two mebibytes of output
- **WHEN** the detail is full and a display terminal gets 2 MiB of output in lines of 100 characters
- **THEN** the first line of the output is `… earlier output dropped`
- **AND** the last line of the output is the last line that the agent sent
- **AND** the output that shows is not larger than 1 MiB

### Requirement: Terminal with no output
A display terminal that ended with no output SHALL show the line `(no output)` before its exit line.
A display terminal that runs with no output SHALL show no output line.
A `terminal` content item whose ID no display terminal has SHALL show as a terminal that runs with no output.

#### Scenario: Silent command
- **WHEN** the detail is full and a display terminal ends with the exit code 0 and got no output
- **THEN** the tool call shows `(no output)` and then `exit 0`

#### Scenario: Unknown terminal ID
- **WHEN** the detail is full and a tool call has the content item `terminal` with `terminalId` `x9`, and the agent sent nothing for a terminal `x9`
- **THEN** the tool call shows no output line and no exit line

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

### Requirement: Locations
In full detail each location SHALL show as one line: `<path>:<line>`, or `<path>` for a location with no line.
The path SHALL follow the path rule of the header of a diff.
The line SHALL be a hyperlink to the `file` URI of the absolute path. The capability `terminal-integration` owns the hyperlinks.
`lott` MUST NOT open or read the file of a location by itself.

#### Scenario: Location with a line
- **WHEN** the detail is full, the session directory is `/work` and a tool call has the location `/work/src/a.rs` with `line` 12
- **THEN** the tool call shows `src/a.rs:12`

#### Scenario: Location with no line
- **WHEN** the detail is full and a tool call has the location `/etc/hosts` with no `line`
- **THEN** the tool call shows `/etc/hosts`

### Requirement: Permission outcome
After the user answers a permission request for a tool call, full detail SHALL show the line `Permission: <option name>`.
After a request that ended with the outcome `cancelled`, the line SHALL be `Permission: cancelled`.
With two or more requests for one tool call, the line SHALL show the newest outcome.
A tool call with no request SHALL show no such line.

#### Scenario: Selected option
- **WHEN** the user answers the permission request of the tool call `t1` with the option `Yes, and don't ask again` and the detail is full
- **THEN** the tool call `t1` shows `Permission: Yes, and don't ask again`

#### Scenario: Cancelled request
- **WHEN** a permission request of the tool call `t1` waits, the user interrupts the turn and the detail is full
- **THEN** the tool call `t1` shows `Permission: cancelled`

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

### Requirement: Stop one tool call or terminal
`view.cancel_item` on a tool call that advertises the cancel capability SHALL send `tool_call/cancel`. The request SHALL have the session ID and the tool call ID.
A tool call with no cancel capability can have a display terminal that advertises it. `lott` SHALL then send `terminal/cancel` for the first such terminal.
In each other case `lott` SHALL send nothing, and the footer SHALL show `The agent does not let you stop this`.

#### Scenario: Tool call with the cancel capability
- **WHEN** a v2 agent sends `tool_call_update` for `t1` with `capabilities` `{"cancel":{}}`, and the user presses `x` on that item in the viewer
- **THEN** `lott` sends `tool_call/cancel` with `toolCallId` `t1`

#### Scenario: Terminal with the cancel capability
- **WHEN** the tool call `t1` advertises no cancel, its display terminal `term1` advertises cancel, and the user presses `x` on the item of `t1`
- **THEN** `lott` sends `terminal/cancel` with `terminalId` `term1`

#### Scenario: v1 tool call
- **WHEN** a v1 tool call is in progress and the user presses `x` on that item in the viewer
- **THEN** `lott` sends nothing to the agent
- **AND** the footer shows `The agent does not let you stop this`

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
A tool row SHALL have no hairline. It SHALL have the kind icon in column 4 and the title from column 6. Its status and its duration SHALL be at the right edge.
The detail of a tool row SHALL show under it as a body, by the rule `Body of a tool call`.

#### Scenario: Run opened with Enter
- **WHEN** the icon form is `unicode`, the item cursor of the viewer is on a run of a read of `src/parser.rs` and a search, and the user presses `Enter`
- **THEN** the next two rows show `≡ Read src/parser.rs` and `⌕ ` and the title of the search, from column 4
- **AND** each of the three rows has the bar `▌` in column 0
- **AND** the three rows show no `│`

#### Scenario: Opened run at the smallest screen
- **WHEN** the terminal has 40 columns and 10 rows, the icon form is `unicode`, and an opened run has a completed read with the title `Read src/lib.rs` and a duration of 1.2 seconds
- **THEN** the tool row has `≡` in column 4, `Read src/lib.rs` from column 6, and `✓ 1.2s` in columns 33 to 38

#### Scenario: Opened run in ASCII
- **WHEN** `ui.ascii` is true and an opened run has a completed read with the title `Read a.txt`
- **THEN** the tool row has `r` in column 4 and `Read a.txt` from column 6
- **AND** the tool row shows no `|`

### Requirement: Run row on a narrow screen
When the words of a run row do not fit before its status, the words SHALL be `<N> tool calls`, and the sum of the diff counts of the run when it has a diff.
For one tool call the words SHALL be `1 tool call`.
When these words also do not fit, they SHALL end with `…`.

#### Scenario: Run at 40 columns
- **WHEN** the screen has 40 columns, and a run of 4 tool calls completed with a duration of 4.3 seconds and has the words `explored 2 files · edited parser.rs +1 −1 · ran cargo test`
- **THEN** the run row shows `4 tool calls +1 −1` and ends with `✓ 4.3s`

### Requirement: Body of a tool call
A body SHALL be the rows of the body table that show under one tool row or under one folded run row.
No cell of a body SHALL be left of column 6, 2 columns deeper than its row (reason: it aligns with the title of a tool row).
One empty row SHALL be above a body and one below it. Tool rows without a body SHALL touch.
When a body ends the run, its empty row below SHALL also be the space to the next item.

#### Scenario: Body table
- **WHEN** a tool call shows a part of this table under its tool row or under its folded run row
- **THEN** each row of that part is a row of the body

| Part |
| --- |
| A content item, with each of its lines |
| A diff, with its header |
| A display terminal, with its header, its output and its exit line |
| A line `… +N lines` |
| The locations |
| The permission outcome |
| The heading `Input` or `Output`, with its raw data |
| The `session` line |

#### Scenario: Opened run with two bodies
- **WHEN** the screen has 52 columns, the icon form is `unicode`, the detail is full, the session directory is `/work`, and one run has these tool calls, with no location, no raw input and no raw output
- **THEN** the transcript shows these rows

| Tool call | Kind | Title | Content | Start | Final status |
| --- | --- | --- | --- | --- | --- |
| 1 | `read` | `Read src/lib.rs` | none | 0.0 s | `completed` at 0.1 s |
| 2 | `read` | `Read src/main.rs` | none | 0.1 s | `completed` at 0.2 s |
| 3 | `edit` | `Edit src/main.rs` | A diff of `/work/src/main.rs` from the lines `let a = 1;` and `let b = 2;` to `let a = 1;` and `let b = 3;` | 0.2 s | `completed` at 2.1 s |
| 4 | `execute` | `Run cargo test` | A display terminal with the command `cargo test`, the output line `test parser::column ... FAILED` and the exit code 1 | 2.1 s | `failed` at 6.1 s |

```text
 ▾  4 tool calls +1 −1                       ✗ 6.1s
    ≡ Read src/lib.rs                             ✓
    ≡ Read src/main.rs                            ✓
    ✎ Edit src/main.rs · +1 −1               ✓ 1.9s

      src/main.rs
      1 1   let a = 1;
      2   - let b = 2;
        2 + let b = 3;

    ▷ Run cargo test · exit 1                ✗ 4.0s

      $ cargo test
      test parser::column ... FAILED
      exit 1
```

#### Scenario: Tool rows that touch
- **WHEN** an opened run has three completed reads with no body
- **THEN** the run row and the three tool rows follow each other with no empty row between them

#### Scenario: Body under a folded run
- **WHEN** the detail is compact, a run has a failed tool call with the text content `Permission denied: rm`, and an agent message follows the run
- **THEN** the row under the run row is empty
- **AND** the row under it shows `Permission denied: rm` from column 6
- **AND** one empty row is between that row and the agent message

#### Scenario: Body at the end of a run
- **WHEN** an opened run ends with a tool call that has a body, and an agent message follows the run
- **THEN** exactly one empty row is between the last row of the body and the agent message

#### Scenario: Body at the smallest screen
- **WHEN** the terminal has 40 columns and 10 rows and a display terminal runs under a folded run row with the output line `compiling lott-core`
- **THEN** the row of the output has `compiling lott-core` from column 6
- **AND** column 39 of the row is empty

#### Scenario: Body at 16 colours
- **WHEN** `ui.theme` is `terminal`, `ui.colors` is `16`, and an opened run shows an edit with a diff of 3 lines
- **THEN** each row of the diff starts in column 6 or deeper
- **AND** the terminal receives no sequence that starts with `CSI 38 ; 2`, `CSI 48 ; 2`, `CSI 38 ; 5` or `CSI 48 ; 5`

#### Scenario: Body in the screen reader mode
- **WHEN** the screen reader mode runs and a tool call with the title `cargo test` fails with the output `error: 2 tests failed`
- **THEN** the line after `Tool: cargo test — failed` is `error: 2 tests failed`, with no space before it
