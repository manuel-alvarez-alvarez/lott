# gallery Specification

## Purpose

The gallery shows each screen state of `lott` as a file of one frame.
Each approach of the look draws the same scenes, so that the user can compare the approaches scene by scene.

## Requirements

### Requirement: Approaches
The directory `gallery/` at the root of the repository SHALL have one directory for each approach of the look.
The approach `current` SHALL be the look that the code of `lott` draws. Its directory `gallery/current/` SHALL be in `.gitignore`, because the code makes it again at each run.
Each other directory of `gallery/` SHALL be a mock approach.

#### Scenario: Current approach is not in git
- **WHEN** the gallery command writes `gallery/current/`
- **THEN** `git check-ignore gallery/current/start-first-screen.ansi` names the file
- **AND** `git status --porcelain` shows no path in `gallery/current/`

### Requirement: Scene files
An approach SHALL have one file `<id>.ansi` for each scene that it shows. The id of a scene SHALL be `<group>-<scene>`, in lowercase kebab-case.
The group SHALL be `start`, `transcript`, `chrome`, `dialogs`, `sheets` or `variants`.
The scene list SHALL be the tables of the requirements `Scenes of the group <group>`.
An approach directory SHALL have no other file.

#### Scenario: One file for each scene
- **WHEN** the gallery command runs with no option
- **THEN** `gallery/current/` has one file `<id>.ansi` for each id of the scene tables
- **AND** it has no other file

### Requirement: Format of a scene file
A scene file SHALL be UTF-8 text. Its first line SHALL be the heading `<id> · <columns>x<rows> · <theme> · <depth> · <icons>`, with no escape sequence.
Then each row of the frame SHALL be one line, the top row first. A line SHALL hold its cells, from column 0 to the last column, with SGR sequences only.
Each line SHALL start with `ESC[0m` and end with `ESC[0m` and a line feed.

#### Scenario: Heading of a scene file
- **WHEN** the gallery command writes the scene `start-first-screen` with the base settings
- **THEN** the first line of its file is `start-first-screen · 100x30 · dark · truecolor · unicode`

#### Scenario: Rows of a frame
- **WHEN** a test reads `gallery/current/start-first-screen.ansi`
- **THEN** the file has 31 lines, each with a line feed at its end
- **AND** each line after the heading starts with `ESC[0m`, ends with `ESC[0m` and has 100 columns of text without its SGR sequences

#### Scenario: Only SGR sequences
- **WHEN** a test reads each scene file of `gallery/current/`
- **THEN** each escape sequence in the file has the form `ESC[` digits and `;` then `m`
- **AND** no control character other than the `ESC` of those sequences and the line feed is in the file

#### Scenario: Cells of the frame
- **WHEN** a test draws the scene `start-first-screen` into a buffer of 100 by 30 with `view_at_time`
- **THEN** the text and the style of each cell of its file are those of the same cell of the buffer

### Requirement: Frames in a row
A `cat` of scene files SHALL show each frame whole, one after the other, in a terminal with as many columns as the widest frame or more.
No style SHALL go on past the end of a line. No line SHALL move the cursor up or to a column.

#### Scenario: Cat of two scenes
- **WHEN** a test joins the files of `transcript-tool-rows` and `dialogs-permission-edit`, as `cat` does, and reads the result in a terminal emulator of 100 by 80
- **THEN** rows 0 to 30 show the heading and the frame of `transcript-tool-rows`
- **AND** rows 31 to 61 show the heading and the frame of `dialogs-permission-edit`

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

### Requirement: Fixed content of the scenes
Each scene SHALL use the agent `Fake Agent`, the directory `~/work/parser` and the wall clock `2026-12-08T10:24:00Z`, with the time zone UTC.
Unless its row says other, a scene SHALL show one story: the user asks the agent to fix a failing parser test.
No scene SHALL read the terminal, the environment or a file of the user. Two runs SHALL write the same bytes.

#### Scenario: Same bytes at each run
- **WHEN** the gallery command runs two times on the same code
- **THEN** each scene file of the second run has the same bytes as in the first run

