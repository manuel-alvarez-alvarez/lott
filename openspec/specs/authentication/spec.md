# authentication Specification

## Purpose

The authentication capability logs the user in to the agent and out of it: the login view, the login request, the login command in the terminal, and the logout.

## Requirements

### Requirement: Auth methods of the agent
`lott` SHALL take the auth methods from the `initialize` result of the connection, in the order of the agent.
Each method SHALL have an ID, a name, an optional description and a kind: agent, terminal or legacy terminal.
A terminal method SHALL have arguments and environment entries. A legacy terminal method SHALL also have a command.
The capabilities `acp-v1` and `acp-v2` own how `lott` reads the methods.
The result of a new agent process SHALL replace the methods.

#### Scenario: Two methods
- **WHEN** the `initialize` result has the methods `api-key` with no `type` and `login` with `"type": "terminal"`
- **THEN** the login view has the rows of `api-key` and `login` in this order

### Requirement: Login need
An error response with the code `-32000` to a request of `lott` SHALL open the login view.
`lott` SHALL remember that request as the failed action.
A later `-32000` error can arrive while the login view is open or a login runs.
That error MUST NOT open a second view and MUST NOT replace the failed action.

#### Scenario: New session needs a login
- **WHEN** the agent answers `session/new` with the error code `-32000`
- **THEN** the login view opens
- **AND** the failed action is that `session/new` request

#### Scenario: Prompt needs a login
- **WHEN** the agent answers `session/prompt` in the session `s1` with the error code `-32000`
- **THEN** the login view opens
- **AND** the failed action is that prompt

#### Scenario: Second error while the view is open
- **WHEN** the login view is open for a failed `session/new` and the agent answers `session/list` with the error code `-32000`
- **THEN** one login view is open
- **AND** the failed action is the `session/new` request

### Requirement: Login action
The action `agent.login` SHALL open the login view with no failed action.
The action SHALL be available only after a successful handshake and while the agent process runs.
At each other time, its reason SHALL be `The agent is not connected`.

#### Scenario: Login from the slash name
- **WHEN** the agent is connected and the user sends the draft `/login`
- **THEN** the login view opens
- **AND** no prompt goes to the agent

#### Scenario: Agent that exited
- **WHEN** the screen shows `Agent exited` and the user runs `agent.login`
- **THEN** no login view opens
- **AND** the footer shows `The agent is not connected`

### Requirement: Login view
The login view SHALL be an overlay of the context `list` with the title `Log in to <agent name>`. It has no key guard.
It SHALL have one row for each auth method. The first row SHALL be selected.
Each row SHALL show the name of the method, and below it the description as Markdown text.
A description SHALL use at most 3 lines, and `lott` SHALL cut a longer one with `…` (ASCII `...`). The reason for 3 is that several methods fit on one screen.
`list.accept` SHALL select the method of the row.

#### Scenario: View with two methods
- **WHEN** the agent `Fake Agent` has the methods `API key` with the description `Use a key` and `Log in` with no description
- **THEN** the view shows `Log in to Fake Agent`, the row `API key` with `Use a key`, and the row `Log in`

#### Scenario: Long description
- **WHEN** a method has a description of 10 lines
- **THEN** its row shows 3 lines of the description, and the third line ends with `…`

### Requirement: One method
With exactly one auth method, the login view SHALL still open and show that method.
`lott` MUST NOT select a method by itself.

#### Scenario: Agent with one terminal method
- **WHEN** the agent has only the terminal method `Log in` and answers `session/new` with the error code `-32000`
- **THEN** the login view shows the row `Log in`
- **AND** `lott` starts no program

### Requirement: No login method
With no auth method, the login view SHALL show `The agent gave no login method`.
It SHALL also show the last 10 lines of the agent error output.
It SHALL also show `Log in with <program> outside lott, then run /restart`, with the file name of the agent program.
`list.accept` SHALL have no effect in this state.

