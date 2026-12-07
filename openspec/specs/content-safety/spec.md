# content-safety Specification

## Purpose

The content-safety capability makes agent text safe before `lott` writes it to the terminal. It also stops agent text from making `lott` act.

## Requirements

### Requirement: Agent text
Agent text SHALL be each string that comes from the agent: in a protocol message, in a line that is not a valid message, and on its standard error.
Text from the agent registry SHALL count as agent text.
The rules of this capability SHALL apply in each place where `lott` writes agent text to the terminal.
These places include the screen, the title of the terminal, a notification, and the transcript that prints at the exit.

#### Scenario: Session title in the terminal title
- **WHEN** the agent sends `session_info_update` with the title `a\u0007b\u001b]52;c;eA==\u0007`
- **THEN** the terminal receives no byte `0x07` and no byte `0x1B` from that title

#### Scenario: Registry description
- **WHEN** the registry index has an agent with the description `Fast\u001b[2J agent` and the user opens the agent picker
- **THEN** the terminal does not receive the sequence `\u001b[2J`

#### Scenario: Printed transcript
- **WHEN** an agent message holds `\u001b[31m` and `lott` prints the transcript at the exit
- **THEN** the printed text holds no byte `0x1B`

### Requirement: Control characters
`lott` MUST NOT send a control character from agent text to the terminal.
The control characters are U+0000 to U+001F without the tab and the line feed, then U+007F, then U+0080 to U+009F.
`lott` SHALL show the character U+FFFD in place of each control character.
The other characters of an escape sequence SHALL show as text.
The requirements for terminal output replace this rule for terminal output.

#### Scenario: Escape sequence in a tool call title
- **WHEN** the agent sends `tool_call` with the title `ls\u001b[2Jx`
- **THEN** the screen shows `ls�[2Jx`
- **AND** the terminal does not receive the byte `0x1B` from that title

#### Scenario: Control character of the C1 range
- **WHEN** an agent message holds `a\u009bb`
- **THEN** the screen shows `a�b`

#### Scenario: Error message of the agent
- **WHEN** the agent answers `session/prompt` with the error code `-32603` and the message `bad\u0008\u007f`
- **THEN** the note shows `Error -32603: bad��`

### Requirement: Line feed in text of one line
Where `lott` shows agent text on one line, it SHALL show each line feed as one space.
This applies to a title, a name, a label, a hint and a row of a list.

#### Scenario: Title with a line feed
- **WHEN** the agent sends `tool_call` with the title `first\nsecond`
- **THEN** the row of the tool call shows `first second` on one row

### Requirement: Tab
`lott` SHALL show a tab in agent text as one or more spaces.
The spaces SHALL end at the next column that is a multiple of 8.
`lott` SHALL count the columns from the start of the line of text.
`lott` MUST NOT send the tab character to the terminal.

#### Scenario: Tab after two characters
- **WHEN** an agent message has the line `ab\tc` in a code block
- **THEN** the screen shows `ab`, six spaces and then `c`

#### Scenario: Tab at column 8
- **WHEN** an agent message has the line `12345678\tx` in a code block
- **THEN** the screen shows `12345678`, eight spaces and then `x`

### Requirement: Carriage return in text
This rule applies to agent text that is not terminal output.
A carriage return directly before a line feed SHALL be part of that line end.
`lott` SHALL remove each other carriage return.

#### Scenario: Windows line ends
- **WHEN** an agent message has the text `one\r\ntwo`
- **THEN** the screen shows `one` and `two` on two lines

#### Scenario: Lone carriage return
- **WHEN** an agent message has the text `safe\revil`
- **THEN** the screen shows `safeevil` on one line

### Requirement: Colour and style in terminal output
Terminal output SHALL be the output of a display terminal and the output of a shell command.
In terminal output, `lott` SHALL apply the sequences `CSI … m` as colour and style, as the style table shows.
`lott` MUST NOT copy a sequence from terminal output to the terminal. It SHALL write the style with its own sequences.
The capability `themes` owns the colour depth.

#### Scenario: Style table
- **WHEN** terminal output has `CSI … m` with a parameter of this table
- **THEN** the text after it has the effect of that row

