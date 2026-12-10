# transcript Specification

## Purpose

The transcript capability shows the timeline of a session: the order and the look of its items, the scroll, the viewer, the search, the copy and the export.

## Requirements

### Requirement: Order of items
Items SHALL show in the order of their first update.
A later update SHALL change its item in place and MUST NOT move it.

#### Scenario: Late update of an earlier tool call
- **WHEN** the agent sends `tool_call` with `toolCallId` `t1`, then `agent_message_chunk` with the text `Done`, then `tool_call_update` for `t1` with status `completed`
- **THEN** the row of `t1` is above the message `Done`
- **AND** the row of `t1` shows the completed mark

### Requirement: Chunks with a message ID
A chunk with a message ID SHALL append to the item of the same kind that has that ID.
When no such item exists, the chunk SHALL make a new item at the end of the timeline.
The kinds are user message, agent message and thought. Items of different kinds with the same ID SHALL stay different items.

#### Scenario: Two messages that interleave
- **WHEN** the agent sends three `agent_message_chunk` updates: `A1` with `messageId` `m1`, `B1` with `messageId` `m2`, `A2` with `messageId` `m1`
- **THEN** the transcript shows the agent message `A1A2` and then the agent message `B1`

#### Scenario: One ID for a thought and a message
- **WHEN** the agent sends `agent_thought_chunk` with the text `think` and `agent_message_chunk` with the text `say`, each with `messageId` `m1`
- **THEN** the timeline has one thought and one agent message

### Requirement: Chunks without a message ID
For a chunk without a message ID, `lott` SHALL look at the last item of the timeline.
When that item has the same kind and no ID, the chunk SHALL append to it.
In each other case the chunk SHALL start a new item.

#### Scenario: Chunks of one message
- **WHEN** the agent sends two `agent_message_chunk` updates without `messageId`: `Hel` and `lo`
- **THEN** the timeline has one agent message with the text `Hello`

#### Scenario: Tool call between two chunks
- **WHEN** the agent sends `agent_message_chunk` `A`, then `tool_call` `t1`, then `agent_message_chunk` `B`, all without `messageId`
- **THEN** the timeline has three items: the agent message `A`, the tool call `t1` and the agent message `B`

#### Scenario: Chunk after an item with an ID
- **WHEN** the agent sends `agent_message_chunk` `A` with `messageId` `m1` and then `agent_message_chunk` `B` without `messageId`
- **THEN** the timeline has two agent messages

### Requirement: Blocks of one message
Adjacent text blocks of one message SHALL join with no separator.
A block that is not text SHALL show on its own line, at its place between the text.

#### Scenario: Text in three chunks
- **WHEN** the agent sends the text chunks `one`, ` two` and ` three` for one message
- **THEN** the transcript shows `one two three` on one line

#### Scenario: Image between two texts
- **WHEN** the icon form is `unicode` and the agent sends for one agent message the text `Before`, an `image` block of type `image/png` with 2048 bytes, and the text `After`
- **THEN** the transcript shows the lines `Before`, `▣ Image · image/png · 2.0 KiB` and `After`

### Requirement: Prompt of the user in the timeline
`lott` SHALL add a user message with the prompt to the timeline when it sends the prompt.
The item SHALL show before the agent answers.

#### Scenario: Agent that sends no echo
- **WHEN** the user sends the prompt `fix the test` and the agent sends only `agent_message_chunk` `ok`
- **THEN** the transcript shows the user message `fix the test` and then the agent message `ok`

### Requirement: Echo of the prompt in v1
This rule applies in v1 to a user chunk without a message ID.
While the prompt of the user is the last item of the timeline, the chunk SHALL change that item.
It MUST NOT make a new item.
The first such chunk SHALL replace the content of the item. Later chunks SHALL append to it.

#### Scenario: Echo with the same text
- **WHEN** the user sends the prompt `fix the test` and the agent sends `user_message_chunk` `fix the test`
- **THEN** the timeline has one user message with the text `fix the test`

#### Scenario: Echo in two chunks with other text
- **WHEN** the user sends the prompt `fix it` and the agent sends the `user_message_chunk` updates `fix it ` and `[1 file]`
- **THEN** the timeline has one user message with the text `fix it [1 file]`

### Requirement: User chunks at other times
A user chunk without a message ID SHALL be an echo only while the prompt of the user is the last item.
At each other time it SHALL follow the rule for chunks without a message ID.

#### Scenario: Replay of a stored session
- **WHEN** a session loads and the agent sends `user_message_chunk` `hello`, `agent_message_chunk` `hi` and `user_message_chunk` `more`
- **THEN** the timeline has three items: the user message `hello`, the agent message `hi` and the user message `more`

#### Scenario: User chunk after the answer started
- **WHEN** the user sends the prompt `a`, and the agent sends `agent_message_chunk` `b` and then `user_message_chunk` `c`
- **THEN** the timeline has the user message `a`, the agent message `b` and the user message `c`

### Requirement: Prompt with a message ID
When the agent gives a message ID to the prompt, the user message that `lott` added SHALL get that ID.
A user message update with that ID SHALL change that item.
An item with that ID can arrive before the agent gives the ID.
The two items SHALL then become one item at the place of the prompt, with the content from the agent.

#### Scenario: Response before the user message
- **WHEN** in v2 the user sends `fix`, the agent answers `session/prompt` with `messageId` `u1` and then sends `user_message` with `messageId` `u1` and the text `fix (2 files)`
- **THEN** the timeline has one user message with the text `fix (2 files)`

#### Scenario: User message before the response
- **WHEN** in v2 the user sends `fix`, the agent sends `user_message` with `messageId` `u1` and the text `fix`, and then answers `session/prompt` with `messageId` `u1`
- **THEN** the timeline has one user message with the text `fix`

### Requirement: Look of a user message
A user message SHALL show as a block: a plane of the role `user_background` under each of its rows, from column 0 to the last column.
The user icon SHALL be in column 1 of the first row. The text SHALL show from column 4, as plain text. `lott` MUST NOT read it as Markdown.
The icon and the text SHALL have the role `user`. At the colour depth `none`, the text SHALL be bold.

#### Scenario: Markdown marks in a prompt
- **WHEN** the user sends the prompt `use **bold** and # here`
- **THEN** the transcript shows the user icon and `use **bold** and # here`

#### Scenario: Prompt with two lines
- **WHEN** the user sends a prompt with the lines `first` and `second`
- **THEN** the transcript shows `first` and under it `second`, which starts in column 4

#### Scenario: Plane as wide as the text
- **WHEN** the screen has 80 columns and the user sends the prompt `hi`
- **THEN** columns 0 to 79 of the row have the role `user_background`

#### Scenario: Plane under each row of a wrapped message
- **WHEN** the screen has 52 columns and the user sends a prompt that wraps to two rows, the second of them 24 characters long
- **THEN** columns 0 to 51 of each of the two rows have the role `user_background`

#### Scenario: Block at the smallest screen
- **WHEN** the terminal has 40 columns and 10 rows and the user sends the prompt `fix`
- **THEN** the row of the message has the user icon in column 1 and `fix` from column 4
- **AND** columns 0 to 39 of the row have the role `user_background`

#### Scenario: Block at 16 colours
- **WHEN** `ui.theme` is `terminal`, `ui.colors` is `16`, the background is `dark` and the user sends the prompt `hi`
- **THEN** the cells of the row of the message have the ANSI colour bright black as their background
- **AND** the terminal receives no sequence that starts with `CSI 38 ; 2`, `CSI 48 ; 2`, `CSI 38 ; 5` or `CSI 48 ; 5`

#### Scenario: Block with no colour
- **WHEN** `ui.colors` is `none` and the user sends the prompt `hi`
- **THEN** the terminal receives no SGR parameter from 40 to 49 and none from 100 to 107
- **AND** `hi` has the style bold

#### Scenario: Selected user message in the viewer
- **WHEN** the screen has 80 columns and the item cursor of the viewer is on the user message `hi`
- **THEN** column 0 of the row holds the selection bar `▌`
- **AND** columns 1 to 79 of the row have the role `user_background`

### Requirement: Attachments in a user message
In a user message, a `resource_link` block with a `file` URI SHALL show as the chip `@<path>`.
A `resource` block with a `file` URI SHALL show in the same way.
The path SHALL be relative to the session directory when the file is inside it.
An `image` block SHALL show as the chip `[Image #N]`. N counts the images of that message from 1.
Each other block that is not text SHALL show as in an agent message. Each chip and each other block SHALL show from column 4, on the plane of the message.

