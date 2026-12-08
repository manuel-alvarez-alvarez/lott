# sessions Specification

## Purpose

The sessions capability holds many sessions in one agent. It makes, lists, opens, shows, closes, deletes, forks and renames them, and it keeps the local session index.

## Requirements

### Requirement: First session
After a successful handshake, `lott` SHALL send `session/new` when it has no session to open.
The requirement `Agent without sessions` of `acp-v2` is an exception.
`lott` has a session to open with `--continue`, with `--resume`, and after a restart of the agent.
The `cwd` of each `session/new` SHALL be the directory where `lott` started.
When the response arrives, the session SHALL be ready and SHALL have the `sessionId` of the response.

#### Scenario: Session in the directory of the run
- **WHEN** the user runs `lott -- fake-agent` in the directory `/work/app` and the handshake succeeds
- **THEN** `lott` sends `session/new` with the `cwd` `/work/app`

#### Scenario: Session is ready
- **WHEN** the agent answers `session/new` with the `sessionId` `s1`
- **THEN** the visible session has the ID `s1`
- **AND** the screen does not show `Starting session`

### Requirement: Session setup states
A session SHALL exist in `lott` from the time `lott` sends its setup request.
Until the response to `session/new` or `session/fork`, it is a starting session.
Until the response to `session/load` or `session/resume`, it is a loading session.
A starting or loading session SHALL be a live session with a draft and a queue. It SHALL be the visible session at once.
Until a starting session is ready, the transcript region SHALL show the start view of `app-shell` with `Starting session`.

#### Scenario: Agent has not answered
- **WHEN** the agent `Fake Agent` completed the handshake, `lott` sent `session/new`, and the agent has not answered
- **THEN** the transcript region shows `Connected`, `Fake Agent` and `Starting session`

#### Scenario: Draft typed while the session starts
- **WHEN** the `session/new` request is pending, the user types `hello`, and the agent then answers with the `sessionId` `s1`
- **THEN** the draft of the session `s1` is `hello`

### Requirement: Draft before the first session
While no session is live, the composer SHALL keep one draft.
When a session becomes visible and no other session is live, that draft SHALL become the draft of that session.

#### Scenario: Text typed during the handshake
- **WHEN** the user types `fix the test` while the screen shows `Connecting`, and the first session then starts
- **THEN** the draft of the first session is `fix the test`

### Requirement: Session start failure
When the agent answers `session/new` or `session/fork` with an error, the starting session SHALL leave the live set.
With no other live session, the start view SHALL show `Session failed` and the error text.
With a different live session, the session that was visible before SHALL show again. The footer message SHALL then be `Session failed: ` and the error text.
For the error `-32000`, `lott` SHALL NOT show `Session failed`. The capability `authentication` handles that error.

#### Scenario: First session fails
- **WHEN** the agent answers the first `session/new` with the error code -32603 and the message `boom`
- **THEN** the start view shows `Session failed` and `Error -32603: boom`
- **AND** no session is live

#### Scenario: Second session fails
- **WHEN** the session `s1` is visible, the user runs `session.new`, and the agent answers with the error code -32603 and the message `boom`
- **THEN** the visible session is `s1`
- **AND** the footer shows `Session failed: Error -32603: boom`

#### Scenario: Agent needs a login
- **WHEN** the agent answers the first `session/new` with the error code -32000
- **THEN** the screen does not show `Session failed`
- **AND** the login view of the capability `authentication` opens

### Requirement: Draft and queue after a setup failure
When a setup request fails, the queued prompts of that session SHALL be lost. They stay in the prompt history of the capability `composer`.
With no other live session, the draft of that session SHALL stay in the composer.
With a different live session, the draft of that session SHALL be lost.

#### Scenario: Draft stays after the first failure
- **WHEN** the first `session/new` is pending, the draft is `hello`, and the agent answers with an error
- **THEN** the draft is `hello`

#### Scenario: New try after a failure
- **WHEN** the start view shows `Session failed`, the draft is `hello`, the user presses `Ctrl+N`, and the agent answers with the `sessionId` `s2`
- **THEN** the visible session is `s2`
- **AND** the draft of `s2` is `hello`

### Requirement: Additional directories
The paths of `--add-dir` are the additional directories of the run, in the order of the command line.
When the agent can take more directories, each setup request SHALL have them as `additionalDirectories`.
When the agent cannot, `lott` SHALL NOT send the field.
`lott` SHALL then write one warning note in the first session of the run: `The agent does not take more directories`.

#### Scenario: Agent takes more directories
- **WHEN** the agent can take more directories and the user runs `lott --add-dir /work/lib -- fake-agent` in `/work/app`
- **THEN** `session/new` has `additionalDirectories` with the one entry `/work/lib`

#### Scenario: Agent takes no more directories
- **WHEN** the agent cannot take more directories and the user runs `lott --add-dir /work/lib -- fake-agent`
- **THEN** `session/new` has no key `additionalDirectories`
- **AND** the timeline of the first session has the note `The agent does not take more directories`

#### Scenario: Stored session gets the same directories
- **WHEN** the agent has the capability, the run has `--add-dir /work/lib`, and the user opens a stored session
- **THEN** `session/load` has `additionalDirectories` with the one entry `/work/lib`

### Requirement: Live session limit
`lott` SHALL hold at most `sessions.max_live` live sessions. A child session SHALL NOT count.
At the limit, `session.new`, `session.fork` and the open of a stored session SHALL send no request.
The footer message SHALL then be `Close a session first (<N> live sessions)`, where `<N>` is the limit.
For a limit of 1, the text in the brackets SHALL be `1 live session`.

#### Scenario: New session at the limit
- **WHEN** `sessions.max_live` is 8, 8 sessions are live, and the user presses `Ctrl+N`
- **THEN** `lott` sends no `session/new`
- **AND** the footer shows `Close a session first (8 live sessions)`

#### Scenario: Open a stored session at the limit
- **WHEN** `sessions.max_live` is 1, one session is live, and the user presses `Enter` on a stored row of the session list
- **THEN** `lott` sends no `session/load`
- **AND** the footer shows `Close a session first (1 live session)`
- **AND** the session list stays open

### Requirement: New session action
The action `session.new` SHALL make a starting session and show it at once.
The draft of the session that was visible before SHALL stay with that session.
The new session SHALL have an empty draft, an empty queue and no title.
In the session list, the action SHALL also close the list.

#### Scenario: Second session
- **WHEN** the session `s1` is visible with the draft `later` and the user presses `Ctrl+N`
- **THEN** `lott` sends `session/new`
- **AND** the transcript region shows `Starting session`
- **AND** the draft is empty

#### Scenario: Draft of the old session stays
- **WHEN** the session `s1` has the draft `later`, the user makes the session `s2` and then runs `session.previous`
- **THEN** the visible session is `s1`
- **AND** the draft is `later`

### Requirement: State of each live session
Each live session SHALL keep its own timeline, draft, queue, scroll position and detail setting.
A change of the visible session SHALL change none of them.
`lott` SHALL apply each update to its session, also when that session is not visible.

#### Scenario: Update for a session that is not visible
- **WHEN** the session `s2` is visible and the agent sends an `agent_message_chunk` with the text `done` for the session `s1`
- **THEN** the transcript of `s2` does not show `done`
- **AND** after `session.previous`, the transcript of `s1` shows `done`

