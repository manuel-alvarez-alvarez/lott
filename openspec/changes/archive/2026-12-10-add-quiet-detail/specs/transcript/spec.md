## MODIFIED Requirements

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
