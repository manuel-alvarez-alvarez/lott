# installation Specification

## Purpose

The installation capability defines the script that installs `lott` from a checkout and removes it.

## Requirements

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

### Requirement: Build output location
The script SHALL read the built program from the target directory of the build. It SHALL read a relative `CARGO_TARGET_DIR` relative to the checkout, because cargo runs there.

#### Scenario: Relative target directory
- **WHEN** `CARGO_TARGET_DIR` is a relative path and the user runs the script from another directory
- **THEN** the script installs the program that the build made

### Requirement: Purge refuses an overlapping configuration
Before it removes a file, `--uninstall --purge` SHALL follow the configuration path and the state and cache directories one name at a time, through every symbolic link.
When a name on the configuration path is in the state or cache directory, or in the place of their names, the script SHALL fail with a message and delete nothing, not even the program.
The configuration path is the first that is set: `LOTT_CONFIG`, `$XDG_CONFIG_HOME/lott/config.toml`, `~/.config/lott/config.toml`.

#### Scenario: Configuration in the state directory
- **WHEN** `XDG_CONFIG_HOME` and `XDG_STATE_HOME` are the same directory and the user runs the script with `--uninstall --purge`
- **THEN** the script exits with a status other than 0 and a message about the configuration path
- **AND** the program, the state, the cache and the configuration file are still there

#### Scenario: Configuration in the cache directory
- **WHEN** `XDG_CONFIG_HOME` and `XDG_CACHE_HOME` are the same directory and the user runs the script with `--uninstall --purge`
- **THEN** the script exits with a status other than 0
- **AND** the program, the state and the configuration file are still there

#### Scenario: Configuration through a symbolic link
- **WHEN** the configuration path reaches the state directory through a symbolic link, in `XDG_CONFIG_HOME`, in `LOTT_CONFIG` or in `XDG_STATE_HOME`
- **THEN** the script exits with a status other than 0
- **AND** the program and the configuration file are still there

#### Scenario: Configuration link in a purged directory
- **WHEN** `LOTT_CONFIG` is a link inside the state directory to a file outside it
- **THEN** the script exits with a status other than 0
- **AND** the link and its target are still there

#### Scenario: Link name with an arrow
- **WHEN** `readlink` is missing and `LOTT_CONFIG` is a link with ` -> ` in its name to a file in the state directory
- **THEN** the script exits with a status other than 0
- **AND** the configuration file is still there

#### Scenario: Configuration outside the purged directories
- **WHEN** the configuration file is outside the state and cache directories and the user runs the script with `--uninstall --purge`
- **THEN** the state and cache directories of `lott` are gone
- **AND** the configuration file is still there

#### Scenario: Purge with a newline in a name
- **WHEN** a purged directory has a name that holds a newline followed by the absolute path of an outside file
- **THEN** the outside file is still there
- **AND** the purged directory is gone

### Requirement: Purge through a directory link
When the state or cache path of `lott` is a symbolic link to a directory, `--purge` SHALL remove that directory and the link.
It SHALL fail and delete nothing when that directory is `/`, the home directory or a directory that holds the home directory.

#### Scenario: State directory as a link
- **WHEN** `$XDG_STATE_HOME/lott` is a link to another directory and the user runs the script with `--uninstall --purge`
- **THEN** the other directory and the link are gone

#### Scenario: State directory as a link to the home directory
- **WHEN** `$XDG_STATE_HOME/lott` is a link to the home directory and the user runs the script with `--uninstall --purge`
- **THEN** the script exits with a status other than 0
- **AND** the files of the home directory and the program are still there

#### Scenario: State directory as a link to the root
- **WHEN** `$XDG_STATE_HOME/lott` is a link to `/` and the user runs the script with `--uninstall --purge`
- **THEN** the script exits with a status other than 0
- **AND** the script runs no `rm` command
