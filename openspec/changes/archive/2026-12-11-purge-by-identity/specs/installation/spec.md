## ADDED Requirements

### Requirement: Purge handles paths safely
`--purge` SHALL recognize a configuration file by identity, so that a path with `.` or `//` components and a path through a symbolic link match.
`--purge` SHALL treat each file name as one unit, including a name with a newline. It SHALL remove only files inside the purged directories.

#### Scenario: Purge with an equal path
- **WHEN** `XDG_CONFIG_HOME` names the state directory with a trailing `/.` or through a symbolic link
- **THEN** the configuration file is still there
- **AND** the other files of `lott` in the directory are gone

#### Scenario: Purge with a newline in a name
- **WHEN** a purged directory has a name that holds a newline followed by the absolute path of an outside file
- **THEN** the outside file is still there
- **AND** the purged directory is gone
