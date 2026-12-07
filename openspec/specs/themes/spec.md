# themes Specification

## Purpose

The themes capability gives each colour of the screen a named role and a theme that sets it. It owns the built-in themes, the custom theme files, the colour depth, the background rule, the contrast rule and the theme picker.

## Requirements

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
With no `ui.theme`, the theme SHALL be `terminal` at each colour depth.
The reason is that the user prefers the colours of the terminal. The theme `duet` stays a choice through `ui.theme` and the theme picker.
Each built-in theme SHALL define each role of the role table.

#### Scenario: Default theme
- **WHEN** the configuration does not set `ui.theme` and the colour depth is `16`
- **THEN** `lott` uses the theme `terminal`

#### Scenario: Default theme on a truecolor terminal
- **WHEN** the configuration does not set `ui.theme` and the colour depth is `truecolor`
- **THEN** `lott` uses the theme `terminal`

#### Scenario: Default theme at 256 colours
- **WHEN** the configuration does not set `ui.theme` and the colour depth is `256`
- **THEN** `lott` uses the theme `terminal`

#### Scenario: Complete built-in themes
- **WHEN** a test reads each of the six built-in themes
- **THEN** each role of the role table has a value in each theme

### Requirement: Colours of the terminal theme
The theme `terminal` SHALL use only the default foreground, the default background and the 16 ANSI colours.
It SHALL use the styles `bold`, `dim`, `italic`, `underline` and `reverse`.
With the theme `terminal`, `lott` MUST NOT write an RGB colour sequence or a 256-colour sequence. This SHALL apply at each value of `ui.colors`.

#### Scenario: No RGB with true colour
- **WHEN** `ui.theme` is `terminal`, `ui.colors` is `truecolor`, and the screen shows a diff, a code block and a selected row
- **THEN** the terminal receives no sequence that starts with `CSI 38 ; 2`, `CSI 48 ; 2`, `CSI 38 ; 5` or `CSI 48 ; 5`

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

### Requirement: Colour-blind themes
The two colour-blind themes MUST NOT use a red hue against a green hue for two roles with opposite meanings.
In these themes, `diff_added`, `success` and the two added backgrounds SHALL have a blue hue: 190 to 250 degrees of the HSL colour circle.
`diff_removed`, `error` and the two removed backgrounds SHALL have an orange hue: 15 to 45 degrees.

#### Scenario: Hues of the colour-blind themes
- **WHEN** a test reads `dark-colorblind` and `light-colorblind`
- **THEN** the hue of `diff_added`, `diff_added_background`, `diff_added_word_background` and `success` is from 190 to 250 degrees
- **AND** the hue of `diff_removed`, `diff_removed_background`, `diff_removed_word_background` and `error` is from 15 to 45 degrees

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
- **THEN** a note shows `Unknown theme solar. Using terminal.`
- **AND** `lott` uses the theme `terminal`

#### Scenario: Terminal theme on a truecolor terminal
- **WHEN** the colour depth is `truecolor` and the configuration has `ui.theme = "terminal"`
- **THEN** `lott` uses the theme `terminal`
- **AND** the terminal receives no RGB colour sequence

#### Scenario: Duet theme on a 16-colour terminal
- **WHEN** the colour depth is `16` and the configuration has `ui.theme = "duet"`
- **THEN** `lott` uses the theme `duet` with its 16-colour values

#### Scenario: Duet theme on a truecolor terminal
- **WHEN** the colour depth is `truecolor` and the configuration has `ui.theme = "duet"`
- **THEN** `lott` uses the theme `duet`

### Requirement: Custom theme files
A custom theme SHALL be a file `themes/<name>.toml` in the directory of the configuration file.
The name SHALL match `^[a-z][a-z0-9-]*$`. `lott` SHALL ignore a file with a different name.
`lott` SHALL ignore a custom theme that has the name of a built-in theme, and SHALL write the note `themes/<name>.toml: a built-in theme has this name`.
`lott` SHALL read the theme files at the start, at `config.reload` and each time the theme picker opens.