#### Scenario: Agent without methods
- **WHEN** the program `/opt/bin/fake-agent` has no auth method, wrote `run fake-agent login` to standard error, and answers `session/new` with `-32000`
- **THEN** the view shows `The agent gave no login method` and `run fake-agent login`
- **AND** the view shows `Log in with fake-agent outside lott, then run /restart`

### Requirement: Close of the login view
`list.cancel` SHALL close the login view. The failed action SHALL stay failed, and `lott` MUST NOT run it again.
`lott` SHALL then show `Login needed · /login` as a note in the visible session.
With no visible session, the start view SHALL show that text.
The text SHALL have the slash name of `agent.login` that is in effect.
With no failed action, `lott` SHALL show no such text.

#### Scenario: Close after a failed new session
- **WHEN** the login view is open for a failed `session/new` and the user presses `Esc`
- **THEN** the login view is closed
- **AND** the start view shows `Login needed · /login`
- **AND** `lott` sends no `session/new` request

#### Scenario: Close after a failed prompt
- **WHEN** the login view is open for a failed prompt in the visible session and the user presses `Esc`
- **THEN** the session shows the note `Login needed · /login`

#### Scenario: Agent command with the same name
- **WHEN** the agent offers the command `login` and the user closes the login view of a failed prompt
- **THEN** the session shows the note `Login needed · /lott:login`

### Requirement: Login with an agent method
When the user selects an agent method, `lott` SHALL send the login request with the method ID in `methodId`.
The login request is `authenticate` in ACP version 1.
Until the response arrives, the view SHALL show `Waiting for <name>` with the name of the method, and no method row.
`lott` MUST NOT send a login request for a terminal method or a legacy terminal method.

#### Scenario: User selects an agent method
- **WHEN** the user selects the agent method `API key` with the ID `api-key`
- **THEN** `lott` sends `authenticate` with `{"methodId":"api-key"}`
- **AND** the view shows `Waiting for API key`

### Requirement: Cancel of a login request
While the view shows `Waiting for <name>`, `list.cancel` SHALL send `$/cancel_request` for the login request.
The view SHALL then show the method rows again.
An error response with the code `-32800` to that request MUST NOT show as an error.
A success response that arrives after the cancel SHALL count as a successful login.

#### Scenario: User cancels the wait
- **WHEN** the `authenticate` request with the `id` 3 is pending and the user presses `Esc`
- **THEN** `lott` sends `$/cancel_request` with `"requestId": 3`
- **AND** the view shows the method rows

#### Scenario: Agent confirms the cancel
- **WHEN** the agent then answers the `id` 3 with the error code `-32800`
- **THEN** the view shows no error line

### Requirement: Result of a login request
A success response to the login request SHALL close the login view. The footer message SHALL be `Logged in`.
`lott` SHALL then run the failed action again, as the requirement `Failed action after a login` says.
An error response SHALL keep the view open with the method rows and the line `Error <code>: <message>`. The capability `acp-v1` owns that text.

#### Scenario: Login succeeds
- **WHEN** the failed action is a `session/new` request and the agent answers `authenticate` with `{}`
- **THEN** the login view is closed
- **AND** `lott` sends `session/new` one more time

#### Scenario: Login fails
- **WHEN** the agent answers `authenticate` with the error code `-32603` and the message `bad key`
- **THEN** the view stays open and shows `Error -32603: bad key`
- **AND** `lott` does not run the failed action

### Requirement: Failed action after a login
After a successful login, `lott` SHALL send the request of the failed action again, exactly one time.
For a failed prompt, `lott` SHALL send the same content blocks. The timeline SHALL keep the one user message of that prompt.
With no failed action, `lott` SHALL send no request.
After the run, `lott` SHALL have no failed action.

#### Scenario: Prompt runs again
- **WHEN** the prompt `fix the test` failed with `-32000` and the login succeeds
- **THEN** `lott` sends `session/prompt` with one text block `fix the test`
- **AND** the timeline has one user message `fix the test`

