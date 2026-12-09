## Why

The user wants to compare the look of `lott` with other looks, one screen state at a time.
Today no file shows the screens of `lott`. The mock frames of [ui-identity](../../../../docs/research/ui-identity.md) show nine states only, and a scratch program drew them.
A gallery gives each state that the view draws a name and a file. Each approach of the look draws the same scenes, so the user can compare them side by side.
Record [0016](../../../../docs/decisions/0016-gallery.md) gives the reasons.

## What Changes

The change has six parts. Each part is one code task in [tasks.md](tasks.md). Each requirement belongs to one part.

### Part: generator and start

- The layout: the directory `gallery/` has one directory for each approach. Each scene is one file `<group>-<scene>.ansi`.
- The file format: one heading line, then one frame as lines with SGR sequences. A `cat` of some files shows their frames whole, one after the other.
- The base settings: 100 by 30, theme `dark`, colour depth `truecolor` and Unicode icons. A fixed clock and fixed content make each file the same at each run.
- The command `just gallery` writes the approach `current` from the real drawing code into `gallery/current/`. Git ignores that directory.
- Options of the command select the theme, the colour depth, the icon form and the size of the full set.
- A test proves that each scene draws.
- A mock approach supplies the same scene ids, the same content and the same size.
- The scenes of the group `start`.

### Part: transcript

- The scenes of the group `transcript`: each item and each tool row state of the main view.

### Part: chrome

- The scenes of the group `chrome`: the live area, the composer, the popups and the footer.

### Part: dialogs

- The scenes of the group `dialogs`: each band and the note in the composer row.

### Part: sheets

- The scenes of the group `sheets`: each overlay, with the sheets and the viewer fork facts of the change `add-protocol-parts`.

### Part: variants

- The scenes of the group `variants`: a short fixed set of scenes for each other theme, colour depth, icon form and size.
- The archive of the change.

| Capability | Requirement | Part |
| --- | --- | --- |
| `gallery` | Approaches | generator and start |
| `gallery` | Scene files | generator and start |
| `gallery` | Format of a scene file | generator and start |
| `gallery` | Frames in a row | generator and start |
| `gallery` | Base settings | generator and start |
| `gallery` | Fixed content of the scenes | generator and start |
| `gallery` | Still frame of an animation | generator and start |
| `gallery` | Parts that are not scenes | generator and start |
| `gallery` | Gallery command | generator and start |
| `gallery` | Options of the gallery command | generator and start |
| `gallery` | Each scene draws | generator and start |
| `gallery` | Mock approach | generator and start |
| `gallery` | Scenes of the group start | generator and start |
| `gallery` | Scenes of the group transcript | transcript |
| `gallery` | Scenes of the group chrome | chrome |
| `gallery` | Scenes of the group dialogs | dialogs |
| `gallery` | Scenes of the group sheets | sheets |
| `gallery` | Scenes of the group variants | variants |

## Capabilities

### New Capabilities

- `gallery`: the layout, the file format, the scene list, the command that writes the approach `current`, and the rules of a mock approach.

### Modified Capabilities

None.

## Impact

- Code: a module `gallery` in `crates/lott-tui` builds the state of each scene and draws it with `view_at_time`. An example program writes the files. The recipe `gallery` in the `justfile` runs it. `.gitignore` gets `/gallery/current/`.
- Tests: `crates/lott-tui/tests/it/gallery.rs` cites the scenarios.
- Docs: [testing](../../../../docs/testing.md) gets a section on the gallery in part 1.
- Out of scope: a mock approach, a change to the look of the TUI, and the screen reader output.
