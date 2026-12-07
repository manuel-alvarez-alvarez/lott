# vim-mode Specification

## Purpose

The vim-mode capability gives the composer the modes, motions, operators, text objects and commands of the vim editor. Its keys are fixed.

## Requirements

### Requirement: Vim mode setting
The composer SHALL use the vim mode when `composer.vim` is true.
With `composer.vim` false, no rule of this capability SHALL apply.
The keys of the vim mode SHALL be fixed. The key map MUST NOT change them.

#### Scenario: Vim mode off
- **WHEN** `composer.vim` is false, the draft is empty and the user types `i`
- **THEN** the draft is `i`
- **AND** the top border of the composer shows no vim mode label

#### Scenario: Key map does not change a vim key
- **WHEN** `composer.vim` is true, the configuration binds `app.palette` to `x` in `[keys.global]`, and the user presses `x` in normal mode on the draft `abc`
- **THEN** the draft is `bc`
- **AND** the palette does not open

### Requirement: Modes
The vim mode SHALL have five modes: insert, normal, visual, visual line and operator-pending.
The composer of each session SHALL have its own mode.
The mode SHALL be insert at the start of a session, after each submit, and after `app.cancel_or_quit` clears the draft.
Each other action from outside this capability that changes the draft SHALL keep the mode.

#### Scenario: Start mode
- **WHEN** `composer.vim` is true and the user types `hi` in the composer of a new session
- **THEN** the draft is `hi`

#### Scenario: Insert mode after a submit
- **WHEN** the user presses `Enter` in normal mode on the draft `go`, and then types `i`
- **THEN** `lott` sends the prompt `go`
- **AND** the new draft is `i`

#### Scenario: Mode after the stash
- **WHEN** the user presses `Ctrl+S` in normal mode on the draft `abc`, and then types `x`
- **THEN** the draft stays empty
- **AND** the mode is normal

### Requirement: Mode label
The top border of the composer SHALL show the vim mode label of the mode label table.

#### Scenario: Mode label table
- **WHEN** the composer is in a mode of this table
- **THEN** the top border shows the label of its row

| Mode | Label |
| --- | --- |
| Insert | `INSERT` |
| Normal | `NORMAL` |
| Operator-pending | `NORMAL` |
| Visual | `VISUAL` |
| Visual line | `V-LINE` |

### Requirement: Cursor shape and place
In insert mode the terminal cursor SHALL be a bar. In each other mode it SHALL be a block.
The `terminal-integration` capability owns the sequence that sets the shape.
Outside insert mode the cursor SHALL be on a character. It MUST NOT be after the last character of a line that has text.

#### Scenario: Shape in two modes
- **WHEN** the user presses `Esc` in insert mode and then `i`
- **THEN** the terminal cursor is a block after `Esc`
- **AND** the terminal cursor is a bar after `i`

#### Scenario: Cursor at the end of a line
- **WHEN** the user types `abc` in insert mode and presses `Esc`
- **THEN** the cursor is on `c`

### Requirement: Escape key
`Esc` in insert mode SHALL change to normal mode. The cursor SHALL move one character left, unless it is at the start of a line.
`Esc` in a visual mode or in operator-pending mode SHALL change to normal mode and SHALL change no text.
`Esc` in normal mode with a pending count or a pending key SHALL only drop them.
`Esc` in normal mode with nothing pending SHALL run `app.interrupt`.

#### Scenario: One Esc does not interrupt
- **WHEN** the agent works, the composer is in insert mode and the user presses `Esc` one time
- **THEN** the mode is normal
- **AND** `lott` sends no `session/cancel`

#### Scenario: Esc in normal mode interrupts
- **WHEN** the agent works, the composer is in normal mode and the user presses `Esc`
- **THEN** `lott` runs `app.interrupt`

#### Scenario: Esc drops a pending count
- **WHEN** the agent works and the user types `3` and presses `Esc` in normal mode
- **THEN** `lott` sends no `session/cancel`
- **AND** a later `w` moves one word

#### Scenario: Esc cancels an operator
- **WHEN** the draft is `one two`, and the user types `d` and presses `Esc` in normal mode
- **THEN** the draft is `one two`
- **AND** the mode is normal

### Requirement: Keys of insert mode
In insert mode, each key other than `Esc` SHALL work as it does with `composer.vim` false.

#### Scenario: Composer keys in insert mode
- **WHEN** the draft is `one two` in insert mode with the cursor at the end, and the user presses `Ctrl+W`
- **THEN** the draft is `one ` with a space at the end

