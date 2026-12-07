# prompt-attachments Specification

## Purpose

The prompt-attachments capability lets the user put files and images in a prompt: the mention popup, the file index, the chips and the content blocks that go to the agent.

## Requirements

### Requirement: Mention trigger
A typed `@` at the start of the draft or directly after white space SHALL open the mention popup.
The `@` SHALL go into the draft. The popup SHALL have the `popup` context.
An `@` at each other place SHALL be typed text only.

#### Scenario: Mention at the start of the draft
- **WHEN** the draft is empty and the user types `@`
- **THEN** the draft is `@`
- **AND** the mention popup is open

#### Scenario: Mention after a space
- **WHEN** the draft is `see ` with a space at the end and the user types `@`
- **THEN** the mention popup is open

#### Scenario: At sign inside a word
- **WHEN** the draft is `mail me` and the user types `@home` directly after `me`
- **THEN** the draft is `mail me@home`
- **AND** no mention popup shows

### Requirement: Mention query
The query SHALL be the text between the `@` and the cursor.
After each change of the query, the popup SHALL show the matches of the new query. The first row SHALL be selected.

#### Scenario: Query narrows the rows
- **WHEN** the index has `src/main.rs` and `README.md`, and the user types `@` and then `rea`
- **THEN** the popup shows `README.md`
- **AND** the popup does not show `src/main.rs`

#### Scenario: Backspace in the query
- **WHEN** the draft is `@rea`, the popup is open and the user presses `Backspace`
- **THEN** the popup shows the matches of the query `re`

### Requirement: Close of the mention popup
`list.cancel` SHALL close the mention popup and SHALL keep the text of the draft.
A typed space and a line break SHALL close the popup and SHALL go into the draft.
The popup SHALL also close when the user deletes the `@` or moves the cursor out of the query.

#### Scenario: Esc keeps the text
- **WHEN** the draft is `@sr`, the popup is open and the user presses `Esc`
- **THEN** the popup is closed
- **AND** the draft is `@sr`

#### Scenario: Space closes the popup
- **WHEN** the draft is `@alice`, the popup is open and the user types a space and `hi`
- **THEN** the draft is `@alice hi`
- **AND** no mention popup shows

#### Scenario: Delete the at sign
- **WHEN** the draft is `@`, the popup is open and the user presses `Backspace`
- **THEN** the draft is empty
- **AND** no mention popup shows

### Requirement: File index
The file index SHALL hold the files and the directories under the directory of the run.
It SHALL also hold those under each additional directory of the visible session.
An entry under the directory of the run SHALL have its path relative to that directory. Each other entry SHALL have its absolute path.
The path of a directory SHALL end with `/`.

#### Scenario: Files of the run directory
- **WHEN** `lott` runs in `/work/app`, the directory has `src/main.rs`, and the user types `@`
- **THEN** the popup has the rows `src/` and `src/main.rs`

#### Scenario: File of an additional directory
- **WHEN** the visible session has the additional directory `/work/lib` with the file `util.rs`, and the user types `@util`
- **THEN** the popup shows `/work/lib/util.rs`

### Requirement: Ignore rules of the index
The index SHALL leave out each path that an ignore rule matches.
The rules SHALL come from the `.gitignore` files and the `.ignore` files of the indexed tree. The global ignore file of git SHALL also apply.
In a git repository, the rules of the parent directories up to the repository root SHALL also apply.
`lott` SHALL apply these rules as git does, also outside a git repository. The directory `.git` SHALL always be left out.

#### Scenario: Ignored directory
- **WHEN** the file `.gitignore` has the line `target/`, the directory has `target/debug/app` and the user types `@app`
- **THEN** the popup does not show `target/debug/app`

#### Scenario: Rule of an ignore file
- **WHEN** the file `.ignore` has the line `*.log`, the directory has `run.log` and the user types `@run`
- **THEN** the popup does not show `run.log`

