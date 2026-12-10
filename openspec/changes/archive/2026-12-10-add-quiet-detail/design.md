## Terms

| Term | Meaning |
| --- | --- |
| Run | Tool calls that follow each other in the timeline, by the rule `Run row` of `tool-calls`. |
| Run row | The one row of a run in quiet detail. |
| Child row | The row of one tool call under an opened run row or Explored row. |
| Open status | `pending`, `in progress` or `paused`, as `Status marks` of `tool-calls` tells. |

## The user made these choices on 2026-12-09

- Three levels, with `quiet` as the default.
- The boundary rule of the Explored row.
- The words of a run row, with `accent` and `error` segments.
- Nothing under a folded run row.
- Two levels of open: the run row, then the child row.
- Red text only for a failure. No new colour role.
- No new key.

## The user accepted one revision on 2026-12-10

The row `transcript-quiet-words` of the delta of `gallery` asked for each kind of segment at 100 columns.
The eight segments of `Words of a run row` need 109 columns or more, so no scene could meet the row.
The row now names the tool calls of the scenario `All segments` of `tool-calls`.
The user accepted this text after the first acceptance of the change.

## Choices of this change

### Icon of a folded run row

A folded run row has the `Folded item` icon: `▸` in Unicode and `>` in ASCII.

- It pairs with the `Open item` icon of an opened run row. The two show that the row opens.
- A run holds more than one kind, so the icon of one kind would be wrong.
- The icon table already has it. The `icons` capability does not change.

The Explored icon stays on the Explored row of compact detail.
A run with only reads also has the folded item icon, so that each run row looks the same.

### Words

- The words with only reads, searches and fetches are the counts of the Explored row, such as `Explored 2 files, 1 search`.
- A run row never shows `Exploring` and a name. `N running` tells that a tool call is open, as it does for each other kind.
- Each tool call counts one time in its kind, as the Explored row counts reads. Two edits of one file show `Edited 2 files`.
- A tool call counts in its kind at each status. A running command shows `Ran 1 command, 1 running`.

### Kinds with their own look in compact detail

- A `think` tool call is a tool call of a run and counts in `N tools`. Its child row has the thought icon, and its detail has the text.
- No thoughts mode changes a run, `hidden` included. Each `think` call counts and has a child row.
- In compact and full detail, `hidden` still shows no row for a `think` call.
- A thought of the agent is not a tool call. Its row separates runs.
- A `switch_mode` tool call is a tool call of a run and counts in `N tools`. Its child row shows the mode switch icon and `Plan → Code`.

### Items that are not tool calls

Quiet detail shows each item that is not a tool call as compact detail does.
This includes `!` commands, the Subagent item, thoughts and compaction items.
The settings of the output and diff lines do not change.

### Scenarios that name no detail

Many scenarios expect a tool row, an Explored row or their bodies, and name no detail.
The requirement `Rows of a detail level` gives them compact detail.
So their text does not change, and their tests set `transcript.detail = "compact"`.

## Gallery

The base settings of the gallery keep compact detail, so each present scene stays as it is.
The quiet look has its own scenes, with ids that start with `transcript-quiet-`.