#### Scenario: File and image
- **WHEN** the session directory is `/work` and the user sends a prompt with the text `see`, the file `/work/src/main.rs` and one image
- **THEN** the user message shows `see`, `@src/main.rs` and `[Image #1]`

#### Scenario: File outside the session directory
- **WHEN** the session directory is `/work` and a user message has a `resource_link` block with the URI `file:///etc/hosts`
- **THEN** the user message shows `@/etc/hosts`

#### Scenario: Attachments on the plane
- **WHEN** the screen has 80 columns and the user sends a prompt with the text `see` and the file `/work/src/main.rs`, in the session directory `/work`
- **THEN** each row of the message that shows `see` or `@src/main.rs` has the role `user_background` in columns 0 to 79

### Requirement: Markdown in an agent message
The text of an agent message SHALL show as Markdown, with each construct of the Markdown table.
A construct that is not in the table SHALL show as its source text.

#### Scenario: Markdown table
- **WHEN** an agent message has the source of a row of this table
- **THEN** the transcript shows the display of that row

| Construct | Source | Display |
| --- | --- | --- |
| Heading | `## Title` | `Title` in bold, with no `#` mark |
| Bold | `**b**` | `b` in bold |
| Italic | `*i*` | `i` in italic |
| Strike | `~~s~~` | `s` with a line through it |
| Inline code | `` `c` `` | `c` with the theme role `code_background` and no backticks |
| Link | `[text](https://a.example)` | The capability `content-safety` owns the display |
| Image | `![alt](https://a.example/i.png)` | The same as a link with the text `alt` |
| Unordered list | `- a` | `• a` (ASCII `- a`) |
| Ordered list | `3. a` and then `3. b` | `3. a` and then `4. b` |
| Nested list | A list item inside a list item | 2 more columns of indent for each level |
| Task list | `- [ ] a` and `- [x] b` | `[ ] a` and `[x] b` |
| Block quote | `> q` | `│ q` (ASCII `> q`), dim |
| Fenced code block | Three backticks, `rust`, the code, three backticks | A code block with the label `rust` |
| Indented code block | Lines with 4 spaces of indent | A code block with no label |
| Table | Rows with pipe characters and a header rule | A table |
| Horizontal rule | `---` | A row of `─` (ASCII `-`) as wide as the text |
| Hard line break | Two spaces or a backslash at the end of a line | The text continues on a new row |
| Soft line break | One line break in a paragraph | One space |
| HTML | `<b>x</b>` | The source text `<b>x</b>` |

#### Scenario: Construct that is not in the table
- **WHEN** an agent message has the text `Water is H~2~O[^1]`
- **THEN** the transcript shows `Water is H~2~O[^1]`

### Requirement: Markdown of a message that is not complete
`lott` SHALL draw the text of each chunk when the chunk arrives.
A construct that is open at the end of the text SHALL show as if it were closed there.

#### Scenario: Open code fence
- **WHEN** the text of an agent message so far is three backticks, `rust`, a line break and `fn main() {`
- **THEN** the transcript shows a code block with the label `rust` and the line `fn main() {`
- **AND** the transcript shows no backtick

#### Scenario: Open bold
- **WHEN** the text of an agent message so far is `**impor`
- **THEN** the transcript shows `impor` in bold and no `*`

#### Scenario: Fence that closes later
- **WHEN** a message has an open code fence with the line `a` and the agent then sends a line break, three backticks, a line break and `Done`
- **THEN** the code block has only the line `a`
- **AND** `Done` shows under the block as normal text

### Requirement: Code blocks
When the source gives a language label, a code block SHALL show the label on a dim row above the code.
The code SHALL keep its spaces and its line breaks and SHALL have the theme role `code_background`.
A line that is wider than the text width SHALL continue on the next row.
A code block MUST NOT need a horizontal scroll.

#### Scenario: Long line
- **WHEN** the text width is 80 columns and a code block has one line of 200 characters
- **THEN** the line shows on 3 rows
- **AND** no character of the line is missing

#### Scenario: Block with no label
- **WHEN** an agent message has a fenced code block with no language and the line `x = 1`
- **THEN** the transcript shows `x = 1` with the code background and no label row

### Requirement: Syntax colour
When `transcript.syntax_highlight` is true, `lott` SHALL colour a code block whose label names a language of the language table of the `themes` capability.
In each other case the code SHALL show with no syntax colour.

#### Scenario: Known label
- **WHEN** `transcript.syntax_highlight` is true and a code block has the label `golang` and the line `x := "a"`
- **THEN** the code has more than one colour

#### Scenario: Unknown language
- **WHEN** a code block has the label `zzz`
- **THEN** the block shows the label `zzz`
- **AND** the code has no syntax colour

#### Scenario: Setting is off
- **WHEN** `transcript.syntax_highlight` is false and a code block has the label `rust`
- **THEN** the code has no syntax colour

### Requirement: Tables
A table SHALL show `│` (ASCII `|`) between its columns. The header SHALL be bold, with a rule under it.
When the table fits in the text width, each column SHALL be as wide as its widest cell.
When it does not fit, `lott` SHALL make the widest column 1 column narrower, and repeat this until the table fits.
Of equal columns, the rightmost SHALL change.
The text of a cell SHALL wrap in its column.

#### Scenario: Table that fits
- **WHEN** the text width is 80 columns and a table has the header `Name`, `Note` and the row `a`, `b`
- **THEN** the columns are 4 columns wide and no cell wraps

#### Scenario: Wide cell
- **WHEN** the text width is 60 columns and a table has the header `Name`, `Note` and a row whose second cell has 200 characters
- **THEN** the first column is 4 columns wide
- **AND** the second cell shows on more than one row and no row is wider than 60 columns

### Requirement: Tables as stacked records
When the table rule would make a column narrower than 6 columns, the table SHALL show as stacked records.
The reason is that shorter cells are not readable.
Each row of the table SHALL then be one record: one line `<header>: <value>` for each cell.
One empty row SHALL be between two records.
A column with an empty header SHALL use its column number as the header.

#### Scenario: Ten columns on a narrow screen
- **WHEN** the text width is 40 columns and a table has 10 columns with the headers `C1` to `C10` and one row with the cells `v1` to `v10`
- **THEN** the transcript shows the lines `C1: v1` to `C10: v10`, one under the other
- **AND** the transcript shows no `│`

### Requirement: Blocks that are not text
A block that is not text SHALL show as the block table tells. `lott` MUST NOT draw an image or play audio.
A size SHALL use a binary unit: `512 B`, `2.0 KiB`, `4.5 MiB`. For `image`, `audio` and blob blocks it SHALL be the size after the base64 decoding.
A `resource_link` SHALL show its `title`, or its `name`, as a link, and ` · <size>` when the agent gives `size`. Full detail SHALL also show its URI and `description` below.

#### Scenario: Block table
- **WHEN** the icon form is `unicode` and a message has a block of a row of this table
- **THEN** the transcript shows the display of that row

| Block | Display |
| --- | --- |
| `image` with `mimeType` `image/png` and 2048 bytes | `▣ Image · image/png · 2.0 KiB` |
| `audio` with `mimeType` `audio/wav` and 4096 bytes | `♪ Audio · audio/wav · 4.0 KiB` |
| `resource_link` with `name` `spec` and `uri` `https://a.example/spec` | `↗ spec` as a link |
| `resource_link` with `name` `spec`, `title` `The spec`, `size` 2048 and `uri` `https://a.example/spec` | `↗ The spec · 2.0 KiB` as a link |
| `resource` with `text` of 40 lines and `uri` `file:///work/a.rs` | A folded block `▸ file:///work/a.rs (40 lines)` (ASCII `>`) |
| `resource` with `blob` of 512 bytes, `uri` `file:///work/a.pdf` and `mimeType` `application/pdf` | `[File: file:///work/a.pdf, application/pdf, 512 B]` |
| `resource` with `blob` of 512 bytes, `uri` `file:///work/a.bin` and no `mimeType` | `[File: file:///work/a.bin, 512 B]` |
| A block of the unknown type `video` | `[Unsupported content: video]` |

#### Scenario: Resource link in full detail
- **WHEN** the detail is full and a message has a `resource_link` with `name` `spec`, `uri` `https://a.example/spec` and `description` `The API spec`
- **THEN** the transcript shows `↗ spec`, then `https://a.example/spec`, then `The API spec`