#### Scenario: Theme beside the configuration file
- **WHEN** the configuration file is `/home/u/.config/lott/config.toml` with `ui.theme = "sea"`, and `/home/u/.config/lott/themes/sea.toml` exists
- **THEN** `lott` uses the theme `sea`

#### Scenario: Name of a built-in theme
- **WHEN** the file `themes/dark.toml` exists and sets `text = "#ff0000"`
- **THEN** a note shows `themes/dark.toml: a built-in theme has this name`
- **AND** the theme `dark` has its built-in colour for `text`

#### Scenario: New file while lott runs
- **WHEN** the user adds the file `themes/sea.toml` while `lott` runs and then opens the theme picker
- **THEN** the theme picker has the row `sea`

### Requirement: Custom theme format
A custom theme file SHALL be a TOML file with the key `base` and the table `[colors]`.
`base` SHALL name a built-in theme. Without `base`, the base SHALL be `terminal`.
Each entry of `[colors]` SHALL have a role as its key and a colour value as its value.
A role that the file does not set SHALL have the value of the base.

#### Scenario: One role on a base
- **WHEN** the file `themes/sea.toml` has `base = "dark"` and `[colors]` with `accent = "#00aaff"`
- **THEN** the theme `sea` has the colour `#00aaff` for `accent`
- **AND** each other role has the value of the theme `dark`

#### Scenario: No base
- **WHEN** the file `themes/plain.toml` has only `[colors]` with `accent = "magenta"`
- **THEN** each other role has the value of the theme `terminal`

### Requirement: Colour values
A colour value SHALL be a colour and then zero or more style words, with one space between them.
A colour SHALL be `#rrggbb`, `#rgb`, an ANSI name, `default`, or an index from `0` to `255`.
The ANSI names SHALL be `black`, `red`, `green`, `yellow`, `blue`, `magenta`, `cyan` and `white`, also with `bright_` before each.
The style words SHALL be `bold`, `dim`, `italic`, `underline` and `reverse`.
The value SHALL be a TOML string. An index without a style SHALL also be a TOML integer.

#### Scenario: Colour value table
- **WHEN** a custom theme has a value of this table for a role
- **THEN** the role has the colour and the styles of the row

| Value | Colour | Styles |
| --- | --- | --- |
| `"#ff8800 bold"` | RGB 255, 136, 0 | bold |
| `"#f80"` | RGB 255, 136, 0 | none |
| `"bright_red"` | ANSI colour 9 | none |
| `"default dim italic"` | The default colour | dim and italic |
| `"214 underline"` | Colour 214 of the 256-colour palette | underline |
| `214` | Colour 214 of the 256-colour palette | none |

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
- **AND** `lott` uses the theme `terminal`

### Requirement: Background
`lott` SHALL find one background, `dark` or `light`, at the start.
With `ui.background` `dark` or `light`, the background SHALL be that value.
With `auto`, `lott` SHALL use the colour that the terminal reported: `light` when its relative luminance is more than 0.5, and `dark` if not.
With no report, `lott` SHALL read the last field of the variable `COLORFGBG`: `7` and `9` to `15` give `light`, each other number gives `dark`.
With no usable variable, the background SHALL be `dark`.

#### Scenario: Background table
- **WHEN** `ui.background` is `auto` and the sources have the values of a row of this table
- **THEN** the background is the result of the row

| Report of the terminal | `COLORFGBG` | Result |
| --- | --- | --- |
| `rgb:ffff/ffff/ffff` | `15;0` | `light` |
| `rgb:1e1e/1e1e/1e1e` | not set | `dark` |
| none | `0;15` | `light` |
| none | `15;0` | `dark` |
| none | `0;default;7` | `light` |
| none | `x` | `dark` |
| none | not set | `dark` |

#### Scenario: Setting wins over the terminal
- **WHEN** `ui.background` is `light` and the terminal reports `rgb:0000/0000/0000`
- **THEN** the background is `light`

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

### Requirement: Colour depth
The setting `ui.colors` SHALL set the colour depth: `truecolor`, `256`, `16` or `none`.
With `auto`, the depth SHALL be `truecolor` when the variable `COLORTERM` is `truecolor` or `24bit`.
If not, it SHALL be `256` when the variable `TERM` contains `256color`. If not, it SHALL be `16`.

