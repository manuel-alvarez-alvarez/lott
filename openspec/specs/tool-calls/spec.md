# tool-calls Specification

## Purpose

The tool-calls capability shows what the agent does: the row of each tool call, its status, its diffs, its terminal output, and the groups of small tool calls.

## Requirements

### Requirement: Tool call entity
A tool call SHALL be an entity of its session, with the ID from the agent.
It SHALL hold these fields: title, name, kind, status, content list, locations, raw input, raw output, cancel capability and permission outcome.
An update for an unknown ID SHALL make the tool call. An update for a known ID SHALL change only the fields that it gives.

#### Scenario: Update for an unknown ID
- **WHEN** the agent sends `tool_call_update` with `toolCallId` `t7` and `title` `Read a.txt`, and sent no `tool_call` for `t7` before
- **THEN** the transcript shows the row `○ Read a.txt`

#### Scenario: Title that arrives later
- **WHEN** the agent sends `tool_call` with `toolCallId` `t1`, `title` `Terminal` and `status` `pending`, and then `tool_call_update` for `t1` with `title` `ls -la`
- **THEN** the transcript shows one row for `t1` with the title `ls -la`
- **AND** the transcript does not show `Terminal`

#### Scenario: Update with one field
- **WHEN** the tool call `t1` has the title `ls -la` and the agent sends `tool_call_update` for `t1` with only `status` `completed`
- **THEN** the row shows `✓ ls -la`

### Requirement: Row of a tool call
A tool call SHALL show as one row: the status mark, the title and then its facts.
The facts SHALL be, in this order: the diff counts, the exit status and the duration.
` · ` SHALL be before each fact. A fact that does not apply SHALL NOT show.

#### Scenario: Row with two facts
- **WHEN** a completed tool call has the title `Edit src/main.rs`, one diff with 3 added lines and 1 removed line, and a duration of 2.1 seconds
- **THEN** the row shows `✓ Edit src/main.rs · +3 -1 · 2.1s`

#### Scenario: Row with no fact
- **WHEN** a completed tool call has the title `Read a.txt`, no diff, no terminal and a duration of 0.2 seconds
- **THEN** the row shows `✓ Read a.txt`

### Requirement: Status marks
The first character of the row SHALL be the mark of the status table.
Each mark SHALL also have a colour of the theme. The mark alone SHALL give the meaning, with no colour.
The mark of `in progress` SHALL be a spinner. With no motion it SHALL be `●` (ASCII `*`).
A tool call is open while its status is `pending`, `in progress` or `paused`. The final statuses are `completed`, `failed` and `cancelled`.

#### Scenario: Status table
- **WHEN** a tool call has a status of this table
- **THEN** its row starts with the mark of that status

| Status | Mark | ASCII mark |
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
- **THEN** the rows start with `✓` and `✗`

### Requirement: Diff counts
A tool call with one or more diffs SHALL show the fact `+A -R`.
A SHALL be the number of added lines and R the number of removed lines, as a sum over its diffs.
For a v2 diff, `lott` SHALL count the lines of the `git_patch` text that start with `+` or `-`. It MUST NOT count the lines that start with `+++` or `---`.
A v2 diff with no `git_patch` text SHALL give no fact.

#### Scenario: One changed line
- **WHEN** a tool call has a diff with `oldText` of the lines `a`, `b`, `c` and `newText` of the lines `a`, `B`, `c`
- **THEN** the row shows `+1 -1`

#### Scenario: New file
- **WHEN** a tool call has a diff with no `oldText` and a `newText` of 3 lines
- **THEN** the row shows `+3 -0`

#### Scenario: Patch of a v2 diff
- **WHEN** a v2 tool call has a diff with a `git_patch` text that has the lines `--- /work/a`, `+++ /work/a`, `-x`, `+y` and `+z`
- **THEN** the row shows `+2 -1`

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
- **WHEN** the text width is 40 columns and a completed tool call has a title of 100 characters and the fact `+3 -1`
- **THEN** the tool call shows on one row that ends with `… · +3 -1`

#### Scenario: Long title in full detail
- **WHEN** the detail is full and a tool call has a title of 100 characters at a text width of 40 columns
- **THEN** the title shows on 3 rows with no `…`

#### Scenario: Empty title
- **WHEN** the agent sends `tool_call` with `title` `` and `name` `read_file`
- **THEN** the row shows `read_file`

#### Scenario: No title and no name
- **WHEN** the agent sends `tool_call_update` for a new ID with only `status` `in_progress`
- **THEN** the row shows `Tool call`

### Requirement: Kinds
The kind of a tool call SHALL decide only if the tool call can be in a group.
A tool call of each kind SHALL show as an ordinary row with the status mark and the title.
An unknown kind SHALL count as `other`.
A tool call of kind `think` MUST NOT show as a thought and MUST NOT follow the thoughts mode.