#### Scenario: Scroll position and detail stay
- **WHEN** the user scrolls the transcript of `s1` to the start, sets full detail, shows `s2` and then shows `s1` again
- **THEN** the transcript of `s1` is at the start
- **AND** the transcript of `s1` shows full detail

### Requirement: Session marks
Each live session SHALL have one mark: the first row of the session mark table whose condition is true.
The session list SHALL show the mark before the title of each live session.

#### Scenario: Session mark table
- **WHEN** a live session meets the condition of a row and of no row above it
- **THEN** the session list shows the symbol of that row for the session

| Mark | Symbol | ASCII | Condition |
| --- | --- | --- | --- |
| Needs the user | `!` | `!` | The activity is `requires action`, or a request of the session or of one of its child sessions waits for the user. |
| Working | `●` | `*` | The activity is `running` or `busy`, or the session is a starting or loading session. |
| State unknown | `?` | `?` | The activity is `unknown`. |
| Failed | `✗` | `x` | The session is disconnected, or its last turn ended with the stop reason `error`. |
| Unread | `•` | `+` | The unread flag of the session is set. |
| Idle | `○` | `o` | No row above applies. |

#### Scenario: Request wins over work
- **WHEN** the session `s1` has a pending `session/prompt` and a permission request of `s1` waits for the user
- **THEN** the session list shows `!` for `s1`

### Requirement: Unread flag
Each live session SHALL have an unread flag.
`lott` SHALL set the flag when a turn of the session ends while the session is not visible.
A note in a session that is not visible SHALL also set the flag.
`lott` SHALL clear the flag when the session becomes visible.
An update of a replay SHALL NOT set the flag.

#### Scenario: Turn ends in a session that is not visible
- **WHEN** the session `s2` is visible and the agent answers the `session/prompt` of `s1` with the stop reason `end_turn`
- **THEN** the session list shows `•` for `s1`

#### Scenario: User reads the session
- **WHEN** the session `s1` has the mark `•` and the user makes `s1` visible and then makes `s2` visible
- **THEN** the session list shows `○` for `s1`

### Requirement: Next and previous session
The action `session.next` SHALL show the next live session in the order of creation. After the last session it SHALL show the first.
The action `session.previous` SHALL go in the opposite direction.
The order of creation SHALL be the order in which the sessions joined the live set in this run.
With fewer than two live sessions, the two actions SHALL have no effect.

#### Scenario: Next wraps to the first session
- **WHEN** the sessions `s1`, `s2` and `s3` are live in this order, `s3` is visible, and the user presses `Alt+.`
- **THEN** the visible session is `s1`

#### Scenario: Previous wraps to the last session
- **WHEN** the sessions `s1`, `s2` and `s3` are live in this order, `s1` is visible, and the user presses `Alt+,`
- **THEN** the visible session is `s3`

#### Scenario: One live session
- **WHEN** only the session `s1` is live and the user presses `Alt+.`
- **THEN** the visible session is `s1`

### Requirement: Next session that waits
The action `session.next_waiting` SHALL show the next live session with the mark needs the user.
The search SHALL start after the visible session, in the order of creation. After the last session it SHALL continue from the first.
When no other live session has that mark, the footer message SHALL be `No session waits for you`.

#### Scenario: Jump to the session that waits
- **WHEN** the sessions `s1`, `s2` and `s3` are live, `s2` is visible, a permission request of `s1` waits, and the user presses `Alt+W`
- **THEN** the visible session is `s1`

#### Scenario: No session waits
- **WHEN** no other live session has the mark `!` and the user presses `Alt+W`
- **THEN** the visible session does not change
- **AND** the footer shows `No session waits for you`

### Requirement: Session list
The action `session.list` SHALL open an overlay with the context `sessions`.
The live sessions SHALL come first, in the order of creation.
The stored sessions SHALL follow, by the time of the last activity, newest first. Stored sessions with no time SHALL come last, in the order of the source.
A session that is live and also stored SHALL have one row, as a live session.
With no row, the list SHALL show `No sessions`.

#### Scenario: Order of the rows
- **WHEN** the sessions `s1` and `s2` are live, and `session/list` returns `s9` with `updatedAt` `2026-12-05T10:00:00Z`, `s8` with `2026-12-06T09:00:00Z`, and `s1`
- **THEN** the rows are `s1`, `s2`, `s8` and `s9`, in this order

#### Scenario: Empty list
- **WHEN** no session is live and `session/list` returns an empty list
- **THEN** the session list shows `No sessions`

### Requirement: Row of the session list
A row SHALL show the title and the relative time of the last activity at the right edge. A live row SHALL also show the session mark in column 1.
In the scope all directories, the row SHALL show the directory after the title, with `~` for the home directory.
The time SHALL be `now` under 1 minute, `<n>m` under 1 hour, `<n>h` under 24 hours, then `<n>d`, rounded down. `Second row of the session list` adds a row.

#### Scenario: Relative time table
- **WHEN** the last activity of a session has the age of a row of this table
- **THEN** the row of the session shows the text of that row

| Age | Text |
| --- | --- |
| 30 seconds | `now` |
| 2 minutes and 59 seconds | `2m` |
| 3 hours and 10 minutes | `3h` |
| 5 days and 2 hours | `5d` |
| 400 days | `400d` |

#### Scenario: Directory in the scope all directories
- **WHEN** the home directory is `/home/ana`, the scope is all directories, and a stored session has the `cwd` `/home/ana/src/lib`
- **THEN** the row of that session shows `~/src/lib`

#### Scenario: Stored session with no time
- **WHEN** `session/list` returns the session `s7` with no `updatedAt`
- **THEN** the row of `s7` shows its title and no time

#### Scenario: Columns of the rows
- **WHEN** the session list shows two live sessions with titles of 10 and 30 characters
- **THEN** the session marks of the two rows are in column 1
- **AND** the times of the two rows end in the same column

### Requirement: Long rows of the session list
When a row is wider than the list, `lott` SHALL first cut the directory at its start with `…`.
If the row is still too wide, `lott` SHALL cut the title at its end with `…`.
The mark and the time SHALL always show.

#### Scenario: Row on a screen of 40 columns
- **WHEN** the screen has 40 columns and a live session has a title of 60 characters and the age 2 minutes
- **THEN** the row shows the mark, the start of the title with `…` at its end, and `2m`

### Requirement: Stored sessions from the agent
When the agent can list sessions, `lott` SHALL send `session/list` with no `cursor` each time the session list opens.
The list SHALL open in the scope this directory. The request SHALL then have the directory of the run as `cwd`.
The action `sessions.scope` SHALL change the scope as `Cycle of the scopes` says.
In the scope all directories, the request SHALL have no `cwd`.
After a change of the scope, `lott` SHALL drop the stored rows and send `session/list` with no `cursor`.

#### Scenario: List of this directory
- **WHEN** the user runs `lott` in `/work/app` and presses `F2`
- **THEN** `lott` sends `session/list` with the `cwd` `/work/app` and no `cursor`

#### Scenario: Change to all directories
- **WHEN** the session list is open in the scope this directory and the user presses `Tab`
- **THEN** `lott` sends `session/list` with no `cwd` and no `cursor`
- **AND** the stored rows of the first scope do not show

#### Scenario: Change back
- **WHEN** the scope is all directories, the agent has no archive capability, and the user presses `Tab`
- **THEN** `lott` sends `session/list` with the `cwd` of the run

