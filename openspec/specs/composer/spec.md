# composer Specification

## Purpose

The composer capability owns the editor for the next prompt: the draft, the editing actions, the paste rules, the prompt history, the stash and the external editor.

## Requirements

### Requirement: Composer rows
The composer SHALL be a text editor with one rule row and one or more text rows under it. The rule SHALL be the top border that other capabilities name.
An empty draft SHALL show 1 text row.
The composer SHALL have one text row for each visual row of the draft, up to a limit.
The limit SHALL be the smaller of `composer.max_rows` and one third of the screen rows, rounded down.

#### Scenario: Empty draft
- **WHEN** the screen has 30 rows and the draft is empty
- **THEN** the composer has 1 text row

#### Scenario: Draft of four lines
- **WHEN** the screen has 30 rows and the draft has 4 short lines
- **THEN** the composer has 4 text rows

#### Scenario: Limit of a short screen
- **WHEN** the screen has 24 rows, `composer.max_rows` is 10 and the draft has 20 short lines
- **THEN** the composer has 8 text rows

### Requirement: Draft longer than the composer
When the draft has more visual rows than the limit, the composer SHALL scroll its text.
The composer SHALL keep the visual row of the cursor in view.

#### Scenario: Cursor at the end of a long draft
- **WHEN** the screen has 30 rows and the user types the 15 lines `line-1` to `line-15`
- **THEN** the composer shows `line-6` to `line-15`
- **AND** the composer does not show `line-5`

#### Scenario: Cursor moves above the view
- **WHEN** the composer shows `line-6` to `line-15`, the cursor is in `line-15` and the user presses `Up` 10 times
- **THEN** the composer shows `line-5` to `line-14`

### Requirement: Line wrap
A line that is wider than the text width of the composer SHALL wrap to the next visual row.
The wrap SHALL be after the last white space that fits.
A word that is wider than the text width SHALL break at the text width.
A wrap MUST NOT change the draft.

#### Scenario: Wrap at a word boundary
- **WHEN** the text width is 20 columns and the draft is `alpha beta gamma delta`
- **THEN** the first visual row shows `alpha beta gamma`
- **AND** the second visual row shows `delta`

#### Scenario: Long word
- **WHEN** the text width is 20 columns and the draft is 25 characters `x`
- **THEN** the first visual row shows 20 characters `x`
- **AND** the second visual row shows 5 characters `x`

### Requirement: Tab character
A tab character in the draft SHALL show as 4 spaces, which is a common indent width.
The prompt SHALL keep the tab character.

#### Scenario: Pasted tab
- **WHEN** the terminal sends a paste with `a`, a tab and `b`, and the user sends the draft
- **THEN** the composer showed `a    b` with 4 spaces
- **AND** the text of the prompt is `a`, a tab and `b`

### Requirement: Terminal cursor at the caret
While the composer has the keys, the terminal cursor SHALL be visible at the place of the next typed character.
`lott` MUST NOT hide the terminal cursor and draw a caret of its own in its place.

#### Scenario: Cursor after typed text
- **WHEN** the draft is empty and the user types `abc`
- **THEN** the terminal cursor is in the first text row of the composer, directly after `c`

#### Scenario: Cursor in the middle
- **WHEN** the draft is `abc`, the cursor is at the end and the user presses `Left`
- **THEN** the terminal cursor is on the cell of `c`

### Requirement: Typed text
A key that makes a character and runs no action SHALL put that character in the draft at the cursor.
The cursor SHALL then be directly after that character.

#### Scenario: Type in the middle
- **WHEN** the draft is `ac`, the cursor is after `a` and the user types `b`
- **THEN** the draft is `abc`
- **AND** the cursor is directly after `b`

### Requirement: Cursor actions
The cursor actions SHALL move the cursor as the cursor action table says.
A word SHALL be a run of letters, digits and `_`.
A logical line SHALL be the text between two line breaks of the draft. A visual row SHALL be one row of a wrapped logical line.
An action that cannot move the cursor SHALL change nothing.

#### Scenario: Cursor action table
- **WHEN** the user runs an action of this table
- **THEN** the cursor is at the position of its row

| Action | New cursor position |
| --- | --- |
| `edit.char_left` | One character to the left. At the start of a line, the end of the line before. |
| `edit.char_right` | One character to the right. At the end of a line, the start of the next line. |
| `edit.word_left` | The start of the nearest word that starts before the cursor. |
| `edit.word_right` | The end of the nearest word that ends after the cursor. |
| `edit.line_start` | The start of the logical line. |
| `edit.line_end` | The end of the logical line. |
| `edit.up` | The visual row above. |
| `edit.down` | The visual row below. |

#### Scenario: Word movement
- **WHEN** the draft is `fix the_test now`, the cursor is at the end and the user runs `edit.word_left` two times
- **THEN** the cursor is directly before `the_test`

#### Scenario: Line start of a wrapped line
- **WHEN** one logical line wraps to 3 visual rows, the cursor is in the third row and the user presses `Ctrl+A`
- **THEN** the cursor is at the start of the first visual row

### Requirement: Column of vertical movement
`edit.up` and `edit.down` SHALL keep the column where a run of these two actions started.
When the target row is shorter than that column, the cursor SHALL go to the end of that row.
`edit.up` on the first visual row SHALL make a history step. `edit.down` on the last visual row SHALL do the same.

#### Scenario: Short row between long rows
- **WHEN** the draft has the lines `abcdef`, `ab` and `abcdef`, the cursor is after `e` in the third line and the user presses `Up` two times
- **THEN** the cursor is after `b` in the second line after the first key
- **AND** the cursor is after `e` in the first line after the second key

