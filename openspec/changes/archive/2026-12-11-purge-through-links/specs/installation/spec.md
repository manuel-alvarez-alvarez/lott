## MODIFIED Requirements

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

## ADDED Requirements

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
