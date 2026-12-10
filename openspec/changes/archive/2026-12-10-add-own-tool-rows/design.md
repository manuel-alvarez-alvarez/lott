## Terms

| Term | Meaning |
| --- | --- |
| Tool row | The one row of one tool call in compact and full detail, by `Row of a tool call` of `tool-calls`. |
| Full body | The body of full detail: the content, the diffs, the terminals, the locations and the raw data, by `Full detail`. |
| Compact body | The body of a folded tool row in compact detail, by `Body in compact detail`. |
| Open status | `pending`, `in progress` or `paused`, as `Status marks` of `tool-calls` tells. |

## The user made these choices

The ticket of the goal "Tools modes" holds the choices of the rows, the compact body, the full body and open and fold.
On 2026-12-10 the user answered the open points:

- A waiting edit shows its diff only in the band. In compact detail, the row never shows a diff.
- The open statuses show the running output.
- Compact detail shows no diff, and the setting `transcript.diff_lines` goes away.
- `transcript.tool_output_lines = 0` shows no running output.
- A cancelled or stopped tool call shows no body.
- The `→ Subagent` line shows at each status.
- A tool row that the user folds in full detail shows the compact body.
- The scenes `transcript-explored` and `transcript-exploring` go away, and `transcript-tool-reads` replaces them.
- The screen reader mode does not change.

## The user accepted the change on 2026-12-10

The user accepted the change as this branch holds it.

## Choices of this change

### What stays

- The act `Exploring <name>` of `prompt-turn` stays. It names the newest open read, and it is not an `Explored` row.
- The icon `⌕` stays as the icon of the kind `search`.
- The words and the status of a run row do not change. The counts and the status table move from the requirements of the `Explored` row into `Words of a run row` and `Status of a run row`.

### Opened and folded

- An opened tool row shows the full body in each detail level.
- A tool row starts folded in compact detail and opened in full detail. The rule `Items that the user opened or folded` of `transcript` keeps the state of the user, and the detail toggle clears it.
- A tool row with no full body has no detail. So `Enter` and a click do nothing, and the hint `open` does not show.

### Default detail of a scenario

A scenario that names no detail level starts in compact detail, as before.
A scenario that checks a diff, a location or a completed output, and names no level, now starts in full detail.
Without this rule, many scenarios of diffs and terminals could not show their lines.

### Purpose of `tool-calls`

The archive does not change the `## Purpose` of a spec.
So the archive task edits the purpose of `tool-calls` by hand, because it names the `Explored` rows.

## Decisions

### A title with two or more lines is a part of the full body

A tool row with no content, no location and no raw data has no detail.
If its title has two or more lines, the row opens, because the folded row shows them as one line.

| Option | Reason |
| --- | --- |
| Chosen: the row opens | `Full detail` puts the full title in the full body. |
| The row never opens | The user cannot read a long command in compact detail. |

A title that the folded row cuts only because the screen is narrow does not make a detail.
The scenario `Tool row with no detail` names no title, and this choice is the smaller change.

### A child row of a run row always has a detail

Quiet detail does not change. So the rule `A tool row with no full body` does not apply to a child row.

### The scene `transcript-tool-think` shows its mode switch in progress

Compact detail shows no body of a completed tool call, so the text `plan` of the scene needs an open status.
The other option was full detail for the scene. The scene table does not name full detail for it.

