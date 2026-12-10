# tool-calls Specification

## Purpose

The tool-calls capability shows what the agent does: the row of each tool call, its status, its diffs, its terminal output, and run rows that group tool calls.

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

### Requirement: Raw data is not parsed
`lott` MUST NOT read the raw input or the raw output to find a command, a path or a diff.
`lott` SHALL show only what the title, the content and the locations say.

#### Scenario: Command only in the raw input
- **WHEN** the detail is compact and the agent sends a tool call of kind `execute` with `title` `Terminal` and `rawInput` `{"command":"rm -rf /tmp/x"}`
- **THEN** the row shows `Terminal`
- **AND** the transcript does not show `rm -rf /tmp/x`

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
- **WHEN** the detail is full and a tool call of kind `other` has a text content item with the source `**ok**`
- **THEN** the transcript shows `ok` in bold

#### Scenario: Image content
- **WHEN** the icon form is `unicode`, the detail is full and a tool call of kind `other` has a content item with an `image` block of type `image/png` and 2048 bytes
- **THEN** the transcript shows `▣ Image · image/png · 2.0 KiB`

#### Scenario: Unknown content type
- **WHEN** the detail is full and a v2 tool call of kind `other` has a content item of the type `chart`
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
The line SHALL show in compact and in full detail, in the body of the tool row.
The capability `subagents` owns the action that opens the child session.

#### Scenario: Tool call that starts a subagent
- **WHEN** the detail is compact and a tool call of kind `other` has the content item `session` for a child session with the title `Review the tests`
- **THEN** the transcript shows `→ Subagent Review the tests` under the tool row of the tool call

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
`lott` SHALL record the outcome of each permission request on its tool call: the kind and the name of the selected option, or `cancelled`.
The row of the tool call SHALL show the outcome as the permission fact. `lott` SHALL show no other line for the outcome.

#### Scenario: Selected option
- **WHEN** the user answers the permission request of the tool call `t1` with the option `Yes, and don't ask again` of kind `allow_always` and the detail is full
- **THEN** the row of `t1` shows the fact `allowed always`
- **AND** the transcript does not show `Permission:`

#### Scenario: Cancelled request
- **WHEN** a permission request of the tool call `t1` waits, the user interrupts the turn and the detail is full
- **THEN** the row of `t1` shows the fact `cancelled`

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
