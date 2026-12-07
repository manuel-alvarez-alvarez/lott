# command-line Specification

## Purpose

The command-line capability defines how the user starts `lott`: the two command forms, the options, the usage errors, the order of the checks at the start and the exit statuses.

## Requirements

### Requirement: Command forms
`lott` SHALL accept two forms: `lott [options] [<agent>]` and `lott [options] -- <program> [<argument>...]`.
In the first form, `<agent>` SHALL be an agent name. The capability `agent-catalog` owns how a name becomes a program.
In the second form, the user SHALL name the agent program after `--`.
Each option SHALL come before `<agent>` and before `--`.

#### Scenario: Agent name
- **WHEN** the configuration has `[agents.fake]` with `command = "fake-agent"` and the user runs `lott fake`
- **THEN** `lott` starts the program `fake-agent`

#### Scenario: Program after the separator
- **WHEN** the user runs `lott -- fake-agent`
- **THEN** `lott` starts the program `fake-agent`

#### Scenario: Option before the separator
- **WHEN** the user runs `lott --protocol 2 -- fake-agent`
- **THEN** `lott` starts the program `fake-agent` with no argument
- **AND** `lott` asks the agent for protocol version 2

### Requirement: Agent program after the separator
`lott` SHALL pass each argument after the program to the program without change and without a shell.
`lott` SHALL find a program name without `/` in `PATH`.
`lott` MUST NOT read an argument after `--` as an option of `lott`.

#### Scenario: Command with arguments
- **WHEN** the user runs `lott -- fake-agent --flag "two words" '$HOME'`
- **THEN** `fake-agent` receives the arguments `--flag`, `two words` and `$HOME`

#### Scenario: Option name after the separator
- **WHEN** the user runs `lott -- fake-agent --help --config x`
- **THEN** `fake-agent` receives the arguments `--help`, `--config` and `x`
- **AND** `lott` does not print the help

### Requirement: Default agent
A command line without an agent name and without `--` SHALL get its agent name from the setting `default_agent`.
The rules of an agent name of the command line SHALL apply to that value.

#### Scenario: Default agent from the configuration
- **WHEN** the configuration has `default_agent = "fake"` and `[agents.fake]` with `command = "fake-agent"`, and the user runs `lott`
- **THEN** `lott` starts the program `fake-agent`

#### Scenario: Agent name wins over the default
- **WHEN** the configuration has `default_agent = "fake"` and the agents `fake` and `other`, and the user runs `lott other`
- **THEN** `lott` starts the program of the agent `other`

#### Scenario: Default agent that does not exist
- **WHEN** the configuration has `default_agent = "gone"` and no agent `gone`, the registry is off, and the user runs `lott`
- **THEN** standard error contains `lott: unknown agent gone`
- **AND** `lott` exits with status 2

### Requirement: Run with no agent
With no agent name, no `--` and no value of `default_agent`, `lott` SHALL open the agent picker.
The capability `agent-catalog` owns the agent picker.
`lott` MUST NOT write a usage error in this case.

#### Scenario: No agent in a terminal
- **WHEN** the configuration file is empty and the user runs `lott` in a terminal
- **THEN** the agent picker opens
- **AND** no agent process starts before the user selects an agent

#### Scenario: No agent and output on a pipe
- **WHEN** the user runs `lott` with standard output on a pipe
- **THEN** `lott` exits with status 1
- **AND** standard error does not contain `usage:`

### Requirement: Options
`lott` SHALL accept each option of the option table.
An option that needs a value SHALL take the next argument as its value. This also applies to an argument that starts with `-`.
A long option with a value SHALL also accept the form `--<name>=<value>`.
`lott` MUST NOT accept two short options in one argument.

#### Scenario: Option table
- **WHEN** the user gives an option of this table
- **THEN** `lott` accepts it with the value of its row
- **AND** the capability of its row gets the effect

