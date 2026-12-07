## MODIFIED Requirements

### Requirement: Confirmation of a login command
When the user selects a terminal method or a legacy terminal method, `lott` SHALL open a confirmation band of the context `confirm`, and MUST NOT run a command first.
The band SHALL have the title `Run this command to log in?`, the command line and one row for each environment entry of the method.
`confirm.yes` SHALL run the command. `confirm.no` SHALL go back to the login view with no run. The footer shows their hints `run` and `back`.
The dialog SHALL have the key guard of `keymap`.

#### Scenario: Dialog before the run
- **WHEN** the user selects the terminal method `Log in` with the argument `--login`
- **THEN** the dialog shows `Run this command to log in?` and the command line
- **AND** `lott` starts no program

#### Scenario: Go back
- **WHEN** the dialog is open and the user presses `Esc`
- **THEN** the login view shows the method rows
- **AND** `lott` starts no program

#### Scenario: Two fast Enter keys
- **WHEN** the user selects a terminal method with `Enter` and presses `Enter` again after 100 ms
- **THEN** `lott` starts no program

#### Scenario: Title row and hints
- **WHEN** the configuration changes no key and the dialog is open
- **THEN** the title row of the band shows `Run this command to log in?`
- **AND** the footer shows `Enter run  Esc back`
