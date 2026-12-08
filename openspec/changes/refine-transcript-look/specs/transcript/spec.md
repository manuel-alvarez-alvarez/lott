## MODIFIED Requirements

### Requirement: Look of a user message
A user message SHALL show as a block: a plane of the role `user_background` under each of its rows, from column 1 to the column before the last.
Column 0 holds only a bar, so it SHALL stay off the plane.
The user icon SHALL be in column 1 of the first row. The text SHALL show from column 4, as plain text. `lott` MUST NOT read it as Markdown.
The icon and the text SHALL have the role `user`. At the colour depth `none`, the text SHALL be bold.

#### Scenario: Markdown marks in a prompt
- **WHEN** the user sends the prompt `use **bold** and # here`
- **THEN** the transcript shows the user icon and `use **bold** and # here`

#### Scenario: Prompt with two lines
- **WHEN** the user sends a prompt with the lines `first` and `second`
- **THEN** the transcript shows `first` and under it `second`, which starts in column 4

#### Scenario: Plane as wide as the text
- **WHEN** the screen has 80 columns and the user sends the prompt `hi`
- **THEN** columns 1 to 78 of the row have the role `user_background`
- **AND** column 0 and column 79 of the row do not have it

#### Scenario: Plane under each row of a wrapped message
- **WHEN** the screen has 52 columns and the user sends a prompt that wraps to two rows, the second of them 24 characters long
- **THEN** columns 1 to 50 of each of the two rows have the role `user_background`

#### Scenario: Block at the smallest screen
- **WHEN** the terminal has 40 columns and 10 rows and the user sends the prompt `fix`
- **THEN** the row of the message has the user icon in column 1 and `fix` from column 4
- **AND** columns 1 to 38 of the row have the role `user_background`

#### Scenario: Block at 16 colours
- **WHEN** `ui.theme` is `terminal`, `ui.colors` is `16`, the background is `dark` and the user sends the prompt `hi`
- **THEN** the cells of the row of the message have the ANSI colour bright black as their background
- **AND** the terminal receives no sequence that starts with `CSI 38 ; 2`, `CSI 48 ; 2`, `CSI 38 ; 5` or `CSI 48 ; 5`

#### Scenario: Block with no colour
- **WHEN** `ui.colors` is `none` and the user sends the prompt `hi`
- **THEN** the terminal receives no SGR parameter from 40 to 49 and none from 100 to 107
- **AND** `hi` has the style bold

### Requirement: Attachments in a user message
In a user message, a `resource_link` block with a `file` URI SHALL show as the chip `@<path>`.
A `resource` block with a `file` URI SHALL show in the same way.
The path SHALL be relative to the session directory when the file is inside it.
An `image` block SHALL show as the chip `[Image #N]`. N counts the images of that message from 1.
Each other block that is not text SHALL show as in an agent message.
Each chip and each other block SHALL show from column 4, on the plane of the message.

#### Scenario: File and image
- **WHEN** the session directory is `/work` and the user sends a prompt with the text `see`, the file `/work/src/main.rs` and one image
- **THEN** the user message shows `see`, `@src/main.rs` and `[Image #1]`

#### Scenario: File outside the session directory
- **WHEN** the session directory is `/work` and a user message has a `resource_link` block with the URI `file:///etc/hosts`
- **THEN** the user message shows `@/etc/hosts`

#### Scenario: Attachments on the plane
- **WHEN** the screen has 80 columns and the user sends a prompt with the text `see` and the file `/work/src/main.rs`, in the session directory `/work`
- **THEN** each row of the message that shows `see` or `@src/main.rs` has the role `user_background` in columns 1 to 78

### Requirement: Time of a user message
The first row of a user message SHALL show the local time of its send as `HH:MM` at the right edge, with the role `text_dim`, on the plane of the message.
The time SHALL show only when the screen has 60 columns or more (reason: on a smaller screen each column goes to the text).
A user message from a replay SHALL show no time.

#### Scenario: Time on a wide screen
- **WHEN** the screen has 80 columns and the user sends `fix the failing parser test` at 14:02 local time
- **THEN** the first row of the message ends with `14:02`

#### Scenario: No time on a narrow screen
- **WHEN** the screen has 40 columns and the user sends `fix` at 14:02 local time
- **THEN** the row of the message does not show `14:02`

#### Scenario: Replayed user message
- **WHEN** a replay of `session/load` has a user message
- **THEN** the row of the message shows no time

#### Scenario: Time on the plane
- **WHEN** the screen has 80 columns and the user sends `fix` at 14:02 local time
- **THEN** columns 74 to 78 of the first row show `14:02` and have the role `user_background`

