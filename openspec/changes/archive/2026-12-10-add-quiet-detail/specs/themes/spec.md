## MODIFIED Requirements

### Requirement: Colour roles
Each colour and each text style that `lott` draws SHALL come from one role of the role table.
The one exception SHALL be the colour sequences that the capability `content-safety` keeps in command output.
A theme SHALL give each role one colour and zero or more styles. The styles SHALL be `bold`, `dim`, `italic`, `underline` and `reverse`.

#### Scenario: Role table
- **WHEN** `lott` draws a part of the screen
- **THEN** its colour is the colour of a role of this table, used for the meaning of the row

| Role | Meaning |
| --- | --- |
| `text` | Normal text |
| `text_dim` | Text of less weight: hints, times, facts and folded lines |
| `accent` | The marks of the active part: the spinner, the selection bar, the headings of a sheet and the running count of a run row |
| `user` | The text and the icon of a user message, and the key of a hint |
| `user_background` | The plane of a user message and of a queued prompt |
| `agent` | The text of an agent message |
| `thought` | The text and the icon of a thought |
| `success` | A good result, such as a completed tool call |
| `warning` | A state that needs care, such as a warning notice, a warning note or a high context use |
| `error` | A failure, such as a failed tool call or an error note |
| `info` | A neutral notice or an information note |
| `border` | A rule of a region that does not have the keys |
| `border_focus` | The rule, the icon and the send icon of the composer while it has the keys |
| `selection_background` | The background of the selected row or of selected text |
| `selection_text` | The text of the selected row or of selected text |
| `match_background` | The background of a search match |
| `match_current_background` | The background of the current search match |
| `diff_added` | The text of an added line |
| `diff_removed` | The text of a removed line |
| `diff_added_background` | The background of an added line |
| `diff_removed_background` | The background of a removed line |
| `diff_added_word_background` | The background of the added words of a changed line |
| `diff_removed_word_background` | The background of the removed words of a changed line |
| `diff_context` | The text of a diff line without a change |
| `mode_default` | The mode name while the session has its default mode |
| `mode_other` | The mode name while the session has a different mode |
| `shell` | A shell command of the user and its mark |
| `code_background` | The background of a code block |
| `link` | A link |
| `syntax_keyword` | A keyword in code |
| `syntax_string` | A string in code |
| `syntax_comment` | A comment in code |
| `syntax_number` | A number in code |
| `syntax_type` | A type name in code |
| `syntax_function` | A function name in code |
| `syntax_constant` | A constant in code |
| `syntax_operator` | An operator in code |
| `syntax_punctuation` | Punctuation in code |
| `canvas_background` | The base plane that `lott` paints under each cell |
| `thought_background` | The card of a shown thought |
| `attention` | The bar, the icon and the option keys of a request, and the row of a tool call that waits for the user |
| `attention_background` | The band of a request |
| `avatar` | The agent icon |
| `gutter` | A gutter icon that has no role of its own, such as the kind icon of a tool row |
| `tool_text` | The title and the facts of a tool row, the words of an Explored row and the words of a run row |

#### Scenario: Custom colour reaches the screen
- **WHEN** a custom theme sets `error = "#ff00ff"` and a tool call fails
- **THEN** the status icon of the tool call has the colour `#ff00ff`