#### Scenario: Media in ASCII
- **WHEN** `ui.ascii` is true and a message has an `image` block with `mimeType` `image/png` and 2048 bytes
- **THEN** the transcript shows `i Image · image/png · 2.0 KiB`

### Requirement: Embedded text resource
An embedded text resource SHALL show folded in compact detail and open in full detail.
The open block SHALL show the open item icon of the `icons` capability, a space and `<uri> (N lines)`. The text SHALL show below as a code block.
The file extension of the URI SHALL select the syntax colour.

#### Scenario: Open an embedded text
- **WHEN** the icon form is `unicode`, a message has an embedded text resource with the URI `file:///work/a.rs` and 3 lines, and the detail is full
- **THEN** the transcript shows `▾ file:///work/a.rs (3 lines)` and the 3 lines

### Requirement: Folded thoughts
In the mode `folded`, a thought SHALL be one row in the role `thought`: the icon in column 1, and from column 4 the word, the duration, ` · ` and one line cut with `…`. With no such line, ` · ` SHALL NOT show.
While it streams, the word SHALL be `Thinking` and the line the newest line that is not empty. After it, the word SHALL be `Thought` and the line the first line that is not empty.
A thought streams while it is the item of the newest update of its session and the session is `running`.

#### Scenario: Thought that streams
- **WHEN** the thoughts mode is `folded`, the session is `running`, the first chunk arrived 3 seconds before, and the agent sent `agent_thought_chunk` updates with the lines `Read the file` and then `Check the port`
- **THEN** the transcript shows the one row `Thinking 3s · Check the port`

#### Scenario: Thought that ended
- **WHEN** the thoughts mode is `folded`, and the agent sends `agent_thought_chunk` updates with the lines `Read the file` and `Check the port` over 8 seconds, and then `agent_message_chunk` `Done`
- **THEN** the thought row shows `Thought 8s · Read the file`

#### Scenario: Thought with no text yet
- **WHEN** the thoughts mode is `folded`, the session is `running` and the first chunk of a thought is a line break, 2 seconds before
- **THEN** the thought row shows `Thinking 2s` with no ` · `

#### Scenario: Long first line
- **WHEN** the thoughts mode is `folded`, the screen is 40 columns wide and the first line of a thought has 100 characters
- **THEN** the text of the thought row ends with `…` in column 38

### Requirement: Thoughts toggle
The action `transcript.thoughts_toggle` SHALL change the thoughts mode of the visible session view.
`folded` SHALL change to `shown`. `shown` SHALL change to `folded`. `hidden` SHALL change to `shown`.
The footer SHALL show the message `Thoughts shown` or `Thoughts folded`.
The action MUST NOT change the thoughts mode of a different session view.

#### Scenario: Show the thoughts
- **WHEN** the thoughts mode is `folded` and the user presses `Alt+T`
- **THEN** each thought of the visible session shows its full text
- **AND** the footer shows `Thoughts shown`

#### Scenario: Other session keeps its mode
- **WHEN** `transcript.thoughts` is `shown`, and the user runs `transcript.thoughts_toggle` in session A and then makes session B visible
- **THEN** the thoughts of session B show their full text

### Requirement: Detail of a session view
Each session view SHALL have a detail: `quiet`, `compact` or `full`. A new session view SHALL have the value of `transcript.detail`.
The detail here is: the text of a folded thought, an embedded text resource and a compaction summary.
`tool-calls` defines the rows of a tool call.
Quiet and compact detail SHALL fold the detail. Full detail SHALL show it. For an item that is not a tool call, quiet detail SHALL be the same as compact detail. A thought in the `hidden` mode SHALL stay hidden.

#### Scenario: Full detail shows a folded thought
- **WHEN** the thoughts mode is `folded`, the detail is full and a thought has the lines `one` and `two`
- **THEN** the transcript shows `one` and `two`

#### Scenario: Default detail of a new view
- **WHEN** the configuration file is empty and the user makes a new session
- **THEN** the session view has quiet detail

#### Scenario: Quiet detail folds a thought
- **WHEN** the thoughts mode is `folded`, the detail is quiet and a thought has the lines `one` and `two`
- **THEN** the transcript shows the one thought row and does not show `two`

### Requirement: Detail toggle
The action `transcript.detail_toggle` SHALL change the detail of the visible session view to the next one in the order `quiet`, `compact`, `full`, and then `quiet` again.
The footer SHALL show the message `Quiet detail`, `Compact detail` or `Full detail`.
The action MUST NOT change the detail of a different session view.

#### Scenario: Toggle to full detail
- **WHEN** the detail is compact and the user presses `Ctrl+O`
- **THEN** the detail of the visible session view is full
- **AND** the footer shows `Full detail`

#### Scenario: Other session keeps its detail
- **WHEN** the user runs `transcript.detail_toggle` in session A and then makes session B visible
- **THEN** session B shows quiet detail

#### Scenario: Cycle of the three levels
- **WHEN** the detail is quiet and the user presses `Ctrl+O` three times
- **THEN** the detail is compact, then full, then quiet
- **AND** the footer shows `Compact detail`, then `Full detail`, then `Quiet detail`

### Requirement: Items that the user opened or folded
An item that the user opened or folded in the viewer SHALL keep that state.
A run row and a child row are items for this rule. The state SHALL apply in the viewer and in the transcript.
The state SHALL win over the detail of the session view.
The action `transcript.detail_toggle` SHALL remove the state from each item of that view.

#### Scenario: Opened item stays open
- **WHEN** the detail is compact, the user opens one tool call in the viewer and closes the viewer
- **THEN** the transcript shows that tool call in full detail and each other item in compact detail

#### Scenario: Detail toggle clears the state
- **WHEN** the detail is compact, the user opens one tool call in the viewer, closes the viewer and presses `Ctrl+O` three times
- **THEN** the transcript shows that tool call in compact detail

#### Scenario: Opened run row stays open
- **WHEN** the detail is quiet, the user opens one run row in the viewer and closes the viewer
- **THEN** the transcript shows that run row opened and each other run row folded

#### Scenario: Detail toggle folds a run row
- **WHEN** the detail is quiet, the user opens one run row and shows one child row, and presses `Ctrl+O` three times
- **THEN** the run row shows folded, and its child row shows folded after the user opens it again

### Requirement: Text width
The text of the transcript SHALL wrap at the width of the text column: from column 4 to the column before the last.
When `ui.max_width` is not 0 and is smaller than that width, the text SHALL wrap at `ui.max_width` columns from column 4.
A value from 1 to 39 SHALL count as 40, the smallest screen width.
A line SHALL wrap between words. A word that is wider than the text width SHALL break at that width.

#### Scenario: Wide screen with a limit
- **WHEN** the screen is 120 columns wide, `ui.max_width` is 80 and an agent message has one line of 300 characters
- **THEN** no transcript row has text of the message after column 83

#### Scenario: Limit larger than the screen
- **WHEN** the screen is 60 columns wide and `ui.max_width` is 80
- **THEN** the text wraps at 55 columns, in columns 4 to 58

### Requirement: Follow the end
The transcript SHALL follow the end of the timeline while the view is at the end.
A scroll up SHALL stop the follow.
While the transcript does not follow, new content MUST NOT move the rows on the screen.
The action `transcript.bottom` and a scroll down that reaches the end SHALL start the follow again.

#### Scenario: New text while the view follows
- **WHEN** the view is at the end and the agent sends `agent_message_chunk` `new line`
- **THEN** the last row of the timeline is in view

#### Scenario: New text after a scroll up
- **WHEN** the user presses `PageUp` and the agent then sends 50 lines of text
- **THEN** each transcript row above the last one shows the same text as before

### Requirement: New items row
While the transcript does not follow, `lott` SHALL count the new items as N.
An item is new when it got its first update after the follow stopped and it shows a row.
When N is 1 or more, the last transcript row SHALL show `↓ N new` (ASCII `v N new`).
An item that only grows SHALL NOT change N. When the follow starts again, the row SHALL go away.

#### Scenario: Three new items
- **WHEN** the user scrolls up and the agent then sends one agent message and two tool calls
- **THEN** the last transcript row shows `↓ 3 new`

#### Scenario: Back to the end
- **WHEN** the last transcript row shows `↓ 3 new` and the user presses `Ctrl+End`
- **THEN** the last row of the timeline is in view
- **AND** no row shows `↓ 3 new`

#### Scenario: Item that grows
- **WHEN** the user scrolls up while an agent message streams and the agent sends more chunks of that message
- **THEN** no row shows `new`

