## Purpose

The installation capability defines the script that installs `lott` from a checkout and removes it.

## ADDED Requirements

### Requirement: Install from the checkout
`scripts/install.sh` SHALL be a POSIX `sh` script for Linux and macOS.
With no option, it SHALL run `cargo build --release --locked` for `lott` in the checkout and copy the program to `~/.local/bin/lott`.
With `--prefix <dir>`, it SHALL copy the program to `<dir>/lott`.
It SHALL make the directory when it is missing.

#### Scenario: Default install
- **WHEN** the user runs the script with no option and `HOME` is `/tmp/h`
- **THEN** cargo runs with `build --release --locked`
- **AND** the file `/tmp/h/.local/bin/lott` is an executable copy of the built program

#### Scenario: Install with a prefix
- **WHEN** the user runs the script with `--prefix /tmp/p/bin` and the directory does not exist
- **THEN** the script makes the directory
- **AND** the file `/tmp/p/bin/lott` is an executable copy of the built program

### Requirement: Install warnings and errors
The script SHALL print a warning when the install directory is not in `PATH`. The install SHALL still succeed.
The script SHALL fail with a message that names `cargo` when `cargo` is not in `PATH`.

#### Scenario: Directory not on PATH
- **WHEN** the install directory is not in `PATH`
- **THEN** the script exits with status 0
- **AND** the script prints a warning that names the directory

#### Scenario: Directory on PATH
- **WHEN** the install directory is in `PATH`
- **THEN** the script prints no warning about `PATH`

#### Scenario: Cargo missing
- **WHEN** `cargo` is not in `PATH`
- **THEN** the script exits with a status other than 0
- **AND** the message names `cargo`
- **AND** no file is installed

### Requirement: Uninstall
`--uninstall` SHALL remove `lott` from the install directory and obey `--prefix`. It SHALL NOT build.
With `--purge`, it SHALL also remove `$XDG_STATE_HOME/lott` and `$XDG_CACHE_HOME/lott`, with the fallbacks `~/.local/state/lott` and `~/.cache/lott`.
It SHALL keep the configuration file.
`--purge` without `--uninstall` SHALL be a usage error.

#### Scenario: Uninstall
- **WHEN** the user runs the script with `--uninstall --prefix /tmp/p/bin` and the file `/tmp/p/bin/lott` exists
- **THEN** the file is gone
- **AND** the state, cache and configuration files are still there

#### Scenario: Purge
- **WHEN** the user runs the script with `--uninstall --purge`
- **THEN** the state and cache directories of `lott` are gone
- **AND** the configuration file is still there

#### Scenario: Purge with the default directories
- **WHEN** the user runs the script with `--uninstall --purge` and `XDG_STATE_HOME` and `XDG_CACHE_HOME` are not set
- **THEN** `~/.local/state/lott` and `~/.cache/lott` are gone

### Requirement: Usage
`--help` SHALL print the usage and exit with status 0.
An unknown option SHALL print the usage to the error stream and exit with a status other than 0.

#### Scenario: Help
- **WHEN** the user runs the script with `--help`
- **THEN** the output has the usage
- **AND** the status is 0

#### Scenario: Unknown option
- **WHEN** the user runs the script with `--bogus`
- **THEN** the usage is printed
- **AND** the status is other than 0
