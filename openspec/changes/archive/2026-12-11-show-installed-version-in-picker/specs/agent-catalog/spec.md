## MODIFIED Requirements

### Requirement: Mark of an installed agent
A picker row of a `binary` registry agent with a version directory in `agents/<id>/` SHALL show the icon `Installed agent` before the name, in the accent colour.
No other row SHALL show it. The picker SHALL have no column for the installed version.
In the screen reader mode the row SHALL show the word `installed` before the name, in place of the icon.

#### Scenario: Installed binary row
- **WHEN** `amp-acp` is a `binary` agent that is installed at `0.12.0`, and the index names `0.13.0`
- **THEN** its row shows the icon `Installed agent` before `Amp` in the accent colour
- **AND** its row shows `update`
- **AND** its row shows no text `installed 0.12.0`

#### Scenario: Rows with no mark
- **WHEN** the picker shows a named agent, an `npx` agent and a `binary` agent with no version on disk, beside an installed `binary` agent
- **THEN** the rows of the first three show no icon `Installed agent`
- **AND** the name of each of the four rows starts in the same column

#### Scenario: Screen reader mode
- **WHEN** the screen reader mode is on and `amp-acp` is installed at `0.13.0`, and the index names `0.13.0`
- **THEN** the row of `amp-acp` shows no icon `Installed agent`
- **AND** the row is `installed Amp  0.13.0  ready`

### Requirement: Rows of the agent picker
A row of a named agent SHALL show the name, the `command` and the readiness.
A row of a registry agent SHALL show the `name`, the version, the readiness and the first line of the `description`.
The version of a `binary` agent with an older installed version SHALL be `<installed> → <index>` (ASCII `->`). Each other registry row SHALL show the index version.
`lott` SHALL cut a text that is too wide for the row and SHALL end it with `…` (ASCII `...`).

#### Scenario: Registry row
- **WHEN** the index has `Amp` at `0.13.0` with the description `ACP wrapper for Amp - the frontier coding agent` and it is not installed
- **THEN** its row shows `Amp`, `0.13.0`, the description and `not installed`

#### Scenario: Older installed version
- **WHEN** `amp-acp` is installed at `0.12.0` and the index names `0.13.0`
- **THEN** its version cell shows `0.12.0 → 0.13.0`

#### Scenario: Older installed version in the ascii icon form
- **WHEN** `amp-acp` is installed at `0.12.0`, the index names `0.13.0` and the icon form is `ascii`
- **THEN** its version cell shows `0.12.0 -> 0.13.0`

#### Scenario: Narrow screen
- **WHEN** the screen has 40 columns and a description has 90 characters
- **THEN** the row has one screen row
- **AND** the description ends with `…`

### Requirement: Readiness
Each row of the agent picker SHALL show the first readiness of the readiness table that applies.

#### Scenario: Readiness table
- **WHEN** an agent matches the first row of this table that applies to it
- **THEN** its row in the agent picker shows the readiness of that row

| Readiness | When |
| --- | --- |
| `quarantined: <reason>` | The quarantine list has the ID of the registry agent. |
| `ready` | The agent is a named agent. |
| `needs npx` | No kind can run, and the first reason is `needs npx`. |
| `needs uvx` | No kind can run, and the first reason is `needs uvx`. |
| `not available here` | No kind can run, for a different first reason. |
| `ready` | The kind is `npx` or `uvx`. |
| `ready` | The kind is `binary`, and the version of the index is installed. |
| `update` | The kind is `binary`, and an older version is installed. |
| `not installed` | The kind is `binary`, and no version is installed. |

#### Scenario: Newer version in the index
- **WHEN** `amp-acp` is installed at `0.12.0` and the index names `0.13.0`
- **THEN** its row shows `update`

#### Scenario: Mark does not change the readiness
- **WHEN** `amp-acp` is installed at `0.13.0` and the index names `0.13.0`
- **THEN** its row shows `ready`
