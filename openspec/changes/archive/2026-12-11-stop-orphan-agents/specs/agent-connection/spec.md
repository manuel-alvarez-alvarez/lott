## ADDED Requirements

### Requirement: Agent start thread
`lott` SHALL start each agent process from one thread that runs until `lott` exits.
The thread that started an agent then never ends before `lott`. A parent-death signal of the agent on Linux comes only at the end of `lott`.

#### Scenario: Agent of version 1 after a downgrade
- **WHEN** the v2 agent selects version 1 and the supervisor of the v2 agent ends
- **THEN** the v1 agent process continues to run
- **AND** the v1 agent answers the requests of `lott`