### Requirement: Header of the session list
The title rule of the session list SHALL show the header: the title `Sessions`, and the scope `this directory` or `all directories` as its fact.
In the scope `Archived`, the title SHALL be `Archived sessions` and the fact SHALL be `archived`.
When the stored rows come from the local index, the title SHALL be `Sessions known to lott` in place of `Sessions`.
`list.accept` on the rows `Loading` and `No sessions` SHALL have no effect.

#### Scenario: Header with an agent list
- **WHEN** the agent can list sessions and the user opens the session list
- **THEN** the title rule shows `Sessions` and `this directory`

#### Scenario: Enter on the loading row
- **WHEN** the last row shows `Loading`, the user selects it and presses `Enter`
- **THEN** `lott` sends no request
- **AND** the session list stays open

#### Scenario: Header with the local index
- **WHEN** the agent cannot list sessions and the user opens the session list and presses `Tab`
- **THEN** the title rule shows `Sessions known to lott` and `all directories`

### Requirement: Pages of the session list
When the selection is 5 rows or fewer from the last row, `lott` SHALL ask for the next page.
The request SHALL be `session/list` with the `nextCursor` of the last response as `cursor`.
The 5 rows give the request time before the selection gets to the end.
A response with no `nextCursor` SHALL end the list.
While a request is pending, the last row SHALL show `Loading`. `lott` SHALL NOT send a second `session/list` in that time.

#### Scenario: Next page
- **WHEN** the first response has 20 sessions and the `nextCursor` `c2`, and the user moves the selection to the row of the 15th stored session
- **THEN** `lott` sends `session/list` with the `cursor` `c2` and the same `cwd`
- **AND** the last row shows `Loading`

#### Scenario: End of the list
- **WHEN** a response has no `nextCursor` and the user selects the last row
- **THEN** `lott` sends no `session/list`
- **AND** no row shows `Loading`

#### Scenario: Short first page
- **WHEN** the first response has 3 sessions and the `nextCursor` `c2`
- **THEN** `lott` sends `session/list` with the `cursor` `c2` with no key of the user

### Requirement: Failure of the session list
When the agent answers `session/list` with an error, the last row SHALL show the error text. The rows that loaded before SHALL stay.
`list.accept` on that row SHALL send the same request again.
While the agent is not connected, `lott` SHALL send no `session/list`, and the last row SHALL show `The agent is not connected`.

#### Scenario: Error on the second page
- **WHEN** the first page has 20 rows and the agent answers the request with the `cursor` `c2` with the error code -32603 and the message `boom`
- **THEN** the 20 rows stay
- **AND** the last row shows `Error -32603: boom`

#### Scenario: Try again
- **WHEN** the last row shows an error for the request with the `cursor` `c2` and the user presses `Enter` on that row
- **THEN** `lott` sends `session/list` with the `cursor` `c2`

#### Scenario: Agent exited
- **WHEN** the agent process ended and the user opens the session list
- **THEN** `lott` sends no `session/list`
- **AND** the last row shows `The agent is not connected`

### Requirement: Filter of the session list
Text that the user types in the session list SHALL filter the loaded rows.
A row SHALL stay when its title or its directory contains the text. Upper and lower case SHALL make no difference.
The rule for the pages SHALL count only the rows that show.

#### Scenario: Filter by title
- **WHEN** the rows have the titles `Port race` and `Fix docs` and the user types `port`
- **THEN** the list shows `Port race`
- **AND** the list does not show `Fix docs`

#### Scenario: Filter by directory
- **WHEN** the scope is all directories, one session has the `cwd` `/work/lib`, a second has `/work/app`, and the user types `LIB`
- **THEN** the list shows only the session of `/work/lib`

#### Scenario: Filter loads more rows
- **WHEN** 20 rows are loaded with the `nextCursor` `c2` and the filter text leaves 2 rows
- **THEN** `lott` sends `session/list` with the `cursor` `c2`

### Requirement: Local session index
`lott` SHALL keep a local index of sessions in the state file `sessions.json`.
`lott` SHALL write the entry of a session at these times: it makes or opens the session, the title changes, a turn ends.
An entry SHALL hold the agent identity, the session ID, the directory, the title, the time of the last activity, the first prompt and the message count.
The index SHALL hold at most 1000 entries, to bound the file. `lott` SHALL drop the entries with the oldest time first.

#### Scenario: New session is in the index
- **WHEN** the agent answers `session/new` with the `sessionId` `s1` in a run in `/work/app`
- **THEN** `sessions.json` has an entry with the `sessionId` `s1` and the `cwd` `/work/app`

#### Scenario: Index is full
- **WHEN** the index has 1000 entries and `lott` makes a new session
- **THEN** the index has 1000 entries
- **AND** the entry with the oldest time is not in the index

#### Scenario: Entry after a turn
- **WHEN** the user sends `fix the parser` in the session `s1`, the agent answers with one agent message, and the turn ends
- **THEN** the entry of `s1` has `"firstPrompt": "fix the parser"` and `"messages": 2`

### Requirement: Format of the local index
`sessions.json` SHALL be one JSON object with `version` 1 and the list `sessions`. A file with a different `version` SHALL count as not valid.
Each entry SHALL have `agent`, `sessionId`, `cwd`, `title` and an RFC 3339 UTC `updatedAt`. It can have `firstPrompt` and `messages`.
`title` SHALL be the agent title, else the first line of the first user message, else `null`. `firstPrompt` SHALL be that first line. `messages` SHALL count user and agent messages.

#### Scenario: Entry of a session
- **WHEN** the agent `fake` reports the title `Port race` for the session `s1` of `/work/app`
- **THEN** the entry of `s1` has `agent`, `"sessionId": "s1"`, `"cwd": "/work/app"`, `"title": "Port race"` and an `updatedAt` such as `2026-12-06T09:00:00Z`

#### Scenario: File of a later version
- **WHEN** `sessions.json` has `"version": 2` and the user starts `lott`
- **THEN** `lott` starts
- **AND** the local index is empty

#### Scenario: Entry with no optional keys
- **WHEN** `sessions.json` has `"version": 1` and an entry with no `firstPrompt` and no `messages`
- **THEN** `lott` reads the entry
- **AND** the session list shows one row for that session

### Requirement: Stored sessions from the local index
When the agent cannot list sessions, the stored rows SHALL come from the local index.
`lott` SHALL show only the entries with the agent identity of the run. The capability `agent-catalog` defines the agent identity.
In the scope this directory, `lott` SHALL show only the entries with the directory of the run.
When the agent can list sessions, `lott` SHALL NOT show entries of the local index.

#### Scenario: Agent without a list
- **WHEN** the agent cannot list sessions, and the index has the session `s5` of this agent and this directory
- **THEN** the session list shows a stored row for `s5`
- **AND** `lott` sends no `session/list`

#### Scenario: Entry of a different agent
- **WHEN** the index has the session `s6` with a different agent identity
- **THEN** the session list does not show `s6`

#### Scenario: Agent with a list
- **WHEN** the agent can list sessions and `session/list` returns no session, and the index has the session `s5`
- **THEN** the session list does not show `s5`

### Requirement: Open a stored session
`list.accept` on a stored row SHALL open that session with its stored directory as `cwd`.
When the agent can open with history, `lott` SHALL open the session with its history. If not, it SHALL resume it when the agent can resume.
With neither, `lott` SHALL send nothing, and the footer message SHALL be `The agent cannot open stored sessions`.
In v1 these are `session/load` and `session/resume`. `acp-v2` gives the v2 request.
`list.accept` on a live row SHALL show that session and send nothing.

