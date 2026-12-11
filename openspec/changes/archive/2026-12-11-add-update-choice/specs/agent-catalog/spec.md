## ADDED Requirements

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

## MODIFIED Requirements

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
