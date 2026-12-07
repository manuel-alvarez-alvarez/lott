## MODIFIED Requirements

### Requirement: Look of a user message
A user message SHALL show the user icon in column 1 of its first row, with the role `user`.
Its text SHALL show from column 4 on a plane of the role `user_background`. On each row, the plane SHALL cover the text and one cell before and after it.
Its text SHALL show as plain text. `lott` MUST NOT read it as Markdown.
Each row after the first SHALL start in column 4.

#### Scenario: Markdown marks in a prompt
- **WHEN** the user sends the prompt `use **bold** and # here`
- **THEN** the transcript shows the user icon and `use **bold** and # here`

#### Scenario: Prompt with two lines
- **WHEN** the user sends a prompt with the lines `first` and `second`
- **THEN** the transcript shows `first` and under it `second`, which starts in column 4

#### Scenario: Plane as wide as the text
- **WHEN** the screen has 80 columns and the user sends the prompt `hi`
- **THEN** columns 3 to 6 of the row have the role `user_background`
- **AND** columns 7 to 78 of the row do not have it

### Requirement: Embedded text resource
An embedded text resource SHALL show folded in compact detail and open in full detail.
The open block SHALL show the open item icon of the `icons` capability, a space and `<uri> (N lines)`. The text SHALL show below as a code block.
The file extension of the URI SHALL select the syntax colour.

#### Scenario: Open an embedded text
- **WHEN** the icon form is `unicode`, a message has an embedded text resource with the URI `file:///work/a.rs` and 3 lines, and the detail is full
- **THEN** the transcript shows `▾ file:///work/a.rs (3 lines)` and the 3 lines

### Requirement: Folded thoughts
When the thoughts mode is `folded`, a thought SHALL show as one row: the thought icon in column 1, and from column 4 `Thought · ` and one line of its text, with the role `thought`.
The line SHALL be the first line of the text that is not empty. `lott` SHALL cut it to the text column with `…`.
While the thought streams, the line SHALL be the newest line that is not empty.
A thought streams while it is the item of the newest update of its session and the session is `running`.

#### Scenario: Thought that streams
- **WHEN** the thoughts mode is `folded`, the session is `running` and the agent sends `agent_thought_chunk` updates with the lines `Read the file` and then `Check the port`
- **THEN** the transcript shows the one row `Thought · Check the port`

#### Scenario: Thought that ended
- **WHEN** the thoughts mode is `folded`, and the agent sends `agent_thought_chunk` updates with the lines `Read the file` and `Check the port`, and then `agent_message_chunk` `Done`
- **THEN** the thought row shows `Thought · Read the file`

#### Scenario: Long first line
- **WHEN** the thoughts mode is `folded`, the screen is 40 columns wide and the first line of a thought has 100 characters
- **THEN** the text of the thought row ends with `…` in column 38

### Requirement: Shown and hidden thoughts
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

#### Scenario: Thoughts show by default
- **WHEN** the configuration does not set `transcript.thoughts` and the agent sends a thought with the lines `one` and `two`
- **THEN** the transcript shows `one` and `two` on the card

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
No empty row SHALL be between two notes. The rows of an opened run of tool calls SHALL touch.
A run of tool calls SHALL count as one item.

#### Scenario: Message, two tool calls, message
- **WHEN** the timeline has an agent message, two tool calls and an agent message
- **THEN** one empty row is between the first message and the run row of the two tool calls
- **AND** the two tool calls show as one run row
- **AND** one empty row is between the run row and the last message

### Requirement: Empty session
While the timeline of the visible session has no item, the transcript SHALL show the first screen of the `app-shell` capability.

#### Scenario: New session
- **WHEN** the user makes a new session and the agent sends no update
- **THEN** the transcript shows `Write a request.`

#### Scenario: First item
- **WHEN** the user makes a new session and sends the prompt `hello`
- **THEN** the transcript does not show `Write a request.`

