# Visual identity

This page tells what makes the look of `lott` its own, and why.
It is the owner page of the identity. The specs own each exact value, and this page links to them.

> Status: the change [`add-visual-identity`](../openspec/changes/add-visual-identity/proposal.md) specifies this look. The code tasks build it. The archive task corrects this page to the look that the code draws.

## Principle

`lott` shows a conversation on one calm column.
The user selected this direction, Duet, in round four of the [UI identity research](research/ui-identity.md#selected-direction).
Decision [0011](decisions/0011-shape-of-the-tui-with-duet.md) records the shape, and decision [0010](decisions/0010-signature-default-theme.md) records the default theme.

## What has the most weight

From the most weight to the least:

1. A permission request and a question of the agent. Each one is an amber band in the flow of the conversation.
2. The user message, on its own plane, and the agent message, with a jade agent icon.
3. The thought, on a tinted card.
4. The tool calls. All tool calls between two messages fold into one row in words, such as `explored 2 files · edited parser.rs +1 −1 · ran cargo test`. The row opens when the user selects it.
5. The chrome: rules, hints and footer items, in grey.

## Colour

Each hue has one meaning:

| Hue | Meaning |
| --- | --- |
| Graphite greys | The canvas, the text and the chrome |
| Jade | The agent icon, the composer while it has the keys, and the selection bar |
| Amber | A request of the agent, and the run row that waits for the user |
| Green and red | A good result and a failure, and the lines of a diff |

The signature theme `duet` has a dark and a light variant. `lott` selects the variant from the background of the terminal.
`duet` is the default theme on a truecolor terminal. On each other terminal, the theme `terminal` stays the default, with the colours of the user. A theme that the user sets wins.
The [themes spec delta](../openspec/changes/add-visual-identity/specs/themes/spec.md) holds the value of each role.

## Structure

- Columns 0 to 2 of each row are the gutter. Column 0 holds a bar. Column 1 holds the icon of the row.
- Text starts in column 4. A time, a duration or a status ends at the right edge, in the column before the last.
- One empty row separates two items. The rows of an opened run touch.
- A hairline rule is above the composer. The composer row has the user icon on the left and the send icon on the right.
- Each overlay is a sheet with a title rule, such as `── Commands ──── 9 of 54 ──`. It opens above the composer, or on the full screen.
- Each hint is a key and a verb, such as `Enter send`. The key is the key that the key map binds.

The [app-shell spec delta](../openspec/changes/add-visual-identity/specs/app-shell/spec.md) owns these rules.

## Icons

Each icon has three forms: a Nerd Font icon, a Unicode character and an ASCII character.
With `ui.icons = "auto"`, `lott` uses the Nerd Font icons only in Ghostty, kitty and WezTerm, because these terminals bundle the Nerd Font symbols. Inside tmux, `lott` uses the Unicode form.
`ui.icons = "nerd"` or `"unicode"` forces a form. `ui.ascii = true` gives the ASCII form.
The [icons spec](../openspec/changes/add-visual-identity/specs/icons/spec.md) holds the icon table.

## What stays the same

- Each default key.
- `NO_COLOR` and `ui.colors = "none"`: each state keeps a mark, a word or a text style.
- The smallest screen of 40 columns and 10 rows.
- A usable screen at 16 colours and in ASCII.
- The wording of the screen reader mode. It prints no icon and no run row.
