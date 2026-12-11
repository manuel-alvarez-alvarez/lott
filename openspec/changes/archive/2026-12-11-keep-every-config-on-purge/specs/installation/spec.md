## MODIFIED Requirements

### Requirement: Purge keeps the configuration
`--purge` SHALL keep each configuration file in place, even when the state or cache directory contains it.
The configuration files are the file that `LOTT_CONFIG` names, `$XDG_CONFIG_HOME/lott/config.toml` and `~/.config/lott/config.toml`.
The script SHALL NOT make a copy of a configuration file outside the purged directories.

#### Scenario: Purge with overlapping directories
- **WHEN** `XDG_CONFIG_HOME`, `XDG_STATE_HOME` and `XDG_CACHE_HOME` are the same directory and the user runs the script with `--uninstall --purge`
- **THEN** the file `lott/config.toml` in that directory is still there
- **AND** the other files of `lott` in that directory are gone

#### Scenario: Purge with a temporary directory in a purged directory
- **WHEN** the configuration overlaps the state directory and `TMPDIR` is inside that directory
- **THEN** the configuration file is still there

#### Scenario: Purge with two configuration files
- **WHEN** `LOTT_CONFIG` names another file and `XDG_CONFIG_HOME` overlaps `XDG_STATE_HOME`
- **THEN** both configuration files are still there

#### Scenario: Purge with a configuration file in a purged directory
- **WHEN** `LOTT_CONFIG` names a file inside the state directory
- **THEN** that file is still there
- **AND** the other files of the state directory are gone
