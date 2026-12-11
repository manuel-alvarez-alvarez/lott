# icons Specification

## Purpose

The icons capability owns the icon set of the screen: the meaning of each icon, its Nerd Font form, its Unicode form and its ASCII form, the setting that selects the form, and the detection of the terminals that bundle the Nerd Font symbols.

## Requirements

### Requirement: Icon set
Each icon that `lott` draws SHALL come from the icon table. Each icon SHALL have one meaning.
The icon form in effect SHALL select the column of the table: `nerd`, `unicode` or `ascii`.
The capability that draws an icon owns its place and its colour.
The code points are those of Nerd Fonts 3.5.1, Material Design icons (reason: the user selected the direction Duet, which uses them).

#### Scenario: Icon table
- **WHEN** `lott` draws the icon of a meaning of this table
- **THEN** the cell holds the character of its row, from the column of the icon form in effect

| Meaning | Nerd Font name | Nerd Font code point | Unicode | ASCII |
| --- | --- | --- | --- | --- |
| User message, composer | `nf-md-account_outline` | U+F0013 | `»` | `>` |
| Agent message | `nf-md-robot_outline` | U+F167A | `◇` | `~` |
| Thought | `nf-md-head_lightbulb_outline` | U+F1345 | `∴` | `:` |
| Question of the agent | `nf-md-chat_question_outline` | U+F1739 | `?` | `?` |
| Permission request | `nf-md-shield_key_outline` | U+F0BC5 | `⚑` | `!` |
| Tool kind `read` | `nf-md-file_document_outline` | U+F09EE | `≡` | `r` |
| Tool kind `edit` | `nf-md-pencil_outline` | U+F0CB6 | `✎` | `e` |
| Tool kind `delete` | `nf-md-delete_outline` | U+F09E7 | `⌫` | `d` |
| Tool kind `move` | `nf-md-file_move_outline` | U+F1031 | `⇄` | `m` |
| Tool kind `search` | `nf-md-magnify` | U+F0349 | `⌕` | `s` |
| Tool kind `execute` | `nf-md-console_line` | U+F07B7 | `▷` | `$` |
| Tool kind `fetch` | `nf-md-web` | U+F059F | `⇣` | `f` |
| Mode switch, tool kind `switch_mode` | `nf-md-circle_half_full` | U+F1396 | `◐` | `%` |
| Each other tool kind | `nf-md-wrench_outline` | U+F0BE0 | `•` | `t` |
| Subagent | `nf-md-rhombus_split_outline` | U+F14DD | `◈` | `&` |
| Image | `nf-md-image_outline` | U+F0976 | `▣` | `i` |
| Audio | `nf-md-volume_high` | U+F057E | `♪` | `a` |
| Resource link | `nf-md-open_in_new` | U+F03CC | `↗` | `^` |
| Folded item | `nf-md-chevron_right` | U+F0142 | `▸` | `>` |
| Open item | `nf-md-chevron_down` | U+F0140 | `▾` | `v` |
| Send | `nf-md-send_outline` | U+F1165 | `⏎` | `<` |
| Status `pending` | `nf-md-circle_outline` | U+F0766 | `○` | `o` |
| Status `in progress` | `nf-md-loading` | U+F0772 | `●` | `*` |
| Status `completed` | `nf-md-check_circle_outline` | U+F05E1 | `✓` | `+` |
| Status `failed` | `nf-md-close_circle_outline` | U+F015A | `✗` | `x` |
| Status `cancelled` | `nf-md-cancel` | U+F073A | `⊘` | `-` |
| Status `stopped` | `nf-md-stop_circle_outline` | U+F0667 | `◌` | `.` |
| Status `paused` | `nf-md-pause_circle_outline` | U+F03E6 | `‖` | `=` |
| Installed agent | `nf-md-check_circle` | U+F05E0 | `●` | `*` |

#### Scenario: Agent icon in each form
- **WHEN** the agent sends the message `ok` and the icon form is `nerd`, then `unicode`, then `ascii`
- **THEN** the gutter of the message holds U+F167A, then `◇`, then `~`

#### Scenario: Icons of the new rows
- **WHEN** the icon form is `nerd`, then `unicode`, then `ascii`, and the transcript shows the tool row of a search, a mode switch row and a Subagent item
- **THEN** column 1 of the tool row of the search holds U+F0349, then `⌕`, then `s`
- **AND** column 1 of the mode switch row holds U+F1396, then `◐`, then `%`
- **AND** column 1 of the Subagent item holds U+F14DD, then `◈`, then `&`

#### Scenario: No icon of a run
- **WHEN** a test reads the icon table
- **THEN** the table has no meaning `Run of tool calls`