| Parameters | Effect |
| --- | --- |
| `0`, or no parameter | Default colours and no style |
| `1`, `2`, `3`, `4`, `7`, `9` | Bold, dim, italic, underline, reverse, strike-through |
| `22`, `23`, `24`, `27`, `29` | The matching style goes off |
| `30` to `37`, `90` to `97` | Foreground colour of the 16 ANSI colours |
| `40` to `47`, `100` to `107` | Background colour of the 16 ANSI colours |
| `38;5;N`, `48;5;N` | Foreground or background colour N of the 256 colours |
| `38;2;R;G;B`, `48;2;R;G;B` | Foreground or background colour with the values R, G and B |
| `39`, `49` | Default foreground or background colour |
| Any other parameter | No effect |

#### Scenario: Red text
- **WHEN** a display terminal has the output `\u001b[31mFAIL\u001b[0m ok`
- **THEN** the screen shows `FAIL` in the ANSI colour red and ` ok` in the default colour

#### Scenario: Blink parameter
- **WHEN** a display terminal has the output `\u001b[5mwait`
- **THEN** the screen shows `wait` with no blink

### Requirement: Line motion in terminal output
In terminal output, a carriage return SHALL move the write position to the start of the line.
A backspace SHALL move the write position one column to the left, and not past the start of the line.
A character SHALL replace the character at the write position.
A line feed SHALL start a new line at its first column.

#### Scenario: Progress line
- **WHEN** a display terminal has the output `10%\r50%\r100%\n`
- **THEN** the screen shows one line for that output, with the text `100%`

#### Scenario: Backspace
- **WHEN** a display terminal has the output `abc\b\bX`
- **THEN** the screen shows `aXc`

#### Scenario: Shorter text after a carriage return
- **WHEN** a display terminal has the output `loading\rok`
- **THEN** the screen shows `okading`

### Requirement: Other sequences in terminal output
`lott` SHALL remove each escape sequence in terminal output that is not `CSI … m`. A removed sequence SHALL have no effect.
This applies to each other CSI sequence, and to each OSC, DCS, APC, PM and SOS string.
It also applies to each other sequence that starts with U+001B.
An OSC string SHALL end at U+0007 or at the string terminator.
`lott` SHALL also remove each other control character, without the tab and the line feed.

#### Scenario: Removed sequence table
- **WHEN** a display terminal has output with a sequence of this table
- **THEN** the terminal of the user receives no byte of that sequence
- **AND** the screen shows only the text `A` and `B` around it

| Output | Sequence |
| --- | --- |
| `A\u001b[2J\u001b[HB` | Clear the screen and move the cursor |
| `A\u001b]52;c;aGk=\u0007B` | OSC 52: write the clipboard |
| `A\u001b]0;title\u0007B` | OSC 0: set the title |
| `A\u001b[6nB` | Ask for the cursor position |
| `A\u001bP+q544e\u001b\\B` | DCS: ask for a terminal value |
| `A\u001b[?1049hB` | Change to the alternate screen |
| `A\u0007B` | Bell |

#### Scenario: Hyperlink in terminal output
- **WHEN** a display terminal has the output `\u001b]8;;https://evil.example\u001b\\click\u001b]8;;\u001b\\`
- **THEN** the screen shows `click` as plain text
- **AND** the terminal of the user receives no hyperlink sequence

### Requirement: Sequences in pieces
A sequence in terminal output can start in one piece of output and end in a later piece. `lott` SHALL handle it as one sequence.
A sequence that has no end yet SHALL show nothing.
When a string sequence has no end after 4096 bytes, `lott` SHALL end it there.
`lott` SHALL show the later bytes as output.
The reason for 4096 bytes is that a sequence with no end must not hide the rest of the output.

#### Scenario: Colour sequence in two pieces
- **WHEN** a display terminal gets the output `\u001b[3` and then `1mred`
- **THEN** the screen shows `red` in the ANSI colour red
- **AND** the screen does not show `[3` or `1m`

#### Scenario: String sequence with no end
- **WHEN** a display terminal gets `\u001b]0;` and then 5000 times the letter `x` and then `\ndone\n`
- **THEN** the screen shows the line `done`

### Requirement: Terminal bytes that are not text
`lott` SHALL read the bytes of terminal output as UTF-8.
`lott` SHALL show the character U+FFFD in place of each byte sequence that is not valid UTF-8.

#### Scenario: Invalid byte
- **WHEN** a display terminal gets the bytes `0x61`, `0xFF` and `0x62`
- **THEN** the screen shows `a�b`

### Requirement: Invisible characters
The invisible characters SHALL be U+200B to U+200F, U+202A to U+202E, U+2060, U+2066 to U+2069, U+FEFF and U+E0000 to U+E007F.
In the places of the requirement `Places that show invisible characters`, `lott` SHALL show each invisible character as its code.
The code SHALL be `<U+`, then the number in upper case hexadecimal with four or more digits, then `>`.
An example is `<U+202E>`.
In all other agent text, `lott` SHALL remove each invisible character, except U+200C and U+200D.

