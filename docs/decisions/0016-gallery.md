# 0016: A gallery of the screen states

- Status: accepted
- Date: 2026-12-09

## Decision

On 2026-12-09 the user accepted a gallery of the screen states of `lott`.
The change [add-gallery](../../openspec/changes/archive/2026-12-09-add-gallery/proposal.md) owns the rules. This record gives the choices and their reasons.

1. Each screen state is one scene with an id `<group>-<scene>`, in one file `<id>.ansi`.
2. The directory `gallery/` has one directory for each approach of the look. The code writes the approach `current`. Git ignores it.
3. A scene file has one plain heading line, then one frame as lines with SGR sequences only. A `cat` of some files shows their frames one after the other.
4. The base settings are 100 by 30, theme `dark`, truecolor and Unicode icons. The group `variants` repeats four scenes for each other setting.
5. The command `just gallery` draws each scene with `view_at_time`, from a state that the real model code builds.
6. A mock approach supplies the same scene ids, the same content and the same size, so that it differs from `current` only in the look.
7. The screen reader output and the signals outside the frame are not scenes.

## Evidence

- The mock frames of [ui-identity](../research/ui-identity.md) showed nine states, and the user compared directions with them. A scratch program drew them, so they went stale.
- `encode_buffer` in `crates/lott-tui/src/sgr.rs` writes a frame with cursor moves. A `cat` of two such frames draws the second frame over the first.
- The theme `dark` has fixed RGB colours. The theme `terminal` takes the colours of the terminal, so its file looks different in each terminal.

## Rejected options

| Option | Reason |
| --- | --- |
| Commit the approach `current` | Each change to the look would change many files. The code makes the files again in seconds. |
| Snapshot tests of each scene | The gallery is for a person who compares looks. A snapshot test would fail at each change of the look. |
| One file with all scenes | The user compares one scene of two approaches. One file for each scene makes that a `cat` of two files. |
| A frame with cursor moves, as `encode_buffer` writes it | A `cat` of more files would draw each frame over the last frame. |
| The base theme `terminal` | Its colours change with the terminal, so two people would see two looks. |
| Each scene in each setting | That makes more than 1,000 files. Four scenes show the effect of a setting. |
