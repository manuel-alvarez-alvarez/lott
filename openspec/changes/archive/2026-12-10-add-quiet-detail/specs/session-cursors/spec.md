## ADDED Requirements

### Requirement: Fork fact of a run row
A folded run row SHALL show no fork fact. A child row of a run row SHALL show the fork fact of its tool call, and `view.fork_here` on it SHALL fork at that cursor.

#### Scenario: Folded run row with a cursor
- **WHEN** the detail is quiet, a tool call of a folded run row has a forkable cursor and the viewer is open
- **THEN** the run row shows no fork fact

#### Scenario: Child row with a cursor
- **WHEN** the tool call `call_1` has a forkable cursor with the position `before`, the icon form is `unicode` and the user opens its run row in the viewer
- **THEN** the child row of `call_1` shows `⑂ fork before`
