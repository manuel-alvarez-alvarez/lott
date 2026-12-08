## Context

On 2026-12-08 the user selected two looks from sketches: the Block look of a user message and the Indent look of an opened run.
The archived design [add-visual-identity](../archive/2026-12-07-add-visual-identity/design.md#terms) gives the terms gutter, text column, right edge, plane, card, run and hairline.
On the same day the user answered the open points D2, D3, D4 and the words of a run row, and accepted the change. After the review fixes, the user accepted the change again on the same day.
This page changes two of these terms and adds three. The delta specs are the claims. When this page and a delta spec disagree, the delta spec is correct.

## Terms

| Term | Meaning |
| --- | --- |
| Plane | A background of one role under the cells of a row. The plane of a user message now covers column 1 to the column before the last, in place of "the text and one cell before and after it". The card of a thought keeps its own width. |
| Block | A user message on its plane, with its half rows. |
| Half row | A row of the glyph `▄` or `▀` in the colour of the plane, on the canvas. It draws the lower or the upper half of a row of the plane. |
| Body | The rows under a tool row or under a folded run row: the detail of a tool call. `tool-calls`: Body of a tool call lists them. |
| Opened run | A run that shows its tool rows under its run row. It has no hairline. |

## Sketches

The sketches use the `unicode` icon form. Column 0 is the left edge.

### Block look

The sketch has 60 columns, because `Time of a user message` shows the time only at 60 columns or more. The sketch of the user had 52 columns and showed the time.

```text
0         1         2         3         4         5
012345678901234567890123456789012345678901234567890123456789
 ▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄
 »  refactor the parser so that it reports the        14:02
    column of each error
 ▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀
```

- The plane of `user_background` is under columns 1 to 58 of the two text rows.
- The half rows cover columns 1 to 58. Column 0 and column 59 stay off the plane.
- With no colour: no plane, an empty row in place of each half row, and bold text.
- In ASCII: the plane stays, and an empty row is in place of each half row.

### Indent look

The sketch has 52 columns and full detail. The two reads last 0.1 seconds, so they show no duration, by the rule `Duration`.

```text
 ▾  4 tool calls +1 −1                       ✗ 6.1s
    ≡ Read src/lib.rs                             ✓
    ≡ Read src/main.rs                            ✓
    ✎ Edit src/main.rs · +1 −1               ✓ 1.9s

      src/main.rs
      1 1   let a = 1;
      2   - let b = 2;
        2 + let b = 3;

    ▷ Run cargo test · exit 1                ✗ 4.0s

      $ cargo test
      test parser::column ... FAILED
      exit 1
```

- The run row has the open item icon in column 1 and its words from column 4.
- A tool row has its kind icon in column 4 and its title from column 6.
- A body starts in column 6, under the title of its tool row.
- The two reads have no body, so their rows touch the rows next to them.

The sketch of the user wraps the words of the run row onto two rows.
The words of a run row are out of scope. At 52 columns they do not fit, so the rule `Run row on a narrow screen` gives `4 tool calls +1 −1`. The user agreed to keep that rule.

## Decisions

### D1: The plane starts in column 1, so column 0 keeps only a bar

`app-shell`: Gutter and text column says that column 0 holds only a bar, and that `lott` writes nothing in the last column.
The plane covers columns 1 to the column before the last. It is the full width that a row of content has.
The selected row of a list uses the same columns, so the selection bar in column 0 of the viewer stays visible next to a block.
The sketch of the user also leaves column 0 empty. `app-shell` needs no change.

### D2: The half rows take the place of the empty rows between items

Each item has one empty row between it and the next item. A half row is half empty, so it also separates the block from its neighbours.
A user message thus takes the same number of rows as before this change.

### D3: Each mode keeps the rows of the block

With no colour or in ASCII, `lott` draws no half row glyph. An empty row then takes the place of each half row.
So the rows of the transcript are the same at each colour depth and in each icon form. A scroll position stays valid after a change of the theme.

### D4: The sticky prompt and the live rows have no half rows

The sticky prompt is one row over the content. A half row would hide one more row of content. Its text stays dim, as before this change.
The live area has at most 8 rows, and 10 rows at the smallest screen. A half row would take a row from the queue or from the transcript.

### D5: A body starts 2 columns deeper than its row

A tool row starts in column 4 and its title starts in column 6. A run row has its words from column 4.
A body in column 6 aligns with the title of a tool row. It also keeps the column 6 that the exceptions under a folded run row have today.

### D6: The empty row under a body is also the space to the next item

When a body ends a run, the empty row under it and the empty row between items are the same row. Two empty rows never follow each other.

### D7: The scenario names stay

Each modified requirement keeps the names of its scenarios, so that each test citation stays valid.
The scenario `Plane as wide as the text` keeps its name, but now checks the plane from column 1 to the column before the last.

## Risks

- The glyphs `▄` and `▀` need a font with block elements. Each terminal font that draws `▌` for the selection bar also has them.
- At 16 colours, the plane uses the ANSI colour of `user_background` as a background and the same colour as the foreground of a half row. The terminal maps both to one palette entry, so the two halves match.
- Tests that read the rows of a user message, of an opened run and of a body change their expected rows.
