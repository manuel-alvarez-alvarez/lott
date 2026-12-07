# Tasks

Each group is one code task. Each code task ends with a program that works and with `just check` green.
Each code task writes or updates one test for each scenario of its requirements, and cites the scenario as [spec-workflow.md](../../../../docs/spec-workflow.md) tells.
Each requirement of the delta specs is in one group only. The list under each group names them as `capability: requirement`.
The `Foundation` task builds each shared primitive of [design.md](design.md#shared-primitives). The other tasks use these primitives and add no second form.

## 1. Foundation

- [ ] 1.1 Add the seven roles, the theme `duet`, its 16-colour values, the canvas and the default theme by colour depth.
- [ ] 1.2 Add the icon set, the setting `ui.icons`, the detection from the environment and the ASCII form.
- [ ] 1.3 Put all spinners on one clock and remove the two other spinner tables.
- [ ] 1.4 Add the key hint primitive: the last key that runs the action, its spelling and its verb.
- [ ] 1.5 Add the gutter row, the fact at the right edge, the selected row, the list columns, the sheet with its title rule, the band and the note mark.
- [ ] 1.6 Add the fade, and the accessibility rules of the new marks.

Requirements:

- `themes`: Colour roles, Built-in themes, Role values of the terminal theme, Fixed themes, Theme setting, Use of the background, Contrast, Life of a theme choice, Faults of a custom theme, Duet theme, Variant of the Duet theme, Duet at 16 colours, New roles in the fixed themes, Canvas
- `icons`: Icon set, Icon setting, Detection of the Nerd Font symbols, Icons inside tmux, ASCII icons, Width of an icon, No icon in the screen reader mode
- `configuration`: Settings
- `prompt-turn`: Spinner
- `status-line`: Keys in the hints, Key names in the hints
- `app-shell`: Gutter and text column, Facts at the right edge, Sheets, Selected row, Columns of a list, Dialog bands, Colours of a band, Fade in, Marks of notes on each surface
- `accessibility`: No animation, ASCII symbols, Colour is never the only signal, Use at the smallest screen, Wording of the screen reader mode

## 2. Transcript

- [x] 2.1 Draw each item with its gutter icon: user plane and time, agent icon, thought card, notes, notices and compaction.
- [x] 2.2 Wrap the text in the text column, and draw the sticky prompt with the user icon.
- [x] 2.3 Draw the tool row with its kind icon, its facts, its status icon at the right edge, and the diff with old and new numbers.

Requirements:

- `transcript`: Look of a user message, Embedded text resource, Folded thoughts, Shown and hidden thoughts, Thoughts toggle, Text width, Sticky prompt, Notes, Notices from the agent, Compaction items, Space between items, Gutter of each item, Look of an agent message, Time of a user message
- `tool-calls`: Tool call entity, Row of a tool call, Status marks, Diff counts, Title, Kinds, Diff from two texts, Colours of a diff, Header of a diff, Stale tool calls at the end of a v1 turn, Tool calls when the agent exits, Result of a stop request, Tool calls of a session that loads

## 3. Tool runs

- [x] 3.1 Group the tool calls between two items that show a row into one run.
- [x] 3.2 Draw the run row: its words, its status, its duration, the waiting bar and the narrow form.
- [x] 3.3 Open and fold a run in the viewer and in full detail, with the tool rows behind the hairline.
- [x] 3.4 Show the failed content, the running output and the session line under the run row, and fold the diffs.

Requirements:

- `tool-calls`: Compact detail, Diff in compact detail, Failed tool call in compact detail, Running terminal in compact detail, Full detail, Groups of tool calls, Tool calls that are not in a group, Updates of a group, Group in the viewer, Session content, Words of a run row, Name in a run phrase, Status of a run, Run that waits for the user, Opened run, Run row on a narrow screen
- `transcript`: Jumps in the viewer

## 4. Main screen

- [ ] 4.1 Draw the first screen: the title row, the welcome text, the hint row and the state rows.
- [ ] 4.2 Replace the composer box with the rule and the composer row. Move the mode name to the footer.
- [ ] 4.3 Draw the footer with the new hints and the new default items. Repair the item `protocol`.
- [ ] 4.4 Draw the live area with its hierarchy: the status row, the sending row, the row `Queue paused`, the queue rows and the other rows.

Requirements:

- `app-shell`: First screen, Start view, Main screen regions, Content of the first screen, Look of the live area
- `transcript`: Empty session
- `subagents`: Child view
- `composer`: Composer rows, Placeholder, Prompt suggestion, End of a prompt suggestion, Border labels, Border colour, Composer row, Long mode name (removed)
- `status-line`: Footer row, Footer items, Narrow screen, Hints, Session on screen, Long agent text, No footer in the screen reader mode
- `prompt-turn`: Status row, Queue rows, Send-now hint, Prompt for a session that is not ready, Queue a prompt, Queue after a normal end, Paused queue, Send now with an interrupt, Prompt that waits for the agent, One prompt that waits for the agent, Queue of each session, Agent command as a prompt

## 5. Overlays

- [ ] 5.1 Draw each overlay as a sheet of the overlay table, with the filter in the composer row, and draw the popups.
- [ ] 5.2 Draw the transcript viewer with no title rule and with its status row in the footer.
- [ ] 5.3 Group the palette and the help, show slash names in the palette, and align the columns of each list.
- [ ] 5.4 Draw the session list, the queue sheet, the status view, the protocol log and the diff review with their new rows, headings, cursors and hints.

Requirements:

- `app-shell`: Overlays, Filter of a sheet in the composer row, Hints of a sheet, Popups
- `transcript`: Transcript viewer, Hints of the viewer
- `prompt-turn`: Queue overlay
- `commands`: Action registry, Command palette, Palette filter, Help, Groups of the palette and the help
- `sessions`: Row of the session list, Header of the session list
- `diagnostics`: Status view, Capability lines of the status view, Headings of the status view, Agent error output section
- `diff-review`: Review header, Size of the file list, Diff of the selected file, Line cursor, Hints of the review

## 6. Dialogs

- [ ] 6.1 Draw the permission request as a band in the flow, with its title row, lead line, subject, options and footer hints.
- [ ] 6.2 Draw the question as a band, with the focus look and the footer hints.
- [ ] 6.3 Draw each confirmation, the consent dialog, the login command confirmation and the rename input as a band with a title, and the composer row under a band.
- [ ] 6.4 Show the diff of a request only in its band.

Requirements:

- `app-shell`: Quit, Transcript under a band, Titles of the dialogs
- `composer`: Composer under a dialog
- `permissions`: Permission request, Permission dialog, Title line of the dialog, Subject of the request, Subject limit, Option rows, Hint row, Letter keys, Full view, Views over a dialog, Dialog on a small screen, Lead line of the dialog, Selected option, Diff only in the band, Answer, Withdrawn request, Locations in the dialog, Subjects of a v2 request
- `elicitation`: Layout of a form, Layout of a URL question, Host of the URL, Look of the focus in a form, Hints of a form
- `sessions`: Confirmation dialog
- `agent-catalog`: Content of the consent dialog
- `authentication`: Confirmation of a login command

## 7. Archive

- [ ] 7.1 Make sure that a test cites each scenario of this change.
- [ ] 7.2 Mark each completed item of this file.
- [x] 7.3 Archive the change with `openspec archive add-visual-identity --yes`, and repair the relative links of the moved files.
- [x] 7.4 Correct `docs/visual-identity.md` so that it tells the look that the code draws, and remove its status note.
- [x] 7.5 Run `openspec validate --all --strict` and `just check`.
