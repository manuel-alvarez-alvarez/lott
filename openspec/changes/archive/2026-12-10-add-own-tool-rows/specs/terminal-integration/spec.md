## MODIFIED Requirements

### Requirement: Mouse click
With `ui.mouse = "on"`, a click of the left button SHALL have the effect of the click table.
A click on a different place and a click of a different button SHALL have no effect.
The key guard of a dialog SHALL also apply to a click.

#### Scenario: Click table
- **WHEN** the user clicks a target of this table with the left button
- **THEN** `lott` does the effect of the row

| Target | Effect |
| --- | --- |
| An option of a dialog | Select the option and answer with it. |
| A row of a list | Select the row and accept it. |
| A tool row, a run row, a child row or a thought row of the transcript | Open the item, or fold it when it is open. |
| A cell of the composer | Move the caret to that cell, or to the end of its line. |
| The mark `↓ N new` of the transcript | Scroll to the end and follow. |

#### Scenario: Click during the key guard
- **WHEN** a permission dialog opened 100 ms before and the user clicks its first option
- **THEN** `lott` sends no answer to the agent

#### Scenario: Click on plain text
- **WHEN** the user clicks an agent message of the transcript
- **THEN** nothing changes

#### Scenario: Click on a run row
- **WHEN** `ui.mouse` is `on` and the user clicks a folded run row two times, with a second between the clicks
- **THEN** the run row is opened after the first click and folded after the second

#### Scenario: Click on a tool row
- **WHEN** `ui.mouse` is `on`, the detail is compact, and the user clicks the tool row of a completed `execute` call with the output lines `l1` to `l3` two times, with a second between the clicks
- **THEN** `l1` to `l3` show under the tool row after the first click
- **AND** no output line shows after the second click
