# commands Specification

## Purpose

The commands capability gives each user action one name, and gives the user the palette, the slash list and the help to find it.

## Requirements

### Requirement: Action registry
Each thing that the user can do SHALL be one action with a stable ID of the form `<area>.<verb>`.
Each action SHALL have a description of one line.
One registry SHALL hold all actions. The palette, the slash list, the key map and the help SHALL read that registry.
An action SHALL be available or not available. An action that is not available SHALL have a reason of one line.

#### Scenario: Help shows a changed key
- **WHEN** the configuration binds `app.palette` to `ctrl+k` and the user opens the help
- **THEN** the help shows `Ctrl+K` for `app.palette`
- **AND** the help does not show `Ctrl+P` for `app.palette`

#### Scenario: Action that is not available
- **WHEN** the agent cannot fork sessions and the user runs `session.fork`
- **THEN** no request goes to the agent
- **AND** the footer shows `The agent cannot fork a session`

### Requirement: Client commands
`lott` SHALL have each action of the client command table.
Each action SHALL have the slash name, the argument and the effect of its row. The capability in the last column owns the effect.
The contexts `list`, `popup`, `sessions`, `providers`, `dialog`, `confirm`, `form`, `viewer` and `review` have more actions. The `keymap` capability lists them. The actions `session.archive`, `providers.disable` and `view.fork_here` are in those lists, with no slash name.

#### Scenario: Client command table
- **WHEN** the user opens the command palette with no filter
- **THEN** the palette has one row for each action of this table
- **AND** the slash list has each slash name of this table

| Action | Slash name | Argument | Effect | Owner |
| --- | --- | --- | --- | --- |
| `app.cancel_or_quit` | none | none | Clear, interrupt or quit in layers | `app-shell` |
| `app.interrupt` | none | none | Close the top view or interrupt the turn | `prompt-turn` |
| `app.quit` | `/quit` | none | Quit `lott` | `app-shell` |
| `app.suspend` | none | none | Stop `lott` as a job of the shell | `terminal-integration` |
| `app.redraw` | none | none | Draw the full screen again | `app-shell` |
| `app.help` | `/help` | none | Open the help | `commands` |
| `app.palette` | none | none | Open the command palette | `commands` |
| `app.status` | `/status` | none | Open the status view | `diagnostics` |
| `app.protocol_log` | `/log` | none | Open the protocol log | `diagnostics` |
| `config.reload` | `/reload` | none | Read the configuration file again | `configuration` |
| `theme.pick` | `/theme` | theme name | Open the theme picker, or set the theme | `themes` |
| `agent.login` | `/login` | none | Start the login | `authentication` |
| `agent.logout` | `/logout` | none | Log out of the agent | `authentication` |
| `agent.restart` | `/restart` | none | Start the agent process again | `agent-connection` |
| `session.new` | `/new` | none | Make a new session and show it | `sessions` |
| `session.list` | `/sessions` | none | Open the session list | `sessions` |
| `session.next` | none | none | Show the next live session | `sessions` |
| `session.previous` | none | none | Show the live session before | `sessions` |
| `session.next_waiting` | none | none | Show the next live session that waits for the user | `sessions` |
| `session.close` | `/close` | none | Close the visible session | `sessions` |
| `session.fork` | `/fork` | none | Fork the visible session | `sessions` |
| `providers.view` | `/providers` | none | Open the provider sheet | `providers` |
| `session.rename` | `/rename` | title | Set the title of the visible session | `sessions` |
| `session.config` | `/config` | none | Open the list of config options | `session-config` |
| `session.mode` | `/mode` | value name | Open the mode picker, or set the mode | `session-config` |
| `session.mode_cycle` | none | none | Select the next mode | `session-config` |
| `session.model` | `/model` | value name | Open the model picker, or set the model | `session-config` |
| `session.thought_level` | `/thinking` | value name | Open the thought level picker, or set the level | `session-config` |
| `session.thought_raise` | none | none | Select the next higher thought level | `session-config` |
| `session.thought_lower` | none | none | Select the next lower thought level | `session-config` |
| `prompt.submit` | none | none | Send the draft, or put it in the queue | `prompt-turn` |
| `prompt.send_now` | none | none | Send the draft into a busy session | `prompt-turn` |
| `prompt.newline` | none | none | Put a line break in the draft | `composer` |
| `prompt.editor` | `/editor` | none | Edit the draft in the external editor | `composer` |
| `prompt.stash` | none | none | Put the draft away, or bring it back | `composer` |
| `prompt.history_search` | none | none | Search the prompt history | `composer` |
| `prompt.paste_image` | none | none | Attach the image of the clipboard | `prompt-attachments` |
| `prompt.accept_suggestion` | none | none | Put the suggested prompt in the draft | `composer` |
| `prompt.expand_paste` | none | none | Turn a paste chip into its text | `composer` |
| `queue.open` | `/queue` | none | Open the queue | `prompt-turn` |
| `queue.pull_last` | none | none | Move the last queued prompt to the draft | `prompt-turn` |
| `transcript.view` | `/transcript` | none | Open the transcript viewer | `transcript` |
| `transcript.find` | `/find` | search text | Open the viewer with a search | `transcript` |
| `transcript.detail_toggle` | none | none | Change between compact and full detail | `transcript` |
| `transcript.thoughts_toggle` | none | none | Show or fold the thoughts | `transcript` |
| `transcript.scroll_up` | none | none | Scroll the transcript up by half a page | `transcript` |
| `transcript.scroll_down` | none | none | Scroll the transcript down by half a page | `transcript` |
| `transcript.top` | none | none | Scroll to the start | `transcript` |
| `transcript.bottom` | none | none | Scroll to the end and follow | `transcript` |
| `transcript.copy_last` | `/copy` | none | Copy the last agent message as Markdown | `transcript` |
| `transcript.export` | `/export` | file path | Write the transcript to a Markdown file | `transcript` |
| `plan.toggle` | none | none | Show more or fewer plan rows in the live area | `plans` |
| `plan.view` | `/plan` | none | Open the plan view | `plans` |
| `diff.review` | `/diff` | none | Open the diff review | `diff-review` |
| `subagent.view` | `/subagents` | none | Open the list of the subagents of the visible session | `subagents` |