#### Scenario: Agent can load
- **WHEN** a v1 agent can open with history and can resume, and the user presses `Enter` on the stored row of `s9` with the `cwd` `/work/other`
- **THEN** `lott` sends `session/load` with the `sessionId` `s9` and the `cwd` `/work/other`

#### Scenario: Agent can only resume
- **WHEN** a v1 agent can resume and cannot open with history, and the user presses `Enter` on the stored row of `s9`
- **THEN** `lott` sends `session/resume` with the `sessionId` `s9`

#### Scenario: Agent can do neither
- **WHEN** the agent cannot open with history and cannot resume, and the user presses `Enter` on a stored row
- **THEN** `lott` sends no request
- **AND** the footer shows `The agent cannot open stored sessions`

#### Scenario: Live row
- **WHEN** the user presses `Enter` on the row of the live session `s2`
- **THEN** the visible session is `s2`
- **AND** `lott` sends no request

### Requirement: Loading session
The session list SHALL close when `lott` sends the open request.
The transcript region SHALL show `Loading session` until the response arrives.
`lott` SHALL build the timeline from the updates that arrive before the response. These updates are the replay.
In v2, the replay ends at `replay_complete`.
An update of the replay SHALL raise no notification event and SHALL cause no scroll animation.
At the response, the session SHALL be ready and the transcript SHALL show the end of the timeline.

#### Scenario: Replay is pending
- **WHEN** `lott` sent `session/load` and the agent sent a `user_message_chunk` with the text `hi` and no response
- **THEN** the transcript region shows `Loading session`
- **AND** the transcript region does not show `hi`

#### Scenario: Replay ends
- **WHEN** the agent sends a `user_message_chunk` `hi`, an `agent_message_chunk` `hello`, and then the response to `session/load`
- **THEN** the transcript shows `hi` and `hello`, at the end of the timeline
- **AND** `lott` raised no notification event

### Requirement: Resume without history
A resume gives no history.
When `lott` opens a stored session with a resume because the agent cannot open with history, the timeline SHALL start with the note `Earlier messages are not shown`.

#### Scenario: Stored session opened with resume
- **WHEN** a v1 agent can resume and cannot open with history, the user opens the stored session `s9`, and the agent answers `session/resume`
- **THEN** the first item of the timeline is the note `Earlier messages are not shown`

### Requirement: Open failure
This rule applies when the agent answers the open request with an error and no update of the replay arrived.
The loading session SHALL leave the live set.
For the error `-32002`, the footer message SHALL be `The agent does not know this session`. For each other error, it SHALL be the error text.
After the error `-32002`, `lott` SHALL remove the session from the local index and from the session list.
The session that was visible before SHALL show again. With none, the session list SHALL open.

#### Scenario: Agent does not know the session
- **WHEN** the user opens the stored session `s9` and the agent answers with the error code -32002
- **THEN** the footer shows `The agent does not know this session`
- **AND** `sessions.json` has no entry for `s9`
- **AND** the session list has no row for `s9`

#### Scenario: Other error
- **WHEN** the session `s1` is visible, the user opens the stored session `s9`, and the agent answers with the error code -32603 and the message `boom`
- **THEN** the footer shows `Error -32603: boom`
- **AND** the visible session is `s1`

### Requirement: Open failure with a cut history
This rule applies when the open request fails after one or more updates of the replay arrived.
The session SHALL stay in the live set.
It SHALL be a disconnected session with the items of the replay. Its timeline SHALL end with the note `The history is not complete`.
The footer message SHALL be the error text. `lott` SHALL NOT remove the session from the local index.
The same SHALL apply when the agent process ends in a replay, without the footer message.

#### Scenario: Error in the middle of a replay
- **WHEN** the user opens the stored session `s9`, the agent sends an `agent_message_chunk` with the text `hello`, and then answers the open request with the error code -32603 and the message `boom`
- **THEN** the transcript of `s9` shows `hello` and then the note `The history is not complete`
- **AND** the footer shows `Error -32603: boom`
- **AND** a prompt in `s9` shows the footer message `The session is disconnected`

#### Scenario: Agent exits in a replay
- **WHEN** the agent sends one `agent_message_chunk` of the replay of `s9` and then the agent process exits
- **THEN** the session `s9` is a live session with the mark `✗`
- **AND** its timeline has the note `The history is not complete`

### Requirement: Session title
The title of a session SHALL come from `session_info_update` or from the entry of the session in a list. A `null` title SHALL clear it.
For a session with no title, `lott` SHALL show the first line of its first user message. `lott` SHALL cut that line to 60 columns with `…`.
The 60 columns leave room for the mark and the time in a list of 80 columns.
With no user message, a live session SHALL show `New session`. A stored session SHALL show `Session ` and the first 8 characters of its ID.

#### Scenario: Title from the agent
- **WHEN** the agent sends a `session_info_update` with the `title` `Port race` for the session `s1`
- **THEN** the row of `s1` in the session list shows `Port race`

#### Scenario: Agent clears the title
- **WHEN** the first user message of `s1` is `fix the port race` and the agent sends a `session_info_update` with `"title": null`
- **THEN** the row of `s1` shows `fix the port race`

#### Scenario: Session with no title and no message
- **WHEN** the session `s1` is live and has no title and no user message
- **THEN** the row of `s1` shows `New session`

#### Scenario: Stored session with no title
- **WHEN** `session/list` returns the session `0123456789abcdef` with no `title`
- **THEN** the row of that session shows `Session 01234567`

### Requirement: Time of the last activity
A `session_info_update` without `updatedAt` SHALL keep the time of the last activity.
With a valid `updatedAt`, it SHALL set the time to that value. A `null` `updatedAt` SHALL clear it.
Each other `updatedAt` value SHALL change nothing.
Each other update of a live session without `updatedAt` SHALL set the time to the clock time of `lott`.
An update of a replay SHALL NOT use the clock time.
For a stored session, the time SHALL be the `updatedAt` of its entry.

#### Scenario: Time from the agent
- **WHEN** the clock is `2026-12-06T12:00:00Z` and the agent sends a `session_info_update` with the `updatedAt` `2026-12-06T09:00:00Z` for `s1`
- **THEN** the row of `s1` shows `3h`

#### Scenario: Session info update without a time
- **WHEN** the row of `s1` shows `3h` and the agent sends a `session_info_update` with the `title` `Port race` and no `updatedAt`
- **THEN** the row of `s1` shows `3h`

#### Scenario: Time from the clock
- **WHEN** the agent sends an `agent_message_chunk` for `s1` and the user opens the session list 30 seconds later
- **THEN** the row of `s1` shows `now`

#### Scenario: Time that is not valid
- **WHEN** the row of `s1` shows `3h` and the agent sends a `session_info_update` with the `updatedAt` `yesterday`
- **THEN** the row of `s1` shows `3h`

### Requirement: Close a session
The action `session.close` SHALL close the visible session. In the session list it SHALL close the selected live session.
When the agent can close sessions, `lott` SHALL send `session/close`. On a result or on the error `-32002`, the session SHALL leave the live set.
On each other error, the session SHALL stay live and the footer message SHALL be the error text.
For a disconnected session, `lott` SHALL send nothing and SHALL drop the session.

#### Scenario: Close with the capability
- **WHEN** the agent can close sessions, the idle session `s1` is visible, and the user runs `session.close`
- **THEN** `lott` sends `session/close` with the `sessionId` `s1`
- **AND** after the result, `s1` is not in the session list as a live session

