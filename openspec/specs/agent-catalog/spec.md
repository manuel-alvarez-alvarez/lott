# agent-catalog Specification

## Purpose

The agent catalog capability turns an agent name into a program to start. It owns the named agents, the agents of the ACP registry with their download, checks and consent, and the agent picker.

## Requirements

### Requirement: Named agent
`lott` SHALL read each table `[agents.<name>]` of the configuration as one named agent with `command`, `args` and `env`.
For the agent name `<name>`, `lott` SHALL start `command` with the entries of `args` as its arguments.
`lott` SHALL find a `command` without `/` in `PATH`.
`lott` MUST NOT split `command` at spaces and MUST NOT use a shell. `lott` MUST NOT expand `~` or a variable in it.

#### Scenario: Named agent with arguments
- **WHEN** the configuration has `[agents.fake]` with `command = "fake-agent"` and `args = ["--flag", "two words"]`, and the user runs `lott fake`
- **THEN** `fake-agent` receives the arguments `--flag` and `two words`

#### Scenario: Command with a space
- **WHEN** the configuration has `[agents.fake]` with `command = "fake-agent --flag"` and the user runs `lott fake`
- **THEN** `lott` looks for one program with the name `fake-agent --flag`
- **AND** the screen shows `Agent failed to start`

### Requirement: Environment of a named agent
The process of a named agent SHALL get the environment of `lott` and each entry of `env`.
An entry of `env` SHALL replace a variable of `lott` with the same name.

#### Scenario: Entry replaces a variable
- **WHEN** `lott` has `FAKE_MODE=a` and `HOME=/home/u`, and the agent `fake` has `env = { FAKE_MODE = "b" }`
- **THEN** the agent process has `FAKE_MODE=b` and `HOME=/home/u`

### Requirement: Faults of a named agent
The name of a named agent SHALL match `^[a-z][a-z0-9-]*$`.
An entry with a different name, or without `command`, SHALL be a setting fault.
`lott` SHALL ignore that entry and SHALL write a note with the name of the entry and the cause.
All other entries SHALL apply.

#### Scenario: Entry without a command
- **WHEN** the configuration has `[agents.broken]` with only `args = ["x"]`, and `[agents.fake]` with `command = "fake-agent"`
- **THEN** a note shows `agents.broken: no command`
- **AND** `lott fake` starts `fake-agent`
- **AND** `lott` has no agent with the name `broken`

#### Scenario: Name that is not valid
- **WHEN** the configuration has `[agents.My_Agent]` with `command = "fake-agent"`
- **THEN** a note shows `agents.My_Agent: name is not valid`
- **AND** the agent picker has no row `My_Agent`

### Requirement: Resolution order
For an agent name, `lott` SHALL use the named agent of the configuration that has this name.
If none has it and `registry.enabled` is true, `lott` SHALL use the registry entry whose `id` is the name.
When no registry entry has it, the name SHALL be unknown. The capability `command-line` owns the result.
A named agent SHALL hide a registry entry with the same name.

#### Scenario: Configured name hides a registry ID
- **WHEN** the configuration has `[agents.claude-acp]` with `command = "fake-agent"`, the index has the ID `claude-acp`, and the user runs `lott claude-acp`
- **THEN** `lott` starts `fake-agent`
- **AND** no consent dialog shows

#### Scenario: Name only in the registry
- **WHEN** the configuration has no agent, the index has the ID `amp-acp`, and the user runs `lott amp-acp`
- **THEN** the consent dialog for `amp-acp` shows

### Requirement: Registry switch
When `registry.enabled` is false, `lott` MUST NOT send a request of this capability: no index, no quarantine list and no archive.
`lott` SHALL then find no registry entry for a name, and the agent picker SHALL list only named agents.

#### Scenario: Registry off
- **WHEN** the configuration has `registry.enabled = false` and `[agents.fake]`, and the user runs `lott`
- **THEN** the agent picker has the one row `fake`
- **AND** `lott` sends no HTTP request

### Requirement: Network rules
Each request of this capability SHALL use an `https` address.
`lott` SHALL follow 10 redirects at most (reason: the common limit of HTTP clients), each to an `https` address.
A different scheme or one more redirect SHALL make the request fail.
A value of `registry.url` or `registry.quarantine_url` that is not an `https` address SHALL be a setting that is not valid.

#### Scenario: Plain HTTP address in the configuration
- **WHEN** the configuration has `registry.url = "http://mirror.example/registry.json"`
- **THEN** a note shows `registry.url`
- **AND** `lott` sends no request to `mirror.example`

#### Scenario: Redirect to plain HTTP
- **WHEN** the archive server answers with a redirect to `http://cdn.example/a.tar.gz`
- **THEN** the download fails
- **AND** `lott` sends no request to `http://cdn.example/a.tar.gz`

### Requirement: Registry index request
`lott` SHALL get the index from `registry.url` with a time limit of 10 seconds (reason: the start must not hang).
The body limit SHALL be 5 MiB (reason: the index has about 75 KiB, and a much larger body is a fault).
The request SHALL fail for each of these causes: no connection, the time limit, a larger body, a status other than 200 and 304.
It SHALL also fail when the body is not a JSON object with a list `agents`.

#### Scenario: Slow registry server
- **WHEN** the registry server does not answer for 10 seconds and no cache exists
- **THEN** the agent picker shows `Registry not reachable`

#### Scenario: Body that is too large
- **WHEN** the registry server sends a body of 6 MiB
- **THEN** the request fails
- **AND** `lott` writes no cache file

