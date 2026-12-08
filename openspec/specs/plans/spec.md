# plans Specification

## Purpose

The plans capability keeps the plans that the agent sends for a session, and shows them in the live area and in the plan view.

## Requirements

### Requirement: Plans of a session
A session SHALL hold its plans by plan ID.
A plan SHALL have one of two kinds: an items plan with entries, or a Markdown plan with a content and an optional path.
An entry SHALL have a content, a priority and a status.
The legacy `plan` update SHALL be the items plan with the fixed ID `default`.

#### Scenario: Legacy plan and a plan with an ID
- **WHEN** the agent sends `plan` with 2 entries and then `plan_update` with `type` `items`, `planId` `p2` and 1 entry
- **THEN** the session has two plans

#### Scenario: Legacy plan two times
- **WHEN** the agent sends `plan` with 2 entries and then `plan` with 3 entries
- **THEN** the session has one plan with 3 entries

### Requirement: An update replaces the plan
Each plan update SHALL replace the whole plan with that ID: its kind and all its content.
`lott` MUST NOT merge the entries of two updates.
An update MUST NOT change a plan with a different ID.

#### Scenario: Update with fewer entries
- **WHEN** the plan `default` has the entries `a`, `b` and `c`, and the agent sends `plan` with only the entry `b`
- **THEN** the plan view shows `b`
- **AND** the plan view does not show `a` or `c`

#### Scenario: Kind changes
- **WHEN** the plan `p1` is an items plan and the agent sends `plan_update` with `type` `markdown`, `planId` `p1` and the content `# Steps`
- **THEN** the plan view shows `Steps` for that plan and no entry

#### Scenario: Other plan stays
- **WHEN** the session has the plans `p1` and `p2`, and the agent sends `plan_update` for `p1`
- **THEN** the plan `p2` shows the same content as before

### Requirement: Plan removed
A `plan_removed` update SHALL remove the plan with that ID from the session, from the live area and from the plan view.
A `plan_removed` update for an unknown ID SHALL have no effect.

#### Scenario: Remove a plan
- **WHEN** the session has only the plan `p1` and the agent sends `plan_removed` with `planId` `p1`
- **THEN** the live area shows no plan row
- **AND** `plan.view` shows the footer message `The agent sent no plan`

#### Scenario: Unknown ID
- **WHEN** the session has the plan `p1` and the agent sends `plan_removed` with `planId` `zz`
- **THEN** the plan `p1` shows as before

### Requirement: Plans that do not show
An items plan with no entries MUST NOT show in the live area or in the plan view.
A plan of an unknown kind MUST NOT show in the live area.
In the plan view, a plan of an unknown kind SHALL show as the line `Plan of type <type> is not shown`.

#### Scenario: Plan with no entries
- **WHEN** the agent sends `plan` with an empty `entries` list
- **THEN** the live area shows no plan row
- **AND** `plan.view` shows the footer message `The agent sent no plan`

#### Scenario: Unknown kind
- **WHEN** a v2 agent sends `plan_update` with `type` `kanban` and `planId` `p1`, and the user runs `plan.view`
- **THEN** the plan view shows `Plan of type kanban is not shown`
- **AND** the live area shows no plan row

### Requirement: A plan is not a timeline item
A plan MUST NOT be an item of the timeline.
A plan update SHALL add no row to the transcript and no text to the export.

#### Scenario: Plan update during a turn
- **WHEN** the timeline has 3 items and the agent sends `plan` with 4 entries
- **THEN** the timeline has 3 items

### Requirement: Plan row of an items plan
The live area SHALL show one plan row, for the plan that changed last.
For an items plan the row SHALL be `Plan <done>/<total> ▸ <content>` (ASCII `>`).
`<done>` SHALL count the completed entries. `<total>` SHALL count the entries that are not cancelled.
`<content>` SHALL be that of the first entry in progress, or with none that of the first pending entry.
With no such entry the row SHALL be `Plan <done>/<total>`.

#### Scenario: Entry in progress
- **WHEN** the agent sends `plan` with the entries `Read the code` completed, `Find the bug` completed, `Run the tests` in progress and `Write the fix` pending
- **THEN** the live area shows `Plan 2/4 ▸ Run the tests`

#### Scenario: No entry in progress
- **WHEN** the agent sends `plan` with the entries `Read the code` completed, `Write docs` pending and `Ship` pending
- **THEN** the live area shows `Plan 1/3 ▸ Write docs`

#### Scenario: All entries completed during a turn
- **WHEN** the session is `running` and the agent sends `plan` with 3 completed entries
- **THEN** the live area shows `Plan 3/3`