#### Scenario: Slash name runs the action
- **WHEN** the draft is `/sess`, the slash list selects `/sessions` and the user presses `Enter`
- **THEN** the session list opens
- **AND** no prompt goes to the agent

#### Scenario: Argument of a client command
- **WHEN** the agent can rename sessions and the user sends the draft `/rename Port race`
- **THEN** `lott` sends `session/set_title` with the title `Port race`

### Requirement: Command palette
The action `app.palette` SHALL open a sheet above the composer that lists each action of the client command table, in the groups of the group table.
Each row SHALL show three columns: the description as inline Markdown, the slash name, and the key of the action by the key rule of `status-line`. The palette MUST NOT show the action ID. `Enter` SHALL close it and run the selected action. `Esc` SHALL close it.
The palette MUST NOT change the draft.

#### Scenario: Run an action from the palette
- **WHEN** the user opens the palette, selects `session.new` and presses `Enter`
- **THEN** `lott` runs `session.new`
- **AND** the palette is closed

#### Scenario: Palette keeps the draft
- **WHEN** the draft is `fix the test` and the user opens and closes the palette
- **THEN** the draft is `fix the test`

#### Scenario: Row of the palette
- **WHEN** the configuration changes no key and the palette shows the row of `session.new`
- **THEN** the row shows `Make a new session and show it`, `/new` and `Ctrl+N`
- **AND** the row does not show `session.new`

#### Scenario: Markdown in a description
- **WHEN** the palette shows the row of `app.quit`
- **THEN** the row shows `Quit lott`, with `lott` in the style of inline code, and no backtick

### Requirement: Palette filter
Text that the user types in the palette SHALL filter the rows.
The filter SHALL match each word of the text in the description, in the slash name or in the action ID, with no difference between upper and lower case.
A row of an action that is not available SHALL show the reason in place of its key, and `Enter` on it SHALL run nothing.
A group with no row that matches SHALL show no heading.

#### Scenario: Filter by words
- **WHEN** the user opens the palette and types `new s`
- **THEN** the palette shows the row of `session.new`
- **AND** the palette does not show the row of `app.quit`

#### Scenario: Row that is not available
- **WHEN** the agent cannot fork sessions and the user presses `Enter` on the row of `session.fork`
- **THEN** the palette stays open
- **AND** the row shows `The agent cannot fork a session`

#### Scenario: Filter by the action ID
- **WHEN** the user opens the palette and types `session.list`
- **THEN** the palette shows the row of `session.list` under the heading `Sessions`

### Requirement: Slash list
When the first character of the draft is `/` and the draft has no space and no line break, a popup SHALL list the slash commands.
The list SHALL hold the agent commands and the skills of the visible session, and the client commands that have a slash name.
Each row SHALL show the name, the description and the source: the agent name, `skill` for a skill, or `lott`.
A skill SHALL act as an agent command in the list and when the user sends it.

#### Scenario: Slash at the start of the draft
- **WHEN** the agent `Fake Agent` offers the command `web` and the draft is `/`
- **THEN** the popup shows `/web` with the source `Fake Agent`
- **AND** the popup shows `/new` with the source `lott`

#### Scenario: No slash list in the middle of a draft
- **WHEN** the draft is `see /tmp`
- **THEN** no slash popup shows

#### Scenario: Skill in the slash list
- **WHEN** a v2 agent offers the skill `review` with the description `Review` and the draft is `/`
- **THEN** the popup shows `/review`, `Review` and the source `skill`

#### Scenario: Enter on a skill
- **WHEN** a v2 agent offers the skill `review`, the draft is `/rev`, the slash list selects `/review` and the user presses `Enter`
- **THEN** `lott` sends `session/prompt` with one text block `/review`

### Requirement: Slash list filter
The text after `/` SHALL filter the rows of the slash list.
Rows whose name starts with the text SHALL come first, in the order of the agent and then of the client command table.
Rows whose name contains the text at a later position SHALL come after them.

