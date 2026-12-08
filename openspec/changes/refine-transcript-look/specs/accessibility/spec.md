## MODIFIED Requirements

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
