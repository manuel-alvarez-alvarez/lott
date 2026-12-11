# agent-connection Specification

## Purpose

The agent connection starts one agent process and does the ACP v1 handshake with it on stdio.

## Requirements

### Requirement: No agent without a terminal
`lott` MUST NOT start the agent when standard input or standard output is not a terminal.

#### Scenario: Output goes to a pipe
- **WHEN** the user starts `lott` with an agent command and standard output on a pipe
- **THEN** no agent process starts

### Requirement: One agent process
`lott` SHALL have at most one agent process at a time.
The process SHALL get the working directory of `lott`, and the environment of `lott` with the entries that the `agent-catalog` capability adds.
`lott` SHALL start the agent process again only for these causes: the action `agent.restart`, a terminal login that succeeds, and the fall back from ACP v2 to ACP v1.
`lott` MUST NOT start the agent again by itself after a failure or an exit.

#### Scenario: Successful run
- **WHEN** the user starts `lott` with an agent command
- **THEN** the command starts one time
- **AND** the process has the working directory and the environment of `lott`

#### Scenario: Agent exits
- **WHEN** the agent process exits
- **THEN** the command does not start again

### Requirement: Initialize request
`lott` SHALL send the ACP `initialize` request as its first message on the standard input of the agent.
The request SHALL have the protocol version of the `protocol` setting, and the name `lott` and the `lott` version as the client information.
The request SHALL declare the client capabilities that the `acp-v1` capability lists, or those of `acp-v2` for protocol version 2.
Each message SHALL be one JSON-RPC 2.0 message in UTF-8 on one line.

#### Scenario: First message
- **WHEN** the agent reads its first line from standard input
- **THEN** the line is a JSON-RPC 2.0 `initialize` request
- **AND** `protocolVersion` is 1 and `clientInfo.name` is `lott`
- **AND** `clientInfo.version` is the `lott` version
- **AND** `clientCapabilities.auth.terminal` is `true`

### Requirement: First screen before the agent answers
`lott` MUST NOT wait for the agent before it draws the first screen.

#### Scenario: Silent agent
- **WHEN** the user starts `lott` with an agent that writes nothing
- **THEN** `lott` draws the first screen

### Requirement: Connection state
The start view SHALL show `Connecting` from the start of the agent until the handshake succeeds or the connection fails.
`lott` SHALL set no time limit on the handshake.

#### Scenario: Agent has not answered
- **WHEN** the agent runs and does not answer `initialize`
- **THEN** the screen shows `Connecting`

#### Scenario: Slow agent
- **WHEN** the agent answers `initialize` correctly after 5 seconds
- **THEN** the screen shows `Connected`

### Requirement: Agent name
After a response to `initialize` with the protocol version of the request, the start view SHALL show `Connected` and the agent name until a session is visible.
The agent name SHALL be `agentInfo.title`.
Without a title, it SHALL be `agentInfo.name`.
Without `agentInfo`, it SHALL be the file name of the agent program.

#### Scenario: Agent with a title
- **WHEN** the agent answers with the title `Fake Agent` and the name `fake`
- **THEN** the screen shows `Connected` and `Fake Agent`

#### Scenario: Agent without a title
- **WHEN** the agent answers with the name `fake` and no title
- **THEN** the screen shows `Connected` and `fake`

#### Scenario: Agent without agent information
- **WHEN** the program `/opt/bin/fake-agent` answers without `agentInfo`
- **THEN** the screen shows `Connected` and `fake-agent`

#### Scenario: Agent offers authentication methods
- **WHEN** the agent answers with a list of authentication methods and does not answer `session/new`
- **THEN** the screen shows `Connected`
- **AND** `lott` sends no `authenticate` request

### Requirement: Start failure
When the agent process cannot start, the screen SHALL show `Agent failed to start`, the program and the system error.
`lott` SHALL continue to run until the user quits.

#### Scenario: Program does not exist
- **WHEN** the user runs `lott -- no-such-program`
- **THEN** the screen shows `Agent failed to start`, `no-such-program` and the system error
- **AND** `lott` continues to run

