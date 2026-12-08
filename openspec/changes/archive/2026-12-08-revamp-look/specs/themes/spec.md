## ADDED Requirements

### Requirement: Planes of the fixed themes
The themes `dark`, `light`, `dark-colorblind` and `light-colorblind` SHALL give the band of a request and the card of a shown thought a plane: the RGB value of the plane table.
The text on each plane SHALL have a contrast of 4.5 to 1 or more, the level that the contrast pair table uses.

#### Scenario: Plane table
- **WHEN** `ui.theme` is a theme of this table
- **THEN** `attention_background` and `thought_background` have the values of its row

| Theme | `attention_background` | `thought_background` |
| --- | --- | --- |
| `dark` | `#2a2416` | `#24242c` |
| `dark-colorblind` | `#2a2416` | `#24242c` |
| `light` | `#fff6e0` | `#f4f4f8` |
| `light-colorblind` | `#fff6e0` | `#f4f4f8` |

#### Scenario: Contrast on the planes
- **WHEN** a test reads each of the four fixed themes
- **THEN** the pairs `text` on `attention_background`, `attention` on `attention_background`, `text` on `thought_background` and `thought` on `thought_background` each have a ratio of 4.5 or more

#### Scenario: Band of a request in a fixed theme
- **WHEN** `ui.theme` is `dark`, the colour depth is `truecolor`, and a permission request opens
- **THEN** the cells of the band have the background `#2a2416`

### Requirement: No plane for code and diffs in the terminal theme
The theme `terminal` SHALL give `code_background`, `diff_added_background` and `diff_removed_background` the value `default`, for the dark and the light background.
The reason is that these planes fight the colours of the terminal of the user. A diff then shows by its signs and its text colours.

#### Scenario: Code block in the terminal theme
- **WHEN** `ui.theme` is `terminal` and the transcript shows a code block and a diff
- **THEN** the cells of the code block and of the diff lines have the default background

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
| `thought_background` | The card of a shown thought |
| `attention` | The bar, the icon and the option keys of a request, and the row of a tool call that waits for the user |
| `attention_background` | The band of a request |
| `avatar` | The agent icon |
| `gutter` | A gutter icon that has no role of its own, such as the kind icon of a tool row |
| `tool_text` | The title and the facts of a tool row, and the words of an Explored row |

#### Scenario: Custom colour reaches the screen
- **WHEN** a custom theme sets `error = "#ff00ff"` and a tool call fails
- **THEN** the status icon of the tool call has the colour `#ff00ff`

### Requirement: Fixed themes
The themes `dark`, `light`, `dark-colorblind` and `light-colorblind` SHALL give each role a fixed RGB colour, with the exceptions of `New roles in the fixed themes`.
The reference background SHALL be `#1e1e1e` for the two dark themes (reason: a common dark background) and `#ffffff` for the two light themes.
In a fixed theme, each pair of the contrast pair table SHALL need no correction: its ratio is 4.5 to 1 or more.
A fixed theme MUST NOT change with the background that `lott` finds.

#### Scenario: Fixed values
- **WHEN** a test reads the theme `dark` and the theme `light`
- **THEN** each role that is not `canvas_background` has one RGB value in each theme
- **AND** each pair of the contrast pair table has a ratio of 4.5 or more

#### Scenario: Fixed theme on a light terminal
- **WHEN** `ui.theme` is `dark` and the terminal reports the background `#ffffff`
- **THEN** each role has the same colour as with the reported background `#000000`

### Requirement: New roles in the fixed themes
In the themes `dark`, `light`, `dark-colorblind` and `light-colorblind`, each role of the new role table SHALL have the value of its row, from the same theme.
`canvas_background` SHALL be `default`, because these themes paint no canvas.

#### Scenario: New role table
- **WHEN** `ui.theme` is one of the four fixed themes
- **THEN** each role of this table has the value of the role or the value of its row

| Role | Value |
| --- | --- |
| `canvas_background` | `default` |
| `thought_background` | The value of the plane table of `Planes of the fixed themes` |
| `attention_background` | The value of the plane table of `Planes of the fixed themes` |
| `attention` | The value of `warning` |
| `avatar` | The value of `accent` |
| `gutter` | The value of `text_dim` |
| `tool_text` | The value of `text_dim` |