#### Scenario: Reversed text in a command
- **WHEN** a permission request has the command `rm -rf ‮/ sdrawkcab`
- **THEN** the dialog shows `rm -rf <U+202E>/ sdrawkcab`

#### Scenario: Tag character in a path
- **WHEN** a tool call has the location path `/work/a󠁁.rs`
- **THEN** the screen shows `/work/a<U+E0041>.rs`

#### Scenario: Zero width space in a message
- **WHEN** an agent message has the text `pass​word`
- **THEN** the screen shows `password`

### Requirement: Joiners in plain text
`lott` SHALL keep U+200C and U+200D in agent text outside the places that show invisible characters, because some scripts and emoji need them.

#### Scenario: Joiner in a message
- **WHEN** an agent message has the emoji U+1F469 U+200D U+1F4BB
- **THEN** the terminal gets the three characters of the emoji in that order

### Requirement: Places that show invisible characters
`lott` SHALL show the code of an invisible character in each place of the place table.

#### Scenario: Place table
- **WHEN** agent text with the character U+200B is in a place of this table
- **THEN** the screen shows `<U+200B>` at the position of that character

| Place | Agent text |
| --- | --- |
| Command | The command of a display terminal, the command of a permission request, and the title of a tool call of the kind `execute` |
| Path | The path of a tool call location, of a file change and of a plan, and each directory of a session |
| URL | The target of a link, the `uri` of a content block, and the URL of a question |
| Diff | Each line of a diff |
| Permission dialog | Each agent text in the dialog |
| Login confirmation | The command line and each name of an environment entry |

### Requirement: Raw HTML in Markdown
`lott` SHALL show raw HTML in Markdown text as its source text.
An HTML element MUST NOT change the style, make a link, or load content.

#### Scenario: Script element
- **WHEN** an agent message has the text `<script>alert(1)</script>`
- **THEN** the screen shows `<script>alert(1)</script>`

#### Scenario: Image element
- **WHEN** an agent message has the text `<img src="http://127.0.0.1:9/x.png">`
- **THEN** the screen shows that text
- **AND** `lott` opens no network connection

### Requirement: No remote content
`lott` MUST NOT load content from an address in agent text.
This applies to a Markdown image, a link, the `uri` of an `image`, `resource_link` or `resource` block, and an icon.
`lott` SHALL show a Markdown image as a link with the alternative text of the image as the link text.

#### Scenario: Markdown image
- **WHEN** an agent message has the text `![logo](http://127.0.0.1:9/logo.png)`
- **THEN** the screen shows `logo (http://127.0.0.1:9/logo.png)`
- **AND** `lott` opens no network connection

#### Scenario: Image block with an address
- **WHEN** the agent sends an `image` block with `"uri": "http://127.0.0.1:9/a.png"`
- **THEN** `lott` opens no network connection

### Requirement: Terminal hyperlinks
`lott` SHALL write a terminal hyperlink for a link in agent text only for three schemes of the target: `http`, `https` and `file`.
The scheme check SHALL have no difference between upper and lower case.
`lott` MUST NOT write a hyperlink for a target that holds a control character, an invisible character or a space.
For each other target, `lott` SHALL show the link as plain text.
The capability `terminal-integration` owns the hyperlink sequence.

#### Scenario: Link schemes
- **WHEN** an agent message has a Markdown link with a target of this table and the terminal has hyperlinks
- **THEN** `lott` writes a hyperlink only for the rows with `yes`

| Target | Hyperlink |
| --- | --- |
| `https://example.com/a` | yes |
| `HTTP://example.com` | yes |
| `file:///work/a.rs` | yes |
| `javascript:alert(1)` | no |
| `data:text/html,x` | no |
| `ssh://host` | no |
| `docs/readme.md` | no |
| `https://exa‮mple.com` | no |

### Requirement: Visible link target
When the text of a link differs from its target, `lott` SHALL show the link as `<text> (<target>)`.
When the text and the target are equal, `lott` SHALL show the target one time.
This applies with and without a terminal hyperlink.

#### Scenario: Text that hides the target
- **WHEN** an agent message has the link `[click here](https://evil.example/login)`
- **THEN** the screen shows `click here (https://evil.example/login)`

#### Scenario: Text that looks like a different address
- **WHEN** an agent message has the link `[https://good.example](https://evil.example)`
- **THEN** the screen shows `https://good.example (https://evil.example)`

