## MODIFIED Requirements

### Requirement: Border colour
The rule, the user icon and the send icon of the composer SHALL have the role `shell` in shell mode.
In each other state they SHALL have the role `border_focus` while the composer has the keys, and `border` if not.
The label SHALL give the state without the colour.

#### Scenario: No colours
- **WHEN** `ui.colors` is `none` and the current mode `Plan` is not the first value
- **THEN** the footer shows `Plan`

#### Scenario: Composer without the keys
- **WHEN** a custom theme sets `border = "#90959d"` and the session list is open
- **THEN** the rule of the composer has the colour `#90959d`