#### Scenario: Filter by the start of the name
- **WHEN** the agent offers `compact` and `web`, and the draft is `/co`
- **THEN** the popup shows `/compact`, `/config` and `/copy`
- **AND** the popup does not show `/web`

### Requirement: Slash list selection
`Tab` on a row of the slash list SHALL replace the draft with `/`, the name and one space, and SHALL close the popup.
`Enter` on a row SHALL run `popup.submit`: it SHALL replace the draft with `/` and the name, close the popup and run `prompt.submit` at once.
`Esc` SHALL close the popup and keep the draft.
When the draft is a slash name of a command with an input hint, and has no argument, the hint SHALL show after the draft as dim text.

#### Scenario: Complete a name
- **WHEN** the draft is `/we`, the popup selects `/web` and the user presses `Tab`
- **THEN** the draft is `/web ` with one space at the end
- **AND** the popup is closed

#### Scenario: Enter on an agent command
- **WHEN** the agent offers `web`, the draft is `/we`, the slash list selects `/web` and the user presses `Enter`
- **THEN** `lott` sends `session/prompt` with one text block `/web`
- **AND** the draft is empty

#### Scenario: Input hint
- **WHEN** the agent offers the command `web` with the hint `query to search for` and the draft is `/web `
- **THEN** the composer shows `query to search for` as dim text after the draft

### Requirement: Agent command as a prompt
When the user sends a draft that starts with `/` and the name of an agent command, `lott` SHALL send the draft as a prompt with no change to its text.
Attachments of the draft SHALL go with it as content blocks.

#### Scenario: Send an agent command
- **WHEN** the agent offers `web` and the user sends the draft `/web agent client protocol`
- **THEN** `lott` sends `session/prompt` with one text block `/web agent client protocol`

### Requirement: Same name for an agent command and a client command
When an agent command has the slash name of a client command, the agent command SHALL keep the name.
The client command SHALL then have the slash name `/lott:<name>` in the slash list.
The palette SHALL list the client command in each case.

#### Scenario: Agent offers `model`
- **WHEN** the agent offers the command `model` and the user sends the draft `/model`
- **THEN** `lott` sends `session/prompt` with the text `/model`
- **AND** the slash list for the draft `/lott:m` shows `/lott:model`

### Requirement: Unknown slash text
When the user sends a draft that starts with `/` and the name is not an agent command and not a client command, `lott` SHALL send the draft as a prompt.

#### Scenario: Command that nobody advertised
- **WHEN** no command has the name `review` and the user sends the draft `/review`
- **THEN** `lott` sends `session/prompt` with the text `/review`

### Requirement: Agent command list
Each list of commands from the agent SHALL replace the full list of the session.
The slash list SHALL show the new list at once.
`lott` MUST NOT offer the commands of a child session.

#### Scenario: New list replaces the old list
- **WHEN** the agent sends the commands `a` and `b`, and then sends only `b`
- **THEN** the slash list does not show `/a`

#### Scenario: Commands of a child session
- **WHEN** a child session sends the command `child_only`
- **THEN** the slash list of the parent session does not show `/child_only`

### Requirement: Help
The action `app.help` SHALL open a sheet above the composer with the title `Keys`. It SHALL show the keys of the context that had the keys, and then the keys of the `global` context, in the groups of the group table.
The character `?` in an empty draft SHALL run `app.help`, and MUST NOT go into the draft.
Each row SHALL show the keys in effect, in one column, and the description of one action. An action with no key SHALL NOT have a row. `Esc` SHALL close the help.

#### Scenario: Question mark in an empty draft
- **WHEN** the draft is empty and the user types `?`
- **THEN** the help opens
- **AND** the draft is empty

#### Scenario: Question mark in a draft with text
- **WHEN** the draft is `why` and the user types `?`
- **THEN** the draft is `why?`

#### Scenario: Two columns of groups
- **WHEN** the screen has 80 columns and the user opens the help from the composer
- **THEN** the help shows the groups in two columns, side by side
- **AND** the descriptions of the rows of one group start in the same column

#### Scenario: One column on a narrow screen
- **WHEN** the screen has 40 columns and the user opens the help
- **THEN** the help shows the groups in one column

### Requirement: Groups of the palette and the help
The palette and the help SHALL show their rows under the headings of the group table, in the order of the table.
The group of an action SHALL be the group of the area of its ID. In the help, the groups of the context that had the keys SHALL come first.
The help SHALL show the groups in two columns when the sheet is 80 columns wide or more, and in one column if not.

#### Scenario: Group table
- **WHEN** the palette or the help shows an action of an area of this table
- **THEN** the row of the action is under the heading of its row

| Heading | Areas |
| --- | --- |
| `Prompt` | `prompt`, `edit`, `queue`, `mention`, `popup` |
| `Transcript` | `transcript`, `view`, `plan`, `diff`, `review` |
| `Sessions` | `session`, `sessions`, `subagent` |
| `Dialogs and lists` | `list`, `confirm`, `permission`, `form` |
| `App` | `app`, `config`, `theme`, `agent`, `providers` |
