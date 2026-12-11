# keymap Specification

## Purpose

The keymap capability maps keys to actions in each context, and lets the user change the map.

## Requirements

### Requirement: Contexts
Each key SHALL go to the context of the view that has the focus.
The focus SHALL be on the view that opened last and is still open. With no open view, the focus SHALL be on the composer.
A dialog or a form that opens while an overlay is open SHALL get the focus only when that overlay closes.
When the context has no action for a key, the key SHALL go to the `global` context. The requirement `Keys in a popup` gives the one exception.

#### Scenario: Context table
- **WHEN** a view of this table has the focus
- **THEN** the keys go to the context of its row

| View | Context |
| --- | --- |
| A permission dialog | `dialog` |
| A confirmation: of quit, close, delete, archive, restart and logout, the update choice dialog and the consent dialog of a registry agent, and the login command confirmation | `confirm` |
| A question form | `form` |
| The diff review | `review` |
| The transcript viewer, the plan view, the status view, the protocol log | `viewer` |
| The session list | `sessions` |
| The provider sheet | `providers` |
| A different overlay with a list: the palette, a picker, the queue, the help | `list` |
| The slash list or the mention list | `popup` |
| The composer | `composer` |

#### Scenario: Global key in an overlay
- **WHEN** the session list is open and the user presses `F12`
- **THEN** the protocol log opens

#### Scenario: Context key hides a global key
- **WHEN** the transcript viewer is open and the user presses `Ctrl+D`
- **THEN** the viewer scrolls down by half a page
- **AND** `lott` continues to run

#### Scenario: Viewer over a dialog
- **WHEN** a permission dialog is open and the user presses `F3` and then `j`
- **THEN** the item cursor of the viewer moves down
- **AND** the permission request has no answer

#### Scenario: Dialog that opens under an overlay
- **WHEN** the session list is open and a permission request arrives for the visible session
- **THEN** the keys still go to the session list
- **AND** the dialog gets the keys after the user closes the session list

### Requirement: Keys that make text
When the context of the focus takes text and has no action for a key, a key that makes a character SHALL put that character in the text.
A key that makes a character MUST NOT run an action of the `global` context while the focus takes text.

#### Scenario: Letter in the composer
- **WHEN** the composer has the focus and the user presses `q`
- **THEN** the draft gets the character `q`

#### Scenario: Letter in the viewer
- **WHEN** the transcript viewer has the focus and the user presses `q`
- **THEN** the viewer closes
- **AND** the draft does not change

### Requirement: Key names
A key name SHALL have zero or more modifiers and one key, with `+` between them, in lower case.
The modifiers SHALL be `ctrl`, `alt` and `shift`, in this order.
The key SHALL be one printable character or one of these names: `enter`, `esc`, `tab`, `space`, `backspace`, `delete`, `insert`, `up`, `down`, `left`, `right`, `home`, `end`, `pageup`, `pagedown`, `f1` to `f12`.
An upper case letter SHALL be the letter with `shift`. `G` and `shift+g` SHALL be the same key.

#### Scenario: Upper case letter
- **WHEN** the configuration binds `view.bottom` to `shift+g` in the context `viewer`
- **THEN** the key `G` in the viewer runs `view.bottom`

### Requirement: Default keys of the global context
The `global` context SHALL have the default keys of the global key table.

#### Scenario: Global key table
- **WHEN** the configuration changes no key
- **THEN** each key of this table runs the action of its row in the `global` context

| Action | Keys |
| --- | --- |
| `app.cancel_or_quit` | `ctrl+c` |
| `app.interrupt` | `esc` |
| `app.suspend` | `ctrl+z` |
| `app.redraw` | `ctrl+l` |
| `app.help` | `f1` |
| `app.palette` | `ctrl+p` |
| `app.protocol_log` | `f12` |
| `session.list` | `f2` |
| `transcript.view` | `f3` |
| `diff.review` | `f4` |
| `session.new` | `ctrl+n` |
| `session.next` | `alt+.` |
| `session.previous` | `alt+,` |
| `session.next_waiting` | `alt+w` |
| `session.mode_cycle` | `shift+tab` |
| `session.model` | `alt+m` |
| `session.thought_raise` | `alt+=` |
| `session.thought_lower` | `alt+-` |
| `transcript.detail_toggle` | `ctrl+o` |
| `transcript.thoughts_toggle` | `alt+t` |
| `transcript.scroll_up` | `pageup` |
| `transcript.scroll_down` | `pagedown` |
| `transcript.top` | `ctrl+home` |
| `transcript.bottom` | `ctrl+end` |
| `transcript.copy_last` | `alt+c` |
| `plan.toggle` | `ctrl+t` |