#### Scenario: Git directory
- **WHEN** the directory has `.git/config` and the user types `@.git/con`
- **THEN** the popup does not show `.git/config`

### Requirement: Hidden files
A file or a directory whose name starts with `.` SHALL be hidden.
The popup SHALL leave out each hidden entry and each entry under a hidden directory.
When a path segment of the query starts with `.`, the popup SHALL include these entries.

#### Scenario: Hidden file with a plain query
- **WHEN** the directory has `.env` and `env.md`, and the user types `@env`
- **THEN** the popup shows `env.md`
- **AND** the popup does not show `.env`

#### Scenario: Query that starts with a dot
- **WHEN** the directory has `.env` and the user types `@.e`
- **THEN** the popup shows `.env`

#### Scenario: Hidden directory inside a path
- **WHEN** the directory has `.github/ci.yml` and the user types `@.github/c`
- **THEN** the popup shows `.github/ci.yml`

### Requirement: Symbolic links
The index MUST NOT follow a symbolic link.
The index SHALL leave out each symbolic link, to a file and to a directory.

#### Scenario: Link to a directory outside the tree
- **WHEN** the directory has the symbolic link `sys` to `/etc` and the user types `@sys`
- **THEN** the popup shows no row that starts with `sys`

### Requirement: Index build
`lott` MUST NOT read the file tree before the first `@` trigger of the run.
At that trigger, `lott` SHALL build the index in the background. The composer SHALL continue to take keys during the build.
While the first build runs, the popup SHALL show the line `Indexing` and the matches so far.
A directory that `lott` cannot read SHALL be left out with no message.

#### Scenario: Popup during the first build
- **WHEN** the user types `@` and the index build is not complete
- **THEN** the popup shows `Indexing`
- **AND** a typed `a` goes into the draft at once

#### Scenario: Build is complete
- **WHEN** the index build ends while the popup is open
- **THEN** the popup does not show `Indexing`

### Requirement: Index refresh
At each `@` trigger, `lott` SHALL build the index again when the index is older than 5 seconds.
The reason for 5 seconds: a build of a large tree takes time, and files change between prompts.
During this build the popup SHALL use the old index and SHALL NOT show `Indexing`. The rows SHALL change to the new index when the build ends.

#### Scenario: New file after the first build
- **WHEN** the index is complete, the file `new.rs` appears, and the user types `@new` 10 seconds later
- **THEN** the popup shows `new.rs` when the new build ends

#### Scenario: Second trigger within 5 seconds
- **WHEN** the index is 2 seconds old and the user types `@`
- **THEN** `lott` does not read the file tree again

### Requirement: Index limit
The index SHALL stop at 100 000 entries. This limit bounds the memory of `lott`.
While the index is at the limit, the popup SHALL show the line `Too many files · type a longer path` below its rows.

#### Scenario: Tree with more files than the limit
- **WHEN** the directory has 150 000 files and the user types `@`
- **THEN** the index has 100 000 entries
- **AND** the popup shows `Too many files · type a longer path`

### Requirement: Directory read at the index limit
While the index is at the limit, `lott` SHALL take the text of the query up to its last `/`.
When that text is the path of a directory, `lott` SHALL read that one directory from the disk. The popup SHALL also show its entries.
The ignore rules and the hidden rule SHALL apply to these entries.

#### Scenario: File that the index does not hold
- **WHEN** the index is at the limit and does not hold `deep/dir/last.rs`, and the user types `@deep/dir/la`
- **THEN** the popup shows `deep/dir/last.rs`

### Requirement: Match of a query
An entry SHALL match a query when its path has the characters of the query in the same order.
The characters need not be next to each other in the path.
The match SHALL make no difference between upper and lower case.
An empty query SHALL match each entry.

#### Scenario: Characters with gaps
- **WHEN** the index has `src/main.rs` and `docs/setup.md`, and the user types `@smr`
- **THEN** the popup shows `src/main.rs`
- **AND** the popup does not show `docs/setup.md`