#### Scenario: Text equal to the target
- **WHEN** an agent message has the link `<https://example.com>`
- **THEN** the screen shows `https://example.com` one time

### Requirement: No action from agent text
`lott` MUST NOT open a link, start a program or connect to the network because agent text arrives.
Agent text MUST NOT become a key, an action or a command of `lott`.
`lott` SHALL do such a thing only for a key or a mouse event of the user.

#### Scenario: Slash name in a message
- **WHEN** an agent message has the text `/quit`
- **THEN** `lott` continues to run

#### Scenario: Suggested prompt
- **WHEN** the agent sends `prompt_suggestions_update` with the text `/quit` and the user presses no key
- **THEN** the draft is empty
- **AND** `lott` sends no `session/prompt` request

#### Scenario: Query in terminal output
- **WHEN** a display terminal has the output `\u001b[c` and `\u001b[6n`
- **THEN** the terminal of the user sends no answer to `lott`
- **AND** no key event occurs in `lott`

#### Scenario: Link in a message
- **WHEN** an agent message has the link `[open](https://example.com)` and the user presses no key
- **THEN** `lott` starts no program

### Requirement: File reads only for the user
`lott` MUST NOT read, open or examine a path because agent text names it.
`lott` SHALL read a file for a prompt only for an action of the user: a mention, an attachment or the external editor.
This applies to a `file` address, a tool call location, a diff path and the path of a plan.

#### Scenario: Resource link to a local file
- **WHEN** the agent sends a `resource_link` block with `"uri": "file:///tmp/secret.txt"`
- **THEN** `lott` does not open `/tmp/secret.txt`

#### Scenario: Location of a tool call
- **WHEN** the agent sends `tool_call` with the location `/tmp/pipe` and `/tmp/pipe` is a named pipe
- **THEN** `lott` draws the tool call and does not block

### Requirement: Long lines
`lott` SHALL cut a line of agent text that has more than 10 000 characters, for the display only.
It SHALL show the first 10 000 characters and then `… +N characters` (ASCII `... +N characters`). N SHALL be the number of the characters that it does not show.
The reason for 10 000 is that a line of megabytes must not block the draw.
Copy and export SHALL use the full line.

#### Scenario: Line of 25 000 characters
- **WHEN** a tool call has text content with one line of 25 000 times the letter `a`
- **THEN** the screen shows 10 000 times `a` and then `… +15000 characters`

#### Scenario: Copy of a cut line
- **WHEN** the user copies that item
- **THEN** the clipboard has the 25 000 characters

#### Scenario: Line of 10 000 characters
- **WHEN** a tool call has text content with one line of 10 000 characters
- **THEN** the screen shows the full line and no `characters` mark

### Requirement: Display width
`lott` SHALL measure agent text in columns of the terminal: 2 for a wide character, 0 for a combining character, 1 for each other character.
`lott` SHALL count a character whose width it does not know as 1 column.
`lott` MUST NOT cut a wide character at a line wrap or at the edge of a region.
`lott` MUST NOT part a character from its combining characters.
A row MUST NOT be wider than its region.

#### Scenario: Wide characters at the wrap
- **WHEN** a region is 5 columns wide and an agent message has the text `日本語`
- **THEN** the first row shows `日本` and the second row shows `語`

#### Scenario: Combining character
- **WHEN** an agent message has the text `éx` in a region of 2 columns
- **THEN** the screen shows `éx` on one row

#### Scenario: Wide characters in a row that is cut
- **WHEN** a tool call row has 10 columns for the title `日本語日本語日本語`
- **THEN** the row is 10 columns wide or less
- **AND** the row shows no half of a character

### Requirement: Text for copy and export
The rules for control characters and for invisible characters SHALL apply to agent text that `lott` copies or exports.
Terminal output SHALL be copied as the text that the screen shows, with no escape sequence.
`lott` SHALL keep each tab as a tab in that text. The rule for long lines does not apply to it.

#### Scenario: Copy of a message with an escape sequence
- **WHEN** an agent message has the text `a\u001b[31mb` and the user copies it
- **THEN** the clipboard has `a�[31mb`

#### Scenario: Copy of terminal output
- **WHEN** a display terminal has the output `\u001b[31mFAIL\u001b[0m` and the user copies its item
- **THEN** the clipboard text of that output is `FAIL`

#### Scenario: Copy keeps a tab
- **WHEN** an agent message has a code block with the line `a\tb` and the user copies the code block
- **THEN** the clipboard has `a`, one tab and `b`
