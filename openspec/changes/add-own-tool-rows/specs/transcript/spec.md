## MODIFIED Requirements

### Requirement: Space between items
One empty row SHALL be between two items that follow each other.
A half row of a user message SHALL take the place of that empty row, also after a body of `tool-calls`.
No empty row SHALL be between two notes. Tool rows, run rows and the child rows of a run row that follow each other SHALL count as one item for this rule.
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
`view.previous_tool` and `view.next_tool` SHALL do the same for tool rows and run rows, and for the child rows of an opened run row.
When no such item exists in that direction, the cursor SHALL stay.

#### Scenario: Next tool call
- **WHEN** the cursor is on a user message, a tool row is 3 items below and the user presses `]`
- **THEN** the cursor is on that tool row

#### Scenario: No earlier prompt
- **WHEN** the cursor is on the first user message and the user presses `{`
- **THEN** the cursor stays

#### Scenario: Next tool row of an open run
- **WHEN** the detail is quiet, the cursor is on the first child row of an opened run row of 3 reads and the user presses `]`
- **THEN** the cursor is on the second child row of that run row

#### Scenario: Next run row
- **WHEN** the detail is quiet, the cursor is on a user message, a run row is below it and the user presses `]`
- **THEN** the cursor is on that run row

#### Scenario: Next child row of a run
- **WHEN** the cursor is on an opened run row and the user presses `]`
- **THEN** the cursor is on the first child row of that run row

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

### Requirement: Hints of the viewer
From column 1, the column of the footer hints, the status row of the viewer SHALL show the hints of `view.toggle_item`, `view.previous_tool` and `view.next_tool`, `view.toggle_all` and `view.close`.
The verb of `view.toggle_item` SHALL be `open` on a folded item and `fold` on an open item. On an item with no detail, that hint SHALL NOT show.
The verbs of the other hints SHALL be `tool`, `all` and `close`. While no search input and no search shows, the status row SHALL show no other text.

#### Scenario: Hints of the viewer
- **WHEN** the configuration changes no key and the item cursor is on an opened tool row
- **THEN** the status row starts with ` Enter fold  [ ] tool  a all  Esc close`

#### Scenario: Hint of a folded item
- **WHEN** the configuration changes no key and the item cursor is on a folded tool row
- **THEN** the status row starts with ` Enter open`

#### Scenario: Status row with no count
- **WHEN** the timeline has 57 items and the viewer is open
- **THEN** the status row does not show `item 57 of 57`