#### Scenario: Palette key
- **WHEN** the user presses `Ctrl+P` in the composer
- **THEN** the command palette opens

#### Scenario: Mode key
- **WHEN** the session has the modes `default` and `plan` and the user presses `Shift+Tab`
- **THEN** `lott` asks the agent for the next mode

### Requirement: Default keys of the composer
The `composer` context SHALL have the default keys of the composer key table.
Each action that needs a key of the extended keyboard protocol SHALL also have a key that each terminal sends.

#### Scenario: Composer key table
- **WHEN** the configuration changes no key
- **THEN** each key of this table runs the action of its row in the `composer` context

| Action | Keys |
| --- | --- |
| `prompt.submit` | `enter` |
| `prompt.newline` | `shift+enter`, `alt+enter`, `ctrl+j` |
| `prompt.send_now` | `ctrl+enter`, `ctrl+x` |
| `queue.pull_last` | `alt+up` |
| `prompt.editor` | `ctrl+g` |
| `prompt.stash` | `ctrl+s` |
| `prompt.history_search` | `ctrl+r` |
| `prompt.paste_image` | `ctrl+v` |
| `prompt.accept_suggestion` | `tab` |
| `prompt.expand_paste` | `alt+e` |
| `edit.char_left` | `left`, `ctrl+b` |
| `edit.char_right` | `right`, `ctrl+f` |
| `edit.word_left` | `ctrl+left`, `alt+left`, `alt+b` |
| `edit.word_right` | `ctrl+right`, `alt+right`, `alt+f` |
| `edit.line_start` | `home`, `ctrl+a` |
| `edit.line_end` | `end`, `ctrl+e` |
| `edit.up` | `up` |
| `edit.down` | `down` |
| `edit.delete_back` | `backspace`, `ctrl+h` |
| `edit.delete_forward` | `delete` |
| `edit.delete_forward_or_quit` | `ctrl+d` |
| `edit.delete_word_back` | `ctrl+w`, `alt+backspace` |
| `edit.delete_word_forward` | `alt+d` |
| `edit.kill_line_end` | `ctrl+k` |
| `edit.kill_line_start` | `ctrl+u` |
| `edit.yank` | `ctrl+y` |
| `edit.yank_cycle` | `alt+y` |
| `edit.undo` | `ctrl+_` |
| `edit.redo` | `alt+_` |

#### Scenario: Line break without the extended keyboard protocol
- **WHEN** the terminal does not report `shift+enter` and the user presses `Ctrl+J`
- **THEN** the draft gets a line break
- **AND** no prompt goes to the agent

#### Scenario: Send now without the extended keyboard protocol
- **WHEN** the session is busy, the draft is `stop` and the user presses `Ctrl+X`
- **THEN** `lott` runs `prompt.send_now`

### Requirement: Default keys of lists and popups
The `list` context SHALL have the default keys of the list key table.
`subagent.cancel` SHALL have its key only in the subagent list.
The `popup` context SHALL have the keys of the actions `list.up` to `list.cancel` of that table, and `tab` for `list.accept`.
In the mention list, `tab` SHALL run `mention.complete` in place of `list.accept`.
In the slash list, `enter` SHALL run `popup.submit` in place of `list.accept`. In the mention list, `enter` SHALL stay `list.accept`.

#### Scenario: List key table
- **WHEN** the configuration changes no key
- **THEN** each key of this table has the effect of its row in the `list` context

| Action | Keys | Effect |
| --- | --- | --- |
| `list.up` | `up` | Select the row before. |
| `list.down` | `down` | Select the next row. |
| `list.page_up` | `pageup` | Go one page up. |
| `list.page_down` | `pagedown` | Go one page down. |
| `list.first` | `home` | Select the first row. |
| `list.last` | `end` | Select the last row. |
| `list.accept` | `enter` | Use the selected row. |
| `list.cancel` | `esc` | Close the list with no effect. |
| `queue.remove` | `delete` | In the queue, remove the selected prompt. |
| `queue.move_up` | `alt+up` | In the queue, move the selected prompt up. |
| `queue.move_down` | `alt+down` | In the queue, move the selected prompt down. |
| `subagent.cancel` | `ctrl+x` | In the subagent list, stop the selected subagent. |

