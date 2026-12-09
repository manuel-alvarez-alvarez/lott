## MODIFIED Requirements

### Requirement: Main screen regions
The main screen SHALL have five regions in one column, from the top: the transcript, the live area, the composer, the footer rule and the footer.
The footer SHALL have one row. The footer rule SHALL have one row. The composer SHALL have one rule row and one or more text rows.
The live area SHALL have zero to 8 rows. The transcript SHALL have all rows that the other regions leave, and one row or more.

#### Scenario: Idle session with an empty draft
- **WHEN** the terminal has 80 columns and 24 rows, the session is idle and the draft is empty
- **THEN** the footer is row 24
- **AND** the footer rule is row 23
- **AND** the composer has rows 21 and 22, with its rule in row 21
- **AND** the live area has no row
- **AND** the transcript has rows 1 to 20

#### Scenario: Narrow terminal
- **WHEN** the terminal has 40 columns and 10 rows
- **THEN** the screen shows the transcript, the composer, the footer rule and the footer
- **AND** no row is wider than 40 columns

### Requirement: Overlays
Each overlay SHALL be a sheet, with the place, the title and the fact of the overlay table.
A sheet above the composer SHALL cover the rows above the composer rule. A full sheet SHALL also cover the composer. The footer rule and the footer SHALL stay visible.
At most one overlay SHALL be open. When an action opens an overlay while a different overlay is open, the open overlay SHALL close first.
A popup SHALL show directly above the composer rule and SHALL cover at most 8 rows of the transcript.

#### Scenario: Second overlay
- **WHEN** the session list is open and the user presses `F3`
- **THEN** the transcript viewer is open
- **AND** the session list is closed

#### Scenario: Footer under an overlay
- **WHEN** the transcript viewer is open
- **THEN** the last row of the screen is the footer

#### Scenario: Overlay table
- **WHEN** the overlay of a row of this table opens on a screen of 80 columns and 24 rows
- **THEN** it shows in the place of its row, with the title and the fact of its row on its title rule

| Overlay | Place | Title | Fact |
| --- | --- | --- | --- |
| Command palette | Above the composer | `Commands` | The count of the list |
| Help | Above the composer | `Keys` | The key of `app.help`, `or` and `?` |
| Session list | Above the composer | The header of the `sessions` capability | The scope of the list |
| Subagent list | Above the composer | `Subagents` | The count of the list |
| Theme picker | Above the composer | `Theme` | The count of the list |
| Agent picker | Above the composer | `Agents` | The count of the list |
| Config list | Above the composer | `Options` | The count of the list |
| Value picker | Above the composer | The name of the option | The count of the list |
| Queue | Above the composer | `Queue` | The count of the list |
| History search | Above the composer | `History` | The count of the list |
| Login view | Above the composer | `Log in to <agent name>` | None |
| Status view | Full | `Status` | None |
| Protocol log | Full | `Protocol log` | The section in view: `Messages` or `Agent error output` |
| Plan view | Full | `Plan` | None |
| Diff review | Full | `Changes that the agent reported` | `<N> files`, or `1 file` |
| Transcript viewer | Full | `Transcript` | `item <n> of <total>` |

## ADDED Requirements

### Requirement: Footer rule
The footer rule SHALL be `─` in each column from column 0 to the last column, with no label.
It SHALL have the role of the composer rule, by the requirement `Border colour` of `composer`.
The footer rule SHALL show also while a dialog or a child view row replaces the composer.

#### Scenario: Footer rule of an idle session
- **WHEN** the terminal has 80 columns and 24 rows and the composer has the keys
- **THEN** row 23 is `─` in each of the 80 columns
- **AND** row 23 has the role `border_focus`

#### Scenario: Footer rule in shell mode
- **WHEN** the composer is in shell mode
- **THEN** the footer rule has the role `shell`

#### Scenario: Footer rule under a dialog
- **WHEN** a permission dialog is open
- **THEN** the row above the footer is the footer rule
