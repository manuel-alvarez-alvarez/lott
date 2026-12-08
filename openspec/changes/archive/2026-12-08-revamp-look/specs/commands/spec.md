## MODIFIED Requirements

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
