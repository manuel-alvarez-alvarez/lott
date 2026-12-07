# 0008: The shape of the terminal UI

- Status: replaced by [0011](0011-shape-of-the-tui-with-duet.md)
- Date: 2026-12-06

## Decision

The user made these choices. The change `add-conversation-tui` specifies them.

| Topic | Choice |
| --- | --- |
| Screen | `lott` owns the full screen. The composer stays at the bottom. `lott` has its own scroll, search and copy. |
| Layout | One column: transcript, live area, composer, footer. All other views are overlays. |
| Sessions | One agent process and many live sessions. One session is on the screen. |
| Detail | Compact by default. One key shows all detail. |
| Keys | One key for each common action, and a command palette. The user can change each key. |
| `Ctrl+C` | It clears the draft, then interrupts the turn. A second `Ctrl+C` quits. |
| Input in a turn | `Enter` puts the message in a queue that `lott` holds. A second key sends it now. |
| Permission requests | A dialog takes the keys until the user answers. |
| Automatic approval | None in `lott`. The mode of the agent is the only policy. |

## Evidence

- Codex CLI, Claude Code, pi, OpenCode, Crush and Copilot CLI own the full screen by default. See the [survey](../research/tui-survey.md#products).
- The alternate screen takes away search, copy and the history after the exit. The complaints are in the [survey](../research/tui-survey.md#what-users-say).
- A second prompt in a turn steers one agent and cancels the turn of another agent. See the [survey](../research/tui-survey.md#what-the-agents-send).
- Agents repeat permission kinds, so each option needs its own line and name.
- A stray `Ctrl+C` that quits at once stops the agent and all its work.

## Rejected options

| Topic | Option | Reason |
| --- | --- | --- |
| Screen | Transcript in the scrollback of the terminal | A fixed composer and a clean resize are hard there. |
| Screen | Two screen modes in the first version | It doubles the render and test work. |
| Layout | A side panel on wide terminals | It adds a second layout to specify and test. |
| Sessions | One live session | A user cannot leave a session at work and start a second one. |
| Sessions | Many agent processes | It adds processes, failure states and login flows. |
| Detail | All detail by default | Long runs need much scroll. |
| Keys | A leader key | Each action needs two keys. |
| `Ctrl+C` | Quit at once | It loses the draft and the work of the agent. |
| Input in a turn | `Enter` steers | The effect depends on the agent. |
| Permission requests | A bar above a live composer | Each answer needs one more key. |
| Automatic approval | A switch in `lott` | It is a second policy that the user cannot see in the agent. |

## Effect on other pages

This decision changes the accepted `app-shell` requirement `Quit key`.
A later change can add the screen mode that keeps the transcript in the scrollback.