### Requirement: Scroll actions
`transcript.scroll_up` and `transcript.scroll_down` SHALL scroll by half of the transcript height, rounded down, and by 1 row or more.
`transcript.top` SHALL show the first row of the timeline. `transcript.bottom` SHALL show the last row.
At the start or at the end, a scroll in that direction SHALL have no effect.
The four actions SHALL work while a dialog is open.

#### Scenario: Half a page
- **WHEN** the transcript has 20 rows, the timeline has 200 rows and the user presses `PageUp`
- **THEN** the view moves up by 10 rows

#### Scenario: Scroll while a permission dialog is open
- **WHEN** a permission dialog is open and the user presses `PageUp`
- **THEN** the transcript scrolls up
- **AND** the dialog stays open with no answer

### Requirement: Resize
A change of the terminal size SHALL keep the place of the view.
The first transcript row SHALL show the row that holds the first character of the old first row.
When the transcript follows the end, it SHALL show the end after the change.

#### Scenario: Resize after a scroll up
- **WHEN** the first transcript row starts with the text `Step 4` of an agent message and the terminal width changes from 100 to 60 columns
- **THEN** the first transcript row starts with `Step 4`

#### Scenario: Resize while the view follows
- **WHEN** the view follows the end and the terminal height changes from 30 to 20 rows
- **THEN** the last row of the timeline is in view

### Requirement: Sticky prompt
The turn in view starts at the newest user message at or before the top item of the view.
When the first row of that message is above the view, the first transcript row SHALL show the message.
The row SHALL show the user icon in column 1 and, from column 4, the first line of the message, dim, cut to the text column with `…`.
The row SHALL NOT show when the transcript has fewer than 3 rows, because it would hide the content.

#### Scenario: Long answer
- **WHEN** the user sent `explain the port race` and the answer of the agent fills more than the transcript
- **THEN** the first transcript row shows the user icon and `explain the port race`, dim

#### Scenario: Prompt in view
- **WHEN** the timeline has the user message `hi` and the agent message `ok`, and each row of them is in view
- **THEN** the transcript shows `hi` one time

### Requirement: Notes
A note SHALL show the mark of its kind in column 1 and its text as plain text from column 4.
The marks SHALL be: information `·` (ASCII `-`), warning `!`, error `✗` (ASCII `x`). The mark SHALL have the role of its kind.
The text of an information note SHALL be dim. The capability that writes a note gives its kind. A note with no kind SHALL be an information note.
A note that is wider than the text column SHALL wrap.

#### Scenario: Note kinds
- **WHEN** the timeline has a note of a kind of this table with the text `Port 8080 is busy`
- **THEN** the transcript shows the mark of its row in column 1 and `Port 8080 is busy` from column 4

| Kind | Mark | ASCII mark |
| --- | --- | --- |
| information | `·`, with the text dim | `-` |
| warning | `!` | `!` |
| error | `✗` | `x` |

### Requirement: Notices from the agent
A `notice` update SHALL make one item: the mark of its severity in column 1, the title in bold from column 4, and the description on the rows below, from column 4.
The marks SHALL be those of notes: `info` as information, `warning` as warning, `error` as error. An unknown severity SHALL show as information.
The title and the description SHALL show as plain text.
A notice MUST NOT open a dialog and MUST NOT change the activity of the session.

#### Scenario: Warning notice
- **WHEN** the agent sends `notice` with `severity` `warning`, `title` `Rate limit near` and `description` `80% of the hour is used`
- **THEN** the transcript shows `!` in column 1 and `Rate limit near` in bold from column 4, and `80% of the hour is used` below
- **AND** no dialog opens

#### Scenario: Unknown severity and Markdown marks
- **WHEN** the agent sends `notice` with `severity` `debug` and `title` `**x**`
- **THEN** the transcript shows `·` in column 1 and `**x**` from column 4

#### Scenario: Error notice during a turn
- **WHEN** the session is `running` and the agent sends `notice` with `severity` `error`
- **THEN** the activity of the session is `running`

### Requirement: Notices are not history
`lott` SHALL keep a notice in the timeline only while that timeline is in memory.
When `lott` builds a timeline again from the agent, it SHALL have only the notices that the agent sends then.

#### Scenario: Session opened again
- **WHEN** a live session shows one notice, the agent starts again and `lott` loads the session with a replay that has no `notice`
- **THEN** the transcript shows no notice

### Requirement: Compaction items
A compaction SHALL show as one item with the text of the compaction table.
A `compaction_summary_chunk` SHALL append to the summary. A `summary` in a `compaction_update` SHALL replace the summary.
Under a completed compaction, the summary SHALL show folded as the folded item icon and `Summary (N lines)`. The open summary SHALL show as Markdown.
A compaction MUST NOT remove or change the earlier items.

#### Scenario: Compaction table
- **WHEN** the agent sends `compaction_update` with `compactionId` `c1` and a status of this table
- **THEN** the item shows the text of its row

| Status | Text |
| --- | --- |
| `in_progress` | `Compacting context` with a spinner |
| `completed` | `Context compacted` |
| `failed` with `error` `too large` | `Compaction failed: too large` |
| `failed` with no `error` | `Compaction failed` |
| `cancelled` | `Compaction cancelled` |
| `archived` (unknown) | `Compacting context` with a spinner |

#### Scenario: Summary in chunks and then replaced
- **WHEN** the agent sends two `compaction_summary_chunk` updates for `c1` with `one` and `two`, and then `compaction_update` with status `completed` and the `summary` `final`
- **THEN** the open summary shows `final` and does not show `one`

#### Scenario: Earlier items stay
- **WHEN** the timeline has 10 items and the agent sends a `compaction_update` with status `completed`
- **THEN** the timeline has those 10 items and the compaction item after them

### Requirement: Space between items
One empty row SHALL be between two items that follow each other.
A half row of a user message SHALL take the place of that empty row, also after a body of `tool-calls`.
No empty row SHALL be between two notes. Tool rows, Explored rows, run rows and their child rows that follow each other SHALL count as one item for this rule.
The rule `Body of a tool row` of `tool-calls` SHALL give the rows between them.

#### Scenario: Message, two tool calls, message
- **WHEN** the timeline has an agent message, two completed tool calls of kind `other` with no content, and an agent message
- **THEN** one empty row is between the first message and the first tool row
- **AND** the two tool rows touch
- **AND** one empty row is between the second tool row and the last message

#### Scenario: User message between two agent messages
- **WHEN** the timeline has the agent message `a`, the user message `b` and the agent message `c`
- **THEN** the row under `a` is the half row `▄`, and the row under it shows `b`
- **AND** the row under `b` is the half row `▀`, and the row under it shows `c`

#### Scenario: User message after a body
- **WHEN** the detail is compact, a failed tool call has the text content `Permission denied: rm`, and the user message `retry` follows it
- **THEN** the row under `Permission denied: rm` is the half row `▄`, and the row under it shows `retry`

#### Scenario: Run row between messages
- **WHEN** the detail is quiet and the timeline has an agent message, two completed edits and an agent message
- **THEN** one empty row is above the run row and one below it

#### Scenario: Child rows touch
- **WHEN** a run row of three completed reads is opened
- **THEN** no empty row is between the run row and the child rows

### Requirement: Empty session
While the timeline of the visible session has no item, the transcript SHALL show the first screen of the `app-shell` capability.

#### Scenario: New session
- **WHEN** the user makes a new session and the agent sends no update
- **THEN** the transcript shows `Write a request.`

#### Scenario: First item
- **WHEN** the user makes a new session and sends the prompt `hello`
- **THEN** the transcript does not show `Write a request.`

### Requirement: Session that loads
Items from the replay of a load SHALL show as items of live updates.
While a session loads, the transcript MUST NOT show the `↓ N new` row.
When the load ends, the transcript SHALL show the end of the timeline and follow it.

#### Scenario: End of a load
- **WHEN** the agent replays 300 items for `session/load` and then answers the request
- **THEN** the last row of the timeline is in view
- **AND** no row shows `new`

### Requirement: Draw only what changed
This rule applies to a timeline of 10 000 items.
One new chunk SHALL make `lott` write to the terminal only the rows that changed.
The bytes of that write SHALL be fewer than the bytes of 2 full screens of text.

#### Scenario: One chunk in a long timeline
- **WHEN** the screen is 80 columns by 24 rows, the timeline has 10 000 items, the view follows the end and the agent sends `agent_message_chunk` `x`
- **THEN** `lott` writes fewer than 3840 bytes to the terminal for that chunk