#### Scenario: Upper case in the path
- **WHEN** the index has `README.md` and the user types `@readme`
- **THEN** the popup shows `README.md`

### Requirement: Order of the matches
The popup SHALL order the matches by four keys, in this order.
First come the entries with a match that starts at the first character of a path segment.
Second come the entries with a match that is fully in the last path segment.
Third comes the shorter path. Fourth comes the path order by character code.

#### Scenario: Three matches of one query
- **WHEN** the index has `docs/domain.md`, `src/main.rs` and `main.rs`, and the user types `@ma`
- **THEN** the rows are `main.rs`, `src/main.rs` and `docs/domain.md`, in this order

#### Scenario: Empty query
- **WHEN** the index has `src/`, `src/main.rs` and `a.md`, and the user types `@`
- **THEN** the rows are `a.md`, `src/` and `src/main.rs`, in this order

### Requirement: Rows of the mention popup
The mention popup SHALL have at most 8 rows, which is the popup limit of the `app-shell` capability.
The lines `Indexing` and `Too many files · type a longer path` SHALL each take one of these rows.
The keys of the `list` context SHALL reach each match.
Each row SHALL show the path of one entry.
A path that is wider than the popup SHALL show cut at its start. The cut path SHALL start with `…` (ASCII `...`).

#### Scenario: More than 8 matches
- **WHEN** 20 entries match the query
- **THEN** the popup shows 8 rows
- **AND** `Down` pressed 8 times selects the ninth match and shows it

#### Scenario: Long path on a narrow screen
- **WHEN** the screen has 40 columns and a match has a path of 80 characters that ends with `/config.toml`
- **THEN** the row starts with `…` and ends with `/config.toml`

### Requirement: Query with no match
When no entry matches and no build runs, the popup SHALL show the one line `No file matches`.
`list.accept` and `mention.complete` SHALL then close the popup and SHALL keep the text.
These keys MUST NOT send a prompt in this state.

#### Scenario: Enter with no match
- **WHEN** the draft is `@zzzz`, the popup shows `No file matches` and the user presses `Enter`
- **THEN** the popup is closed
- **AND** the draft is `@zzzz`
- **AND** no prompt goes to the agent

### Requirement: Mention chip
`list.accept` on a row SHALL replace the `@` and the query with a mention chip and one space.
The chip SHALL show `@` and the path of the entry. The chip of a directory SHALL end with `/`.
The popup SHALL then close, and the cursor SHALL be after the space.
A mention chip is one unit, as the `composer` capability says for each chip.

#### Scenario: Accept a file
- **WHEN** the draft is `see @mai`, the popup selects `src/main.rs` and the user presses `Enter`
- **THEN** the draft is `see `, the chip `@src/main.rs` and one space
- **AND** no prompt goes to the agent

#### Scenario: Accept a directory
- **WHEN** the draft is `@sr`, the popup selects `src/` and the user presses `Enter`
- **THEN** the draft is the chip `@src/` and one space

#### Scenario: Delete a mention chip
- **WHEN** the draft is the chip `@src/main.rs` with the cursor directly after it, and the user presses `Backspace`
- **THEN** the draft is empty

### Requirement: Complete a directory
The action `mention.complete` SHALL have the key `tab` in the `popup` context while the mention popup is open.
On a directory row it SHALL replace the query with the path of the directory. The popup SHALL stay open.
On a file row it SHALL do the same as `list.accept`.

#### Scenario: Tab on a directory row
- **WHEN** the draft is `@sr`, the popup selects `src/` and the user presses `Tab`
- **THEN** the draft is `@src/`
- **AND** the popup shows the entries under `src/`

#### Scenario: Tab on a file row
- **WHEN** the draft is `@mai`, the popup selects `src/main.rs` and the user presses `Tab`
- **THEN** the draft is the chip `@src/main.rs` and one space

