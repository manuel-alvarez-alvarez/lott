## Why

In the planning of the goal "UI/UX revamp" on 2026-12-08, the user agreed a new look for the tool calls, the transcript items and the chrome.
The user compared the look with other coding agents, saw mockups, and answered the open points of this change on the same day.
Today all tool calls between two messages fold into one run row in words. The user wants each tool call in view, with its output, and only the reads, searches and fetches in one row.
Record [0014](../../../../docs/decisions/0014-shape-of-the-tui-with-tool-rows.md) replaces record 0011 and gives the reasons.

## What Changes

The change has three parts. Each part is one code task in [tasks.md](tasks.md). Each requirement belongs to one part.

### Part: tool rows

- Reads, searches and fetches that follow each other make one `Explored` row, such as `Explored 2 files, 1 search`. It reads `Exploring <name>` while a call is open.
- Each other tool call has its own tool row: the kind icon in column 1, the title and the facts from column 4, and the status and the duration at the right edge. No run row remains.
- The last 5 rows of text content and terminal output show live and stay. A failed call shows up to 20 rows, by the new setting `transcript.failed_output_lines`. The value 0 of `transcript.tool_output_lines` shows output only while a call runs and after a failure. That setting applies to the calls of the agent only. The new setting `shell.output_lines`, default 5, sets the output rows of a `!` command.
- An edit row shows its diff by default, cut with `… +N lines · F4 review`. The path row goes when the title names the file. For a new file the row then shows the fact `new file` after the counts, such as `Write src/lexer.rs · +3 −0 · new file`. A path row that shows keeps its mark `(new file)`.
- A body under a tool row starts in column 6, two columns right of the title. A child row of an opened `Explored` row has its icon in column 4 and its title in column 6.
- A `think` call is a thought. A `switch_mode` call shows `Plan → Code`. The input shows as `key: value` rows. The permission answer is a fact of the row, such as `allowed once`.
- The Subagent item is a tool-shaped row with an act row while it runs, the count of its tool calls after it ends, and a duration.

| Capability | Requirement | Delta |
| --- | --- | --- |
| `tool-calls` | Explored row | Added |
| `tool-calls` | Words of an Explored row | Added |
| `tool-calls` | Status of an Explored row | Added |
| `tool-calls` | Output of an Explored row | Added |
| `tool-calls` | Opened Explored row | Added |
| `tool-calls` | Updates of an Explored row | Added |
| `tool-calls` | Tool row that waits for the user | Added |
| `tool-calls` | Tool rows in the viewer | Added |
| `tool-calls` | Name of a tool call | Added |
| `tool-calls` | Body of a tool row | Added |
| `tool-calls` | Body in compact detail | Added |
| `tool-calls` | Output of a tool call | Added |
| `tool-calls` | Output of a failed tool call | Added |
| `tool-calls` | Think tool call | Added |
| `tool-calls` | Mode switch tool call | Added |
| `tool-calls` | Permission fact | Added |
| `tool-calls` | New file fact | Added |
| `tool-calls` | Row of a tool call | Modified |
| `tool-calls` | Title | Modified |
| `tool-calls` | Kinds | Modified |
| `tool-calls` | Diff in compact detail | Modified |
| `tool-calls` | Full detail | Modified |
| `tool-calls` | Raw input and raw output | Modified |
| `tool-calls` | Content blocks of a tool call | Modified |
| `tool-calls` | Header of a diff | Modified |
| `tool-calls` | Session content | Modified |
| `tool-calls` | Permission outcome | Modified |
| `shell-commands` | Output of a command | Modified |
| `permissions` | Permission request | Modified |
| `permissions` | Diff only in the band | Modified |
| `permissions` | Full view | Modified |
| `subagents` | Act row of a subagent | Added |
| `subagents` | Duration of a subagent | Added |
| `subagents` | Subagent item | Modified |
| `subagents` | Child session that stops | Modified |
| `prompt-turn` | Act of a turn | Added |
| `prompt-turn` | Spinner | Modified |
| `transcript` | Space between items | Modified |
| `transcript` | Jumps in the viewer | Modified |
| `transcript` | Gutter of each item | Modified |
| `app-shell` | Transcript under a band | Modified |
| `app-shell` | Facts at the right edge | Modified |
| `app-shell` | Content of the first screen | Modified |
| `accessibility` | Colour is never the only signal | Modified |
| `accessibility` | Wording of the screen reader mode | Modified |
| `configuration` | Settings | Modified |
| `tool-calls` | Compact detail | Removed |
| `tool-calls` | Failed tool call in compact detail | Removed |
| `tool-calls` | Running terminal in compact detail | Removed |
| `tool-calls` | Groups of tool calls | Removed |
| `tool-calls` | Tool calls that are not in a group | Removed |
| `tool-calls` | Updates of a group | Removed |
| `tool-calls` | Group in the viewer | Removed |
| `tool-calls` | Words of a run row | Removed |
| `tool-calls` | Name in a run phrase | Removed |
| `tool-calls` | Status of a run | Removed |
| `tool-calls` | Run that waits for the user | Removed |
| `tool-calls` | Opened run | Removed |
| `tool-calls` | Run row on a narrow screen | Removed |
| `tool-calls` | Body of a tool call | Removed |

### Part: transcript items

- The plane and the half rows of a user message cover column 0 to the last column. So do the sticky prompt and the prompt rows of the live area.
- Thoughts fold by default: `Thinking 3s · <newest line>` and then `Thought 8s · <first line>`.
- A Question note `Answered · <question>` follows each answered question.
- Each turn end writes one row, such as `Done in 1m 02s · 12.3k in · 950 out` or `Interrupted · 8s`.
- An error of a request that is not a prompt also writes an error note in its session.
- `lott` keeps image data and audio data, shows labels such as `▣ Image · image/png · 2.0 KiB`, and opens an item with the system viewer by `Shift+O`. A resource link shows `↗ <title> · <size>`.