#### Scenario: Login from the action
- **WHEN** the user opened the login view with `agent.login` and the login succeeds
- **THEN** `lott` sends no request other than the login request
- **AND** the footer shows `Logged in`

### Requirement: Second login need for the same action
When the action that runs again after a login gets the error `-32000`, `lott` MUST NOT open the login view.
`lott` SHALL write the note `The agent still needs a login`. With no visible session, the start view SHALL show that text.
The next `-32000` error on an action that the user starts SHALL open the login view again.

#### Scenario: Agent refuses again
- **WHEN** the login succeeds, `lott` sends the failed prompt again and the agent answers with `-32000` again
- **THEN** no login view opens
- **AND** the session shows the note `The agent still needs a login`

#### Scenario: New action of the user
- **WHEN** the user then sends a new prompt and the agent answers with `-32000`
- **THEN** the login view opens

### Requirement: Confirmation of a login command
When the user selects a terminal method or a legacy terminal method, `lott` SHALL open a confirmation band of the context `confirm`, and MUST NOT run a command first.
The band SHALL have the title `Run this command to log in?`, the command line and one row for each environment entry of the method.
`confirm.yes` SHALL run the command. `confirm.no` SHALL go back to the login view with no run. The footer shows their hints `run` and `back`.
The dialog SHALL have the key guard of `keymap`.

#### Scenario: Dialog before the run
- **WHEN** the user selects the terminal method `Log in` with the argument `--login`
- **THEN** the dialog shows `Run this command to log in?` and the command line
- **AND** `lott` starts no program

#### Scenario: Go back
- **WHEN** the dialog is open and the user presses `Esc`
- **THEN** the login view shows the method rows
- **AND** `lott` starts no program

#### Scenario: Two fast Enter keys
- **WHEN** the user selects a terminal method with `Enter` and presses `Enter` again after 100 ms
- **THEN** `lott` starts no program

#### Scenario: Title row and hints
- **WHEN** the configuration changes no key and the dialog is open
- **THEN** the title row of the band shows `Run this command to log in?`
- **AND** the footer shows `Enter run  Esc back`

### Requirement: Command line of a login command
For a terminal method, the command line SHALL be the agent program, the agent arguments and then the method arguments.
For a legacy terminal method, it SHALL be the command of the method and then the method arguments.
The dialog SHALL show the full command line with line wraps, and MUST NOT cut it.
An argument with a character other than a letter, a digit and `-_./=:,@%+` SHALL show between single quotes.
An empty argument SHALL show as `''`. A single quote SHALL show as `'\''`.

#### Scenario: Standard method
- **WHEN** the user runs `lott -- claude-agent-acp --fast` and selects a terminal method with the arguments `--cli`, `auth` and `login`
- **THEN** the dialog shows `claude-agent-acp --fast --cli auth login`

#### Scenario: Legacy method
- **WHEN** the user selects a legacy terminal method with the command `opencode` and the arguments `auth` and `login`
- **THEN** the dialog shows `opencode auth login`

#### Scenario: Argument with a space
- **WHEN** a terminal method has the arguments `--profile` and `my work`
- **THEN** the command line ends with `--profile 'my work'`

#### Scenario: Long command on a narrow screen
- **WHEN** the screen has 40 columns and the command line has 120 characters
- **THEN** the dialog shows all 120 characters on more than one row

### Requirement: Environment entries of a login command
Each entry row SHALL show a check mark, the name of the entry and the hidden value: `[x] <NAME>=•••` (ASCII `[x] <NAME>=***`).
An entry that is off SHALL show `[ ]`. The dialog MUST NOT show a value.
`list.up` and `list.down` SHALL select an entry. `Space` SHALL turn the selected entry on or off.
An entry that is not risky SHALL be on when the dialog opens.
Only the entries that are on SHALL go to the command.

