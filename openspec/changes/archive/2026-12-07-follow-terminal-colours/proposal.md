## Why

The default theme `duet` on a truecolor terminal gives `lott` a look of its own. The user now prefers that `lott` follows the colours of the terminal by default.
The user made two choices on 2026-12-07:

- The default theme is `terminal` at each colour depth. `duet` stays a choice.
- With `ui.background = "auto"`, `lott` follows a change of the terminal between light and dark during a session.

Decision record [0012](../../../../docs/decisions/0012-terminal-default-theme-and-live-background.md) replaces record 0010 and records both choices.
The live change uses the colour palette update notification of Contour, which is mode 2031. See [References](../../../../docs/references.md#terminal-sequences).

## What Changes

The change has two parts. Each requirement belongs to one part.

### Part: default theme

- **BREAKING**: the default theme on a truecolor terminal changes from `duet` to `terminal`. The default is now `terminal` at each colour depth.
- `duet` stays a built-in theme. A user selects it with `ui.theme` or with the theme picker.
- The note for an unknown theme names `terminal` at each colour depth.

| Capability | Requirement | Delta |
| --- | --- | --- |
| `themes` | Built-in themes | Modified |
| `themes` | Theme setting | Modified |
| `themes` | Theme picker | Modified |
| `themes` | Faults of a custom theme | Modified |
| `configuration` | Settings | Modified |

### Part: live light and dark change

- With `ui.background = "auto"`, `lott` follows a light or dark report of the terminal during a session.
- The live change applies to each theme that has a dark column and a light column: `terminal`, `duet` and a custom theme with one of these bases.
- `ui.background = "dark"` and `ui.background = "light"` ignore the reports.
- `lott` sets mode 2031 when it takes the terminal. It resets mode 2031 when it gives the terminal back.
- A terminal with no mode 2031 behaves as before this change.

| Capability | Requirement | Delta |
| --- | --- | --- |
| `themes` | Live background change | Added |
| `themes` | Reports that change nothing | Added |
| `terminal-integration` | Palette notifications | Added |
| `terminal-integration` | Palette reports | Added |
| `terminal-integration` | Restore of each terminal feature | Modified |

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `themes`: the default theme and the live background change.
- `configuration`: the default of `ui.theme`.
- `terminal-integration`: mode 2031 and its restore.

## Impact

- Code: the default theme choice in `crates/lott-core/src/look.rs`, the terminal modes and the input decoding of `lott-tui`.
- Tests: the scenarios of the requirement `Built-in themes`, of `Theme setting`, of `Faults of a custom theme` and of the setting `Defaults of the look` change their expected theme on a truecolor terminal. Each keeps its name, so each citation stays valid.
- Tasks: the task "Make `terminal` the default theme at each colour depth" implements the part "default theme". The task "Follow a light or dark change of the terminal during a session" implements the part "live light and dark change" and archives the change.
- Docs: the decision record 0012 and `docs/index.md`. The page `docs/visual-identity.md` also states the old default. A later task repairs it.
- Out of scope: the colours of each theme, a query of the palette of the terminal (OSC 4, OSC 10), and the use of the reported background colour as the canvas.
