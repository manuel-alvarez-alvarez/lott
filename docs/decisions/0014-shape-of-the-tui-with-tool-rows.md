# 0014: The shape of the terminal UI, with tool rows

- Status: accepted. [0017](0017-quiet-detail-with-run-rows.md) replaces the row `Detail`. [0018](0018-own-tool-rows-and-a-short-compact-body.md) replaces its `Explored` row and its compact body.
- Date: 2026-12-08
- Replaces: [0011](0011-shape-of-the-tui-with-duet.md)

## Decision

The user made these choices. The change `add-conversation-tui` specifies them.
The user then selected the direction Duet. The change `add-visual-identity` specifies its structure.
On 2026-12-08, in the goal "UI/UX revamp", the user changed the row `Detail`. The change `revamp-look` specifies it. Each other row is the row of 0011.

| Topic | Choice |
| --- | --- |
| Screen | `lott` owns the full screen. The composer stays at the bottom. `lott` has its own scroll, search and copy. |
| Layout | One column: transcript, live area, composer, footer. Each row has a 3-column icon gutter, and the text starts in column 4. A hairline rule is above the composer. |
| Overlays | Each other view is a sheet with a title rule: above the composer, or on the full screen. The palette and the help are sheets above the composer. |
| Sessions | One agent process and many live sessions. One session is on the screen. |
| Detail | Compact by default. Reads, searches and fetches that follow each other make one `Explored` row, which reads `Exploring` while a call is active. Each other tool call has its own tool row: the kind icon in column 1, the title and the facts, and the status and the duration at the right edge. The last output rows and the diff show under the row. No run row remains. One key shows all detail. |
| Keys | One key for each common action, and a command palette. The user can change each key. |
| `Ctrl+C` | It clears the draft, then interrupts the turn. A second `Ctrl+C` quits. |
| Input in a turn | `Enter` puts the message in a queue that `lott` holds. A second key sends it now. |
| Permission requests | A band in the flow of the transcript, under the row that waits, takes the keys until the user answers. The composer row stays in view, dim. Questions of the agent use the same band. |
| Automatic approval | None in `lott`. The mode of the agent is the only policy. |

## Evidence

- Codex CLI, Claude Code, pi, OpenCode, Crush and Copilot CLI own the full screen by default. See the [survey](../research/tui-survey.md#products).
- The alternate screen takes away search, copy and the history after the exit. The complaints are in the [survey](../research/tui-survey.md#what-users-say).
- A second prompt in a turn steers one agent and cancels the turn of another agent. See the [survey](../research/tui-survey.md#what-the-agents-send).
- Agents repeat permission kinds, so each option needs its own line and name.
- The user rejected six directions in rounds one and two, and selected Duet in round four. See the [rounds](../research/ui-identity.md#rounds-and-decisions).
- In the revamp, the user compared the look with other coding agents and saw mockups of each item. One run row in words hid the edits and the commands that the user wants to see.
- Reads, searches and fetches are many and small. One row for them keeps the room that the run row gave.
- A stray `Ctrl+C` that quits at once stops the agent and all its work.

## Rejected options

| Topic | Option | Reason |
| --- | --- | --- |
| Screen | Transcript in the scrollback of the terminal | A fixed composer and a clean resize are hard there. |
| Screen | Two screen modes in the first version | It doubles the render and test work. |
| Layout | A side panel on wide terminals | It adds a second layout to specify and test. |
| Layout | User messages on the right, in bubbles (Thread) | The bubbles bring leading spaces into a copy and use width at 40 columns. |
| Detail | One run row in words for all tool calls between two messages (record 0011) | It hides the edits, the commands and their output until the user opens the run. |
| Detail | One row for each tool call, reads included (Focus) | Many reads take many rows and push the conversation out of view. |
| Detail | All detail by default | Long runs need much scroll. |
| Sessions | One live session | A user cannot leave a session at work and start a second one. |
| Sessions | Many agent processes | It adds processes, failure states and login flows. |
| Keys | A leader key | Each action needs two keys. |
| `Ctrl+C` | Quit at once | It loses the draft and the work of the agent. |
| Input in a turn | `Enter` steers | The effect depends on the agent. |
| Permission requests | A bar above a live composer | Each answer needs one more key. |
| Permission requests | A box in place of the composer | The request loses its place in the conversation, and the diff shows two times. |
| Automatic approval | A switch in `lott` | It is a second policy that the user cannot see in the agent. |

## Effect on other pages

This decision keeps the change of [0008](0008-shape-of-the-tui.md) to the `app-shell` requirement `Quit key`.
It changes the requirements that the change `revamp-look` lists. The page [Visual identity](../visual-identity.md) explains the look.
A later change can add the screen mode that keeps the transcript in the scrollback.
