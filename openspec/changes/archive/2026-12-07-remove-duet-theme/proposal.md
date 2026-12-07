## Why

`duet` is the signature theme of `lott`. Since the change `follow-terminal-colours`, `terminal` is the default theme at each colour depth, and `duet` is only a choice.
On 2026-12-07 the user asked to remove the theme `duet`.
Decision record [0013](../../../../docs/decisions/0013-remove-the-duet-theme.md) replaces record 0012 and records this choice.

## What Changes

- **BREAKING**: `lott` has no built-in theme `duet`. The built-in themes are `terminal`, `dark`, `light`, `dark-colorblind` and `light-colorblind`.
- `ui.theme = "duet"` gives the note `Unknown theme duet. Using terminal.` A custom theme with `base = "duet"` gives the note of an unknown base and uses the base `terminal`. The current rules of `Theme setting` and `Faults of a custom theme` give this result.
- The theme picker lists `terminal` first.
- The live background change applies to `terminal` and to a custom theme with the base `terminal`.
- The structure of the Duet identity stays: gutter, planes, run rows, bands and sheets. The capability `app-shell` owns it.
- The canvas stays. A custom theme can set `canvas_background`, `thought_background` and `attention_background`.
- The scenarios that used the colours of `duet` use a custom theme that sets the same colours.
- Five scenarios keep their names, as the archive needs. Each now states what `lott` does with the name `duet`: `Duet theme on a 16-colour terminal`, `Duet theme on a truecolor terminal`, `Duet needs no correction`, `Duet in the theme picker` and `Duet turns dark`.

| Capability | Requirement | Delta |
| --- | --- | --- |
| `themes` | Built-in themes | Modified |
| `themes` | Theme setting | Modified |
| `themes` | Use of the background | Modified |
| `themes` | Contrast | Modified |
| `themes` | Theme picker | Modified |
| `themes` | Canvas | Modified |
| `themes` | Live background change | Modified |
| `themes` | Reports that change nothing | Modified |
| `themes` | Duet theme | Removed |
| `themes` | Variant of the Duet theme | Removed |
| `themes` | Duet at 16 colours | Removed |
| `composer` | Border colour | Modified |
| `app-shell` | Colours of a band | Modified |

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `themes`: the list of built-in themes, and each rule that named `duet`.
- `composer`: a scenario of the border colour.
- `app-shell`: a scenario of the band colours.

## Impact

- Code: `crates/lott-core/src/theme/` and the match colours in `crates/lott-tui/src/palette.rs`.
- Tests: the tests of `duet` go. The tests that used its colours use a custom theme with the same values.
- Docs: the decision record 0013, `docs/index.md` and `docs/visual-identity.md`.
- Out of scope: the icons, the layout and the structure of the identity, and the colours of each other theme.
