## MODIFIED Requirements

### Requirement: Colour roles
Each colour and each text style that `lott` draws SHALL come from one role of the role table.
The one exception SHALL be the colour sequences that the capability `content-safety` keeps in command output.
A theme SHALL give each role one colour and zero or more styles. The styles SHALL be `bold`, `dim`, `italic`, `underline` and `reverse`.

#### Scenario: Role table
- **WHEN** `lott` draws a part of the screen
- **THEN** its colour is the colour of a role of this table, used for the meaning of the row

| Role | Meaning |
| --- | --- |
| `text` | Normal text |
| `text_dim` | Text of less weight: hints, times, facts and folded lines |
| `accent` | The marks of the active part: the spinner, the selection bar and the headings of a sheet |
| `user` | The text and the icon of a user message, and the key of a hint |
| `user_background` | The plane of a user message and of a queued prompt |
| `agent` | The text of an agent message |
| `thought` | The text and the icon of a thought |
| `success` | A good result, such as a completed tool call |
| `warning` | A state that needs care, such as a warning notice, a warning note or a high context use |
| `error` | A failure, such as a failed tool call or an error note |
| `info` | A neutral notice or an information note |
| `border` | A rule of a region that does not have the keys |
| `border_focus` | The rule, the icon and the send icon of the composer while it has the keys |
| `selection_background` | The background of the selected row or of selected text |
| `selection_text` | The text of the selected row or of selected text |
| `match_background` | The background of a search match |
| `match_current_background` | The background of the current search match |
| `diff_added` | The text of an added line |
| `diff_removed` | The text of a removed line |
| `diff_added_background` | The background of an added line |
| `diff_removed_background` | The background of a removed line |
| `diff_added_word_background` | The background of the added words of a changed line |
| `diff_removed_word_background` | The background of the removed words of a changed line |
| `diff_context` | The text of a diff line without a change |
| `mode_default` | The mode name while the session has its default mode |
| `mode_other` | The mode name while the session has a different mode |
| `shell` | A shell command of the user and its mark |
| `code_background` | The background of a code block |
| `link` | A link |
| `syntax_keyword` | A keyword in code |
| `syntax_string` | A string in code |
| `syntax_comment` | A comment in code |
| `syntax_number` | A number in code |
| `syntax_type` | A type name in code |
| `syntax_function` | A function name in code |
| `syntax_constant` | A constant in code |
| `syntax_operator` | An operator in code |
| `syntax_punctuation` | Punctuation in code |
| `canvas_background` | The base plane that `lott` paints under each cell |
| `thought_background` | The card of a thought |
| `attention` | The bar, the icon and the option keys of a request, and the run row that waits for the user |
| `attention_background` | The band of a request |
| `avatar` | The agent icon |
| `gutter` | A gutter icon that has no role of its own |
| `tool_text` | The words of a run row and of a tool row |

#### Scenario: Custom colour reaches the screen
- **WHEN** a custom theme sets `error = "#ff00ff"` and a tool call fails
- **THEN** the status icon of the tool call has the colour `#ff00ff`

### Requirement: Built-in themes
`lott` SHALL have the built-in themes `duet`, `terminal`, `dark`, `light`, `dark-colorblind` and `light-colorblind`.
With no `ui.theme`, the theme SHALL be `duet` at the colour depth `truecolor`, and `terminal` at each other depth.
The reason is that the look of `duet` needs its own RGB canvas. A terminal with fewer colours keeps the colours of its user.
Each built-in theme SHALL define each role of the role table.

#### Scenario: Default theme
- **WHEN** the configuration does not set `ui.theme` and the colour depth is `16`
- **THEN** `lott` uses the theme `terminal`

#### Scenario: Default theme on a truecolor terminal
- **WHEN** the configuration does not set `ui.theme` and the colour depth is `truecolor`
- **THEN** `lott` uses the theme `duet`

#### Scenario: Default theme at 256 colours
- **WHEN** the configuration does not set `ui.theme` and the colour depth is `256`
- **THEN** `lott` uses the theme `terminal`

#### Scenario: Complete built-in themes
- **WHEN** a test reads each of the six built-in themes
- **THEN** each role of the role table has a value in each theme

### Requirement: Role values of the terminal theme
The theme `terminal` SHALL give each role the value of the terminal theme table.
A background role with the value `default` SHALL set no background.
On `match_background` and on `match_current_background`, the theme `terminal` SHALL draw the text in `black`.

#### Scenario: Terminal theme table
- **WHEN** `ui.theme` is `terminal`
- **THEN** each role has the value of its row, from the column of the background in effect

