## ADDED Requirements

### Requirement: Note after a question
When the user answers a question of a session, `lott` SHALL write one Question note in its timeline: the result of the result table, ` · ` and the message.
The note SHALL have the question icon in column 1 and its text from column 4, dim, on one row. A line break SHALL show as a space. A long text SHALL end with `…`.
The note MUST NOT show a field value. A question with no answer of the user, or one that `lott` cannot show, SHALL write no note.

#### Scenario: Result table
- **WHEN** the question with the message `Which database?` ends with the action of a row of this table
- **THEN** the timeline gets the note of that row

| Action | Note |
| --- | --- |
| `accept` | `Answered · Which database?` |
| `decline` | `Declined · Which database?` |
| `cancel` | `Cancelled · Which database?` |

#### Scenario: No field value
- **WHEN** the user submits a form with the message `Which database?` and the field `name` as `prod-db`
- **THEN** the transcript does not show `prod-db`

#### Scenario: Long question
- **WHEN** the screen has 40 columns and the user answers a question with a message of 100 characters
- **THEN** the note is one row that ends with `…`

#### Scenario: Question that lott cannot show
- **WHEN** the agent sends a form question with a property of `type` `object`
- **THEN** the transcript shows `! The agent asked a question that lott cannot show`
- **AND** the transcript does not show `Cancelled · `

#### Scenario: Question that the agent withdrew
- **WHEN** the agent sends `$/cancel_request` for an open form
- **THEN** the timeline gets no Question note