#### Scenario: Body that is not an index
- **WHEN** the registry server answers 200 with the body `[]`
- **THEN** the request fails

### Requirement: Time of the index request
`lott` SHALL send the index request only when it needs the index and the cache is too old.
The cache is too old when it is missing or older than `registry.max_age_hours`.
`lott` needs the index for an agent name that the configuration does not have, and for the agent picker.
In each other case `lott` MUST NOT contact the registry.

#### Scenario: Program after the separator
- **WHEN** the user runs `lott -- fake-agent`
- **THEN** `lott` sends no HTTP request

#### Scenario: Fresh cache
- **WHEN** the cache of the index is 2 hours old and the user opens the agent picker
- **THEN** `lott` sends no HTTP request
- **AND** the agent picker lists the agents of the cache

#### Scenario: Old cache
- **WHEN** the cache of the index is 25 hours old, `registry.max_age_hours` is 24, and the user opens the agent picker
- **THEN** `lott` sends one index request

### Requirement: Index cache
After a status 200, the cache file `registry.json` SHALL hold the body, the `ETag` and the time of the response.
When the cache has an `ETag`, the index request SHALL have the header `If-None-Match` with that value.
After a status 304, `lott` SHALL keep the stored body. It SHALL set the stored time to the time of the response.
A request that fails MUST NOT change the cache file.

#### Scenario: Not modified
- **WHEN** the cache has the `ETag` `"abc"` and is 25 hours old, and the server answers 304
- **THEN** the request had the header `If-None-Match: "abc"`
- **AND** the agent picker lists the agents of the cache
- **AND** a second start one hour later sends no index request

#### Scenario: New index
- **WHEN** the server answers 200 with the `ETag` `"def"` and an index with the agent `amp-acp`
- **THEN** the file `registry.json` in the cache directory holds that index and `"def"`

### Requirement: Registry that is not reachable
When the index request fails and a cache exists, `lott` SHALL use the cache. The agent picker SHALL then show `Registry from <date>`.
`<date>` SHALL be the local date of the stored time in the form `YYYY-MM-DD`.
When the request fails and no cache exists, the agent picker SHALL show `Registry not reachable` and SHALL list the named agents.

#### Scenario: Offline with a cache
- **WHEN** the cache is from 3 December 2026, it is 25 hours old or more, and the registry server does not answer
- **THEN** the agent picker shows `Registry from 2026-12-03`
- **AND** the agent picker lists the agents of the cache

#### Scenario: Offline without a cache
- **WHEN** no cache exists, the registry server does not answer, and the configuration has the agent `fake`
- **THEN** the agent picker shows `Registry not reachable`
- **AND** the agent picker has the one row `fake`

### Requirement: Tolerant index format
`lott` SHALL ignore each unknown key of the index and of an entry.
`lott` SHALL skip an entry without a valid `id`, a `name`, a valid `version` or a usable `distribution`. It SHALL load each other entry.
An `id` SHALL match `^[a-z][a-z0-9-]*$`, and a `version` SHALL match `^[0-9]+\.[0-9]+\.[0-9]+$` (reason: the two are parts of a cache path).
For two entries with one `id`, `lott` SHALL load the first.

#### Scenario: Unknown keys
- **WHEN** the index has the top-level key `extensions` and an entry `amp-acp` with the unknown key `preview`
- **THEN** the agent picker has the row of `amp-acp`

#### Scenario: Entry that is not complete
- **WHEN** the index has one entry without `version`, one entry with `"distribution": {}`, and the valid entry `amp-acp`
- **THEN** the agent picker has exactly one registry row, the row of `amp-acp`

#### Scenario: Version that is not a version
- **WHEN** an entry has `"id": "evil"` and `"version": "../../x"`
- **THEN** the agent picker has no row `evil`

### Requirement: Usable distribution
A `distribution` SHALL be usable when it has one usable kind or more.
The kinds `npx` and `uvx` SHALL be usable with a string `package`.
The kind `binary` SHALL be usable with one target or more that has a string `archive` and a string `cmd`.
`lott` SHALL ignore each other kind, and each target and kind that is not usable.

#### Scenario: Unknown kind only
- **WHEN** an entry has `"distribution": {"docker": {"image": "x"}}`
- **THEN** the agent picker has no row for the entry

#### Scenario: One usable kind of two
- **WHEN** an entry has `npx` without `package` and `binary` with a complete target for this platform
- **THEN** the agent picker has the row of the entry
- **AND** `lott` uses `binary` for it

### Requirement: Quarantine list
`lott` SHALL get the quarantine list from `registry.quarantine_url` each time that it sends an index request.
The list SHALL be a JSON object that maps an agent ID to a reason. A reason that is not a string SHALL read as `no reason given`.
The time limit, the body limit, the `ETag` rules and the failure rules of the index SHALL apply. The cache file SHALL be `quarantine.json` in the cache directory.
When the request fails and a cache exists, `lott` SHALL use the cache.

#### Scenario: Quarantine list from the server
- **WHEN** the quarantine server answers `{"fast-agent": "Broken wheel"}` and the index has `fast-agent`
- **THEN** the row of `fast-agent` in the agent picker shows `quarantined: Broken wheel`
- **AND** the file `quarantine.json` in the cache directory holds that list

#### Scenario: Quarantine server fails with a cache
- **WHEN** the cache lists `fast-agent` and the quarantine server answers with status 500
- **THEN** the row of `fast-agent` shows `quarantined`