| Role | Dark background | Light background |
| --- | --- | --- |
| `text` | `default` | `default` |
| `text_dim` | `default dim` | `default dim` |
| `accent` | `cyan` | `cyan` |
| `user` | `default bold` | `default bold` |
| `user_background` | `bright_black` | `white` |
| `agent` | `default` | `default` |
| `thought` | `default dim italic` | `default dim italic` |
| `success` | `green` | `green` |
| `warning` | `yellow` | `yellow` |
| `error` | `red` | `red` |
| `info` | `blue` | `blue` |
| `border` | `default dim` | `default dim` |
| `border_focus` | `cyan` | `cyan` |
| `selection_background` | `default reverse` | `default reverse` |
| `selection_text` | `default` | `default` |
| `match_background` | `yellow` | `yellow` |
| `match_current_background` | `cyan` | `cyan` |
| `diff_added` | `green` | `green` |
| `diff_removed` | `red` | `red` |
| `diff_added_background` | `default` | `default` |
| `diff_removed_background` | `default` | `default` |
| `diff_added_word_background` | `default reverse` | `default reverse` |
| `diff_removed_word_background` | `default reverse` | `default reverse` |
| `diff_context` | `default dim` | `default dim` |
| `mode_default` | `default dim` | `default dim` |
| `mode_other` | `yellow` | `yellow` |
| `shell` | `magenta` | `magenta` |
| `code_background` | `default` | `default` |
| `link` | `cyan underline` | `cyan underline` |
| `syntax_keyword` | `bright_magenta` | `magenta` |
| `syntax_string` | `bright_green` | `green` |
| `syntax_comment` | `default dim italic` | `default dim italic` |
| `syntax_number` | `bright_cyan` | `cyan` |
| `syntax_type` | `bright_yellow` | `yellow` |
| `syntax_function` | `bright_blue` | `blue` |
| `syntax_constant` | `bright_cyan` | `cyan` |
| `syntax_operator` | `default` | `default` |
| `syntax_punctuation` | `default dim` | `default dim` |
| `canvas_background` | `default` | `default` |
| `thought_background` | `default` | `default` |
| `attention` | `yellow bold` | `yellow bold` |
| `attention_background` | `default` | `default` |
| `avatar` | `cyan bold` | `cyan bold` |
| `gutter` | `default dim` | `default dim` |
| `tool_text` | `default dim` | `default dim` |

#### Scenario: Added line in the terminal theme
- **WHEN** `ui.theme` is `terminal` and the screen shows an added diff line
- **THEN** the line has the ANSI colour green as its foreground
- **AND** the line has the default background

#### Scenario: Search match in the terminal theme
- **WHEN** `ui.theme` is `terminal` and the viewer shows a search match that is not the current match
- **THEN** the match has the ANSI colour black on the ANSI colour yellow

### Requirement: Fixed themes
The themes `dark`, `light`, `dark-colorblind` and `light-colorblind` SHALL give each role a fixed RGB colour, with the exceptions of `New roles in the fixed themes`.
The reference background SHALL be `#1e1e1e` for the two dark themes (reason: a common dark background) and `#ffffff` for the two light themes.
In a fixed theme, each pair of the contrast pair table SHALL need no correction: its ratio is 4.5 to 1 or more.
A fixed theme MUST NOT change with the background that `lott` finds.

#### Scenario: Fixed values
- **WHEN** a test reads the theme `dark` and the theme `light`
- **THEN** each role that is not `canvas_background`, `thought_background` or `attention_background` has one RGB value in each theme
- **AND** each pair of the contrast pair table has a ratio of 4.5 or more

#### Scenario: Fixed theme on a light terminal
- **WHEN** `ui.theme` is `dark` and the terminal reports the background `#ffffff`
- **THEN** each role has the same colour as with the reported background `#000000`

### Requirement: Theme setting
The setting `ui.theme` SHALL name a built-in theme or a custom theme.
For a name that no theme has, `lott` SHALL use the default theme of the requirement `Built-in themes`. It SHALL write the note `Unknown theme <name>. Using <default>.`, with the name of that default theme.
A theme that the configuration names SHALL win over the default at each colour depth.

#### Scenario: Built-in theme by name
- **WHEN** the configuration has `ui.theme = "light-colorblind"`
- **THEN** `lott` uses the theme `light-colorblind`

#### Scenario: Unknown theme
- **WHEN** the colour depth is `16`, the configuration has `ui.theme = "solar"` and no file `themes/solar.toml` exists
- **THEN** a note shows `Unknown theme solar. Using terminal.`
- **AND** `lott` uses the theme `terminal`