#### Scenario: Popup key table
- **WHEN** the configuration changes no key and the slash list is open
- **THEN** each key of this table has the effect of its row in the `popup` context

| Action | Keys | Effect |
| --- | --- | --- |
| `list.accept` | `tab` | Put the selected name, `/` before it and one space after it in the draft. |
| `popup.submit` | `enter` | Put the selected name in the draft and run `prompt.submit`. |

#### Scenario: Letter x in the subagent list
- **WHEN** the subagent list is open, its filter is empty and the user types `x`
- **THEN** the filter text is `x`
- **AND** `lott` sends no `session/cancel`

### Requirement: Filter text of a list
Each overlay of the `list` and `sessions` contexts SHALL have a filter text. A key that makes a character and that the context does not bind SHALL put that character in the filter text.
`backspace` SHALL remove the last character of the filter text. On an empty filter text, `backspace` SHALL do nothing.
The rows SHALL show only the matches of the filter text.

#### Scenario: Text filters a list
- **WHEN** the session list is open and the user types `port`
- **THEN** the list shows only the rows that contain `port`

#### Scenario: Backspace in the filter
- **WHEN** the session list is open with the filter text `port` and the user presses `Backspace`
- **THEN** the filter text is `por`

#### Scenario: Backspace on an empty filter
- **WHEN** the palette is open with an empty filter text and the user presses `Backspace`
- **THEN** the palette stays open
- **AND** the filter text is empty

### Requirement: Keys in a popup
A key that the `popup` context does not bind SHALL go to the `composer` context.
Typed text and `backspace` SHALL then edit the draft, and the popup SHALL use the new query.
Only a key that the `popup` context and the `composer` context do not bind SHALL go to the `global` context.

#### Scenario: Typing in the slash list
- **WHEN** the draft is `/se`, the slash list is open and the user types `s`
- **THEN** the draft is `/ses`
- **AND** the slash list shows the rows that match `ses`

#### Scenario: Backspace in the slash list
- **WHEN** the draft is `/ses`, the slash list is open and the user presses `Backspace`
- **THEN** the draft is `/se`
- **AND** the slash list is open

#### Scenario: Global key in a popup
- **WHEN** the slash list is open and the user presses `Ctrl+P`
- **THEN** the command palette opens

### Requirement: Default keys of the session list
The `sessions` context SHALL have the keys of the `list` context and the default keys of the session list key table.

#### Scenario: Session list key table
- **WHEN** the configuration changes no key and the session list is open
- **THEN** each key of this table has the effect of its row

| Action | Keys | Effect |
| --- | --- | --- |
| `sessions.scope` | `tab` | Change between this directory and all directories, and with the archive capability also to `Archived`. |
| `session.new` | `ctrl+n` | Make a new session. |
| `session.rename` | `ctrl+r` | Set the title of the selected session. |
| `session.fork` | `ctrl+f` | Fork the selected session. |
| `session.close` | `ctrl+w` | Close the selected live session. |
| `session.delete` | `delete`, `ctrl+d` | Delete the selected stored session. |
| `session.archive` | `ctrl+a` | Archive the selected session, or in the scope `Archived` put it back. |

### Requirement: Default keys of dialogs
The `dialog` context SHALL have the default keys of the dialog key table.

#### Scenario: Dialog key table
- **WHEN** the configuration changes no key and a permission dialog is open
- **THEN** each key of this table has the effect of its row after the key guard

| Action | Keys | Effect |
| --- | --- | --- |
| `permission.option_1` to `permission.option_9` | `1` to `9` | Answer with the option of that number. |
| `permission.allow_once` | `y` | Answer with the one option of kind `allow_once`. |
| `permission.allow_always` | `a` | Answer with the one option of kind `allow_always`. |
| `permission.reject_once` | `n` | Answer with the one option of kind `reject_once`. |
| `permission.reject_always` | `d` | Answer with the one option of kind `reject_always`. |
| `permission.full_view` | `ctrl+f` | Show the request on the full screen, or go back. |
| `list.up` | `up` | Select the option before. |
| `list.down` | `down` | Select the next option. |
| `list.accept` | `enter` | Answer with the selected option. |

#### Scenario: Digit answers a request
- **WHEN** a permission dialog shows three options and the user presses `2` after the key guard
- **THEN** `lott` answers with the second option

### Requirement: Default keys of forms
The `form` context SHALL have the default keys of the form key table.
In a text field of a form, `space`, `up` and `down` SHALL edit the text of the field.

