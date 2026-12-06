## Why

`lott` has no behavior yet.
A walking skeleton proves the full path from the terminal to an agent.
Later changes build on this path.

## What Changes

- Add the app shell: start, first screen, quit key and terminal restore.
- Add the agent connection: one agent process and the ACP v1 handshake on stdio.
- Name the agent command on the command line: `lott -- <program> [<argument>...]`.
- Show the agent name after the handshake.
- Show a failure when the agent does not start, fails the handshake or exits.

## Capabilities

### New Capabilities

- `app-shell`: the start, the screen and the exit of the application.
- `agent-connection`: the agent command, the agent process and the ACP v1 handshake.

### Modified Capabilities

None.

## Out of Scope

- Sessions, prompts, tool calls and permission requests.
- Authentication with an agent.
- ACP v2, the agent registry and configuration files.
- A restart of a failed agent.

## Impact

The app shell task implements `app-shell`.
The agent connection task implements `agent-connection` and archives this change.