| Option | Value | Effect | Owner |
| --- | --- | --- | --- |
| `-c`, `--continue` | none | Open the newest stored session of the directory where `lott` started | `sessions` |
| `-r`, `--resume` | session ID, not necessary | Open the stored session with that ID. With no ID, open the session list | `sessions` |
| `--add-dir` | path | Add one directory to each session that `lott` makes. The user can repeat it | `sessions` |
| `--prompt` | text | Send the text as the first prompt | `command-line` |
| `--protocol` | `1` or `2` | Set the ACP version that `lott` asks for | `configuration` |
| `--config` | file | Read this configuration file | `configuration` |
| `--log` | file | Write the protocol log to this file | `configuration` |
| `--screen-reader` | none | Use the screen reader mode | `configuration` |
| `-h`, `--help` | none | Print the help and exit | `command-line` |
| `-V`, `--version` | none | Print the version and exit | `command-line` |

#### Scenario: Value with an equals sign
- **WHEN** the user runs `lott --protocol=2 -- fake-agent`
- **THEN** `lott` asks the agent for protocol version 2

#### Scenario: Value that starts with a hyphen
- **WHEN** the user runs `lott --prompt "-1 is wrong" -- fake-agent`
- **THEN** the first prompt has the text `-1 is wrong`

### Requirement: Session ID of the resume option
The argument after `-r` or `--resume` SHALL be the session ID when it exists and does not start with `-`.
In each other case, the option SHALL have no session ID.
The form `--resume=<id>` SHALL also give the session ID.

#### Scenario: Session ID before the separator
- **WHEN** the user runs `lott --resume s-42 -- fake-agent`
- **THEN** the session ID of the option is `s-42`
- **AND** the agent program is `fake-agent`

#### Scenario: No session ID before the separator
- **WHEN** the user runs `lott -r -- fake-agent`
- **THEN** the option has no session ID
- **AND** the session list opens after the handshake

#### Scenario: One word after the resume option
- **WHEN** the configuration has `default_agent = "fake"` and the user runs `lott -r abc`
- **THEN** the session ID of the option is `abc`
- **AND** the agent name is `fake`

### Requirement: First prompt option
With `--prompt <text>`, `lott` SHALL send the text as the first prompt of the first session of the run.
Without `--continue` and `--resume`, that session SHALL be the new session.
With `--continue` or `--resume`, `lott` SHALL send the text after the stored session opens.
`lott` SHALL send the text one time. When that session does not open, `lott` MUST NOT send the text.

#### Scenario: First prompt of a new session
- **WHEN** the user runs `lott --prompt "fix the test" -- fake-agent` and the agent answers `session/new`
- **THEN** `lott` sends `session/prompt` with one text block `fix the test`
- **AND** a second new session of the run gets no prompt from `lott`

#### Scenario: First prompt after a resume
- **WHEN** the user runs `lott --resume s-42 --prompt "go on" -- fake-agent`
- **THEN** `lott` sends `session/prompt` with the text `go on` only after the session `s-42` is open

#### Scenario: Session does not open
- **WHEN** the user runs `lott --prompt "fix the test" -- fake-agent` and the agent answers `initialize` with an error
- **THEN** `lott` sends no `session/prompt` request

### Requirement: Help option
When `lott` reads `-h` or `--help`, it SHALL print the help to standard output and exit with status 0.
The first line of the help SHALL be the usage line. The help SHALL have one line for each option of the option table, with its names and its effect.
`lott` SHALL do this before it checks for a terminal, reads the configuration file or starts an agent.

#### Scenario: Help on a pipe
- **WHEN** the user runs `lott --help` with standard output on a pipe
- **THEN** the first line of standard output is `usage: lott [options] [<agent>] | lott [options] -- <program> [<argument>...]`
- **AND** standard output contains `--continue`, `--resume`, `--add-dir`, `--prompt`, `--protocol`, `--config`, `--log`, `--screen-reader`, `--help` and `--version`
- **AND** `lott` exits with status 0

#### Scenario: Help with a broken configuration file
- **WHEN** the configuration file is not valid TOML and the user runs `lott -h`
- **THEN** `lott` prints the help
- **AND** `lott` exits with status 0

