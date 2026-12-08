## MODIFIED Requirements

### Requirement: Default keys of the viewer
The `viewer` context SHALL have the default keys of the viewer key table.

#### Scenario: Viewer key table
- **WHEN** the configuration changes no key and the transcript viewer is open
- **THEN** each key of this table has the effect of its row

| Action | Keys | Effect |
| --- | --- | --- |
| `view.down` | `j`, `down` | Move the item cursor down. |
| `view.up` | `k`, `up` | Move the item cursor up. |
| `view.half_down` | `ctrl+d`, `pagedown`, `space` | Scroll down by half a page. |
| `view.half_up` | `ctrl+u`, `pageup` | Scroll up by half a page. |
| `view.top` | `g`, `home` | Go to the first item. |
| `view.bottom` | `shift+g`, `end` | Go to the last item. |
| `view.previous_prompt` | `{` | Go to the user message before. |
| `view.next_prompt` | `}` | Go to the next user message. |
| `view.previous_tool` | `[` | Go to the tool call before. |
| `view.next_tool` | `]` | Go to the next tool call. |
| `view.toggle_item` | `enter` | Show or fold the detail of the item. |
| `view.toggle_all` | `a` | Show or fold the detail of all items. |
| `view.search` | `/` | Start a search. |
| `view.search_next` | `n` | Go to the next match. |
| `view.search_previous` | `shift+n` | Go to the match before. |
| `view.copy_item` | `y` | Copy the item. |
| `view.copy_code` | `c` | Copy a code block of the item. |
| `view.open_editor` | `v` | Open the transcript in the external editor. |
| `view.cancel_item` | `x` | Stop the tool call, the terminal or the subagent of the item. |
| `view.open_subagent` | `o` | Open the child session of the item. |
| `view.open_media` | `shift+o` | Open the image or the audio of the item with the system viewer. |
| `view.next_section` | `tab` | Go to the next section of the protocol log. |
| `view.close` | `q`, `esc` | Close the viewer. |

#### Scenario: Jump between prompts
- **WHEN** the viewer is open on the last item and the user presses `{`
- **THEN** the item cursor is on the last user message before that item
