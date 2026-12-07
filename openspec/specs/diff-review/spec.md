# diff-review Specification

## Purpose

The diff-review capability shows the file changes that the agent reported in a session. The user writes line comments there, and the comments become text of the next prompt.

## Requirements

### Requirement: Review overlay
The action `diff.review` SHALL open the diff review for the visible session.
The review SHALL be an overlay with the `review` context.
With no visible session, `diff.review` SHALL NOT be available, with the reason `There is no session`.

#### Scenario: Open the review
- **WHEN** a session is visible and the user presses `F4`
- **THEN** the review overlay is open
- **AND** the keys of the `review` context apply

#### Scenario: Open the review by its slash name
- **WHEN** a session is visible and the user sends the draft `/diff`
- **THEN** the review overlay is open
- **AND** no prompt goes to the agent

#### Scenario: No session
- **WHEN** no session is visible and the user presses `F4`
- **THEN** the footer shows `There is no session`
- **AND** no overlay opens

### Requirement: Review header
The title rule of the review sheet SHALL show the title `Changes that the agent reported` and, as its fact, the number of rows of the file list.
The number SHALL show as `<N> files`, or as `1 file` for one row.
The second row SHALL show the dim help text `lott does not read your files`, from column 4.

#### Scenario: Header for three files
- **WHEN** the review has three rows in its file list
- **THEN** the first row of the overlay shows `Changes that the agent reported` and `3 files`
- **AND** the second row shows `lott does not read your files`

#### Scenario: Header for one file
- **WHEN** the review has one row in its file list
- **THEN** the first row of the overlay shows `1 file`

### Requirement: Reported changes only
The review SHALL build its content only from the tool calls in the timeline of the session.
`lott` MUST NOT read a file of the user or the version control system for the review.

#### Scenario: File on the disk is different
- **WHEN** a completed tool call has a `diff` with `newText` `a = 2`, and the user then changes that file on the disk to `a = 3`
- **THEN** the review shows `a = 2` as the current text
- **AND** the review does not show `a = 3`

### Requirement: Tool calls that count
A change SHALL count only when its tool call has the status `completed` and has `diff` content.
A tool call that is pending, in progress, failed, cancelled or stopped SHALL NOT count.
A tool call for which the user selected a reject option SHALL NOT count.
The review SHALL always follow the current state of the timeline.

#### Scenario: Completed and failed tool calls
- **WHEN** the tool call `t1` with a `diff` for `/work/app/a.rs` is `completed`, and the tool call `t2` with a `diff` for `/work/app/b.rs` is `failed`
- **THEN** the file list has a row for `a.rs`
- **AND** the file list has no row for `b.rs`

#### Scenario: Tool call that is not final
- **WHEN** the tool call `t1` has a `diff` for `/work/app/a.rs` and the status `in_progress`
- **THEN** the review shows `The agent reported no file change`

#### Scenario: Stopped tool call
- **WHEN** a turn ends while the tool call `t1` with a `diff` is `in_progress`, and `t1` gets the local status `stopped`
- **THEN** the file list has no row for the path of `t1`

### Requirement: Base and current text
For each path, the review SHALL take the diffs that count, in the order of the timeline.
The base text SHALL be the `oldText` of the first diff. An absent or null `oldText` means that the file did not exist.
The current text SHALL be the `newText` of the last diff.
The review SHALL show one diff for the path: from the base text to the current text.

#### Scenario: Two edits of one file
- **WHEN** `t1` changes `/work/app/a.rs` from `one` to `two`, and the later `t2` changes it from `two` to `three`
- **THEN** the review has one row for `a.rs`
- **AND** its diff removes the line `one` and adds the line `three`

#### Scenario: Texts that do not join
- **WHEN** `t1` has `oldText` `one` and `newText` `two` for a path, and the later `t2` has `oldText` `other` and `newText` `three`
- **THEN** the diff of the path removes the line `one` and adds the line `three`

