## MODIFIED Requirements

### Requirement: Scenes of the group sheets
The group `sheets` SHALL show each overlay as a sheet, with the main states of its rows.

#### Scenario: Scene table of the group sheets
- **WHEN** the gallery command writes the group `sheets`
- **THEN** it writes a scene for each row of this table, which shows the content of its row

| Id | Content | Text in the frame |
| --- | --- | --- |
| `sheets-transcript-viewer` | The transcript viewer with a selected tool row and its hints. | `cargo test` |
| `sheets-viewer-search` | The search input of the viewer with matches and the current match. | `parse` |
| `sheets-viewer-fork` | The transcript viewer with an agent message that has the fork fact `fork after` and a tool row that has the fork fact `fork before`. | `fork before` |
| `sheets-viewer-no-match` | The search of the viewer with no match. | `No match` |
| `sheets-session-list` | The session list with live and stored rows, their marks, their times and their second rows. | `Sessions` |
| `sheets-session-list-filter` | The session list with a filter in the composer row. | `parser` |
| `sheets-session-list-archived` | The session list in the scope `Archived`. | `Archived` |
| `sheets-session-list-local` | The session list from the local index. | `Sessions` |
| `sheets-session-list-failed` | The session list after its request failed. | `Sessions` |
| `sheets-history-search` | The history search with matches. | `cargo` |
| `sheets-palette` | The command palette with its groups. | `Commands` |
| `sheets-palette-filter` | The command palette with the filter `ses`. | `ses` |
| `sheets-help` | The help with the keys of each group. | `Keys` |
| `sheets-agent-picker` | The agent picker with a ready agent, an installed agent with its mark and the version cell `0.12.0 → 0.13.0`, an agent that needs an install and an agent that cannot run here. | `0.12.0 → 0.13.0` |
| `sheets-agent-picker-loading` | The agent picker during the registry index request. | `Agents` |
| `sheets-config-list` | The config option list. | `Options` |
| `sheets-value-picker` | The value picker of the model, with the thought level. | `Model` |
| `sheets-theme-picker` | The theme picker. | `Theme` |
| `sheets-queue` | The queue overlay with three prompts. | `Queue` |
| `sheets-plan-view` | The plan view of an items plan. | `Plan` |
| `sheets-plan-view-markdown` | The plan view of a Markdown plan with its path. | `PLAN.md` |
| `sheets-login` | The login view with two methods. | `Login` |
| `sheets-review` | The diff review: the file list, the diff of the selected file, the line cursor and a comment. | `src/parser.rs` |
| `sheets-review-comment` | The diff review with the comment input open. | `Comment` |
| `sheets-review-empty` | The diff review with no change. | `Review` |
| `sheets-subagent-list` | The subagent list with a working and a finished child session. | `Subagents` |
| `sheets-protocol-log` | The protocol log with requests, responses, notifications and an invalid line. | `session/prompt` |
| `sheets-protocol-log-detail` | The detail of one message of the protocol log. | `session/prompt` |
| `sheets-error-output` | The section of the agent error output. | `Agent error output` |
| `sheets-status` | The status view with its headings, the capability lines and the MCP servers. | `Status` |
| `sheets-providers` | The provider sheet with an enabled, a disabled and a required provider. | `disabled` |

