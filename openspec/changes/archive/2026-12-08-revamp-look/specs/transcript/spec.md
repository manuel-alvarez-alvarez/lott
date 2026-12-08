## ADDED Requirements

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

## MODIFIED Requirements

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

### Requirement: Gutter of each item
The first row of each item of the gutter table SHALL have the icon of its row in column 1, with the role of its row.
The icon SHALL show only on the first row of the item.
An item that the table does not name SHALL have an empty gutter, and its rows SHALL start in column 4.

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
| Subagent item | Subagent | `gutter` |
| Question note | Question of the agent | `text_dim` |
| Note and notice | The mark of its kind | The role of its kind |

#### Scenario: Shell command item
- **WHEN** the user runs `!sleep 60`
- **THEN** the row of the item has an empty gutter and starts with `$ sleep 60` in column 4

### Requirement: Space between items
One empty row SHALL be between two items that follow each other.
A half row of a user message SHALL take the place of that empty row, also after a body of `tool-calls`.
No empty row SHALL be between two notes. Tool rows and Explored rows that follow each other SHALL count as one item for this rule.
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

### Requirement: Jumps in the viewer
`view.previous_prompt` and `view.next_prompt` SHALL move the item cursor to the nearest user message before or after the cursor.
`view.previous_tool` and `view.next_tool` SHALL do the same for tool rows and Explored rows, and for the child rows of an opened Explored row.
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

### Requirement: Blocks of one message
Adjacent text blocks of one message SHALL join with no separator.
A block that is not text SHALL show on its own line, at its place between the text.

#### Scenario: Text in three chunks
- **WHEN** the agent sends the text chunks `one`, ` two` and ` three` for one message
- **THEN** the transcript shows `one two three` on one line

#### Scenario: Image between two texts
- **WHEN** the icon form is `unicode` and the agent sends for one agent message the text `Before`, an `image` block of type `image/png` with 2048 bytes, and the text `After`
- **THEN** the transcript shows the lines `Before`, `▣ Image · image/png · 2.0 KiB` and `After`

## REMOVED Requirements

### Requirement: Shown and hidden thoughts
**Reason**: Thoughts are now folded by default.
**Migration**: Cite the scenarios of `Thought modes`.
