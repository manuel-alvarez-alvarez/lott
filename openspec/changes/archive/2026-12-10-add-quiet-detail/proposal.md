## Why

In compact detail, each edit and each command has its own tool row with its output or its diff.
A long turn then pushes the messages of the conversation out of view.
The user wants to read the conversation first, and to open the tool calls when it is necessary.

## What Changes

- Add the detail level `quiet`. It is the default of `transcript.detail`.
- In quiet detail, tool calls that follow each other show as one folded run row, such as `Edited 2 files, ran 3 commands, 1 failed`.
- An opened run row shows one folded child row for each tool call. A child row opens to the full detail of its tool call.
- `transcript.detail_toggle` cycles `quiet`, `compact` and `full`.
- `compact` and `full` stay as they are.
- The change adds no key and no colour role.

Decision record [0017](../../../../docs/decisions/0017-quiet-detail-with-run-rows.md) records the reasons.

## Capabilities

- `tool-calls`: the run row, its words, its status, its child rows and its place in the viewer.
- `transcript`: the three levels, the toggle, the opened state, the jumps, the open and fold, the gutter and the space.
- `configuration`: the values and the default of `transcript.detail`.
- `commands`: the description of `transcript.detail_toggle`.
- `shell-commands`: one scenario that depended on the old default.
- `terminal-integration`: a mouse click on a run row.
- `session-cursors`: the fork fact of a run row.
- `accessibility`: the screen reader mode prints no run row.
- `themes`: the meanings of `accent` and `tool_text`.
- `gallery`: the scenes of the quiet look.