#### Scenario: Agent no longer has the session
- **WHEN** the agent answers `session/close` for `s1` with the error code -32002
- **THEN** `s1` leaves the live set
- **AND** the footer shows no error

#### Scenario: Close fails
- **WHEN** the agent answers `session/close` for `s1` with the error code -32603 and the message `boom`
- **THEN** `s1` is a live session
- **AND** the footer shows `Error -32603: boom`

#### Scenario: Disconnected session
- **WHEN** the agent process ended and the user runs `session.close` for the session `s1`
- **THEN** `s1` leaves the live set
- **AND** `lott` sends nothing

### Requirement: Close without the capability
When the agent cannot close sessions, `lott` SHALL send `session/cancel` when the activity of the session is not `idle`.
`lott` SHALL then drop the session at once.
`lott` SHALL close the pending requests of the session before it drops the session. A permission request gets the cancelled outcome. A question gets the action `cancel`.
`lott` SHALL handle each later message for the dropped session as a message for an unknown session of `acp-v1`.

#### Scenario: Busy session
- **WHEN** the agent cannot close sessions, a `session/prompt` of `s1` is pending, and the user confirms `session.close`
- **THEN** `lott` sends `session/cancel` with the `sessionId` `s1`
- **AND** `s1` leaves the live set before the agent answers

#### Scenario: Idle session
- **WHEN** the agent cannot close sessions, `s1` is idle, and the user runs `session.close`
- **THEN** `lott` sends nothing
- **AND** `s1` leaves the live set

#### Scenario: Late update
- **WHEN** `lott` dropped the session `s1` and the agent sends an `agent_message_chunk` for `s1`
- **THEN** no timeline changes
- **AND** `lott` continues to run

### Requirement: Close confirmation
Before the close, `lott` SHALL ask for a confirmation only when the session is busy or has queued prompts.
The text SHALL start with `Close this session?`. For a busy session, `It still works.` SHALL follow.
For a queue, `<n> queued prompts are lost.` SHALL follow. For one queued prompt, that part SHALL be `1 queued prompt is lost.`
When the user answers no, `lott` SHALL send nothing and change nothing.

#### Scenario: Busy session
- **WHEN** a `session/prompt` of the visible session is pending and the user runs `session.close`
- **THEN** a confirmation shows `Close this session? It still works.`
- **AND** `lott` sends nothing before the answer

#### Scenario: Idle session with a queue
- **WHEN** the visible session is idle with 2 queued prompts and the user runs `session.close`
- **THEN** a confirmation shows `Close this session? 2 queued prompts are lost.`

#### Scenario: Idle session with no queue
- **WHEN** the visible session is idle with an empty queue and the user runs `session.close`
- **THEN** no confirmation shows
- **AND** the close continues

#### Scenario: User answers no
- **WHEN** the confirmation shows and the user presses `n`
- **THEN** the session is a live session
- **AND** `lott` sent no `session/close` and no `session/cancel`

### Requirement: Confirmation dialog
A confirmation of this capability SHALL be a band of the `app-shell` capability, with a title of the title table and its text.
It SHALL take the keys in the context `confirm` of the `keymap` capability: `confirm.yes` answers yes, and `confirm.no` answers no.
The footer SHALL show the hints `<key> yes` and `<key> no`, by the key rule of `status-line`. It SHALL have no key guard, as the requirement `Views with a key guard` of `keymap` says.

#### Scenario: Yes with a letter
- **WHEN** the confirmation `Close this session? It still works.` shows and the user presses `y`
- **THEN** the close continues

#### Scenario: Enter
- **WHEN** the confirmation `Delete this session for ever?` shows for the session `s9` and the user presses `Enter`
- **THEN** `lott` sends `session/delete` with the `sessionId` `s9`

#### Scenario: Escape
- **WHEN** the confirmation `Close this session? It still works.` shows and the user presses `Esc`
- **THEN** the confirmation closes
- **AND** `lott` sends no `session/cancel` and no `session/close`

#### Scenario: Title table
- **WHEN** the configuration changes no key and the confirmation of a row of this table shows
- **THEN** the band has the title of the row
- **AND** the footer shows `Enter yes  Esc no`

| Confirmation | Title |
| --- | --- |
| Close of a session | `Close session` |
| Delete of a stored session | `Delete session` |
| Archive of a live session | `Archive session` |

### Requirement: View after a session leaves
When the visible session leaves the live set, the live session before it in the order of creation SHALL show. With none before it, the next one SHALL show.
When the last live session leaves the live set, the session list SHALL open.
When the user closes the session list with `list.cancel` and no session is live, `lott` SHALL run `session.new`.

#### Scenario: Close the second of three sessions
- **WHEN** the sessions `s1`, `s2` and `s3` are live, `s2` is visible, and the user closes `s2`
- **THEN** the visible session is `s1`

#### Scenario: Close the first session
- **WHEN** the sessions `s1` and `s2` are live, `s1` is visible, and the user closes `s1`
- **THEN** the visible session is `s2`

#### Scenario: Close the last live session
- **WHEN** only the session `s1` is live and the user closes it
- **THEN** the session list opens

#### Scenario: Escape from the list with no live session
- **WHEN** no session is live, the session list is open, and the user presses `Esc`
- **THEN** `lott` sends `session/new`

### Requirement: Delete a stored session
The action `session.delete` SHALL work on the selected stored row of the session list.
It SHALL be available only when the agent can delete sessions. The reason SHALL be `The agent cannot delete a session`.
After the confirmation `Delete this session for ever?`, `lott` SHALL send `session/delete`.
On a result or on the error `-32002`, the row SHALL leave the list and the local index.
On each other error, the row SHALL stay and the footer message SHALL be the error text.

#### Scenario: Delete a stored session
- **WHEN** the agent can delete sessions, the user presses `Delete` on the stored row of `s9` and then presses `y`
- **THEN** `lott` sends `session/delete` with the `sessionId` `s9`
- **AND** after the result, the list has no row for `s9` and `sessions.json` has no entry for `s9`

#### Scenario: User answers no
- **WHEN** the confirmation `Delete this session for ever?` shows and the user presses `Esc`
- **THEN** `lott` sends no `session/delete`
- **AND** the row stays

#### Scenario: Agent cannot delete
- **WHEN** the agent cannot delete sessions and the user presses `Delete` on a stored row
- **THEN** `lott` sends nothing
- **AND** the footer shows `The agent cannot delete a session`

#### Scenario: Agent no longer has the session
- **WHEN** the agent answers `session/delete` for `s9` with the error code -32002
- **THEN** the list has no row for `s9`

### Requirement: Delete on a live row
`session.delete` on a live row SHALL send nothing and SHALL open no confirmation.
The footer message SHALL be `Close the session before you delete it`.

#### Scenario: Delete key on a live session
- **WHEN** the agent can delete sessions and the user presses `Delete` on the row of the live session `s1`
- **THEN** `lott` sends nothing
- **AND** the footer shows `Close the session before you delete it`

### Requirement: Fork a session
The action `session.fork` SHALL fork the visible session. In the session list it SHALL fork the selected session, live or stored.
It SHALL be available only when the agent can fork sessions. The reason SHALL be `The agent cannot fork a session`.
`lott` SHALL send `session/fork` with the ID and the directory of the source session.
The fork SHALL be a starting session with an empty draft and an empty queue. It SHALL show at once.