### Requirement: Transcript viewer
`transcript.view` SHALL open a full sheet in the context `viewer` with the timeline of the visible session. Its title rule SHALL show `Transcript` and the fact `item <n> of <total>`.
The rows SHALL use the gutter and the text column. The item cursor SHALL be the bar `▌` (ASCII `|`) in column 0 of each row of one item, in the role `accent`.
The cursor SHALL start on the last item. The footer row SHALL be the status row of the viewer. `view.close` SHALL close the viewer.

#### Scenario: Open the viewer
- **WHEN** the timeline has 57 items and the user presses `F3`
- **THEN** the viewer shows the last item with the mark `▌`
- **AND** the title rule starts with `── Transcript ` and ends with ` item 57 of 57 ──`

#### Scenario: Viewer with no item
- **WHEN** the timeline has no item and the user presses `F3`
- **THEN** the viewer shows `No items`

#### Scenario: Close the viewer
- **WHEN** the viewer is open and the user presses `q`
- **THEN** the main screen shows the transcript at the place from before

#### Scenario: Gutter of the viewer
- **WHEN** the viewer is open and the cursor is on an agent message
- **THEN** the agent icon is in column 1 and the text starts in column 4

### Requirement: Viewer keeps its position
New items and new content MUST NOT move the item cursor or the rows of the viewer.
The total of the title rule SHALL follow the timeline.

#### Scenario: Items arrive while the viewer is open
- **WHEN** the title rule shows `item 12 of 57` and the agent sends 3 new items
- **THEN** the cursor is on the same item and the rows on the screen do not move
- **AND** the title rule shows `item 12 of 60`

### Requirement: Movement in the viewer
`view.down` and `view.up` SHALL move the item cursor by one item. They SHALL stop at the last and at the first item.
`view.top` and `view.bottom` SHALL go to the first and to the last item.
`view.half_down` and `view.half_up` SHALL scroll by half of the viewer height.
After each movement the first row of the cursor item SHALL be in view. After a scroll, the cursor SHALL be on an item that has a row in view.

#### Scenario: Up at the first item
- **WHEN** the cursor is on the first item and the user presses `k`
- **THEN** the cursor stays on the first item

#### Scenario: Half a page down
- **WHEN** the viewer has 20 rows, the cursor is on the first item of a long timeline and the user presses `Ctrl+D`
- **THEN** the view moves down by 10 rows
- **AND** the cursor is on an item that has a row in view

### Requirement: Jumps in the viewer
`view.previous_prompt` and `view.next_prompt` SHALL move the item cursor to the nearest user message before or after the cursor.
`view.previous_tool` and `view.next_tool` SHALL do the same for tool rows, Explored rows and run rows, and for the child rows of an opened Explored row or run row.
When no such item exists in that direction, the cursor SHALL stay.

#### Scenario: Next tool call
- **WHEN** the cursor is on a user message, a tool row is 3 items below and the user presses `]`
- **THEN** the cursor is on that tool row

#### Scenario: No earlier prompt
- **WHEN** the cursor is on the first user message and the user presses `{`
- **THEN** the cursor stays

#### Scenario: Next tool row of an open run
- **WHEN** the cursor is on the first child row of an opened Explored row of 3 reads and the user presses `]`
- **THEN** the cursor is on the second child row of that Explored row

#### Scenario: Next run row
- **WHEN** the detail is quiet, the cursor is on a user message, a run row is below it and the user presses `]`
- **THEN** the cursor is on that run row

#### Scenario: Next child row of a run
- **WHEN** the cursor is on an opened run row and the user presses `]`
- **THEN** the cursor is on the first child row of that run row

### Requirement: Open and fold in the viewer
`view.toggle_item` SHALL open the cursor item when it shows folded detail, and SHALL fold it when it shows open.
On an item with no detail the action SHALL have no effect.
`view.toggle_all` SHALL open each item when one item or more shows folded detail. If not, it SHALL fold each item.
A folded run row and a folded child row show folded detail.

#### Scenario: Open one thought
- **WHEN** the thoughts mode is `folded`, the cursor is on a thought and the user presses `Enter`
- **THEN** that thought shows its full text
- **AND** each other thought shows one row

#### Scenario: Open all and fold all
- **WHEN** the detail is compact and the user presses `a` and then `a`
- **THEN** after the first key each item shows its detail
- **AND** after the second key each item shows folded

#### Scenario: Open all in quiet detail
- **WHEN** the detail is quiet and the user presses `a` and then `a`
- **THEN** after the first key each run row is opened and each child row shows its detail
- **AND** after the second key each run row is folded

### Requirement: Viewer actions with no target
The capabilities `tool-calls` and `subagents` own `view.cancel_item` and `view.open_subagent` for their items. This capability owns `view.open_media` for an item with an `image` or `audio` block.
On each other item, `view.cancel_item` SHALL show the footer message `Nothing to stop here`, and `view.open_subagent` SHALL show `No subagent here`.
On each other item, `view.open_media` SHALL show the footer message `No media here`.

#### Scenario: Stop on a message
- **WHEN** the cursor is on an agent message and the user presses `x`
- **THEN** the footer shows `Nothing to stop here`
- **AND** `lott` sends nothing to the agent

#### Scenario: Open media on a message with no media
- **WHEN** the cursor is on an agent message with only text and the user presses `Shift+O`
- **THEN** the footer shows `No media here`

### Requirement: Search input
`view.search` SHALL open a one-line input in the status row, after `/`.
`Enter` SHALL run the search with the text of the input. `Esc` SHALL close the input and keep the search from before.
`Enter` with no text SHALL remove the search and its marks.

#### Scenario: Run a search
- **WHEN** the viewer is open and the user types `/`, `port` and `Enter`
- **THEN** the input closes
- **AND** the status row shows `/port` and the match count

#### Scenario: Leave the input
- **WHEN** the search `port` is active and the user types `/`, `xyz` and `Esc`
- **THEN** the status row shows `/port`

### Requirement: Search matches
A match SHALL be a place where a line of an item contains the search text.
When the search text has no upper case letter, the match SHALL ignore the case. If it has one, the case SHALL count.
The search SHALL read each item as full detail shows it, before the wrap of its lines. It SHALL read folded thoughts.
The search MUST NOT read a thought in the `hidden` mode.

#### Scenario: Lower case text
- **WHEN** an agent message has the words `Port` and `port` and the user searches `port`
- **THEN** the search has 2 matches

#### Scenario: Text with an upper case letter
- **WHEN** an agent message has the words `Port` and `port` and the user searches `Port`
- **THEN** the search has 1 match

#### Scenario: Match in folded detail
- **WHEN** the detail is compact, the output of a completed tool call has the line `bind: port in use` and the user searches `bind:`
- **THEN** the search has 1 match

### Requirement: Current match
The current match of a new search SHALL be the first match at or after the item cursor. With no such match, it SHALL be the first match of the timeline.
`lott` SHALL move the item cursor to the item of the current match and bring the match in view. It SHALL open that item when the match is in folded detail.
Each match SHALL have the theme role `match_background`. The current match SHALL have `match_current_background`.
The status row SHALL show `<current>/<total>` after the search text.

#### Scenario: Count in the status row
- **WHEN** the timeline has 17 matches for `port` and the current match is the third
- **THEN** the status row shows `/port 3/17`

#### Scenario: Match opens a folded item
- **WHEN** the current match is in the output of a tool call that shows folded
- **THEN** that tool call shows open and the match has the role `match_current_background`

### Requirement: Next and previous match
`view.search_next` SHALL make the next match current. After the last match it SHALL go to the first match.
`view.search_previous` SHALL make the match before current. Before the first match it SHALL go to the last match.
With no search, the two actions SHALL have no effect.
When new content adds matches, the current match SHALL stay and the total SHALL change.

#### Scenario: Wrap at the end
- **WHEN** the status row shows `/port 17/17` and the user presses `n`
- **THEN** the status row shows `/port 1/17`

#### Scenario: Wrap at the start
- **WHEN** the status row shows `/port 1/17` and the user presses `N`
- **THEN** the status row shows `/port 17/17`

### Requirement: Search with no match
When the search text matches nothing, the status row SHALL show `No match` after the search text.
The item cursor and the view MUST NOT move.

#### Scenario: No match
- **WHEN** the user searches `zzzz` and no item contains it
- **THEN** the status row shows `/zzzz No match`
- **AND** the cursor stays on its item