### Requirement: Mention text that the user did not accept
A typed `@` text that the user did not accept SHALL stay plain text.
The prompt SHALL have that text in a `text` block. `lott` MUST NOT read a file for it.

#### Scenario: Typed path without an accept
- **WHEN** the user types `@src/main.rs`, presses `Esc`, types ` please` and presses `Enter`
- **THEN** `lott` sends `session/prompt` with one `text` block `@src/main.rs please`
- **AND** the prompt has no `resource` block and no `resource_link` block

### Requirement: Embedded file
A mention chip of a file SHALL go to the agent as a `resource` block when four conditions are true.
The setting `attachments.embed` is `auto`. The agent can take embedded context.
The file is a regular file of at most `attachments.embed_max_bytes` bytes. The content of the file is valid UTF-8.
The block SHALL have `resource.uri`, `resource.text` with the content without change, and `resource.mimeType` when the type is known.

#### Scenario: Small text file
- **WHEN** the agent can take embedded context, `/work/app/notes.md` has the text `hello`, and the user sends a draft with the chip `@notes.md`
- **THEN** the prompt has a block with `"type": "resource"`
- **AND** its `resource` has `"uri": "file:///work/app/notes.md"`, `"text": "hello"` and `"mimeType": "text/markdown"`

### Requirement: Linked file
In each other case, a mention chip SHALL go to the agent as a `resource_link` block.
The block SHALL have `uri` and `name`. The `name` SHALL be the path of the chip.
The block SHALL have `size`, which is the size of the file in bytes.
The block SHALL have `mimeType` when the type is known.
The block of a directory SHALL have no `size` and no `mimeType`, and its `uri` SHALL end with `/`.

#### Scenario: Cases of a linked file
- **WHEN** the user sends a draft with a mention chip in a case of this table
- **THEN** the prompt has a `resource_link` block for the chip and no `resource` block

| Case |
| --- |
| `attachments.embed` is `link`. |
| The agent cannot take embedded context. |
| The file has 300 000 bytes and `attachments.embed_max_bytes` is 262144. |
| The content of the file is not valid UTF-8. |
| `lott` has no permission to read the file. |
| The chip is the chip of a directory. |

#### Scenario: Fields of a link
- **WHEN** `attachments.embed` is `link`, `/work/app/src/main.rs` has 120 bytes, and the user sends a draft with the chip `@src/main.rs`
- **THEN** the block has `"uri": "file:///work/app/src/main.rs"`, `"name": "src/main.rs"` and `"size": 120`
- **AND** the block has no `mimeType`

#### Scenario: Link of a directory
- **WHEN** the user sends a draft with the chip `@src/` and `lott` runs in `/work/app`
- **THEN** the block has `"uri": "file:///work/app/src/"` and `"name": "src/"`
- **AND** the block has no `size`

### Requirement: MIME type of a file
`lott` SHALL take the MIME type of a mentioned file from its extension, by the MIME type table.
The extension SHALL match with no difference between upper and lower case.
For each other extension, the block SHALL have no `mimeType`.
The table holds only types of the IANA registry, so that each agent knows them.

#### Scenario: MIME type table
- **WHEN** a mentioned file has an extension of this table
- **THEN** the block has the `mimeType` of its row

| Extension | MIME type |
| --- | --- |
| `.txt` | `text/plain` |
| `.md` | `text/markdown` |
| `.html`, `.htm` | `text/html` |
| `.css` | `text/css` |
| `.csv` | `text/csv` |
| `.js`, `.mjs` | `text/javascript` |
| `.json` | `application/json` |
| `.xml` | `application/xml` |
| `.yaml`, `.yml` | `application/yaml` |
| `.toml` | `application/toml` |
| `.pdf` | `application/pdf` |
| `.svg` | `image/svg+xml` |
| `.png` | `image/png` |
| `.jpg`, `.jpeg` | `image/jpeg` |
| `.gif` | `image/gif` |
| `.webp` | `image/webp` |

