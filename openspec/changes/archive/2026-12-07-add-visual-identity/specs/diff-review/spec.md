## MODIFIED Requirements

### Requirement: Review header
The title rule of the review sheet SHALL show the title `Changes that the agent reported` and, as its fact, the number of rows of the file list.
The number SHALL show as `<N> files`, or as `1 file` for one row.
The second row SHALL show the dim help text `lott does not read your files`, from column 4.

#### Scenario: Header for three files
- **WHEN** the review has three rows in its file list
- **THEN** the first row of the overlay shows `Changes that the agent reported` and `3 files`
- **AND** the second row shows `lott does not read your files`

#### Scenario: Header for one file
- **WHEN** the review has one row in its file list
- **THEN** the first row of the overlay shows `1 file`

### Requirement: Size of the file list
The file list SHALL take at most one third of the rows of the overlay, and at least one row.
A longer list SHALL scroll and SHALL keep the selected row in view.
The selected row SHALL be a selected row of the `app-shell` capability: the bar `▌` (ASCII `|`) in column 0, and the roles `selection_background` and `selection_text`.

#### Scenario: Many files
- **WHEN** the overlay has 30 rows and the review has 25 files
- **THEN** the file list shows 10 rows
- **AND** the row of the selected file is one of them

#### Scenario: Selected file
- **WHEN** the file list has two rows and the second row is selected
- **THEN** the second row has `▌` in column 0
- **AND** the first row has no bar

### Requirement: Diff of the selected file
Below the file list, the review SHALL show the diff of the selected file.
The diff SHALL have the look of a diff of the `tool-calls` capability: unified, 3 context lines, colours, word marks, and the old and the new number of each line.
A removed line SHALL show its number in the base text. An added line SHALL show its number in the current text. A context line SHALL show the two numbers.

#### Scenario: Line numbers of the two sides
- **WHEN** the base text has the lines `a`, `b`, `c` and the current text has the lines `a`, `x`, `c`
- **THEN** the diff shows the removed line `b` with the old number 2
- **AND** the diff shows the added line `x` with the new number 2 and the context line `c` with the numbers 3 and 3

### Requirement: Line cursor
The diff SHALL have a line cursor: the bar `▌` (ASCII `|`) in column 0 of one line, with the role `accent`.
The cursor SHALL go only to added, removed and context lines. It SHALL skip hunk headers and patch header lines.
`review.down` and `review.up` SHALL move the cursor by one line. `review.half_down` and `review.half_up` SHALL move the view and the cursor by half of the diff rows.
The view SHALL scroll to keep the cursor in view. At the first and the last line, the cursor SHALL stop.

#### Scenario: Move down over a hunk header
- **WHEN** the cursor is on the last line of the first hunk and the user presses `j`
- **THEN** the cursor is on the first line of the second hunk

#### Scenario: Last line
- **WHEN** the cursor is on the last line of the diff and the user presses `j`
- **THEN** the cursor does not move

## ADDED Requirements

### Requirement: Hints of the review
While the review has the keys, the footer SHALL show its hints by the key rule of the capability `status-line`.
The hints SHALL be `line` for `review.up` and `review.down`, `hunk` for `review.previous_hunk` and `review.next_hunk`, `comment` for `review.comment`, `submit` for `review.submit` and `close` for `review.close`.

#### Scenario: Default hints of the review
- **WHEN** the configuration changes no key and the review is open
- **THEN** the footer shows `Up Down line  [ ] hunk  Enter comment  s submit  Esc close`
