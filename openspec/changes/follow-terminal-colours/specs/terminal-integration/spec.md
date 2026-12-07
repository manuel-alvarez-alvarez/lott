## MODIFIED Requirements

### Requirement: Restore of each terminal feature
The requirement `Terminal restore` of the capability `app-shell` SHALL also undo each change of the restore table.
This SHALL apply to each exit, to each signal and crash that `app-shell` names, and to a suspend.
`lott` MUST NOT undo a change that it did not make in this run.

#### Scenario: Restore table
- **WHEN** `lott` made the changes of this table and then exits or suspends
- **THEN** the terminal receives the sequence of each row before `lott` exits or stops

| Change | Sequence at the restore |
| --- | --- |
| Extended keyboard flag | `CSI < u` |
| Bracketed paste | `CSI ? 2004 l` |
| Focus reporting | `CSI ? 1004 l` |
| Palette notifications | `CSI ? 2031 l` |
| Mouse events | `CSI ? 1006 l` and `CSI ? 1002 l` or `CSI ? 1000 l` |
| Synchronized output of an open frame | `CSI ? 2026 l` |
| Cursor shape of the vim mode | `CSI 0 SP q` |
| Hidden cursor | `CSI ? 25 h` |
| Title | `CSI 23 ; 2 t` |
| Progress report | `OSC 9 ; 4 ; 0 ST` |
| Program status | `OSC 7501 ; state=clear:app=lott ST` |

#### Scenario: Restore after a crash
- **WHEN** `ui.mouse` is `on` and an internal error crashes `lott`
- **THEN** the terminal receives `CSI ? 1002 l`, `CSI ? 1006 l`, `CSI ? 2004 l`, `CSI ? 1004 l` and `CSI ? 2031 l`

#### Scenario: Nothing to undo
- **WHEN** `ui.mouse` is `off`, `terminal.title` is false, and the user quits `lott`
- **THEN** the terminal receives no mouse sequence and no title sequence

## ADDED Requirements

### Requirement: Palette notifications
When `lott` takes the terminal, it SHALL set mode 2031 with `CSI ? 2031 h`. The mode asks the terminal for a report each time its colour palette changes.
A terminal that does not know mode 2031 sends no report. `lott` SHALL then behave as before this requirement: the background stays the one that `lott` found at the start.
`lott` MUST NOT query the palette with `OSC 4` or `OSC 10`.

#### Scenario: Mode set at the start
- **WHEN** `lott` takes the terminal
- **THEN** the terminal receives `CSI ? 2031 h`

#### Scenario: Mode reset when the terminal goes back
- **WHEN** `lott` set mode 2031 and the user runs `prompt.editor`
- **THEN** the terminal receives `CSI ? 2031 l` before the editor starts
- **AND** the terminal receives `CSI ? 2031 h` after the editor exits

#### Scenario: Terminal without mode 2031
- **WHEN** the terminal sends no palette report, `ui.background` is `auto` and the probes found the background `dark`
- **THEN** the background stays `dark` for the whole run

#### Scenario: Mode set inside tmux
- **WHEN** `TMUX` is set and `lott` sets mode 2031
- **THEN** the terminal receives `CSI ? 2031 h` without a passthrough wrap

### Requirement: Palette reports
`lott` SHALL read `CSI ? 997 ; 1 n` as a report of a dark palette and `CSI ? 997 ; 2 n` as a report of a light palette.
The requirement `Live background change` of the capability `themes` owns the use of a report. `lott` MUST NOT use the colour of the palette as the canvas.
A palette report MUST NOT reach a text input as text and MUST NOT run an action. This SHALL apply at each time.

#### Scenario: Dark report
- **WHEN** the terminal sends `CSI ? 997 ; 1 n`
- **THEN** `lott` reads a dark palette
- **AND** the draft is empty

#### Scenario: Light report
- **WHEN** the terminal sends `CSI ? 997 ; 2 n`
- **THEN** `lott` reads a light palette
- **AND** the draft is empty