#### Scenario: History search in insert mode
- **WHEN** the composer is in insert mode and the user presses `Ctrl+R`
- **THEN** the history search opens

### Requirement: Key order outside insert mode
Outside insert mode, a key SHALL go to the first of this list that has it.
First: the vim commands of the mode and the alias keys.
Second: the actions of the `composer` context whose name starts with `prompt.` or `queue.`, without `prompt.newline`.
Third: the `global` context.
The `edit.` actions and `prompt.newline` MUST NOT run from their keys outside insert mode, with the one exception of the quit key.

#### Scenario: Global key in normal mode
- **WHEN** the composer is in normal mode and the user presses `Ctrl+P`
- **THEN** the command palette opens

#### Scenario: Composer action in normal mode
- **WHEN** the draft is `abc` in normal mode and the user presses `Ctrl+S`
- **THEN** the draft moves to the stash

#### Scenario: Edit key in normal mode
- **WHEN** the draft is `one two` in normal mode and the user presses `Ctrl+W`
- **THEN** the draft is `one two`

#### Scenario: Vim key wins over a composer key
- **WHEN** the user types `x` in insert mode, presses `Esc`, types `u` and presses `Ctrl+R`
- **THEN** the draft is `x`
- **AND** the history search does not open

### Requirement: Quit key outside insert mode
Outside insert mode, a key of `edit.delete_forward_or_quit` that is no alias key SHALL run `app.quit` in an empty draft.
In a draft with content, that key SHALL do nothing.

#### Scenario: Ctrl+D in normal mode with an empty draft
- **WHEN** the draft is empty in normal mode and the user presses `Ctrl+D`
- **THEN** `lott` runs `app.quit`

#### Scenario: Ctrl+D in normal mode with text
- **WHEN** the draft is `abc` in normal mode and the user presses `Ctrl+D`
- **THEN** the draft is `abc`
- **AND** `lott` continues to run

### Requirement: Keys with no command
Outside insert mode, a key that makes a character and that is no vim command SHALL do nothing.
Such a key MUST NOT put a character in the draft.

#### Scenario: Letter with no command
- **WHEN** the draft is `abc` in normal mode and the user types `q` and `z`
- **THEN** the draft is `abc`
- **AND** the mode is normal

### Requirement: Alias keys
Outside insert mode, each key of the alias key table SHALL act as the vim key of its row.

#### Scenario: Alias key table
- **WHEN** the composer is not in insert mode and the user presses a key of this table
- **THEN** the effect is the effect of the vim key of its row

| Key | Vim key |
| --- | --- |
| `Left` | `h` |
| `Backspace` | `h` |
| `Right` | `l` |
| `Space` | `l` |
| `Up` | `k` |
| `Down` | `j` |
| `Home` | `0` |
| `End` | `$` |
| `Delete` | `x` |

#### Scenario: Backspace in normal mode
- **WHEN** the draft is `abc` in normal mode with the cursor on `c`, and the user presses `Backspace`
- **THEN** the draft is `abc`
- **AND** the cursor is on `b`

### Requirement: Lines and words
In this capability a line SHALL be a logical line of the draft.
A word SHALL be a run of letters, digits and `_`. A run of other characters that are not white space SHALL also be a word.
A WORD SHALL be a run of characters that are not white space.
An empty line SHALL count as one word and as one WORD for `w`, `W`, `b` and `B`.

#### Scenario: Word and WORD
- **WHEN** the draft is `foo.bar baz` in normal mode with the cursor on `f`
- **THEN** `w` moves the cursor to `.`
- **AND** `W` from `f` moves the cursor to the `b` of `baz`

#### Scenario: Line motion on a wrapped line
- **WHEN** the draft has one line that wraps to 3 visual rows and a second line `end`, the cursor is on the first row, and the user types `j`
- **THEN** the cursor is in the line `end`

### Requirement: Commands that start insert mode
In normal mode, each command of the insert command table SHALL do the step of its row. It SHALL then start insert mode.
`s`, `S`, `cc` and `C` SHALL put the deleted text in the register.

#### Scenario: Insert command table
- **WHEN** the user types a command of this table in normal mode
- **THEN** the step of its row happens and the mode is insert

| Keys | Step before insert mode |
| --- | --- |
| `i` | None. The typed text goes before the character under the cursor. |
| `a` | The cursor goes after the character under the cursor. |
| `I` | The cursor goes to the first character of the line that is not white space. |
| `A` | The cursor goes after the last character of the line. |
| `o` | A new empty line opens below the line. The cursor goes to it. |
| `O` | A new empty line opens above the line. The cursor goes to it. |
| `s` | The character under the cursor is deleted. With a count N, N characters of the line are deleted. |
| `S` | The text of the line is deleted. The line stays as an empty line. With a count N, N lines become one empty line. |
| `cc` | The same as `S`. |
| `C` | The text from the cursor to the end of the line is deleted. |