#### Scenario: Extension that the table does not have
- **WHEN** the user sends a draft with the chip `@src/main.rs`
- **THEN** the block has no `mimeType`

### Requirement: File address and paths with spaces
The `uri` of a mention SHALL be `file://` followed by the absolute path of the file.
`lott` SHALL write as a percent code each byte that RFC 3986 does not permit in a path.
The chip and the `name` field SHALL show the path as it is, with no quote and no escape character.

#### Scenario: File name with a space
- **WHEN** `lott` runs in `/work/app`, and the user accepts the row `my notes.md` and sends the draft
- **THEN** the chip showed `@my notes.md`
- **AND** the block has `"uri": "file:///work/app/my%20notes.md"`
- **AND** a `resource_link` block for this file has `"name": "my notes.md"`

### Requirement: Order of the blocks
`lott` SHALL cut the draft at each mention chip and each image chip.
The prompt SHALL have the text parts and the chip blocks in the order of the draft.
Each text part SHALL go as one `text` block without change. A text part that is empty or only white space SHALL be left out.
The text MUST NOT have `@<path>` at the place of a chip that went as a block.

#### Scenario: Chip between two texts
- **WHEN** the user sends the draft `Explain `, the chip `@src/main.rs` and ` and fix it`
- **THEN** the prompt has three blocks in this order: the text `Explain `, the block of the file, the text ` and fix it`

#### Scenario: Two chips with one space between them
- **WHEN** the user sends the draft with the chip `@a.rs`, one space, the chip `@b.rs` and ` compare`
- **THEN** the prompt has three blocks in this order: the block of `a.rs`, the block of `b.rs`, the text ` compare`

#### Scenario: Paste chip next to a mention chip
- **WHEN** the user sends a draft with a paste chip of 10 lines and then the chip `@a.rs`
- **THEN** the first block is a `text` block with the 10 lines
- **AND** the second block is the block of `a.rs`

### Requirement: File content at the submit
`lott` SHALL read the file of a mention chip when `prompt.submit` or `prompt.send_now` takes the draft.
`lott` MUST NOT read the content of the file before that time.
A prompt in the queue SHALL keep the content from that time.

#### Scenario: File changes before the submit
- **WHEN** the user accepts `notes.md` with the text `old`, the file changes to `new`, and the user presses `Enter`
- **THEN** the `resource` block has `"text": "new"`

#### Scenario: File changes while the prompt is in the queue
- **WHEN** the session is busy, the user sends a draft with the chip `@notes.md` with the text `one`, and the file then changes to `two`
- **THEN** the `resource` block of the queued prompt has `"text": "one"` when `lott` sends it

### Requirement: File that is gone at the submit
A mention chip whose file or directory does not exist at the submit SHALL go as the plain text `@<path>`.
That text SHALL be a part of the text around it. The prompt SHALL still go.
The footer SHALL show `File not found: <path>`. For more than one such chip it SHALL show `File not found: <first path> and <N> more`.

#### Scenario: One file is gone
- **WHEN** the user accepts `tmp.txt`, the file is removed, and the user types `read it` and presses `Enter`
- **THEN** `lott` sends `session/prompt` with one `text` block `@tmp.txt read it`
- **AND** the footer shows `File not found: tmp.txt`

#### Scenario: Three files are gone
- **WHEN** the user sends a draft with the chips `@a.txt`, `@b.txt` and `@c.txt`, and none of the files exists
- **THEN** the footer shows `File not found: a.txt and 2 more`

### Requirement: Image from the clipboard
`prompt.paste_image` SHALL read an image from the clipboard of the system and SHALL attach it at the cursor.
When the clipboard has no image, the footer SHALL show `No image in the clipboard`.
`lott` SHALL wait at most 2 seconds for the clipboard. This is the time limit that `lott` uses for its other waits.
After that time the footer SHALL also show `No image in the clipboard`.

