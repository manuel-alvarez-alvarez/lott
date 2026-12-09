# Gallery

The gallery shows each screen state of `lott` as a file of one frame.
The spec [gallery](../openspec/changes/add-gallery/specs/gallery/spec.md) owns the rules, and [record 0016](decisions/0016-gallery.md) gives the reasons.

## Run the tool

```text
just gallery
```

The recipe runs the example program `gallery` of `lott-tui`. It writes one file `<group>-<scene>.ansi` for each scene into `gallery/current/`.
Git ignores that directory. The recipe is not a part of `just check`.
The last output line gives the count of the files and the directory.

| Option | Values | Default |
| --- | --- | --- |
| `--theme` | `terminal`, `dark`, `light`, `dark-colorblind`, `light-colorblind` | `dark` |
| `--colors` | `truecolor`, `256`, `16`, `none` | `truecolor` |
| `--icons` | `nerd`, `unicode`, `ascii` | `unicode` |
| `--size` | `<columns>x<rows>`, 40x10 or more | `100x30` |
| `--out` | A directory | `gallery/current` |

The options replace the base settings of each scene, except the scenes of the group `variants`, which keep their own.
A value that is not valid stops the command before it removes or writes a file.

```text
just gallery --theme light --colors 256 --icons nerd --size 120x36
```

## Show the scenes

Each file has a heading line and then one frame, with SGR sequences only. Use `cat` in a terminal that is as wide as the frame:

```text
cat gallery/current/start-*.ansi
cat gallery/current/start-first-screen.ansi gallery/mock/start-first-screen.ansi
```

The second command shows one scene of two approaches, one after the other.
A terminal of 100 columns shows the base size. A narrower terminal wraps the lines.

## Add a scene

The code is in `crates/lott-tui/src/gallery/`. Each scene group has its own module, and `fixture.rs` holds the helpers that the groups share.

1. Add the scene to the function `scenes` of the module of its group. Give it the id, the text that its frame holds and a function that builds its state.
2. Build the state from `Setup`: `setup.session()` gives a connected session, and `setup.send` gives an event at the fixed clock.
   Use the real events of `lott-core`, and do not read the terminal, the environment or a file.
3. Add the scene to the table of its requirement in the spec, and to the test of its group.
4. Run `cargo nextest run -p lott-tui gallery::`.

## Add a mock approach

A mock approach is a directory `gallery/<approach>/` that git tracks. Its name is not `current`.

1. Write one file for each scene id of the groups `start` to `sheets`. The group `variants` can stay out.
2. Give each file the format of `current`: the heading line `<id> · <columns>x<rows> · <theme> · <depth> · <icons>`, then one line for each row of the frame.
3. Keep the content and the size of the scene of `current`. Change only the look.
4. Run `cargo nextest run -p lott-tui gallery::each_mock_approach_has_each_base_scene`. It checks the files and the sizes.