#### Scenario: No terminal or environment
- **WHEN** the gallery command runs with `COLORTERM`, `TERM`, `TERM_PROGRAM` and `HOME` set to other values
- **THEN** each scene file has the same bytes as with no change to the variables

### Requirement: Still frame of an animation
Each animation SHALL show one still frame: the spinner its first frame, and each elapsed time and duration the value that its scene row gives or `12s`.
A scene SHALL show no state that only shows for a time, unless its row names that state.

#### Scenario: Spinner frame
- **WHEN** the gallery command writes the scene `chrome-busy-turn`
- **THEN** its status row shows the first frame of the spinner and the elapsed time `12s`

### Requirement: Parts that are not scenes
The gallery SHALL show only the cells of the screen.
The screen reader output, the terminal title, the notifications, the bell, the progress report, the clipboard, the cursor shape and the hyperlink sequences SHALL NOT be scenes or parts of a scene file.
A link SHALL show as the text that its cells hold.

#### Scenario: No hyperlink sequence
- **WHEN** the gallery command writes the scene `transcript-agent-markdown`, which has a link
- **THEN** the file holds the text of the link
- **AND** the file holds no `ESC]8` sequence

### Requirement: Gallery command
The recipe `just gallery` SHALL write the approach `current`: each scene of the scene tables, drawn by `view_at_time` from a state that the real model code builds.
Before it writes, it SHALL remove each `.ansi` file in `gallery/current/`. At the end it SHALL print the count of the files and the directory.
The recipe SHALL NOT be a part of `just check`.

#### Scenario: Run of the command
- **WHEN** `gallery/current/` has the file `old.ansi` and the user runs `just gallery`
- **THEN** `gallery/current/` has the scene files and no `old.ansi`
- **AND** the last output line names the count of the files and `gallery/current`

### Requirement: Options of the gallery command
The options `--theme <name>`, `--colors <depth>`, `--icons <form>` and `--size <columns>x<rows>` SHALL replace the base settings of each scene of the groups `start` to `sheets`.
The scenes of the group `variants` SHALL keep their own settings.
A value that is not valid SHALL stop the command with an error that names the option, before it removes or writes a file.

#### Scenario: Full set in another setting
- **WHEN** the user runs `just gallery --theme light --colors 256 --icons nerd --size 120x36`
- **THEN** the heading of each scene of the groups `start` to `sheets` ends with `· 120x36 · light · 256 · nerd`
- **AND** each frame of those scenes has 36 rows of 120 columns

#### Scenario: Variants keep their settings
- **WHEN** the user runs `just gallery --theme light`
- **THEN** the heading of `variants-tool-rows-dark-colorblind` ends with `· 100x30 · dark-colorblind · truecolor · unicode`

#### Scenario: Value that is not valid
- **WHEN** the user runs `just gallery --size 20x5`
- **THEN** the command exits with a status that is not 0 and an error that names `--size`
- **AND** no file in `gallery/current/` changes

#### Scenario: Values of the options
- **WHEN** the user runs `just gallery` with an option value of this table
- **THEN** the command accepts the value

| Option | Values |
| --- | --- |
| `--theme` | `terminal`, `dark`, `light`, `dark-colorblind`, `light-colorblind` |
| `--colors` | `truecolor`, `256`, `16`, `none` |
| `--icons` | `nerd`, `unicode`, `ascii` |
| `--size` | Each size of 40x10 or more |

### Requirement: Each scene draws
A test SHALL draw each scene of the scene tables with its settings.
Each scene SHALL draw with no panic. Its frame SHALL have the size of its heading, and it SHALL hold the text of the column `Text in the frame` of its row.

#### Scenario: Scene table check
- **WHEN** the test draws each scene of the scene tables
- **THEN** each frame has the size of its heading and holds the text of its row

### Requirement: Mock approach
A mock approach SHALL be a directory `gallery/<approach>/` that git tracks, with a name that is not `current`.
It SHALL supply a file for each scene id of the groups `start` to `sheets`, with the same content and the same size as the scene of `current`. It can leave out the group `variants`.
Its files SHALL have the format of a scene file. A mock approach can differ from `current` only in the look.