#### Scenario: Cancelled entry
- **WHEN** a v2 agent sends an items plan with the entries `a` completed, `b` cancelled and `c` pending
- **THEN** the live area shows `Plan 1/2 ▸ c`

### Requirement: Plan row of a Markdown plan
For a Markdown plan the row SHALL be `Plan: <line>`.
`<line>` SHALL be the first line of the content that is not empty. `lott` SHALL remove the `#` marks and the spaces at its start.
A Markdown plan with an empty content SHALL show the row `Plan`.

#### Scenario: Heading as the first line
- **WHEN** the agent sends `plan_update` with `type` `markdown` and a content that has an empty line and then `## Fix the port race`
- **THEN** the live area shows `Plan: Fix the port race`

#### Scenario: Empty content
- **WHEN** the agent sends `plan_update` with `type` `markdown` and the content ``
- **THEN** the live area shows `Plan`

### Requirement: More than one plan
When two or more plans show in the live area, the plan row SHALL end with ` (+N plans)`. N SHALL be the number of the other plans.
For one other plan the text SHALL be ` (+1 plan)`.
When the plan of the row is removed, the row SHALL show the plan that changed last of the others.

#### Scenario: Three plans
- **WHEN** the session has the plans `p1`, `p2` and `p3`, and `p3` changed last with 1 of 2 entries completed and the pending entry `Ship`
- **THEN** the live area shows `Plan 1/2 ▸ Ship (+2 plans)`

#### Scenario: Newest plan removed
- **WHEN** the session has the plans `p1` and `p2`, `p2` changed last and the agent sends `plan_removed` for `p2`
- **THEN** the live area shows the row of `p1` with no `(+`

### Requirement: One line in the plan row
The folded plan row SHALL be one row.
The content of an entry SHALL show as inline Markdown. A line break in it SHALL show as a space.
A row that is wider than the screen SHALL end with `…`.

#### Scenario: Markdown in an entry
- **WHEN** the first pending entry of a plan has the content `Fix **all** tests`
- **THEN** the plan row shows `Fix all tests` with `all` in bold

#### Scenario: Long entry
- **WHEN** the screen is 40 columns wide and the entry of the plan row has 200 characters
- **THEN** the plan row is one row that ends with `…`

### Requirement: Entry marks
An entry SHALL show the mark of its status from the entry table, before its content.
A completed entry SHALL be dim. A cancelled entry SHALL be dim and SHALL have a line through its text.
An unknown status SHALL show as `pending`.

#### Scenario: Entry table
- **WHEN** the open plan shows an entry with the content `Step` and a status of this table
- **THEN** the entry shows the line of its row

| Status | Line | ASCII line |
| --- | --- | --- |
| `pending` | `□ Step` | `[ ] Step` |
| `in_progress` | `▸ Step` | `[>] Step` |
| `completed` | `✓ Step`, dim | `[x] Step` |
| `cancelled` | `⊘ Step`, dim, with a line through `Step` | `[-] Step` |
| `blocked` (unknown) | `□ Step` | `[ ] Step` |

### Requirement: Entry priority
An entry with the priority `high` SHALL show `!` and a space before its content, in each place that shows the content.
An entry with the priority `low` SHALL show `↓` (ASCII `v`) and a space before its content, in each place that shows the content.
An entry with the priority `medium` SHALL show no priority mark. An unknown priority SHALL show as `medium`.

#### Scenario: High priority
- **WHEN** the plan row shows the pending entry `Fix the build` with the priority `high` in a plan of 2 entries
- **THEN** the live area shows `Plan 0/2 ▸ ! Fix the build`

#### Scenario: Low and unknown priority
- **WHEN** the open plan has the pending entries `a` with the priority `low` and `b` with the priority `urgent`
- **THEN** the entries show `□ ↓ a` and `□ b`

#### Scenario: Low priority in ASCII
- **WHEN** `ui.ascii` is true and the open plan has the pending entry `a` with the priority `low`
- **THEN** the entry shows `[ ] v a`

### Requirement: Plan toggle
The action `plan.toggle` SHALL change the plan row between its folded form and its open form.
The open form of an items plan SHALL start with the row `Plan <done>/<total>`. One row for each entry, with its mark, SHALL follow.
The open form SHALL have 6 rows or fewer. The reason is that the live area has 8 rows and needs rows for the status and the queue.
The form SHALL belong to the session view.

#### Scenario: Open a plan of four entries
- **WHEN** the live area shows `Plan 2/4 ▸ Run the tests` and the user presses `Ctrl+T`
- **THEN** the live area shows `Plan 2/4` and under it the 4 entries with their marks

#### Scenario: Fold the plan again
- **WHEN** the plan shows open and the user presses `Ctrl+T`
- **THEN** the live area shows the one row `Plan 2/4 ▸ Run the tests`