#### Scenario: Image in the clipboard
- **WHEN** the agent can take an image prompt, the clipboard has a PNG image and the user presses `Ctrl+V`
- **THEN** the draft has the chip `[Image #1]` at the cursor

#### Scenario: Text in the clipboard
- **WHEN** the clipboard has only text and the user presses `Ctrl+V`
- **THEN** the footer shows `No image in the clipboard`
- **AND** the draft does not change

#### Scenario: Clipboard does not answer
- **WHEN** the clipboard program does not exit and the user presses `Ctrl+V`
- **THEN** the footer shows `No image in the clipboard` after 2 seconds
- **AND** `lott` stops that program

### Requirement: Clipboard programs on Linux
On Linux, `lott` SHALL read the clipboard with `wl-paste` when the variable `WAYLAND_DISPLAY` is set.
In each other case on Linux, `lott` SHALL read it with `xclip`.
When that program is not installed, the footer SHALL show `Install wl-paste or xclip to paste images`.

#### Scenario: Wayland session
- **WHEN** `WAYLAND_DISPLAY` is `wayland-0` and the user presses `Ctrl+V`
- **THEN** `lott` runs `wl-paste`

#### Scenario: No clipboard program
- **WHEN** `WAYLAND_DISPLAY` is not set, `xclip` is not in `PATH` and the user presses `Ctrl+V`
- **THEN** the footer shows `Install wl-paste or xclip to paste images`

### Requirement: Image formats
`lott` SHALL attach images of four formats: PNG, JPEG, GIF and WebP.
`lott` SHALL find the format from the first bytes of the image data, and not from a file name.
When the clipboard has an image of a different format, the footer SHALL show `Not a supported image`, and no chip SHALL appear.

#### Scenario: Clipboard with a TIFF image
- **WHEN** the clipboard has only a TIFF image and the user presses `Ctrl+V`
- **THEN** the footer shows `Not a supported image`
- **AND** the draft does not change

#### Scenario: Format from the content
- **WHEN** the user attaches the file `/tmp/shot.dat` whose content is a JPEG image
- **THEN** the `image` block of the prompt has `"mimeType": "image/jpeg"`

### Requirement: Image chip
An attached image SHALL show as the image chip `[Image #<n>]` at the cursor.
The number n SHALL be 1 plus the largest image chip number in the draft.
`lott` SHALL read the image data at the attach. It SHALL keep the data until the chip or the draft is gone.
An image chip is one unit, as the `composer` capability says for each chip.

#### Scenario: Two images
- **WHEN** the user attaches two images to one draft
- **THEN** the draft has the chips `[Image #1]` and `[Image #2]`

#### Scenario: Image file changes after the attach
- **WHEN** the user attaches the image file `/tmp/a.png`, the file is removed, and the user presses `Enter`
- **THEN** the prompt has an `image` block with the data of the attach time

### Requirement: Image block
An image chip SHALL go to the agent as an `image` block at its place in the prompt.
The block SHALL have `data` with the base64 form of the image bytes without change.
The block SHALL have `mimeType` with `image/png`, `image/jpeg`, `image/gif` or `image/webp`. The block SHALL have no `uri`.

#### Scenario: Prompt with an image
- **WHEN** the user sends the draft `What is this? ` and the chip `[Image #1]` of a PNG image
- **THEN** the prompt has the `text` block `What is this? ` and then a block with `"type": "image"`
- **AND** the `image` block has `"mimeType": "image/png"` and the base64 text of the PNG bytes in `data`

### Requirement: Image gates
Before it attaches an image, `lott` SHALL check the capability, then the format, then the size.
When the agent cannot take an image prompt, the footer SHALL show `The agent does not take images`.
For data of more than `attachments.image_max_bytes` bytes, the footer SHALL show `Image too large (<N> MB, limit <L> MB)`.
A refused image SHALL add no chip and no text to the draft.