### Requirement: Find action
The action `transcript.find` with an argument SHALL open the viewer and run the search with that text.
With no argument it SHALL open the viewer with the search input open.

#### Scenario: Find with text
- **WHEN** the user sends the draft `/find port race`
- **THEN** the viewer opens and the status row shows `/port race` with the match count
- **AND** no prompt goes to the agent

#### Scenario: Find with no text
- **WHEN** the user sends the draft `/find`
- **THEN** the viewer opens with an empty search input

### Requirement: Copy an item
`view.copy_item` SHALL copy the source text of the cursor item: the content that the export table gives for its kind, with no heading.
For a tool call the text SHALL be its content items as the export writes them, with no status line.
The footer SHALL show `Copied N lines`, or `Copied 1 line` for one line.
The copied text MUST NOT have a mark, a border, a line number or an indent of the UI.
The capability `terminal-integration` owns the write to the clipboard.

#### Scenario: Copy an agent message
- **WHEN** the cursor is on an agent message with the source `**Done**` and a second line `ok`, and the user presses `y`
- **THEN** the clipboard holds `**Done**`, a line break and `ok`
- **AND** the footer message starts with `Copied 2 lines`

#### Scenario: Copy a user message
- **WHEN** the cursor is on the user message `fix it` and the user presses `y`
- **THEN** the clipboard holds `fix it` with no `>`
- **AND** the footer message starts with `Copied 1 line`

### Requirement: Copy a code block
`view.copy_code` SHALL copy the code of the one code block of the cursor item, with no fence and no label.
With two or more code blocks, it SHALL open a sheet above the status row, titled `Code blocks` with the count as its fact. A row SHALL show the label and the first line of one block.
`Enter` SHALL copy the selected block and close the sheet. `Esc` SHALL close it. With no code block, the footer SHALL show `No code block here`.

#### Scenario: One code block
- **WHEN** the cursor is on an agent message with one code block that has the lines `a` and `b`, and the user presses `c`
- **THEN** the clipboard holds `a`, a line break and `b`
- **AND** the footer message starts with `Copied 2 lines`

#### Scenario: Two code blocks
- **WHEN** the cursor is on an agent message with a `rust` block that starts with `fn main() {` and a `sh` block that starts with `cargo run`, and the user presses `c`
- **THEN** a sheet shows the rows `rust  fn main() {` and `sh  cargo run`

#### Scenario: No code block
- **WHEN** the cursor is on a note and the user presses `c`
- **THEN** the footer shows `No code block here`

#### Scenario: Sheet of the code blocks
- **WHEN** the screen has 80 columns and the user presses `c` on an item with 2 code blocks
- **THEN** the first row of the list is a title rule that starts with `── Code blocks ` and ends with ` 2 ──`
- **AND** the list has no box border
- **AND** the selected row has `▌` in column 0

### Requirement: Copy the last agent message
The action `transcript.copy_last` SHALL copy the Markdown source of the last agent message of the visible session.
The footer SHALL show `Copied N lines`.
When the session has no agent message, the footer SHALL show `No agent message to copy`.

#### Scenario: Copy from the composer
- **WHEN** the last agent message has 12 lines and the user presses `Alt+C`
- **THEN** the clipboard holds those 12 lines
- **AND** the footer message starts with `Copied 12 lines`

#### Scenario: No agent message
- **WHEN** the visible session has no agent message and the user sends the draft `/copy`
- **THEN** the footer shows `No agent message to copy`

### Requirement: Export text
The export text of a session SHALL be Markdown: a title line and then, for each item in order, the heading and the content of the export table.
The title line SHALL be `# <session title>`, or `# lott session <session ID>` for a session with no title.
The export SHALL have each item with all its detail. It MUST NOT have a thought while the thoughts mode is `hidden`.

#### Scenario: Export table
- **WHEN** the timeline has an item of a row of this table
- **THEN** the export text has the heading and the content of that row

| Item | Heading | Content |
| --- | --- | --- |
| User message | `## You` | The text, then one line for each attachment chip |
| Agent message | `## Agent` | The Markdown source, with each block that is not text as its display line |
| Thought | `## Thought` | The Markdown source |
| Tool call | `## Tool: <title>` | The line `Status: <status>`, then each content item in order |
| Text content of a tool call | none | The text |
| Diff of a tool call | none | A fenced `diff` block in the unified format with `---`, `+++` and `@@` lines |
| Terminal of a tool call | none | The line `$ <command>` when the command is known, then the output in a fenced block |
| Subagent | `## Subagent: <title>` | The description |
| Session message | `## Message` | The sender and recipient line, then the Markdown source |
| Compaction | `## Compaction` | The status text, then the summary |
| Notice | `## Notice` | `<severity>: <title>`, then the description |
| Shell command | `## Shell: <command>` | The output in a fenced block |
| Note | `## Note` | The text |

#### Scenario: Small session
- **WHEN** the session has the title `Port race`, the user message `fix it` and the agent message `Done`
- **THEN** the export text has the lines `# Port race`, `## You`, `fix it`, `## Agent` and `Done`, in this order

### Requirement: Export to a file
The action `transcript.export` SHALL write the export text of the visible session to the path of its argument.
A relative path SHALL start at the directory of the run. A path that starts with `~/` SHALL start at the home directory.
`lott` MUST NOT write over a file: when the path exists, the footer SHALL show `File exists` and nothing SHALL change.
After the write the footer SHALL show `Wrote <path>`. A failed write SHALL show `Cannot write <path>: <system error>`.

#### Scenario: Export to a path
- **WHEN** `lott` runs in `/work` and the user sends the draft `/export notes/a.md`
- **THEN** the file `/work/notes/a.md` holds the export text
- **AND** the footer shows `Wrote notes/a.md`

#### Scenario: File that exists
- **WHEN** `/work/a.md` exists and the user sends the draft `/export a.md`
- **THEN** the footer shows `File exists`
- **AND** the content of `/work/a.md` does not change

#### Scenario: Directory that does not exist
- **WHEN** the user sends the draft `/export /no/such/dir/a.md`
- **THEN** the footer shows `Cannot write /no/such/dir/a.md:` and the system error

### Requirement: Default export file
With no argument, `transcript.export` SHALL write the file `lott-<ID>-<YYYYMMDD-HHMMSS>.md` in the directory of the run.
`<ID>` SHALL be the first 8 characters of the session ID. `lott` SHALL replace each character that is not an ASCII letter, a digit, `-` or `_` with `_`. The reason is that a session ID is agent text.
The time SHALL be the local time of the write.

#### Scenario: Default name
- **WHEN** the session ID is `sess_abc123456`, the local time is 2026-12-06 14:05:09 and the user sends the draft `/export`
- **THEN** `lott` writes `lott-sess_abc-20261206-140509.md` in the directory of the run

#### Scenario: Session ID with a path separator
- **WHEN** the session ID is `../../etc/x` and the user sends the draft `/export`
- **THEN** the name of the file starts with `lott-______et-`
- **AND** the file is in the directory of the run

### Requirement: Transcript in the external editor
`view.open_editor` SHALL write the export text to a temporary file. The file SHALL have a name that ends in `.md` and the mode `0600`.
It SHALL then open that file in the external editor. The capability `composer` owns the rules of the external editor.
After the editor exits, `lott` SHALL remove the file and SHALL ignore each change that the user made in it.

#### Scenario: Open and close the editor
- **WHEN** the viewer is open, the user presses `v`, changes the text in the editor and exits the editor
- **THEN** the timeline is the same as before
- **AND** the temporary file does not exist

### Requirement: Transcript at the exit
When `exit.print_transcript` is true and the user quits, `lott` SHALL print the export text of the visible session. The text SHALL go to standard output.
It SHALL print after the terminal restore and before the resume hint of the capability `sessions`.
With no visible session, and after a signal or a crash, `lott` SHALL print no transcript.

#### Scenario: Quit with the setting on
- **WHEN** `exit.print_transcript` is true, the visible session has the user message `fix it` and the user quits
- **THEN** the primary screen shows `## You` and `fix it` after the exit

#### Scenario: Quit with the setting off
- **WHEN** `exit.print_transcript` is false and the user quits
- **THEN** standard output gets no export text

### Requirement: Gutter of each item
The first row of each item of the gutter table SHALL have the icon of its row in column 1, with the role of its row.
The icon SHALL show only on the first row of the item.
An item that the table does not name SHALL have an empty gutter, and its rows SHALL start in column 4.
A child row has an empty gutter, and its kind icon in column 4 has the role `gutter`.