### Requirement: File list
The top of the review SHALL have a file list with one row for each path.
The order SHALL be the order of the first changes in the timeline.
A row SHALL show a status letter, the path and the counts `+<A> -<R>` of the added and removed lines.
The status letter SHALL be `A` when the base has no file, and `M` in each other case.
A path whose base text and current text are equal SHALL be left out.

#### Scenario: New file and changed file
- **WHEN** `t1` reports the new file `/work/app/new.rs` with 3 lines, and `t2` changes one line of `/work/app/old.rs`
- **THEN** the file list has the rows `A new.rs +3 -0` and `M old.rs +1 -1`, in this order

#### Scenario: Change that the agent took back
- **WHEN** `t1` changes `/work/app/a.rs` from `one` to `two`, and `t2` changes it from `two` to `one`
- **THEN** the file list has no row for `a.rs`

### Requirement: Paths in the review
A path inside the directory of the session SHALL show relative to that directory.
Each other path SHALL show as the agent gave it.
A path that is wider than its row SHALL show cut at its start, with `…` (ASCII `...`) first.

#### Scenario: Path inside and outside the session directory
- **WHEN** the session directory is `/work/app`, and the agent reports changes of `/work/app/src/main.rs` and `/etc/hosts`
- **THEN** the file list shows `src/main.rs` and `/etc/hosts`

#### Scenario: Long path on a narrow screen
- **WHEN** the screen has 40 columns and a row has a path of 80 characters that ends with `/config.toml`
- **THEN** the row shows the status letter, `…`, the end of the path and the counts

### Requirement: Size of the file list
The file list SHALL take at most one third of the rows of the overlay, and at least one row.
A longer list SHALL scroll and SHALL keep the selected row in view.
The selected row SHALL be a selected row of the `app-shell` capability: the bar `▌` (ASCII `|`) in column 0, and the roles `selection_background` and `selection_text`.

#### Scenario: Many files
- **WHEN** the overlay has 30 rows and the review has 25 files
- **THEN** the file list shows 10 rows
- **AND** the row of the selected file is one of them

#### Scenario: Selected file
- **WHEN** the file list has two rows and the second row is selected
- **THEN** the second row has `▌` in column 0
- **AND** the first row has no bar

### Requirement: Review with no change
When no change counts, the review SHALL show the one line `The agent reported no file change` below the header.
The actions of the review that need a file SHALL then do nothing.

#### Scenario: Session with no diff
- **WHEN** the session has no tool call with `diff` content and the user presses `F4`
- **THEN** the review shows `The agent reported no file change`
- **AND** the header shows `0 files`

### Requirement: Diff of the selected file
Below the file list, the review SHALL show the diff of the selected file.
The diff SHALL have the look of a diff of the `tool-calls` capability: unified, 3 context lines, colours, word marks, and the old and the new number of each line.
A removed line SHALL show its number in the base text. An added line SHALL show its number in the current text. A context line SHALL show the two numbers.

#### Scenario: Line numbers of the two sides
- **WHEN** the base text has the lines `a`, `b`, `c` and the current text has the lines `a`, `x`, `c`
- **THEN** the diff shows the removed line `b` with the old number 2
- **AND** the diff shows the added line `x` with the new number 2 and the context line `c` with the numbers 3 and 3

### Requirement: Large diff
The review SHALL show each line of a diff. It MUST NOT cut a diff at a line limit.
A diff that is taller than its region SHALL scroll.

#### Scenario: Diff of 5000 lines
- **WHEN** the selected file has a diff of 5000 added lines and the user runs `review.half_down` until the end
- **THEN** the review shows the added line 5000

### Requirement: Line cursor
The diff SHALL have a line cursor: the bar `▌` (ASCII `|`) in column 0 of one line, with the role `accent`.
The cursor SHALL go only to added, removed and context lines. It SHALL skip hunk headers and patch header lines.
`review.down` and `review.up` SHALL move the cursor by one line. `review.half_down` and `review.half_up` SHALL move the view and the cursor by half of the diff rows.
The view SHALL scroll to keep the cursor in view. At the first and the last line, the cursor SHALL stop.

