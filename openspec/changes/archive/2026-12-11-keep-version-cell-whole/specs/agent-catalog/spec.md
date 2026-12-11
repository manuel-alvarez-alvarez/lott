## ADDED Requirements

### Requirement: Space of the agent picker rows
The version column SHALL be as wide as its widest cell. The version cell with `→` SHALL have one spare cell.
A row that does not fit SHALL cut the description first, then the name to 1 cell plus `…` (ASCII `...`). The readiness `update` SHALL stay whole.
A version cell wider than the room left SHALL show the index version alone. Only an index version that is still wider SHALL end with `…`.
The readiness SHALL end in the same column on each row.

#### Scenario: Description first
- **WHEN** the screen has 80 columns and the description of a row is too long
- **THEN** the description ends with `…`
- **AND** the name and the version cell show whole

#### Scenario: Name second
- **WHEN** the screen has 40 columns and `amp-acp` is installed at `0.12.0` and the index names `0.13.0`
- **THEN** the row shows the whole version cell `0.12.0 → 0.13.0` and the readiness `update`
- **AND** the name ends with `…`

#### Scenario: Index version when the cell is wider than the row
- **WHEN** the screen has 40 columns and `amp-acp` is installed at `0.12.0-release-candidate` and the index names `0.13.0`
- **THEN** the version cell shows `0.13.0` with no arrow
- **AND** the row shows `update`

#### Scenario: Version cell wider than the row
- **WHEN** the screen has 40 columns and the index version is wider than the room that the name and the readiness leave
- **THEN** the version cell shows the start of the index version and ends with `…`
- **AND** the name keeps 1 cell plus `…`, and the readiness `update` stays whole in the column of the other rows

#### Scenario: Readiness in line
- **WHEN** the screen has 40 or 80 columns and the picker shows rows with and without an arrow version cell
- **THEN** the readiness of each row ends in the same column
