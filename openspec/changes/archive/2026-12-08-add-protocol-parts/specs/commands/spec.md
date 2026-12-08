## MODIFIED Requirements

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