### Requirement: Quarantined agent
`lott` MUST NOT start, download or install a registry agent whose ID is in the quarantine list.
When the user accepts its row in the agent picker, the picker SHALL stay open. A footer message SHALL show `This agent is quarantined: <reason>`.
When the user names it on the command line, standard error SHALL get `lott: agent <id> is quarantined: <reason>`. `lott` SHALL then exit with status 2 and MUST NOT change the terminal.

#### Scenario: Quarantined agent in the picker
- **WHEN** the quarantine list has `fast-agent` with the reason `Broken wheel`, and the user presses `Enter` on its row
- **THEN** the footer shows `This agent is quarantined: Broken wheel`
- **AND** no consent dialog shows and no process starts

#### Scenario: Quarantined agent on the command line
- **WHEN** the quarantine list has `fast-agent` with the reason `Broken wheel`, and the user runs `lott fast-agent`
- **THEN** standard error contains `lott: agent fast-agent is quarantined: Broken wheel`
- **AND** `lott` exits with status 2

#### Scenario: Named agent with a quarantined name
- **WHEN** the quarantine list has `fast-agent`, and the configuration has `[agents.fast-agent]` with `command = "fake-agent"`
- **THEN** `lott fast-agent` starts `fake-agent`

### Requirement: Quarantine list that is not available
When `lott` has no quarantine list from the server and none from the cache, it SHALL quarantine no agent.
The consent dialog SHALL then show the line `The quarantine list is not available`.

#### Scenario: No quarantine list
- **WHEN** the quarantine server does not answer, no cache of the list exists, and the user selects `amp-acp` in the agent picker
- **THEN** the consent dialog shows `The quarantine list is not available`
- **AND** `Enter` starts the agent

### Requirement: Distribution choice
For a registry entry, `lott` SHALL use the first kind of `registry.prefer` that the entry has and that can run.
`binary` can run when the entry has a target for the platform key of this system.
`npx` can run when a program `npx` is in `PATH`. `uvx` can run when a program `uvx` is in `PATH`.
`lott` MUST NOT use a kind that is not in `registry.prefer`.

#### Scenario: Binary first
- **WHEN** an entry has `binary` with a target for this platform and `npx`, and `registry.prefer` has its default
- **THEN** `lott` uses `binary`

#### Scenario: No target for this platform
- **WHEN** an entry has `binary` with only a `windows-x86_64` target and `npx`, and `npx` is in `PATH`
- **THEN** `lott` uses `npx`

#### Scenario: Order from the configuration
- **WHEN** the configuration has `registry.prefer = ["npx", "binary"]`, an entry has the two kinds, and `npx` is in `PATH`
- **THEN** `lott` uses `npx`

### Requirement: Platform key
`lott` SHALL find a binary target with the platform key of the platform key table.
A Linux system SHALL be a musl system when the file `/lib/ld-musl-x86_64.so.1` or `/lib/ld-musl-aarch64.so.1` exists.
On a musl system `lott` MUST NOT use the target without `-musl` (reason: it is the rule of the registry).
A system that is not in the table SHALL have no platform key.

#### Scenario: Platform key table
- **WHEN** `lott` runs on a system of this table
- **THEN** it uses only the target with the key of the row

| System | Platform key |
| --- | --- |
| macOS on ARM 64 | `darwin-aarch64` |
| macOS on x86-64 | `darwin-x86_64` |
| Linux on ARM 64, not musl | `linux-aarch64` |
| Linux on x86-64, not musl | `linux-x86_64` |
| Linux on ARM 64, musl | `linux-aarch64-musl` |
| Linux on x86-64, musl | `linux-x86_64-musl` |

#### Scenario: Musl system without a musl target
- **WHEN** `lott` runs on a musl system on x86-64 and an entry has `binary` with only `linux-x86_64`
- **THEN** `binary` cannot run for this entry

### Requirement: Entry that cannot run here
When no kind of an entry can run, the entry SHALL be not available.
It SHALL have one reason for each kind that it has, in the order of `registry.prefer`.
The reasons SHALL be `needs npx`, `needs uvx` and `no build for <platform key>`. Without a platform key, the last reason SHALL be `no build for this system`.
When the entry has no kind of `registry.prefer`, the one reason SHALL be `no distribution in registry.prefer`.

#### Scenario: Two reasons in the order of the setting
- **WHEN** `lott` runs on `linux-aarch64-musl`, `npx` is not in `PATH`, and an entry has `npx` and `binary` without that target
- **THEN** the reasons of the entry are `no build for linux-aarch64-musl` and `needs npx`, in this order

#### Scenario: Kind that the user removed
- **WHEN** the configuration has `registry.prefer = ["npx"]` and an entry has only `binary`
- **THEN** the reason of the entry is `no distribution in registry.prefer`

### Requirement: Selection of an entry that cannot run
When the user accepts the row of an entry that cannot run, the agent picker SHALL stay open.
A footer message SHALL show `Not available here: ` and the reasons of the entry, with `; ` between them.
`lott` MUST NOT show the consent dialog for such an entry.

#### Scenario: Missing program and missing build
- **WHEN** the reasons of an entry are `no build for linux-aarch64-musl` and `needs npx`, and the user presses `Enter` on its row
- **THEN** the footer shows `Not available here: no build for linux-aarch64-musl; needs npx`
- **AND** the agent picker stays open
- **AND** no consent dialog shows

### Requirement: Start command of a package agent
For the kind `npx`, `lott` SHALL start `npx --yes <package>` and then each entry of `args` of the distribution.
For the kind `uvx`, `lott` SHALL start `uvx <package>` and then each entry of `args`.
`lott` SHALL use the `package` string exactly as the index has it.

