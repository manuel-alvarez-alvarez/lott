# app-shell Specification

## Purpose

The app shell controls the start, the screen and the exit of `lott`.

## Requirements

### Requirement: First screen
`lott` SHALL take the full terminal and draw a first screen when it starts.
The first screen SHALL contain the name `lott` and the hint `Ctrl+C: quit`.

#### Scenario: Start in a terminal
- **WHEN** the user starts `lott` in a terminal with a valid command line
- **THEN** `lott` switches to the alternate screen
- **AND** the screen contains `lott` and `Ctrl+C: quit`

### Requirement: Terminal size change
`lott` SHALL draw the screen again for the new size when the terminal size changes.

#### Scenario: Terminal shrinks
- **WHEN** the terminal size changes from 100x30 to 60x20
- **THEN** the screen contains `lott` and `Ctrl+C: quit` within 60x20

### Requirement: Quit key
`lott` SHALL quit with exit status 0 when the user presses `Ctrl+C`.
No other key SHALL quit `lott`.

#### Scenario: User presses Ctrl+C
- **WHEN** the user presses `Ctrl+C`
- **THEN** `lott` exits with status 0

#### Scenario: User presses q
- **WHEN** the user presses `q`
- **THEN** `lott` continues to run

### Requirement: Terminal restore
`lott` SHALL restore the terminal before it exits.
The restored terminal has the primary screen, a visible cursor and the input mode from before the start.
This applies to the quit key, the signals `SIGINT`, `SIGTERM` and `SIGHUP`, and an internal crash.

#### Scenario: Restore after the quit key
- **WHEN** the user quits `lott` with `Ctrl+C`
- **THEN** the terminal has the primary screen, a visible cursor and the earlier input mode

#### Scenario: Restore after SIGINT
- **WHEN** another process sends `SIGINT` to `lott`
- **THEN** `lott` restores the terminal
- **AND** `lott` exits with status 130

#### Scenario: Restore after SIGTERM
- **WHEN** `lott` receives `SIGTERM`
- **THEN** `lott` restores the terminal
- **AND** `lott` exits with status 143

#### Scenario: Restore after SIGHUP
- **WHEN** `lott` receives `SIGHUP`
- **THEN** `lott` restores the terminal
- **AND** `lott` exits with status 129

#### Scenario: Restore after a crash
- **WHEN** an internal error crashes `lott`
- **THEN** `lott` restores the terminal
- **AND** `lott` writes the error message to standard error after the restore
- **AND** the exit status is not 0

### Requirement: Terminal necessary
With a valid command line, `lott` SHALL refuse to start when standard input or standard output is not a terminal.
It SHALL write an error message to standard error and exit with status 1.

#### Scenario: Output goes to a pipe
- **WHEN** the user starts `lott` with a valid command line and standard output on a pipe
- **THEN** `lott` writes an error message to standard error
- **AND** `lott` exits with status 1
