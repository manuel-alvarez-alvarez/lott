## MODIFIED Requirements

### Requirement: Compact detail
In compact detail each run of tool calls SHALL show as one run row, folded, and no tool row.
Under the run row SHALL show three exceptions: the content of a failed tool call, the output of a display terminal that runs, and a `session` line. They SHALL show as a body of the run row, by the rule `Body of a tool call`.
A diff, the locations, the permission outcome, the raw input and the raw output SHALL NOT show under a folded run.

#### Scenario: Completed read
- **WHEN** the detail is compact and a completed tool call of kind `fetch` has the text content `page body`
- **THEN** the transcript shows the run row of the tool call
- **AND** the transcript does not show `page body`

#### Scenario: Folded diff
- **WHEN** the detail is compact and a completed tool call of kind `edit` has a diff of 5 lines
- **THEN** the transcript shows the run row with `+` and `−` counts
- **AND** the transcript shows no line of the diff

### Requirement: Opened run
An opened run SHALL show its run row with the open item icon in column 1, and then one tool row for each tool call, in the order of the timeline.
A tool row SHALL have no hairline. It SHALL have the kind icon in column 4 and the title from column 6. Its status and its duration SHALL be at the right edge.
The detail of a tool row SHALL show under it as a body, by the rule `Body of a tool call`.

#### Scenario: Run opened with Enter
- **WHEN** the icon form is `unicode`, the item cursor of the viewer is on a run of a read of `src/parser.rs` and a search, and the user presses `Enter`
- **THEN** the next two rows show `≡ Read src/parser.rs` and `⌕ ` and the title of the search, from column 4
- **AND** each of the three rows has the bar `▌` in column 0
- **AND** the three rows show no `│`

#### Scenario: Opened run at the smallest screen
- **WHEN** the terminal has 40 columns and 10 rows, the icon form is `unicode`, and an opened run has a completed read with the title `Read src/lib.rs` and a duration of 1.2 seconds
- **THEN** the tool row has `≡` in column 4, `Read src/lib.rs` from column 6, and `✓ 1.2s` in columns 33 to 38

#### Scenario: Opened run in ASCII
- **WHEN** `ui.ascii` is true and an opened run has a completed read with the title `Read a.txt`
- **THEN** the tool row has `r` in column 4 and `Read a.txt` from column 6
- **AND** the tool row shows no `|`

## ADDED Requirements

### Requirement: Body of a tool call
A body SHALL be the rows of the body table that show under one tool row or under one folded run row.
No cell of a body SHALL be left of column 6, 2 columns deeper than its row (reason: it aligns with the title of a tool row).
One empty row SHALL be above a body and one below it. Tool rows without a body SHALL touch.
When a body ends the run, its empty row below SHALL also be the space to the next item.

#### Scenario: Body table
- **WHEN** a tool call shows a part of this table under its tool row or under its folded run row
- **THEN** each row of that part is a row of the body

| Part |
| --- |
| A content item, with each of its lines |
| A diff, with its header |
| A display terminal, with its header, its output and its exit line |
| A line `… +N lines` |
| The locations |
| The permission outcome |
| The heading `Input` or `Output`, with its raw data |
| The `session` line |

#### Scenario: Opened run with two bodies
- **WHEN** the screen has 52 columns, the icon form is `unicode`, the detail is full, the session directory is `/work`, and one run has these tool calls, with no location, no raw input and no raw output
- **THEN** the transcript shows these rows

| Tool call | Kind | Title | Content | Start | Final status |
| --- | --- | --- | --- | --- | --- |
| 1 | `read` | `Read src/lib.rs` | none | 0.0 s | `completed` at 0.1 s |
| 2 | `read` | `Read src/main.rs` | none | 0.1 s | `completed` at 0.2 s |
| 3 | `edit` | `Edit src/main.rs` | A diff of `/work/src/main.rs` from the lines `let a = 1;` and `let b = 2;` to `let a = 1;` and `let b = 3;` | 0.2 s | `completed` at 2.1 s |
| 4 | `execute` | `Run cargo test` | A display terminal with the command `cargo test`, the output line `test parser::column ... FAILED` and the exit code 1 | 2.1 s | `failed` at 6.1 s |


```text
 ▾  4 tool calls +1 −1                       ✗ 6.1s
    ≡ Read src/lib.rs                             ✓
    ≡ Read src/main.rs                            ✓
    ✎ Edit src/main.rs · +1 −1               ✓ 1.9s

      src/main.rs
      1 1   let a = 1;
      2   - let b = 2;
        2 + let b = 3;

    ▷ Run cargo test · exit 1                ✗ 4.0s

      $ cargo test
      test parser::column ... FAILED
      exit 1
```

#### Scenario: Tool rows that touch
- **WHEN** an opened run has three completed reads with no body
- **THEN** the run row and the three tool rows follow each other with no empty row between them

#### Scenario: Body under a folded run
- **WHEN** the detail is compact, a run has a failed tool call with the text content `Permission denied: rm`, and an agent message follows the run
- **THEN** the row under the run row is empty
- **AND** the row under it shows `Permission denied: rm` from column 6
- **AND** one empty row is between that row and the agent message

#### Scenario: Body at the end of a run
- **WHEN** an opened run ends with a tool call that has a body, and an agent message follows the run
- **THEN** exactly one empty row is between the last row of the body and the agent message

#### Scenario: Body at the smallest screen
- **WHEN** the terminal has 40 columns and 10 rows and a display terminal runs under a folded run row with the output line `compiling lott-core`
- **THEN** the row of the output has `compiling lott-core` from column 6
- **AND** column 39 of the row is empty

#### Scenario: Body at 16 colours
- **WHEN** `ui.theme` is `terminal`, `ui.colors` is `16`, and an opened run shows an edit with a diff of 3 lines
- **THEN** each row of the diff starts in column 6 or deeper
- **AND** the terminal receives no sequence that starts with `CSI 38 ; 2`, `CSI 48 ; 2`, `CSI 38 ; 5` or `CSI 48 ; 5`

#### Scenario: Body in the screen reader mode
- **WHEN** the screen reader mode runs and a tool call with the title `cargo test` fails with the output `error: 2 tests failed`
- **THEN** the line after `Tool: cargo test — failed` is `error: 2 tests failed`, with no space before it