#### Scenario: Append at the end of the line
- **WHEN** the draft is `abc` in normal mode with the cursor on `a`, and the user types `A` and then `d`
- **THEN** the draft is `abcd`

#### Scenario: Open a line below
- **WHEN** the draft is `one` in normal mode and the user types `o` and then `two`
- **THEN** the draft has the lines `one` and `two`

#### Scenario: Change a full line
- **WHEN** the draft has the lines `one` and `two`, the cursor is in `one`, and the user types `cc` and then `new`
- **THEN** the draft has the lines `new` and `two`

### Requirement: Motions
In normal mode, each motion of the motion table SHALL move the cursor as its row says.
In a visual mode a motion SHALL move the cursor end of the selection. After an operator it SHALL give the range.
The last column gives the kind of the motion for an operator.

#### Scenario: Motion table
- **WHEN** the user types a motion of this table in normal mode
- **THEN** the cursor goes to the target of its row

| Keys | Target | Kind |
| --- | --- | --- |
| `h` | One character left. It stops at the start of the line. | exclusive |
| `l` | One character right. It stops on the last character of the line. After an operator it can go past that character. | exclusive |
| `j` | One line down, at the column where a run of `j` and `k` started. In a shorter line, at its end. | linewise |
| `k` | One line up, with the same column rule. | linewise |
| `w` | The start of the next word. With no next word, the end of the draft. | exclusive |
| `W` | The start of the next WORD. With no next WORD, the end of the draft. | exclusive |
| `b` | The start of the word under the cursor. At that start, the start of the word before. | exclusive |
| `B` | The same as `b` with a WORD. | exclusive |
| `e` | The end of the word under the cursor. At that end, the end of the next word. | inclusive |
| `E` | The same as `e` with a WORD. | inclusive |
| `0` | The first character of the line. | exclusive |
| `^` | The first character of the line that is not white space. | exclusive |
| `$` | The last character of the line. With a count N, of the line that is N - 1 lines below. | inclusive |
| `gg` | The first line. With a count N, line N. The cursor goes to the first character that is not white space. | linewise |
| `G` | The last line. With a count N, line N. The cursor goes to the first character that is not white space. | linewise |
| `f<char>` | The next `<char>` in the line. | inclusive |
| `F<char>` | The nearest `<char>` before the cursor in the line. | exclusive |
| `t<char>` | The character before the next `<char>` in the line. | inclusive |
| `T<char>` | The character after the nearest `<char>` before the cursor in the line. | exclusive |
| `;` | The last `f`, `F`, `t` or `T` again, with its character. After `t` or `T` it finds the next `<char>`, not the one beside the cursor. | as that motion |
| `,` | The same as `;` in the opposite direction. | as that motion |
| `%` | The bracket that matches the bracket under the cursor. Without a bracket there, it uses the next bracket of the line. The pairs are `()`, `[]` and `{}`, and pairs nest. | inclusive |

#### Scenario: Find a character
- **WHEN** the draft is `a,b,c` in normal mode with the cursor on `a`, and the user types `f,` and then `;`
- **THEN** the cursor is on the first `,` after `f,`
- **AND** the cursor is on the second `,` after `;`

#### Scenario: Matching bracket
- **WHEN** the draft is `f(a[1], b)` in normal mode with the cursor on `f`, and the user types `%`
- **THEN** the cursor is on the last `)`

#### Scenario: Line number
- **WHEN** the draft has 5 lines in normal mode and the user types `3G`
- **THEN** the cursor is in line 3

### Requirement: Motion that cannot move
A motion with no target SHALL change nothing.
After an operator, such a motion SHALL cancel the operator, and the mode SHALL be normal.
A count that is too large for `j`, `k`, `gg` or `G` SHALL go to the last possible line.

#### Scenario: Character that is not in the line
- **WHEN** the draft is `abc` in normal mode and the user types `dfx`
- **THEN** the draft is `abc`
- **AND** the mode is normal

#### Scenario: Count larger than the draft
- **WHEN** the draft has 3 lines with the cursor in line 1, and the user types `9j`
- **THEN** the cursor is in line 3

### Requirement: History from normal mode
In normal mode with no operator, `k` on the first line SHALL make the history step of `edit.up`.
`j` on the last line SHALL make the history step of `edit.down`.
A count SHALL make that number of steps.

