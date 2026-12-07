# 0010: The scope of the first terminal UI, with a signature default theme

- Status: replaced by [0012](0012-terminal-default-theme-and-live-background.md)
- Date: 2026-12-07
- Replaces: [0009](0009-scope-of-the-first-tui.md)

## Decision

The user made these choices. The change `add-conversation-tui` specifies them.
This record changes only the default theme of [0009](0009-scope-of-the-first-tui.md). The change `add-visual-identity` specifies it.

| Topic | Choice |
| --- | --- |
| Agent start | `lott -- <program>`, named agents in the configuration file, and agents from the ACP registry. |
| Client file and terminal methods | `lott` does not serve `fs/*` or `terminal/*`. It shows the command output that the agent sends. |
| Unstable ACP parts | Session fork, client-set title, token use at the end of a turn, and prompt suggestions. Each needs its capability. |
| Mouse | Wheel, click and selection, with an off switch. |
| Shell command | `!` runs a local command. Its output goes into the next prompt. |
| Diff review | A view of the file changes of a session, with comments that become the next prompt. |
| Vim mode | A complete vim mode in the composer. |
| Colours | The default theme is `duet`, the signature theme of `lott`, at the colour depth `truecolor`. At each other depth, the default theme takes its colours from the terminal. A theme that the user sets wins. Named themes and theme files are also possible. |
| Accessibility | Switches for motion, symbols and colours, and a separate screen reader mode. |

## Evidence

- Claude and pi do not call the client file or terminal methods, and ACP v2 removes them. See the [survey](../research/tui-survey.md#what-the-agents-send).
- Claude and Codex send live command output to a client that has the `terminal_output` extension.
- The ACP registry gives the start data of 46 agents. Zed and JetBrains use it.
- 14 of 42 agents offer `session/fork`. The title method is in Preview since 2026-12-03.
- A partial vim mode and a mouse capture with no off switch are top complaints. See the [survey](../research/tui-survey.md#what-users-say).
- Antigravity, Copilot CLI and Grok Build have a diff review with comments.
- pi and OpenCode take the default theme from the terminal and also have named themes.
- With the theme `terminal`, two terminals give two looks, and `lott` has no look of its own. See [weak point 1](../research/ui-identity.md#weak-points-of-the-present-screen).
- The user selected the direction Duet and its signature theme. See the [selected direction](../research/ui-identity.md#selected-direction).
- Duet paints its own canvas with RGB values. At 16 colours, the palette of the terminal keeps the look of the user.
- Claude Code, Gemini CLI and Copilot CLI have a screen reader mode.

## Rejected options

| Topic | Option | Reason |
| --- | --- | --- |
| Agent start | The command line only | The user must type the full command for each run. |
| Agent start | Named agents with no registry | The user wants a picker for the agents of the registry. |
| Client file and terminal methods | Serve them | It is a large part with security risks, and v2 removes it. |
| Colours | Terminal colours only | The user wants themes. |
| Colours | Named themes only | The user wants a theme file and the colours of the terminal as options. |
| Colours | The theme `terminal` as the default at each depth | `lott` then has no look of its own. |
| Colours | The theme `duet` as the default at each depth | At 256 and 16 colours, the planes of Duet lose their steps. |
| Accessibility | Switches only | The user wants a screen reader mode. |

## Out of scope

These parts stay for later changes:

- MCP servers and a system prompt that `lott` passes to the agent.
- Session archive, session status, session options, cursors, auth status and provider settings.
- A screen mode that keeps the transcript in the scrollback.
- Many agent processes in one run.
- A mode where `lott` is an ACP agent for an editor such as Zed or JetBrains. The user asked for it on 2026-12-06 and then put it off.
- Windows.