#### Scenario: Unknown theme on a truecolor terminal
- **WHEN** the colour depth is `truecolor`, the configuration has `ui.theme = "solar"` and no file `themes/solar.toml` exists
- **THEN** a note shows `Unknown theme solar. Using duet.`
- **AND** `lott` uses the theme `duet`

#### Scenario: Terminal theme on a truecolor terminal
- **WHEN** the colour depth is `truecolor` and the configuration has `ui.theme = "terminal"`
- **THEN** `lott` uses the theme `terminal`
- **AND** the terminal receives no RGB colour sequence

#### Scenario: Duet theme on a 16-colour terminal
- **WHEN** the colour depth is `16` and the configuration has `ui.theme = "duet"`
- **THEN** `lott` uses the theme `duet` with its 16-colour values

### Requirement: Use of the background
For the theme `terminal`, the background SHALL select the column of the terminal theme table. The same SHALL apply to a custom theme with the base `terminal`.
The background SHALL also select the reference background of such a custom theme: `#1e1e1e` for `dark`, `#ffffff` for `light`.
The requirement `Variant of the Duet theme` gives the use of the background for `duet`.
The background MUST NOT change a role of a fixed theme or of a custom theme with a fixed base.

#### Scenario: Tint on a light terminal
- **WHEN** `ui.theme` is `terminal` and the background is `light`
- **THEN** `user_background` is the ANSI colour white
- **AND** `syntax_keyword` is the ANSI colour magenta

#### Scenario: Tint on a dark terminal
- **WHEN** `ui.theme` is `terminal` and the background is `dark`
- **THEN** `user_background` is the ANSI colour bright black
- **AND** `syntax_keyword` is the ANSI colour bright magenta

### Requirement: Contrast
For a fixed theme, for the theme `duet` and for a custom theme, `lott` SHALL check each pair of the contrast pair table.
A pair SHALL count only when its two colours are RGB values or indexes above 15.
The reference background SHALL be the one of the base of the theme. For `duet`, it SHALL be the canvas of the variant in effect.
Each such pair SHALL show with a contrast ratio of 4.5 to 1 or more. The ratio SHALL be the contrast ratio of WCAG.

#### Scenario: Contrast pair table
- **WHEN** a theme gives RGB values to the two parts of a pair of this table
- **THEN** the text that `lott` draws on that background has a contrast ratio of 4.5 or more

| Text role | Background |
| --- | --- |
| Each role that is not a background role | The reference background |
| `user` | `user_background` |
| `selection_text` and `text_dim` | `selection_background` |
| `text` | `match_background` and `match_current_background` |
| `diff_added` | `diff_added_background` and `diff_added_word_background` |
| `diff_removed` | `diff_removed_background` and `diff_removed_word_background` |
| `text` and each syntax role | `code_background` |
| `thought` | `thought_background` |
| `text`, `text_dim`, `user` and `attention` | `attention_background` |

#### Scenario: Text that has sufficient contrast
- **WHEN** a custom theme with the base `dark` sets `accent = "#00aaff"`
- **THEN** `lott` draws `accent` as `#00aaff`

#### Scenario: Duet needs no correction
- **WHEN** a test reads the dark and the light values of the theme `duet`
- **THEN** each pair of the contrast pair table has a ratio of 4.5 or more against the canvas of its variant

### Requirement: Life of a theme choice
A theme that the user sets with `theme.pick` SHALL stay until `lott` exits or until `config.reload` reads a changed `ui.theme`.
After each theme that the user sets, a footer message SHALL show `Set ui.theme = "<name>" in the configuration to keep it`.
`lott` MUST NOT write the theme to the configuration file.

#### Scenario: Next run
- **WHEN** the colour depth is `16`, the configuration has no `ui.theme`, the user sets the theme `light`, quits, and starts `lott` again
- **THEN** `lott` uses the theme `terminal`
- **AND** the configuration file has the same bytes as before

### Requirement: Faults of a custom theme
`lott` SHALL ignore an entry with an unknown role. For a colour value that is not valid, the role SHALL have the value of the base.
For each such entry, `lott` SHALL write a note with the file, the key and the cause.
For an unknown `base`, `lott` SHALL use the base `terminal` and SHALL write a note.
A file that is not valid TOML SHALL give no theme: `lott` SHALL write a note with the file and the line, and use the default theme of `Built-in themes`.
All other entries SHALL apply.

