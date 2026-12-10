## MODIFIED Requirements

### Requirement: Scenes of the group transcript
The group `transcript` SHALL show each item of the timeline and each state of a tool row in the main view, with the composer and the footer of an idle session.

#### Scenario: Scene table of the group transcript
- **WHEN** the gallery command writes the group `transcript`
- **THEN** it writes a scene for each row of this table, which shows the content of its row

| Id | Content | Text in the frame |
| --- | --- | --- |
| `transcript-user-message` | A user message of two paragraphs with its time, a mention chip and an image chip. | `fix the failing parser test` |
| `transcript-agent-markdown` | An agent message with a heading, a list, inline code, a quote, bold and italic text and a link. | `parse_expr` |
| `transcript-agent-streaming` | An agent message that is not complete, with an open code fence. | `fn parse_expr` |
| `transcript-code-block` | A code block in Rust with syntax colour. | `fn parse_expr` |
| `transcript-table` | A table of three columns. | `Test` |
| `transcript-table-stacked` | A table too wide for the screen, as stacked records. | `Test` |
| `transcript-thoughts` | A folded thought with its duration and an open thought with its text. | `Thought` |
| `transcript-tool-reads` | A completed read, a completed search and a completed fetch, each on its own tool row, and a read of `src/parser.rs` in progress. | `parser.rs` |
| `transcript-tool-opened` | A completed command row that is folded, and a completed read row that is opened, with its text content, its location and its raw input. | `fn parse_expr` |
| `transcript-tool-rows` | The story: a tool row for each read, an edit row with its counts, and an execute row of a test run that runs with its last output rows. | `cargo test` |
| `transcript-tool-running` | An execute row in progress with the last 5 rows of its terminal output. | `cargo test` |
| `transcript-tool-failed` | A failed execute row with its exit status and up to 20 rows of output. | `exit 101` |
| `transcript-tool-failed-edit` | In compact detail, a failed edit row with the first rows of its diff, the row `… +N lines · F4 review` and its error text. | `F4 review` |
| `transcript-tool-statuses` | One tool row in each status: pending, in progress, paused, completed, failed, cancelled and stopped. | `Stopped` |
| `transcript-tool-waits` | A tool row that waits for a permission answer. | `waits for you` |
| `transcript-tool-kinds` | One tool row of each other kind: delete, move, other and an unknown kind. | `Move` |
| `transcript-tool-think` | A `think` tool call as a thought, and a `switch_mode` call as a mode switch row. | `plan` |
| `transcript-tool-edit-diff` | In full detail, an edit row with its diff, with word highlights. | `src/parser.rs` |
| `transcript-tool-new-file` | A write of a new file with the fact `new file`. | `new file` |
| `transcript-tool-diff-cases` | In full detail, a diff with no change, a diff that is too large and a diff of a change that did not happen. | `src/parser.rs` |
| `transcript-tool-v2-changes` | In full detail, the changes of a v2 diff: an add, a modify and a move, and the patch. | `src/lexer.rs` |
| `transcript-tool-permission-fact` | A tool row with the fact of a rejected permission. | `Reject` |
| `transcript-tool-content` | In full detail, a tool call with a text block, an image, an audio, a resource link, an embedded text resource, a terminal with no output and an unsupported item. | `unsupported` |
| `transcript-tool-full-detail` | The full detail of a tool call: the input as `key: value` rows, the raw input and the raw output. | `command:` |
| `transcript-media` | An agent message with an image, an audio and a resource link. | `README.md` |
| `transcript-subagent` | A Subagent item with its act row, its count and its duration, and a session message. | `Subagent` |
| `transcript-shell-command` | A `!` command that runs with its output, a command that ended, and a shell program that did not start. | `git status` |
| `transcript-notes` | A note, a warning note, an error note and the note of a request error. | `Warning` |
| `transcript-notices` | An info, a warning and an error notice from the agent. | `Rate limit` |
| `transcript-compaction` | A compaction in progress, a completed compaction with its summary and a failed compaction. | `Compact` |
| `transcript-turn-end` | The turn end row with its time and tokens, a refusal note and a prompt that the agent did not take. | `tokens` |
| `transcript-question-note` | The dim note after a question that the user answered. | `Answered` |
| `transcript-sticky-prompt` | A long session scrolled up: the sticky prompt at the top and the new items row at the end. | `fix the failing parser test` |
| `transcript-full-detail` | The session view in full detail. | `cargo test` |
| `transcript-child-view` | The child view of a subagent with its timeline, and the row of the child view in place of the composer. | `Subagent` |
| `transcript-unsafe-text` | Agent text with invisible characters, a tab and a long line, as the content-safety capability shows them. | `U+200B` |

#### Scenario: Scenes that the change removed
- **WHEN** the gallery command writes the group `transcript`
- **THEN** it writes no scene `transcript-explored` and no scene `transcript-exploring`

#### Scenario: Review row only under a failed edit
- **WHEN** the gallery command writes the group `transcript`
- **THEN** the frame of `transcript-tool-failed-edit` shows `F4 review`
- **AND** no other frame of the group shows `F4 review`