#### Scenario: Entry that is on
- **WHEN** a terminal method has the entry `NO_BROWSER` with the value `1`
- **THEN** the dialog shows `[x] NO_BROWSER=•••`
- **AND** the dialog does not show the value `1` for that entry

#### Scenario: User turns an entry off
- **WHEN** the user selects the row of `NO_BROWSER`, presses `Space` and then runs the command
- **THEN** the row showed `[ ] NO_BROWSER=•••`
- **AND** the child process has no variable `NO_BROWSER` from the method

#### Scenario: Method without entries
- **WHEN** a terminal method has no environment entry
- **THEN** the dialog shows no entry row

### Requirement: Risky environment entries
An entry SHALL be risky when its name is in the scenario `Risky set`, or starts with `LD_` or `DYLD_`.
A risky entry SHALL be off when the dialog opens. Its row SHALL also show `⚠` (ASCII `!`) and the word `risky`.
The user SHALL turn each risky entry on with `confirm.toggle` (`Space`).
The reason is that these entries change how a program loads, or where its network traffic goes.

#### Scenario: Risky set
- **WHEN** a terminal method has an entry with a name of this table
- **THEN** the entry is risky as its row says

| Name | Risky |
| --- | --- |
| `PATH` | yes |
| `LD_PRELOAD` | yes |
| `DYLD_INSERT_LIBRARIES` | yes |
| `NODE_OPTIONS` | yes |
| `PYTHONPATH` | yes |
| `PYTHONSTARTUP` | yes |
| `BASH_ENV` | yes |
| `ENV` | yes |
| `HTTP_PROXY`, `HTTPS_PROXY`, `ALL_PROXY` | yes |
| `http_proxy`, `https_proxy`, `all_proxy` | yes |
| `SSL_CERT_FILE`, `SSL_CERT_DIR` | yes |
| `NODE_EXTRA_CA_CERTS` | yes |
| `NO_BROWSER` | no |
| `MY_PATH` | no |

#### Scenario: Risky entry stays off
- **WHEN** a terminal method has the entries `NO_BROWSER` and `LD_PRELOAD`, and the user presses `Enter` after the key guard
- **THEN** the dialog showed `[ ] LD_PRELOAD=••• ⚠ risky`
- **AND** the child process has `NO_BROWSER` and no `LD_PRELOAD` from the method

#### Scenario: User turns a risky entry on
- **WHEN** the user selects the row of `HTTPS_PROXY`, presses `Space` and then runs the command
- **THEN** the child process has `HTTPS_PROXY` with the value of the method

### Requirement: Live sessions in the confirmation
A successful login command makes `lott` start the agent again, and this ends the live sessions.
When live sessions exist, the confirmation dialog SHALL show `This ends N live sessions`, with the number of live sessions.
For one live session, the text SHALL be `This ends 1 live session`.
With no live session, the dialog SHALL show no such line.

#### Scenario: Three live sessions
- **WHEN** three sessions are live and the user selects a terminal method
- **THEN** the dialog shows `This ends 3 live sessions`

#### Scenario: No live session
- **WHEN** the first `session/new` failed with `-32000` and the user selects a terminal method
- **THEN** the dialog shows no line that starts with `This ends`

### Requirement: Start of a login command
To run the command, `lott` SHALL first restore the terminal as for an exit: the primary screen, a visible cursor and the input mode from before the start.
Then `lott` SHALL print the line `Running: <command line>`.
Then `lott` SHALL start the program of the command line as a child process, with no shell.
Each argument SHALL go to the program with no change.

#### Scenario: Run of a standard method
- **WHEN** the agent command is `fake-agent --acp` and the user confirms a terminal method with the argument `--login`
- **THEN** the terminal has the primary screen and shows `Running: fake-agent --acp --login`
- **AND** a new `fake-agent` process gets the arguments `--acp` and `--login`