#### Scenario: Older prompt with k
- **WHEN** the history has `first` and then `second`, the draft is empty in normal mode and the user types `k` two times
- **THEN** the draft is `second` after the first key
- **AND** the draft is `first` after the second key

#### Scenario: Operator on the last line
- **WHEN** the draft is the one line `abc` in normal mode and the user types `dj`
- **THEN** the draft is `abc`

### Requirement: Counts
Digits before a command or a motion SHALL make a count that repeats it.
`0` SHALL be a digit of a count only after a different digit. As the first key, `0` SHALL be the motion.
A count before an operator and a count before its motion SHALL multiply.
A count SHALL be at most 9999, which bounds the work of one command. `lott` SHALL ignore more digits.

#### Scenario: Count before a motion
- **WHEN** the draft is `a b c d e` in normal mode with the cursor on `a`, and the user types `3w`
- **THEN** the cursor is on `d`

#### Scenario: Count before a doubled operator
- **WHEN** the draft has the lines `one`, `two` and `three` with the cursor in `one`, and the user types `2dd`
- **THEN** the draft is the one line `three`

#### Scenario: Count inside an operator
- **WHEN** the draft is `a b c d` in normal mode with the cursor on `a`, and the user types `d2w`
- **THEN** the draft is `c d`

#### Scenario: Zero as a motion and as a digit
- **WHEN** the draft is 12 characters `x` in normal mode with the cursor on the last one
- **THEN** `0` moves the cursor to the first character
- **AND** `10l` from the first character moves the cursor to character 11

### Requirement: Commands without a count
A count before `0`, `^`, `%`, `i`, `a`, `I`, `A`, `o` or `O` SHALL have no effect.
A count before a text object SHALL have no effect.

#### Scenario: Count before i
- **WHEN** the draft is empty in normal mode and the user types `3i`, then `ab`, and presses `Esc`
- **THEN** the draft is `ab`

### Requirement: Operators
The operators SHALL be `d` (delete), `c` (change) and `y` (yank).
An operator key in normal mode SHALL start operator-pending mode. The next motion or text object SHALL give the range.
`d` SHALL remove the range. `c` SHALL remove the range and start insert mode. `y` SHALL change no text.
Each operator SHALL put the text of the range in the register.
After `d` and `y`, the mode SHALL be normal and the cursor SHALL be at the start of the range.

#### Scenario: Delete a word
- **WHEN** the draft is `one two three` in normal mode with the cursor on `t` of `two`, and the user types `dw`
- **THEN** the draft is `one three`
- **AND** the register holds `two ` with a space at the end

#### Scenario: Change to the end of a word
- **WHEN** the draft is `one two` in normal mode with the cursor on `o` of `one`, and the user types `ce` and then `1`
- **THEN** the draft is `1 two`
- **AND** the mode is insert

#### Scenario: Yank changes no text
- **WHEN** the draft is `one two` in normal mode with the cursor on `t`, and the user types `y$`
- **THEN** the draft is `one two`
- **AND** the register holds `two`

### Requirement: Key that ends an operator
In operator-pending mode, the valid keys are a motion, a text object, a digit and the same operator. Each other key SHALL cancel the operator.
The cancel SHALL change nothing, and that key SHALL have no other effect.

#### Scenario: Wrong key after an operator
- **WHEN** the draft is `one two` in normal mode and the user types `d` and then `q`
- **THEN** the draft is `one two`
- **AND** the mode is normal

### Requirement: Range of a motion
With an exclusive motion, the range SHALL end before the character where the motion ends.
With an inclusive motion, the range SHALL include that character.
With a linewise motion, the range SHALL be the full lines from the cursor line to the target line.
`c` with a linewise range SHALL leave one empty line for the typed text.

#### Scenario: Inclusive motion
- **WHEN** the draft is `a(b)c` in normal mode with the cursor on `a`, and the user types `df)`
- **THEN** the draft is `c`

#### Scenario: Exclusive motion
- **WHEN** the draft is `abcd` in normal mode with the cursor on `c`, and the user types `d0`
- **THEN** the draft is `cd`

#### Scenario: Linewise motion
- **WHEN** the draft has the lines `one`, `two` and `three` with the cursor in `one`, and the user types `dj`
- **THEN** the draft is the one line `three`

### Requirement: Line forms of the operators
A doubled operator SHALL act on full lines, and the short forms SHALL act as the line form table says.

#### Scenario: Line form table
- **WHEN** the user types the keys of a row of this table in normal mode
- **THEN** the effect is the effect of its row