#### Scenario: Kind table
- **WHEN** the agent sends a completed tool call with the title `Work` and a kind of this table
- **THEN** the transcript shows the row `✓ Work`

| Kind | Can be in a group |
| --- | --- |
| `read` | yes |
| `search` | yes |
| `edit` | no |
| `delete` | no |
| `move` | no |
| `execute` | no |
| `think` | no |
| `fetch` | no |
| `switch_mode` | no |
| `other` | no |
| `_custom` (unknown) | no |

#### Scenario: Think tool call with hidden thoughts
- **WHEN** `transcript.thoughts` is `hidden` and the agent sends a tool call of kind `think` with the title `Plan the steps`
- **THEN** the transcript shows the row with `Plan the steps`

### Requirement: Compact detail
In compact detail a tool call SHALL show its row and no content, with four exceptions.
The exceptions are: a diff, the content of a failed tool call, the output of a display terminal that runs, and a `session` line.
The locations, the permission outcome, the raw input and the raw output SHALL NOT show.

#### Scenario: Completed read
- **WHEN** the detail is compact and a completed tool call of kind `fetch` has the text content `page body`
- **THEN** the transcript shows the row of the tool call
- **AND** the transcript does not show `page body`

### Requirement: Diff in compact detail
In compact detail each diff SHALL show its header and up to `transcript.diff_lines` lines.
When the diff has more lines, the line `… +N lines` SHALL follow. N SHALL be the number of lines that do not show.
A diff SHALL show for each status of the tool call.

#### Scenario: Diff longer than the limit
- **WHEN** `transcript.diff_lines` is 40 and a tool call has a diff of 100 lines
- **THEN** the transcript shows the first 40 lines of the diff and then `… +60 lines`

#### Scenario: Diff of a pending tool call
- **WHEN** a tool call with the status `pending` has a diff of 5 lines
- **THEN** the transcript shows the 5 lines of the diff under the row

### Requirement: Failed tool call in compact detail
In compact detail a failed tool call SHALL show each of its content items under the row.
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
- **THEN** the transcript shows `Permission denied: rm` under the row and no `… +`

### Requirement: Running terminal in compact detail
In compact detail a display terminal that runs SHALL show its last `transcript.tool_output_lines` lines of output under the row.
When the terminal ends and the tool call did not fail, the output SHALL NOT show.

#### Scenario: Command that prints
- **WHEN** a display terminal runs and got the output lines `l1` to `l20`
- **THEN** the transcript shows `l16` to `l20` under the row of its tool call

#### Scenario: Command that ends well
- **WHEN** a display terminal that showed 5 output lines ends with the exit code 0, and its tool call gets the status `completed`
- **THEN** the transcript shows the row of the tool call and no output line

### Requirement: Full detail
In full detail a tool call SHALL show, in this order: the full title, each content item, the locations, the permission outcome, the raw input and the raw output.
Each content item SHALL show all its lines.
Full detail SHALL show each tool call as its own row.

#### Scenario: Completed tool call in full detail
- **WHEN** the detail is full and a completed tool call has the text content `page body` and the location `/work/a.rs`
- **THEN** the transcript shows the row, then `page body`, then `a.rs`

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
A group is two or more completed tool calls of kind `read` or `search` that are next to each other.
In compact detail a group SHALL show as one row. The row SHALL be `✓ Explored` and then the counts: ` · N reads` and ` · N searches`.
One tool call SHALL show as `1 read` or `1 search`. A count of 0 SHALL NOT show.
An item that shows no row SHALL NOT separate two tool calls.

#### Scenario: Reads and a search
- **WHEN** the agent sends 3 completed tool calls of kind `read` and then 1 completed tool call of kind `search`, with no item between them
- **THEN** the transcript shows the one row `✓ Explored · 3 reads · 1 search`

#### Scenario: Only reads
- **WHEN** the agent sends 2 completed tool calls of kind `read`
- **THEN** the transcript shows `✓ Explored · 2 reads`

#### Scenario: One read alone
- **WHEN** the agent sends an agent message, 1 completed tool call of kind `read` with the title `Read a.txt`, and an agent message
- **THEN** the transcript shows the row `✓ Read a.txt`

#### Scenario: Hidden thought between two reads
- **WHEN** `transcript.thoughts` is `hidden` and the agent sends a completed read, a thought and a completed read
- **THEN** the transcript shows `✓ Explored · 2 reads`

### Requirement: Tool calls that are not in a group
A tool call that is not completed MUST NOT be in a group. It SHALL show its own row.
Such a tool call SHALL separate the tool calls before it from the tool calls after it.
Full detail SHALL show no group.

#### Scenario: Failed read between reads
- **WHEN** the agent sends 2 completed reads, 1 failed read with the title `Read b.txt` and 2 completed reads
- **THEN** the transcript shows `✓ Explored · 2 reads`, then `✗ Read b.txt`, then `✓ Explored · 2 reads`