#### Scenario: Argument with shell characters
- **WHEN** a terminal method has the argument `$(id)`
- **THEN** the child process gets the argument `$(id)` with no change

### Requirement: Environment and streams of a login command
The child process SHALL get the environment of the agent process and the method entries that are on.
An entry that is on SHALL replace a variable of the same name.
The child process SHALL have the terminal as standard input, standard output and standard error.
The child process SHALL have the working directory of the agent process.

#### Scenario: Entry replaces a variable
- **WHEN** the agent process has `NO_BROWSER=0` and the method has the entry `NO_BROWSER` with the value `1`, which is on
- **THEN** the child process has `NO_BROWSER=1`

#### Scenario: Child reads from the terminal
- **WHEN** the child process asks for a code and the user types `1234` and `Enter`
- **THEN** the child process reads `1234` from its standard input

### Requirement: Signals and keys during a login command
While the child process runs, `lott` SHALL ignore `SIGINT`. The child process gets `Ctrl+C` from the terminal.
While the child process runs, `lott` SHALL read no key.
On `SIGTERM` or `SIGHUP`, `lott` SHALL send the same signal to the child process.
Then `lott` SHALL exit as the capability `app-shell` defines.

#### Scenario: User presses Ctrl+C
- **WHEN** the child process runs and the user presses `Ctrl+C`
- **THEN** `lott` continues to run
- **AND** the child process gets `SIGINT`

### Requirement: Agent during a login command
While the child process runs, the agent process of the connection SHALL continue to run.
`lott` SHALL continue to read and apply the messages of the agent.
`lott` SHALL answer the requests that need no user.
`lott` MUST NOT write to the terminal while the child process runs.

#### Scenario: Update during the login command
- **WHEN** the child process runs and the agent sends `session_info_update` with the title `New title`
- **THEN** the terminal shows no output of `lott`
- **AND** the session has the title `New title` after `lott` takes the screen again

### Requirement: End of a login command
After the exit status 0, `lott` SHALL take the full screen again at once.
After each other end, `lott` SHALL print `Login failed: <cause>` and `Press Enter to return to lott`, and SHALL wait for `Enter`.
Then `lott` SHALL take the full screen again and SHALL show the login view with the line `Login failed: <cause>`.
After a failed command, the agent process and the live sessions SHALL stay as they were.

#### Scenario: Command fails
- **WHEN** the child process exits with the status 1 and the user presses `Enter`
- **THEN** the terminal showed `Login failed: status 1` and `Press Enter to return to lott`
- **AND** the login view shows `Login failed: status 1`
- **AND** `lott` starts no new agent process, and the live sessions stay live

### Requirement: Cause of a failed login command
The `<cause>` of a failed login command SHALL be `status <N>` for an exit status other than 0.
It SHALL be `signal <N>`, with the signal number, when a signal ends the child process.
It SHALL be the system error when the program cannot start.

#### Scenario: Command killed by a signal
- **WHEN** the signal `SIGINT` ends the child process
- **THEN** the terminal shows `Login failed: signal 2`

#### Scenario: Program that does not exist
- **WHEN** a legacy terminal method has the command `no-such-program` and the user confirms it
- **THEN** the terminal shows `Login failed:` and the system error
- **AND** the agent process of the connection continues to run

### Requirement: New agent process after a login command
After a login command with the exit status 0, `lott` SHALL stop the agent process. The shutdown steps of `agent-connection` apply.
Then `lott` SHALL start a new agent process with the same command and environment, and do the handshake.
The handshake SHALL ask for the protocol version that the connection had.
The screen SHALL show `Connecting` until the handshake ends. The login view SHALL be closed.
When the new process fails, `lott` MUST NOT start a third process.

#### Scenario: Login command succeeds
- **WHEN** the child process exits with the status 0
- **THEN** the first agent process stops
- **AND** a second agent process with the same command gets an `initialize` request
- **AND** `lott` sends no `authenticate` request

