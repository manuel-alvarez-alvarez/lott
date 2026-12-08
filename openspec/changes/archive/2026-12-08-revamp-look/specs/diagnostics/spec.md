## ADDED Requirements

### Requirement: Note of ignored messages
For the messages that `Marks for ignored messages` marks, the timeline SHALL get one dim information note for each turn: `lott ignored <N> messages · <key> log`, or `1 message`.
The key SHALL be that of `app.protocol_log`. With no key, the note SHALL end with ` · /log`. The count SHALL change in place. Messages outside a turn SHALL share one note until the next turn starts.
The note SHALL go in the session of the message, or else in the visible session.

#### Scenario: Three ignored messages in a turn
- **WHEN** the configuration changes no key and the agent sends three `session/update` messages with an unknown `sessionUpdate` in one turn of the visible session
- **THEN** the timeline has one note `lott ignored 3 messages · F12 log`

#### Scenario: One ignored message
- **WHEN** the configuration changes no key and the agent sends one line that is not a JSON-RPC 2.0 message during a turn
- **THEN** the timeline has one note `lott ignored 1 message · F12 log`

#### Scenario: Log action with no key
- **WHEN** the configuration has `[keys.global]` with `"app.protocol_log" = []` and the agent sends one ignored message in a turn
- **THEN** the timeline has one note `lott ignored 1 message · /log`

#### Scenario: Two turns
- **WHEN** the agent sends one ignored message in a turn and two ignored messages in the next turn
- **THEN** the timeline has the note `lott ignored 1 message · F12 log` and later the note `lott ignored 2 messages · F12 log`

#### Scenario: Messages outside a turn
- **WHEN** no turn runs and the agent sends two messages that `lott` ignores
- **THEN** the timeline has one note `lott ignored 2 messages · F12 log`

## MODIFIED Requirements

### Requirement: Log is not in the transcript
`lott` MUST NOT show an entry of the protocol log in a timeline.
`lott` MUST NOT show a line of the agent error output in a timeline.
An ignored message MUST NOT make an item or a footer message. Its one effect on a timeline SHALL be the note of `Note of ignored messages`.

#### Scenario: Unknown notification
- **WHEN** the configuration changes no key, and the agent sends the notification `_vendor/ping` and writes `debug` to standard error
- **THEN** the footer does not change
- **AND** the only new item of the transcript is the note `lott ignored 1 message · F12 log`
- **AND** the transcript does not show `debug`
- **AND** the protocol log has the notification
