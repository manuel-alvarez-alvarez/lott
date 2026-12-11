## ADDED Requirements

### Requirement: Build output location
The script SHALL read the built program from the target directory of the build. It SHALL read a relative `CARGO_TARGET_DIR` relative to the checkout, because cargo runs there.

#### Scenario: Relative target directory
- **WHEN** `CARGO_TARGET_DIR` is a relative path and the user runs the script from another directory
- **THEN** the script installs the program that the build made

### Requirement: Purge keeps the configuration
`--purge` SHALL keep the configuration file even when the state or cache directory contains it.

#### Scenario: Purge with overlapping directories
- **WHEN** `XDG_CONFIG_HOME`, `XDG_STATE_HOME` and `XDG_CACHE_HOME` are the same directory and the user runs the script with `--uninstall --purge`
- **THEN** the file `lott/config.toml` in that directory is still there
- **AND** the other files of `lott` in that directory are gone