### Requirement: Transcript viewer
The action `transcript.view` SHALL open a full sheet with no title rule, in the context `viewer`, with the timeline of the session on the main screen.
The viewer SHALL have an item cursor: the selection bar `▌` (ASCII `|`) in column 0 of each row of one item, with the role `accent`.
The cursor SHALL start on the last item, and the view at the end.
The footer row SHALL be the status row of the viewer, with `item <n> of <total>` at the right edge.
`view.close` SHALL close the viewer.

#### Scenario: Open the viewer
- **WHEN** the timeline has 57 items and the user presses `F3`
- **THEN** the viewer shows the last item with the mark `▌`
- **AND** the status row shows `item 57 of 57`

#### Scenario: Viewer with no item
- **WHEN** the timeline has no item and the user presses `F3`
- **THEN** the viewer shows `No items`

#### Scenario: Close the viewer
- **WHEN** the viewer is open and the user presses `q`
- **THEN** the main screen shows the transcript at the place from before

### Requirement: Jumps in the viewer
`view.previous_prompt` and `view.next_prompt` SHALL move the item cursor to the nearest user message before or after the cursor.
`view.previous_tool` and `view.next_tool` SHALL do the same for runs of tool calls, and for the tool rows of an open run.
When no such item exists in that direction, the cursor SHALL stay.

#### Scenario: Next tool call
- **WHEN** the cursor is on a user message, a run of tool calls is 3 items below and the user presses `]`
- **THEN** the cursor is on that run

#### Scenario: No earlier prompt
- **WHEN** the cursor is on the first user message and the user presses `{`
- **THEN** the cursor stays

#### Scenario: Next tool row of an open run
- **WHEN** the cursor is on the first tool row of an open run of 3 tool calls and the user presses `]`
- **THEN** the cursor is on the second tool row of that run

## ADDED Requirements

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
| Folded run of tool calls | Run of tool calls | `gutter` |
| Opened run of tool calls | Open item | `accent` |
| Note and notice | The mark of its kind | The role of its kind |

#### Scenario: Shell command item
- **WHEN** the user runs `!sleep 60`
- **THEN** the row of the item has an empty gutter and starts with `$ sleep 60` in column 4

### Requirement: Look of an agent message
An agent message SHALL show its text from column 4, with the role `agent`.
Its text SHALL have no plane, so that the user message and the thought card stand out from it.
Two agent messages that follow each other SHALL each show the agent icon.

#### Scenario: Agent message rows
- **WHEN** the screen has 80 columns and the agent sends a message of 120 characters with no line break
- **THEN** the first row has the agent icon in column 1 and text from column 4
- **AND** the second row has an empty gutter and text from column 4

### Requirement: Time of a user message
The first row of a user message SHALL show the local time of its send as `HH:MM` at the right edge, with the role `text_dim`.
The time SHALL show only when the screen has 60 columns or more (reason: on a smaller screen each column goes to the text).
A user message from a replay SHALL show no time.

#### Scenario: Time on a wide screen
- **WHEN** the screen has 80 columns and the user sends `fix the failing parser test` at 14:02 local time
- **THEN** the first row of the message ends with `14:02`

#### Scenario: No time on a narrow screen
- **WHEN** the screen has 40 columns and the user sends `fix` at 14:02 local time
- **THEN** the row of the message does not show `14:02`

#### Scenario: Replayed user message
- **WHEN** a replay of `session/load` has a user message
- **THEN** the row of the message shows no time

### Requirement: Hints of the viewer
The left side of the status row of the viewer SHALL show the hints of `view.toggle_item`, `view.previous_tool` and `view.next_tool`, `view.toggle_all` and `view.close`.
The verb of `view.toggle_item` SHALL be `open` on a folded item and `fold` on an open item. On an item with no detail, that hint SHALL NOT show.
The verbs of the other hints SHALL be `tool`, `all` and `close`.

#### Scenario: Hints of the viewer
- **WHEN** the configuration changes no key and the item cursor is on an opened run
- **THEN** the status row starts with `Enter fold  [ ] tool  a all  Esc close`

#### Scenario: Hint of a folded item
- **WHEN** the configuration changes no key and the item cursor is on a folded run
- **THEN** the status row starts with `Enter open`