### Requirement: Delete actions
The delete actions SHALL remove text as the delete action table says.
A line break SHALL count as one character.
Each action that the table marks as a kill SHALL put the removed text in the kill ring.
A delete action that has no text to remove SHALL change nothing in the draft.

#### Scenario: Delete action table
- **WHEN** the user runs an action of this table
- **THEN** the draft loses the text of its row

| Action | Removed text | Kill |
| --- | --- | --- |
| `edit.delete_back` | The character before the cursor. | no |
| `edit.delete_forward` | The character after the cursor. | no |
| `edit.delete_forward_or_quit` | The character after the cursor. | no |
| `edit.delete_word_back` | From the start of the nearest word that starts before the cursor, to the cursor. | yes |
| `edit.delete_word_forward` | From the cursor to the end of the nearest word that ends after the cursor. | yes |
| `edit.kill_line_end` | From the cursor to the end of the logical line. At the end of a line, the line break. | yes |
| `edit.kill_line_start` | From the start of the logical line to the cursor. | yes |

#### Scenario: Kill at the end of a line
- **WHEN** the draft has the lines `one` and `two`, the cursor is after `one` and the user presses `Ctrl+K`
- **THEN** the draft has the one line `onetwo`

#### Scenario: Delete a word back
- **WHEN** the draft is `run the tests`, the cursor is at the end and the user presses `Ctrl+W`
- **THEN** the draft is `run the ` with a space at the end

### Requirement: Delete forward in an empty draft
`edit.delete_forward_or_quit` in an empty draft SHALL run `app.quit`.
In a draft with text or a chip, it SHALL only delete, as `edit.delete_forward` does.
`edit.delete_forward` MUST NOT quit `lott`.

#### Scenario: Ctrl+D in an empty draft
- **WHEN** the draft is empty and the user presses `Ctrl+D`
- **THEN** `lott` runs `app.quit`

#### Scenario: Ctrl+D at the end of a draft with text
- **WHEN** the draft is `abc`, the cursor is at the end and the user presses `Ctrl+D`
- **THEN** the draft is `abc`
- **AND** `lott` continues to run

#### Scenario: Ctrl+D in a draft with text
- **WHEN** the draft is `abc`, the cursor is before `b` and the user presses `Ctrl+D`
- **THEN** the draft is `ac`

#### Scenario: Delete in an empty draft
- **WHEN** the draft is empty and the user presses `Delete`
- **THEN** the draft is empty
- **AND** `lott` continues to run

### Requirement: Kill ring
`lott` SHALL keep the 10 newest kills of the run in one kill ring for all sessions. Ten entries cover the recent kills of a user.
When the ring is full, a new kill SHALL drop the oldest entry.
An entry SHALL keep the chips of the killed text.
`edit.yank` SHALL insert the newest entry at the cursor. With an empty ring, it SHALL do nothing.

#### Scenario: Kill and yank
- **WHEN** the draft is `one two`, the cursor is at the end, and the user presses `Ctrl+W`, `Ctrl+A` and `Ctrl+Y`
- **THEN** the draft is `twoone ` with a space at the end

#### Scenario: Eleventh kill
- **WHEN** the user kills the 11 words `w1` to `w11` one at a time, clears the draft, and runs `edit.yank` and then `edit.yank_cycle` 9 times
- **THEN** the draft is `w2`
- **AND** one more `edit.yank_cycle` makes the draft `w11`

#### Scenario: Yank with an empty ring
- **WHEN** the user made no kill in this run and presses `Ctrl+Y`
- **THEN** the draft does not change

### Requirement: Yank cycle
`edit.yank_cycle` directly after `edit.yank` or `edit.yank_cycle` SHALL replace the inserted text with the ring entry before it.
After the oldest entry, the newest entry SHALL come again.
`edit.yank_cycle` after each other action or key SHALL do nothing.

#### Scenario: Cycle to the kill before
- **WHEN** the user kills `first` and then `second`, and then presses `Ctrl+Y` and `Alt+Y` in an empty draft
- **THEN** the draft is `first`

#### Scenario: Cycle without a yank
- **WHEN** the draft is `abc`, the kill ring has one entry and the user presses `Alt+Y`
- **THEN** the draft is `abc`

### Requirement: Edit groups
Each change of the draft SHALL belong to one edit group.
A run of typed characters SHALL be one group. A run of one delete action that is not a kill SHALL be one group.
A run SHALL end at a pause of more than 1 second and at each other action. Such a pause shows that the user started a new thought.
Each paste, each kill, each yank and each other change of the draft SHALL be one group of its own.

#### Scenario: Typing without a pause
- **WHEN** the user types `hello world` with no pause of more than 1 second and runs `edit.undo`
- **THEN** the draft is empty

#### Scenario: Typing with a pause
- **WHEN** the user types `abc`, waits 2 seconds, types `def` and runs `edit.undo`
- **THEN** the draft is `abc`

#### Scenario: Paste is one group
- **WHEN** the draft is `see `, the terminal sends a paste of 3 lines and the user runs `edit.undo`
- **THEN** the draft is `see `

### Requirement: Undo and redo
`edit.undo` SHALL revert the newest edit group and SHALL put the cursor where it was before that group.
`edit.redo` SHALL apply again the group that the last `edit.undo` reverted.
A new change of the draft SHALL empty the redo list.
With no group to revert or to apply, the two actions SHALL do nothing.

