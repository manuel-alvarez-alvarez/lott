# session-cursors Specification

## Purpose

The session cursors capability stores the cursors that the agent announces, and forks a session at the item of a cursor.

## Requirements

### Requirement: Stored cursors
`lott` SHALL store each cursor of a `cursor_update` in the session of `sessionId`, by `cursorId`.
The first update for a `cursorId` SHALL set the anchor. A later update MUST NOT change it. A first update with no anchor SHALL have no effect.
`lott` SHALL NOT store `_meta`. A cursor SHALL be forkable when `capabilities.fork` is an object, including `{}`. A new cursor SHALL start with no capability.

#### Scenario: Cursor with a fork capability
- **WHEN** the agent sends `cursor_update` with `"cursorId": "c1"`, an anchor and `"capabilities": {"fork": {}}`
- **THEN** the session has the cursor `c1`, and it is forkable

#### Scenario: Anchor does not change
- **WHEN** the cursor `c1` has the anchor of the message `m1` and the agent sends `cursor_update` for `c1` with the anchor of the message `m2`
- **THEN** the cursor `c1` has the anchor of `m1`

#### Scenario: First update with no anchor
- **WHEN** the agent sends `cursor_update` for the new `cursorId` `c9` with no anchor
- **THEN** the session has no cursor `c9`

### Requirement: Patch of cursor capabilities
`capabilities` of a cursor update SHALL follow the patch rules of the protocol: an omitted key leaves the stored value, `null` clears it, and an object replaces the whole stored value.

#### Scenario: Update with no capabilities key
- **WHEN** the cursor `c1` is forkable and the agent sends `cursor_update` for `c1` with no `capabilities` key
- **THEN** the cursor `c1` is forkable

#### Scenario: Capabilities cleared
- **WHEN** the cursor `c1` is forkable and the agent sends `cursor_update` for `c1` with `"capabilities": null`
- **THEN** the cursor `c1` is not forkable

#### Scenario: Capabilities replaced
- **WHEN** the cursor `c1` is forkable and the agent sends `cursor_update` for `c1` with `"capabilities": {}`
- **THEN** the cursor `c1` is not forkable

### Requirement: Fork fact
In the transcript viewer, an item with a forkable cursor SHALL show the fact `<icon> fork after` or `<icon> fork before`, by the position of the anchor, with the role `text_dim`, in one more row after its last row. The icon SHALL be the fork icon of `icons`.
A cursor SHALL belong to the item of its anchor, as the anchor table shows. With two or more forkable cursors on one item, `after` SHALL win, and then the cursor announced first.
The main view SHALL NOT show the fact.

#### Scenario: Anchor table
- **WHEN** a forkable cursor has an anchor of a row of this table
- **THEN** the cursor belongs to the item of that row

| Anchor `type` | Item |
| --- | --- |
| `user_message` | The user message with the `messageId` |
| `agent_message` | The agent message with the `messageId` |
| `agent_thought` | The thought with the `messageId` |
| `session_message` | The Session message with the `messageId` |
| `tool_call` | The tool call with the `toolCallId` |
| `compaction` | The Compaction item with the `compactionId` |

#### Scenario: Fact after a message
- **WHEN** the agent message `m2` has a forkable cursor with the position `after`, the icon form is `unicode` and the viewer is open
- **THEN** the row of `m2` shows the dim fact `⑂ fork after`

#### Scenario: Fact before a tool call
- **WHEN** the tool call `call_1` has a forkable cursor with the position `before` only, and the icon form is `unicode`
- **THEN** the row of `call_1` in the viewer shows `⑂ fork before`

#### Scenario: Fact in each icon form
- **WHEN** the message `m2` has a forkable cursor with the position `after` and the icon form is `nerd`, then `unicode`, then `ascii`
- **THEN** the fact starts with U+F0617, then `⑂`, then `Y`, and ends with ` fork after`

#### Scenario: Both positions
- **WHEN** the message `m2` has forkable cursors `c1` with `before` and `c2` with `after`, and the icon form is `unicode`
- **THEN** the row of `m2` shows `⑂ fork after`

#### Scenario: Main view
- **WHEN** a message has a forkable cursor and the viewer is closed
- **THEN** the main view shows no fork fact

