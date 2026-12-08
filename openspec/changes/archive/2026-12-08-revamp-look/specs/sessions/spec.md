## MODIFIED Requirements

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

## ADDED Requirements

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
