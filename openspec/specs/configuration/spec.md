# configuration Specification

## Purpose

The configuration capability reads the settings of the user from one file and keeps the files that `lott` writes.

## Requirements

### Requirement: Configuration file
`lott` SHALL read its settings from one TOML file.
The path SHALL be the first of these that is set: the option `--config <file>`, the variable `LOTT_CONFIG`, `$XDG_CONFIG_HOME/lott/config.toml`, `~/.config/lott/config.toml`.
A missing file at the last two paths SHALL be the same as an empty file.
A missing file from `--config` or `LOTT_CONFIG` SHALL be an error: `lott` SHALL write the path to standard error and exit with status 2.
`lott` MUST NOT write the configuration file.

#### Scenario: No configuration file
- **WHEN** no configuration file exists and the user runs `lott -- fake-agent`
- **THEN** `lott` starts with the default value of each setting

#### Scenario: File from the command line
- **WHEN** the user runs `lott --config /tmp/a.toml -- fake-agent` and `/tmp/a.toml` sets `ui.ascii = true`
- **THEN** `lott` uses ASCII symbols

#### Scenario: Missing file from the command line
- **WHEN** the user runs `lott --config /tmp/none.toml -- fake-agent` and the file does not exist
- **THEN** standard error contains `/tmp/none.toml`
- **AND** `lott` exits with status 2

### Requirement: Settings
`lott` SHALL have each setting of the settings table, with the type and the default of its row.
The capability in the last column owns the effect of the setting.

#### Scenario: Settings table
- **WHEN** the configuration file is empty
- **THEN** each setting of this table has the default of its row

| Setting | Type | Default | Meaning | Owner |
| --- | --- | --- | --- | --- |
| `default_agent` | string | none | The agent name for a run that names no agent | `command-line` |
| `protocol` | 1 or 2 | 1 | The ACP version that `lott` asks for | `acp-v2` |
| `agents.<name>.command` | string | none | The program of a named agent | `agent-catalog` |
| `agents.<name>.args` | list of strings | empty | The arguments of the program | `agent-catalog` |
| `agents.<name>.env` | table of strings | empty | Environment entries for the program | `agent-catalog` |
| `agents.<name>.protocol` | 1 or 2 | value of `protocol` | The ACP version for this agent | `acp-v2` |
| `agents.<name>.session_defaults` | table of strings | empty | A value ID for each config option category, set in each new session | `session-config` |
| `registry.enabled` | boolean | true | Use the ACP registry | `agent-catalog` |
| `registry.url` | string | `https://cdn.agentclientprotocol.com/registry/v1/latest/registry.json` | The address of the registry index | `agent-catalog` |
| `registry.max_age_hours` | integer | 24 | The age at which `lott` gets the index again | `agent-catalog` |
| `registry.prefer` | list of `binary`, `npx`, `uvx` | `["binary", "npx", "uvx"]` | The order of the ways to start a registry agent | `agent-catalog` |
| `registry.quarantine_url` | string | `https://raw.githubusercontent.com/agentclientprotocol/registry/main/quarantine.json` | The address of the list of quarantined agents | `agent-catalog` |
| `sessions.max_live` | integer, 1 to 32 | 8 | The largest number of live sessions | `sessions` |
| `ui.theme` | string | none: `terminal` at each colour depth | The theme name | `themes` |
| `ui.background` | `auto`, `dark`, `light` | `auto` | The background that the theme assumes. `auto` also follows the reports of the terminal during a session. | `themes` |
| `ui.colors` | `auto`, `truecolor`, `256`, `16`, `none` | `auto` | The colour depth | `themes` |
| `ui.icons` | `auto`, `nerd`, `unicode` | `auto` | The form of the icons | `icons` |
| `ui.animations` | boolean | true | Show motion: the spinner | `accessibility` |
| `ui.ascii` | boolean | false | Use only ASCII symbols | `accessibility` |
| `ui.screen_reader` | boolean | false | Use the screen reader mode | `accessibility` |
| `ui.mouse` | `on`, `wheel`, `off` | `on` | The mouse events that `lott` takes | `terminal-integration` |
| `ui.hyperlinks` | `auto`, `on`, `off` | `auto` | Write terminal hyperlinks | `terminal-integration` |
| `ui.max_width` | integer | 0 | The largest width of the transcript in columns. 0 is no limit. | `transcript` |
| `transcript.detail` | `quiet`, `compact`, `full` | `quiet` | The detail of a new session view | `transcript` |
| `transcript.thoughts` | `folded`, `shown`, `hidden` | `folded` | How thoughts show | `transcript` |
| `transcript.tool_output_lines` | integer, 0 to 100 | 5 | The output lines of a tool call of the agent that runs, in compact detail. 0 shows no output while a tool call runs. It does not apply to `!` commands. | `tool-calls` |
| `transcript.failed_output_lines` | integer, 1 to 100 | 20 | The output lines of a failed tool call in compact detail | `tool-calls` |
| `transcript.diff_lines` | integer, 1 to 1000 | 40 | The diff lines of a failed tool call in compact detail | `tool-calls` |
| `transcript.syntax_highlight` | boolean | true | Colour the code in code blocks and diffs | `transcript` |
| `composer.vim` | boolean | false | Use the vim mode | `vim-mode` |
| `composer.max_rows` | integer, 3 to 40 | 10 | The largest number of text rows of the composer | `composer` |
| `composer.history_size` | integer, 0 to 100000 | 1000 | The largest number of prompts in the history | `composer` |
| `composer.paste_chip_lines` | integer | 5 | A paste with more lines becomes a chip | `composer` |
| `composer.paste_chip_chars` | integer | 1000 | A paste with more characters becomes a chip | `composer` |
| `attachments.embed` | `auto`, `link` | `auto` | Send a mentioned file as its text or as a link | `prompt-attachments` |
| `attachments.embed_max_bytes` | integer | 262144 | The largest file that `lott` sends as text | `prompt-attachments` |
| `attachments.image_max_bytes` | integer | 5242880 | The largest image that `lott` sends | `prompt-attachments` |
| `shell.enabled` | boolean | true | Permit `!` commands | `shell-commands` |
| `shell.output_lines` | integer, 1 to 100 | 5 | The output lines of a `!` command in compact detail | `shell-commands` |
| `shell.attach_output` | boolean | true | Put the output of `!` commands in the next prompt | `shell-commands` |
| `shell.attach_max_chars` | integer | 30000 | The largest output of one command in a prompt | `shell-commands` |
| `footer.items` | list of item names | `["mode", "model", "thought_level", "context", "cost", "sessions"]` | The items of the footer, in order | `status-line` |
| `notifications.method` | `auto`, `osc9`, `osc777`, `bell`, `off` | `auto` | How `lott` notifies the user | `terminal-integration` |
| `notifications.when` | `unfocused`, `always` | `unfocused` | When `lott` notifies the user | `terminal-integration` |
| `notifications.events` | list of `turn_end`, `needs_you`, `error` | all three | The events that notify the user | `terminal-integration` |
| `terminal.title` | boolean | true | Set the title of the terminal | `terminal-integration` |
| `terminal.progress` | boolean | true | Report progress to the terminal | `terminal-integration` |
| `terminal.clipboard` | `auto`, `osc52`, `native` | `auto` | How `lott` writes the clipboard | `terminal-integration` |
| `terminal.program_status` | boolean | true | Report the state of `lott` to a terminal that has the program status protocol | `terminal-integration` |
| `exit.print_resume_hint` | boolean | true | Print the command that opens each session again | `sessions` |
| `exit.print_transcript` | boolean | false | Print the transcript of the visible session at the exit | `transcript` |
| `log.file` | string | none | A file for the protocol log | `diagnostics` |
| `keys.<context>` | table | empty | Changes to the key map | `keymap` |

