## MODIFIED Requirements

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
| `Download: <archive address>` | The kind is `binary` |
| `Package: <package>` | The kind is `npx` or `uvx` |
| `sha256: yes` | The target has `sha256` |
| `no checksum` | The target has no `sha256`, or the kind is `npx` or `uvx` |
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