#### Scenario: Bad colour
- **WHEN** the file `themes/sea.toml` has `accent = "#00aaff"` and `error = "redd"`
- **THEN** a note shows `themes/sea.toml: error: not a colour: redd`
- **AND** `error` has the value of the base
- **AND** `accent` has the colour `#00aaff`

#### Scenario: Unknown role
- **WHEN** the file `themes/sea.toml` has `sparkle = "#ffffff"`
- **THEN** a note shows `themes/sea.toml: unknown role sparkle`

#### Scenario: Broken theme file
- **WHEN** the colour depth is `16`, `ui.theme` is `sea` and line 2 of `themes/sea.toml` is `[colors`
- **THEN** a note shows `themes/sea.toml` and `line 2`
- **AND** `lott` uses the theme `terminal`

#### Scenario: Broken theme file on a truecolor terminal
- **WHEN** the colour depth is `truecolor`, `ui.theme` is `sea` and line 2 of `themes/sea.toml` is `[colors`
- **THEN** a note shows `themes/sea.toml` and `line 2`
- **AND** `lott` uses the theme `duet`

## ADDED Requirements

### Requirement: Duet theme
The theme `duet` SHALL give each role the value of its swatch in the Duet table, from the column of the background in effect.
At the colour depth `truecolor` and `256`, `duet` SHALL use the RGB columns. The rule `Colours at a lower depth` applies at `256`.
The styles of the Duet style table SHALL apply at each depth.
The values come from the direction Duet that the user selected.

#### Scenario: Duet table
- **WHEN** `ui.theme` is `duet` and the colour depth is `truecolor`
- **THEN** each role of a row has the RGB value of that row, from the column of the background in effect

| Swatch | Dark | Light | Roles |
| --- | --- | --- | --- |
| `canvas` | `#111214` | `#fcfcfb` | `canvas_background` |
| `fg` | `#e4e6e9` | `#1b1d20` | `text`, `agent`, `syntax_operator` |
| `strong` | `#ffffff` | `#000000` | `user`, `selection_text` |
| `thought` | `#bcc1c8` | `#454a52` | `thought` |
| `dim` | `#90959d` | `#5e636b` | `text_dim`, `diff_context`, `mode_default`, `syntax_comment`, `syntax_punctuation`, `border`, `gutter`, `tool_text` |
| `jade` | `#3fd6a0` | `#0a7350` | `accent`, `border_focus`, `avatar` |
| `amber` | `#ffb02e` | `#8a5300` | `attention`, `warning`, `mode_other` |
| `user_bg` | `#1f2227` | `#eef0f2` | `user_background` |
| `thought_bg` | `#18191c` | `#f3f4f5` | `thought_background` |
| `attn_bg` | `#201a10` | `#fff5e3` | `attention_background` |
| `sel_bg` | `#24272c` | `#e9ebee` | `selection_background` |
| `green` | `#7fd896` | `#1d6b35` | `success` |
| `red` | `#f58a84` | `#a8302b` | `error` |
| `info` | `#8fc0ef` | `#235f96` | `info`, `link`, `syntax_function` |
| `match_bg` | `#4f4318` | `#f5e3a3` | `match_background` |
| `match_cur_bg` | `#15573f` | `#a8e8cf` | `match_current_background` |
| `add` | `#9ae0ad` | `#1f6436` | `diff_added` |
| `del` | `#f5a3a3` | `#9b2a2e` | `diff_removed` |
| `add_bg` | `#15281d` | `#e7f4ea` | `diff_added_background` |
| `del_bg` | `#2f1a1c` | `#fbeaea` | `diff_removed_background` |
| `add_word` | `#234a32` | `#c9e9d1` | `diff_added_word_background` |
| `del_word` | `#552a2d` | `#f3cfd0` | `diff_removed_word_background` |
| `code_bg` | `#18191c` | `#f3f4f5` | `code_background` |
| `kw` | `#c9b2f5` | `#5e3fa3` | `syntax_keyword`, `shell` |
| `str` | `#a9d6a0` | `#2d6a1b` | `syntax_string` |
| `num` | `#e9c48a` | `#6e5220` | `syntax_number`, `syntax_constant` |
| `type` | `#8fd9c4` | `#0d6650` | `syntax_type` |

#### Scenario: Duet style table
- **WHEN** `ui.theme` is `duet`
- **THEN** each role of this table has the styles of its row, and each other role has no style

| Role | Styles |
| --- | --- |
| `accent` | `bold` |
| `border_focus` | `bold` |
| `avatar` | `bold` |
| `attention` | `bold` |
| `thought` | `italic` |
| `link` | `underline` |

