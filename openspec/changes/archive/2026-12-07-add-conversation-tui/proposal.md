## Why

`lott` connects to one agent and shows its name. It cannot hold a conversation.
The user wants a full terminal UI for coding agents that shows all that ACP gives a client.
A survey of twelve terminal UIs gave the best functions of each. The user selected the shape and the scope of `lott` from them.
This change specifies that terminal UI, so that the code tasks can build it.

## What Changes

- Start an agent by name from the configuration file or from the ACP registry, in addition to `lott -- <program>`.
- Log in to the agent, with the agent methods and with a login in the terminal.
- Hold many sessions in one agent: new, list, open, close, delete, fork and rename.
- Send prompts with files, images and the output of local `!` commands.
- Hold the prompts that the user sends in a busy turn in a queue, and send one now on request.
- Show the transcript: messages, thoughts, tool calls, diffs, command output, notices and compaction.
- Answer permission requests in a dialog, and questions of the agent in a form.
- Show the plan, the subagents, the mode, the model, the thought level, the context use and the cost.
- Give a composer with history, paste chips, an external editor and a complete vim mode.
- Give a command palette, a slash list, a help view, a transcript viewer with search, and a diff review with comments.
- Read one configuration file with a key map and themes.
- Work with the terminal: mouse, clipboard, notifications, title, progress and hyperlinks.
- Give accessibility switches and a screen reader mode.
- Speak ACP v1 by default and ACP v2 as an option.
- **BREAKING**: `Ctrl+C` no longer quits at once. It clears the draft, then interrupts the turn. A second `Ctrl+C` within 2 seconds quits.
- **BREAKING**: `lott` now declares client capabilities in `initialize`.

## Capabilities

### New Capabilities

- `command-line`: the forms and the options of the `lott` command.
- `configuration`: the configuration file, the settings, and the state and cache files.
- `keymap`: the keys of each context and how the user changes them.
- `commands`: the action registry, the palette, the slash list and the help.
- `agent-catalog`: named agents and agents from the ACP registry.
- `authentication`: the login and the logout of the agent.
- `acp-v1`: the wire rules of ACP v1.
- `acp-v2`: the wire rules of ACP v2 and the selection of the version.
- `content-safety`: the rules that make agent text safe to show.
- `sessions`: the live and stored sessions and the session list.
- `prompt-turn`: the prompt, the activity of a session, the interrupt and the queue.
- `transcript`: the view of a timeline, with the viewer, the search, the copy and the export.
- `tool-calls`: tool calls, diffs and command output.
- `permissions`: the permission dialog.
- `elicitation`: the questions of the agent.
- `plans`: the plan of the agent.
- `session-config`: the mode, the model, the thought level and the other config options.
- `subagents`: child sessions.
- `status-line`: the footer.
- `composer`: the editor for the next prompt.
- `vim-mode`: the vim mode of the composer.
- `prompt-attachments`: file mentions and images.
- `shell-commands`: local `!` commands.
- `diff-review`: the review of the file changes that the agent reported.
- `themes`: the colours.
- `terminal-integration`: the features of the terminal that `lott` uses.
- `accessibility`: the switches and the screen reader mode.
- `diagnostics`: the protocol log and the status view.

### Modified Capabilities

- `app-shell`: the main screen replaces the first screen. `Ctrl+C` works in layers. New requirements give the regions, the overlays and the quit.
- `agent-connection`: the command line requirements move to `command-line`. `lott` declares client capabilities, can start the agent again, and serves messages after the handshake.

## Out of Scope

- MCP servers and a system prompt that `lott` passes to the agent. `lott` sends an empty list of MCP servers.
- The client methods `fs/*` and `terminal/*`.
- Session archive, session status, session options, cursors, auth status, provider settings and MCP over ACP.
- A screen mode that keeps the transcript in the scrollback of the terminal.
- Many agent processes in one run.
- A mode where `lott` is an ACP agent, so that an editor such as Zed or JetBrains can start it.
- Pictures on the screen. `lott` shows a line of text for each image.
- Audio in prompts.
- Key sequences of more than one key, other than the keys of the vim mode.
- Rewind of files, side questions and other functions that need the internals of one agent.
- Windows.

## Impact

- The decisions [0007](../../../../docs/decisions/0007-acp-v1-default-v2-opt-in.md), [0008](../../../../docs/decisions/0008-shape-of-the-tui.md) and [0009](../../../../docs/decisions/0009-scope-of-the-first-tui.md) record the choices of the user. Decision 0007 replaces decision 0002.
- [design.md](design.md) gives the terms, the model and the reasons that the delta specs share.
- [tasks.md](tasks.md) cuts the work into code tasks. The last code task archives this change.
- The tests of the two accepted capabilities change with the modified requirements.
- A new crate, `lott-host`, holds the work on files, processes and the network. The first code task adds its layer rule.