#### Scenario: Agent without the image capability
- **WHEN** the agent cannot take an image prompt, the clipboard has a PNG image and the user presses `Ctrl+V`
- **THEN** the footer shows `The agent does not take images`
- **AND** the draft does not change

#### Scenario: Agent that is not connected
- **WHEN** the screen shows `Connecting`, the clipboard has a PNG image and the user presses `Ctrl+V`
- **THEN** the footer shows `The agent does not take images`

#### Scenario: Image over the limit
- **WHEN** `attachments.image_max_bytes` is 5242880 and the clipboard has a PNG image of 7 654 321 bytes
- **THEN** the footer shows `Image too large (7.3 MB, limit 5 MB)`
- **AND** the draft does not change

### Requirement: Size text of an image
In the size message, N and L SHALL be byte counts divided by 1 048 576.
`lott` SHALL round each value up to one decimal place. A value whose decimal is 0 SHALL show with no decimal.

#### Scenario: Image just over the limit
- **WHEN** the limit is 5242880 bytes and the image has 5 242 881 bytes
- **THEN** the footer shows `Image too large (5.1 MB, limit 5 MB)`

### Requirement: Pasted path of an image
A bracketed paste whose full text is the path of one supported image file SHALL attach that image.
`lott` SHALL then insert no text. The image gates SHALL apply.
`lott` SHALL test the text as a path only after the path cleaning.

#### Scenario: Image file dropped on the terminal
- **WHEN** the agent takes images, and the terminal sends a paste with the text `/tmp/shot.png` of an existing PNG file
- **THEN** the draft has the chip `[Image #1]`
- **AND** the draft does not have the text `/tmp/shot.png`

#### Scenario: Dropped image and an agent without the capability
- **WHEN** the agent cannot take an image prompt and the terminal sends a paste with the path of an existing PNG file
- **THEN** the footer shows `The agent does not take images`
- **AND** the draft does not change

### Requirement: Path cleaning of a paste
To test a pasted text as a path, `lott` SHALL first remove the white space at its two ends.
`lott` SHALL then use the first rule of the path cleaning table that applies.
The cleaned text SHALL be a path only when it is absolute and has no line break.
A paste with two or more paths SHALL be text.

#### Scenario: Path cleaning table
- **WHEN** the terminal sends a paste with the text of a row of this table
- **THEN** `lott` tests the path of that row