#### Scenario: Undo and redo of a kill
- **WHEN** the draft is `one two` with the cursor at the end, and the user presses `Ctrl+U`, runs `edit.undo` and runs `edit.redo`
- **THEN** the draft is `one two` after the undo
- **AND** the draft is empty after the redo

#### Scenario: New change after an undo
- **WHEN** the user types `abc`, runs `edit.undo`, types `x` and runs `edit.redo`
- **THEN** the draft is `x`

### Requirement: Undo depth
`lott` SHALL keep the 100 newest edit groups of each draft. This limit bounds the memory of a draft.
After the composer clears, the undo list and the redo list SHALL be empty.
The same applies after a stash and after a history step.

#### Scenario: More than 100 groups
- **WHEN** the user makes 101 pastes of the text `p` and runs `edit.undo` 101 times
- **THEN** the draft is `p`

#### Scenario: Undo after a submit
- **WHEN** the user sends the draft `abc` and then runs `edit.undo`
- **THEN** the draft stays empty

### Requirement: Line break
`prompt.newline` SHALL insert a line break at the cursor and MUST NOT send a prompt.
When the character directly before the cursor is `\`, `prompt.submit` SHALL replace that `\` with a line break. It SHALL then send no prompt.
This second way works in each terminal.

#### Scenario: New line action
- **WHEN** the draft is `one` and the user presses `Ctrl+J` and types `two`
- **THEN** the draft has the two lines `one` and `two`
- **AND** no prompt goes to the agent

#### Scenario: Backslash and Enter
- **WHEN** the draft is `one\` with the cursor at the end and the user presses `Enter`
- **THEN** the draft has the line `one` and an empty second line
- **AND** no prompt goes to the agent

#### Scenario: Backslash that is not before the cursor
- **WHEN** the draft is `a\b` with the cursor at the end and the user presses `Enter`
- **THEN** `lott` runs `prompt.submit` with the draft `a\b`

### Requirement: Draft after a submit
When `prompt.submit` or `prompt.send_now` takes the draft, the composer SHALL give the full draft and SHALL then clear.
A clear composer SHALL have an empty draft: no text and no chip, with the cursor at the start.
The composer SHALL add the given draft to the history.
The `prompt-turn` capability owns what the given draft becomes.

#### Scenario: Composer after a prompt
- **WHEN** the user sends the draft `fix the test`
- **THEN** the composer is empty
- **AND** the newest history entry has the text `fix the test`

### Requirement: Paste as text
`lott` SHALL insert the text of a bracketed paste at the cursor.
The cursor SHALL then be directly after the pasted text.
A paste MUST NOT run an action and MUST NOT send a prompt, also when its text has line breaks.

#### Scenario: Paste with line breaks
- **WHEN** the terminal sends a bracketed paste with `one`, a line break, `two` and a line break
- **THEN** the draft has the lines `one` and `two` and an empty third line
- **AND** no prompt goes to the agent

#### Scenario: Paste of a slash name
- **WHEN** the draft is empty and the terminal sends a paste with `/quit` and a line break
- **THEN** `lott` continues to run
- **AND** the draft starts with `/quit`

### Requirement: Clean pasted text
`lott` SHALL change each `\r\n` and each `\r` in pasted text to one line feed.
`lott` SHALL then remove each control character other than tab and line feed.
A control character SHALL be a character from U+0000 to U+001F or from U+007F to U+009F.

#### Scenario: Paste with control characters
- **WHEN** the terminal sends a paste with `a`, U+001B, `[31mb`, `\r\n` and `c`
- **THEN** the draft has the two lines `a[31mb` and `c`

#### Scenario: Paste with old line ends
- **WHEN** the terminal sends a paste with `a`, `\r` and `b`
- **THEN** the draft has the two lines `a` and `b`

### Requirement: Paste chip
A paste with more than `composer.paste_chip_lines` lines or more than `composer.paste_chip_chars` characters SHALL show as one paste chip.
The line count of a text SHALL be its number of line breaks. A last line with no line break at its end SHALL add 1.
For a text of 2 or more lines the chip SHALL show `[Pasted #<n> +<L> lines]`. For a text of one line it SHALL show `[Pasted #<n> <C> chars]`.
The number n SHALL be 1 plus the largest paste chip number in the draft.

#### Scenario: Paste of many lines
- **WHEN** the draft is empty and the terminal sends a paste of 42 lines
- **THEN** the composer shows `[Pasted #1 +42 lines]`

#### Scenario: Paste of one long line
- **WHEN** the draft is empty and the terminal sends a paste of 1200 characters with no line break
- **THEN** the composer shows `[Pasted #1 1200 chars]`

#### Scenario: Small paste
- **WHEN** the terminal sends a paste of 5 lines with 100 characters in total
- **THEN** the draft shows the 5 lines as text
- **AND** the draft has no chip

### Requirement: Paste chip numbers
A second paste chip in a draft SHALL get the next number.
After the composer clears, the numbers SHALL start at 1 again.

#### Scenario: Two chips in one draft
- **WHEN** the terminal sends two pastes of 10 lines each
- **THEN** the composer shows `[Pasted #1 +10 lines]` and `[Pasted #2 +10 lines]`

#### Scenario: Chip in the next draft
- **WHEN** the user sends a draft with the chip `[Pasted #1 +10 lines]` and the terminal then sends a paste of 7 lines
- **THEN** the composer shows `[Pasted #1 +7 lines]`

### Requirement: Chip as one unit
A chip SHALL be one unit for each cursor action and each delete action.
The cursor SHALL be before a chip or after it, and never inside it. A delete SHALL remove the full chip.
A chip that is wider than the text width SHALL show cut to that width. The cut chip SHALL end with `…` (ASCII `...`).
The `prompt-attachments` capability has more kinds of chip in the draft, and this rule applies to them. Shell chips are not in the draft.

#### Scenario: Cursor steps over a chip
- **WHEN** the draft is `a`, the chip `[Pasted #1 +10 lines]` and `b`, the cursor is at the end and the user presses `Left` two times
- **THEN** the cursor is directly after `a`

#### Scenario: Backspace removes a chip
- **WHEN** the draft is `a` and the chip `[Pasted #1 +10 lines]`, the cursor is at the end and the user presses `Backspace`
- **THEN** the draft is `a`

### Requirement: Paste chip in the prompt
The prompt SHALL have the full text of a paste chip at the place of the chip.

#### Scenario: Prompt with a chip
- **WHEN** the user types `Explain: `, the terminal sends a paste of the 10 lines `l1` to `l10`, and the user presses `Enter`
- **THEN** `lott` sends `session/prompt` with one text block
- **AND** the text of the block is `Explain: ` followed by the 10 lines

### Requirement: Expand a paste chip
`prompt.expand_paste` SHALL replace one paste chip with its text.
It SHALL use the paste chip directly before the cursor. With no such chip, it SHALL use the paste chip directly after the cursor.
With no paste chip next to the cursor, the footer SHALL show `No pasted text at the cursor`.

#### Scenario: Expand the chip before the cursor
- **WHEN** the draft is the chip `[Pasted #1 +10 lines]` with the cursor after it and the user presses `Alt+E`
- **THEN** the draft shows the 10 lines as text
- **AND** the draft has no chip

#### Scenario: No chip at the cursor
- **WHEN** the draft is `abc` and the user presses `Alt+E`
- **THEN** the footer shows `No pasted text at the cursor`
- **AND** the draft is `abc`

### Requirement: Invisible characters
When the composer gives a draft, `lott` SHALL remove each bidirectional control character and each tag character.
This applies to the text and to the paste chips of the draft.
These are the characters U+202A to U+202E, U+2066 to U+2069 and U+E0000 to U+E007F.
The prompt and the history entry SHALL have the cleaned text.
For N removed characters the footer SHALL show `Removed N invisible characters`, or `Removed 1 invisible character` for one.

#### Scenario: Hidden direction change
- **WHEN** the draft is `ab`, U+202E and `cd`, and the user presses `Enter`
- **THEN** the text of the prompt is `abcd`
- **AND** the footer shows `Removed 1 invisible character`

#### Scenario: Tag characters in a paste chip
- **WHEN** the draft is a paste chip whose text has 3 tag characters, and the user presses `Enter`
- **THEN** the text of the prompt has no tag character
- **AND** the footer shows `Removed 3 invisible characters`

#### Scenario: Clean draft
- **WHEN** the draft is `abcd` and the user presses `Enter`
- **THEN** the footer shows no message about invisible characters

### Requirement: History entry
The composer SHALL add one history entry for each draft that it gives and for each draft that `app.cancel_or_quit` clears.
In the entry text, a paste chip SHALL be its text. A mention chip and an image chip SHALL be their chip text.
`lott` SHALL add the entry as one line to `history.jsonl`: a JSON object with `kind`, `text`, `cwd` and `time`.

#### Scenario: Fields of an entry
- **WHEN** `lott` runs in `/work/app` and the user sends the draft `fix the test`
- **THEN** the last line of `history.jsonl` is a JSON object
- **AND** it has `"kind": "prompt"`, `"text": "fix the test"` and `"cwd": "/work/app"`
- **AND** `time` is the time of the submit in UTC, in the RFC 3339 form

#### Scenario: Entry of a draft with chips
- **WHEN** the user sends a draft with `see `, the mention chip `@src/main.rs`, ` and ` and a paste chip of the 10 lines `l1` to `l10`
- **THEN** the entry text is `see @src/main.rs and ` followed by the 10 lines

### Requirement: History limits
The history SHALL hold at most `composer.history_size` entries. A new entry in a full history SHALL drop the oldest entry, also from the file.
`lott` MUST NOT add an entry that has the `kind` and the `text` of the newest entry of that kind.
`lott` MUST NOT add an entry whose text is empty or only white space.

#### Scenario: Full history
- **WHEN** `composer.history_size` is 3 and the user sends the prompts `p1`, `p2`, `p3` and `p4`
- **THEN** `history.jsonl` has 3 lines with the texts `p2`, `p3` and `p4`

#### Scenario: Same prompt two times
- **WHEN** the user sends the prompt `run the tests` two times in a row
- **THEN** the history has one entry `run the tests`

### Requirement: History turned off
With `composer.history_size = 0`, `lott` SHALL add no entry and MUST NOT write `history.jsonl`.
`edit.up` and `edit.down` SHALL then make no history step, and the history search SHALL show no entry.

#### Scenario: No history file
- **WHEN** `composer.history_size` is 0, no history file exists and the user sends the prompt `hello`
- **THEN** the file `history.jsonl` does not exist
- **AND** `Up` in the empty composer changes nothing

### Requirement: History of earlier runs
At the start, `lott` SHALL read `history.jsonl` and SHALL use its entries, from all directories, as the history.
`lott` SHALL skip each line that is not a JSON object with a string `text`.
A line with no `kind` SHALL have the kind `prompt`.
`lott` SHALL use only the newest `composer.history_size` entries of the file.

#### Scenario: Entry of an earlier run in a different directory
- **WHEN** `history.jsonl` has an entry with the text `old prompt` and the `cwd` `/other`, and the user starts `lott` in `/work/app` and presses `Up`
- **THEN** the draft is `old prompt`

#### Scenario: Broken line
- **WHEN** `history.jsonl` has the line `not json` and then a valid entry with the text `good`
- **THEN** `lott` starts
- **AND** the history has the one entry `good`

### Requirement: History steps
`edit.up` on the first visual row SHALL replace the draft with the next older history entry of the kind `prompt`.
`edit.down` on the last visual row SHALL show the next newer entry.
After the newest entry, `edit.down` SHALL bring back the draft from before the first step, with its chips.
At the oldest entry, `edit.up` SHALL change nothing. With no step made, `edit.down` SHALL change nothing.
A shown entry SHALL be plain text with no chip.

#### Scenario: Step back and forward
- **WHEN** the history has `first` and then `second`, the draft is `new` and the user presses `Up`, `Up`, `Down`, `Down`
- **THEN** the draft is `second`, then `first`, then `second`, then `new`

#### Scenario: Oldest entry
- **WHEN** the history has the one entry `only`, and the user presses `Up` two times in an empty composer
- **THEN** the draft is `only`

#### Scenario: Movement inside a draft of two rows
- **WHEN** the draft has the lines `one` and `two`, the cursor is in the second line and the user presses `Up`
- **THEN** the cursor is in the first line
- **AND** the draft has the lines `one` and `two`

### Requirement: Cursor after a history step
After a step with `edit.up`, the cursor SHALL be at the end of the first visual row. The next `edit.up` then makes one more step.
After a step with `edit.down`, the cursor SHALL be at the end of the shown text.

#### Scenario: Entry of two lines
- **WHEN** the history has `first` and then an entry with the lines `a` and `b`, and the user presses `Up` two times in an empty composer
- **THEN** the cursor is after `a` after the first key
- **AND** the draft is `first` after the second key

### Requirement: Change of a shown history entry
A change of a shown history entry MUST NOT change the history.
After such a change, the changed text SHALL be the draft.
The next `edit.up` on the first visual row SHALL start at the newest entry again.

#### Scenario: Edit a shown entry
- **WHEN** the history has the one entry `run tests`, and the user presses `Up`, types ` now`, and presses `Up`
- **THEN** the draft is `run tests`
- **AND** one `Down` makes the draft `run tests now`

### Requirement: History search
`prompt.history_search` SHALL open an overlay of the `list` context with the history entries of the kind `prompt`, newest first.
Each row SHALL show the first line of its entry, cut to the width with `…`.
Typed text SHALL keep the entries whose full text contains it, with no difference between upper and lower case.
With no entry in the history, the overlay SHALL show `No prompt in the history`. With no entry for the typed text, it SHALL show `No match`.

#### Scenario: Filter the history
- **WHEN** the history has `Fix the PORT race` and then `add a test`, and the user presses `Ctrl+R` and types `port`
- **THEN** the overlay shows the row `Fix the PORT race`
- **AND** the overlay does not show `add a test`

#### Scenario: Empty history
- **WHEN** the history has no entry and the user presses `Ctrl+R`
- **THEN** the overlay shows `No prompt in the history`

#### Scenario: Match in a later line
- **WHEN** the history has an entry with the lines `first line` and `needle here`, and the user types `needle` in the history search
- **THEN** the overlay shows the row `first line`

### Requirement: Use of a found history entry
`list.accept` in the history search SHALL close the overlay and replace the draft with the selected entry. The cursor SHALL be at the end.
When the old draft is not empty, `lott` SHALL first move it to the stash.
When the old draft has content and the stash slot is full, `lott` SHALL change nothing and keep the overlay open.
The footer SHALL then show `Stash is full · send or clear the draft first`.
`list.cancel` SHALL close the overlay and keep the draft.

#### Scenario: Accept with an empty draft
- **WHEN** the draft is empty, the history search selects `add a test` and the user presses `Enter`
- **THEN** the draft is `add a test`
- **AND** no prompt goes to the agent

#### Scenario: Accept with a draft
- **WHEN** the draft is `half a thought`, the stash slot is empty, the history search selects `add a test` and the user presses `Enter`
- **THEN** the draft is `add a test`
- **AND** the stash holds `half a thought`

#### Scenario: Cancel the search
- **WHEN** the draft is `half a thought` and the user presses `Ctrl+R` and then `Esc`
- **THEN** the draft is `half a thought`

### Requirement: Stash
Each session SHALL have one stash slot.
With a draft that is not empty and an empty slot, `prompt.stash` SHALL move the draft to the slot. The composer SHALL then be clear.
The slot SHALL keep the text, the chips and the cursor position.
With an empty draft and a full slot, `prompt.stash` SHALL move the stash back to the composer.
With an empty draft and an empty slot, `prompt.stash` SHALL do nothing.

#### Scenario: Stash and bring back
- **WHEN** the draft is `long question` with an image chip, and the user presses `Ctrl+S`, sends the prompt `quick one`, and presses `Ctrl+S` again
- **THEN** the composer is empty after the first `Ctrl+S`
- **AND** the draft is `long question` with the image chip after the second `Ctrl+S`

#### Scenario: Nothing to stash
- **WHEN** the draft is empty, the stash slot is empty and the user presses `Ctrl+S`
- **THEN** nothing changes

### Requirement: Full stash
With a draft that is not empty and a full slot, `prompt.stash` SHALL change nothing.
The footer SHALL then show `Stash is full · send or clear the draft first`.
The stash SHALL stay until the user brings it back or the session closes.
`lott` MUST NOT write the stash to a file.

#### Scenario: Second stash
- **WHEN** the stash holds `one`, the draft is `two` and the user presses `Ctrl+S`
- **THEN** the footer shows `Stash is full · send or clear the draft first`
- **AND** the draft is `two`

### Requirement: Cleared draft in the history
When `app.cancel_or_quit` clears the draft, the cleared draft SHALL be the newest history entry. `edit.up` then brings its text back.
The `app-shell` capability owns the layers of `app.cancel_or_quit`.

#### Scenario: Clear and bring back
- **WHEN** the draft is `fix the test` and the user presses `Ctrl+C` and then `Up`
- **THEN** the composer is empty after `Ctrl+C`
- **AND** the draft is `fix the test` after `Up`

### Requirement: External editor program
The external editor SHALL be the value of `VISUAL`. When `VISUAL` is not set or is empty, it SHALL be the value of `EDITOR`.
`lott` SHALL split the value at spaces. The first part is the program, and the other parts are its first arguments.
`lott` SHALL add the path of the file as the last argument and MUST NOT use a shell.
When the two variables give no program, an action that needs the editor SHALL start no process. The footer SHALL then show `Set VISUAL or EDITOR`.

#### Scenario: Editor with an argument
- **WHEN** `VISUAL` is `code --wait`, `EDITOR` is `vi` and the user presses `Ctrl+G`
- **THEN** the program `code` starts with two arguments: `--wait` and the path of the file

#### Scenario: No editor
- **WHEN** `VISUAL` and `EDITOR` are not set and the user presses `Ctrl+G`
- **THEN** the footer shows `Set VISUAL or EDITOR`
- **AND** no process starts

### Requirement: External editor run
To run the external editor, `lott` SHALL restore the terminal as for an exit.
The editor SHALL get the terminal as its standard input, output and error.
`lott` SHALL wait for the exit of the editor, and SHALL then take the full screen again and draw it.
While the editor runs, `lott` MUST NOT read the keys of the terminal. It SHALL continue to apply the messages of the agent.
When the editor cannot start, the footer SHALL show `Could not start the editor: <system error>`.

#### Scenario: Screen during and after the editor
- **WHEN** the user presses `Ctrl+G` and the editor exits after 3 seconds
- **THEN** the terminal has the primary screen and the earlier input mode while the editor runs
- **AND** `lott` shows its full screen again after the exit

#### Scenario: Agent works while the editor runs
- **WHEN** the editor runs and the agent sends `agent_message_chunk` with the text `Done`
- **THEN** the transcript shows `Done` after the editor exits

#### Scenario: Editor program does not exist
- **WHEN** `EDITOR` is `no-such-editor` and the user presses `Ctrl+G`
- **THEN** the footer shows `Could not start the editor:` and the system error
- **AND** the draft does not change

### Requirement: Draft in the external editor
`prompt.editor` SHALL write the draft to a new file in the temporary directory of the system. It SHALL then run the external editor on that file.
The file SHALL have the suffix `.md` and the mode `0600`.
The file SHALL hold the chips in the same way as a history entry.
`lott` SHALL remove the file after the editor exits, and also when the editor cannot start.

#### Scenario: Content of the file
- **WHEN** the draft is `see `, the mention chip `@src/main.rs` and a paste chip of the lines `l1` to `l10`, and the user presses `Ctrl+G`
- **THEN** the editor gets a file with a name that ends with `.md` and the mode `0600`
- **AND** the file has `see @src/main.rs` followed by the 10 lines

#### Scenario: File after a failed editor
- **WHEN** the editor exits with status 1
- **THEN** the file does not exist

#### Scenario: Slash name of the action
- **WHEN** the user sends the draft `/editor`
- **THEN** the editor gets an empty file

### Requirement: Result of the external editor
When the editor exits with status 0, the content of the file SHALL replace the text of the draft.
This SHALL be one edit group, and the cursor SHALL be at the end.
`lott` SHALL remove one final line break, SHALL clean the content as pasted text, and SHALL make no paste chip.
For each other status, the draft SHALL stay and the footer SHALL show `Editor exited with status <N>`.
For an end by a signal, the draft SHALL stay and the footer SHALL show `Editor stopped by signal <NAME>`.

#### Scenario: Editor saves a new text
- **WHEN** the draft is `old`, and the editor writes `new text` and a line break to the file and exits with status 0
- **THEN** the draft is `new text`
- **AND** no prompt goes to the agent

#### Scenario: Editor fails
- **WHEN** the draft is `old`, and the editor writes `new text` to the file and exits with status 1
- **THEN** the draft is `old`
- **AND** the footer shows `Editor exited with status 1`

#### Scenario: Editor is killed
- **WHEN** the draft is `old` and the signal `SIGKILL` stops the editor
- **THEN** the draft is `old`
- **AND** the footer shows `Editor stopped by signal SIGKILL`

### Requirement: Editor file that is not text
When the editor exits with status 0 and the file is not valid UTF-8, the draft SHALL stay.
The footer SHALL then show `The file is not UTF-8 text`.

#### Scenario: Bytes that are not UTF-8
- **WHEN** the draft is `old`, and the editor writes the bytes `0xFF 0xFE` to the file and exits with status 0
- **THEN** the draft is `old`
- **AND** the footer shows `The file is not UTF-8 text`

### Requirement: Chips after the external editor
After a successful editor run, `lott` SHALL search the new text for the chip text of each old chip.
This applies to the mention chips and the image chips, in the order of the old draft.
Each chip SHALL take the first occurrence that no earlier chip took. That text SHALL become the chip again.
A chip whose text is not in the new text SHALL be removed.

#### Scenario: Image chip stays
- **WHEN** the draft is `look at ` and the chip `[Image #1]`, and the editor changes the file to `please look at [Image #1] now`
- **THEN** the draft is `please look at `, the image chip and ` now`

#### Scenario: Chip text removed in the editor
- **WHEN** the draft is the chip `[Image #1]`, and the editor changes the file to `no picture`
- **THEN** the draft is the plain text `no picture`
- **AND** the draft has no image

### Requirement: Placeholder
An empty composer SHALL show one line of dim text: the placeholder.
The placeholder SHALL be the first of this list that applies: the reason that the session takes no prompt, the prompt suggestion, the text `Message <agent name>`.
The placeholder MUST NOT be a part of the draft. It SHALL NOT show while the draft has text or a chip.
In shell mode, the `shell-commands` capability sets the placeholder.

#### Scenario: Agent name in the placeholder
- **WHEN** the agent name is `Fake Agent`, the session has no suggestion and the draft is empty
- **THEN** the composer shows `Message Fake Agent` as dim text

#### Scenario: Placeholder goes with the first character
- **WHEN** the composer shows `Message Fake Agent` and the user types `h`
- **THEN** the composer shows `h`
- **AND** the composer does not show `Message Fake Agent`

### Requirement: Reason that the session takes no prompt
While a state of the reason table applies, the session takes no prompt. The placeholder SHALL then be the reason of that row.
The composer SHALL continue to take text and each editing action in these states.

#### Scenario: Reason table
- **WHEN** the connection is in a state of this table and the draft is empty
- **THEN** the composer shows the reason of its row as dim text

| State | Reason |
| --- | --- |
| The handshake is not complete. | `Connecting` |
| The agent process exited after the handshake. | `The agent exited · /restart` |
| The agent process did not start, or the handshake failed. | `The agent did not start · /restart` |

#### Scenario: Typing while the agent connects
- **WHEN** the agent did not answer `initialize` and the user types `hello`
- **THEN** the draft is `hello`

### Requirement: Prompt suggestion
When the agent sends `prompt_suggestions_update` for a session, its list SHALL replace the suggestions of that session.
The composer SHALL use the first usable suggestion.
A usable suggestion has only `text` blocks in its `prompt`, and its text is not only white space.
The suggestion text SHALL be the texts of these blocks, joined with no separator.
The placeholder SHALL show the first line of that text, cut to the text width with `…`.

#### Scenario: Suggestion as dim text
- **WHEN** the agent sends `prompt_suggestions_update` with one suggestion that has one `text` block `Run the tests`, and the draft is empty
- **THEN** the composer shows `Run the tests` as dim text
- **AND** the draft is empty

#### Scenario: Suggestion with a block that is not text
- **WHEN** the agent sends two suggestions: the first with a `resource_link` block, the second with the `text` block `Commit this`
- **THEN** the composer shows `Commit this` as dim text

#### Scenario: No usable suggestion
- **WHEN** the agent `Fake Agent` sends one suggestion that has only an `image` block
- **THEN** the composer shows `Message Fake Agent` as dim text

### Requirement: Accept a prompt suggestion
`prompt.accept_suggestion` SHALL put the full text of the shown suggestion in the draft, with the cursor at the end.
`lott` MUST NOT send a suggestion to the agent without a later `prompt.submit` or `prompt.send_now` of the user.
With no shown suggestion, `prompt.accept_suggestion` SHALL do nothing.

#### Scenario: Accept with Tab
- **WHEN** the composer shows the suggestion `Run the tests` and the user presses `Tab`
- **THEN** the draft is `Run the tests`
- **AND** no prompt goes to the agent

#### Scenario: Enter does not send a suggestion
- **WHEN** the composer shows the suggestion `Run the tests`, the draft is empty and the user presses `Enter`
- **THEN** no prompt goes to the agent

#### Scenario: Tab without a suggestion
- **WHEN** the session has no suggestion, the draft is `abc` and the user presses `Tab`
- **THEN** the draft is `abc`

### Requirement: End of a prompt suggestion
`lott` SHALL drop the suggestions of a session when the user types a character in its draft.
The same applies when the user accepts the suggestion.
`lott` SHALL also drop them when a prompt of that session goes to the agent or to the queue.
A list with no usable suggestion, and an empty list, SHALL leave the session with no suggestion.
`lott` MUST NOT show a suggestion of a child session.

#### Scenario: Typing drops the suggestion
- **WHEN** the agent name is `Fake Agent`, the composer shows the suggestion `Run the tests`, and the user types `x` and presses `Backspace`
- **THEN** the composer shows `Message Fake Agent` as dim text

#### Scenario: Empty list
- **WHEN** the composer shows the suggestion `Run the tests` and the agent sends `prompt_suggestions_update` with `"suggestions": []`
- **THEN** the composer does not show `Run the tests`

#### Scenario: Suggestion of a child session
- **WHEN** the agent sends `prompt_suggestions_update` with the suggestion `Child idea` for a child session
- **THEN** the composer of the parent session does not show `Child idea`
- **AND** the child view does not show `Child idea`

### Requirement: Border labels
The rule of the composer SHALL show these labels in this order from the left, after `── `: the state label, the vim mode label, `stash`. ` · ` SHALL be between two labels.
The state label SHALL be `shell` in shell mode. In each other case there SHALL be no state label: the footer item `mode` shows the mode.
The `vim-mode` capability owns the vim mode label. `stash` SHALL show only while the stash slot is full.

#### Scenario: Mode that is not the first
- **WHEN** the session has the mode values `Default` and `Plan`, in this order, and the current value is `Plan`
- **THEN** the rule of the composer shows no mode name
- **AND** the `mode` item of the footer shows `Plan`

#### Scenario: First mode
- **WHEN** the session has the mode values `Default` and `Plan` and the current value is `Default`
- **THEN** the rule of the composer shows no mode name

#### Scenario: Session without a mode option
- **WHEN** the session has no config option of the category `mode` and the stash slot is full
- **THEN** the rule shows `stash` and no other label

#### Scenario: Shell mode
- **WHEN** the user types `!` in an empty draft
- **THEN** the rule of the composer starts with `── shell`

### Requirement: Border colour
The rule, the user icon and the send icon of the composer SHALL have the role `shell` in shell mode.
In each other state they SHALL have the role `border_focus` while the composer has the keys, and `border` if not.
The label SHALL give the state without the colour.

#### Scenario: No colours
- **WHEN** `ui.colors` is `none` and the current mode `Plan` is not the first value
- **THEN** the footer shows `Plan`

#### Scenario: Composer without the keys
- **WHEN** `ui.theme` is `duet`, the background is `dark` and the session list is open
- **THEN** the rule of the composer has the colour `#90959d`

### Requirement: Composer under a dialog
While a dialog is open, the composer SHALL show one text row with the dim text of the dialog table, and SHALL get no key.
The draft SHALL not show and SHALL not change.
When the dialog closes, the composer SHALL show again with the same draft, chips, cursor position and undo list.

#### Scenario: Draft across a permission dialog
- **WHEN** the draft is `next step`, a permission dialog opens, and the user types `x` and then answers the request
- **THEN** the draft is `next step`

#### Scenario: Dialog table
- **WHEN** a dialog of a row of this table is open
- **THEN** the composer row shows the text of that row, dim

| Dialog | Text |
| --- | --- |
| A permission request | `Answer the request above` |
| A question of the agent | `Answer the question above` |
| Each other dialog | `Answer above` |

### Requirement: Trigger characters
The composer SHALL offer each typed trigger character of the trigger table to the capability of its row.
When that capability does not take the character, the character SHALL go into the draft as typed text.
A `!`, `@` or `?` from a paste MUST NOT be a trigger.

#### Scenario: Trigger table
- **WHEN** the user types a character of this table at the place of its row
- **THEN** the capability of that row decides the effect

| Character | Place | Capability | Effect |
| --- | --- | --- | --- |
| `/` | The first character of the draft | `commands` | The slash list opens. |
| `!` | An empty draft | `shell-commands` | Shell mode starts. |
| `@` | The start of the draft, or directly after white space | `prompt-attachments` | The mention list opens. |
| `?` | An empty draft | `commands` | The help opens. |

#### Scenario: Trigger character at a different place
- **WHEN** the draft is `wow` and the user types `!`
- **THEN** the draft is `wow!`

#### Scenario: Pasted trigger character
- **WHEN** the draft is empty and the terminal sends a paste with the text `?`
- **THEN** the draft is `?`
- **AND** the help does not open

### Requirement: Draft of each session
Each live session SHALL have its own draft, cursor position, undo list and stash slot.
A change of the visible session, an overlay and a popup MUST NOT change the draft of a session.
`lott` MUST NOT keep a draft after its session closes or after `lott` exits.
The `sessions` capability owns the draft from before the first session.

#### Scenario: Switch between two sessions
- **WHEN** the draft of session A is `for A`, and the user runs `session.next`, types `for B` and runs `session.previous`
- **THEN** the draft is `for A`
- **AND** the draft of session B is `for B`

#### Scenario: Draft across an overlay
- **WHEN** the draft is `half` and the user opens and closes the transcript viewer
- **THEN** the draft is `half` with the cursor at the same place

### Requirement: Draft size
`lott` SHALL set no limit on the size of a draft.
Each editing action SHALL work in a draft of 1 MiB.

#### Scenario: Paste of 1 MiB
- **WHEN** the terminal sends a paste of 1 048 576 characters `a` with no line break, and the user types `x` and presses `Enter`
- **THEN** the composer showed `[Pasted #1 1048576 chars]` and then `x`
- **AND** the text of the prompt has 1 048 577 characters

### Requirement: Grapheme clusters
Each cursor action and each delete action SHALL treat one grapheme cluster as one character.
A cluster that is two columns wide SHALL take two columns. A wrap MUST NOT split a cluster.

#### Scenario: Combined character
- **WHEN** the draft is `e` followed by U+0301, and the user presses `Backspace` one time
- **THEN** the draft is empty

#### Scenario: Wide character
- **WHEN** the draft is `日本` with the cursor at the end, and the user presses `Left` one time
- **THEN** the composer shows `日本` in 4 columns
- **AND** the terminal cursor is on the first column of `本`

### Requirement: Composer row
The first text row of the composer SHALL have the user icon in column 1 and the send icon at the right edge.
The draft SHALL show from column 4. The text width of the composer SHALL end 3 columns before the send icon.
Each text row after the first SHALL have an empty gutter.

#### Scenario: Composer row at 80 columns
- **WHEN** the screen has 80 columns, the icon form is `unicode` and the draft is empty
- **THEN** the composer row has `»` in column 1, the placeholder from column 4 and `⏎` in column 78
- **AND** the text width of the composer is 72 columns

#### Scenario: Composer in ASCII
- **WHEN** `ui.ascii` is true and the draft is empty
- **THEN** the composer row has `>` in column 1 and `<` at the right edge
