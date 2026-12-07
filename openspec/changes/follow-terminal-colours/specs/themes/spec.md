## MODIFIED Requirements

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

## ADDED Requirements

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
