# Survey of terminal UIs for coding agents

- Date: 2026-12-06
- Use: evidence for the change `add-conversation-tui` and for the decisions [0007](../decisions/0007-acp-v1-default-v2-opt-in.md), [0008](../decisions/0008-shape-of-the-tui.md) and [0009](../decisions/0009-scope-of-the-first-tui.md).

This page records what other terminal UIs do and what ACP gives a client.
The survey read documentation and source code. It ran no product.

## Classes

Each function has one class:

| Class | Meaning |
| --- | --- |
| ACP | A client can do it with the data of the protocol. |
| Local | It is work of the client only: editor, keys, scroll, colours. |
| Agent | It needs the internals of one agent. ACP does not carry it. |

## Products

| Product | Version or date | Default screen | Speaks ACP as an agent |
| --- | --- | --- | --- |
| [Claude Code](https://code.claude.com/docs/en/interactive-mode) | 2.1.337 | Fullscreen for new users, scrollback as an option | Through `claude-agent-acp` |
| [Codex CLI](https://github.com/openai/codex) | rust-v0.174.0 | Fullscreen since 2026-09-30, scrollback as an option | Through `codex-acp` |
| [OpenCode](https://opencode.ai/docs/tui/) | V2, branch `dev` | Fullscreen, `mini` for scrollback | `opencode acp` |
| [pi](https://github.com/earendil-works/pi) | 1.8.0 | Fullscreen since 2026-10-01, `regular` for scrollback | Community adapter |
| [Crush](https://github.com/charmbracelet/crush) | 0.105.0 | Fullscreen only | No |
| [Amp](https://ampcode.com/docs/cli) | 2026-12 | Fullscreen only | Community adapter |
| [Grok Build](https://docs.grok.com/build/keyboard-shortcuts.md), before Cursor CLI | 2.x | Fullscreen | `grok agent stdio` |
| [Kiro CLI](https://kiro.dev/docs/reference/cli-commands/) | 3.x | Inline, `/fullscreen` as an option | `kiro-cli acp` |
| [Gemini CLI](https://github.com/google-gemini/gemini-cli) | 0.72.0 | Inline, alternate buffer as an option | `gemini --acp` |
| [Antigravity CLI](https://antigravity.google/docs/settings.md) | 1.5.0 | Inline with fullscreen overlays | `agy acp` |
| [Copilot CLI](https://docs.github.com/en/copilot/reference/cli-command-reference) | 1.0.x | Fullscreen only | `copilot --acp` |
| [Codewhale](https://github.com/codewhale-hq/Codewhale) | 0.9.x | Fullscreen | `codewhale serve --acp` |

Codewhale is the product that the task named "code whale".
It uses Rust and Ratatui, and it is also an ACP client.

ACP clients with a terminal UI:

- [Nori CLI](https://github.com/tilework-tech/nori-cli) is the nearest design to `lott`. It uses Rust.
- [Toad](https://github.com/batrachianai/toad) had no change since 2026-05.
- [Zed](https://zed.dev/docs/ai/external-agents) is the reference client, but it is an editor.

## What ACP gives a client

The source is the crate `agent-client-protocol-schema` 1.22.0 and the [protocol pages](../references.md#agent-client-protocol-acp).

| Data | v1 | v2 Preview |
| --- | --- | --- |
| Messages and thoughts | Chunks, optional message id | Chunks and full messages, message id always |
| Tool calls | `tool_call` and `tool_call_update` | `tool_call_update` only, as an upsert. Status `paused` and `cancelled`. Cancel of one tool call. |
| File changes | `diff` with `path`, `oldText`, `newText` | `diff` with `changes` and an optional `patch` |
| Command output | Client terminals. Display terminals through an extension. | Display terminals of the agent |
| Plans | `plan`. `plan_update` and `plan_removed` with a capability. | `plan_update` and `plan_removed` |
| Permission requests | Tool call and options | Title, description, subject and options |
| Questions to the user | `elicitation/create`, form and URL | The same |
| Modes | `modes` and config options | Config options only |
| Model and thought level | Config options | Config options |
| Commands | `available_commands_update` | The same, and in the session setup result |
| Context use and cost | `usage_update` | The same |
| State of the work | Only the pending `session/prompt` request | `state_update` with `running`, `requires_action`, `idle` and background work |
| Sessions | New, load, resume, list, close, delete, each with a capability | New, resume with replay, list, close as a base. Delete with a capability. |
| Subagents | Child sessions with a capability | Child sessions as a base |
| Notices and compaction | With a capability | As a base |
| Files and terminals of the client | `fs/*` and `terminal/*` | Removed |

Unstable parts in both versions: session fork, client-set title, token use at the end of a turn, prompt suggestions, session archive, session status, session options and cursors.

ACP does not give these functions: rewind of files, checkpoints, side questions, rate limits, a comment with a permission answer.
A portable way to steer a running turn does not exist in v1.

### What the agents send

All 41 agents that answered the test of the [ACP registry](https://github.com/agentclientprotocol/registry) speak v1.

| Fact | Agents |
| --- | --- |
| Mode, model and thought level come as config options. | Claude, Codex, OpenCode, Copilot, Kiro V3 |
| Mode comes only as `modes`. | Gemini CLI |
| The agent gives no auth method to a client without terminal auth. | Claude |
| `session/new` fails with `auth_required` in a clean system. | 25 of 42 agents |
| The agent does not call `fs/*` or `terminal/*`. | Claude, pi |
| The agent sends live command output to a client with the `terminal_output` extension. | Claude, Codex |
| Permission options repeat a kind. | Claude sends three `allow_always` options on plan exit. Gemini sends up to three. |
| A second prompt in a turn steers the turn. | Antigravity |
| A second prompt in a turn cancels the turn or fails. | Copilot, OpenCode |
| The agent offers `session/fork`. | 14 of 42 agents |

## The best parts of each product

| Product | Function | Class |
| --- | --- | --- |
| Claude Code | Transcript viewer with search, jumps between prompts and an editor export | Local |
| Claude Code | Visible queue. `Up` returns queued messages to the editor. | Local |
| Claude Code | `Shift+Tab` mode cycle with a footer mark | ACP |
| Claude Code | Live task list in the status area | ACP |
| Claude Code | Paste placeholder, draft stash, recovery of a cleared draft | Local |
| Claude Code | Screen reader mode with flat lines and numbered menus | Local |
| Codex CLI | One retained transcript model for both screen modes | Local |
| Codex CLI | Approval keys `y`, `a`, `p`, `d` and a fullscreen view of the request | ACP |
| Codex CLI | Status line as a list of typed items | Local |
| Codex CLI | Keymap with contexts, a help overlay made from the live keymap | Local |
| Codex CLI | Tool calls as `Ran` and `Explored` groups with a line limit | ACP |
| OpenCode | One command registry for palette, slash list, keys and help | Local |
| OpenCode | Session tabs with status marks | Local on ACP |
| OpenCode | Fixed keys for mode, thought level and model | ACP |
| pi | Print the transcript at the exit from fullscreen | Local |
| pi | Two global switches: tool output and thoughts | Local |
| pi | Theme from the terminal palette with a 4.5:1 contrast floor | Local |
| Crush | Permission dialog with one-letter keys and a diff switch | ACP |
| Crush | Notifications only when the terminal has no focus | Local |
| Amp | Edit a queued message in its place | Local |
| Amp | Model picker with effort on `Left` and `Right` | ACP |
| Grok Build | Plan review with comments on lines | ACP |
| Grok Build | Prompt queue that the user can edit, with "send now" | Local |
| Kiro CLI | Detail presets from `collapsed` to `full` | Local |
| Kiro CLI | Busy timer that stops while it waits for the user | Local |
| Gemini CLI | Permission labels with a scope: once, session, always | ACP |
| Gemini CLI | Keybinding file where a minus sign removes a default | Local |
| Antigravity | Diff review with comments that become the next prompt | ACP |
| Antigravity | Keys that go to the session that waits for the user | Local on ACP |
| Copilot CLI | Layered `Esc` and `Ctrl+C` with a hint for each press | Local |
| Copilot CLI | Session list with marks for "needs you" | Local on ACP |
| Codewhale | Guard against an accidental approval | Local |
| Codewhale | Agent picker with states such as `needs_sign_in` and the command that repairs it | Local on ACP |
| Codewhale | "Unknown, not free" as the text for a cost that the agent does not report | ACP |
| Nori CLI | Terminal login, then a new connection | ACP |
| Nori CLI | Steer only when the agent says that it can | ACP |
| Zed | Display terminals through the `terminal_output` extension | ACP |

Functions of class Agent that `lott` cannot have: file rewind, side questions, the context grid, rate limit meters and background shells that the client controls.

## What users say

| Complaint | Evidence |
| --- | --- |
| Flicker and scroll jumps | [claude-code#1913](https://github.com/anthropics/claude-code/issues/1913), [claude-code#36582](https://github.com/anthropics/claude-code/issues/36582) |
| Input with an IME | [claude-code#1547](https://github.com/anthropics/claude-code/issues/1547) |
| Mouse capture with no off switch | [claude-code#70539](https://github.com/anthropics/claude-code/issues/70539) |
| Copy that stops when fullscreen becomes the default | [codex#47996](https://github.com/openai/codex/issues/47996), [opencode#4283](https://github.com/anomalyco/opencode/issues/4283) |
| Collapsed details with no way back | [codex#47390](https://github.com/openai/codex/issues/47390) |
| An approval prompt that stops scroll | [codex#47865](https://github.com/openai/codex/issues/47865) |
| A vim mode that is not complete | [codex#33296](https://github.com/openai/codex/issues/33296) |
| A forced alternate screen | [copilot-cli#2334](https://github.com/github/copilot-cli/issues/2334) |

## Conclusions

1. The renderer decides the reputation. Draw only changes, and use synchronized output.
2. A fullscreen UI must give back what the alternate screen takes: search, copy and the history after the exit.
3. A queue that the client holds is the only way that is safe with each agent. Steer only when the agent says that it can.
4. Draw each permission option by its name. A kind is only a hint for a key.
5. Config options are the one surface for mode, model and thought level. Keep `modes` as a fallback.
6. A tool call is an upsert. The first message can be almost empty.
7. Each surface of ACP is optional for an agent. Each part of the UI needs a "not reported" state.
8. A client must ignore unknown data and answer unknown requests with an error.