#### Scenario: Package with arguments
- **WHEN** the entry `auggie` has `npx` with `"package": "@augmentcode/auggie@0.37.0"` and `"args": ["--acp"]`, and the user starts it
- **THEN** `lott` starts `npx` with the arguments `--yes`, `@augmentcode/auggie@0.37.0` and `--acp`

#### Scenario: Python package
- **WHEN** the entry `minion-code` has `uvx` with `"package": "minion-code@0.1.44"` and no `args`
- **THEN** `lott` starts `uvx` with the one argument `minion-code@0.1.44`

### Requirement: Start command of a binary agent
For the kind `binary`, `lott` SHALL start the installed program of the target.
Its arguments SHALL be the entries of `args` of the target.

#### Scenario: Binary with arguments
- **WHEN** the target of `amp-acp` has `"cmd": "./amp-acp"` and `"args": ["--stdio"]`, and version `0.13.0` is installed
- **THEN** `lott` starts the file `agents/amp-acp/0.13.0/amp-acp` of the cache directory with the one argument `--stdio`

### Requirement: Environment of a registry agent
The process of a registry agent SHALL get the environment of `lott` and each entry of `env`.
`env` SHALL be the one of the kind that `lott` uses. For `binary`, it SHALL be the one of the target.
An entry of `env` SHALL replace a variable of `lott` with the same name.

#### Scenario: Entry of the index
- **WHEN** the `npx` distribution of `auggie` has `"env": {"AUGMENT_DISABLE_AUTO_UPDATE": "1"}` and the user starts it
- **THEN** the agent process has `AUGMENT_DISABLE_AUTO_UPDATE=1`

### Requirement: Archive download
To install a binary agent, `lott` SHALL download the `archive` address of the target into the cache directory `agents/<id>/`.
The body limit SHALL be 500 MiB (reason: the archives of the registry have tens of megabytes, and a much larger body is a fault).
The download SHALL fail when no byte arrives for 30 seconds (reason: a dead connection must not hang the start).
The download SHALL have no other time limit.

#### Scenario: Archive that is too large
- **WHEN** the archive server sends more than 500 MiB
- **THEN** the install fails with the cause `archive is larger than 500 MiB`
- **AND** no file of the download stays in the cache directory

#### Scenario: Connection that stops
- **WHEN** the archive server sends 1 MiB and then nothing for 30 seconds
- **THEN** the install fails with the cause `download stopped`

### Requirement: Checksum
When the target has `sha256`, `lott` SHALL compute the SHA-256 of the downloaded bytes before it extracts them.
The comparison SHALL ignore the case of the hexadecimal digits.
When the two values differ, `lott` SHALL delete the downloaded file, and the install SHALL fail with the cause `Checksum mismatch for <id>`.
When the target has no `sha256`, `lott` SHALL install without this check.

#### Scenario: Wrong checksum
- **WHEN** the user runs `lott amp-acp` and the target has a `sha256` that is not the SHA-256 of the archive
- **THEN** the start view shows `Could not install Amp` and `Checksum mismatch for amp-acp`
- **AND** the cache directory has no file of `amp-acp`
- **AND** no agent process starts

#### Scenario: Checksum in upper case
- **WHEN** the target has the correct `sha256` in upper case letters
- **THEN** the install continues

#### Scenario: No checksum
- **WHEN** the target has no `sha256` and the user approved the start
- **THEN** the install continues

### Requirement: Archive format
`lott` SHALL select the format from the end of the path of the `archive` address, without the query part.
The archive formats SHALL be `.zip`, `.tar.gz`, `.tgz`, `.tar.bz2` and `.tbz2`.
Each other download SHALL be a raw binary: the downloaded file is the program.

#### Scenario: Archive format table
- **WHEN** the `archive` address of a target has a path of this table
- **THEN** `lott` reads the download as the format of the row

| Path of the address | Format |
| --- | --- |
| `/v1/agent.zip` | zip archive |
| `/v1/agent.tar.gz` | tar archive with gzip |
| `/v1/agent.tgz` | tar archive with gzip |
| `/v1/agent.tar.bz2` | tar archive with bzip2 |
| `/v1/agent.tbz2` | tar archive with bzip2 |
| `/v1/agent-linux-x86_64` | raw binary |
| `/v1/agent.tar.xz` | raw binary |
| `/dl?file=agent.zip` | raw binary |

### Requirement: Safe extraction
`lott` SHALL extract an archive only into the directory of the install.
An entry with an absolute path or a `..` part SHALL make the install fail with the cause `unsafe archive`. A link that points outside that directory SHALL do the same.
`lott` SHALL skip an entry that is not a file, a directory or a link.
The install SHALL fail with the cause `archive is too large` when the extracted files have more than 2 GiB in total (reason: a small archive can expand without limit).

#### Scenario: Entry with a parent part
- **WHEN** the archive has the entry `../../.bashrc`
- **THEN** the install fails with the cause `unsafe archive`
- **AND** no file exists outside the cache directory `agents/`

#### Scenario: Link that points outside
- **WHEN** the archive has a symbolic link `bin` that points to `/usr/bin`
- **THEN** the install fails with the cause `unsafe archive`