#### Scenario: Form key table
- **WHEN** the configuration changes no key and a question form is open
- **THEN** each key of this table has the effect of its row

| Action | Keys | Effect |
| --- | --- | --- |
| `form.next` | `tab`, `down` | Go to the next field or button. |
| `form.previous` | `shift+tab`, `up` | Go to the field or button before. |
| `form.toggle` | `space` | Change a yes or no field, or one entry of a choice field. |
| `form.accept` | `enter` | Go to the next field, or press the button that has the focus. |
| `form.cancel` | `esc` | Dismiss the form. |
| `form.scroll_down` | `ctrl+d` | Scroll the message of a question down, when the message does not fit. |
| `form.scroll_up` | `ctrl+u` | Scroll the message of a question up. |

#### Scenario: Space in a text field
- **WHEN** a text field of a form has the focus and the user presses `Space`
- **THEN** the text of the field gets a space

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

### Requirement: Default keys of the review
The `review` context SHALL have the default keys of the review key table.

#### Scenario: Review key table
- **WHEN** the configuration changes no key and the diff review is open
- **THEN** each key of this table has the effect of its row

| Action | Keys | Effect |
| --- | --- | --- |
| `review.down` | `j`, `down` | Move the line cursor down. |
| `review.up` | `k`, `up` | Move the line cursor up. |
| `review.half_down` | `ctrl+d`, `pagedown` | Scroll down by half a page. |
| `review.half_up` | `ctrl+u`, `pageup` | Scroll up by half a page. |
| `review.next_hunk` | `]` | Go to the next hunk. |
| `review.previous_hunk` | `[` | Go to the hunk before. |
| `review.next_file` | `n` | Go to the next file. |
| `review.previous_file` | `p` | Go to the file before. |
| `review.comment` | `c`, `enter` | Write or change the comment of the line. |
| `review.delete_comment` | `d` | Remove the comment of the line. |
| `review.submit` | `s` | Put all comments in the draft and close the review. |
| `review.copy` | `y` | Copy the diff of the selected file. |
| `review.close` | `q`, `esc` | Close the review and keep the comments. |

### Requirement: Keys in the configuration file
The user SHALL change the keys in the table `[keys.<context>]` of the configuration file.
Each entry SHALL have an action ID as its key and a list of key names as its value.
An entry SHALL replace all default keys of that action in that context. An empty list SHALL leave the action with no key.
A key that the user binds SHALL lose its default action in that context.
The keys of the vim mode are not in the key map. The `vim-mode` capability fixes them.

#### Scenario: Replace a key
- **WHEN** the configuration has `[keys.global]` with `"app.palette" = ["f5"]`
- **THEN** `F5` opens the palette
- **AND** `Ctrl+P` does not open the palette

#### Scenario: Remove a key
- **WHEN** the configuration has `[keys.global]` with `"session.new" = []`
- **THEN** `Ctrl+N` does not make a session
- **AND** the palette shows `session.new` with no key

#### Scenario: Take the key of a default action
- **WHEN** the configuration has `[keys.global]` with `"session.list" = ["ctrl+n"]`
- **THEN** `Ctrl+N` opens the session list
- **AND** `Ctrl+N` does not make a session

### Requirement: Faults in the key configuration
`lott` SHALL ignore an entry with an unknown context, an unknown action or a key name that is not valid.
When the user binds one key to two actions in one context, `lott` SHALL ignore the two entries for that key.
For each ignored entry, `lott` SHALL write a warning note that names the context, the action and the key.
All other entries SHALL apply.

#### Scenario: Unknown action
- **WHEN** the configuration has `[keys.global]` with `"app.fly" = ["ctrl+k"]`
- **THEN** a warning note shows `keys.global: unknown action app.fly`
- **AND** `Ctrl+P` opens the palette

#### Scenario: One key for two actions
- **WHEN** the configuration binds `ctrl+k` to `app.palette` and to `session.list` in `[keys.global]`
- **THEN** a warning note names `ctrl+k`
- **AND** `Ctrl+K` runs no action

### Requirement: A key to quit always exists
When the configuration leaves `app.cancel_or_quit` with no key, `lott` SHALL keep `ctrl+c` for it and SHALL write a warning note.

#### Scenario: User removes the quit key
- **WHEN** the configuration has `[keys.global]` with `"app.cancel_or_quit" = []`
- **THEN** `Ctrl+C` runs `app.cancel_or_quit`
- **AND** a warning note shows that `ctrl+c` stays