#### Scenario: Move down over a hunk header
- **WHEN** the cursor is on the last line of the first hunk and the user presses `j`
- **THEN** the cursor is on the first line of the second hunk

#### Scenario: Last line
- **WHEN** the cursor is on the last line of the diff and the user presses `j`
- **THEN** the cursor does not move

### Requirement: Movement between hunks
`review.next_hunk` SHALL move the cursor to the first line of the next hunk of the file.
`review.previous_hunk` SHALL move the cursor to the first line of the hunk before.
In the last hunk, `review.next_hunk` SHALL do nothing. In the first hunk, `review.previous_hunk` SHALL do nothing.

#### Scenario: Next hunk
- **WHEN** the diff has two hunks, the cursor is in the first hunk and the user presses `]`
- **THEN** the cursor is on the first line of the second hunk

#### Scenario: No next hunk
- **WHEN** the diff has two hunks, the cursor is in the second hunk and the user presses `]`
- **THEN** the cursor does not move

### Requirement: Movement between files
`review.next_file` SHALL select the next row of the file list. After the last row it SHALL select the first row.
`review.previous_file` SHALL select the row before. Before the first row it SHALL select the last row.
The line cursor SHALL then be on the first added or removed line of the new file.

#### Scenario: Wrap at the last file
- **WHEN** the file list has `a.rs` and `b.rs`, `b.rs` is selected and the user presses `n`
- **THEN** `a.rs` is selected
- **AND** the review shows the diff of `a.rs`

#### Scenario: Wrap at the first file
- **WHEN** the file list has `a.rs` and `b.rs`, `a.rs` is selected and the user presses `p`
- **THEN** `b.rs` is selected

### Requirement: Changes of ACP v2
A change of ACP v2 that has a patch or no text SHALL NOT merge with other changes.
The file list SHALL have one row for each such change of each tool call that counts.
The row SHALL show the form of the operation table and no line counts.

#### Scenario: Operation table
- **WHEN** a completed tool call has a `diff` with a change of an operation of this table
- **THEN** the file list has a row of the form of its row

| Operation | Row |
| --- | --- |
| `add` | `A <path>` |
| `modify` | `M <path>` |
| `delete` | `delete <path>` |
| `move` | `move <old path> → <path>` (ASCII `->`) |
| `copy` | `copy <old path> → <path>` (ASCII `->`) |
| Each other operation | The operation as the agent gave it, and `<path>` |

#### Scenario: Two tool calls for one path
- **WHEN** two completed tool calls each have a `modify` change with a `git_patch` for `/work/app/a.rs`
- **THEN** the file list has two rows `M a.rs`

### Requirement: Text of a change of ACP v2
For a patch of the format `git_patch`, the review SHALL show the patch text of the agent, with diff colours.
When the patch has `diff --git` lines, the review SHALL show only the section for the path of the row.
For a patch of a different format, the review SHALL show `Patch format <name> is not shown`.
For a change with no patch, the review SHALL show `No text for this change`.

#### Scenario: Patch of one tool call
- **WHEN** the selected row is a `modify` change whose `git_patch` adds the line `x = 1`
- **THEN** the review shows the added line `x = 1`

#### Scenario: Change with no text
- **WHEN** the selected row is a `delete` change of `/work/app/old.rs` with no patch
- **THEN** the row shows `delete old.rs`
- **AND** the review shows `No text for this change`

#### Scenario: Unknown patch format
- **WHEN** the selected row has a patch with the format `fancy`
- **THEN** the review shows `Patch format fancy is not shown`

### Requirement: Comment input
`review.comment` SHALL open a text input below the cursor line.
The input SHALL grow with its text up to 5 rows and SHALL then scroll. Five rows leave the commented line in view on the smallest screen.
`Enter` SHALL save the comment. `Ctrl+J` SHALL add a line break. `Esc` SHALL close the input and keep the earlier state.
While the input is open, a key that makes a character SHALL go into the text. No `review` action SHALL then run.

#### Scenario: Write a comment
- **WHEN** the cursor is on the added line `let port = 8080;`, and the user presses `c`, types `Read it from the config` and presses `Enter`
- **THEN** the line has a comment with the text `Read it from the config`
- **AND** the input is closed

