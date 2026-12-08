## MODIFIED Requirements

### Requirement: Queue rows
The live area SHALL show the queue of the visible session in its last rows: one queue row for each of the first 3 queued prompts, oldest first.
A row SHALL be the first line of the prompt text that is not blank, from column 4, with the fact `queued`.
The fact of the last queued prompt SHALL be `queued · <key> edit`, with the key of `queue.pull_last`.
A prompt with no text SHALL show `(no text)`. With more than 3 queued prompts, one more row SHALL show `+<N> more`.

#### Scenario: Two queued prompts
- **WHEN** the configuration changes no key and the queue has the prompts `a` and `b`, in this order
- **THEN** the live area shows `a` with the fact `queued`, and then `b` with the fact `queued · Alt+Up edit`

#### Scenario: Five queued prompts
- **WHEN** the queue has five prompts
- **THEN** the live area shows three rows with the fact `queued` and then `+2 more`

#### Scenario: Prompt with many lines
- **WHEN** the queue has one prompt with a blank first line, the second line `fix the bug` and a third line
- **THEN** the live area shows the row `fix the bug`

#### Scenario: Prompt with only an image
- **WHEN** the queue has one prompt with one image and no text
- **THEN** the live area shows the row `(no text)`

### Requirement: Prompt that waits for the agent
A prompt that `lott` sent into a busy turn SHALL show as one row of the live area.
This sending row SHALL be the first line of the prompt from column 4, with the fact `sending`. It SHALL be above the queue rows.
When the agent takes the prompt, the row SHALL go. The user message SHALL join the timeline at its end, or where `acp-v2` joins it.
When the agent refuses the prompt, it SHALL go to the front of the queue, with the footer message `The agent did not take the message`.

#### Scenario: Agent takes a steered prompt
- **WHEN** `lott` sent `_session/steering` with the text `use the other file` and the agent answers with the outcome `injected`
- **THEN** the last item of the timeline is the user message `use the other file`
- **AND** the live area shows no sending row

#### Scenario: Agent has not answered
- **WHEN** `lott` sent `_session/steering` with the text `use the other file` and the agent has not answered
- **THEN** the live area shows the sending row `use the other file`
- **AND** the timeline has no user message `use the other file`

#### Scenario: Agent refuses the prompt
- **WHEN** the agent answers `_session/steering` with the error code -32603
- **THEN** the live area shows the queue row `use the other file`
- **AND** the footer shows `The agent did not take the message`

#### Scenario: Agent of v2 takes the prompt
- **WHEN** a v2 agent answers the `session/prompt` that `lott` sent into a busy turn with the `messageId` `m7`
- **THEN** the last item of the timeline is the user message of that prompt

## ADDED Requirements

### Requirement: Plane of the prompt rows of the live area
The sending row, each queue row and the row `+<N> more` SHALL be on the plane of a user message: the role `user_background` from column 1 to the column before the last.
These rows SHALL have no half row (reason: the live area has at most 8 rows, and a half row would take one of them).
At the colour depth `none` these rows SHALL show no plane.

#### Scenario: Queue rows on the plane
- **WHEN** the screen has 80 columns and the queue has the prompts `a` and `b`
- **THEN** columns 1 to 78 of the two queue rows have the role `user_background`
- **AND** the live area shows no `▄` and no `▀`

#### Scenario: Sending row on the plane
- **WHEN** the screen has 80 columns and the live area shows the sending row `use the other file`
- **THEN** columns 1 to 78 of the sending row have the role `user_background`

#### Scenario: Queue rows at the smallest screen
- **WHEN** the terminal has 40 columns and 10 rows, the configuration changes no key, the session is busy, and the queue has the prompt `run the tests`
- **THEN** the queue row has the user icon in column 1, `run the tests` in columns 4 to 16, and `queued · Alt+Up edit` in columns 19 to 38
- **AND** columns 1 to 38 of the row have the role `user_background`

#### Scenario: Queue rows at 16 colours
- **WHEN** `ui.theme` is `terminal`, `ui.colors` is `16`, the background is `light` and the queue has the prompt `a`
- **THEN** the cells of the queue row have the ANSI colour white as their background
- **AND** the terminal receives no sequence that starts with `CSI 38 ; 2`, `CSI 48 ; 2`, `CSI 38 ; 5` or `CSI 48 ; 5`

#### Scenario: Queue rows with no colour
- **WHEN** `ui.colors` is `none` and the queue has the prompt `a`
- **THEN** the live area shows `a` with the fact `queued`
- **AND** the terminal receives no SGR parameter from 40 to 49 and none from 100 to 107

#### Scenario: Queue in the screen reader mode
- **WHEN** a turn runs in the screen reader mode and the user sends `then run it`
- **THEN** the terminal shows `Queued. 1 in the queue.`
- **AND** the terminal receives no `▄` and no `▀`
