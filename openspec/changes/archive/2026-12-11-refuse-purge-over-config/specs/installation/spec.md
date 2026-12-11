## REMOVED Requirements

### Requirement: Purge keeps the configuration
**Reason**: The user replaced the rule. A purge now refuses when the configuration file is in a purged directory.
**Migration**: Move the configuration file out of the state and cache directories, then run `--uninstall --purge`.

### Requirement: Purge handles paths safely
**Reason**: The requirement `Purge refuses an overlapping configuration` replaces it.
**Migration**: None.

## ADDED Requirements

### Requirement: Purge refuses an overlapping configuration
Before it removes a file, `--uninstall --purge` SHALL resolve every symbolic link in the configuration path and in the state and cache directories.
When the configuration path is inside the state or cache directory, the script SHALL fail with a message that names both, and SHALL delete nothing, not even the program.
The configuration path is the first that is set: `LOTT_CONFIG`, `$XDG_CONFIG_HOME/lott/config.toml`, `~/.config/lott/config.toml`.

#### Scenario: Configuration in the state directory
- **WHEN** `XDG_CONFIG_HOME` and `XDG_STATE_HOME` are the same directory and the user runs the script with `--uninstall --purge`
- **THEN** the script exits with a status other than 0 and a message about the configuration file
- **AND** the program, the state, the cache and the configuration file are still there

#### Scenario: Configuration in the cache directory
- **WHEN** `XDG_CONFIG_HOME` and `XDG_CACHE_HOME` are the same directory and the user runs the script with `--uninstall --purge`
- **THEN** the script exits with a status other than 0
- **AND** the program, the state and the configuration file are still there

#### Scenario: Configuration through a symbolic link
- **WHEN** the configuration path reaches the state directory through a symbolic link, in `XDG_CONFIG_HOME`, in `LOTT_CONFIG` or in `XDG_STATE_HOME`
- **THEN** the script exits with a status other than 0
- **AND** the program and the configuration file are still there

#### Scenario: Configuration outside the purged directories
- **WHEN** the configuration file is outside the state and cache directories and the user runs the script with `--uninstall --purge`
- **THEN** the state and cache directories of `lott` are gone
- **AND** the configuration file is still there

#### Scenario: Purge with a newline in a name
- **WHEN** a purged directory has a name that holds a newline followed by the absolute path of an outside file
- **THEN** the outside file is still there
- **AND** the purged directory is gone