### Requirement: Program of a binary target
To find the program, `lott` SHALL replace each `\` of `cmd` with `/`. It SHALL then remove one `./` at the start.
The install SHALL fail with the cause `unsafe cmd` when the result is an absolute path or has a `..` part.
`lott` SHALL join the result to the version directory. The install SHALL fail with the cause `cmd not found: <cmd>` when no file has this path.
`lott` SHALL give the file the execute permission.

#### Scenario: Command path table
- **WHEN** a target has a `cmd` of this table
- **THEN** the program is the path of the row in the version directory, or the install fails with the cause of the row

| `cmd` | Result |
| --- | --- |
| `./amp-acp` | `amp-acp` |
| `amp-acp` | `amp-acp` |
| `./dist-package\cursor-agent` | `dist-package/cursor-agent` |
| `/usr/bin/env` | fails: `unsafe cmd` |
| `./../x` | fails: `unsafe cmd` |

#### Scenario: Program is not in the archive
- **WHEN** a target has `"cmd": "./agent"` and the archive has only the file `README`
- **THEN** the install fails with the cause `cmd not found: ./agent`

### Requirement: Raw binary
For a raw binary, `lott` SHALL store the downloaded file in the version directory with the path that `cmd` gives.

#### Scenario: Raw binary with a name
- **WHEN** the address is `https://example.com/v1/sigit-linux-x86_64` and the target has `"cmd": "./sigit"`
- **THEN** the program is the file `sigit` in the version directory
- **AND** the file has the execute permission

### Requirement: Complete install or no install
`lott` SHALL do the download and the extraction in a temporary directory in `agents/<id>/`.
`lott` SHALL give that directory the name `<version>` only after each check of the install passed.
When the install fails or the user cancels it, `lott` SHALL remove the temporary directory.
The directory `agents/<id>/<version>/` SHALL thus exist only for a complete install.

#### Scenario: Install that fails
- **WHEN** the install of `amp-acp` at `0.13.0` fails with `unsafe archive`
- **THEN** the directory `agents/amp-acp/0.13.0/` does not exist
- **AND** the directory `agents/amp-acp/` has no temporary directory

### Requirement: Installed version
`lott` SHALL start the version of an entry that the index names, or the installed version after the user chose `Keep`.
When the directory `agents/<id>/<version>/` of the version to start exists, `lott` SHALL start its program. `lott` MUST NOT then send a request to the archive address.

#### Scenario: Start without the network
- **WHEN** `amp-acp` is installed at `0.13.0`, the cache of the index is 2 hours old and names `0.13.0`, and the user runs `lott amp-acp`
- **THEN** `lott` sends no HTTP request
- **AND** the program of `agents/amp-acp/0.13.0/` starts

#### Scenario: Start of a kept version
- **WHEN** `amp-acp` is installed at `0.12.0`, the index names `0.13.0`, and the user chooses `Keep 0.12.0`
- **THEN** the program of `agents/amp-acp/0.12.0/` starts

### Requirement: New version of an installed agent
When the index names a version that is not installed and the user chose `Update`, `lott` SHALL install it after the consent of the user.
Each older version SHALL stay beside it during the install.
After the new version started and the handshake succeeded, `lott` SHALL remove each other version directory of that agent.
`lott` MUST NOT remove a version directory in each other case.

#### Scenario: Old version goes after the handshake
- **WHEN** `amp-acp` is installed at `0.12.0`, the index names `0.13.0`, the user chooses `Update` and approves it, and the handshake of `0.13.0` succeeds
- **THEN** the directory `agents/amp-acp/0.13.0/` exists
- **AND** the directory `agents/amp-acp/0.12.0/` does not exist

#### Scenario: Handshake of the new version fails
- **WHEN** `amp-acp` is installed at `0.12.0` and the handshake of the new `0.13.0` fails
- **THEN** the directory `agents/amp-acp/0.12.0/` exists

### Requirement: Consent dialog
Before `lott` downloads or starts a registry agent, it SHALL look for an approval in `consent.json`. An approval names one ID, one version and one kind.
Without an approval, `lott` SHALL show the consent dialog: a confirmation of the context `confirm`, with the key guard.
`confirm.yes` SHALL approve and continue. `confirm.no` SHALL go back with no approval.
Before the approval, `lott` MUST NOT send a request to an archive address. It MUST NOT start a program of the registry.

#### Scenario: First start asks
- **WHEN** `consent.json` is empty and the user runs `lott amp-acp`
- **THEN** the consent dialog shows
- **AND** `lott` sends no request to the archive address
- **AND** no agent process runs

#### Scenario: Approve
- **WHEN** the consent dialog for `amp-acp` shows and the user presses `Enter` after the key guard
- **THEN** the download of the archive starts

#### Scenario: Go back
- **WHEN** the consent dialog shows and the user presses `Esc`
- **THEN** `consent.json` has no approval for the agent
- **AND** no download starts

### Requirement: Content of the consent dialog
The consent dialog SHALL be a band with the title `Registry agent`, with each line of the consent line table, in order.
The command line SHALL show the program and each argument with one space between them. An argument that is empty or has a space SHALL show in single quotes.
The dialog SHALL wrap a long line and MUST NOT cut it.
The footer SHALL show the hints `<key> start` and `<key> back`, for `confirm.yes` and `confirm.no`, by the key rule of `status-line`.

#### Scenario: Consent line table
- **WHEN** the consent dialog shows for a registry agent
- **THEN** the dialog has each line of this table that applies

