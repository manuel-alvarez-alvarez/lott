## ADDED Requirements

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