#### Scenario: Other session view
- **WHEN** the user opens the plan in session A and then makes session B visible
- **THEN** the plan row of session B shows folded

### Requirement: Open plan with many entries
When an items plan has more than 5 entries, the open form SHALL show 5 entries that follow each other.
The window SHALL start one entry before the entry of the folded row.
`lott` SHALL then move the window to an earlier entry until it shows 5 entries.
With no entry in progress and no pending entry, the window SHALL show the last 5 entries.

#### Scenario: Entry in the middle
- **WHEN** an open plan has 10 entries and entry 6 is the first entry in progress
- **THEN** the live area shows the entries 5 to 9

#### Scenario: Entry at the end
- **WHEN** an open plan has 10 entries and entry 10 is the first entry in progress
- **THEN** the live area shows the entries 6 to 10

#### Scenario: Entry at the start
- **WHEN** an open plan has 10 entries and entry 1 is the first entry in progress
- **THEN** the live area shows the entries 1 to 5

### Requirement: Open form of a Markdown plan
The open form of a Markdown plan SHALL start with the row `Plan`. Up to 5 rows of its content SHALL follow, as Markdown.
When the content has more than 5 rows, the fifth row SHALL be `… +N lines`. N SHALL be the number of rows that do not show.

#### Scenario: Long Markdown plan
- **WHEN** an open Markdown plan has a content of 20 rows
- **THEN** the live area shows `Plan`, the first 4 rows of the content and `… +16 lines`

### Requirement: Plan toggle with no plan row
With no plan that shows in the live area, `plan.toggle` SHALL show the footer message `The agent sent no plan`.
With such a plan and no plan row, it SHALL show the footer message `The plan view shows the plan`.

#### Scenario: No plan
- **WHEN** the agent sent no plan and the user presses `Ctrl+T`
- **THEN** the footer shows `The agent sent no plan`

#### Scenario: Plan that is done
- **WHEN** the session is `idle`, each entry of its plan is completed and the user presses `Ctrl+T`
- **THEN** the footer shows `The plan view shows the plan`

### Requirement: Plan row goes away
The plan row of an items plan SHALL go away when two conditions are true.
The conditions are: the session is `idle`, and the plan has no entry that is pending or in progress.
The plan row of a Markdown plan SHALL go away when the session is `idle`.
The plan SHALL stay in the plan view.
The plan row SHALL show again at the next plan update of the session.

#### Scenario: Plan done at the end of the turn
- **WHEN** each entry of the plan is completed and the turn ends
- **THEN** the live area shows no plan row
- **AND** `plan.view` shows the plan with its entries

#### Scenario: Plan with work left
- **WHEN** the plan has a pending entry and the turn ends
- **THEN** the live area shows the plan row

#### Scenario: Next turn with no plan update
- **WHEN** the plan row went away and the user sends a new prompt
- **THEN** the live area shows no plan row while the agent sends no plan update

#### Scenario: New plan update
- **WHEN** the plan row went away and the agent sends `plan` with the pending entry `Next step`
- **THEN** the live area shows `Plan 0/1 ▸ Next step`

### Requirement: Plan view
The action `plan.view` SHALL open an overlay in the context `viewer`.
It SHALL show the plans of the session on the main screen, in the order of their first update.
An items plan SHALL show the line `Plan · <done>/<total> done` and then each entry with its mark. The content of an entry SHALL show in full, as inline Markdown.
A Markdown plan SHALL show the line `Plan` and then its content as Markdown.
One empty row SHALL be between two plans.

#### Scenario: Items plan in the plan view
- **WHEN** the plan has the entries `Read the code` completed and `Write the fix` pending, and the user sends the draft `/plan`
- **THEN** the plan view shows `Plan · 1/2 done`, `✓ Read the code` and `□ Write the fix`
- **AND** no prompt goes to the agent

#### Scenario: Markdown plan in the plan view
- **WHEN** the session has a Markdown plan with the content `# Steps` and `1. Find the bug`, and the user runs `plan.view`
- **THEN** the plan view shows `Plan`, then `Steps` in bold, then `1. Find the bug`

#### Scenario: Long entry
- **WHEN** the plan view is 40 columns wide and an entry has 100 characters
- **THEN** the entry shows on 3 rows or more with no `…`

### Requirement: Path of a Markdown plan
When a Markdown plan has a path, the plan view SHALL show the path on the row under `Plan`.
A path inside the session directory SHALL show relative to that directory.
The path SHALL be a hyperlink to its `file` URI. The capability `terminal-integration` owns the hyperlinks.
`lott` MUST NOT read the file. The plan view SHALL show the content of the update.