#### Scenario: Program is not executable
- **WHEN** the agent program is a file without execute permission
- **THEN** the screen shows `Agent failed to start` and the system error

### Requirement: Handshake failure
The handshake SHALL fail when the agent does one of these before a successful response:

- It answers `initialize` with a JSON-RPC error.
- It answers with a protocol version that `lott` cannot use for this run.
- It answers with a result that is not a valid `initialize` response.
- It writes a line to standard output that is not a JSON-RPC 2.0 message.

The screen SHALL then show `Handshake failed` and the cause.
`lott` SHALL stop the agent process and continue to run until the user quits.

#### Scenario: Error response
- **WHEN** the agent answers `initialize` with the error code -32603 and the message `boom`
- **THEN** the screen shows `Handshake failed`, `-32603` and `boom`

#### Scenario: Other protocol version
- **WHEN** `lott` asks for protocol version 1 and the agent answers with `protocolVersion` 2
- **THEN** the screen shows `Handshake failed` and `unsupported protocol version 2`
- **AND** the agent process stops

#### Scenario: Invalid result
- **WHEN** the agent answers with a result that has no `protocolVersion`
- **THEN** the screen shows `Handshake failed` and `invalid initialize response`

#### Scenario: Invalid output
- **WHEN** the agent writes the line `hello` to standard output before its response
- **THEN** the screen shows `Handshake failed` and `invalid message`
- **AND** the agent process stops

### Requirement: Agent exit
When the agent process exits or closes its standard output while `lott` runs, `lott` SHALL show `Agent exited` with the exit status or the signal of the process.
Before a session is visible, the start view SHALL show it in place of `Connecting` or `Connected`.
After that, a note in each live session SHALL show it.
After `Handshake failed`, the start view SHALL keep the handshake failure.
`lott` SHALL continue to run until the user quits.

#### Scenario: Exit before the response
- **WHEN** the agent exits with status 3 before it answers `initialize`
- **THEN** the screen shows `Agent exited` and `status 3`

#### Scenario: Exit after the handshake
- **WHEN** a connected agent exits with status 0
- **THEN** the screen shows `Agent exited` and `status 0`
- **AND** `lott` continues to run

#### Scenario: Agent killed by a signal
- **WHEN** the signal `SIGKILL` stops a connected agent
- **THEN** the screen shows `Agent exited` and `signal 9`

#### Scenario: Agent closes its output
- **WHEN** a connected agent closes its standard output and continues to run
- **THEN** `lott` stops the agent process
- **AND** the screen shows `Agent exited`

#### Scenario: Exit with a visible session
- **WHEN** a session is visible and the agent exits with status 1
- **THEN** the transcript of the session shows a note with `Agent exited` and `status 1`

### Requirement: Agent error output
`lott` MUST NOT let the standard error of the agent write on the terminal directly.
Each failure screen after a process start SHALL show the last 10 lines of that output.

#### Scenario: Output while connected
- **WHEN** a connected agent writes `debug-line` to standard error
- **THEN** the screen does not show `debug-line`

#### Scenario: Output before a failure
- **WHEN** the agent writes the lines `line-1` to `line-12` to standard error and exits
- **THEN** the failure screen shows `line-3` to `line-12`
- **AND** it does not show `line-2`

#### Scenario: Large output
- **WHEN** the agent writes 1 MiB to standard error before its `initialize` response
- **THEN** the screen shows `Connected`

### Requirement: Safe agent text
`lott` MUST NOT send a control character from agent text to the terminal.

#### Scenario: Escape sequence in the agent name
- **WHEN** the agent name contains a terminal escape sequence
- **THEN** the terminal does not receive that sequence

#### Scenario: Escape sequence in the error output
- **WHEN** a failure screen shows an error output line with a terminal escape sequence
- **THEN** the terminal does not receive that sequence