#### Scenario: Colour depth table
- **WHEN** `ui.colors` is `auto` and the variables have the values of a row of this table
- **THEN** the colour depth is the depth of the row

| `COLORTERM` | `TERM` | Depth |
| --- | --- | --- |
| `truecolor` | `xterm-256color` | `truecolor` |
| `24bit` | `xterm` | `truecolor` |
| not set | `xterm-256color` | `256` |
| `yes` | `screen-256color` | `256` |
| not set | `xterm` | `16` |

#### Scenario: Setting wins over the variables
- **WHEN** `ui.colors` is `16` and `COLORTERM` is `truecolor`
- **THEN** the colour depth is `16`

### Requirement: Colours at a lower depth
At the depth `truecolor`, `lott` SHALL write an RGB colour as a 24-bit sequence.
At the depth `256`, `lott` SHALL write an RGB colour as the nearest of the palette colours 16 to 255.
At the depth `16`, `lott` SHALL write an RGB colour as the nearest of the 16 ANSI colours. The same SHALL apply to an index above 15.
For this rule, the 16 ANSI colours SHALL have the default values of xterm.
An ANSI name and `default` SHALL stay the same at each depth.

#### Scenario: Red at each depth
- **WHEN** a role has the colour `#ff0000`
- **THEN** `lott` writes the 24-bit colour 255, 0, 0 at the depth `truecolor`
- **AND** `lott` writes the colour 196 at the depth `256`
- **AND** `lott` writes the ANSI colour 9 at the depth `16`

#### Scenario: ANSI name with true colour
- **WHEN** a role has the colour `red` and the depth is `truecolor`
- **THEN** `lott` writes the ANSI colour 1 and no RGB sequence

### Requirement: Nearest colour
The nearest colour SHALL be the candidate with the smallest distance to the RGB value in the RGB space.
For two candidates at the same distance, the lower index SHALL win.

#### Scenario: Exact grey
- **WHEN** a role has the colour `#808080` and the depth is `256`
- **THEN** `lott` writes the colour 244

#### Scenario: Two greys at the same distance
- **WHEN** a role has the colour `#0d0d0d` and the depth is `256`
- **THEN** `lott` writes the colour 232, and not the colour 233

### Requirement: No colour
At the depth `none`, `lott` MUST NOT write a colour sequence: no foreground, no background, no RGB and no palette colour.
The styles `bold`, `dim`, `italic`, `underline` and `reverse` of the roles SHALL stay.
`selection_background`, `match_background` and `match_current_background` SHALL then draw as `reverse`, and the current match SHALL also have `underline`.
The capability `accessibility` owns the marks that carry each meaning without colour.

#### Scenario: No colour sequence
- **WHEN** `ui.colors` is `none`, `ui.theme` is `dark`, and the screen shows a failed tool call, a diff and a code block
- **THEN** the terminal receives no SGR parameter from 30 to 49 and none from 90 to 107
- **AND** the selected row of a list has the style reverse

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

### Requirement: Contrast correction
For a pair with a ratio under 4.5 to 1, `lott` SHALL mix the text colour with white or with black.
`lott` SHALL use the one of the two that has the higher ratio against the background.
`lott` SHALL mix in steps of 5 % (reason: 20 steps find a near colour) and SHALL use the first mix with a ratio of 4.5 or more.
The correction SHALL apply to that pair only.

#### Scenario: Dim text that is too dark
- **WHEN** a custom theme with the base `dark` sets `text_dim = "#333333"`
- **THEN** `lott` draws `text_dim` as a mix of `#333333` and white with a ratio of 4.5 or more against `#1e1e1e`
- **AND** a mix with 5 % less white has a ratio under 4.5
- **AND** each other role keeps its colour

#### Scenario: Correction for one pair
- **WHEN** a custom theme with the base `dark` sets `text = "#aaaaaa"` and `code_background = "#888888"`
- **THEN** text in a code block has a ratio of 4.5 or more against `#888888`
- **AND** text outside a code block has the colour `#aaaaaa`