| Line | When |
| --- | --- |
| `Start <name>?` | Always |
| `ID: <id>` | Always |
| `Version: <version>` | Always |
| `Command: <command line>` | Always |
| `Environment: <KEY>=<value>` for each entry of `env` | The distribution has `env` |
| `Download: <archive address>` | The kind is `binary`, and the version is not a kept version |
| `Download: none, installed` | The version is a kept version |
| `Package: <package>` | The kind is `npx` or `uvx` |
| `sha256: yes` | The version is not a kept version, and the target has `sha256` |
| `no checksum` | The version is not a kept version, and the target has no `sha256` or the kind is `npx` or `uvx` |
| `Licence: <license>` | The entry has `license` |
| `Licence: not given` | The entry has no `license` |
| `Quarantine: not listed` | `lott` has a quarantine list |
| `The quarantine list is not available` | `lott` has no quarantine list |

#### Scenario: Package agent
- **WHEN** the consent dialog shows for `auggie` at `0.37.0` with the `npx` package `@augmentcode/auggie@0.37.0`, the argument `--acp` and the licence `proprietary`
- **THEN** the dialog shows `Start Auggie CLI?`, `ID: auggie`, `Version: 0.37.0` and `Command: npx --yes @augmentcode/auggie@0.37.0 --acp`
- **AND** the dialog shows `Package: @augmentcode/auggie@0.37.0`, `no checksum` and `Licence: proprietary`

#### Scenario: Long address on a narrow screen
- **WHEN** the screen has 40 columns and the archive address has 120 characters
- **THEN** the dialog shows all 120 characters of the address on more than one row

#### Scenario: Hints of the consent dialog
- **WHEN** the configuration changes no key and the consent dialog shows
- **THEN** the footer shows `Enter start  Esc back`
- **AND** the band does not show `Enter: start`

### Requirement: Consent record
When the user approves, `lott` SHALL store the ID, the version and the kind in the state file `consent.json`.
`lott` SHALL ask again for a different version and for a different kind of the same agent.
`lott` MUST NOT show the consent dialog for an approval that `consent.json` has.

#### Scenario: Second start of the same version
- **WHEN** `consent.json` has `amp-acp`, `0.13.0` and `binary`, and the user runs `lott amp-acp` at `0.13.0`
- **THEN** no consent dialog shows

#### Scenario: New version asks again
- **WHEN** `consent.json` has `amp-acp`, `0.12.0` and `binary`, and the index names `0.13.0`
- **THEN** the consent dialog shows `Version: 0.13.0`

#### Scenario: Different kind asks again
- **WHEN** `consent.json` has `claude-acp`, `1.0.0` and `binary`, and `lott` now uses `npx` for `claude-acp` at `1.0.0`
- **THEN** the consent dialog shows

### Requirement: Download progress
During the download of an archive, the start view SHALL show `Downloading <name> <version>`.
It SHALL also show the received bytes in MiB with one decimal place. When the server gives a length, it SHALL add ` of ` and the total.
After the download and until the install is complete, the start view SHALL show `Installing <name> <version>`.
`Esc` SHALL cancel the download and SHALL remove the partial file.

#### Scenario: Server gives a length
- **WHEN** `lott` received 13 002 342 of 50 331 648 bytes of the archive of `Amp` at `0.13.0`
- **THEN** the start view shows `Downloading Amp 0.13.0` and `12.4 MiB of 48.0 MiB`

#### Scenario: Server gives no length
- **WHEN** `lott` received 13 002 342 bytes and the server gave no length
- **THEN** the start view shows `12.4 MiB`
- **AND** the start view does not show ` of `

#### Scenario: Cancel a download
- **WHEN** a download runs and the user presses `Esc`
- **THEN** the download stops
- **AND** the cache directory has no file of that download

### Requirement: Start text of a package agent
While an `npx` or `uvx` agent starts, the start view SHALL show `Starting <name> (first run downloads the package)`.
The text SHALL stay until the handshake succeeds or the connection fails.
This text SHALL replace `Connecting`.

#### Scenario: Package agent before the handshake
- **WHEN** the user approved `auggie` and `npx` runs and the agent did not answer `initialize`
- **THEN** the start view shows `Starting Auggie CLI (first run downloads the package)`
- **AND** the start view does not show `Connecting`

### Requirement: Back from a consent or a download
When the user goes back from the update choice dialog or the consent dialog, or cancels a download, `lott` MUST NOT start an agent process.
When the run began with the agent picker, the agent picker SHALL then show again.
When the user named the agent, `lott` SHALL then quit with status 0.

#### Scenario: Back to the picker
- **WHEN** the user selected `amp-acp` in the agent picker and presses `Esc` in the consent dialog
- **THEN** the agent picker shows
- **AND** no agent process runs

#### Scenario: Back with a named agent
- **WHEN** the user runs `lott amp-acp` and presses `Esc` in the consent dialog
- **THEN** `lott` exits with status 0

#### Scenario: Cancelled download with a named agent
- **WHEN** the user runs `lott amp-acp`, approves it, and presses `Esc` during the download
- **THEN** `lott` exits with status 0

#### Scenario: Back from the update choice to the picker
- **WHEN** the user selected `Amp` in the agent picker and presses `Esc` in the update choice dialog
- **THEN** the agent picker shows
- **AND** no agent process runs

#### Scenario: Back from the update choice with a named agent
- **WHEN** the user runs `lott amp-acp` and presses `Esc` in the update choice dialog
- **THEN** `lott` exits with status 0
- **AND** no version directory was removed

### Requirement: Install failure
When an install fails, `lott` MUST NOT start an agent process.
When the run began with the agent picker, the agent picker SHALL show again, with the footer message `Could not install <name>: <cause>`.
When the user named the agent, the start view SHALL show `Could not install <name>` and the cause, until the user quits.

