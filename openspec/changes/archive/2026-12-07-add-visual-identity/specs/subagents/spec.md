## MODIFIED Requirements

### Requirement: Child view
A child view SHALL show the timeline of the child session in the transcript region. The live area SHALL show the rows of the child session.
The composer rule SHALL stay. One row SHALL replace the composer text rows: `Subagent <title> · read only`, dim, and the fact `<key> back` for `app.interrupt`. With no title, `<title>` SHALL be absent.
The child view SHALL take no text. It SHALL show no slash list and no prompt suggestion.

#### Scenario: Row of the child view
- **WHEN** the configuration changes no key and the child view of the child with the title `Explore` is open
- **THEN** the row under the composer rule shows `Subagent Explore · read only` and ends with `Esc back`
- **AND** the screen shows no composer text row

#### Scenario: Text in a child view
- **WHEN** a child view is open and the user types `/he`
- **THEN** no slash list opens
- **AND** no draft changes