### Requirement: Fork at a cursor
The action `view.fork_here`, with the default key `f` in the viewer, SHALL fork the session at the cursor of the item under the item cursor.
`lott` SHALL send `session/fork` with the ID and the directory of the source session, and the `cursorId` of the cursor that the fact shows.
The fork SHALL be a starting session. The viewer SHALL close and the fork SHALL show.

#### Scenario: Fork at an item
- **WHEN** the item `m2` shows `⑂ fork after` for the cursor `c2` of the session `s1` of `/work/app`, and the user presses `f`
- **THEN** `lott` sends `session/fork` with the `sessionId` `s1`, the `cwd` `/work/app` and the `cursorId` `c2`
- **AND** after the response with the `sessionId` `s2`, the visible session is `s2`

#### Scenario: Fork request fails
- **WHEN** the user forks at the cursor `c2` and the agent answers `session/fork` with an error
- **THEN** the visible session is the source session
- **AND** the transcript of the source ends with an error note `Fork failed: <text of the error>`

### Requirement: Availability of the fork at a cursor
`view.fork_here` SHALL be available only when the agent can fork sessions and the item has a forkable cursor. The reason SHALL be `No fork point here`.
`lott` MUST send only a `cursorId` that the agent announced on the source session and that is forkable now.

#### Scenario: Item with no cursor
- **WHEN** the item under the item cursor has no forkable cursor and the user presses `f`
- **THEN** `lott` sends nothing
- **AND** the footer shows `No fork point here`

#### Scenario: Cursor that lost the capability
- **WHEN** the cursor `c2` lost its fork capability by an update and the user presses `f` on its item
- **THEN** `lott` sends nothing

#### Scenario: Agent cannot fork
- **WHEN** the agent cannot fork sessions and the user presses `f`
- **THEN** `lott` sends nothing
- **AND** the footer shows `The agent cannot fork a session`

### Requirement: Timeline of a fork at a cursor
The timeline of a fork at a cursor SHALL be a copy of the items of the source before the cursor: for `after`, up to and including the item of the anchor, and for `before`, the items before it.
The copy SHALL end with the note `Forked from <title> at this point`. Each tool call of the copy that is not final SHALL have the local status `stopped`.
`<title>` SHALL be the title of the source in the session list.

#### Scenario: Fork after a message
- **WHEN** the timeline has the items `m1`, `m2` and `m3`, and the user forks at `fork after` of `m2`
- **THEN** the timeline of the fork shows `m1`, `m2` and then the note `Forked from Port race at this point`

#### Scenario: Fork before a message
- **WHEN** the timeline has the items `m1`, `m2` and `m3`, and the user forks at `fork before` of `m2`
- **THEN** the timeline of the fork shows `m1` and then the note

### Requirement: Items with no usable cursor
A cursor whose anchor `type` is not in the anchor table, whose `position` is not `before` or `after`, or whose anchored entity is not in the timeline SHALL be stored and SHALL NOT belong to an item.
`lott` SHALL NOT guess an item for it. The viewer SHALL show no fact for it and `view.fork_here` SHALL have no target.
The main view and the other actions of the viewer SHALL NOT change.

#### Scenario: Unknown anchor type
- **WHEN** the agent sends a forkable cursor with the anchor `{"type":"_vendor_mark","id":"x"}`
- **THEN** no item shows a fork fact
- **AND** the viewer has the same rows as before the update

#### Scenario: Unknown position
- **WHEN** the agent sends a forkable cursor with the anchor of `m2` and the position `_inside`
- **THEN** the row of `m2` shows no fork fact

#### Scenario: Message not in the timeline
- **WHEN** the agent sends a forkable cursor with the anchor of the message `m9` and the timeline has no `m9`
- **THEN** no item shows a fork fact

### Requirement: Fork fact of a run row
A folded run row SHALL show no fork fact. A child row of a run row SHALL show the fork fact of its tool call, and `view.fork_here` on it SHALL fork at that cursor.

#### Scenario: Folded run row with a cursor
- **WHEN** the detail is quiet, a tool call of a folded run row has a forkable cursor and the viewer is open
- **THEN** the run row shows no fork fact

#### Scenario: Child row with a cursor
- **WHEN** the tool call `call_1` has a forkable cursor with the position `before`, the icon form is `unicode` and the user opens its run row in the viewer
- **THEN** the child row of `call_1` shows `⑂ fork before`