#### Scenario: Install failure from the picker
- **WHEN** the user selected `Amp` in the agent picker and its install fails with the cause `unsafe archive`
- **THEN** the agent picker shows
- **AND** the footer shows `Could not install Amp: unsafe archive`

#### Scenario: Install failure of a named agent
- **WHEN** the user runs `lott amp-acp` and the install of `Amp` fails with the cause `cmd not found: ./agent`
- **THEN** the start view shows `Could not install Amp` and `cmd not found: ./agent`
- **AND** no agent process starts
- **AND** `lott` continues to run until the user quits

### Requirement: Agent picker
The agent picker SHALL be an overlay of the context `list` on the start view.
It SHALL show only at the start, when the command line names no agent and `default_agent` is not set.
It SHALL list the named agents in alphabetical order. The registry agents SHALL follow, in the order of their `name` without a difference of case.
A registry entry that a named agent hides SHALL have no row.

#### Scenario: Order of the rows
- **WHEN** the configuration has the agents `zed` and `fake`, and the index has `Auggie CLI` and `amp-acp` with the name `Amp`
- **THEN** the rows are `fake`, `zed`, `Amp` and `Auggie CLI`, in this order

#### Scenario: No agent at all
- **WHEN** the configuration has no agent and the registry is off
- **THEN** the agent picker shows `No agents. Add [agents.<name>] to the configuration.`
- **AND** `Esc` quits `lott` with status 0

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

### Requirement: Use of the agent picker
Text that the user types SHALL filter the rows by name and by ID, without a difference of case.
With no matching row, the picker SHALL show `No agent matches`.
`Enter` SHALL start the selected agent, through the consent dialog when `consent.json` has no approval.
`Esc` SHALL quit `lott` with status 0.

#### Scenario: Filter by ID
- **WHEN** the index has `amp-acp` with the name `Amp` and `auggie` with the name `Auggie CLI`, and the user types `ACP`
- **THEN** the picker shows the row of `Amp`
- **AND** the picker does not show the row of `Auggie CLI`

#### Scenario: Start a named agent
- **WHEN** the user presses `Enter` on the row of the named agent `fake`
- **THEN** the program of `fake` starts
- **AND** no consent dialog shows

#### Scenario: Leave the picker
- **WHEN** the agent picker shows and the user presses `Esc`
- **THEN** `lott` exits with status 0
- **AND** no agent process started

### Requirement: Agent picker during the index request
The agent picker MUST NOT wait for the registry before it shows.
While an index request runs, the picker SHALL list the named agents and SHALL show `Loading the registry`.
When the request ends, the picker SHALL add the registry rows. It SHALL keep the selection and the filter of the user.

#### Scenario: Slow registry
- **WHEN** the registry server answers after 3 seconds and the configuration has the agent `fake`
- **THEN** the picker shows the row `fake` and `Loading the registry` in the first second
- **AND** the picker shows the registry rows after the answer

### Requirement: One agent for each run
`lott` SHALL have no action that changes the agent after an agent process started.
The agent picker MUST NOT show after that time.

#### Scenario: No agent change in the palette
- **WHEN** an agent runs and the user opens the command palette
- **THEN** no row of the palette opens the agent picker

### Requirement: Failure hints
When the program of a named agent does not exist, the failure screen `Agent failed to start` SHALL add the line `Looked for <command>`.
The line SHALL end with ` in PATH` when `command` has no `/`.
For a named registry agent that cannot run, the start view SHALL show `Agent failed to start`, and `Not available here: ` with the reasons.
It SHALL add the hint `Install Node.js` for the reason `needs npx`, and the hint `Install uv` for the reason `needs uvx`.

#### Scenario: Named agent without its program
- **WHEN** the configuration has `[agents.fake]` with `command = "no-such-program"` and the user runs `lott fake`
- **THEN** the screen shows `Agent failed to start` and `Looked for no-such-program in PATH`

#### Scenario: Registry agent without npx
- **WHEN** the entry `auggie` has only `npx`, `npx` is not in `PATH`, and the user runs `lott auggie`
- **THEN** the screen shows `Agent failed to start`, `Not available here: needs npx` and `Install Node.js`
- **AND** `lott` continues to run until the user quits

### Requirement: Agent identity
`lott` SHALL give the agent of a run one identity for its state files.
The identity SHALL be the agent name for a named agent and `registry:<id>` for a registry agent.
For a program after `--`, it SHALL be the absolute path of the program, then each argument after one space.
When `lott` does not find that program, the program text of the command line SHALL take the place of the path.

#### Scenario: Agent identity table
- **WHEN** the user starts `lott` with a command of this table
- **THEN** the identity of the agent is the identity of the row

| Command | Identity |
| --- | --- |
| `lott fake`, with the named agent `fake` | `fake` |
| `lott amp-acp`, from the registry | `registry:amp-acp` |
| `lott -- fake-agent`, with `fake-agent` in `/opt/bin` | `/opt/bin/fake-agent` |
| `lott -- ./bin/agent`, started in `/work/app` | `/work/app/bin/agent` |
| `lott -- npx --yes pkg-a`, with `npx` in `/usr/bin` | `/usr/bin/npx --yes pkg-a` |

### Requirement: Registry text is agent text
`lott` SHALL handle each string of the index and of the quarantine list as agent text.
The capability `content-safety` owns the rules of agent text.