### Requirement: Default keys of confirmations
The `confirm` context SHALL have the default keys of the confirmation key table.
The `dialog` context is only for a permission request. The `permission.*` actions SHALL have no effect in a confirmation.
Each key that the `confirm` context does not bind SHALL have no effect on the confirmation, and SHALL go to the `global` context.

#### Scenario: Confirmation key table
- **WHEN** the configuration changes no key and a confirmation is open
- **THEN** each key of this table has the effect of its row

| Action | Keys | Effect |
| --- | --- | --- |
| `confirm.yes` | `y`, `enter` | Answer yes. |
| `confirm.no` | `n`, `esc` | Answer no and close the confirmation. |
| `confirm.toggle` | `space` | In the login command confirmation, turn the selected environment entry on or off. Elsewhere, nothing. |
| `list.up` | `up` | Select the row before, in a confirmation with a list. |
| `list.down` | `down` | Select the next row, in a confirmation with a list. |

#### Scenario: Confirm with a letter
- **WHEN** the confirmation of `app.quit` is open and the user presses `y`
- **THEN** `lott` exits with status 0

#### Scenario: Digit in a confirmation
- **WHEN** the confirmation of `app.quit` is open and the user presses `1`
- **THEN** the confirmation stays open

#### Scenario: Space in a confirmation with no list
- **WHEN** the confirmation `Close this session? It still works.` is open and the user presses `Space`
- **THEN** the confirmation stays open

### Requirement: Views with a key guard
The key guard SHALL apply to a permission dialog, a question form, the update choice dialog and the consent dialog of a registry agent, and the login command confirmation. They start a program or come from the agent.
The guard SHALL last 400 ms after the view shows, and SHALL start again each time the view shows.
The key guard MUST NOT apply to each other confirmation, because the user opens it with a key.

#### Scenario: Guard of the consent dialog
- **WHEN** the consent dialog shows and the user presses `Enter` after 100 ms
- **THEN** no download starts
- **AND** the consent dialog stays open

#### Scenario: No guard for a confirmation that the user opens
- **WHEN** the user runs `session.delete` on a stored row and presses `y` 50 ms after the confirmation shows
- **THEN** `lott` sends `session/delete`

#### Scenario: Guard of the update choice dialog
- **WHEN** the update choice dialog shows and the user presses `Enter` after 100 ms
- **THEN** the update choice dialog stays open
- **AND** no consent dialog shows

### Requirement: Key guard of a confirmation
During the key guard of a confirmation, `confirm.yes` and `confirm.toggle` SHALL have no effect, and `lott` SHALL drop the key.
`confirm.no`, `list.up` and `list.down` SHALL work at once.
The `permissions` capability gives the keys that the guard drops in a permission dialog. The `elicitation` capability gives them for a question form.

#### Scenario: Space during the guard
- **WHEN** the login command confirmation shows with the entry `HTTPS_PROXY` selected and the user presses `Space` after 100 ms
- **THEN** the entry `HTTPS_PROXY` is still off

#### Scenario: Esc during the guard
- **WHEN** the consent dialog shows and the user presses `Esc` after 100 ms
- **THEN** the consent dialog is closed

### Requirement: Default keys of the provider sheet
The `providers` context SHALL have the keys of the actions `list.up` to `list.cancel` of the `list` context, and the default key of the table.
The sheet has no filter text, so that the key of `providers.disable` makes no character. `list.accept` SHALL have no effect in this context.
A key that the context does not bind SHALL go to the `global` context.

#### Scenario: Provider key table
- **WHEN** the configuration changes no key and the provider sheet is open
- **THEN** each key of this table has the effect of its row

| Action | Keys | Effect |
| --- | --- | --- |
| `providers.disable` | `x` | Disable the selected provider until the agent restarts. |

#### Scenario: Letter x elsewhere
- **WHEN** the palette is open and the user types `x`
- **THEN** the filter text is `x`
- **AND** `lott` sends no `providers/disable`

### Requirement: Default keys of the viewer fork
The `viewer` context SHALL have the default key of `view.fork_here`.
`view.fork_here` SHALL be available only on an item with a forkable cursor, as `session-cursors` says.

#### Scenario: Key of the fork
- **WHEN** the configuration changes no key and the viewer is open on an item with a forkable cursor
- **THEN** the key `f` runs `view.fork_here`

#### Scenario: Letter f in the viewer search
- **WHEN** the viewer is open, the search input has the focus and the user types `f`
- **THEN** the search text is `f`
- **AND** `lott` sends no `session/fork`