#### Scenario: Files of a mock approach
- **WHEN** a mock approach `gallery/<approach>/` is in the repository
- **THEN** it has a file for each scene id of the groups `start` to `sheets`, and each heading has the size of that scene in `current`

### Requirement: Scenes of the group start
The group `start` SHALL show the first screen in each state of the connection and the session setup, and the screen that is too small.

#### Scenario: Scene table of the group start
- **WHEN** the gallery command writes the group `start`
- **THEN** it writes a scene for each row of this table, which shows the content of its row

| Id | Content | Text in the frame |
| --- | --- | --- |
| `start-first-screen` | The first screen of a connected agent with an empty session: the title row with the version, the agent and the directory, the welcome text and the hints. | `Connected` |
| `start-connecting` | The first screen while the agent process starts. | `Connecting` |
| `start-package-start` | The first screen while a registry agent downloads, with the size that it has. | `Downloading` |
| `start-install-failed` | The first screen after the install of a registry agent failed, with the cause. | `Could not install` |
| `start-connect-failed` | The first screen after the agent failed to start: the kind of the failure, the hints and the agent error output. | `Agent error output:` |
| `start-starting-session` | The first screen while the first session starts. | `Starting session` |
| `start-session-failed` | The first screen after the first session failed to start, with the error. | `Session failed` |
| `start-no-sessions` | The first screen of an agent that offers no sessions. | `The agent offers no sessions` |
| `start-login-needed` | The first screen with the note that the agent needs a login. | `login` |
| `start-loading-session` | The screen while a stored session loads. | `Loading session` |
| `start-empty-child` | The child view of a subagent with no item yet, with the row of the child view in place of the composer. | `Subagent` |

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

### Requirement: Scenes of the quiet look
The group `transcript` SHALL also have a scene for each row of the quiet table, with `transcript.detail = "quiet"`.

#### Scenario: Scene table of the quiet look
- **WHEN** the gallery command writes the group `transcript`
- **THEN** it writes a scene for each row of this table, which shows the content of its row

| Id | Content | Text in the frame |
| --- | --- | --- |
| `transcript-quiet-runs` | The story in quiet detail: folded run rows between the messages. | `Ran 1 command` |
| `transcript-quiet-words` | A folded run row with the tool calls of the scenario `All segments` of `tool-calls`, at 100 columns. | `explored 4 files, 1 search, 1 running, 1 failed` |
| `transcript-quiet-open` | An opened run row with its child rows, one of them with its full detail. | `cargo test` |
| `transcript-quiet-failed` | A folded run row with a failed command and no open tool call. | `1 failed` |
| `transcript-quiet-waits` | A run row that waits for a permission answer. | `waits for you` |

### Requirement: Scenes of the group chrome
The group `chrome` SHALL show the live area, the composer, the popups and the footer in each state that they draw.

#### Scenario: Scene table of the group chrome
- **WHEN** the gallery command writes the group `chrome`
- **THEN** it writes a scene for each row of this table, which shows the content of its row

