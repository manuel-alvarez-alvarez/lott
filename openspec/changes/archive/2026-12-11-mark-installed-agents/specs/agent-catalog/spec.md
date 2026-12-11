## ADDED Requirements

### Requirement: Mark of an installed agent
A picker row of a `binary` registry agent with a version directory in `agents/<id>/` SHALL show the icon `Installed agent` before the name, in the accent colour, and the text `installed <version>`.
No other row SHALL show them. In the screen reader mode the row SHALL show the text and no icon.

#### Scenario: Installed binary row
- **WHEN** `amp-acp` is a `binary` agent that is installed at `0.12.0`, and the index names `0.13.0`
- **THEN** its row shows the icon `Installed agent` before `Amp` in the accent colour
- **AND** its row shows `installed 0.12.0` and `update 0.13.0`

#### Scenario: Rows with no mark
- **WHEN** the picker shows a named agent, an `npx` agent and a `binary` agent with no version on disk, beside an installed `binary` agent
- **THEN** the rows of the first three show no icon `Installed agent` and no text `installed`
- **AND** the name of each of the four rows starts in the same column

#### Scenario: Screen reader mode
- **WHEN** the screen reader mode is on and `amp-acp` is installed at `0.12.0`
- **THEN** the row of `amp-acp` shows no icon `Installed agent`
- **AND** the row shows the text `installed 0.12.0`

## MODIFIED Requirements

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
| `update <version>` | The kind is `binary`, an older version is installed, and `<version>` is the version of the index. |
| `not installed` | The kind is `binary`, and no version is installed. |

#### Scenario: Newer version in the index
- **WHEN** `amp-acp` is installed at `0.12.0` and the index names `0.13.0`
- **THEN** its row shows `update 0.13.0`

#### Scenario: Mark does not change the readiness
- **WHEN** `amp-acp` is installed at `0.13.0` and the index names `0.13.0`
- **THEN** its row shows `ready` and `installed 0.13.0`