### Requirement: Messages after the handshake
`lott` SHALL answer each request from the agent that it does not serve with the JSON-RPC error -32601.
After the handshake, `lott` SHALL ignore each notification that it does not know and each line that is not a JSON-RPC 2.0 message.
The `acp-v1` and `acp-v2` capabilities list the messages that `lott` serves.

#### Scenario: Request from the agent
- **WHEN** a connected agent sends the request `fs/read_text_file`
- **THEN** `lott` answers with the error code -32601 and the same request id

#### Scenario: Notification and invalid line
- **WHEN** a connected agent sends the notification `_example/unknown` and then the line `hello`
- **THEN** `lott` continues to run
- **AND** the transcript does not show `hello`

### Requirement: Quit in each connection state
`lott` SHALL quit in each connection state when the user presses `Ctrl+C` two times within 2 seconds.

#### Scenario: Quit during the handshake
- **WHEN** the agent has not answered `initialize` and the user presses `Ctrl+C` two times within 2 seconds
- **THEN** `lott` exits with status 0

#### Scenario: Quit after a failure
- **WHEN** the screen shows an agent failure and the user presses `Ctrl+C` two times within 2 seconds
- **THEN** `lott` exits with status 0

### Requirement: Agent shutdown
When `lott` quits, it SHALL close the standard input of the agent.
If the agent still runs after 2 seconds, `lott` SHALL kill it with `SIGKILL`.
`lott` SHALL exit only after the agent process stops.
This also applies to `SIGINT`, `SIGTERM` and `SIGHUP`.
`lott` SHALL use the same steps when it stops an agent after a failure.

#### Scenario: Agent stops at end of input
- **WHEN** the user quits and the agent exits at the end of its input
- **THEN** `lott` sends no signal to the agent
- **AND** no agent process remains after `lott` exits

#### Scenario: Agent ignores end of input
- **WHEN** the user quits and the agent ignores the end of its input
- **THEN** `lott` kills the agent with `SIGKILL` after 2 seconds
- **AND** no agent process remains after `lott` exits

#### Scenario: Shutdown on SIGTERM
- **WHEN** `lott` receives `SIGTERM` while the agent runs
- **THEN** no agent process remains after `lott` exits

### Requirement: Agent restart
The action `agent.restart` SHALL stop the agent process with the steps of the `Agent shutdown` requirement, start the same agent command again and do the handshake.
When a live session is busy or has a queued prompt, `agent.restart` SHALL first ask `Restart the agent? Sessions that still work: N`. This confirmation SHALL take the keys in the context `confirm`, with no key guard.
After the handshake, `lott` SHALL open sessions again as the `sessions` capability defines.

#### Scenario: Restart after an exit
- **WHEN** the agent exited with status 1 and the user sends the draft `/restart`
- **THEN** the agent command starts a second time
- **AND** the new process gets an `initialize` request

#### Scenario: Restart while a session works
- **WHEN** the visible session is busy and the user runs `agent.restart`
- **THEN** the screen shows `Restart the agent? Sessions that still work: 1`
- **AND** the agent process continues to run until the user presses `y` or `Enter`

### Requirement: Failure of a restart
When the agent does not start or the handshake fails after `agent.restart`, each session that was live SHALL keep its timeline and SHALL stay disconnected.
A note in the visible session SHALL show the failure with its cause.
The user SHALL be able to run `agent.restart` again.

#### Scenario: Program is gone at the restart
- **WHEN** the user removes the agent program and runs `agent.restart`
- **THEN** the visible session shows a note with `Agent failed to start`
- **AND** the transcript still shows the earlier items

### Requirement: Agent start thread
`lott` SHALL start each agent process from one thread that runs until `lott` exits.
The thread that started an agent then never ends before `lott`. A parent-death signal of the agent on Linux comes only at the end of `lott`.

#### Scenario: Agent of version 1 after a downgrade
- **WHEN** the v2 agent selects version 1 and the supervisor of the v2 agent ends
- **THEN** the v1 agent process continues to run
- **AND** the v1 agent answers the requests of `lott`
