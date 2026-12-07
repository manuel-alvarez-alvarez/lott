## MODIFIED Requirements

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

## REMOVED Requirements

### Requirement: Long mode name
**Reason**: The mode name no longer shows on the composer rule. The footer item `mode` shows it, and the requirement `Long agent text` of `status-line` cuts it.
**Migration**: Move the tests of this requirement to the requirement `Long agent text` of `status-line`.

## ADDED Requirements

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