### Requirement: Icon setting
The setting `ui.icons` SHALL take `auto`, `nerd` or `unicode`. The default SHALL be `auto`.
With `nerd`, the icon form SHALL be `nerd`. With `unicode`, the icon form SHALL be `unicode`.
With `auto`, the requirement `Detection of the Nerd Font symbols` SHALL select the form.
A change of `ui.icons` at `config.reload` SHALL draw the full screen again with the new form.

#### Scenario: Forced Nerd Font icons
- **WHEN** the configuration has `ui.icons = "nerd"` and `TERM_PROGRAM` is `Apple_Terminal`
- **THEN** the icon form is `nerd`

#### Scenario: Forced Unicode icons
- **WHEN** the configuration has `ui.icons = "unicode"` and `TERM_PROGRAM` is `ghostty`
- **THEN** the icon form is `unicode`

#### Scenario: Icon setting at a reload
- **WHEN** the icon form is `unicode`, the user sets `ui.icons = "nerd"` in the file and runs `config.reload`
- **THEN** each icon on the screen has its Nerd Font form

### Requirement: Detection of the Nerd Font symbols
With `ui.icons = "auto"`, the icon form SHALL be `nerd` only when the environment names a terminal that bundles the Nerd Font symbols: Ghostty, kitty or WezTerm.
In each other case the form SHALL be `unicode`.
A program cannot put a font in the terminal. The terminal draws each glyph from its own fonts, so `lott` reads only the environment.

#### Scenario: Detection table
- **WHEN** `ui.icons` is `auto`, `TMUX` is not set, and the environment has the values of a row of this table
- **THEN** the icon form is the form of the row

| Variable | Value | Form |
| --- | --- | --- |
| `TERM_PROGRAM` | `ghostty` | `nerd` |
| `TERM` | `xterm-ghostty` | `nerd` |
| `KITTY_WINDOW_ID` | `1` | `nerd` |
| `TERM` | `xterm-kitty` | `nerd` |
| `TERM_PROGRAM` | `WezTerm` | `nerd` |
| `TERM_PROGRAM` | `iTerm.app` | `unicode` |
| `TERM` | `alacritty` | `unicode` |
| `TERM` | `xterm-256color`, with no other variable of this table | `unicode` |

### Requirement: Icons inside tmux
With `ui.icons = "auto"`, the icon form SHALL be `unicode` when the variable `TMUX` is set or `TERM_PROGRAM` is `tmux`.
This SHALL apply also when a different variable names Ghostty, kitty or WezTerm.
The reason is that tmux can run in a different terminal than the one that started it, and the variables of that first terminal stay.

#### Scenario: kitty variable inside tmux
- **WHEN** `ui.icons` is `auto`, `KITTY_WINDOW_ID` is `1` and `TMUX` is `/tmp/tmux-1000/default,123,0`
- **THEN** the icon form is `unicode`

#### Scenario: Forced icons inside tmux
- **WHEN** `ui.icons` is `nerd` and `TMUX` is set
- **THEN** the icon form is `nerd`

### Requirement: ASCII icons
With `ui.ascii = true`, the icon form SHALL be `ascii` at each value of `ui.icons`.
Each icon SHALL then be a character from U+0020 to U+007E.

#### Scenario: ASCII wins over the icon setting
- **WHEN** the configuration has `ui.ascii = true` and `ui.icons = "nerd"`
- **THEN** the gutter of a user message holds `>`

### Requirement: Width of an icon
`lott` SHALL count each icon as one column, in each form.
The cell after each icon SHALL be a space that `lott` writes.
The reason is that some terminals draw a Nerd Font glyph over two cells. The space gives the glyph room and keeps the next text in its column.

#### Scenario: Space after a gutter icon
- **WHEN** the icon form is `nerd` and the transcript shows an agent message
- **THEN** the cell after the agent icon holds a space
- **AND** the text of the message starts in column 4

### Requirement: No icon in the screen reader mode
The screen reader mode MUST NOT print an icon of the icon table.
The capability `accessibility` owns the labels of that mode.

#### Scenario: Agent message in the screen reader mode
- **WHEN** the user runs `lott --screen-reader -- fake-agent`, `ui.icons` is `nerd`, and the agent sends the message `ok`
- **THEN** the output has the line `Agent:` and the line `ok`
- **AND** the output has no character from U+F0000 to U+FFFFD

### Requirement: Fork icon
The icon of the fork fact SHALL come from the fork icon table, in the column of the icon form in effect.
The capability `session-cursors` owns its place and its colour. The change `revamp-look` adds no row for this meaning.

#### Scenario: Fork icon table
- **WHEN** `lott` draws the fork fact in the icon form of a column
- **THEN** the icon is the character of that column

| Meaning | Nerd Font name | Nerd Font code point | Unicode | ASCII |
| --- | --- | --- | --- | --- |
| Fork point | `nf-md-source_fork` | U+F0617 | `⑂` | `Y` |

#### Scenario: Width of the fork icon
- **WHEN** the fork fact shows in each icon form
- **THEN** the icon takes 1 column