#### Scenario: Letters in the input
- **WHEN** the input is open and the user types `quit soon`
- **THEN** the text of the input is `quit soon`
- **AND** the review stays open

#### Scenario: Cancel the input
- **WHEN** the input is open with the text `half`, and the user presses `Esc`
- **THEN** the line has no comment
- **AND** the review stays open

#### Scenario: Comment of two lines
- **WHEN** the input is open, and the user types `one`, presses `Ctrl+J`, types `two` and presses `Enter`
- **THEN** the comment has the two lines `one` and `two`

### Requirement: Editing in the comment input
In the comment input, the `edit.` actions of the `composer` context SHALL work with their keys.
A paste SHALL insert its cleaned text and SHALL make no chip.
The vim mode SHALL NOT apply to the input.

#### Scenario: Delete a word in the input
- **WHEN** the text of the input is `one two` and the user presses `Ctrl+W`
- **THEN** the text of the input is `one ` with a space at the end

### Requirement: Comment on a line
Each line SHALL have at most one comment.
A line with a comment SHALL show the mark `▎` (ASCII `|`). The comment text SHALL show below the line.
`review.comment` on such a line SHALL open the input with the text of the comment.
A save of a text that is empty or only white space SHALL remove the comment.

#### Scenario: Comment shows below its line
- **WHEN** the line `let port = 8080;` has the comment `Read it from the config`
- **THEN** the line shows the mark `▎`
- **AND** the row below it shows `Read it from the config`

#### Scenario: Change a comment
- **WHEN** the cursor line has the comment `old`, and the user presses `Enter`, changes the text to `new` and presses `Enter`
- **THEN** the line has the one comment `new`

#### Scenario: Save an empty text
- **WHEN** the cursor line has the comment `old`, and the user presses `c`, deletes all the text and presses `Enter`
- **THEN** the line has no comment

### Requirement: Delete a comment
`review.delete_comment` SHALL remove the comment of the cursor line.
On a line with no comment it SHALL do nothing.

#### Scenario: Remove a comment
- **WHEN** the cursor line has a comment and the user presses `d`
- **THEN** the line has no comment and no mark

#### Scenario: Line with no comment
- **WHEN** the cursor line has no comment and the user presses `d`
- **THEN** nothing changes

### Requirement: Anchor of a comment
A comment SHALL keep four facts: the path, the side, the line number and the text of the line.
For an added line and a context line, the side SHALL be the current text. For a removed line, the side SHALL be the base text.
In a `git_patch`, the line numbers SHALL come from the hunk headers.

#### Scenario: Comment on a removed line
- **WHEN** the user writes a comment on the removed line `old_call();`, which is line 30 of the base text
- **THEN** the comment has the side base, the line number 30 and the line text `old_call();`

### Requirement: Lines that take no comment
A header line of a patch is a line outside each hunk, such as `diff --git`, `index`, `---` and `+++`. It SHALL show dim. The line cursor never reaches it, so it takes no comment.
A row with no shown text SHALL take no comment.
On such a row, `review.comment` SHALL show the footer message `No comment on this line`.

#### Scenario: Header line of a patch
- **WHEN** the selected row has a `git_patch` with the lines `diff --git a/a.rs b/a.rs`, `--- a/a.rs`, `+++ b/a.rs` and one hunk, the cursor is on the first line of the hunk, and the user presses `k`
- **THEN** the review shows `diff --git a/a.rs b/a.rs` as dim text
- **AND** the cursor stays on the first line of the hunk

#### Scenario: Change with no text
- **WHEN** the selected row is a `delete` change with no patch and the user presses `c`
- **THEN** the footer shows `No comment on this line`
- **AND** no input opens

### Requirement: Life of the comments
The comments SHALL stay while their session is live, also after `review.close`.
`lott` MUST NOT write the comments to a file.
The comments SHALL go when their session closes and when `lott` exits.

#### Scenario: Comments across a close of the review
- **WHEN** the user writes a comment, presses `q` and then presses `F4`
- **THEN** the review shows the comment on its line

