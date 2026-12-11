## Why

The agent picker shows `ready` for an installed agent and for an `npx` agent alike.
The user cannot see which agents have a download on disk.

## What Changes

- Add the icon `Installed agent` to the icon table.
- A picker row of an installed `binary` registry agent shows the icon before the name and the text `installed <version>`.
- The readiness rules do not change: `ready` or `update <version>`.
- The screen reader mode shows the text and no icon.
- The gallery scene `sheets-agent-picker` shows a marked row and an unmarked row.

## Capabilities

- `icons`: the new meaning `Installed agent`.
- `agent-catalog`: the rows of the agent picker and the readiness.
- `gallery`: the scene `sheets-agent-picker`.
