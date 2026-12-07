# 0013: The scope of the first terminal UI, with no theme `duet`

- Status: accepted
- Date: 2026-12-07
- Replaces: [0012](0012-terminal-default-theme-and-live-background.md)

## Decision

The user made these choices. The change `add-conversation-tui` specifies them.
On 2026-12-07 the user made two choices that change [0010](0010-signature-default-theme.md): the default theme, and the live light and dark change. The change `follow-terminal-colours` specifies them.
Each other row is the row of 0010.
On 2026-12-07 the user also asked to remove the theme `duet`. The change `remove-duet-theme` specifies it. This record changes only the row `Colours` of [0012](0012-terminal-default-theme-and-live-background.md).

| Topic | Choice |
| --- | --- |
| Agent start | `lott -- <program>`, named agents in the configuration file, and agents from the ACP registry. |
| Client file and terminal methods | `lott` does not serve `fs/*` or `terminal/*`. It shows the command output that the agent sends. |
| Unstable ACP parts | Session fork, client-set title, token use at the end of a turn, and prompt suggestions. Each needs its capability. |
| Mouse | Wheel, click and selection, with an off switch. |
| Shell command | `!` runs a local command. Its output goes into the next prompt. |
| Diff review | A view of the file changes of a session, with comments that become the next prompt. |
| Vim mode | A complete vim mode in the composer. |
| Colours | The default theme is `terminal` at each colour depth. The built-in themes are `terminal`, `dark`, `light`, `dark-colorblind` and `light-colorblind`. `lott` has no theme `duet`. A theme that the user sets wins. Theme files are also possible. |
| Live background | With `ui.background = "auto"`, `lott` follows a light or dark report of the terminal during a session. It asks for the reports with mode 2031. A terminal with no mode 2031 behaves as before. |
| Accessibility | Switches for motion, symbols and colours, and a separate screen reader mode. |

## Evidence

- Claude and pi do not call the client file or terminal methods, and ACP v2 removes them. See the [survey](../research/tui-survey.md#what-the-agents-send).
- Claude and Codex send live command output to a client that has the `terminal_output` extension.
- The ACP registry gives the start data of 46 agents. Zed and JetBrains use it.
- 14 of 42 agents offer `session/fork`. The title method is in Preview since 2026-12-03.
- A partial vim mode and a mouse capture with no off switch are top complaints. See the [survey](../research/tui-survey.md#what-users-say).
- Antigravity, Copilot CLI and Grok Build have a diff review with comments.
- pi and OpenCode take the default theme from the terminal and also have named themes.
- With the theme `terminal`, two terminals give two looks. This is the intended effect of the new default.
- The user selected the direction Duet and its signature theme. See the [selected direction](../research/ui-identity.md#selected-direction). The user now prefers the colours of the terminal as the default.
- The user asked to remove the theme `duet` on 2026-12-07. A theme file can still set each colour of Duet, its canvas included.
- The structure of Duet stays: gutter, planes, run rows, bands and sheets. Record [0011](0011-shape-of-the-tui-with-duet.md) records it.
- Mode 2031 reports each change of the palette of the terminal. Contour, Ghostty, kitty, VTE and Helix support it. See [References](../references.md#terminal-sequences).
- Claude Code, Gemini CLI and Copilot CLI have a screen reader mode.

## Rejected options

| Topic | Option | Reason |
| --- | --- | --- |
| Agent start | The command line only | The user must type the full command for each run. |
| Agent start | Named agents with no registry | The user wants a picker for the agents of the registry. |
| Client file and terminal methods | Serve them | It is a large part with security risks, and v2 removes it. |
| Colours | Terminal colours only | The user wants themes. |
| Colours | Named themes only | The user wants a theme file and the colours of the terminal as options. |
| Colours | The theme `duet` as the default at the depth `truecolor` (record 0010) | The user prefers the colours of the terminal. |
| Colours | The theme `duet` as the default at each depth | At 256 and 16 colours, the planes of Duet lose their steps. The user also prefers the colours of the terminal. |
| Colours | Keep `duet` as a choice (record 0012) | The user asked to remove it. |
| Live background | A fixed background for the whole run | The terminal can change between light and dark during a session. |
| Live background | A query of the palette with OSC 4 or OSC 10 | The scope is only light and dark. |
| Accessibility | Switches only | The user wants a screen reader mode. |

## Out of scope

These parts stay for later changes:

- MCP servers and a system prompt that `lott` passes to the agent.
- Session archive, session status, session options, cursors, auth status and provider settings.
- A screen mode that keeps the transcript in the scrollback.
- Many agent processes in one run.
- A mode where `lott` is an ACP agent for an editor such as Zed or JetBrains. The user asked for it on 2026-12-06 and then put it off.
- Windows.
