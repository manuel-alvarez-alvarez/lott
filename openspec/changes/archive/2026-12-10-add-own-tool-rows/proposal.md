## Why

In compact and full detail, one `Explored` row hides the reads, the searches and the fetches of the agent.
The user cannot see or open one read.
In compact detail, each completed edit and command also shows its diff or its output, and pushes the conversation out of view.
The user wants each tool call on its own row, the output only of a tool call that runs or failed, and each row to open to its input and output.

## What Changes

- In compact and full detail, each tool call of every kind has its own tool row.
- **BREAKING** Remove the `Explored` row and each requirement that depends on it.
- In compact detail, a tool call that is pending, in progress or paused shows its last `transcript.tool_output_lines` rows. A failed tool call shows its last `transcript.failed_output_lines` rows. A completed, cancelled or stopped tool call shows no body. The `→ Subagent` line stays.
- Compact detail shows no diff. **BREAKING** Remove the setting `transcript.diff_lines`.
- `transcript.tool_output_lines = 0` shows no output while a tool call runs.
- In full detail, a read, a search and a fetch show the full body of an edit or a command.
- `Enter` in the viewer and a click open and fold each tool row. An opened tool row shows the full body.
- Quiet detail, the detail toggle, the keys and the screen reader mode do not change.

Decision record [0018](../../../../docs/decisions/0018-own-tool-rows-and-a-short-compact-body.md) records the reasons.

## Capabilities

- `tool-calls`: the own rows, the full body of each kind, the compact body, open and fold, and the run row counts and status that the `Explored` row owned before.
- `transcript`: the space, the jumps, the gutter and the hints without the `Explored` row.
- `configuration`: no `transcript.diff_lines`, and the new meaning of `transcript.tool_output_lines = 0`.
- `permissions`: the place of the diff after the answer.
- `terminal-integration`: a click on a tool row.
- `icons`, `themes` and `accessibility`: the texts that named the `Explored` row.
- `gallery`: the scenes that the change adds, changes and removes.