### Requirement: Variant of the Duet theme
For the theme `duet`, and for a custom theme with the base `duet`, the background SHALL select the dark or the light values of the Duet tables.
The reference background of a custom theme with the base `duet` SHALL be the canvas of that variant.

#### Scenario: Duet on a light terminal
- **WHEN** `ui.theme` is `duet`, the colour depth is `truecolor` and the background is `light`
- **THEN** `canvas_background` is `#fcfcfb`
- **AND** `avatar` is `#0a7350`

#### Scenario: Duet on a dark terminal
- **WHEN** `ui.theme` is `duet`, the colour depth is `truecolor` and the background is `dark`
- **THEN** `canvas_background` is `#111214`
- **AND** `avatar` is `#3fd6a0`

### Requirement: Duet at 16 colours
At the colour depth `16`, the theme `duet` SHALL give each swatch the value of the Duet 16-colour table, from the column of the background in effect.
On `match_background` and on `match_current_background`, `duet` SHALL then draw the text in `black`.
The structure of the screen SHALL stay the same at this depth: gutter, planes, bands and sheets. A plane with the value `default` SHALL keep its icon and its words.

#### Scenario: Duet 16-colour table
- **WHEN** `ui.theme` is `duet` and the colour depth is `16`
- **THEN** each swatch of the Duet table has the value of its row, from the column of the background in effect

| Swatch | Dark background | Light background |
| --- | --- | --- |
| `canvas` | `default` | `default` |
| `fg` | `default` | `default` |
| `strong` | `default bold` | `default bold` |
| `thought` | `default` | `default` |
| `dim` | `default dim` | `default dim` |
| `jade` | `bright_green` | `green` |
| `amber` | `yellow` | `yellow` |
| `user_bg` | `bright_black` | `white` |
| `thought_bg` | `default` | `default` |
| `attn_bg` | `default` | `default` |
| `sel_bg` | `bright_black` | `white` |
| `green` | `green` | `green` |
| `red` | `red` | `red` |
| `info` | `blue` | `blue` |
| `match_bg` | `yellow` | `yellow` |
| `match_cur_bg` | `green` | `green` |
| `add` | `green` | `green` |
| `del` | `red` | `red` |
| `add_bg` | `default` | `default` |
| `del_bg` | `default` | `default` |
| `add_word` | `default reverse` | `default reverse` |
| `del_word` | `default reverse` | `default reverse` |
| `code_bg` | `default` | `default` |
| `kw` | `magenta` | `magenta` |
| `str` | `green` | `green` |
| `num` | `yellow` | `yellow` |
| `type` | `cyan` | `cyan` |

#### Scenario: No RGB at 16 colours
- **WHEN** `ui.theme` is `duet`, the colour depth is `16`, and the screen shows a user message, a thought and a permission band
- **THEN** the terminal receives no sequence that starts with `CSI 38 ; 2`, `CSI 48 ; 2`, `CSI 38 ; 5` or `CSI 48 ; 5`
- **AND** the screen shows the user icon, the thought icon and the bar of the band

### Requirement: New roles in the fixed themes
In the themes `dark`, `light`, `dark-colorblind` and `light-colorblind`, each role of the new role table SHALL have the value of its row, from the same theme.
The three background roles SHALL be `default`, because these themes paint no canvas.

#### Scenario: New role table
- **WHEN** `ui.theme` is one of the four fixed themes
- **THEN** each role of this table has the value of the role or the value of its row

| Role | Value |
| --- | --- |
| `canvas_background` | `default` |
| `thought_background` | `default` |
| `attention_background` | `default` |
| `attention` | The value of `warning` |
| `avatar` | The value of `accent` |
| `gutter` | The value of `text_dim` |
| `tool_text` | The value of `text_dim` |

### Requirement: Canvas
When `canvas_background` is not `default`, `lott` SHALL paint each cell of the full screen UI on `canvas_background`.
A cell with a different background role SHALL have that role. The canvas SHALL also fill the cells that hold no character.
At the colour depth `none`, `lott` SHALL paint no canvas.

#### Scenario: Empty rows on the canvas
- **WHEN** `ui.theme` is `duet`, the colour depth is `truecolor`, the background is `dark` and the transcript has empty rows
- **THEN** each cell of those rows has the background `#111214`

#### Scenario: Terminal theme paints no canvas
- **WHEN** `ui.theme` is `terminal` and the screen shows an idle session
- **THEN** the terminal receives no SGR background parameter for an empty cell
