## MODIFIED Requirements

### Requirement: No animation
With `ui.animations = false`, `lott` MUST NOT draw a moving spinner, a shimmer or a fade.
A busy state SHALL then show a still mark: the `in progress` icon of the `icons` capability.
A cell SHALL then change only for these causes: a message of the agent, an input of the user, a new second of an elapsed time.
The end of a footer message SHALL be the one other cause.

#### Scenario: Busy turn without motion
- **WHEN** `ui.animations` is false, a turn runs, and the agent sends nothing for 3 seconds
- **THEN** the only cells that change in these 3 seconds are the cells of the elapsed time

#### Scenario: Busy turn with motion
- **WHEN** `ui.animations` is true, a turn runs, and the agent sends nothing for 3 seconds
- **THEN** the cell of the spinner changes

### Requirement: ASCII symbols
With `ui.ascii = true`, each symbol that `lott` draws SHALL have its ASCII form. Each capability gives the ASCII form of its symbols.
Each character that `lott` adds to the screen SHALL then be from U+0020 to U+007E.
Agent text and the text of the user SHALL stay as they are.

#### Scenario: Shared ASCII forms
- **WHEN** `ui.ascii` is true and `lott` draws a symbol of this table
- **THEN** the screen shows the ASCII form of the row

| Symbol | ASCII form |
| --- | --- |
| The corners of a border | `+` |
| The horizontal line of a border | `-` |
| The vertical line of a border | `\|` |
| The line `─` of a rule | `-` |
| The bar `▌` of a selection or of a band | `\|` |
| The hairline `│` of an opened run | `\|` |
| The minus `−` of the diff counts | `-` |
| The focus mark `❯` | `>` |
| The ellipsis `…` | `...` |
| The separator `·` | `-` |
| The dash `—` | `-` |

#### Scenario: Screen with only ASCII
- **WHEN** `ui.ascii` is true, the user sends `hi`, and the agent answers `ok` with one tool call
- **THEN** each character of the screen is from U+0020 to U+007E

#### Scenario: Agent text stays
- **WHEN** `ui.ascii` is true and the agent sends the message `naïve → done`
- **THEN** the transcript shows `naïve → done`

#### Scenario: Permission band in ASCII
- **WHEN** `ui.ascii` is true and a permission request with a diff opens
- **THEN** each row of the band starts with `|` and the title row has `!` in column 1
- **AND** the composer rule is a row of `-`

### Requirement: Colour is never the only signal
Each state that a colour shows SHALL also have a mark, a word or a text style.
Each state of the signal table SHALL have the signal of its row. This SHALL apply at each value of `ui.colors` and in each theme.

#### Scenario: Signal table
- **WHEN** `ui.colors` is `none` and the screen shows a state of this table
- **THEN** the screen shows the signal of the row

| State | Signal without colour |
| --- | --- |
| The status of a tool call or of a run | The status icon of the `icons` capability |
| A run that waits for the user | `waits for you` and the bar in column 0 |
| A request of the agent | The bar of the band and the icon of the request |
| The mark of a session | The session mark of the `sessions` table: `!`, `●`, `?`, `✗`, `•` or `○` |
| The state of a child session | The mark of the child state table of `subagents` |
| The status of a plan entry | The entry mark of the `plans` entry table: `□`, `▸`, `✓` or `⊘`, and the line through a cancelled entry |
| An added line of a diff | `+` in the sign column of the line |
| A removed line of a diff | `-` in the sign column of the line |
| The kind of a note | The mark of the kind in column 1: `·` information, `!` warning, `✗` error |
| The severity of a notice | The mark of the note kind of that severity in column 1 |
| The selected option of a permission band | The style reverse |
| The selected row of a list | `▌` in column 0 |
| The field of a form that has the focus | `❯` before the label |
| The button of a form that has the focus | The styles bold and underline |
| A required field of a form | ` *` after the label |
| A field of a form with a fault | The fault text under the field |
| A context use at the warning level | `!` after the number of the context item of the footer |
| A mode that is not the default mode | The name of the mode in the footer |
| The composer has the keys | The terminal cursor in the composer row |
| A link | The style underline |
| A search match | The style reverse |

#### Scenario: Failed tool call without colour
- **WHEN** `ui.colors` is `none`, one tool call completed and one tool call failed
- **THEN** the two tool rows have different status icons

#### Scenario: Selected row without colour
- **WHEN** `ui.colors` is `none` and a list is open with the second row selected
- **THEN** the second row has `▌` in column 0
- **AND** no other row has `▌` in column 0

### Requirement: Use at the smallest screen
Each action SHALL be reachable on a screen of 40 columns and 10 rows (reason: a terminal of 80 by 24 at a zoom of 200 % has 40 by 12).
At that size, each overlay and each dialog SHALL use each row above the footer. The footer SHALL show the hints of the view.
A text that is wider than the screen SHALL wrap or end with `…` (ASCII `...`). `lott` MUST NOT need a horizontal scroll.

#### Scenario: Palette at the smallest screen
- **WHEN** the terminal has 40 columns and 10 rows and the user opens the command palette
- **THEN** the palette covers each row above the footer
- **AND** the user reaches each row with `Down` and runs it with `Enter`

#### Scenario: Permission dialog at the smallest screen
- **WHEN** the terminal has 40 columns and 10 rows and a permission request with 4 options and a diff of 50 lines opens
- **THEN** the band covers each row above the footer
- **AND** the user reaches each option with `Down`
- **AND** the key `2` answers with the second option after the key guard

## ADDED Requirements

### Requirement: Wording of the screen reader mode
The screen reader mode SHALL keep its own texts: its labels, its status lines, its menus and its prompts.
It MUST NOT print a text that only the look of the full screen UI has: the welcome text and the hint row of the first screen, the words of a run row, the lead line of a band, a hint of the footer and the text of the composer row.
It SHALL print each tool call as its own line, and no run row.

#### Scenario: Start in the screen reader mode
- **WHEN** the user runs `lott --screen-reader -- fake-agent` and the agent `Fake Agent` answers `initialize`
- **THEN** the terminal shows a line with `Connected` and `Fake Agent`
- **AND** the terminal shows no line with `Write a request.`

#### Scenario: Run in the screen reader mode
- **WHEN** the agent sends two completed tool calls `Read a.rs` and `Read b.rs` in the screen reader mode
- **THEN** the terminal shows `Tool: Read a.rs — completed` and `Tool: Read b.rs — completed`
- **AND** the terminal shows no line with `explored`
