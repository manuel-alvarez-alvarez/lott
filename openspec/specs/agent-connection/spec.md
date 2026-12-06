# agent-connection Specification

## Purpose

The agent connection starts one agent process and does the ACP v1 handshake with it on stdio.

## Requirements

### Requirement: Agent command
The user SHALL name the agent command after `--`: `lott -- <program> [<argument>...]`.
`lott` SHALL pass each argument to the program without change and without a shell.
`lott` SHALL find a program name without `/` in `PATH`.

#### Scenario: Command with arguments
- **WHEN** the user runs `lott -- fake-agent --flag "two words" '$HOME'`
- **THEN** `fake-agent` receives the arguments `--flag`, `two words` and `$HOME`

### Requirement: Command line error
`lott` SHALL write a usage message to standard error and exit with status 2 when the command line names no agent command.
The same applies when an argument comes before `--`.
`lott` SHALL check the command line before it checks for a terminal.
`lott` MUST NOT change the terminal screen or input mode in this case.

#### Scenario: No arguments
- **WHEN** the user runs `lott`
- **THEN** standard error contains `lott -- <program> [<argument>...]`
- **AND** `lott` exits with status 2

#### Scenario: Nothing after the separator
- **WHEN** the user runs `lott --`
- **THEN** standard error contains `lott -- <program> [<argument>...]`
- **AND** `lott` exits with status 2

#### Scenario: Argument before the separator
- **WHEN** the user runs `lott --unknown -- fake-agent`
- **THEN** standard error contains `lott -- <program> [<argument>...]`
- **AND** `lott` exits with status 2
- **AND** no agent process starts

#### Scenario: No agent command and output on a pipe
- **WHEN** the user runs `lott` with standard output on a pipe
- **THEN** standard error contains `lott -- <program> [<argument>...]`
- **AND** `lott` exits with status 2

### Requirement: No agent without a terminal
`lott` MUST NOT start the agent when standard input or standard output is not a terminal.

#### Scenario: Output goes to a pipe
- **WHEN** the user starts `lott` with an agent command and standard output on a pipe
- **THEN** no agent process starts

### Requirement: One agent process
`lott` SHALL start exactly one agent process for each run.
The process SHALL get the working directory and the environment of `lott`.
`lott` MUST NOT start the agent again after a failure or an exit.

#### Scenario: Successful run
- **WHEN** the user starts `lott` with an agent command
- **THEN** the command starts one time
- **AND** the process has the working directory and the environment of `lott`

#### Scenario: Agent exits
- **WHEN** the agent process exits
- **THEN** the command does not start again

### Requirement: Initialize request
`lott` SHALL send the ACP `initialize` request as its first message on the standard input of the agent.
The request SHALL have `protocolVersion` 1 and `clientInfo` with the name `lott` and the `lott` version.
The request MUST NOT declare a client capability as supported.
Each message SHALL be one JSON-RPC 2.0 message in UTF-8 on one line.

#### Scenario: First message
- **WHEN** the agent reads its first line from standard input
- **THEN** the line is a JSON-RPC 2.0 `initialize` request
- **AND** `protocolVersion` is 1 and `clientInfo.name` is `lott`
- **AND** `clientInfo.version` is the `lott` version
- **AND** `clientCapabilities` declares no capability as supported

### Requirement: First screen before the agent answers
`lott` MUST NOT wait for the agent before it draws the first screen.

#### Scenario: Silent agent
- **WHEN** the user starts `lott` with an agent that writes nothing
- **THEN** `lott` draws the first screen

### Requirement: Connection state
The screen SHALL show `Connecting` from the start until the handshake succeeds or the connection fails.
`lott` SHALL set no time limit on the handshake.

#### Scenario: Agent has not answered
- **WHEN** the agent runs and does not answer `initialize`
- **THEN** the screen shows `Connecting`

#### Scenario: Slow agent
- **WHEN** the agent answers `initialize` correctly after 5 seconds
- **THEN** the screen shows `Connected`

### Requirement: Agent name
After a response to `initialize` with `protocolVersion` 1, the screen SHALL show `Connected` and the agent name.
The agent name SHALL be `agentInfo.title`.
Without a title, it SHALL be `agentInfo.name`.
Without `agentInfo`, it SHALL be the file name of the agent program.
`lott` SHALL send no `authenticate` request.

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
- **WHEN** the agent answers with a list of authentication methods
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
- It answers with a protocol version other than 1.
- It answers with a result that is not a valid `initialize` response.
- It writes a line to standard output that is not a JSON-RPC 2.0 message.

The screen SHALL then show `Handshake failed` and the cause.
`lott` SHALL stop the agent process and continue to run until the user quits.

#### Scenario: Error response
- **WHEN** the agent answers `initialize` with the error code -32603 and the message `boom`
- **THEN** the screen shows `Handshake failed`, `-32603` and `boom`

#### Scenario: Other protocol version
- **WHEN** the agent answers with `protocolVersion` 2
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
When the agent process exits or closes its standard output while `lott` runs, the screen SHALL show `Agent exited`.
The screen SHALL also show the exit status or the signal of the process.
This applies before and after the handshake, and replaces `Connecting` or `Connected`.
After `Handshake failed`, the screen SHALL keep the handshake failure.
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
`lott` SHALL answer each request from the agent with the JSON-RPC error -32601.
After the handshake, `lott` SHALL ignore notifications and lines that are not JSON-RPC 2.0 messages.

#### Scenario: Request from the agent
- **WHEN** a connected agent sends the request `fs/read_text_file`
- **THEN** `lott` answers with the error code -32601 and the same request id

#### Scenario: Notification and invalid line
- **WHEN** a connected agent sends a notification and then the line `hello`
- **THEN** the screen continues to show `Connected`

### Requirement: Quit in each connection state
The quit key `Ctrl+C` SHALL work in each connection state.

#### Scenario: Quit during the handshake
- **WHEN** the user presses `Ctrl+C` before the agent answers `initialize`
- **THEN** `lott` exits with status 0

#### Scenario: Quit after a failure
- **WHEN** the screen shows an agent failure and the user presses `Ctrl+C`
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