### Requirement: No contrast correction for terminal colours
`lott` MUST NOT correct a pair that has an ANSI name, `default` or an index from 0 to 15 (reason: the terminal owns these colours).
`lott` MUST NOT correct a colour of the theme `terminal`.

#### Scenario: ANSI colour in a custom theme
- **WHEN** a custom theme with the base `dark` sets `text_dim = "bright_black"`
- **THEN** `lott` writes the ANSI colour 8 for `text_dim`

### Requirement: Theme picker
With no argument, the action `theme.pick` SHALL open an overlay of the context `list`.
The overlay SHALL list the built-in themes in the order of the requirement `Built-in themes`. The custom themes SHALL follow in alphabetical order.
The selection SHALL start on the theme in effect.
Each time the selection moves, the full screen SHALL show the selected theme at once.
`Enter` SHALL keep the selected theme. `Esc` SHALL restore the theme from before the picker opened.

#### Scenario: Live preview
- **WHEN** the theme is `terminal`, the user opens the theme picker and moves the selection to `light`
- **THEN** the full screen shows the theme `light`
- **AND** the picker stays open

#### Scenario: Cancel the picker
- **WHEN** the theme was `terminal`, the picker shows `light`, and the user presses `Esc`
- **THEN** the full screen shows the theme `terminal`

#### Scenario: Keep a theme
- **WHEN** the picker selects `light` and the user presses `Enter`
- **THEN** the picker closes and the screen shows the theme `light`
- **AND** the footer shows `Set ui.theme = "light" in the configuration to keep it`

#### Scenario: Duet in the theme picker
- **WHEN** the theme is `terminal` and the user opens the theme picker and moves the selection to `duet`
- **THEN** the picker lists `duet` first
- **AND** the full screen shows the theme `duet`

### Requirement: Theme by name
With an argument, the action `theme.pick` SHALL set the theme of that name and SHALL open no overlay.
For a name that no theme has, a footer message SHALL show `Unknown theme <name>`, and the theme SHALL stay.

#### Scenario: Theme from the slash command
- **WHEN** the user sends the draft `/theme dark-colorblind`
- **THEN** the screen shows the theme `dark-colorblind`
- **AND** the footer shows `Set ui.theme = "dark-colorblind" in the configuration to keep it`

#### Scenario: Unknown name in the slash command
- **WHEN** the theme is `terminal` and the user sends the draft `/theme solar`
- **THEN** the footer shows `Unknown theme solar`
- **AND** the screen shows the theme `terminal`

### Requirement: Life of a theme choice
A theme that the user sets with `theme.pick` SHALL stay until `lott` exits or until `config.reload` reads a changed `ui.theme`.
After each theme that the user sets, a footer message SHALL show `Set ui.theme = "<name>" in the configuration to keep it`.
`lott` MUST NOT write the theme to the configuration file.

#### Scenario: Next run
- **WHEN** the colour depth is `16`, the configuration has no `ui.theme`, the user sets the theme `light`, quits, and starts `lott` again
- **THEN** `lott` uses the theme `terminal`
- **AND** the configuration file has the same bytes as before

### Requirement: Syntax highlight
`lott` SHALL colour code with the syntax roles for each language of the language table. This table is the one language table of `lott`.
`lott` SHALL find the language of a code block by its name or alias, without a difference of case. `lott` SHALL find the language of a file path by its file extension.
For each other language name or extension, and with no language name, `lott` SHALL draw the code in the role `text`.
The reason for the list is that these are the common languages of agent output.

#### Scenario: Language table
- **WHEN** `transcript.syntax_highlight` is true, and a code block has a name of this table or a diff has a path with an extension of this table
- **THEN** `lott` colours the code as the language of the row

