## Why

In compact detail, a failed edit shows its error text and not the change that the agent tried.
The user must open the row or change to full detail to see what did not apply.
The user decided that a failed edit shows its diff in compact detail, cut at a limit that a setting gives.

## What Changes

- In compact detail, each diff of a failed tool call shows under its tool row, with its path row and up to `transcript.diff_lines` lines.
- A cut diff ends with the row `… +N lines · <key> review`, which names the key of `diff.review`.
- A tool call at each other status shows no diff in compact detail, as before.
- Add the setting `transcript.diff_lines` again: an integer from 1 to 1000, with the default 40.
- The gallery shows the cut diff of a failed edit in one compact scene.
- Full detail, quiet detail, an opened tool row and the band of a permission request do not change.

Decision record [0019](../../../../docs/decisions/0019-diff-of-a-failed-edit-in-compact-detail.md) records the reasons.

## Capabilities

- `tool-calls`: the diff of a failed tool call in compact detail, and the compact body that names it.
- `configuration`: the setting `transcript.diff_lines`.
- `permissions`: the place of the diff after the answer.
- `gallery`: the scene `transcript-tool-failed-edit`.
