# 0017: Quiet detail with run rows

- Status: accepted. [0018](0018-own-tool-rows-and-a-short-compact-body.md) replaces the description of `compact` in the row `Detail`.
- Date: 2026-12-09
- Replaces: the row `Detail` of [0014](0014-shape-of-the-tui-with-tool-rows.md)

## Decision

The user made these choices. The change `add-quiet-detail` specifies them.
Each other row of 0014 stays.

| Topic | Choice |
| --- | --- |
| Detail | Three levels: `quiet`, `compact` and `full`. `quiet` is the default. In quiet detail, tool calls of every kind that follow each other make one folded run row, such as `Edited 2 files, ran 3 commands, 1 failed`. Nothing shows under a folded run row. A run row opens to one row for each tool call, and each of these opens to all its detail. `compact` is the detail of 0014: the `Explored` row and the tool rows. One key cycles the three levels. A failure is red text in the words of the run row. |

## Evidence

- In compact detail, each edit and each command takes several rows. A long turn pushes the messages of the conversation out of view.
- A run row of 0011 hid the edits and the commands. The words of this run row count them, with the running and the failed ones.
- The users who want the tool rows keep them: `compact` is one key or one setting away.

## Rejected options

| Topic | Option | Reason |
| --- | --- | --- |
| Detail | Only compact and full, as in 0014 | The tool rows still push the conversation out of view. |
| Detail | A run row in place of compact | It takes the tool rows away from the users who want them. |
| Default | `compact` | The user wants to read the conversation first. |
| Failure | The failed output under a folded run row | It brings back the rows that quiet detail removes. |
| Failure | A new colour role | The role `error` already means a failure. |
| Open | One step from the run row to all detail | One run can have many tool calls, and their detail fills many screens. |
| Keys | A new key for quiet detail | The detail toggle already changes the detail. |

## Effect on other pages

It changes the requirements that the change `add-quiet-detail` lists. The page [Visual identity](../visual-identity.md) explains the look.