#### Scenario: Default value
- **WHEN** the configuration file does not set `sessions.max_live`
- **THEN** the largest number of live sessions is 8

#### Scenario: Value from the file
- **WHEN** the configuration file sets `transcript.detail = "full"`
- **THEN** a new session view shows full detail

#### Scenario: Defaults of the look
- **WHEN** the configuration file is empty and the colour depth is `truecolor`
- **THEN** the theme is `terminal`, `ui.icons` is `auto`, the detail of a new session view is quiet, thoughts show folded and the footer shows no agent name

#### Scenario: Setting of zero
- **WHEN** the configuration file sets `transcript.tool_output_lines = 0`
- **THEN** `lott` takes the value with no note

#### Scenario: Output lines of a command
- **WHEN** the configuration file is empty
- **THEN** `shell.output_lines` is 5

#### Scenario: Removed diff setting
- **WHEN** the configuration file sets `transcript.diff_lines = 40`
- **THEN** no warning note shows, because the setting is valid again
- **AND** each other setting applies

#### Scenario: Diff lines from the file
- **WHEN** the configuration file sets `transcript.diff_lines = 12`
- **THEN** `lott` takes the value with no note
- **AND** the value of `transcript.diff_lines` is 12

#### Scenario: Diff lines out of the range
- **WHEN** the configuration file sets `transcript.diff_lines = 0`
- **THEN** a warning note names `transcript.diff_lines`
- **AND** the value of `transcript.diff_lines` is 40

### Requirement: Order of the sources
For each setting, `lott` SHALL use the first value of this list: a command line option, an environment variable, the configuration file, the default.

#### Scenario: Sources of settings
- **WHEN** a source of this table is present
- **THEN** the setting of its row has the value of that source

| Source | Setting |
| --- | --- |
| `--protocol <version>` | `protocol`, also for a named agent |
| `--screen-reader` | `ui.screen_reader = true` |
| `--log <file>` | `log.file` |
| A `NO_COLOR` variable that is not empty | `ui.colors = "none"` |