#### Scenario: Full detail
- **WHEN** the detail is full and the agent sends 3 completed reads
- **THEN** the transcript shows 3 rows and no `Explored`

### Requirement: Updates of a group
An update for a tool call of a group MUST NOT open the group. The counts SHALL follow the update.
When a tool call next to a group becomes completed and has the kind `read` or `search`, it SHALL join the group.
When a tool call of a group gets a status that is not `completed`, it SHALL leave the group.

#### Scenario: Read that completes
- **WHEN** the transcript shows `✓ Explored · 2 reads` and under it a read that is in progress, and the agent sends status `completed` for that read
- **THEN** the transcript shows the one row `✓ Explored · 3 reads`

#### Scenario: New content for a read of a group
- **WHEN** the transcript shows `✓ Explored · 2 reads` and the agent sends new content for one of the reads
- **THEN** the transcript shows the one row `✓ Explored · 2 reads`

### Requirement: Group in the viewer
In the viewer, `view.toggle_item` on a group SHALL show the rows of its tool calls in place of the group row.
`view.toggle_item` on one of these rows SHALL open or fold that tool call.
The group row SHALL show again when `view.toggle_all` folds each item, and after `transcript.detail_toggle`.

#### Scenario: Open a group
- **WHEN** the item cursor of the viewer is on `✓ Explored · 2 reads` and the user presses `Enter`
- **THEN** the viewer shows the two rows of the reads
- **AND** the viewer does not show `Explored`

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
For a diff with an old text and a new text, `lott` SHALL compute a line diff. It SHALL compare lines without their line ends.
The diff SHALL show in hunks with 3 context lines, the common default of diff tools.
An added line SHALL have `+` before its text and a removed line SHALL have `-`.
Each context line and each added line SHALL show its line number in the new text.
A row `⋮` (ASCII `...`) SHALL be between two hunks.

#### Scenario: One changed line in a long file
- **WHEN** a diff has an `oldText` with the lines `l1` to `l20`, and a `newText` that is the same with `L10` as line 10
- **THEN** the diff shows `l7` to `l9` with the numbers 7 to 9, then `-l10`, then `+L10` with the number 10, then `l11` to `l13`
- **AND** the diff does not show `l6` or `l14`

#### Scenario: Two hunks
- **WHEN** a diff of a file of 40 lines changes line 2 and line 38
- **THEN** the diff shows two hunks with a row `⋮` between them

#### Scenario: Only the line ends differ
- **WHEN** a diff has an `oldText` with the line end `CR LF` and a `newText` with the same lines and the line end `LF`
- **THEN** the diff shows `No change`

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
- **THEN** the diff shows `-a` and `+b`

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
- **THEN** the diff shows `notes.txt (new file)`, then `+a` with the number 1 and `+b` with the number 2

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
The line SHALL show in compact and in full detail.
The capability `subagents` owns the action that opens the child session.

#### Scenario: Tool call that starts a subagent
- **WHEN** the detail is compact and a tool call has the content item `session` for a child session with the title `Review the tests`
- **THEN** the transcript shows `→ Subagent Review the tests` under the row of the tool call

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
- **THEN** the row of `t1` starts with `◌`

#### Scenario: Interrupted turn
- **WHEN** the tool call `t1` is in progress, the user interrupts the turn and the agent answers `session/prompt` with `stopReason` `cancelled`
- **THEN** the row of `t1` starts with `⊘`

#### Scenario: Update after the end of the turn
- **WHEN** the row of `t1` starts with `◌` and the agent sends `tool_call_update` for `t1` with status `completed`
- **THEN** the row of `t1` starts with `✓`

### Requirement: Tool calls when the agent exits
When the agent process exits, each open tool call of each session SHALL get the status `stopped`.
Each display terminal that still runs SHALL then show the exit line `ended`.

#### Scenario: Agent exits during a command
- **WHEN** a tool call with a display terminal is in progress and the agent process exits
- **THEN** the row of the tool call starts with `◌`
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
- **WHEN** the agent answers `tool_call/cancel` for `t1` with a result and then sends `tool_call_update` for `t1` with status `cancelled`
- **THEN** the row of `t1` starts with `●` after the response and with `⊘` after the update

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
While a session loads, an open tool call SHALL show the mark of its status with no motion.
When a v1 load ends, each open tool call from the replay SHALL get the status `stopped`.

#### Scenario: Replay with an open tool call
- **WHEN** the replay of `session/load` has `tool_call` `t1` with status `in_progress` and no later update for `t1`, and the agent answers the request
- **THEN** the row of `t1` starts with `◌`
- **AND** the row shows no duration

#### Scenario: Replay with a completed tool call
- **WHEN** the replay has `tool_call` `t2` with status `pending` and then `tool_call_update` for `t2` with status `completed`
- **THEN** the row of `t2` starts with `✓` and shows no duration
