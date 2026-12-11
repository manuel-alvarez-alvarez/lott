## MODIFIED Requirements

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