#### Scenario: Option wins over the file
- **WHEN** the file sets `protocol = 1` and the user runs `lott --protocol 2 -- fake-agent`
- **THEN** `lott` asks the agent for protocol version 2

#### Scenario: No colour
- **WHEN** the variable `NO_COLOR` is `1` and the file sets `ui.colors = "truecolor"`
- **THEN** `lott` writes no colour sequence to the terminal

### Requirement: File that is not valid TOML at the start
When the configuration file is not valid TOML at the start, `lott` SHALL write the path, the line and the cause to standard error and exit with status 2.
`lott` SHALL do this before it changes the terminal and before it starts the agent.

#### Scenario: Syntax fault
- **WHEN** line 3 of the configuration file is `ui = [` and the user runs `lott -- fake-agent`
- **THEN** standard error contains the path of the file and `line 3`
- **AND** `lott` exits with status 2
- **AND** no agent process starts

### Requirement: Setting that is not valid
For a setting with an unknown name, a wrong type or a value outside its range, `lott` SHALL use the default of that setting.
`lott` SHALL write one warning note for each such setting, with the name of the setting and the cause. While no session is visible, the start view of `app-shell` shows the note.
All other settings SHALL apply.

#### Scenario: Value outside the range
- **WHEN** the file sets `sessions.max_live = 0` and `ui.ascii = true`
- **THEN** a warning note shows `sessions.max_live`
- **AND** the largest number of live sessions is 8
- **AND** `lott` uses ASCII symbols

#### Scenario: Unknown setting
- **WHEN** the file sets `ui.sparkle = true`
- **THEN** a warning note shows `unknown setting ui.sparkle`

### Requirement: Reload
The action `config.reload` SHALL read the configuration file again and apply each setting that changed.
A change of `default_agent`, `protocol`, `agents` or `ui.screen_reader` SHALL apply only at the next start, and a warning note SHALL say so.
When the file is not valid TOML at a reload, `lott` SHALL keep the settings in effect and SHALL write a warning note with the line and the cause.

#### Scenario: Reload a theme setting
- **WHEN** the user changes `ui.theme` in the file to `light` and runs `config.reload`
- **THEN** the screen uses the theme `light`

#### Scenario: Reload a broken file
- **WHEN** the user breaks the TOML syntax of the file and runs `config.reload`
- **THEN** a warning note shows the line of the fault
- **AND** the settings in effect do not change

### Requirement: State and cache directories
`lott` SHALL write its state files in `$XDG_STATE_HOME/lott/`, or `~/.local/state/lott/` when the variable is not set.
`lott` SHALL write its cache files in `$XDG_CACHE_HOME/lott/`, or `~/.cache/lott/` when the variable is not set.
`lott` SHALL make each of these directories with mode `0700` and each file with mode `0600`.

#### Scenario: Files of lott
- **WHEN** `lott` writes a file of this table
- **THEN** the file is in the directory of its row

| File | Directory | Content | Owner |
| --- | --- | --- | --- |
| `history.jsonl` | state | The prompt history | `composer` |
| `sessions.json` | state | The local session index | `sessions` |
| `consent.json` | state | The registry agents that the user approved | `agent-catalog` |
| `registry.json` | cache | The registry index | `agent-catalog` |
| `agents/` | cache | The installed registry agents | `agent-catalog` |
| `media/` | cache | The files of the images and the audio that the user opens | `transcript` |

#### Scenario: State directory from the variable
- **WHEN** `XDG_STATE_HOME` is `/tmp/s` and the user sends a prompt
- **THEN** the file `/tmp/s/lott/history.jsonl` exists with mode `0600`

### Requirement: Safe writes of state files
`lott` SHALL write a state or cache file to a temporary name in the same directory and then rename it.
When a state file is missing or not valid, `lott` SHALL continue as with an empty file and SHALL replace it at the next write.

#### Scenario: Broken state file
- **WHEN** the file `sessions.json` contains `not json` and the user starts `lott`
- **THEN** `lott` starts
- **AND** the local session index is empty

### Requirement: Tables of servers and providers
The configuration file SHALL accept the tables `[mcp_servers.<name>]` and `[agents.<name>.providers.<id>]` as the capabilities `mcp-servers` and `providers` define them.
These tables are not in the settings table. Each has the effect that its capability gives.
`lott` SHALL read them at the start and at `config.reload`. A change at a reload SHALL apply to the next setup request and the next start of the agent. A warning note SHALL say so.

#### Scenario: Reload of a server
- **WHEN** the user adds the server `docs` to the file and runs `config.reload`
- **THEN** a warning note says that the change applies to the next session
- **AND** the next `session/new` has the server `docs`

#### Scenario: Unknown field of a server
- **WHEN** the file has `[mcp_servers.fs]` with `command = "/usr/bin/mcp-fs"` and `color = "red"`
- **THEN** a warning note shows `unknown setting mcp_servers.fs.color`
- **AND** `lott` sends the server `fs`