#### Scenario: Fork the visible session
- **WHEN** the agent can fork sessions, the session `s1` of `/work/app` is visible, and the user sends the draft `/fork`
- **THEN** `lott` sends `session/fork` with the `sessionId` `s1` and the `cwd` `/work/app`
- **AND** after the response with the `sessionId` `s2`, the visible session is `s2`
- **AND** `s1` is a live session

#### Scenario: Fork a stored session from the list
- **WHEN** the user presses `Ctrl+F` on the stored row of `s9` with the `cwd` `/work/other`
- **THEN** `lott` sends `session/fork` with the `sessionId` `s9` and the `cwd` `/work/other`

#### Scenario: Agent cannot fork
- **WHEN** the agent cannot fork sessions and the user runs `session.fork`
- **THEN** `lott` sends nothing
- **AND** the footer shows `The agent cannot fork a session`

### Requirement: Timeline of a fork
For a live source session, the timeline of the fork SHALL be a copy of the items of the source.
The copy SHALL end with the note `Forked from <title>`. Each tool call of the copy that is not final SHALL have the local status `stopped`.
For a stored source session, the timeline SHALL start with the note `Forked from <title>. Earlier messages are not shown.`
`<title>` SHALL be the title of the source in the session list.

#### Scenario: Fork of a live session
- **WHEN** the live session `s1` has the title `Port race` and a timeline with the user message `hi` and the agent message `hello`, and the user forks it
- **THEN** the timeline of the fork shows `hi`, `hello` and then the note `Forked from Port race`

#### Scenario: Tool call that still runs
- **WHEN** the source timeline has a tool call with the status `in_progress` and the user forks the session
- **THEN** the tool call in the fork has the status `stopped`
- **AND** the tool call in the source has the status `in_progress`

#### Scenario: Fork of a stored session
- **WHEN** the user forks the stored session with the title `Old work`
- **THEN** the first item of the timeline of the fork is the note `Forked from Old work. Earlier messages are not shown.`

### Requirement: Rename a session
The action `session.rename` SHALL set the title of the visible session. In the session list it SHALL work on the selected session, live or stored.
It SHALL be available only when the agent can rename sessions. The reason SHALL be `The agent cannot rename a session`.
With an argument, it SHALL send `session/set_title` with that text, with no white space at its ends.
The session SHALL get the `title` of the response.
On an error, the title SHALL stay and the footer message SHALL be the error text.

#### Scenario: Title of the response
- **WHEN** the user sends the draft `/rename  port race ` and the agent answers `session/set_title` with the `title` `Port race`
- **THEN** `lott` sent `session/set_title` with the title `port race`
- **AND** the session list shows `Port race` for the session

#### Scenario: Agent refuses the title
- **WHEN** the session has the title `Port race` and the agent answers `session/set_title` with the error code -32602 and the message `title too long`
- **THEN** the session list shows `Port race`
- **AND** the footer shows `Error -32602: title too long`

#### Scenario: Agent cannot rename
- **WHEN** the agent cannot rename sessions and the user sends the draft `/rename New name`
- **THEN** `lott` sends nothing
- **AND** the footer shows `The agent cannot rename a session`

### Requirement: Rename input
With no argument, `session.rename` SHALL open an input of one line with the label `Title`. Its text SHALL be the current title.
`Enter` SHALL send the text as the title. `Esc` SHALL close the input and send nothing.
`lott` SHALL remove the white space at the two ends of the text. For an empty text, `lott` SHALL send nothing.
The input SHALL have the `edit` actions of the `composer` context that work in one line.

#### Scenario: Change the title in the input
- **WHEN** the session has the title `Port race`, the user runs `session.rename`, adds ` fix` at the end and presses `Enter`
- **THEN** `lott` sends `session/set_title` with the title `Port race fix`

#### Scenario: Empty text
- **WHEN** the user deletes all the text of the input and presses `Enter`
- **THEN** `lott` sends no `session/set_title`
- **AND** the input is closed

#### Scenario: Escape
- **WHEN** the user changes the text of the input and presses `Esc`
- **THEN** `lott` sends no `session/set_title`

### Requirement: Session actions without a connection
While the agent is not connected, these actions SHALL NOT be available: `session.new`, `session.fork`, `session.rename`, `session.delete` and the open of a stored session.
The reason SHALL be `The agent is not connected`.

#### Scenario: New session after the agent exited
- **WHEN** the agent process ended and the user presses `Ctrl+N`
- **THEN** `lott` makes no session
- **AND** the footer shows `The agent is not connected`

#### Scenario: Open a stored session after the agent exited
- **WHEN** the agent process ended and the user presses `Enter` on a stored row of the local index
- **THEN** the footer shows `The agent is not connected`

### Requirement: Session actions on a session that is not ready
For a starting or loading session, `session.close`, `session.fork` and `session.rename` SHALL NOT be available. The reason SHALL be `The session is not ready`.
For a disconnected session, `session.fork` and `session.rename` SHALL NOT be available. The reason SHALL be `The session is disconnected`.
`session.close` on a stored row SHALL show the footer message `This session is not live`.

#### Scenario: Reason table
- **WHEN** the user runs an action in the state of a row of this table
- **THEN** `lott` sends nothing
- **AND** the footer shows the reason of that row

| Action | State | Reason |
| --- | --- | --- |
| `session.close` | The `session/new` request of the visible session is pending. | `The session is not ready` |
| `session.rename` | The `session/load` request of the visible session is pending. | `The session is not ready` |
| `session.fork` | The agent answered a request of the visible session with the error `-32002`. | `The session is disconnected` |
| `session.close` | A stored row of the session list is selected. | `This session is not live` |

### Requirement: Continue the last session
With `--continue`, `lott` SHALL open one stored session of the directory of the run: the session with the newest time of the last activity.
`lott` SHALL read the pages of `session/list` with the `cwd` of the run. It SHALL stop at the end of the list or at 1000 sessions.
The limit bounds the start time. `lott` reads all the pages because the protocol gives no order.
When the agent cannot list sessions, `lott` SHALL use the local index.
A session with no time SHALL count as the oldest.

#### Scenario: Newest session on the second page
- **WHEN** the user runs `lott --continue -- fake-agent`, the first page has `s1` with `updatedAt` `2026-12-01T00:00:00Z` and the `nextCursor` `c2`, and the second page has `s2` with `2026-12-05T00:00:00Z`
- **THEN** `lott` sends `session/list` two times
- **AND** `lott` opens the session `s2`
- **AND** `lott` sends no `session/new`

#### Scenario: Agent without a list
- **WHEN** the agent cannot list sessions and the local index has the sessions `s3` and `s4` of this agent and this directory, with `s4` the newer one
- **THEN** `lott` opens the session `s4`

#### Scenario: Very long list
- **WHEN** each page has 100 sessions and a `nextCursor`
- **THEN** `lott` sends `session/list` 10 times and no more

### Requirement: Continue with no earlier session
When the directory of the run has no stored session, `lott` SHALL make a new session.
That session SHALL start with the note `No earlier session in this directory`.

#### Scenario: No session in this directory
- **WHEN** the user runs `lott --continue -- fake-agent` and `session/list` returns an empty list
- **THEN** `lott` sends `session/new`
- **AND** the timeline of the new session has the note `No earlier session in this directory`

### Requirement: Resume option
With `--resume <id>`, `lott` SHALL open the session with that ID after the handshake.
The `cwd` SHALL be the directory of the entry of that ID in the local index. With no entry, it SHALL be the directory of the run.
With `--resume` and no ID, `lott` SHALL open the session list after the handshake and SHALL make no session.