### Requirement: Version option
When `lott` reads `-V` or `--version`, it SHALL print one line `lott <version>` to standard output and exit with status 0.
`<version>` SHALL be the `lott` version that the `initialize` request has.
`lott` SHALL do this before it checks for a terminal, reads the configuration file or starts an agent.

#### Scenario: Version on a pipe
- **WHEN** the `lott` version is `0.3.0` and the user runs `lott --version` with standard output on a pipe
- **THEN** standard output is the one line `lott 0.3.0`
- **AND** `lott` exits with status 0
- **AND** no agent process starts

### Requirement: Arguments from left to right
`lott` SHALL read the arguments from left to right.
`lott` SHALL stop at the first of these: a help option, a version option, a usage error.
An argument that is the value of an option SHALL NOT be a help option or a version option.

#### Scenario: Help before a fault
- **WHEN** the user runs `lott --help --frob`
- **THEN** `lott` prints the help and exits with status 0

#### Scenario: Fault before help
- **WHEN** the user runs `lott --frob --help`
- **THEN** standard error contains `lott: unknown option --frob`
- **AND** `lott` exits with status 2

#### Scenario: Help as a value
- **WHEN** the user runs `lott --prompt --help -- fake-agent`
- **THEN** the first prompt has the text `--help`
- **AND** `lott` does not print the help

### Requirement: Usage error
For each fault of the usage error table, `lott` SHALL write two lines to standard error. It SHALL then exit with status 2.
The first line SHALL be `lott: ` and the cause of the row.
The second line SHALL be `usage: lott [options] [<agent>] | lott [options] -- <program> [<argument>...]`.
`lott` MUST NOT change the terminal, read the configuration file or start an agent process in this case.

#### Scenario: Usage error table
- **WHEN** the user runs the command of a row of this table
- **THEN** the first line of standard error is `lott: ` and the cause of the row
- **AND** the second line of standard error is the usage line
- **AND** `lott` exits with status 2

| Fault | Command | Cause |
| --- | --- | --- |
| An unknown option | `lott --frob -- fake-agent` | `unknown option --frob` |
| Two short options in one argument | `lott -cV` | `unknown option -cV` |
| No value for an option that needs one | `lott --config` | `option --config needs a value` |
| A value for an option that takes none | `lott --continue=1` | `option --continue takes no value` |
| An option other than `--add-dir` two times | `lott -c --continue` | `option --continue given two times` |
| `--continue` together with `--resume` | `lott -c -r` | `--continue and --resume exclude each other` |
| A protocol value other than 1 or 2 | `lott --protocol 3` | `--protocol must be 1 or 2` |
| No program after `--` | `lott --` | `no program after --` |
| An argument after the agent name | `lott fake other` | `unexpected argument other` |
| An option after the agent name | `lott fake --continue` | `unexpected argument --continue` |
| An agent name together with `--` | `lott fake -- fake-agent` | `an agent name and -- exclude each other` |
| A path of `--add-dir` that is not a directory | `lott --add-dir /none` | `--add-dir: not a directory: /none` |
| A `--prompt` text that is empty or has only white space | `lott --prompt ""` | `--prompt needs a text` |

#### Scenario: Terminal and agent stay untouched
- **WHEN** the user runs `lott --frob -- fake-agent` in a terminal
- **THEN** the terminal does not change to the alternate screen
- **AND** no agent process starts
- **AND** standard error contains `-- <program> [<argument>...]`

#### Scenario: Usage error and output on a pipe
- **WHEN** the user runs `lott --` with standard output on a pipe
- **THEN** standard error contains `lott: no program after --`
- **AND** `lott` exits with status 2

### Requirement: Order of the checks at the start
`lott` SHALL do these steps in this order: read the command line, read the configuration file, check the terminal, find the agent of a name, take the terminal.
A fault at one step SHALL stop `lott` before the later steps.
The capability `configuration` owns the faults of the configuration file. The capability `app-shell` owns the terminal check.