| Capability | Requirement | Delta |
| --- | --- | --- |
| `transcript` | Look of a user message | Modified |
| `transcript` | Half rows of a user message | Modified |
| `transcript` | Time of a user message | Modified |
| `transcript` | Attachments in a user message | Modified |
| `transcript` | Plane of the sticky prompt | Modified |
| `transcript` | Thought modes | Added |
| `transcript` | Duration of a thought | Added |
| `transcript` | Folded thoughts | Modified |
| `transcript` | Blocks that are not text | Modified |
| `transcript` | Blocks of one message | Modified |
| `transcript` | Media data | Added |
| `transcript` | Open a media item | Added |
| `transcript` | Viewer actions with no target | Modified |
| `transcript` | Note of a request error | Added |
| `prompt-turn` | Note at the turn end | Modified |
| `prompt-turn` | Time and tokens of the turn end row | Added |
| `prompt-turn` | Refusal in v1 | Modified |
| `prompt-turn` | Prompt that the agent did not take | Modified |
| `prompt-turn` | Plane of the prompt rows of the live area | Modified |
| `elicitation` | Note after a question | Added |
| `app-shell` | Gutter and text column | Modified |
| `keymap` | Default keys of the viewer | Modified |
| `configuration` | State and cache directories | Modified |
| `transcript` | Shown and hidden thoughts | Removed |
| `prompt-turn` | Turn summary | Removed |

### Part: chrome

- The status row shows the act and the turn time, such as `Running cargo test · 48s`.
- The viewer has the title rule `Transcript` with `item <n> of <total>`, and the gutter. Its code-block list is a sheet. The hints of the viewer and of each dialog start in column 1.
- A session that `lott` opened before has a second row in the session list: `<first prompt> · 14 messages`.
- The fixed themes have a plane for the band of a request and for a shown thought. The theme `terminal` has no plane for code and diffs.
- No fade and no shimmer remain. A v2 skill shows in the `/` list. Content for the assistant only does not show. A note counts the messages that `lott` ignored. A low priority has the mark `↓`.
- The icon table has the icons of the new rows. The run icon goes.

| Capability | Requirement | Delta |
| --- | --- | --- |
| `prompt-turn` | Status row | Modified |
| `prompt-turn` | Interrupt of a turn | Modified |
| `app-shell` | Look of the live area | Modified |
| `app-shell` | Column of the dialog hints | Added |
| `app-shell` | Overlays | Modified |
| `transcript` | Transcript viewer | Modified |
| `transcript` | Viewer keeps its position | Modified |
| `transcript` | Copy a code block | Modified |
| `transcript` | Hints of the viewer | Modified |
| `transcript` | Audience of content | Added |
| `sessions` | Row of the session list | Modified |
| `sessions` | Local session index | Modified |
| `sessions` | Format of the local index | Modified |
| `sessions` | Second row of the session list | Added |
| `themes` | Planes of the fixed themes | Added |
| `themes` | No plane for code and diffs in the terminal theme | Added |
| `themes` | Colour roles | Modified |
| `themes` | Fixed themes | Modified |
| `themes` | New roles in the fixed themes | Modified |
| `accessibility` | No animation | Modified |
| `commands` | Slash list | Modified |
| `acp-v2` | Agent commands of version 2 | Modified |
| `plans` | Entry priority | Modified |
| `diagnostics` | Note of ignored messages | Added |
| `diagnostics` | Log is not in the transcript | Modified |
| `icons` | Icon set | Modified |
| `app-shell` | Fade in | Removed |

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `tool-calls`: the Explored row, the tool rows, the output caps, the diff, the kinds, the input and the permission fact.
- `transcript`: the user message, the thoughts, the media, the resource link, the audience, the request error note, the viewer and the space between items.
- `prompt-turn`: the act, the status row, the interrupt, the turn end row and the plane of the prompt rows.
- `subagents`: the Subagent row, its act row, its duration and its stop.
- `shell-commands`: the setting `shell.output_lines` for the output of a `!` command.
- `permissions`: the tool row that waits, the diff after the answer, and the input rows of the full view. The band does not change.
- `elicitation`: the Question note.
- `app-shell`: the last column, the welcome text, the live area words, the dialog hints, the viewer overlay, and the removal of the fade-in.
- `sessions`: the second row and the new keys of the local index.
- `themes`: the planes of the fixed themes and the roles of the tool rows.
- `icons`: the icons of the new rows.
- `commands` and `acp-v2`: the skills in the slash list.
- `plans`: the low priority mark.
- `diagnostics`: the note of ignored messages, the one note that an ignored message makes in a timeline.
- `configuration`: the settings and the media directory.
- `accessibility`: no shimmer and no fade, and the words of the screen reader mode.
- `keymap`: the key of `view.open_media`.

## Impact

- Code: the tool rows in `crates/lott-core/src/transcript/tool.rs`, the blocks in `blocks.rs`, the diff in `diff.rs`, and the drawing in `crates/lott-tui/src/`.
- Tests: each modified requirement keeps the names of its scenarios. The tests of the removed requirements move to the requirements that each migration names.
- Docs: this change adds record 0014 and repairs `docs/visual-identity.md` and `docs/index.md`.
- Out of scope: the look of the agent message, the plan position, notices, compaction, session messages, the composer and the footer items. MCP servers, providers, the session archive, cursors and the client methods `fs/*` and `terminal/*` are also out of scope.
- The spec task `add-protocol-parts` must not modify a requirement that this change modifies.