#### Scenario: New process fails the handshake
- **WHEN** the second agent process answers `initialize` with the error code `-32603`
- **THEN** the screen shows `Handshake failed`
- **AND** `lott` starts no third agent process

### Requirement: Sessions after a login command
The new agent process SHALL end each live session of the process before.
After the handshake, `lott` SHALL open the session that was visible again.
The capability `sessions` defines how, in its rule for a restart of the agent.
Then `lott` SHALL run the failed action again one time, in that session when the action is a prompt.
A failed action for a different live session of the process before MUST NOT run.

#### Scenario: Failed new session
- **WHEN** the failed action is the first `session/new` request and the login command succeeds
- **THEN** `lott` sends `session/new` to the new agent process after the handshake

#### Scenario: Failed prompt in the visible session
- **WHEN** the prompt `fix the test` of the visible session failed with `-32000` and the login command succeeds
- **THEN** `lott` opens that session again in the new agent process
- **AND** `lott` then sends `session/prompt` with the text `fix the test` for that session

### Requirement: Keys and prompts during a login
While the login view or the confirmation dialog is open, the composer SHALL take no key. The draft SHALL stay.
A login is in progress while the login view is open, a login request is pending or a command runs.
`lott` MUST NOT send a queued prompt while a login is in progress. The queue SHALL stay as it is.

#### Scenario: Typing in the login view
- **WHEN** the draft is `fix` and the login view is open and the user types `api`
- **THEN** the draft is `fix`
- **AND** the login view shows only the methods that contain `api`

#### Scenario: Queue during a login
- **WHEN** the queue of the session has two prompts and the login view is open
- **THEN** `lott` sends no `session/prompt` request
- **AND** the queue has two prompts

### Requirement: Question during a login
A question of the agent that arrives while a login request is pending SHALL show above the login view. The capability `elicitation` owns the question.
After the answer, the view SHALL show `Waiting for <name>` again when the login request is still pending.
`lott` MUST NOT open a URL of such a question by itself.

#### Scenario: Device login with a URL
- **WHEN** the `authenticate` request is pending and the agent sends `elicitation/create` with `"mode": "url"` and a `requestId`
- **THEN** the question shows above the login view
- **AND** `lott` starts no program

### Requirement: Logout action
The action `agent.logout` SHALL be available only when the agent can log out.
Without that ability, the reason SHALL be `The agent cannot log out`, and `lott` MUST NOT send a logout request.

#### Scenario: Agent without logout
- **WHEN** the agent cannot log out and the user sends the draft `/logout`
- **THEN** the footer shows `The agent cannot log out`
- **AND** `lott` sends no `logout` request

### Requirement: Logout
`agent.logout` SHALL open a confirmation of the context `confirm` with the text `Log out of <agent name>?`.
`confirm.yes` SHALL confirm. `confirm.no` SHALL close it with no request.
Then `lott` SHALL send the logout request. In ACP version 1, it is `logout` with the `params` `{}`.
After a success response, the footer message SHALL be `Logged out`. After an error response, it SHALL be the error text.
`lott` MUST NOT close or change a live session because of a logout.

#### Scenario: User logs out
- **WHEN** the agent `Fake Agent` can log out, the user runs `agent.logout` and confirms `Log out of Fake Agent?`
- **THEN** `lott` sends `logout` with `{}`
- **AND** the footer shows `Logged out` after the success response

#### Scenario: User does not confirm
- **WHEN** the dialog shows `Log out of Fake Agent?` and the user presses `Esc`
- **THEN** `lott` sends no `logout` request

#### Scenario: Sessions after a logout
- **WHEN** two sessions are live and the logout succeeds
- **THEN** two sessions are live
- **AND** a later prompt that the agent answers with `-32000` opens the login view

#### Scenario: Logout fails
- **WHEN** the agent answers `logout` with the error code `-32603` and the message `busy`
- **THEN** the footer shows `Error -32603: busy`