| Language | Names | File extensions |
| --- | --- | --- |
| Rust | `rust`, `rs` | `.rs` |
| Python | `python`, `py` | `.py` |
| JavaScript | `javascript`, `js`, `jsx` | `.js`, `.mjs`, `.cjs`, `.jsx` |
| TypeScript | `typescript`, `ts`, `tsx` | `.ts`, `.tsx` |
| Go | `go`, `golang` | `.go` |
| C | `c`, `h` | `.c`, `.h` |
| C++ | `cpp`, `c++`, `cc`, `cxx`, `hpp` | `.cpp`, `.cc`, `.cxx`, `.hpp` |
| Java | `java` | `.java` |
| JSON | `json`, `jsonc` | `.json`, `.jsonc` |
| TOML | `toml` | `.toml` |
| YAML | `yaml`, `yml` | `.yaml`, `.yml` |
| Markdown | `markdown`, `md` | `.md` |
| Bash | `bash`, `sh`, `shell`, `zsh` | `.sh`, `.bash`, `.zsh` |
| HTML | `html`, `htm` | `.html`, `.htm` |
| CSS | `css` | `.css` |
| SQL | `sql` | `.sql` |
| diff | `diff`, `patch` | `.diff`, `.patch` |

#### Scenario: Keyword and string
- **WHEN** a code block with the language `rust` has the line `let s = "a";`
- **THEN** `let` has the colour of `syntax_keyword`
- **AND** `"a"` has the colour of `syntax_string`

#### Scenario: Unknown language
- **WHEN** a code block has the language name `brainfuck`
- **THEN** each character of the block has the colour of `text`

### Requirement: Redraw after a theme change
Each change of the theme, of the background or of the colour depth SHALL draw the full screen again.

#### Scenario: Theme from a reload
- **WHEN** the user changes `ui.theme` in the file to `light` and runs `config.reload`
- **THEN** each cell of the screen has a colour of the theme `light`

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

### Requirement: Live background change
With `ui.background` `auto`, a light or dark report of the terminal during a session SHALL replace the background in effect.
The change SHALL apply to each theme that has a dark column and a light column: `terminal`, `duet` and a custom theme with the base `terminal` or `duet`.
The screen SHALL be drawn again with the values of the new background, as the requirement `Redraw after a theme change` says.
A report that equals the background in effect SHALL change nothing.

#### Scenario: Terminal turns light
- **WHEN** `ui.background` is `auto`, `ui.theme` is `terminal`, the background is `dark`, and the terminal sends `CSI ? 997 ; 2 n`
- **THEN** the background is `light`
- **AND** `user_background` is the ANSI colour white

#### Scenario: Duet turns dark
- **WHEN** `ui.background` is `auto`, `ui.theme` is `duet`, the colour depth is `truecolor`, the background is `light`, and the terminal sends `CSI ? 997 ; 1 n`
- **THEN** the background is `dark`
- **AND** `canvas_background` is `#111214`

#### Scenario: Custom theme with a base
- **WHEN** `ui.background` is `auto`, the theme is a custom theme with the base `duet`, and the terminal sends a report that changes the background
- **THEN** the custom theme takes the values of the new background

#### Scenario: Same report again
- **WHEN** `ui.background` is `auto`, the background is `dark`, and the terminal sends `CSI ? 997 ; 1 n`
- **THEN** the screen does not change

#### Scenario: Report after a reload
- **WHEN** `ui.background` is `dark` in the file, the user changes it to `auto` and runs `config.reload`, and the terminal then sends `CSI ? 997 ; 2 n`
- **THEN** the background is `light`

### Requirement: Reports that change nothing
A fixed theme MUST NOT change after a palette report.
`ui.background` `dark` and `ui.background` `light` SHALL ignore each report.

#### Scenario: Fixed theme
- **WHEN** `ui.background` is `auto`, `ui.theme` is `dark`, and the terminal sends `CSI ? 997 ; 2 n`
- **THEN** each role has the same colour as before the report

#### Scenario: Setting wins over the report
- **WHEN** `ui.background` is `dark`, `ui.theme` is `terminal`, and the terminal sends `CSI ? 997 ; 2 n`
- **THEN** the background is `dark`
- **AND** the screen does not change

#### Scenario: Light setting wins over the report
- **WHEN** `ui.background` is `light`, `ui.theme` is `duet`, and the terminal sends `CSI ? 997 ; 1 n`
- **THEN** the background is `light`
- **AND** the screen does not change