| Keys | Effect |
| --- | --- |
| `dd` | Deletes the line with its line break. With a count N, N lines. The register is linewise. |
| `cc` | Deletes the text of the line and starts insert mode. With a count N, N lines become one empty line. |
| `yy` | Yanks the line. With a count N, N lines. The register is linewise. |
| `D` | The same as `d$`. |
| `C` | The same as `c$`. |
| `Y` | The same as `yy`. |

#### Scenario: Delete the only line
- **WHEN** the draft is the one line `abc` in normal mode and the user types `dd`
- **THEN** the draft is empty
- **AND** the mode is normal

#### Scenario: Delete to the end of the line
- **WHEN** the draft is `one two` in normal mode with the cursor on the space, and the user types `D`
- **THEN** the draft is `one`

### Requirement: Word motions after an operator
`cw` and `cW` with the cursor on a character that is not white space SHALL act as `ce` and `cE`.
When `w` or `W` after an operator ends in a later line, the range SHALL be shorter. It SHALL end at the end of the line of the last word.

#### Scenario: Change a word keeps the space
- **WHEN** the draft is `one two` in normal mode with the cursor on `o` of `one`, and the user types `cw` and then `1`
- **THEN** the draft is `1 two`

#### Scenario: Delete the last word of a line
- **WHEN** the draft has the lines `one two` and `three` with the cursor on `t` of `two`, and the user types `dw`
- **THEN** the draft has the lines `one ` and `three`

### Requirement: Text objects
Each text object of the text object table SHALL select the range of its row. Text objects SHALL work after an operator and in a visual mode.
An object that starts with `i` SHALL select the inner text. An object that starts with `a` SHALL also select the delimiters or the white space.
With no such object at the cursor, the keys SHALL change nothing, and a pending operator SHALL be cancelled.

#### Scenario: Text object table
- **WHEN** the user types an operator and then the keys of a row of this table
- **THEN** the operator acts on the range of that row

| Keys | Range |
| --- | --- |
| `iw` | The word under the cursor. On white space, the run of white space. |
| `aw` | The word under the cursor and the white space after it. With no white space after it, the white space before it. |
| `iW` | The same as `iw` with a WORD. |
| `aW` | The same as `aw` with a WORD. |
| `i"` | The text between the pair of `"` in the line. |
| `a"` | The pair of `"`, the text between them, and the white space after the pair. With no white space after it, the white space before it. |
| `i'` | The same as `i"` with `'`. |
| `a'` | The same as `a"` with `'`. |
| `` i` `` | The same as `i"` with a backtick. |
| `` a` `` | The same as `a"` with a backtick. |
| `i(`, `i)`, `ib` | The text inside the nearest pair of `(` and `)` around the cursor. |
| `a(`, `a)`, `ab` | That pair of `(` and `)` and the text inside it. |
| `i[`, `i]` | The text inside the nearest pair of `[` and `]` around the cursor. |
| `a[`, `a]` | That pair of `[` and `]` and the text inside it. |
| `i{`, `i}`, `iB` | The text inside the nearest pair of `{` and `}` around the cursor. |
| `a{`, `a}`, `aB` | That pair of `{` and `}` and the text inside it. |
| `i<`, `i>` | The text inside the nearest pair of `<` and `>` around the cursor. |
| `a<`, `a>` | That pair of `<` and `>` and the text inside it. |

#### Scenario: Change inside a word
- **WHEN** the draft is `fix the test` in normal mode with the cursor on `h`, and the user types `ciw` and then `a`
- **THEN** the draft is `fix a test`

#### Scenario: Delete a word with its space
- **WHEN** the draft is `fix the test` in normal mode with the cursor on `h`, and the user types `daw`
- **THEN** the draft is `fix test`

#### Scenario: No bracket around the cursor
- **WHEN** the draft is `plain text` in normal mode and the user types `di(`
- **THEN** the draft is `plain text`
- **AND** the mode is normal

### Requirement: Pairs of text objects
For a quote object, the pair SHALL be in the line of the cursor.
With the cursor before the first quote of the line, the object SHALL use the first pair of the line.
For a bracket object, the pair SHALL be the nearest pair that has the cursor inside it or on it.
Bracket pairs SHALL nest, and a pair SHALL be able to span lines.

#### Scenario: Quote object from before the quote
- **WHEN** the draft is `say "hi there" now` in normal mode with the cursor on `s`, and the user types `di"`
- **THEN** the draft is `say "" now`

#### Scenario: Quote object with its space
- **WHEN** the draft is `say "hi" now` in normal mode with the cursor on `h`, and the user types `da"`
- **THEN** the draft is `say now`