#### Scenario: Resume by ID
- **WHEN** a v1 agent can open with history and the user runs `lott --resume s9 -- fake-agent` in `/work/app`
- **THEN** `lott` sends `session/load` with the `sessionId` `s9` and the `cwd` `/work/app`
- **AND** `lott` sends no `session/new`

#### Scenario: Resume with no ID
- **WHEN** the user runs `lott --resume -- fake-agent` and the handshake succeeds
- **THEN** the session list is open
- **AND** `lott` sends no `session/new`

#### Scenario: Escape makes a new session
- **WHEN** the session list of `--resume` is open and the user presses `Esc`
- **THEN** `lott` sends `session/new`

### Requirement: Open failure at the start
When `lott` cannot open the session of `--continue` or of `--resume <id>`, it SHALL make a new session.
It SHALL show no footer message for the failure and SHALL NOT open the session list.
The new session SHALL start with a warning note. The text SHALL be the footer message that the same failure has in the session list.
When `session/list` fails for `--continue`, the text SHALL be the error text.

#### Scenario: Unknown session ID
- **WHEN** a v1 agent can open with history, the user runs `lott --resume nope -- fake-agent` and the agent answers `session/load` with the error code -32002
- **THEN** `lott` sends `session/new`
- **AND** the timeline of the new session has the note `The agent does not know this session`

#### Scenario: Agent cannot open stored sessions
- **WHEN** the agent cannot open with history and cannot resume, and the user runs `lott --resume s9 -- fake-agent`
- **THEN** `lott` sends `session/new`
- **AND** the timeline of the new session has the note `The agent cannot open stored sessions`

#### Scenario: List fails
- **WHEN** the user runs `lott --continue -- fake-agent` and the agent answers `session/list` with the error code -32603 and the message `boom`
- **THEN** `lott` sends `session/new`
- **AND** the timeline of the new session has the note `Error -32603: boom`

### Requirement: Resume hint at the exit
With `exit.print_resume_hint`, `lott` SHALL print one line for each live session that has a user message.
It SHALL print the lines to standard output after the terminal restore, in the order of creation.
The line SHALL be `lott --resume <id> <agent>`, two spaces, `# ` and the title of the session in the session list.

#### Scenario: One session with a prompt
- **WHEN** the user runs `lott -- fake-agent`, sends a prompt in the session `s1` with the title `Port race`, and quits
- **THEN** standard output has the line `lott --resume s1 -- fake-agent  # Port race`
- **AND** the line comes after the terminal restore

#### Scenario: Two sessions
- **WHEN** the sessions `s1` and `s2` are live in this order, each has a user message, and the user quits
- **THEN** standard output has the line of `s1` and then the line of `s2`

#### Scenario: Disconnected session
- **WHEN** the agent process ended, the session `s1` has a user message, and the user quits
- **THEN** standard output has a line with `--resume s1`

### Requirement: Agent part of the resume hint
`<agent>` in the resume hint SHALL be the agent part of the command line of the run.
It SHALL be the agent name, or `--` with the program and its arguments.
`lott` SHALL quote each word of the line so that a POSIX shell reads it as one word.
The line SHALL have no other option of the run.

#### Scenario: Argument with a space
- **WHEN** the user runs `lott --add-dir /work/lib -- fake-agent --flag "two words"`, sends a prompt in the session `s1` with the title `Port race`, and quits
- **THEN** standard output has the line `lott --resume s1 -- fake-agent --flag 'two words'  # Port race`

#### Scenario: Named agent
- **WHEN** the user runs `lott claude`, sends a prompt in the session `s1` with the title `Port race`, and quits
- **THEN** standard output has the line `lott --resume s1 claude  # Port race`

### Requirement: No resume hint
`lott` SHALL print no line for a session with no user message.
`lott` SHALL print no line when `exit.print_resume_hint` is false.
`lott` SHALL print no line when the agent cannot open with history and cannot resume.

#### Scenario: Session with no prompt
- **WHEN** the user starts `lott`, sends no prompt, and quits
- **THEN** standard output has no line with `--resume`

#### Scenario: Setting is off
- **WHEN** the configuration sets `exit.print_resume_hint = false` and the user sends a prompt and quits
- **THEN** standard output has no line with `--resume`

#### Scenario: Agent cannot open stored sessions
- **WHEN** the agent cannot open with history and cannot resume, and the user sends a prompt and quits
- **THEN** standard output has no line with `--resume`

### Requirement: Sessions after the agent exits
When the agent process ends, each ready session SHALL become a disconnected session.
Its timeline, its draft and its queue SHALL stay. Its activity SHALL become `idle`.
Each pending request SHALL close with no answer. The capability `tool-calls` sets the status of the open tool calls.
The capability `composer` shows the reason `The agent exited · /restart` in the empty composer.
A starting or loading session SHALL leave the live set by the rules of a setup failure.

#### Scenario: Agent exits in a turn
- **WHEN** a `session/prompt` of the visible session is pending, a tool call has the status `in_progress`, and the agent process exits
- **THEN** the transcript shows the items of the timeline
- **AND** the tool call has the status `stopped`
- **AND** the live area has no status row
- **AND** the empty composer shows `The agent exited · /restart`

#### Scenario: Permission dialog is open
- **WHEN** a permission dialog of the visible session is open and the agent process exits
- **THEN** the dialog closes
- **AND** `lott` sends no answer

### Requirement: Sessions after a restart
After the handshake of a new agent process, `lott` SHALL open the last visible session again.
`lott` SHALL resume the session when the agent can resume, and keep the local timeline. In v2, it SHALL send no `replayFrom`.
If not, it SHALL open the session with its history when the agent can, and build the timeline again from the replay.
With neither, `lott` SHALL make a new session.
The draft and the queue of the last visible session SHALL go to the session that shows. The queue SHALL stay paused.

#### Scenario: Agent can resume
- **WHEN** the session `s1` was visible with the agent message `hello`, the agent exited, the user runs `agent.restart`, and the new agent can resume
- **THEN** `lott` sends `session/resume` with the `sessionId` `s1`
- **AND** the transcript shows `hello`
- **AND** the timeline does not have the note `Earlier messages are not shown`

#### Scenario: Agent can only load
- **WHEN** the new v1 agent can open with history and cannot resume
- **THEN** `lott` sends `session/load` with the `sessionId` `s1`
- **AND** the timeline has only the items of the replay

#### Scenario: Agent can do neither
- **WHEN** the new agent cannot open with history and cannot resume, and the draft was `next step`
- **THEN** `lott` sends `session/new`
- **AND** the draft of the new session is `next step`

### Requirement: Other sessions after a restart
After the handshake of the new agent process, each disconnected session that was not visible SHALL leave the live set. It is then a stored session.
The draft and the queue of such a session SHALL be lost.
When the open of the last visible session fails, the rule for an open failure at the start SHALL apply.

#### Scenario: Three sessions before the restart
- **WHEN** the sessions `s1`, `s2` and `s3` were live with `s2` visible, the agent exited, and the user runs `agent.restart`
- **THEN** `s2` is the only live session
- **AND** the session list shows `s1` and `s3` as stored sessions when the agent lists them

#### Scenario: Open fails after the restart
- **WHEN** the new agent answers the `session/resume` of `s2` with the error code -32002
- **THEN** `lott` sends `session/new`
- **AND** the timeline of the new session has the note `The agent does not know this session`