#### Scenario: Escape sequence in a description
- **WHEN** the `description` of an entry contains a terminal escape sequence
- **THEN** the terminal does not receive that sequence from the agent picker or from the consent dialog

### Requirement: No change without the user
`lott` MUST NOT run code of the registry without an approval in `consent.json`.
`lott` MUST NOT install or remove a version of an agent that the user did not start in this run.

#### Scenario: Picker installs nothing
- **WHEN** the index names a newer version of an installed agent and the user opens and leaves the agent picker
- **THEN** the cache directory `agents/` is the same as before
- **AND** `lott` sent no request to an archive address

#### Scenario: Other agents stay
- **WHEN** `amp-acp` and `sigit` are installed and the user starts `amp-acp`
- **THEN** each version directory of `sigit` stays

### Requirement: Update choice dialog
When the user starts a `binary` registry agent, a version of it is on disk, and the index names a newer version, `lott` SHALL show the update choice dialog before the consent dialog.
The dialog SHALL be a confirmation of the context `confirm`, with the key guard. It SHALL show from the agent picker, from `lott <id>` and from `default_agent`.
`lott` MUST NOT store the choice. The dialog SHALL show again at each start while the index names a newer version.

#### Scenario: Older version on disk
- **WHEN** `amp-acp` is installed at `0.12.0`, the index names `0.13.0`, and the user runs `lott amp-acp`
- **THEN** the update choice dialog shows
- **AND** no consent dialog shows
- **AND** `lott` sends no request to the archive address

#### Scenario: Update choice from the picker
- **WHEN** `amp-acp` is installed at `0.12.0`, the index names `0.13.0`, and the user selects `Amp` in the agent picker
- **THEN** the update choice dialog shows

#### Scenario: Index version on disk
- **WHEN** `amp-acp` is installed at `0.13.0` and the index names `0.13.0`
- **THEN** no update choice dialog shows

#### Scenario: Newer version on disk
- **WHEN** `amp-acp` is installed at `0.14.0` and the index names `0.13.0`
- **THEN** no update choice dialog shows

#### Scenario: Dialog shows at each start
- **WHEN** the user chose `Keep 0.12.0` at the last start, and the index still names `0.13.0`
- **THEN** the update choice dialog shows again

### Requirement: Content of the update choice dialog
The dialog SHALL be a band with the title `Update available`, with the lines `<name> has a new version.`, `Installed: <installed version>` and `Index: <index version>`.
Two rows SHALL follow: `Update to <index version>` and `Keep <installed version>`. The row `Update to <index version>` SHALL be selected when the dialog shows.
`list.up` and `list.down` SHALL select a row. `confirm.yes` SHALL run the selected row. `confirm.no` SHALL go back.

#### Scenario: Lines of the update choice dialog
- **WHEN** `amp-acp` of the name `Amp` is installed at `0.12.0` and the index names `0.13.0`
- **THEN** the dialog shows `Amp has a new version.`, `Installed: 0.12.0` and `Index: 0.13.0`
- **AND** the dialog shows the rows `Update to 0.13.0` and `Keep 0.12.0`
- **AND** the row `Update to 0.13.0` is selected

#### Scenario: Hints of the update choice dialog
- **WHEN** the configuration changes no key and the update choice dialog shows
- **THEN** the footer shows `Enter choose  Up Down select  Esc back`

### Requirement: Update an installed agent
When the user runs `Update to <index version>`, `lott` SHALL continue as for an agent that has no update choice dialog.
It SHALL show the consent dialog for the index version when `consent.json` has no approval of it. It SHALL then download and install it.

#### Scenario: Update asks for consent
- **WHEN** the update choice dialog of `amp-acp` shows, `consent.json` has no approval of `0.13.0`, and the user presses `Enter` after the key guard
- **THEN** the consent dialog shows `Version: 0.13.0`

### Requirement: Keep the installed version
When the user runs `Keep <installed version>`, `lott` SHALL start the program of the installed version.
`lott` MUST NOT then send a request to an archive address, and MUST NOT remove a version directory.
`lott` SHALL show the consent dialog of the installed version when `consent.json` has no approval of the installed version and the kind `binary`.

#### Scenario: Keep with an approval
- **WHEN** `amp-acp` is installed at `0.12.0`, `consent.json` has `amp-acp`, `0.12.0` and `binary`, the index names `0.13.0`, and the user selects `Keep 0.12.0` and presses `Enter`
- **THEN** no consent dialog shows
- **AND** the program of `agents/amp-acp/0.12.0/` starts
- **AND** `lott` sends no HTTP request

#### Scenario: Kept version stays after the handshake
- **WHEN** the user kept `amp-acp` at `0.12.0` and the handshake succeeds
- **THEN** the directory `agents/amp-acp/0.12.0/` exists

#### Scenario: Keep without an approval
- **WHEN** `consent.json` has `amp-acp`, `0.13.0` and `binary`, and the user keeps `amp-acp` at `0.12.0`
- **THEN** the consent dialog shows `Version: 0.12.0`
- **AND** the consent dialog shows `Download: none, installed`

### Requirement: Program of a kept version
The program of a kept version SHALL be the `cmd` of the index target in `agents/<id>/<installed version>/`.
Its arguments and its environment SHALL be the `args` and the `env` of the index target.

#### Scenario: Command of a kept version
- **WHEN** the index names `0.13.0` with the target `cmd` `./amp-acp` and the argument `--stdio`, and the user keeps `0.12.0`
- **THEN** the program `agents/amp-acp/0.12.0/amp-acp` starts with the argument `--stdio`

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
