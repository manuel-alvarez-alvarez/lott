## Decisions

- Place of the rule: the layout of the agent picker only. Other option: change `list_columns` for all lists. Reason: other lists keep their behaviour.
- Order of the cuts: description, then name, then readiness, then the index version as the last resort. Reason: the version cell is short and the user must read it whole.
- Floor of the name: 1 cell plus `…` (ASCII `...`). Other option: cut the name to nothing. Reason: the user still tells the rows apart.
- Spare cell: the version cell with `→` is one cell wider. Other option: no spare cell. Reason: a terminal that draws `→` 2 cells wide does not move the readiness out of line.
- Command of a named agent: it shares the version column and the picker cuts it to the space that is left. Reason: a long command must not push the version cell out.
- Fallback of the version cell: step 1 the whole cell, step 2 the index version alone when the whole cell is wider than the room, step 3 the index version with `…` only when the index version alone is wider. The room is the row less the name floor, the readiness `update` (6 cells) and the gaps. Other option: cut the whole cell. Reason: the index version and the readiness `update` still tell the user what to do.
- Supported screen: 40 columns and more. A screen under `SMALLEST_SCREEN` does not draw the picker, so the name floor and the width of `update` always fit.
