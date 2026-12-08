## Why

The user selected two looks from sketches on 2026-12-08:

- The Block look of a user message. The message is one plane across the transcript, with a half-height row of the plane above and below it.
- The Indent look of an opened run. The hairline goes. A tool row starts in column 4, and a body starts 2 columns deeper, between two empty rows.

Today the plane of a user message covers only its text, so a message of short rows looks ragged. The hairline of an opened run takes 2 columns and adds a line that the indent already shows.
[design.md](design.md) gives the terms, the sketches and the reasons.

## What Changes

The change has two parts. Each requirement belongs to one part.

### Part: Block look

- A user message shows on one plane of the role `user_background`, from column 1 to the column before the last.
- A half row `▄` is above the first row of the message, and a half row `▀` is below its last row. The half rows take the place of the empty rows between the message and its neighbours.
- The icon, the text, the attachments and the time are on the plane.
- With no colour, the message has no plane, its half rows are empty rows, and its text is bold. In ASCII, the half rows are empty rows.
- The sticky prompt is one row on the plane, with no half row.
- The sending row and the queue rows of the live area are on the plane, with no half row.

| Capability | Requirement | Delta |
| --- | --- | --- |
| `transcript` | Look of a user message | Modified |
| `transcript` | Half rows of a user message | Added |
| `transcript` | Attachments in a user message | Modified |
| `transcript` | Time of a user message | Modified |
| `transcript` | Plane of the sticky prompt | Added |
| `transcript` | Space between items | Modified |
| `prompt-turn` | Queue rows | Modified |
| `prompt-turn` | Prompt that waits for the agent | Modified |
| `prompt-turn` | Plane of the prompt rows of the live area | Added |

### Part: Indent look

- An opened run has no hairline. A tool row has its kind icon in column 4 and its title from column 6.
- A body is the rows under a tool row or under a folded run row. It starts in column 6.
- Tool rows without a body touch. A body has one empty row above it and one below it.
- The ASCII form of the hairline goes from the shared ASCII table.

| Capability | Requirement | Delta |
| --- | --- | --- |
| `tool-calls` | Opened run | Modified |
| `tool-calls` | Body of a tool call | Added |
| `tool-calls` | Compact detail | Modified |
| `accessibility` | ASCII symbols | Modified |

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `transcript`: the Block look of a user message, the sticky prompt and the space between items.
- `prompt-turn`: the plane of the sending row and of the queue rows.
- `tool-calls`: the opened run without the hairline, and the body of a tool call.
- `accessibility`: the ASCII table loses the hairline.

## Impact

- Code: the drawing of the user message, of the sticky prompt and of the live area rows in `lott-tui`. The drawing of an opened run and of a body in `lott-tui`.
- Tests: each modified requirement keeps the names of its scenarios, so each citation stays valid. The tests of `Look of a user message`, `Space between items`, `Opened run` and `Compact detail` change their expected rows.
- Tasks: the task "Show the user message as a block" implements the part "Block look". The task "Show an opened run without the hairline, and archive the change" implements the part "Indent look" and archives the change.
- Docs: `docs/visual-identity.md` describes the hairline and the old plane. A later task repairs it.
- Out of scope: the status row, the order of the live area, the words of a folded run row, and the value of each colour role in each theme.
