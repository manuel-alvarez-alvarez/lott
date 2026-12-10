# 0018: Own tool rows and a short compact body

- Status: accepted. [0019](0019-diff-of-a-failed-edit-in-compact-detail.md) replaces the row `Diffs`.
- Date: 2026-12-10
- Replaces: the `Explored` row and the body of compact detail in the row `Detail` of [0014](0014-shape-of-the-tui-with-tool-rows.md), and the description of `compact` in the row `Detail` of [0017](0017-quiet-detail-with-run-rows.md)

## Decision

The user made these choices. The change `add-own-tool-rows` specifies them.
Each other row of 0014 and 0017 stays. Quiet detail, the detail toggle and the keys do not change.

| Topic | Choice |
| --- | --- |
| Rows | In compact and full detail, each tool call of every kind has its own tool row. No `Explored` row remains. |
| Compact body | A tool call that is `pending`, `in progress` or `paused` shows its last `transcript.tool_output_lines` output rows. A failed tool call shows its last `transcript.failed_output_lines` rows. A completed, cancelled or stopped tool call shows no body. The `→ Subagent` line shows at each status. |
| Diffs | Compact detail shows no diff. The band of a permission request shows the diff. Full detail and an opened tool row show it after the answer. The setting `transcript.diff_lines` goes away. |
| Zero lines | `transcript.tool_output_lines = 0` shows no output while a tool call runs. A failure still shows its output. |
| Full body | In full detail, a read, a search and a fetch show the same full body as an edit or a command. |
| Open and fold | `Enter` in the viewer and a click open and fold each tool row. An opened tool row shows the full body. A folded tool row shows the compact body, also in full detail. |
| Screen reader | No change. It prints one line for each tool call. |

## Evidence

- The user asked that compact and full detail do not hide reads and writes, and that each one opens to its input and output.
- One `Explored` row hid which files the agent read until the user opened it.
- In compact detail, the diff and the output of each completed tool call pushed the conversation out of view. Quiet detail does not help a user who wants to see each tool call.
- The band already shows the diff of an edit that waits. A second copy under the row makes the user read it two times.

## Rejected options

| Topic | Option | Reason |
| --- | --- | --- |
| Rows | Keep the `Explored` row in compact detail | It hides each read, and the user wants to open each one. |
| Diffs | Show a cut diff while the edit runs or after it fails | Most edits complete at once, so the diff shows only for a moment. |
| Diffs | Keep `transcript.diff_lines` with no effect | A setting with no effect misleads the user. |
| Running | Only `in progress` shows output | A pending or paused tool call can also have output. |
| Cancel | Cancelled and stopped calls show the failed body | A stop is not a fault of the tool call. |
| Fold | A folded row in full detail shows no body | A running or failed tool call then hides the rows that matter. |
| Screen reader | Print the running output | It mixes many partial lines into the output. |

## Effect on other pages

It changes the requirements that the change `add-own-tool-rows` lists. The page [Visual identity](../visual-identity.md) explains the look.
