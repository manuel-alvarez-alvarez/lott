## ADDED Requirements

### Requirement: Scenes of the quiet look
The group `transcript` SHALL also have a scene for each row of the quiet table, with `transcript.detail = "quiet"`.

#### Scenario: Scene table of the quiet look
- **WHEN** the gallery command writes the group `transcript`
- **THEN** it writes a scene for each row of this table, which shows the content of its row

| Id | Content | Text in the frame |
| --- | --- | --- |
| `transcript-quiet-runs` | The story in quiet detail: folded run rows between the messages. | `Ran 1 command` |
| `transcript-quiet-words` | A folded run row with each kind of segment, one tool call that runs and one that failed, at 100 columns. | `explored 4 files, 1 search, 1 running, 1 failed` |
| `transcript-quiet-open` | An opened run row with its child rows, one of them with its full detail. | `cargo test` |
| `transcript-quiet-failed` | A folded run row with a failed command and no open tool call. | `1 failed` |
| `transcript-quiet-waits` | A run row that waits for a permission answer. | `waits for you` |

## MODIFIED Requirements

### Requirement: Base settings
Each scene SHALL have 100 columns, 30 rows, theme `dark`, colour depth `truecolor` and the icon form `unicode`, except a scene of the group `variants`.
Each scene SHALL have compact detail, except where its row gives a different detail.
100 by 30 gives a band and the transcript above it room together, and it fits beside a second frame on a wide screen.
`dark` has fixed RGB colours, so a file looks the same in each terminal. Most viewers have no Nerd Font, so the icons are `unicode`.

#### Scenario: Base heading
- **WHEN** the gallery command runs with no option
- **THEN** the heading of each scene that is not in the group `variants` ends with `· 100x30 · dark · truecolor · unicode`

#### Scenario: Detail of a scene
- **WHEN** the gallery command writes the scenes `transcript-tool-rows` and `transcript-quiet-runs`
- **THEN** the first one shows the tool rows of compact detail and the second one shows run rows