#### Scenario: Gutter table
- **WHEN** the transcript shows an item of a row of this table
- **THEN** column 1 of its first row holds the icon of the row, with the role of the row

| Item | Icon | Role |
| --- | --- | --- |
| User message | User message | `user` |
| Agent message | Agent message | `avatar` |
| Thought | Thought | `thought` |
| Tool row | The icon of its kind | `gutter` |
| Mode switch row | Mode switch | `gutter` |
| Folded Explored row | Explored row | `gutter` |
| Opened Explored row | Open item | `accent` |
| Folded run row | Folded item | `gutter` |
| Opened run row | Open item | `accent` |
| Subagent item | Subagent | `gutter` |
| Question note | Question of the agent | `text_dim` |
| Note and notice | The mark of its kind | The role of its kind |

#### Scenario: Shell command item
- **WHEN** the user runs `!sleep 60`
- **THEN** the row of the item has an empty gutter and starts with `$ sleep 60` in column 4

#### Scenario: Gutter of a child row
- **WHEN** a run row of an edit is opened
- **THEN** column 1 of the child row is empty
- **AND** column 4 holds the edit icon with the role `gutter`

### Requirement: Look of an agent message
An agent message SHALL show its text from column 4, with the role `agent`.
Its text SHALL have no plane, so that the user message and the thought card stand out from it.
Two agent messages that follow each other SHALL each show the agent icon.

#### Scenario: Agent message rows
- **WHEN** the screen has 80 columns and the agent sends a message of 120 characters with no line break
- **THEN** the first row has the agent icon in column 1 and text from column 4
- **AND** the second row has an empty gutter and text from column 4

### Requirement: Time of a user message
The first row of a user message SHALL show the local time of its send as `HH:MM`, with the role `text_dim`, on the plane of the message.
The time SHALL end in the column before the last, so that one column of the plane is after it.
The time SHALL show only when the screen has 60 columns or more (reason: on a smaller screen each column goes to the text). A user message from a replay SHALL show no time.

#### Scenario: Time on a wide screen
- **WHEN** the screen has 80 columns and the user sends `fix the failing parser test` at 14:02 local time
- **THEN** the first row of the message ends with `14:02` and one column of the plane

#### Scenario: No time on a narrow screen
- **WHEN** the screen has 40 columns and the user sends `fix` at 14:02 local time
- **THEN** the row of the message does not show `14:02`

#### Scenario: Replayed user message
- **WHEN** a replay of `session/load` has a user message
- **THEN** the row of the message shows no time

#### Scenario: Time on the plane
- **WHEN** the screen has 80 columns and the user sends `fix` at 14:02 local time
- **THEN** columns 74 to 78 of the first row show `14:02` and have the role `user_background`
- **AND** column 79 of the first row is empty and has the role `user_background`

### Requirement: Hints of the viewer
From column 1, the column of the footer hints, the status row of the viewer SHALL show the hints of `view.toggle_item`, `view.previous_tool` and `view.next_tool`, `view.toggle_all` and `view.close`.
The verb of `view.toggle_item` SHALL be `open` on a folded item and `fold` on an open item. On an item with no detail, that hint SHALL NOT show.
The verbs of the other hints SHALL be `tool`, `all` and `close`. While no search input and no search shows, the status row SHALL show no other text.

#### Scenario: Hints of the viewer
- **WHEN** the configuration changes no key and the item cursor is on an opened Explored row
- **THEN** the status row starts with ` Enter fold  [ ] tool  a all  Esc close`

#### Scenario: Hint of a folded item
- **WHEN** the configuration changes no key and the item cursor is on a folded Explored row
- **THEN** the status row starts with ` Enter open`

#### Scenario: Status row with no count
- **WHEN** the timeline has 57 items and the viewer is open
- **THEN** the status row does not show `item 57 of 57`

### Requirement: Half rows of a user message
The row above the first row of a user message SHALL be a half row of `▄`. The row below its last row SHALL be a half row of `▀`.
A half row SHALL cover column 0 to the last column. Its glyphs SHALL have the colour of `user_background` as their foreground, on the canvas.
With `ui.ascii` true, or at the colour depth `none`, each half row SHALL be an empty row (reason: the rows of the transcript stay the same in each mode).

#### Scenario: Block at 60 columns
- **WHEN** the screen has 60 columns, the icon form is `unicode`, and the user sends `refactor the parser so that it reports the column of each error` at 14:02
- **THEN** the transcript shows these rows, with the plane under columns 0 to 59 of the two text rows

```text
▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄
 »  refactor the parser so that it reports the        14:02
    column of each error
▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀
```

#### Scenario: Half rows at the smallest screen
- **WHEN** the terminal has 40 columns and 10 rows and the user sends `fix`
- **THEN** the row above the message has `▄` in columns 0 to 39, and the row below it has `▀` in columns 0 to 39

#### Scenario: Half rows at 16 colours
- **WHEN** `ui.theme` is `terminal`, `ui.colors` is `16`, the background is `dark` and the user sends `hi`
- **THEN** the glyphs of the two half rows have the ANSI colour bright black as their foreground
- **AND** the terminal receives no sequence that starts with `CSI 38 ; 2`, `CSI 48 ; 2`, `CSI 38 ; 5` or `CSI 48 ; 5`

#### Scenario: Half rows with no colour
- **WHEN** `ui.colors` is `none` and the timeline has the agent message `a`, the user message `b` and the agent message `c`
- **THEN** one empty row is between `a` and `b`, and one empty row is between `b` and `c`
- **AND** the screen shows no `▄` and no `▀`

#### Scenario: Half rows in ASCII
- **WHEN** `ui.ascii` is true and the timeline has the agent message `a`, the user message `b` and the agent message `c`
- **THEN** one empty row is between `a` and `b`, and one empty row is between `b` and `c`
- **AND** the row of `b` has the role `user_background` in column 0 to the last column

#### Scenario: Block in the screen reader mode
- **WHEN** the screen reader mode runs and the agent replays the user message `fix it`
- **THEN** the terminal shows `You:` and `fix it`
- **AND** the terminal receives no `▄` and no `▀`

### Requirement: Plane of the sticky prompt
The row of the sticky prompt SHALL be on the plane of a user message, from column 0 to the last column.
It SHALL have no half row and no time (reason: a half row would hide one more row of content).

#### Scenario: Sticky row on the plane
- **WHEN** the screen has 80 columns, the user sent `explain the port race` at 14:02, and the answer of the agent fills more than the transcript
- **THEN** columns 0 to 79 of the first transcript row have the role `user_background`
- **AND** the second transcript row has no `▄` and no `▀`
- **AND** the first transcript row does not show `14:02`

#### Scenario: Sticky row at the smallest screen
- **WHEN** the terminal has 40 columns and 10 rows, the transcript has 3 rows or more, and the user sent `explain the port race in the server` with an answer that fills more than the transcript
- **THEN** the first transcript row shows the user icon in column 1 and the start of the prompt, which ends with `…` before column 39
- **AND** columns 0 to 39 of the row have the role `user_background`

### Requirement: Thought modes
When the thoughts mode is `shown`, a thought SHALL show as a card: the thought icon in column 1, and its full text as Markdown from column 4, italic, with the role `thought`.
The card SHALL be a plane of the role `thought_background`, as wide as its widest row and one cell before and after it.
When the thoughts mode is `hidden`, a thought SHALL show no row, in the transcript and in the viewer.
The thoughts mode of a new session view SHALL be the value of `transcript.thoughts`.

#### Scenario: Shown thought
- **WHEN** `transcript.thoughts` is `shown` and a thought has the lines `one` and `two`
- **THEN** the transcript shows `one` and `two`, italic, on the plane of the role `thought_background`

#### Scenario: Hidden thought
- **WHEN** `transcript.thoughts` is `hidden` and the agent sends `agent_thought_chunk` `secret` and then `agent_message_chunk` `Done`
- **THEN** the transcript shows `Done`
- **AND** the transcript does not show `secret` and shows no thought row

#### Scenario: Thoughts fold by default
- **WHEN** the configuration does not set `transcript.thoughts` and the agent sends a thought with the lines `one` and `two`, and then a message
- **THEN** the transcript shows the one thought row that starts with `Thought` and ends with `one`
- **AND** the transcript does not show `two`