| Id | Content | Text in the frame |
| --- | --- | --- |
| `chrome-busy-turn` | A busy turn: the status row with the spinner, the act, the elapsed time, a draft and the footer. | `12s` |
| `chrome-plan-items` | The plan row of an items plan with entry marks and priorities. | `Fix the parser` |
| `chrome-plan-open` | The open form of a plan with more entries than room. | `Plan 3/12` |
| `chrome-plan-markdown` | The plan row of a Markdown plan. | `Plan` |
| `chrome-subagents-row` | The subagents row and the background work row. | `Subagent` |
| `chrome-queue` | Queue rows: a prompt that sends, three queued prompts and the row of more prompts. | `queued` |
| `chrome-queue-paused` | A paused queue with its hint. | `Queue paused` |
| `chrome-composer-placeholder` | An empty composer with the placeholder. | `Write a request` |
| `chrome-composer-suggestion` | An empty composer with a prompt suggestion. | `Run the tests` |
| `chrome-composer-draft` | A draft of more lines than the composer, with a paste chip, a mention chip, an image chip and a shell chip. | `Pasted` |
| `chrome-composer-not-ready` | A composer with the reason that the session takes no prompt. | `session` |
| `chrome-shell-mode` | The composer in shell mode, with its border label and border colour. | `shell` |
| `chrome-vim-normal` | The composer in the vim normal mode, with its mode label. | `NORMAL` |
| `chrome-vim-visual` | The composer in the vim visual mode with a selection. | `VISUAL` |
| `chrome-slash-list` | The slash list popup with client and agent commands. | `/web` |
| `chrome-mention-list` | The mention popup with matches of the query. | `src/parser.rs` |
| `chrome-mention-no-match` | The mention popup with a query that has no match. | `No file matches` |
| `chrome-footer-items` | The footer with the option items, the context, the cost, the sessions and the tokens. | `Fake Agent` |
| `chrome-footer-pending` | The footer with a pending value and a context warning. | `%` |
| `chrome-footer-message` | The footer with a message in place of the hints. | `No image in the clipboard` |
| `chrome-quit-hint` | The footer after one `Ctrl+C`. | `Ctrl+C again to quit` |
| `chrome-session-marks` | The footer of a session list item with more live sessions: one that works, one that waits and one with unread items. | `Sessions` |

### Requirement: Scenes of the group dialogs
The group `dialogs` SHALL show each dialog band and the note of the composer row under a band.

#### Scenario: Scene table of the group dialogs
- **WHEN** the gallery command writes the group `dialogs`
- **THEN** it writes a scene for each row of this table, which shows the content of its row

| Id | Content | Text in the frame |
| --- | --- | --- |
| `dialogs-permission-edit` | The permission band of an edit with its diff, its options and the selected option. | `Permission · Edit src/parser.rs` |
| `dialogs-permission-execute` | The permission band of a command, with its locations. | `cargo test` |
| `dialogs-permission-queue` | A permission band with a second request that waits, as the position fact shows. | `1 of 2` |
| `dialogs-permission-no-option` | A permission request with no option. | `Permission` |
| `dialogs-permission-full` | The full view of a permission request. | `Edit src/parser.rs` |
| `dialogs-permission-aside` | The composer note while the user puts a permission request aside. | `Permission` |
| `dialogs-question-form` | A form question with a text field, a choice field and a boolean field, and the focus on the choice. | `Question` |
| `dialogs-question-errors` | A form question after a submit that failed the checks. | `required` |
| `dialogs-question-url` | A URL question with its host and buttons. | `example.com` |
| `dialogs-question-unsupported` | A question that `lott` cannot show. | `Question` |
| `dialogs-quit` | The quit confirmation with two sessions that still work. | `Quit` |
| `dialogs-restart` | The restart confirmation. | `Restart` |
| `dialogs-consent` | The consent of a registry agent with its lines. | `Fake Agent` |
| `dialogs-update-choice` | The update choice of an installed registry agent, with the row `Update` selected. | `Update available` |
| `dialogs-login-command` | The confirmation of a login command with its command line and a risky environment entry. | `login` |
| `dialogs-logout` | The logout confirmation. | `Log out` |
| `dialogs-close-session` | The confirmation of the close of a busy session. | `Close this session? It still works.` |
| `dialogs-delete-session` | The confirmation of the delete of a stored session. | `Delete` |
| `dialogs-archive-session` | The confirmation of the archive of a live session. | `Archive` |
| `dialogs-rename` | The rename input with a title. | `Rename` |

### Requirement: Scenes of the group sheets
The group `sheets` SHALL show each overlay as a sheet, with the main states of its rows.

#### Scenario: Scene table of the group sheets
- **WHEN** the gallery command writes the group `sheets`
- **THEN** it writes a scene for each row of this table, which shows the content of its row