#### Scenario: Usage error before the configuration file
- **WHEN** the configuration file is not valid TOML and the user runs `lott --frob`
- **THEN** standard error contains `lott: unknown option --frob`
- **AND** standard error does not contain the path of the configuration file

#### Scenario: Configuration fault before the terminal check
- **WHEN** the configuration file is not valid TOML and the user runs `lott -- fake-agent` with standard output on a pipe
- **THEN** standard error contains the path of the configuration file
- **AND** `lott` exits with status 2

#### Scenario: Terminal check before the agent name
- **WHEN** no agent has the name `gone` and the user runs `lott gone` with standard output on a pipe
- **THEN** `lott` exits with status 1
- **AND** standard error does not contain `unknown agent`

### Requirement: Unknown agent name
When the capability `agent-catalog` finds no agent for a name, the first line of standard error SHALL be `lott: unknown agent <name>`.
The second line SHALL be `configured agents: ` and the names of the configuration in alphabetical order, with `, ` between them. With no name, it SHALL end with `none`.
When `lott` did not get the registry index and has no cache of it, a third line SHALL be `registry not reachable`.
`lott` SHALL then exit with status 2 and MUST NOT change the terminal.

#### Scenario: Name that nobody has
- **WHEN** the configuration has the agents `zed` and `fake`, the registry index has no `gone`, and the user runs `lott gone`
- **THEN** standard error has the lines `lott: unknown agent gone` and `configured agents: fake, zed`
- **AND** `lott` exits with status 2
- **AND** the terminal does not change to the alternate screen

#### Scenario: No configured agent and no registry
- **WHEN** the configuration file is empty, the registry server does not answer, no cache exists, and the user runs `lott gone`
- **THEN** standard error has the lines `lott: unknown agent gone`, `configured agents: none` and `registry not reachable`
- **AND** `lott` exits with status 2

#### Scenario: Registry is off
- **WHEN** the configuration has `registry.enabled = false` and no agent, and the user runs `lott claude-acp`
- **THEN** standard error has the line `lott: unknown agent claude-acp`
- **AND** standard error does not contain `registry not reachable`

### Requirement: Additional directories
For each `--add-dir <path>`, `lott` SHALL make the path absolute against the directory where `lott` started.
`lott` SHALL resolve each `.` part, each `..` part and each symbolic link of the path.
`lott` SHALL keep the order of the command line and SHALL drop a directory that it already has.

#### Scenario: Relative path
- **WHEN** `lott` starts in `/work/app` and the user runs `lott --add-dir ../lib -- fake-agent`
- **THEN** the one additional directory is `/work/lib`

#### Scenario: Same directory two times
- **WHEN** `lott` starts in `/work/app` and the user runs `lott --add-dir /work/docs --add-dir ../lib --add-dir /work/docs/. -- fake-agent`
- **THEN** the additional directories are `/work/docs` and `/work/lib`, in this order

### Requirement: Exit statuses
`lott` SHALL exit with the status of the exit status table.
The capability `app-shell` owns the rules of the signals and of a crash.

#### Scenario: Exit status table
- **WHEN** `lott` ends for a cause of this table
- **THEN** the exit status is the status of the row

| Status | Cause |
| --- | --- |
| 0 | The user quits `lott`, also from a failure screen and from the agent picker. |
| 0 | `lott` prints the help or the version. |
| 1 | Standard input or standard output is not a terminal, or the terminal cannot show `lott`. |
| 2 | A usage error, or a fault of the configuration file at the start. |
| 2 | An unknown agent name, or a quarantined agent that the command line names. |
| 129 | The signal `SIGHUP`. |
| 130 | The signal `SIGINT`. |
| 143 | The signal `SIGTERM`. |
| Not 0 | An internal crash. |

#### Scenario: Quit after an agent failure
- **WHEN** the user runs `lott -- no-such-program`, the screen shows `Agent failed to start`, and the user quits
- **THEN** `lott` exits with status 0
