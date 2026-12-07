## Context

The user selected the direction Duet in [UI identity of lott](../../../../docs/research/ui-identity.md#selected-direction), round four, with no changes.
That page holds the frames, the palette, the icon table and the rules of Duet. This change turns them into claims.
The decisions [0010](../../../../docs/decisions/0010-signature-default-theme.md) and [0011](../../../../docs/decisions/0011-shape-of-the-tui-with-duet.md) record the choices. They replace 0009 and 0008.
The page [Visual identity](../../../../docs/visual-identity.md) explains the identity to a reader.

The delta specs are the claims. This page gives the terms, the shared primitives, the owner module of each primitive and the reasons.
When this page and a delta spec disagree, the delta spec is correct, and this page needs a repair.

## Goals

- Give `lott` one look that a user can recognize: graphite greys, jade for the agent and the active input, amber only for a request.
- Give the conversation, the questions, the permission requests and the thoughts the most visual weight.
- Fold the tool calls between two messages into one row until the user selects them.
- Keep each default key, `NO_COLOR`, the 40 by 10 minimum, a usable screen at 16 colours and in ASCII, and the wording of the screen reader mode.
- Build each shared primitive one time, in the `Foundation` task, so that each surface task uses the same code.

## Non-goals

- New default keys or new actions.
- A side panel, a second layout or a scrollback mode.
- A change to the screen reader mode, other than the claim that it keeps its wording.
- A change to the colour-blind themes, other than the values of the new roles.

## Terms

| Term | Meaning |
| --- | --- |
| Gutter | Columns 0 to 2 of a row. Column 0 holds a bar. Column 1 holds an icon. |
| Text column | The columns from column 4 to the column before the last. |
| Right edge | The column before the last. A fact ends there. |
| Fact | A short value at the right edge: a time, a duration, a status, a count. |
| Plane | A background that covers the text of a row and one cell before and after it. The user message has a plane. |
| Card | The plane of a thought. |
| Run | All tool calls that follow each other, with no item that shows a row between them. |
| Run row | The one row of a folded run: the run icon, the words and the status. |
| Tool row | The row of one tool call in an opened run, in full detail or in the viewer. |
| Opened run | A run that shows its tool rows behind a hairline `│`. |
| Sheet | An overlay with a title rule and no other border. |
| Full sheet | A sheet that covers the transcript, the live area and the composer. |
| Title rule | The first row of a sheet: `── Title ─── fact ──`. |
| Band | A dialog at the end of the transcript, with a bar in column 0 of each row. |
| Request band | The band of a permission request or of a question. It is amber. |
| Hint | A key and a verb, such as `Enter send`. |
| Icon form | `nerd`, `unicode` or `ascii`. |

## Shared primitives

The `Foundation` task builds each primitive of this table. Each surface task uses them and adds no second form.

| Primitive | Owner module | Spec |
| --- | --- | --- |
| The seven new roles | `crates/lott-core/src/theme/role.rs` | `themes`: Colour roles |
| The theme `duet` and its 16-colour values | `crates/lott-core/src/theme/builtin.rs` | `themes`: Duet theme, Duet at 16 colours, Variant of the Duet theme |
| The default theme by colour depth | `crates/lott-core/src/look.rs` | `themes`: Built-in themes, Theme setting |
| The canvas paint | `crates/lott-tui/src/palette.rs`, called from `crates/lott-tui/src/screen/mod.rs` | `themes`: Canvas |
| The icon set and the icon form | `crates/lott-core/src/icons.rs` (new) | `icons` |
| The environment of the icon detection | `crates/lott-core/src/look.rs`, filled by `crates/lott-tui/src/lib.rs` as for `COLORTERM` | `icons`: Detection of the Nerd Font symbols, Icons inside tmux |
| One spinner clock | `crates/lott-core/src/lib.rs` | `prompt-turn`: Spinner |
| The key hint: the last key that runs the action, its spelling and its verb | `crates/lott-core/src/keymap.rs` and `crates/lott-core/src/key.rs` | `status-line`: Keys in the hints, Key names in the hints |
| The gutter row and the fact at the right edge | `crates/lott-tui/src/screen/mod.rs` | `app-shell`: Gutter and text column, Facts at the right edge |
| The selected row and the list columns | `crates/lott-tui/src/screen/mod.rs` | `app-shell`: Selected row, Columns of a list |
| The sheet and its title rule | `crates/lott-tui/src/screen/overlays.rs` | `app-shell`: Sheets, Overlays |
| The band, its title row and its colours | `crates/lott-tui/src/screen/dialogs.rs` | `app-shell`: Dialog bands, Colours of a band |
| The composer rule and the composer row | `crates/lott-tui/src/screen/main_view.rs` | `composer`: Composer row, Border labels, Border colour |
| The note mark | `crates/lott-tui/src/screen/main_view.rs` | `app-shell`: Marks of notes on each surface |
| The fade | `crates/lott-tui/src/palette.rs` | `app-shell`: Fade in |
| The run: grouping, words and status | `crates/lott-core/src/transcript/tool.rs` | `tool-calls`: Groups of tool calls, Words of a run row, Status of a run |
| The diff gutter with old and new numbers | `crates/lott-core/src/transcript/diff.rs` | `tool-calls`: Diff from two texts |

The layer rules stay. `lott-core` holds the icon table, the theme values, the run model and the hint text. `lott-tui` reads the environment and draws.

## Decisions

### D1: Duet is the default only at the colour depth `truecolor`

Duet paints its own canvas and needs RGB values for its planes. At 256 colours the nearest palette colours lose the low contrast steps of the planes. At 16 colours the terminal palette of the user is the better default.
A user can set `ui.theme = "duet"` at each depth. The table `Duet at 16 colours` keeps the structure usable there.

### D2: The icon detection reads only the environment

A program cannot put a font in a terminal. The sources confirm that Ghostty, kitty and WezTerm bundle the Nerd Font symbols, and give the variables that name each one.
Inside tmux the variables of the first terminal stay, so `auto` gives the Unicode form there. The XTVERSION reply is not checked, so `lott` sends no new probe.

### D3: A run replaces the group of reads and searches

The requirement names `Groups of tool calls`, `Tool calls that are not in a group`, `Updates of a group` and `Group in the viewer` stay, so that each test citation stays valid. Their text now describes the run.
A run holds each kind and each status. A failed tool call shows its error under the run row, so a failure does not hide in a fold.

### D4: A request is a band in the flow, not a box in place of the composer

The band sits at the end of the transcript, under the run row that waits. The composer row stays, dim, and takes no key.
Record 0008 rejected "a bar above a live composer", because each answer then needs one more key. The band takes the keys at once, so that reason still holds.

### D5: Each overlay is a sheet

Today six overlays have no border and the others have one. Each overlay now has a title rule and no other border.
The transcript viewer is the one exception: it is the transcript with a cursor, as the frame of Duet shows. Its status row is the footer row.

### D6: The hint names the last key of the action that runs it in the state of the view

The default lists end with the key that each terminal sends. In a text field of a form, `Down` edits the text, so the hint of `form.next` names `Tab` there.
No surface writes a fixed key name. This repairs the confirmation hints, the scroll hint and the `? help` text.

### D7: Thoughts show by default

The user asked that thoughts have the most weight. The frames of Duet show the thought card open. `Alt+T` folds them.

### D8: The footer drops the agent name by default

The first screen and the composer placeholder name the agent. The frames of Duet show `mode · model · context` in the footer. A user can add `agent` to `footer.items`.

## Differences from the frames of the research page

The frames are drawings. The delta specs differ from them in these points, for the reason of each row.

| Point | Frame | Spec | Reason |
| --- | --- | --- | --- |
| Palette row | Shows the action ID, such as `session.new` | Shows the slash name, such as `/new` | The orchestrator listed the action IDs as a defect. A user does not type an action ID. |
| Viewer hint of `view.close` | `q close` | `Esc close` | The key rule names the last key of the list: `q`, `esc`. |
| Folded thought | `Thought · folded` | `Thought · ` and the first line | The present spec shows a line of the thought. A line tells more than a word. |
| Diff in a permission band | No header line | The header line with the path | A request can change a file that its title does not name. |
| Context item | `12%` | `ctx 12%` | A number with no label does not say what it counts. |
| Lead line of a permission band | `asks to change one line.` | `asks to change a file.` | The phrase comes from the kind of the tool call. `lott` does not count changed lines for the sentence. |
| Form hint of `form.accept` on a choice | `Enter submit` | `Enter next` | On a field, `form.accept` goes to the next field. |
| Queue overlay row | Not drawn | Place and text | The live queue row lost its `Queued <n>:` prefix, so the overlay gives the place. |

## Known defects that this change repairs

| Defect | Requirement |
| --- | --- |
| Three spinner definitions run out of phase. | `prompt-turn`: Spinner, scenario `Spinners in phase` |
| Fixed hint text in the confirmations, the scroll hint and `? help` ignores the key map. | `status-line`: Keys in the hints; `app-shell`: Titles of the dialogs; `sessions`: Confirmation dialog; `agent-catalog`: Content of the consent dialog |
| Six overlays have no border and the others have one. | `app-shell`: Overlays, Sheets |
| The permission dialog has no title. | `permissions`: Title line of the dialog; `app-shell`: Dialog bands |
| The palette shows action IDs, and lists have no column alignment. | `commands`: Command palette; `app-shell`: Columns of a list |
| The footer always shows `ACP v1`. | `status-line`: Footer items, scenario `Protocol of a v2 agent` |
| The first screen writes `Warning:` and the transcript writes `!`. | `app-shell`: Start view, Marks of notes on each surface |
| The status overlay and the live area have no visual hierarchy. | `diagnostics`: Status view, Headings of the status view; `app-shell`: Look of the live area |

## Risks

- Many tests change their expected text. Each modified requirement keeps its scenario names, so the citations stay valid. Each code task updates the tests of its group.
- A Nerd Font glyph can take two cells in some terminals. The space after each icon gives it room.
- The fade adds draws. It runs only at `truecolor` with motion on, and it ends after 150 ms.
- A hybrid can lose the strongest marks of its parents. The user saw the frames and selected Duet with no changes.

## Migration

- A user who wants the old look sets `ui.theme = "terminal"`, `transcript.thoughts = "folded"` and adds `agent` to `footer.items`.
- A custom theme keeps its base. A custom theme can use the base `duet`.
