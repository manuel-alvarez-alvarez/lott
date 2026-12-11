## Why

The agent picker shows the installed version in its own column, `installed <version>`.
The column makes each row wider. The readiness `update <version>` repeats the index version.

## What Changes

- Remove the column `installed <version>` from the agent picker.
- Show the installed version in the version column: `<installed> → <index>` for an older installed version.
- Change the readiness `update <version>` to `update`.
- In the screen reader mode, show the word `installed` before the name in place of the icon.
- The gallery scene `sheets-agent-picker` shows an installed agent with an arrow version cell.

## Capabilities

- `agent-catalog`: the mark, the rows of the agent picker and the readiness.
- `gallery`: the scene `sheets-agent-picker`.