#### Scenario: Plan with a path
- **WHEN** the session directory is `/work` and the agent sends a Markdown plan with `path` `/work/.plans/fix.md` and the content `# Fix`
- **THEN** the plan view shows `.plans/fix.md` under `Plan`, and then `Fix`

#### Scenario: Plan with a path that does not exist
- **WHEN** the agent sends a Markdown plan with `path` `/no/such/file.md` and the content `# Fix`
- **THEN** the plan view shows `/no/such/file.md` and `Fix`

### Requirement: Keys of the plan view
The plan view SHALL have an item cursor that moves from plan to plan.
The movement actions of the `viewer` context and `view.close` SHALL work as in the transcript viewer.
`view.copy_item` SHALL copy the plan of the cursor.
Each other action of the `viewer` context SHALL have no effect in the plan view.

#### Scenario: Close the plan view
- **WHEN** the plan view is open and the user presses `q`
- **THEN** the plan view closes

#### Scenario: Key with no effect
- **WHEN** the plan view is open and the user presses `x`
- **THEN** the plan view stays open and `lott` sends nothing to the agent

### Requirement: Copy a plan
The copy of a Markdown plan SHALL be its content.
The copy of an items plan SHALL be one line for each entry: `- [x] <content>` for a completed entry, and `- [ ] <content>` for each other entry.
An entry in progress SHALL end with ` (in progress)`. A cancelled entry SHALL end with ` (cancelled)`.
The footer SHALL show `Copied N lines`, or `Copied 1 line` for one line.

#### Scenario: Copy an items plan
- **WHEN** the plan has the entries `a` completed, `b` in progress and `c` pending, and the user presses `y` in the plan view
- **THEN** the clipboard holds the lines `- [x] a`, `- [ ] b (in progress)` and `- [ ] c`
- **AND** the footer message starts with `Copied 3 lines`

#### Scenario: Copy a Markdown plan
- **WHEN** the cursor is on a Markdown plan with the content `# Fix` and the user presses `y`
- **THEN** the clipboard holds `# Fix`
- **AND** the footer message starts with `Copied 1 line`

### Requirement: Plan view with no plan
When the session has no plan for the plan view, `plan.view` SHALL open no overlay.
The footer SHALL then show `The agent sent no plan`.
When the last plan is removed while the plan view is open, the view SHALL show `The agent sent no plan`.

#### Scenario: Agent sent no plan
- **WHEN** the agent sent no plan and the user sends the draft `/plan`
- **THEN** no overlay opens
- **AND** the footer shows `The agent sent no plan`

#### Scenario: Plan removed while the view is open
- **WHEN** the plan view shows the only plan `p1` and the agent sends `plan_removed` for `p1`
- **THEN** the plan view shows `The agent sent no plan`

### Requirement: Plan view follows the updates
While the plan view is open, each plan update SHALL change the view at once.
The item cursor SHALL stay on its plan. When that plan is removed, the cursor SHALL go to the plan before it, or to the first plan.

#### Scenario: Entry completes while the view is open
- **WHEN** the plan view shows `□ Write the fix` and the agent sends `plan` with that entry completed
- **THEN** the plan view shows `✓ Write the fix`

### Requirement: Plans from a replay
A plan update in the replay of a load SHALL change the plans as a live update does.
After the load, the live area and the plan view SHALL show the last state of each plan.

#### Scenario: Two plan updates in a replay
- **WHEN** the replay of `session/load` has `plan` with 2 pending entries and then `plan` with the same entries, the first completed
- **THEN** after the load the live area shows `Plan 1/2 ▸` and the content of the second entry

### Requirement: Plans of a child session
A plan of a child session SHALL show only while the main screen shows that child session.
It MUST NOT show in the live area or in the plan view of the parent session.

#### Scenario: Plan from a subagent
- **WHEN** the visible session has no plan and its child session sends `plan` with 2 entries
- **THEN** the live area of the visible session shows no plan row
- **AND** `plan.view` shows the footer message `The agent sent no plan`

#### Scenario: Child view
- **WHEN** a child session sent `plan` with 2 entries and the main screen shows that child session
- **THEN** the live area shows the plan row of the child session

### Requirement: Plan rows are optional
The plan rows SHALL be optional rows of the live area.
The capability `app-shell` owns the order in which the regions give up rows on a small screen.
When the live area gives the plan no row, the plan SHALL stay in the plan view.

#### Scenario: Smallest screen
- **WHEN** the screen has 40 columns and 10 rows, the session is `running` and the agent sends `plan` with 4 entries
- **THEN** the composer, the footer and one transcript row or more show
- **AND** `plan.view` shows the 4 entries
