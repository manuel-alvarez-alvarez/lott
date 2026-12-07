## Context

`lott` starts one agent, does the ACP v1 handshake and shows the agent name.
This change specifies the full terminal UI on top of that skeleton.
The user made the product choices in the decisions [0007](../../../../docs/decisions/0007-acp-v1-default-v2-opt-in.md), [0008](../../../../docs/decisions/0008-shape-of-the-tui.md) and [0009](../../../../docs/decisions/0009-scope-of-the-first-tui.md).
The evidence is in the [survey](../../../../docs/research/tui-survey.md).

The delta specs are the claims. This page gives the terms, the model and the reasons that the specs share.
When this page and a delta spec disagree, the delta spec is correct, and this page needs a repair.

## Goals

- Show all that ACP v1 and ACP v2 give a client, and nothing that they do not give.
- Work with each agent, also with an agent that sends only the base of the protocol.
- Keep each fact of a protocol version in `lott-acp`.
- Make each claim testable with the fake agent and a pseudo-terminal.

## Non-goals

The proposal lists the parts that are out of scope.

## Terms

| Term | Meaning |
| --- | --- |
| Agent | The one agent process of a run. |
| Session | One conversation with the agent. It has an ACP session ID. |
| Live session | A session that is active on the connection: created, loaded, resumed or forked in this run, and not closed. |
| Stored session | A session that the agent or the local index knows, but that is not live. |
| Visible session | The one live session that the main screen shows. |
| Child session | A session of a subagent. The agent starts it. It has a parent session. |
| Turn | The work of the agent from one start of work to the next idle state. |
| Activity | The state of the work of a session: `idle`, `running`, `requires action`, `unknown` or `busy`. |
| Timeline | The ordered items of one session. |
| Item | One entry of a timeline: a message, a thought, a tool call or one of the other kinds in [Timeline items](#timeline-items). |
| Entity | A thing with an ID that updates change in place: an item, a plan, a terminal, a config option list. |
| Transcript | The view of a timeline. |
| Live area | The rows between the transcript and the composer: status, subagents, background work, plan and queue. |
| Composer | The editor for the next prompt. |
| Draft | The content of the composer. |
| Footer | The last row of the screen. |
| Overlay | A view that covers the transcript: a picker, a viewer or a form. |
| Dialog | An overlay that takes the keys until the user answers: a permission request, a question, a confirmation. |
| Action | One thing that the user can do. It has a stable ID such as `session.new`. |
| Agent command | A slash command that the agent advertises. |
| Queue | The prompts that `lott` holds for a session until it can send them. |
| Agent text | Each string that comes from the agent. |

## Architecture

The layer rules of [ARCHITECTURE.md](../../../../ARCHITECTURE.md) stay. The code tasks keep that page correct.

| Crate | New role |
| --- | --- |
| `lott-core` | The model of this page, the events, the action registry, and the ports. It holds no protocol type and does no input or output. |
| `lott-acp` | The adapters `v1` and `v2`. Each adapter turns wire messages into model events and model commands into wire messages. |
| `lott-tui` | The views, the key decoding and the terminal control. |
| `lott-host` (new) | The work on the operating system that is not the terminal and not the agent protocol: configuration files, state files, the registry, downloads, local shell commands, clipboard programs, the file index and the external editor. It depends on `lott-core` only. |
| `lott` | The binary. It joins the layers. |
| `lott-fake-agent` | The scripted agent for the tests. It learns each message that the scenarios need. |

The first code task adds `lott-host` to the layer check and to the architecture page.
The UI data flow stays in one direction: an event changes the state, and the view draws the state.

## Model

### Entities and updates

Each entity has the key (session, kind, ID).
An update for an unknown key makes the entity. An update for a known key changes it in place.
The first update of an item fixes its place in the timeline.
Each field of an update has one of three states: not given (keep), cleared or a value (replace). In v1, only the patch fields of the protocol can be cleared.
A list field is replaced as a whole. A chunk appends to a list.

This is the v2 model. The v1 adapter maps v1 messages to it.

### Session

A session holds:

- ID, parent ID, working directory, additional directories, title and time of the last activity.
- Activity, the stop reason of the last turn, and the start time of the current turn.
- The timeline.
- Plans by ID.
- Config options, as one ordered list.
- Agent commands, as one list.
- Context use and cost.
- Display terminals by ID.
- Pending permission requests and questions.
- The queue and the draft.
- Prompt suggestions.
- Background work (v2) and child sessions.

### Activity

| Activity | v1 source | v2 source |
| --- | --- | --- |
| `idle` | No `session/prompt` request is pending. | `state_update` with `idle` |
| `running` | A `session/prompt` request is pending and no request waits for the user. | `state_update` with `running` |
| `requires action` | A permission request or a question of the session waits for the user. | `state_update` with `requires_action`, or a request that waits for the user |
| `unknown` | Only for a child session. | `state_update` with `unknown` |
| `busy` | Only for a child session with a state that `lott` does not know. | `state_update` with a state that `lott` does not know |

### Timeline items

| Kind | Source |
| --- | --- |
| User message | The prompt of the user, or a user message of the agent |
| Agent message | Message chunks of the agent |
| Thought | Thought chunks of the agent |
| Tool call | Tool call updates |
| Subagent | The first `subagent_update` of a child session |
| Session message | A message between sessions |
| Compaction | Compaction updates |
| Notice | A `notice` update |
| Shell command | A local `!` command |
| Note | A line that `lott` writes: an error, a stop reason, a change of mode by the agent |

Plans, config options, commands, use data and terminals are not items. The live area, the footer and the overlays show them.

## Agent abilities

The capabilities that are not about the wire name an ability, such as "when the agent can list sessions".
The adapters read each ability from the `initialize` result. The capabilities `acp-v1` and `acp-v2` own the exact gates.
A v1 path starts at `agentCapabilities`, unless the table says "root".

| Ability | v1 source | v2 source |
| --- | --- | --- |
| list sessions | `sessionCapabilities.list` | `capabilities.session` |
| open with history | `loadSession` | `capabilities.session`, with `session/resume` and a replay |
| resume | `sessionCapabilities.resume` | `capabilities.session` |
| close | `sessionCapabilities.close` | `capabilities.session` |
| delete | `sessionCapabilities.delete` | `capabilities.session.delete` |
| fork | `sessionCapabilities.fork` | `capabilities.session.fork` |
| rename | `sessionCapabilities.title` | `capabilities.session.title` |
| more directories | `sessionCapabilities.additionalDirectories` | `capabilities.session.additionalDirectories` |
| logout | `auth.logout` | `authMethods` with one or more entries |
| image prompt | `promptCapabilities.image` | `capabilities.session.prompt.image` |
| embedded context | `promptCapabilities.embeddedContext` | `capabilities.session.prompt.embeddedContext` |
| audio prompt | `promptCapabilities.audio` | `capabilities.session.prompt.audio` |
| steering | root `_meta.steering.supported` | Always: a prompt goes into a session in each state |

## Screen

The main screen has one column:

```text
┌──────────────────────────────────────────────┐
│ Transcript                                   │  all rows that the other regions leave
│                                              │
├──────────────────────────────────────────────┤
│ Live area: status, subagents, plan, queue    │  0 to 8 rows
│ ┌──────────────────────────────────────────┐ │
│ │ Composer                                 │ │  3 to 12 rows
│ └──────────────────────────────────────────┘ │
│ Footer                                       │  1 row
└──────────────────────────────────────────────┘
```

A popup opens above the composer: the slash list, the mention list.
A dialog replaces the composer rows and can take more rows.
An overlay covers the transcript and the live area. The footer stays.

The keys go to the view that has the focus. The focus is on the view that opened last.
A dialog that opens under an overlay waits for the focus until the overlay closes.
A key that the context of the focus does not bind goes to the `global` context.
The one exception is a popup: such a key goes first to the `composer` context.

## Decisions

Each decision gives the rule and its reason. The delta specs hold the full rules.

### D1. A model with the shape of v2

**Rule:** the core model is the v2 model. **Reason:** v2 data cannot fit a v1 model, and v1 data fits a v2 model.

### D2. Tolerant decoding

**Rule:** the adapters read each message as JSON and take the known parts. An unknown update, an unknown content type and an unknown enum value never end the connection.
**Reason:** the typed v1 enums of the SDK fail on an unknown value, and agents send private extensions.

### D3. Messages without an ID (v1)

**Rule:** a chunk without `messageId` joins the last item of the timeline when that item has the same kind and also has no ID. If not, it starts a new item.
**Reason:** v1 gives no boundary. This rule splits a message at each tool call, which is how the turn reads.

### D4. The prompt of the user in the timeline

**Rule:** `lott` adds the prompt to the timeline when it sends it. In v1, user chunks that arrive directly after that prompt replace its content.
In v2, the `messageId` of the response joins the prompt with the user message of the agent.
**Reason:** some v1 agents echo the prompt, and the user must not see it two times.

### D5. No client file and terminal methods

**Rule:** `lott` does not advertise `fs` or `terminal`. It advertises the `terminal_output` extension and shows display terminals.
**Reason:** decision 0009. A display terminal is the same thing in v1 with the extension and in v2.

### D6. Capabilities that unlock data

**Rule:** in v1, `lott` advertises terminal auth, form and URL elicitation, boolean config options, notices, compaction, plan operations and subagents.
**Reason:** agents hold these parts back from a client that does not advertise them. Claude gives no auth method without terminal auth.

### D7. Config options first

**Rule:** when a session has config options, `lott` ignores `modes`. Without config options, `lott` makes one option of category `mode` from `modes`.
**Reason:** the protocol text says so, and v2 has no `modes`. The UI then has one selector model.

### D8. The queue is in the client

**Rule:** `Enter` in a busy session adds the prompt to a queue in `lott`. `lott` sends the next queued prompt after a turn that ends with `end_turn`. After each other end, the queue waits for the user.
**Reason:** decision 0008. A queue that runs after an error or an interrupt can send a prompt that no longer fits.

### D9. Send now

**Rule:** the send-now action sends a prompt into a busy session. With v2 it sends `session/prompt` at once. With v1 and the steering extension it uses the extension. With plain v1 it interrupts the turn and then sends the prompt.
**Reason:** steering is not portable. The user gets the best effect that the agent has, and the footer names the effect.

### D10. Three ways to say no

**Rule:** in a permission dialog, a reject option answers the request and the turn continues. `Esc` interrupts the turn, and the request gets the outcome `cancelled`.
**Reason:** it is the layered interrupt of decision 0008. It maps to the two things that ACP has: an option and `session/cancel`.

### D11. Permission options by name

**Rule:** the dialog draws each option with the name from the agent, in the order of the agent. A digit selects an option. A letter key works only when one option has that kind.
**Reason:** agents repeat kinds. A key for "the `allow_always` option" would select the wrong one.

### D12. Stale tool calls

**Rule:** when a v1 turn ends, each tool call of that turn that is not final gets the local status `stopped`, or `cancelled` after an interrupt. A later update still changes it.
**Reason:** v1 has no `cancelled` status, and clients showed tool calls as running for ever.

### D13. Open a stored session with its history

**Rule:** to open a stored session, `lott` uses `session/load` when the agent has it, and `session/resume` if not. In v2 it uses `session/resume` with a replay from the start.
**Reason:** the user wants to read the history. Resume without replay gives an empty transcript.

### D14. One working directory

**Rule:** each session that `lott` makes uses the directory where `lott` started. A stored session opens with its own stored directory.
**Reason:** ACP fixes the directory of a session at its setup. One directory for a run is what a terminal user expects.

### D15. Terminal login

**Rule:** for a terminal auth method, `lott` shows the full command, leaves the full screen, runs the agent program with the arguments of the method, and then starts a new connection.
**Reason:** the protocol text gives this procedure. Environment entries that change how a program loads stay off until the user turns them on.

### D16. Registry agents need consent

**Rule:** `lott` shows the exact command and the download address before the first start of a registry agent at a version. It checks the checksum when the registry gives one. It does not start a quarantined agent.
**Reason:** a registry entry makes `lott` download and run code.

### D17. Agent text is not trusted

**Rule:** `lott` removes control characters from all agent text. In command output it keeps only colour and style sequences. It never opens a link or loads a remote resource by itself.
**Reason:** agent text can hold terminal escape sequences and misleading characters.

### D18. One action registry

**Rule:** each action has one ID, one description, an optional slash name and default keys. The palette, the slash list, the key map and the help read the same registry.
**Reason:** decision 0008. The help then always shows the keys that are in effect.

### D19. Agent commands keep their names

**Rule:** when an agent command and a `lott` command have the same slash name, the agent command keeps the name. The `lott` command gets the name `/lott:<name>`.
**Reason:** an agent command is sent as text, so its name cannot change. A `lott` command is also in the palette.

### D20. Colours

**Rule:** the default theme `terminal` uses the default foreground and the 16 ANSI colours. The other themes use fixed colours.
**Reason:** decision 0009. The default then follows the theme of the terminal.

### D21. Screen reader mode is a second front end

**Rule:** the screen reader mode uses the primary screen and writes lines in order. It reads the same state as the full screen UI and offers each action as a command.
**Reason:** a screen reader cannot follow a screen that redraws regions.

### D22. Shell commands are local

**Rule:** a `!` command runs under the shell of the user as a process of `lott`. Its output goes to the agent only as text in the next prompt, and the user can remove it.
**Reason:** ACP has no method for a command of the user.

### D23. The diff review shows what the agent reported

**Rule:** the review builds its file changes from the diffs of completed tool calls. It does not read the files or the version control system.
**Reason:** the data of ACP is the scope of this change.

### D24. Version selection

**Rule:** with the v2 setting, `lott` asks for version 2. If the agent selects version 1, `lott` starts a new agent process and does the v1 handshake.
**Reason:** a v1 agent cannot see the v1 client capabilities in a v2 request, so the same connection would lose them.

## Numbers

| Number | Value | Reason |
| --- | --- | --- |
| Smallest screen | 40 columns and 10 rows | A smaller screen cannot hold the composer, one transcript row and the footer. |
| Live sessions | 8 | Each live session holds its timeline in memory. Nori CLI uses the same limit. |
| Key guard of a dialog | 400 ms | A key that the user typed for the composer must not answer a request. Nori CLI uses 400 ms. |
| Second `Ctrl+C` | 2 s | It is the time that the agent shutdown already uses. |
| Paste chip | More than 5 lines or more than 1000 characters | A paste of that size hides the draft. Codex CLI uses 1000 characters. |
| Prompt history | 1000 entries | It bounds the state file. |
| Tool output in compact detail | 5 lines | Codex CLI uses 5 lines. |
| Diff in compact detail | 40 lines | One screen of a common terminal. |
| Embedded file | 256 KiB | A larger file fills the context of the model. |
| Image | 5 MiB | Common model interfaces refuse a larger image. |
| Shell output in a prompt | 30 000 characters | Claude Code uses the same limit for command output. |
| Registry age | 24 hours | The registry updates its versions each hour. A day limits the network use. |
| Terminal probes | 100 ms in total | The first screen must not wait longer for a terminal that does not answer. |
| Contrast | 4.5 to 1 | It is the WCAG AA value for text. |

## Tests

Each scenario gets one test. The test cites the scenario as [spec-workflow.md](../../../../docs/spec-workflow.md) tells.

| Kind of claim | Test |
| --- | --- |
| A model rule | A state test in `lott-core`: events in, state out. |
| A wire rule | A test in `lott-acp` or in `crates/lott/tests/` with the fake agent: lines in, lines out. |
| A view rule | A snapshot test in `lott-tui`: state in, screen out. |
| A terminal rule | A test in `crates/lott/tests/` with a pseudo-terminal and the fake agent. |
| A file or process rule | A test in `lott-host` with a temporary directory. |

The tests of a capability are in a file with the name of the capability.

## Risks

| Risk | Answer |
| --- | --- |
| v2 changes before it is stable. | v2 is an option. Its adapter is one module and the last code task. |
| The `terminal_output` and steering extensions are not in the protocol text. | The specs give their wire form. An agent that does not use them changes nothing. |
| Unstable ACP parts change. | Each one needs its capability. Each one is in a small number of requirements. |
| The change is large. | `tasks.md` cuts it into code tasks that each end with a working program. |
| A full screen UI loses search and copy of the terminal. | The specs give a viewer with search, copy actions, an editor export and a mouse switch. |