### Requirement: Outdated comments
When the diff of a path changes, `lott` SHALL look in the new diff for the line of each comment.
A comment SHALL stay when a line has the same side, number and text.
In each other case the comment SHALL become outdated and SHALL keep its old line number and line text.
Outdated comments SHALL show below the diff of their file. Each one SHALL show the label `outdated`, the old line number and the old line text.
The line cursor SHALL reach them.

#### Scenario: Line that stays
- **WHEN** the line 12 `let port = 8080;` has a comment, and a new tool call changes only line 40 of that file
- **THEN** the comment stays on line 12

#### Scenario: Line that changes
- **WHEN** the line 12 `let port = 8080;` has a comment, and a new tool call changes line 12 to `let port = cfg.port;`
- **THEN** the comment shows below the diff with `outdated`, `12` and `let port = 8080;`

### Requirement: Path with comments stays
A path that has a comment SHALL stay in the file list, also when it has no change that counts.
The review SHALL then show `No change` in place of its diff, and the outdated comments below.

#### Scenario: Agent takes back a commented change
- **WHEN** `a.rs` has a comment, and a new tool call makes the current text of `a.rs` equal to its base text
- **THEN** the file list has a row for `a.rs`
- **AND** the review shows `No change` and the comment with `outdated`

### Requirement: Submit of the comments
`review.submit` SHALL build one text from all comments of the session. It SHALL add that text at the end of the draft of that session.
When the draft has text, one empty line SHALL be between the old text and the new text.
`lott` SHALL then close the review and remove the submitted comments. The composer SHALL get the keys, with the cursor at the end.
`lott` MUST NOT send the draft. The user sends it.

#### Scenario: Submit into an empty draft
- **WHEN** the review has one comment and the user presses `s`
- **THEN** the review is closed and the draft starts with `Review comments:`
- **AND** no prompt goes to the agent

#### Scenario: Submit into a draft with text
- **WHEN** the draft is `Please fix these.`, the review has one comment and the user presses `s`
- **THEN** the draft has the line `Please fix these.`, an empty line, and then the line `Review comments:`

#### Scenario: Comments after a submit
- **WHEN** the user presses `s` in a review with two comments, and then presses `F4`
- **THEN** the review shows no comment

### Requirement: Text of the submitted comments
The text SHALL start with the line `Review comments:` and one empty line.
Each comment SHALL be three parts: the line `<path>:<line number>`, the line `> ` with the text of the line, and the comment text.
For a comment on a removed line, the first part SHALL end with ` (removed line)`.
One empty line SHALL be between two comments. The path SHALL be the path that the file list shows.

#### Scenario: One comment
- **WHEN** the line 12 `let port = 8080;` of `src/main.rs` has the comment `Read it from the config`, and the user presses `s`
- **THEN** the draft has these lines in order: `Review comments:`, an empty line, `src/main.rs:12`, `> let port = 8080;`, `Read it from the config`

#### Scenario: Comment on a removed line
- **WHEN** the removed line 30 `old_call();` of `src/main.rs` has the comment `Why?`, and the user presses `s`
- **THEN** the draft has the lines `src/main.rs:30 (removed line)`, `> old_call();` and `Why?`

#### Scenario: Outdated comment
- **WHEN** an outdated comment `Use the config` has the old line 12 `let port = 8080;` of `src/main.rs`, and the user presses `s`
- **THEN** the draft has the lines `src/main.rs:12`, `> let port = 8080;` and `Use the config`

### Requirement: Order of the submitted comments
The comments SHALL be in the order of the file list.
In one file, the comments SHALL be in the order of the lines of the diff. The outdated comments of the file SHALL come after them, by line number.

#### Scenario: Comments in two files
- **WHEN** the file list has `a.rs` and then `b.rs`, the user writes a comment in `b.rs` and then two comments in `a.rs`, and presses `s`
- **THEN** the draft has the two comments of `a.rs` in line order and then the comment of `b.rs`

