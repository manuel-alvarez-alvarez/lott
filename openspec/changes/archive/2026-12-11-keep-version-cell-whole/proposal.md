## Why

On a narrow screen the agent picker cuts the version cell, for example `0.12.0 → 0.13.0`.
The version tells the user whether an update is ready, so it must show whole.

## What Changes

- Add the space rule for the rows of the agent picker: the version column is as wide as its widest cell.
- The picker cuts the description first, then the name, down to 1 cell plus `…`.
- The version cell with `→` gets one spare cell.

## Capabilities

- `agent-catalog`: the space of the rows of the agent picker.
