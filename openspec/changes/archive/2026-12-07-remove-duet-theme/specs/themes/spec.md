## MODIFIED Requirements

### Requirement: Built-in themes
`lott` SHALL have the built-in themes `terminal`, `dark`, `light`, `dark-colorblind` and `light-colorblind`.
With no `ui.theme`, the theme SHALL be `terminal` at each colour depth.
The reason is that the user prefers the colours of the terminal.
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
- **WHEN** a test reads each of the five built-in themes
- **THEN** each role of the role table has a value in each theme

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
- **WHEN** the colour depth is `16`, the configuration has `ui.theme = "duet"` and no file `themes/duet.toml` exists
- **THEN** a note shows `Unknown theme duet. Using terminal.`
- **AND** `lott` uses the theme `terminal`

#### Scenario: Duet theme on a truecolor terminal
- **WHEN** the colour depth is `truecolor`, the configuration has `ui.theme = "duet"` and no file `themes/duet.toml` exists
- **THEN** a note shows `Unknown theme duet. Using terminal.`
- **AND** the terminal receives no RGB colour sequence

### Requirement: Use of the background
For the theme `terminal`, the background SHALL select the column of the terminal theme table. The same SHALL apply to a custom theme with the base `terminal`.
The background SHALL also select the reference background of such a custom theme: `#1e1e1e` for `dark`, `#ffffff` for `light`.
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
For a fixed theme and for a custom theme, `lott` SHALL check each pair of the contrast pair table.
A pair SHALL count only when its two colours are RGB values or indexes above 15.
The reference background SHALL be the one of the base of the theme.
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
- **WHEN** the colour depth is `truecolor` and the configuration has `ui.theme = "duet"`
- **THEN** `lott` uses the theme `terminal`
- **AND** each role has the value of the terminal theme table, with no correction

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
- **WHEN** the configuration has `ui.theme = "duet"`, no custom theme exists, and the user opens the theme picker
- **THEN** the picker lists `terminal`, `dark`, `light`, `dark-colorblind` and `light-colorblind`, in this order, and no `duet`
- **AND** the selection is on `terminal`

### Requirement: Canvas
When `canvas_background` is not `default`, `lott` SHALL paint each cell of the full screen UI on `canvas_background`.
A cell with a different background role SHALL have that role. The canvas SHALL also fill the cells that hold no character.
At the colour depth `none`, `lott` SHALL paint no canvas.

#### Scenario: Empty rows on the canvas
- **WHEN** a custom theme sets `canvas_background = "#111214"`, the colour depth is `truecolor` and the transcript has empty rows
- **THEN** each cell of those rows has the background `#111214`

#### Scenario: Terminal theme paints no canvas
- **WHEN** `ui.theme` is `terminal` and the screen shows an idle session
- **THEN** the terminal receives no SGR background parameter for an empty cell

### Requirement: Live background change
With `ui.background` `auto`, a light or dark report of the terminal during a session SHALL replace the background in effect.
The change SHALL apply to each theme that has a dark column and a light column: `terminal` and a custom theme with the base `terminal`.
The screen SHALL be drawn again with the values of the new background, as the requirement `Redraw after a theme change` says.
A report that equals the background in effect SHALL change nothing.

#### Scenario: Terminal turns light
- **WHEN** `ui.background` is `auto`, `ui.theme` is `terminal`, the background is `dark`, and the terminal sends `CSI ? 997 ; 2 n`
- **THEN** the background is `light`
- **AND** `user_background` is the ANSI colour white

#### Scenario: Duet turns dark
- **WHEN** `ui.background` is `auto`, the configuration has `ui.theme = "duet"`, the background is `light`, and the terminal sends `CSI ? 997 ; 1 n`
- **THEN** the background is `dark`
- **AND** `lott` uses the theme `terminal`, with `user_background` the ANSI colour bright black

#### Scenario: Custom theme with a base
- **WHEN** `ui.background` is `auto`, the theme is a custom theme with the base `terminal`, and the terminal sends a report that changes the background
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
- **WHEN** `ui.background` is `light`, `ui.theme` is `terminal`, and the terminal sends `CSI ? 997 ; 1 n`
- **THEN** the background is `light`
- **AND** the screen does not change

## REMOVED Requirements

### Requirement: Duet theme
**Reason**: The user asked to remove the theme `duet`.
**Migration**: Use the theme `terminal`, or a custom theme that sets the colours of each role.

### Requirement: Variant of the Duet theme
**Reason**: The theme `duet` goes. The requirement `Use of the background` gives the use of the background for each other theme.
**Migration**: Use a custom theme with the base `terminal`, which follows the background.

### Requirement: Duet at 16 colours
**Reason**: The theme `duet` goes. The theme `terminal` writes no RGB colour at each depth.
**Migration**: Use the theme `terminal`.
