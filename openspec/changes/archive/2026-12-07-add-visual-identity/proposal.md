## Why

`lott` has no look of its own. The default theme `terminal` takes the 16 colours of the terminal of each user, so two terminals give two looks.
The screen also has weak points: a heavy composer box, overlays with and without a border, a permission dialog with no title, hints that ignore the key map, and a tool row for each tool call.
The user selected the direction Duet in [UI identity of lott](../../../../docs/research/ui-identity.md#selected-direction), round four, with no changes.
This change specifies Duet for each surface, so that the code tasks can build it.

## What Changes

- Add the signature theme `duet`, with a dark and a light variant and a value for each colour role. It paints its own canvas.
- Make `duet` the default theme at the colour depth `truecolor`. At each other depth, `terminal` stays the default. A theme that the user sets wins.
- Add seven colour roles: `canvas_background`, `thought_background`, `attention`, `attention_background`, `avatar`, `gutter` and `tool_text`.
- Add an icon set with a Nerd Font form, a Unicode form and an ASCII form, and the setting `ui.icons` (`auto`, `nerd`, `unicode`). `auto` uses Nerd Font icons only in Ghostty, kitty and WezTerm, and not inside tmux.
- Give each row a 3-column icon gutter. Text starts in column 4. Facts align at the right edge.
- Show the user message on a plane as wide as its text, with its time. Show the agent icon in jade. Show a thought as a card, in full by default.
- Fold all tool calls between two messages into one run row in words, such as `explored 2 files · edited parser.rs +1 −1 · ran cargo test`. The run opens in place when the user selects it with `F3` and `Enter`.
- Show a permission request and a question as an amber band in the flow of the transcript. The composer row stays in view, dim.
- Replace the composer box with a hairline rule, the user icon and a send icon. The placeholder becomes `Message <agent name>`.
- Make each overlay a sheet with a title rule: above the composer, or on the full screen. Give lists aligned columns and one selection bar.
- Group the palette and the help. Show slash names in the palette, not action IDs.
- Write each key hint as a key and a verb, with the key that the key map binds, on each surface.
- Give the first screen a title row, a welcome text and a hint row.
- Show the diff with old and new line numbers. Show the diff of a request only in its band.
- Make all spinners show the same frame at the same time.
- Repair the footer item `protocol`, the note marks of the first screen and the hierarchy of the live area and of the status view.
- **BREAKING**: the default theme on a truecolor terminal changes from `terminal` to `duet`.
- **BREAKING**: the default of `transcript.thoughts` changes from `folded` to `shown`, and the default of `footer.items` loses `agent`.
- **BREAKING**: in compact detail a diff no longer shows under its tool call. It shows when the user opens the run.

Each default key, `NO_COLOR`, the 40 by 10 minimum and the wording of the screen reader mode stay the same.

## Capabilities

### New Capabilities

- `icons`: the icon set, its three forms, the setting `ui.icons` and the detection of the terminals that bundle the Nerd Font symbols.

### Modified Capabilities

- `themes`: the theme `duet`, the default theme by colour depth, seven new roles, the canvas and the contrast pairs of the new roles.
- `configuration`: the settings `ui.theme`, `ui.icons`, `ui.animations`, `transcript.thoughts` and `footer.items`.
- `app-shell`: the first screen, the regions, the gutter, the facts at the right edge, the live area, sheets, popups, selected rows, list columns, bands, dialog titles, note marks and the fade.
- `transcript`: the look of each item, the thought card, the text column, the viewer and its hints, and the jumps over runs.
- `tool-calls`: runs of tool calls, the run row and its words, the tool row, status icons, diff counts and the diff gutter.
- `composer`: the rule, the composer row, the placeholder, the labels and the composer under a band.
- `status-line`: the hints, the key rule of each surface, the default footer and the item `protocol`.
- `prompt-turn`: the status row, one spinner clock, the queue rows, the sending row, the row `Queue paused` and the send-now hint.
- `permissions`: the permission band, its row order, its lead line, its option rows, its position fact and the diff only in the band.
- `elicitation`: the question band, the focus look and the hints of a form.
- `commands`: the palette, its filter, the help, and the groups of the two.
- `sessions`: the rows and the title of the session list, and the confirmation band.
- `diagnostics`: the headings and the hierarchy of the status view, and the section of the protocol log on its title rule.
- `agent-catalog`: the consent band and its hints.
- `authentication`: the band and the hints of the login command confirmation.
- `subagents`: the row of the child view under the composer rule, with its hint.
- `diff-review`: the title rule, the selection bar, the line cursor, the old and new line numbers, and the hints of the review.
- `accessibility`: no fade without motion, new ASCII forms, the signal table, the smallest screen and the wording of the screen reader mode.

## Impact

- Code: `lott-core` (theme, look, icons, transcript, tool runs, keymap hints, spinner) and `lott-tui` (palette, screen modules, footer, transcript view). `design.md` names the module of each shared primitive.
- Tests: many tests that cite a modified scenario must change their expected text. Each modified requirement keeps the name of each scenario, so each citation stays valid.
- Docs: the new page `docs/visual-identity.md`, and the decision records 0010 and 0011. They replace 0009 and 0008.
- Out of scope: new default keys, a side panel, new themes other than `duet`, and the archive of this change.