#### Scenario: Nested brackets
- **WHEN** the draft is `f(a, g(b), c)` in normal mode with the cursor on `b`, and the user types `di(`
- **THEN** the draft is `f(a, g(), c)`

#### Scenario: Brackets on two lines
- **WHEN** the draft has the lines `{ a` and `b }` with the cursor on `b`, and the user types `da{`
- **THEN** the draft is empty

### Requirement: Other commands of normal mode
In normal mode, each command of the normal command table SHALL have the effect of its row.
The indent SHALL be 2 spaces, which is the indent of a nested Markdown list.

#### Scenario: Normal command table
- **WHEN** the user types a command of this table in normal mode
- **THEN** the effect is the effect of its row

| Keys | Effect |
| --- | --- |
| `x` | Deletes the character under the cursor. With a count N, N characters of the line. The deleted text goes to the register. |
| `X` | Deletes the character before the cursor. With a count N, N characters of the line. The deleted text goes to the register. |
| `r<char>` | Replaces the character under the cursor with `<char>`. With a count N, replaces N characters. When the line has fewer than N characters from the cursor, it changes nothing. |
| `~` | Changes the case of the character under the cursor and moves one character right. With a count N, N characters. |
| `J` | Joins the line with the next line. The line break and the white space at the start of the next line become one space. With a count N, joins N lines. |
| `p` | Puts the register after the cursor. A linewise register goes below the line. With a count N, N times. |
| `P` | Puts the register before the cursor. A linewise register goes above the line. With a count N, N times. |
| `u` | Runs `edit.undo`. With a count N, N times. |
| `Ctrl+R` | Runs `edit.redo`. With a count N, N times. |
| `.` | Repeats the last change. |
| `>>` | Adds one indent at the start of the line. With a count N, to N lines. |
| `<<` | Removes up to one indent of spaces from the start of the line. With a count N, from N lines. |

#### Scenario: Replace a character
- **WHEN** the draft is `cat` in normal mode with the cursor on `c`, and the user types `rb`
- **THEN** the draft is `bat`
- **AND** the mode is normal

#### Scenario: Change of case
- **WHEN** the draft is `abc` in normal mode with the cursor on `a`, and the user types `2~`
- **THEN** the draft is `ABc`
- **AND** the cursor is on `c`

#### Scenario: Indent and remove the indent
- **WHEN** the draft is `item` in normal mode and the user types `>>` and then `<<`
- **THEN** the draft is `  item` with 2 spaces after `>>`
- **AND** the draft is `item` after `<<`

### Requirement: Join of lines
`J` SHALL add no space when the next line is empty or has only white space.
`J` SHALL add no space when the line ends with white space.
`J` on the last line SHALL change nothing.

#### Scenario: Join two lines
- **WHEN** the draft has the lines `one` and `  two` with the cursor in `one`, and the user types `J`
- **THEN** the draft is the one line `one two`

#### Scenario: Join with an empty line
- **WHEN** the draft has the line `one` and an empty second line with the cursor in `one`, and the user types `J`
- **THEN** the draft is the one line `one`

### Requirement: Register
The vim mode SHALL have one register. The register SHALL be the newest entry of the kill ring of the `composer` capability.
Each command that fills the register SHALL add a new entry to the kill ring.
The register SHALL record if its text is linewise. A kill of a `composer` action SHALL NOT be linewise.
With an empty kill ring, `p` and `P` SHALL change nothing.

#### Scenario: Yank a line and put it
- **WHEN** the draft has the lines `one` and `two` with the cursor in `one`, and the user types `yy` and then `p`
- **THEN** the draft has the lines `one`, `one` and `two`

#### Scenario: Put text that is not linewise
- **WHEN** the draft is `ab` in normal mode with the cursor on `a`, and the user types `yl` and then `p`
- **THEN** the draft is `aab`

#### Scenario: Kill in insert mode and put in normal mode
- **WHEN** the draft is `one two` in insert mode, and the user presses `Ctrl+W`, presses `Esc` and types `P`
- **THEN** the draft contains `two` again

#### Scenario: Yank in normal mode and the yank action
- **WHEN** the draft is `word` in normal mode, and the user types `yiw`, then `A`, and presses `Ctrl+Y`
- **THEN** the draft is `wordword`

### Requirement: Visual modes
`v` in normal mode SHALL start visual mode. `V` in normal mode SHALL start visual line mode.
In visual mode the selection SHALL go from the start character to the character under the cursor. It SHALL include the two ends.
In visual line mode the selection SHALL be the full lines of the two ends.
A text object SHALL set the selection to its range.
The selection SHALL show with the colour roles `selection_background` and `selection_text`. With `ui.colors` `none` it SHALL show in reverse video.