### Requirement: Submit with no comment
With no comment in the session, `review.submit` SHALL change nothing and SHALL keep the review open.
The footer SHALL then show `No comment to submit`.

#### Scenario: Nothing to submit
- **WHEN** the review has no comment, the draft is `abc` and the user presses `s`
- **THEN** the footer shows `No comment to submit`
- **AND** the draft is `abc`

### Requirement: Live update of the review
While the review is open, each change of the timeline that changes the reported changes SHALL show at once.
The selected path SHALL stay selected.
The line cursor SHALL stay on its line when the new diff has that line. If not, it SHALL go to the nearest line.

#### Scenario: Tool call completes while the review is open
- **WHEN** the review shows `b.rs` as the selected file, and a tool call with a `diff` for `/work/app/c.rs` becomes `completed`
- **THEN** the file list has a new row for `c.rs`
- **AND** `b.rs` is still the selected file

### Requirement: Copy of a diff
The action `review.copy` SHALL have the key `y` in the `review` context.
It SHALL copy the diff of the selected file as unified diff text: the line `--- <path>`, the line `+++ <path>` and the hunks.
For a new file, the first line SHALL be `--- /dev/null`. For a change of ACP v2, the text SHALL be the shown patch text.
The footer SHALL show `Copied N lines`. With no text to copy, it SHALL show `No text to copy`.

#### Scenario: Copy a changed file
- **WHEN** the selected file is `src/main.rs` with one hunk that removes `one` and adds `two`, and the user presses `y`
- **THEN** the clipboard text starts with the lines `--- src/main.rs` and `+++ src/main.rs`
- **AND** it has a hunk header that starts with `@@`, the line `-one` and the line `+two`
- **AND** the footer shows the number of copied lines

#### Scenario: Copy a change with no text
- **WHEN** the selected row is a `delete` change with no patch and the user presses `y`
- **THEN** the footer shows `No text to copy`

### Requirement: Review of a child session
In a child view, `diff.review` SHALL show the changes of the child session only.
The review of a parent session SHALL NOT show the changes of its child sessions.
In the review of a child session, `review.comment` and `review.submit` SHALL NOT be available, with the reason `Not possible for a subagent`.

#### Scenario: Changes of a child
- **WHEN** a child session reported a change of `c.rs`, its parent reported a change of `p.rs`, and the user presses `F4` in the child view
- **THEN** the file list has a row for `c.rs` and no row for `p.rs`

#### Scenario: Comment in a child review
- **WHEN** the review of a child session is open and the user presses `c`
- **THEN** the footer shows `Not possible for a subagent`
- **AND** no input opens

### Requirement: Review of a loaded session
The review of a loaded session SHALL use the tool calls of the replay as it uses live tool calls.
A loaded session SHALL start with no comment.

#### Scenario: Replay with a diff
- **WHEN** the user opens a stored session, and the replay has a `completed` tool call with a `diff` for `/work/app/a.rs`
- **THEN** the review of that session has a row for `a.rs`

### Requirement: Close and open again
`review.close` SHALL close the review and SHALL keep the comments.
The first time, the review SHALL open with the first row selected. Later it SHALL open with the path of the last close, when the list still has it.
When the visible session changes while the review is open, the review SHALL close.

#### Scenario: Selection across a close
- **WHEN** the user selects `b.rs`, presses `q` and then presses `F4`
- **THEN** `b.rs` is the selected file

#### Scenario: Session switch
- **WHEN** the review is open and the user presses `Alt+.` with two live sessions
- **THEN** the review is closed
- **AND** the screen shows the next session

### Requirement: Hints of the review
While the review has the keys, the footer SHALL show its hints by the key rule of the capability `status-line`.
The hints SHALL be `line` for `review.up` and `review.down`, `hunk` for `review.previous_hunk` and `review.next_hunk`, `comment` for `review.comment`, `submit` for `review.submit` and `close` for `review.close`.

#### Scenario: Default hints of the review
- **WHEN** the configuration changes no key and the review is open
- **THEN** the footer shows `Up Down line  [ ] hunk  Enter comment  s submit  Esc close`