### Requirement: Space between items
One empty row SHALL be between two items that follow each other.
A half row of a user message SHALL take the place of that empty row, also after a body of `tool-calls`.
No empty row SHALL be between two notes. A run of tool calls SHALL count as one item.
The rule `Body of a tool call` of `tool-calls` SHALL give the rows inside a run.

#### Scenario: Message, two tool calls, message
- **WHEN** the timeline has an agent message, two tool calls and an agent message
- **THEN** one empty row is between the first message and the run row of the two tool calls
- **AND** the two tool calls show as one run row
- **AND** one empty row is between the run row and the last message

#### Scenario: User message between two agent messages
- **WHEN** the timeline has the agent message `a`, the user message `b` and the agent message `c`
- **THEN** the row under `a` is the half row `▄`, and the row under it shows `b`
- **AND** the row under `b` is the half row `▀`, and the row under it shows `c`

#### Scenario: User message after a body
- **WHEN** the detail is compact, a run has a failed tool call with the text content `Permission denied: rm`, and the user message `retry` follows the run
- **THEN** the row under `Permission denied: rm` is the half row `▄`, and the row under it shows `retry`

## ADDED Requirements

### Requirement: Half rows of a user message
The row above the first row of a user message SHALL be a half row of `▄`. The row below its last row SHALL be a half row of `▀`.
A half row SHALL cover columns 1 to the column before the last. Its glyphs SHALL have the colour of `user_background` as their foreground, on the canvas.
With `ui.ascii` true, or at the colour depth `none`, each half row SHALL be an empty row (reason: the rows of the transcript stay the same in each mode).

#### Scenario: Block at 60 columns
- **WHEN** the screen has 60 columns, the icon form is `unicode`, and the user sends `refactor the parser so that it reports the column of each error` at 14:02
- **THEN** the transcript shows these rows, with the plane under columns 1 to 58 of the two text rows

```text
 ▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄
 »  refactor the parser so that it reports the        14:02
    column of each error
 ▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀
```

#### Scenario: Half rows at the smallest screen
- **WHEN** the terminal has 40 columns and 10 rows and the user sends `fix`
- **THEN** the row above the message has `▄` in columns 1 to 38, and the row below it has `▀` in columns 1 to 38
- **AND** column 0 and column 39 of the two rows are empty

#### Scenario: Half rows at 16 colours
- **WHEN** `ui.theme` is `terminal`, `ui.colors` is `16`, the background is `dark` and the user sends `hi`
- **THEN** the glyphs of the two half rows have the ANSI colour bright black as their foreground
- **AND** the terminal receives no sequence that starts with `CSI 38 ; 2`, `CSI 48 ; 2`, `CSI 38 ; 5` or `CSI 48 ; 5`

#### Scenario: Half rows with no colour
- **WHEN** `ui.colors` is `none` and the timeline has the agent message `a`, the user message `b` and the agent message `c`
- **THEN** one empty row is between `a` and `b`, and one empty row is between `b` and `c`
- **AND** the screen shows no `▄` and no `▀`

#### Scenario: Half rows in ASCII
- **WHEN** `ui.ascii` is true and the timeline has the agent message `a`, the user message `b` and the agent message `c`
- **THEN** one empty row is between `a` and `b`, and one empty row is between `b` and `c`
- **AND** the row of `b` has the role `user_background` in columns 1 to the column before the last

#### Scenario: Block in the screen reader mode
- **WHEN** the screen reader mode runs and the agent replays the user message `fix it`
- **THEN** the terminal shows `You:` and `fix it`
- **AND** the terminal receives no `▄` and no `▀`

### Requirement: Plane of the sticky prompt
The row of the sticky prompt SHALL be on the plane of a user message, from column 1 to the column before the last.
It SHALL have no half row and no time (reason: a half row would hide one more row of content).

#### Scenario: Sticky row on the plane
- **WHEN** the screen has 80 columns, the user sent `explain the port race` at 14:02, and the answer of the agent fills more than the transcript
- **THEN** columns 1 to 78 of the first transcript row have the role `user_background`
- **AND** the second transcript row has no `▄` and no `▀`
- **AND** the first transcript row does not show `14:02`

#### Scenario: Sticky row at the smallest screen
- **WHEN** the terminal has 40 columns and 10 rows, the transcript has 3 rows or more, and the user sent `explain the port race in the server` with an answer that fills more than the transcript
- **THEN** the first transcript row shows the user icon in column 1 and the start of the prompt, which ends with `…` before column 39
- **AND** columns 1 to 38 of the row have the role `user_background`
