# providers Specification

## Purpose

The providers capability sends the provider settings of the user to the agent, and shows and disables the providers that the agent reports.

## Requirements

### Requirement: Providers in the configuration file
A table `[agents.<name>.providers.<id>]` SHALL give the provider `<id>` of the named agent.
The table SHALL have `api_type`, a string such as `anthropic`, `openai`, `azure`, `vertex`, `bedrock` or a custom name, and `base_url`, a string.
It MAY have `headers`, a table of header values.
A table with no `api_type` or no `base_url`, or with a field of a wrong type, SHALL be dropped with one warning note that names the table and the cause.
`lott` MUST NOT write the configuration file.

#### Scenario: Provider of a named agent
- **WHEN** the file has `[agents.claude.providers.main]` with `api_type = "anthropic"` and `base_url = "https://llm.example"`, and the user runs `lott claude`
- **THEN** `lott` has the provider `main` with the API type `anthropic` and the base URL `https://llm.example`

#### Scenario: Provider of a different agent
- **WHEN** the file has `[agents.other.providers.main]` and the user runs `lott claude`
- **THEN** `lott` has no provider for the run

#### Scenario: Provider with no base URL
- **WHEN** the file has `[agents.claude.providers.main]` with `api_type = "openai"` and no `base_url`
- **THEN** a warning note shows `agents.claude.providers.main`
- **AND** `lott` sends no `providers/set` for `main`

### Requirement: Header values from the environment
A header value of a provider or of an `http` or `sse` MCP server SHALL be a string, or a table `{ env = "NAME", prefix = "<text>" }`.
For the table, the value SHALL be `prefix` and then the value of the variable `NAME`. A missing `prefix` SHALL be empty.
When `NAME` is not set, `lott` SHALL skip the provider or the server, and write one warning note with the name. The skip reason of a server SHALL be `unset variable <NAME>`.

#### Scenario: Value from a variable
- **WHEN** the file has the header `Authorization = { env = "API_KEY", prefix = "Bearer " }` and `API_KEY` is `k1`
- **THEN** the request has the header `Authorization` with the value `Bearer k1`

#### Scenario: Variable not set
- **WHEN** the header names `API_KEY` and `API_KEY` is not set
- **THEN** a warning note shows `API_KEY`
- **AND** `lott` sends no `providers/set` for that provider

#### Scenario: Variable of a server
- **WHEN** the header of the `http` server `docs` names `DOCS_KEY` and `DOCS_KEY` is not set
- **THEN** the status view shows `docs: http, skipped: unset variable DOCS_KEY`
- **AND** `session/new` has no server `docs`

### Requirement: Provider settings at the start
When the `initialize` result has the capability `providers`, `lott` SHALL send `providers/set` once for each provider of the table, before the first session setup request.
The capability SHALL be an object `providers`, in `agentCapabilities` in version 1 and in `capabilities` in version 2. Without it, `lott` MUST NOT send a `providers/` method.
The request SHALL have `providerId`, `apiType`, `baseUrl` and `headers`.

#### Scenario: Provider set after the handshake
- **WHEN** the agent has `"providers": {}` and the file has the provider `main` with `api_type = "anthropic"`, `base_url = "https://llm.example"` and the header `X-Org` of `acme`
- **THEN** `lott` sends `providers/set` with `{"providerId":"main","apiType":"anthropic","baseUrl":"https://llm.example","headers":{"X-Org":"acme"}}`
- **AND** the request goes before `session/new`

#### Scenario: Agent without the capability
- **WHEN** the `initialize` result has no `providers` and the file has a provider
- **THEN** `lott` sends no `providers/set` and no `providers/list`

### Requirement: Provider settings after a restart
After each start of the agent process, `lott` SHALL send the `providers/set` requests again.
On an error, `lott` SHALL write one warning note with the provider ID and the error text.

#### Scenario: Restart of the agent
- **WHEN** the user runs `agent.restart` and the new process answers `initialize` with `"providers": {}`
- **THEN** `lott` sends `providers/set` again for each provider

#### Scenario: Agent refuses
- **WHEN** the agent answers `providers/set` for `main` with the error `-32602` and the message `unknown provider`
- **THEN** a warning note shows `main` and `unknown provider`

### Requirement: Provider sheet
The action `providers.view`, with the slash name `/providers`, SHALL open a sheet above the composer with the title `Providers` and the number of rows as its fact. It SHALL have the context `providers`.
`lott` SHALL send `providers/list` each time the sheet opens.
A row SHALL show the provider ID, the API type and the base URL, or `disabled` with no `current` value. A required provider SHALL show the fact `required` at the right edge of its row.

#### Scenario: Sheet with two providers
- **WHEN** `providers/list` returns `main` with the current `anthropic` and `https://llm.example`, and `alt` with no current value, and the user sends the draft `/providers`
- **THEN** the sheet has the rows `main  anthropic  https://llm.example` and `alt  disabled`
- **AND** no prompt goes to the agent

#### Scenario: Required provider
- **WHEN** `providers/list` returns `main` with `"required": true` and the current `anthropic` and `https://llm.example`
- **THEN** the row of `main` shows `required` at the right edge

#### Scenario: Header value in the sheet
- **WHEN** the file gives the provider `main` the header `Authorization` with the value `s3cret` and the sheet is open
- **THEN** the sheet does not show `s3cret`

### Requirement: States of the provider sheet
While `providers/list` is pending, the sheet SHALL show the row `Loading`. With an empty list, it SHALL show `No providers`.
When `providers/list` fails, the sheet SHALL show one row with the error text and keep no earlier rows.
`list.accept` on these rows SHALL have no effect.

#### Scenario: Loading
- **WHEN** the user opens the sheet and the agent has not answered `providers/list`
- **THEN** the sheet shows `Loading`

#### Scenario: Empty list
- **WHEN** `providers/list` returns an empty list
- **THEN** the sheet shows `No providers`

#### Scenario: List fails
- **WHEN** the agent answers `providers/list` with the error code -32603 and the message `boom`
- **THEN** the sheet shows `Error -32603: boom`

### Requirement: Provider sheet without the capability
The action `providers.view` SHALL be available only when the agent has the capability `providers`. The reason SHALL be `The agent cannot configure providers`.

#### Scenario: Agent without providers
- **WHEN** the agent has no `providers` capability and the user runs `providers.view`
- **THEN** `lott` sends nothing
- **AND** the footer shows `The agent cannot configure providers`

### Requirement: Disable a provider
The action `providers.disable`, with the default key `x` in the context `providers`, SHALL disable the selected provider until the agent restarts.
`lott` SHALL send `providers/disable` with the `providerId`, then send `providers/list` again and show the new rows.
The action SHALL NOT be available for a required provider. The reason SHALL be `A required provider cannot be disabled`, and `lott` SHALL send nothing.
On an error, the row SHALL stay and the footer message SHALL be the error text.

#### Scenario: Disable a provider
- **WHEN** the sheet shows the provider `alt` that is not required and the user selects it and presses `x`
- **THEN** `lott` sends `providers/disable` with the `providerId` `alt`
- **AND** the row of `alt` shows `disabled` after the new list

#### Scenario: Required provider
- **WHEN** the selected provider `main` has `"required": true` and the user presses `x`
- **THEN** `lott` sends no `providers/disable`
- **AND** the footer shows `A required provider cannot be disabled`

#### Scenario: Disable lasts until the restart
- **WHEN** the user disabled `alt` and runs `agent.restart`
- **THEN** `lott` sends `providers/set` for each provider of the file, with `alt` if the file has it
