# Visual identity

This page tells what makes the look of `lott` its own, and why.
It is the owner page of the identity. The specs own each exact value, and this page links to them.

## Principle

`lott` shows a conversation on one calm column.
The user selected this direction, Duet, in round four of the [UI identity research](research/ui-identity.md#selected-direction).
Decision [0011](decisions/0011-shape-of-the-tui-with-duet.md) records the shape, and decision [0013](decisions/0013-remove-the-duet-theme.md) records the themes.

## What has the most weight

From the most weight to the least:

1. A permission request and a question of the agent. Each one is a band in the role `attention`, in the flow of the conversation.
2. The user message, on its own plane, and the agent message, with the agent icon in the role `avatar`.
3. The thought, on a tinted card.
4. The tool calls. All tool calls between two messages fold into one row in words, such as `explored 2 files · edited parser.rs +1 −1 · ran cargo test`. The row opens when the user selects it.
5. The chrome: rules, hints and footer items, in dim text.

## Colour

Each colour role has one meaning:

| Role | Meaning |
| --- | --- |
| `text`, `text_dim` and `canvas_background` | The text, the chrome and the canvas |
| `accent` and `border_focus` | The composer while it has the keys, and the selection bar |
| `attention` | A request of the agent, and the run row that waits for the user |
| `success`, `error` and the diff roles | A good result and a failure, and the lines of a diff |

`terminal` is the default theme at each colour depth. It follows the colours of the user's terminal and paints no canvas. Its dark or light column follows the background of the terminal.
With `ui.background = "auto"`, it also follows a light or dark change of the terminal during a session. It asks for the reports with mode 2031, as [record 0012](decisions/0012-terminal-default-theme-and-live-background.md) says.
The fixed themes `dark`, `light`, `dark-colorblind` and `light-colorblind` are also built in. A theme file can set each role, the canvas included. A theme that the user sets wins.
`lott` has no signature theme. [Record 0013](decisions/0013-remove-the-duet-theme.md) says why.
The [themes spec](../openspec/specs/themes/spec.md) holds the value of each role.

## Structure

- Columns 0 to 2 of each row are the gutter. Column 0 holds a bar. Column 1 holds the icon of the row.
- Text starts in column 4. A time, a duration or a status ends at the right edge, in the column before the last.
- One empty row separates two items. A tool row has no hairline, and tool rows with no body touch.
- A user message is a block: a plane that covers column 1 to the column before the last, with a half row `▄` above it and `▀` below it. The half rows take the place of the empty rows next to it.
- An opened run has the Indent look. A tool row has its kind icon in column 4 and its title from column 6. A body starts in column 6, with one empty row above it and one below it.
- A hairline rule is above the composer. The composer row has the user icon on the left and the send icon on the right.
- Each overlay is a sheet with a title rule, such as `── Commands ──── 9 of 54 ──`. It opens above the composer, or on the full screen.
- Each hint is a key and a verb, such as `Enter send`. The key is the key that the key map binds.

The [app-shell spec](../openspec/specs/app-shell/spec.md) owns these rules.

## Icons

Each icon has three forms: a Nerd Font icon, a Unicode character and an ASCII character.
With `ui.icons = "auto"`, `lott` uses the Nerd Font icons only in Ghostty, kitty and WezTerm, because these terminals bundle the Nerd Font symbols. Inside tmux, `lott` uses the Unicode form.
`ui.icons = "nerd"` or `"unicode"` forces a form. `ui.ascii = true` gives the ASCII form.
The [icons spec](../openspec/specs/icons/spec.md) holds the icon table.

## What stays the same

- Each default key.
- `NO_COLOR` and `ui.colors = "none"`: each state keeps a mark, a word or a text style.
- The smallest screen of 40 columns and 10 rows.
- A usable screen at 16 colours and in ASCII.
- The wording of the screen reader mode. It prints no icon and no run row.