#### Scenario: Select and delete characters
- **WHEN** the draft is `abcdef` in normal mode with the cursor on `b`, and the user types `v`, `l`, `l` and `d`
- **THEN** the draft is `aef`
- **AND** the mode is normal

#### Scenario: Select and yank lines
- **WHEN** the draft has the lines `one`, `two` and `three` with the cursor in `one`, and the user types `V`, `j` and `y`
- **THEN** the register holds the lines `one` and `two` as linewise text
- **AND** the draft does not change

#### Scenario: Text object in visual mode
- **WHEN** the draft is `call(a, b)` in normal mode with the cursor on `a`, and the user types `v`, `i(` and `d`
- **THEN** the draft is `call()`

### Requirement: Commands of the visual modes
In a visual mode, each command of the visual command table SHALL act on the selection as its row says.
After `d`, `x`, `y`, `>`, `<`, `~`, `J` and `p` the mode SHALL be normal. After `c` the mode SHALL be insert.

#### Scenario: Visual command table
- **WHEN** the user types a key of this table in a visual mode
- **THEN** the effect is the effect of its row

| Keys | Effect |
| --- | --- |
| `d`, `x` | Deletes the selection. The deleted text goes to the register. |
| `c` | Deletes the selection and starts insert mode. The deleted text goes to the register. |
| `y` | Yanks the selection. The cursor goes to the start of the selection. |
| `>` | Adds one indent at the start of each line of the selection. |
| `<` | Removes up to one indent of spaces from the start of each line of the selection. |
| `~` | Changes the case of each character of the selection. |
| `J` | Joins the lines of the selection. A selection in one line joins that line with the next line. |
| `p` | Replaces the selection with the register. The replaced text becomes the register. |
| `o` | Moves the cursor to the other end of the selection. The selection stays. |
| `v` | In visual mode, changes to normal mode. In visual line mode, changes to visual mode. |
| `V` | In visual line mode, changes to normal mode. In visual mode, changes to visual line mode. |

#### Scenario: Other end of the selection
- **WHEN** the draft is `abcdef` with the cursor on `c`, and the user types `v`, `l`, `o`, `h` and `d`
- **THEN** the draft is `aef`

#### Scenario: Replace the selection with the register
- **WHEN** the draft is `old new` in normal mode with the cursor on `n`, and the user types `yiw`, `0`, `v`, `e` and `p`
- **THEN** the draft is `new new`
- **AND** the register holds `old`

#### Scenario: Change between the visual modes
- **WHEN** the composer is in visual mode and the user types `V` and then `V`
- **THEN** the mode label is `V-LINE` after the first key
- **AND** the mode label is `NORMAL` after the second key

### Requirement: Submit from the vim mode
The key of `prompt.submit` SHALL run `prompt.submit` in insert mode, in normal mode and in the visual modes.
The key of `prompt.submit` in operator-pending mode SHALL only cancel the operator.

#### Scenario: Enter in normal mode
- **WHEN** the draft is `run the tests` in normal mode and the user presses `Enter`
- **THEN** `lott` sends `session/prompt` with the text `run the tests`

#### Scenario: Enter after an operator
- **WHEN** the draft is `run the tests` in normal mode, and the user types `d` and presses `Enter`
- **THEN** no prompt goes to the agent
- **AND** the draft is `run the tests`

### Requirement: Trigger characters in the vim mode
The trigger characters `/`, `!`, `@` and `?` of the composer SHALL work only in insert mode.
Outside insert mode these four characters SHALL do nothing.

#### Scenario: Slash in normal mode
- **WHEN** the draft is empty in normal mode and the user types `/`
- **THEN** the draft is empty
- **AND** no slash popup shows

#### Scenario: Slash in insert mode
- **WHEN** the draft is empty in insert mode and the user types `/`
- **THEN** the slash popup shows

### Requirement: Popups in the vim mode
A popup SHALL open only from insert mode.
While a popup is open, each key SHALL go to the popup first.
`Esc` SHALL then close the popup and SHALL keep insert mode.

#### Scenario: Esc with an open popup
- **WHEN** the draft is `/co` in insert mode, the slash popup is open and the user presses `Esc`
- **THEN** the popup is closed
- **AND** the mode is insert

### Requirement: Paste outside insert mode
A bracketed paste in normal mode SHALL insert the text before the cursor and SHALL keep normal mode.
A paste in a visual mode SHALL replace the selection, and the mode SHALL then be normal.
A paste in operator-pending mode SHALL first cancel the operator.
The paste rules of the `composer` capability SHALL apply. A paste MUST NOT change the register and MUST NOT run a command.

