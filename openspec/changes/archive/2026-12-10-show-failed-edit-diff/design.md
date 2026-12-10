## Terms

| Term | Meaning |
| --- | --- |
| Compact body | The body of a folded tool row in compact detail, by `Body in compact detail` of `tool-calls`. |
| Cut diff | A diff that shows only its first `transcript.diff_lines` lines, with the row `… +N lines · <key> review` after them. |
| Review row | The row `… +N lines · <key> review` under a cut diff. |

## The user made these choices

On 2026-12-10 the user decided these points for the goal "Tools modes":

- In compact detail, a failed edit shows its diff under its tool row.
- The diff is cut at `transcript.diff_lines`, and the review row follows a cut diff.
- An edit at each other status shows no diff in compact detail.
- The setting `transcript.diff_lines` stays a setting, with the range and the default that it had.

The change `add-own-tool-rows` landed with the opposite rule, so this change corrects it.

## Decisions

### The rule applies to each failed tool call with a diff

The user named a failed edit. The requirement names a failed tool call.

| Option | Reason |
| --- | --- |
| Chosen: each failed tool call that has a diff | The body rules of `tool-calls` follow the content and the status, not the kind. A `delete` or a `move` with a diff is the same case. |
| Only the kind `edit` | It adds a rule by kind that no other body rule has. |

### The diff shows dim

`Diff of a change that did not happen` already shows the diff of a failed tool call dim.
This change keeps that rule, so the user sees that the change is not in the file.

### The diff and the failed output keep the order of the content

`Order of content` gives the order of the items of a body.
So a diff that comes before the error text shows above it, and each part has its own limit.

### A rejected edit shows its diff only if the agent reports a failure

`lott` does not change the status of a tool call after a reject answer.
An agent that sets the status `failed` after the reject then shows the dim diff in compact detail.
An agent that sets `cancelled` shows no diff. This is the smaller change, and it adds no rule for the answer.

### The band rule does not change

While the band of a request shows a diff, the tool row shows no diff.
A failed tool call has no open request, so the two rules do not meet.

### The review row has no key part when `diff.review` has no key

The row then is `… +N lines`. This is the rule of the hints, and it is the behavior before the change `add-own-tool-rows`.

### The scenario `Removed diff setting` keeps its name

The scenario of `configuration` > `Settings` checked the warning for the removed setting.
A `MODIFIED` requirement cannot drop a scenario, so the scenario stays and now states that the setting gives no warning.
The scenario `Diff lines from the file` checks a value from the file.

| Option | Reason |
| --- | --- |
| Chosen: keep the name and change the text | The validator accepts it, and each test that cites the other scenarios of `Settings` stays correct. |
| Remove `Settings` and add it with a new name | Each test and each page that cites `Settings` must then change. |

### The gallery scene sets a small limit

The scene `transcript-tool-failed-edit` sets `transcript.diff_lines` to a value below the lines of its diff.
A diff of more than 40 lines does not fit in one frame, so the default cannot show the review row.

| Option | Reason |
| --- | --- |
| Chosen: a small limit in the scene | The frame shows the tool row, the cut diff, the review row and the error text together. |
| A diff of more than 40 lines | The frame then shows only the end of the diff. |

### The scenario `Scenes that the change removed` keeps its name

It loses the line about `F4 review`. The new scenario `Review row only under a failed edit` checks that only the new scene shows the review row.