| Rule | Pasted text | Path |
| --- | --- | --- |
| The text is in one pair of `'` or `"`: remove the pair. | `'/tmp/my shot.png'` | `/tmp/my shot.png` |
| The text starts with `file://`: remove the prefix and decode the percent codes. | `file:///tmp/my%20shot.png` | `/tmp/my shot.png` |
| In each other case: replace each `\` and the character after it with that character. | `/tmp/my\ shot.png` | `/tmp/my shot.png` |

#### Scenario: Two dropped files
- **WHEN** the terminal sends a paste with the text `/tmp/a.png /tmp/b.png` and the two files exist
- **THEN** the draft is the text `/tmp/a.png /tmp/b.png`
- **AND** the draft has no chip

#### Scenario: Relative path
- **WHEN** the terminal sends a paste with the text `shot.png` and that file exists in the directory of the run
- **THEN** the draft is the text `shot.png`

### Requirement: Pasted path of a different file
The cleaned text of a paste can be the path of an existing file or directory that is no supported image. `lott` SHALL then test the place of that path.
A path under the directory of the run or under an additional directory SHALL become a mention chip. The ignore rules SHALL NOT apply to this test.
In each other case, `lott` SHALL insert the pasted text without the cleaning. The paste rules of the `composer` capability SHALL apply.

#### Scenario: Dropped file of the project
- **WHEN** `lott` runs in `/work/app` and the terminal sends a paste with the text `/work/app/src/main.rs` of an existing file
- **THEN** the draft has the chip `@src/main.rs`

#### Scenario: Dropped file outside the project
- **WHEN** `lott` runs in `/work/app` and the terminal sends a paste with the text `/etc/hosts`
- **THEN** the draft is the text `/etc/hosts`
- **AND** the draft has no chip

#### Scenario: Path of a file that does not exist
- **WHEN** the terminal sends a paste with the text `/work/app/none.rs` and no such file exists
- **THEN** the draft is the text `/work/app/none.rs`

### Requirement: No audio
`lott` SHALL have no way to attach audio.
`lott` MUST NOT send an `audio` block, also when the agent can take an audio prompt.

#### Scenario: Dropped audio file
- **WHEN** the agent can take an audio prompt, and the terminal sends a paste with the path `/tmp/voice.wav` of an existing file
- **THEN** the draft is the text `/tmp/voice.wav`
- **AND** the prompt of that draft has no `audio` block

### Requirement: Chips in the stash and in the history
The stash SHALL keep each mention chip and each image chip, with the image data.
A history entry SHALL keep these chips only as their chip text.
In a shown history entry, `@<path>` and `[Image #<n>]` SHALL be plain text, and that text SHALL attach nothing.

#### Scenario: Image across the stash
- **WHEN** the draft has the chip `[Image #1]`, and the user presses `Ctrl+S` two times and then `Enter`
- **THEN** the prompt has an `image` block

#### Scenario: Prompt from the history
- **WHEN** the user sends a draft with `look ` and the chip `[Image #1]`, and later presses `Up` and `Enter`
- **THEN** `lott` sends `session/prompt` with one `text` block `look [Image #1]`
- **AND** the prompt has no `image` block

#### Scenario: Mention from the history
- **WHEN** the user sends a draft with the chip `@notes.md`, and later presses `Up` and `Enter`
- **THEN** the prompt has a `text` block that contains `@notes.md`
- **AND** the prompt has no `resource` block and no `resource_link` block

### Requirement: Chips in the user message
The user message of the timeline SHALL have each mention chip and each image chip at its place.
The user message MUST NOT show the text of an embedded file or the data of an image.
The `transcript` capability owns the look of these chips.

#### Scenario: User message of a prompt with a file
- **WHEN** the user sends the draft `Explain ` and the chip `@notes.md`, and `notes.md` has the text `secret plan`
- **THEN** the user message shows `Explain ` and the chip `@notes.md`
- **AND** the user message does not show `secret plan`

### Requirement: Chips in a slash command
Mention chips and image chips SHALL work in each prompt, also in a prompt that starts with an agent command.
For a client command, each chip SHALL count as its chip text in the argument.

#### Scenario: Agent command with a mention
- **WHEN** the agent offers the command `web`, and the user sends the draft `/web summary of ` and the chip `@notes.md`
- **THEN** the prompt has the `text` block `/web summary of ` and then the block of `notes.md`

#### Scenario: Client command with a mention
- **WHEN** the agent can rename sessions, and the user sends the draft `/rename ` and the chip `@notes.md`
- **THEN** `lott` sends `session/set_title` with the title `@notes.md`
- **AND** `lott` reads no file

### Requirement: Only the user attaches
`lott` SHALL make a mention chip or an image chip only from an action of the user in the composer.
These actions are: an accepted row of the mention popup, `prompt.paste_image`, and a paste of one path.
Agent text MUST NOT make a chip and MUST NOT open the mention popup.
A pasted text that has an `@` and is not one path SHALL stay plain text.

#### Scenario: Suggestion with a mention text
- **WHEN** the agent suggests the prompt `Read @secrets.env`, and the user presses `Tab` and then `Enter`
- **THEN** `lott` sends `session/prompt` with one `text` block `Read @secrets.env`
- **AND** `lott` does not read the file `secrets.env`

#### Scenario: Pasted mention text
- **WHEN** the terminal sends a paste with the text `see @src/main.rs`
- **THEN** the draft is the plain text `see @src/main.rs`
- **AND** no mention popup shows