### Requirement: Duration of a thought
The duration of a thought SHALL be the time on the clock of `lott` from its first chunk to the end of its stream, in whole seconds, rounded down, in the format of `Elapsed time` of `prompt-turn`.
While the thought streams, the row SHALL show the time since its first chunk, and SHALL show a new value each second.
A duration under 1 second SHALL NOT show, as the rule `Duration` of `tool-calls` does. A thought from a replay SHALL show no duration.

#### Scenario: Duration of an ended thought
- **WHEN** the thoughts mode is `folded`, the first chunk of a thought arrives at 0 s and the first chunk of the next agent message arrives at 8.6 s
- **THEN** the thought row shows `Thought 8s · ` and the first line of the thought

#### Scenario: Short thought
- **WHEN** the thoughts mode is `folded` and a thought with the line `one` ends 0.4 seconds after its first chunk
- **THEN** the thought row shows `Thought · one`

#### Scenario: Long thought
- **WHEN** the thoughts mode is `folded` and a thought with the line `one` ends 65 seconds after its first chunk
- **THEN** the thought row shows `Thought 1m 05s · one`

#### Scenario: Replayed thought
- **WHEN** the thoughts mode is `folded` and a replay of `session/load` has a thought with the line `Read the file`
- **THEN** the thought row shows `Thought · Read the file`

### Requirement: Media data
`lott` SHALL keep the data of each `image` block and each `audio` block of a session.
`lott` SHALL keep at most 50 MiB of media data for each session, to bound its memory. When a new block passes that limit, `lott` SHALL drop the data of the oldest blocks first.
A block whose data `lott` dropped SHALL keep its label.

#### Scenario: Data over the limit
- **WHEN** a session has 6 images of 10 MiB each, in the order `i1` to `i6`
- **THEN** `lott` keeps the data of `i2` to `i6`
- **AND** the transcript shows the labels of the 6 images

### Requirement: Open a media item
`view.open_media` SHALL open the `image` or `audio` block of the cursor item. With two or more, it SHALL open a sheet `Media` with the count as its fact and one label on each row. `Enter` SHALL open the selected block.
`lott` SHALL write the data to a file in `media/` of its cache directory, and start the system opener of `elicitation` with its path.
The extension of the file SHALL come from the media table. A type that the table does not have SHALL NOT open.

#### Scenario: Media table
- **WHEN** the cursor is on an item with one block of a type of this table and the user presses `Shift+O`
- **THEN** `lott` writes a file with the extension of the row and starts the opener with its path

| Type | Extension |
| --- | --- |
| `image/png` | `png` |
| `image/jpeg` | `jpg` |
| `image/gif` | `gif` |
| `image/webp` | `webp` |
| `audio/wav` | `wav` |
| `audio/mpeg` | `mp3` |
| `audio/ogg` | `ogg` |

#### Scenario: Open an image
- **WHEN** `XDG_CACHE_HOME` is `/tmp/c`, the cursor is on an agent message with one `image/png` block, and the user presses `Shift+O`
- **THEN** a file in `/tmp/c/lott/media/` with the extension `png` holds the data of the block
- **AND** `xdg-open` on Linux, or `open` on macOS, starts with the path of that file as its one argument

#### Scenario: Two media blocks
- **WHEN** the icon form is `unicode`, the cursor is on an agent message with two `image/png` blocks of 2048 bytes, and the user presses `Shift+O`
- **THEN** a sheet with the title rule `── Media ` and the fact ` 2 ──` shows two rows `▣ Image · image/png · 2.0 KiB`

#### Scenario: Data that lott dropped
- **WHEN** the cursor is on an image whose data `lott` dropped and the user presses `Shift+O`
- **THEN** the footer shows `The data of this item is gone`
- **AND** no program starts

#### Scenario: Type with no extension
- **WHEN** the cursor is on an `image/x-icon` block and the user presses `Shift+O`
- **THEN** the footer shows `lott cannot open this type`
- **AND** no program starts

#### Scenario: Opener that fails
- **WHEN** no `xdg-open` program is in `PATH`, the cursor is on an `image/png` block and the user presses `Shift+O`
- **THEN** the footer shows `The system viewer did not open the file`

### Requirement: Audience of content
A content block with an `annotations.audience` list that does not have `user` SHALL NOT show. An empty list SHALL also hide the block.
A block with no `audience` SHALL show.
The rule SHALL apply to the blocks of messages, thoughts and tool calls, in the transcript, the viewer, the export and the screen reader mode.

#### Scenario: Audience table
- **WHEN** the agent sends an agent message with the text block `ok` and a second text block `secret` with the `audience` of a row of this table
- **THEN** the transcript shows `ok`, and shows `secret` only when the row says so

| `audience` | `secret` shows |
| --- | --- |
| `["user"]` | Yes |
| `["user", "assistant"]` | Yes |
| `["assistant"]` | No |
| `[]` | No |
| Not given | Yes |

#### Scenario: Hidden tool content
- **WHEN** a tool call of kind `other` has a text content block `debug` with the `audience` `["assistant"]` and the detail is full
- **THEN** the transcript does not show `debug`

### Requirement: Note of a request error
This rule applies to an error response of a request that is not `session/prompt`, when the owner capability of the request shows a footer message for it.
When the request names a live session, `lott` SHALL also write an error note with the text of that footer message in the timeline of that session.
Otherwise only the footer message SHALL show. An error with no footer message, or one whose owner already writes a note, SHALL write no note.

#### Scenario: Error of a config option
- **WHEN** the user selects the mode `plan` in the session `s1`, and the agent answers with the error code -32602 and the message `unknown value`
- **THEN** the timeline of `s1` gets the error note `Error -32602: unknown value`
- **AND** the footer shows `Error -32602: unknown value`

#### Scenario: Error of a stop request
- **WHEN** the agent answers `tool_call/cancel` with the error code -32602 and the message `already final`
- **THEN** the timeline gets the error note `The agent cannot stop this tool call`
- **AND** the footer shows `The agent cannot stop this tool call`

#### Scenario: Error with no footer message
- **WHEN** the agent answers `session/close` for the live session `s1` with the error code -32002
- **THEN** the timeline of `s1` gets no note

#### Scenario: Error that already has a note
- **WHEN** `lott` opens a stored session at the start and the agent answers `session/load` with the error code -32603 and the message `boom`
- **THEN** the timeline of the new session has the note `Error -32603: boom` one time

#### Scenario: Error with no session
- **WHEN** the agent answers `logout` with the error code -32603 and the message `busy`
- **THEN** the footer shows `Error -32603: busy`
- **AND** no timeline gets a note

### Requirement: Rows that a scroll builds
This rule applies to the transcript and to the viewer, while the view does not follow the end.
An item comes into view when the new frame shows a row of it and the frame before showed none.
For a scroll, `lott` SHALL build the rows of only the items that come into view and of items that changed.
A step of a spinner is a change of its item. The rows of the sticky prompt are not rows of an item.

#### Scenario: Step in a long timeline
- **WHEN** the timeline has 10 000 items, the view is 100 rows above the end and the user turns the wheel up one step
- **THEN** `lott` builds the rows of no item that the frame before showed
- **AND** `lott` builds the rows of no item that the new frame does not show

#### Scenario: Step inside one long item
- **WHEN** an agent message of 500 rows fills the view and the user turns the wheel one step
- **THEN** `lott` builds the rows of no item

#### Scenario: Half a page in the viewer
- **WHEN** the viewer is open on a timeline of 10 000 items and the user presses `Ctrl+U` two times
- **THEN** the second press builds the rows of only the items that come into view

#### Scenario: Chunk of an item in view
- **WHEN** the view does not follow, an agent message in view gets a chunk and the user turns the wheel one step
- **THEN** the screen shows the text of the chunk

### Requirement: Scroll of a long timeline
A scroll SHALL keep the rules of the view on a timeline of each length, also when its steps arrive in a burst.
These are the rules of `Follow the end`, `New items row`, `Sticky prompt`, `Movement in the viewer` and `Viewer keeps its position`.

#### Scenario: Sticky prompt after a burst
- **WHEN** the timeline has 10 000 items and a burst of wheel up steps ends inside a long answer
- **THEN** the first transcript row shows the prompt of that answer, dim

#### Scenario: New items after a burst
- **WHEN** one write has wheel up steps and the agent then sends one agent message
- **THEN** the last transcript row shows `↓ 1 new`

#### Scenario: Viewer cursor after a burst
- **WHEN** the viewer is open at the end of a timeline of 500 rows and one write has 20 wheel up steps over its rows
- **THEN** the viewer shows the rows 60 rows above the rows from before
- **AND** the item cursor is on an item that has a row in view