### Requirement: Session that the agent lost
An error `-32002` in answer to a request for a ready session SHALL make that session a disconnected session.
Its timeline SHALL get the error note `The agent no longer has this session`.
Its empty composer SHALL show `The agent lost this session · /new` as dim text.
The other live sessions SHALL NOT change.
This rule SHALL NOT apply to `session/close` and `session/delete`.

#### Scenario: Prompt for a lost session
- **WHEN** the sessions `s1` and `s2` are live and the agent answers the `session/prompt` of `s1` with the error code -32002
- **THEN** the timeline of `s1` has the note `The agent no longer has this session`
- **AND** the session list shows `✗` for `s1`
- **AND** a prompt in `s2` goes to the agent

### Requirement: Second row of the session list
A session whose entry in the local index has a first prompt SHALL show a second row under its row, dim, from column 4: the first prompt, ` · ` and `<N> messages`, or `1 message`.
The second row SHALL be one row. A long first prompt SHALL end with `…`. Each other session SHALL show one row.
This rule SHALL apply to live rows and to stored rows, from the agent list or from the local index.

#### Scenario: Session that lott opened before
- **WHEN** `session/list` returns the session `s1`, and the local index has `s1` with the first prompt `fix the parser` and 14 messages
- **THEN** the row of `s1` has a second row `fix the parser · 14 messages`, dim

#### Scenario: Session that lott did not open
- **WHEN** `session/list` returns the session `s9`, and the local index has no entry for `s9`
- **THEN** the session `s9` shows one row

#### Scenario: Long first prompt
- **WHEN** the screen has 40 columns and the first prompt of a session has 100 characters
- **THEN** the second row ends with `…` and does not wrap

### Requirement: Cycle of the scopes
When the agent has the archive capability, `sessions.scope` SHALL change the scope in the order this directory, all directories, `Archived`, and then this directory.
Without the capability, the scope `Archived` SHALL NOT exist, and `sessions.scope` SHALL change only between this directory and all directories.

#### Scenario: Full cycle
- **WHEN** the agent has the archive capability and the user presses `Tab` three times in the scope this directory
- **THEN** the scopes are all directories, `Archived` and this directory, in this order

### Requirement: Archive a session
The action `session.archive` SHALL work on the selected row of the session list, with the default key `ctrl+a`.
It SHALL be available only with the archive capability. In the scope `Archived`, `Put a session back` applies.
`lott` SHALL send `session/archive` with the `sessionId` of the row. On a result or on the error `-32002`, the row SHALL leave the list and the local index.
On each other error, the row SHALL stay and the footer message SHALL be the error text.

#### Scenario: Archive a stored row
- **WHEN** the agent has the archive capability and the user presses `Ctrl+A` on the stored row of `s9`
- **THEN** `lott` sends `session/archive` with the `sessionId` `s9`
- **AND** after the result, the list has no row for `s9`

#### Scenario: Archive fails
- **WHEN** the agent answers `session/archive` for `s9` with the error code -32603 and the message `boom`
- **THEN** the row of `s9` stays
- **AND** the footer shows `Error -32603: boom`

### Requirement: Archive of a live session
A live row SHALL first open a confirmation with the title `Archive session`. The text SHALL be `Archive this session? It still works.` for a busy session, and `Archive this session? It is closed first.` if not.
After the result, the session SHALL leave the live set by `View after a session leaves`. `lott` SHALL send no `session/close`.

#### Scenario: Archive a live row
- **WHEN** the idle session `s1` is live and the user presses `Ctrl+A` on its row
- **THEN** a confirmation shows `Archive this session? It is closed first.`
- **AND** `lott` sends nothing before the answer

#### Scenario: Live row confirmed
- **WHEN** the confirmation for `s1` shows and the user presses `y`
- **THEN** `lott` sends `session/archive` with the `sessionId` `s1`
- **AND** after the result, `s1` is not a live session

#### Scenario: User answers no
- **WHEN** the confirmation for `s1` shows and the user presses `Esc`
- **THEN** `lott` sends no `session/archive`
- **AND** `s1` is a live session

### Requirement: Archived scope
In the scope `Archived`, `lott` SHALL send `session/list` with `"archived": "only"`, no `cwd` and no `cursor`. Next pages SHALL keep the `archived` value. The other scopes SHALL send no key `archived`.
The scope SHALL show only the sessions of the responses, with no live row, and each row SHALL show its directory as in the scope all directories.

#### Scenario: Open the scope
- **WHEN** the agent has the archive capability, the scope is all directories and the user presses `Tab`
- **THEN** `lott` sends `session/list` with `"archived": "only"`, no `cwd` and no `cursor`
- **AND** the title rule shows `Archived sessions` and `archived`

#### Scenario: Live session in the scope
- **WHEN** the session `s1` is live and the scope is `Archived` with the response `s9`
- **THEN** the list shows the row of `s9` and no row of `s1`
- **AND** the row of `s9` shows its directory

#### Scenario: Other scopes
- **WHEN** the user opens the session list
- **THEN** the `session/list` request has no key `archived`

#### Scenario: Cycle back
- **WHEN** the scope is `Archived` and the user presses `Tab`
- **THEN** `lott` sends `session/list` with the `cwd` of the run and no key `archived`

### Requirement: Put a session back
In the scope `Archived`, `session.archive` SHALL put the selected session back. It SHALL send `session/unarchive` with the `sessionId` and ask for no confirmation.
On a result or on the error `-32002`, the row SHALL leave the list. On each other error, the row SHALL stay and the footer message SHALL be the error text.

#### Scenario: Put a session back
- **WHEN** the scope is `Archived` and the user presses `Ctrl+A` on the row of `s9`
- **THEN** `lott` sends `session/unarchive` with the `sessionId` `s9`
- **AND** after the result, the list has no row for `s9`
- **AND** a confirmation did not show

### Requirement: Open an archived session
`list.accept` on an archived row SHALL send `session/unarchive` with the `sessionId`. After the result, `lott` SHALL open the session by the rule of `Open a stored session`. The checks of that rule and of `Live session limit` SHALL run before `session/unarchive`.
When `session/unarchive` fails, `lott` SHALL send no open request, the row SHALL stay and the footer message SHALL be the error text.
`lott` MUST NOT send `session/load` or `session/resume` for a session before it puts it back.

#### Scenario: Enter on an archived row
- **WHEN** the scope is `Archived`, the agent can open with history, and the user presses `Enter` on the row of `s9` with the `cwd` `/work/other`
- **THEN** `lott` sends `session/unarchive` with the `sessionId` `s9`
- **AND** after the result, `lott` sends `session/load` with the `sessionId` `s9` and the `cwd` `/work/other`

#### Scenario: Put back fails
- **WHEN** the agent answers `session/unarchive` for `s9` with the error code -32603 and the message `boom`
- **THEN** `lott` sends no `session/load` and no `session/resume`
- **AND** the footer shows `Error -32603: boom`

### Requirement: Archive without the capability
When the agent has no archive capability, `lott` MUST NOT send `session/archive`, `session/unarchive` or the key `archived`.
`session.archive` SHALL send nothing. The footer message SHALL be `The agent cannot archive a session`.

#### Scenario: Tab without the capability
- **WHEN** the agent has no archive capability and the scope is all directories and the user presses `Tab`
- **THEN** the scope is this directory
- **AND** no request has the key `archived`

#### Scenario: Archive key without the capability
- **WHEN** the agent has no archive capability and the user presses `Ctrl+A` on a stored row
- **THEN** `lott` sends nothing
- **AND** the footer shows `The agent cannot archive a session`