#### Scenario: Paste in normal mode
- **WHEN** the draft is `ad` in normal mode with the cursor on `d`, and the terminal sends a paste with the text `bc`
- **THEN** the draft is `abcd`
- **AND** the mode is normal

#### Scenario: Pasted text is no command
- **WHEN** the draft is `keep this` in normal mode and the terminal sends a paste with the text `dd`
- **THEN** the draft contains `keep this` and `dd`

### Requirement: Undo steps in the vim mode
With the vim mode, one stay in insert mode SHALL be one edit group. This rule replaces the run rule of the `composer` capability.
A stay SHALL go from the start of insert mode to `Esc` or to a submit.
A command that starts insert mode SHALL be in the group of that stay.
Each other command that changes the draft SHALL be one edit group.

#### Scenario: Undo one stay in insert mode
- **WHEN** the user types `hello`, waits 2 seconds, types ` world`, presses `Esc` and types `u`
- **THEN** the draft is empty

#### Scenario: Undo a change command
- **WHEN** the draft is `one two` in normal mode with the cursor on `o`, and the user types `cw`, `1`, presses `Esc` and types `u`
- **THEN** the draft is `one two`

#### Scenario: Redo
- **WHEN** the draft is `abc` in normal mode, and the user types `x`, `u` and presses `Ctrl+R`
- **THEN** the draft is `bc`

### Requirement: Repeat of the last change
`.` SHALL repeat the last vim command that changed the draft, at the cursor.
The repeat SHALL use the count and the motion or text object of that command. It SHALL also insert the text typed in the stay in insert mode of that command.
A count before `.` SHALL replace the count of that command.
A motion, `y`, `u` and `Ctrl+R` SHALL NOT be a change. With no earlier change, `.` SHALL do nothing.

#### Scenario: Repeat a delete
- **WHEN** the draft is `a b c d` in normal mode with the cursor on `a`, and the user types `dw` and then `.`
- **THEN** the draft is `c d`

#### Scenario: Repeat a change with typed text
- **WHEN** the draft is `x x` in normal mode with the cursor on the first `x`, and the user types `cw`, `yes`, presses `Esc`, types `w` and `.`
- **THEN** the draft is `yes yes`

#### Scenario: New count for a repeat
- **WHEN** the draft is `abcdef` in normal mode with the cursor on `a`, and the user types `x` and then `3.`
- **THEN** the draft is `ef`

### Requirement: Repeat of a visual change
After a change in visual mode, `.` SHALL act on the same number of characters from the cursor.
After a change in visual line mode, `.` SHALL act on the same number of lines from the cursor line.

#### Scenario: Repeat a delete of two characters
- **WHEN** the draft is `abcdef` with the cursor on `a`, and the user types `v`, `l`, `d` and then `.`
- **THEN** the draft is `ef`

### Requirement: Chips and character clusters
Each motion and each command that counts characters SHALL count grapheme clusters.
A chip SHALL count as one character that is a word of its own. A command MUST NOT split a chip.
`r` and `~` SHALL NOT change a chip.
The register SHALL keep a chip as a chip.

#### Scenario: Delete a chip with x
- **WHEN** the draft is `a`, the chip `[Pasted #1 +10 lines]` and `b`, the cursor is on the chip, and the user types `x`
- **THEN** the draft is `ab`

#### Scenario: Put a chip back
- **WHEN** the user deleted the chip `[Pasted #1 +10 lines]` with `x` and then types `P`
- **THEN** the draft has the chip `[Pasted #1 +10 lines]` again

#### Scenario: Wide character
- **WHEN** the draft is `日本語` in normal mode with the cursor on `日`, and the user types `l` and then `x`
- **THEN** the draft is `日語`

### Requirement: Change of the vim setting
A change of `composer.vim` SHALL apply at the next `config.reload`.
The reload SHALL keep the draft and the cursor of each session.
When the vim mode turns on, the mode SHALL be insert. When it turns off, the vim mode label SHALL go.

#### Scenario: Turn the vim mode on with a draft
- **WHEN** the draft is `half done`, and the user sets `composer.vim = true` in the file and runs `config.reload`
- **THEN** the draft is `half done`
- **AND** the top border of the composer shows `INSERT`

#### Scenario: Turn the vim mode off in normal mode
- **WHEN** the composer is in normal mode with the draft `abc`, and the user sets `composer.vim = false` and runs `config.reload`
- **THEN** the draft is `abc`
- **AND** a typed `x` goes into the draft