| Id | Content | Text in the frame |
| --- | --- | --- |
| `sheets-transcript-viewer` | The transcript viewer with a selected tool row and its hints. | `cargo test` |
| `sheets-viewer-search` | The search input of the viewer with matches and the current match. | `parse` |
| `sheets-viewer-fork` | The transcript viewer with an agent message that has the fork fact `fork after` and a tool row that has the fork fact `fork before`. | `fork before` |
| `sheets-viewer-no-match` | The search of the viewer with no match. | `No match` |
| `sheets-session-list` | The session list with live and stored rows, their marks, their times and their second rows. | `Sessions` |
| `sheets-session-list-filter` | The session list with a filter in the composer row. | `parser` |
| `sheets-session-list-archived` | The session list in the scope `Archived`. | `Archived` |
| `sheets-session-list-local` | The session list from the local index. | `Sessions` |
| `sheets-session-list-failed` | The session list after its request failed. | `Sessions` |
| `sheets-history-search` | The history search with matches. | `cargo` |
| `sheets-palette` | The command palette with its groups. | `Commands` |
| `sheets-palette-filter` | The command palette with the filter `ses`. | `ses` |
| `sheets-help` | The help with the keys of each group. | `Keys` |
| `sheets-agent-picker` | The agent picker with a ready agent, an installed agent with its mark and the version cell `0.12.0 → 0.13.0`, an agent that needs an install and an agent that cannot run here. | `0.12.0 → 0.13.0` |
| `sheets-agent-picker-loading` | The agent picker during the registry index request. | `Agents` |
| `sheets-config-list` | The config option list. | `Options` |
| `sheets-value-picker` | The value picker of the model, with the thought level. | `Model` |
| `sheets-theme-picker` | The theme picker. | `Theme` |
| `sheets-queue` | The queue overlay with three prompts. | `Queue` |
| `sheets-plan-view` | The plan view of an items plan. | `Plan` |
| `sheets-plan-view-markdown` | The plan view of a Markdown plan with its path. | `PLAN.md` |
| `sheets-login` | The login view with two methods. | `Login` |
| `sheets-review` | The diff review: the file list, the diff of the selected file, the line cursor and a comment. | `src/parser.rs` |
| `sheets-review-comment` | The diff review with the comment input open. | `Comment` |
| `sheets-review-empty` | The diff review with no change. | `Review` |
| `sheets-subagent-list` | The subagent list with a working and a finished child session. | `Subagents` |
| `sheets-protocol-log` | The protocol log with requests, responses, notifications and an invalid line. | `session/prompt` |
| `sheets-protocol-log-detail` | The detail of one message of the protocol log. | `session/prompt` |
| `sheets-error-output` | The section of the agent error output. | `Agent error output` |
| `sheets-status` | The status view with its headings, the capability lines and the MCP servers. | `Status` |
| `sheets-providers` | The provider sheet with an enabled, a disabled and a required provider. | `disabled` |

### Requirement: Scenes of the group variants
The group `variants` SHALL draw the scenes `transcript-tool-rows`, `dialogs-permission-edit`, `chrome-busy-turn` and `sheets-palette` once for each variant of the variant table. Each variant changes one base setting.
The id SHALL be `variants-<scene>-<variant>`, with `<scene>` the id without its group. The group SHALL also have the scene `variants-too-small`.

#### Scenario: Variant table
- **WHEN** the gallery command writes the group `variants`
- **THEN** it writes each of the four scenes once for each row of this table, with the setting of its row and the base value of each other setting

| Variant | Setting |
| --- | --- |
| `terminal` | Theme `terminal`, with no colour report from a terminal |
| `light` | Theme `light` |
| `dark-colorblind` | Theme `dark-colorblind` |
| `light-colorblind` | Theme `light-colorblind` |
| `256` | Colour depth `256` |
| `16` | Colour depth `16` |
| `none` | Colour depth `none` |
| `nerd` | Icon form `nerd` |
| `ascii` | `ui.ascii` true, so the icon form `ascii` |
| `40x10` | Size 40 by 10, the smallest screen |
| `120x36` | Size 120 by 36 |

#### Scenario: Screen that is too small
- **WHEN** the gallery command writes the scene `variants-too-small`
- **THEN** its heading is `variants-too-small · 39x9 · dark · truecolor · unicode`
- **AND** its frame has the one line `Terminal too small`
