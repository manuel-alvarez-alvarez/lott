# 0019: Diff of a failed edit in compact detail

- Status: accepted
- Date: 2026-12-10
- Replaces: the row `Diffs` of [0018](0018-own-tool-rows-and-a-short-compact-body.md), and its two rejected options of the topic `Diffs`

## Decision

The user made these choices. The change `show-failed-edit-diff` specifies them.
Each other row of 0018 stays.

| Topic | Choice |
| --- | --- |
| Diffs | In compact detail, a failed tool call shows each of its diffs under its tool row. A tool call at each other status shows no diff. The band of a permission request shows the diff of an edit that waits. Full detail and an opened tool row show each diff. |
| Limit | The diff of a failed tool call shows up to `transcript.diff_lines` lines. The row `… +N lines · F4 review` follows a cut diff. |
| Setting | `transcript.diff_lines` is a setting again: an integer from 1 to 1000, with the default 40. |

## Evidence

- The user chose this rule each time the question came: a failed edit must show what did not apply.
- A failed edit stays on the screen with its error text. The diff tells which change the error text is about.
- The failed output already has its own limit, `transcript.failed_output_lines`. A diff needs a limit too, because one failed edit can change hundreds of lines.

## Rejected options

| Topic | Option | Reason |
| --- | --- | --- |
| Diffs | Show no diff in compact detail at each status | The user must open the row to see which change failed. Record 0018 chose this, and the user reversed it. |
| Diffs | Show a cut diff also while the edit runs | Most edits complete at once, so the diff shows only for a moment. |
| Limit | Show the full diff of a failed edit | A large failed edit pushes the conversation out of view. |
| Setting | A fixed limit of 40 lines | The setting existed before record 0018, and old configuration files have it. |

## Effect on other pages

It changes the requirements that the change `show-failed-edit-diff` lists. The page [Visual identity](../visual-identity.md) explains the look.
