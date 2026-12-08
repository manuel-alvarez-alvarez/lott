# elicitation Specification

## Purpose

The elicitation capability shows each question of the agent as a form or as a URL dialog, checks the answer of the user, and sends it to the agent.

## Requirements

### Requirement: Question
A question SHALL be an `elicitation/create` request of the agent.
It SHALL have a message, a mode and a scope. The scope SHALL be a session with an optional tool call, or the connection when the request names no session.
`lott` SHALL show the modes `form` and `url`. The capability `acp-v1` owns the modes that `lott` advertises.

#### Scenario: Form question of the visible session
- **WHEN** the agent sends `elicitation/create` with `mode` `form`, the `sessionId` of the visible session and the `message` `Which database?`
- **THEN** a form shows with the text `Which database?`
- **AND** the keys go to the context `form`

### Requirement: Questions in the queue of requests
A question SHALL use the queue of the capability `permissions`: one dialog at a time, in the order of arrival with the permission requests.
The rules of that capability for the session on the main screen and for a child session SHALL apply to a question.
Its rules for a change of the visible session, a view over a dialog and the draft SHALL apply too.
A question SHALL take the keys in the context `form`.

#### Scenario: Permission request before a question
- **WHEN** the agent sends a permission request and then a form question for the visible session
- **THEN** the permission dialog shows with `1 of 2`
- **AND** the form shows after the user answers the permission request

#### Scenario: Question of a session that is not visible
- **WHEN** session A is visible and the agent sends a form question for the live session B
- **THEN** no form opens
- **AND** the form shows after the user makes B visible

#### Scenario: Question of a child session
- **WHEN** the child session `Review the tests` of the visible session sends a form question
- **THEN** the form starts with the line `Subagent Review the tests`, above the line `Question from <agent name>`

#### Scenario: Viewer over a form
- **WHEN** a form is open, the user presses `F3` and then `q`
- **THEN** the composer rows show `A request waits. Close this view to answer.` while the viewer is open
- **AND** the form shows again after the viewer closes

### Requirement: Key guard of a question
For 400 ms after a question shows, `form.accept` SHALL have no effect, and `lott` SHALL drop the key.
Each other key of the form SHALL work at once.
The guard SHALL start again each time the question shows.

#### Scenario: Enter during the guard
- **WHEN** a URL question shows with the focus on `Open` and the user presses `Enter` after 100 ms
- **THEN** no program starts
- **AND** `lott` sends no response

#### Scenario: Enter after the guard
- **WHEN** a form with no field shows and the user presses `Enter` after 500 ms
- **THEN** `lott` answers with the action `accept`

### Requirement: Question that ends without the user
When the agent sends `$/cancel_request` for a question, the question SHALL end with no answer from the user.
An open form of that question SHALL close, and the footer SHALL show `The agent withdrew the question`.
When the user interrupts the turn of a session, each question of that session SHALL end with the action `cancel`.
When the agent process exits, each form SHALL close and `lott` SHALL send nothing.

#### Scenario: Agent cancels the question
- **WHEN** the form of the request with the JSON-RPC ID 9 is open and the agent sends `$/cancel_request` with `requestId` 9
- **THEN** the form closes
- **AND** the footer shows `The agent withdrew the question`

#### Scenario: Interrupt with a question that waits
- **WHEN** a permission dialog is open, a question of the same session waits and the user presses `Esc` in v1
- **THEN** `lott` answers the question with `{"action":"cancel"}`
- **AND** no form shows

### Requirement: Layout of a form
A form question SHALL show as a band of the `app-shell` capability, with these parts, in this order:

- The title row `Question from <agent name>`, with the position fact `1 of N`.
- The title of the schema, in bold.
- The message.
- The description of the schema.
- The fields.
- The buttons `Submit` and `Decline`.

A part that the agent did not give SHALL take no row.
The message SHALL show as plain text and SHALL wrap.

#### Scenario: Form with one field
- **WHEN** the agent `Fake Agent` sends a form question with the `message` `Which database?` and one `string` property `name`
- **THEN** the form shows `Question from Fake Agent`, `Which database?`, the field `name`, and `Submit` and `Decline`, in this order

#### Scenario: Markdown marks in the message
- **WHEN** the `message` of a question is `Pick **one**`
- **THEN** the form shows `Pick **one**`

#### Scenario: Schema with a title and a description
- **WHEN** the `requestedSchema` of a question has `title` `Database` and `description` `Used for the tests`
- **THEN** the form shows `Database` in bold above the message and `Used for the tests` under the message

#### Scenario: Title row of a question
- **WHEN** the agent `Claude Code` sends a form question and no other request waits
- **THEN** the first row of the band has the question icon in column 1, `Question from Claude Code` from column 4 and `1 of 1` at the right edge

### Requirement: No links in a question
`lott` MUST NOT write a hyperlink for a URL in a question. This applies to the message, a label, a description and an entry.
Such a URL SHALL show as text.

#### Scenario: URL in the message of a form
- **WHEN** the `message` of a form question is `Read https://a.example first` and `ui.hyperlinks` is `on`
- **THEN** the form shows `Read https://a.example first`
- **AND** the terminal receives no hyperlink sequence for that text

### Requirement: Order of the fields
The form SHALL have one field for each property of `requestedSchema`.
The fields SHALL be in the order of the keys in the JSON text of `properties`. `lott` MUST NOT sort them.

#### Scenario: Keys that are not in alphabetical order
- **WHEN** the JSON text of `properties` has the keys `zeta`, `alpha` and `mid`, in this order
- **THEN** the form shows the fields `zeta`, `alpha` and `mid`, in this order

#### Scenario: No property
- **WHEN** a form question has the `message` `Continue with the deploy?` and an empty `properties` object
- **THEN** the form shows the message and the buttons `Submit` and `Decline`
- **AND** `Submit` has the focus

### Requirement: Label of a field
Each field SHALL show a label: the `title` of the property, or the name of the property with no title.
A required field SHALL show ` *` after its label.
The `description` of the property SHALL show dim under the label.

#### Scenario: Required field with a title
- **WHEN** the property `db_name` has `title` `Database name` and `description` `Lower case`, and `required` has `db_name`
- **THEN** the field shows `Database name *` and under it `Lower case`

#### Scenario: Field with no title
- **WHEN** the property `port` has no `title` and is not in `required`
- **THEN** the field shows the label `port` with no `*`

### Requirement: Field types
`lott` SHALL make the field of each property as the field table tells.
A single choice list SHALL show `( )` or `(x)` before each entry. A multi choice list SHALL show `[ ]` or `[x]`.
An entry SHALL show its title, and its description dim after the title.

#### Scenario: Field table
- **WHEN** a form question has a property of a row of this table
- **THEN** the form shows the field of that row

| Property | Field | Value in the answer |
| --- | --- | --- |
| `type` `string` | A text field of one line | The text |
| `type` `string` with `enum` `["a","b"]` | A single choice list with the entries `a` and `b` | The entry |
| `type` `string` with `oneOf` of `const` `eu` and `title` `Europe` | A single choice list with the entry `Europe` | `eu` |
| `type` `number` | A text field of one line | A number |
| `type` `integer` | A text field of one line | An integer |
| `type` `boolean` | A single choice list with the entries `Yes` and `No` | `true` or `false` |
| `type` `array` with `items` of `type` `string` and `enum` `["a","b"]` | A multi choice list with the entries `a` and `b` | The list of the entries |
| `type` `array` with `items` with `anyOf` of `const` `eu` and `title` `Europe` | A multi choice list with the entry `Europe` | The list of the `const` values |

### Requirement: Question that lott cannot show
When a property has a type that is not in the field table, `lott` MUST NOT show the form.
`lott` SHALL answer the question with the action `cancel`. It SHALL write the warning note `The agent asked a question that lott cannot show`.
The same SHALL apply to an `array` property whose `items` have no `enum` and no `anyOf`.
Such a question SHALL NOT raise the event `needs_you`.

#### Scenario: Property of an unknown type
- **WHEN** the agent sends a form question with a property of `type` `object`
- **THEN** `lott` answers with `{"action":"cancel"}`
- **AND** no form shows
- **AND** the transcript shows `! The agent asked a question that lott cannot show`

#### Scenario: Array of numbers
- **WHEN** the agent sends a form question with a property of `type` `array` whose `items` have `type` `number`
- **THEN** `lott` answers with `{"action":"cancel"}`

### Requirement: Text fields
A text field SHALL take the characters that the user types, and the keys `backspace`, `delete`, `left`, `right`, `home` and `end`.
A paste SHALL go into the field with each line break as a space.
A text that is wider than the field SHALL scroll with the caret.
`lott` MUST NOT mask the text of a field, because the protocol forbids secrets in a form.

#### Scenario: Text shows as typed
- **WHEN** the focus is on a `string` field with the label `Token name` and the user types `hunter2`
- **THEN** the field shows `hunter2`

#### Scenario: Paste with two lines
- **WHEN** the focus is on a text field and the user pastes the lines `a` and `b`
- **THEN** the field shows `a b`

### Requirement: Choice fields
In a choice list, `up` and `down` SHALL move a cursor between the entries.
`form.toggle` SHALL select the entry of the cursor.
In a single choice list a new selection SHALL replace the selection from before. `form.toggle` on the selected entry SHALL clear it.
In a multi choice list `form.toggle` SHALL add the entry to the selection or remove it.

#### Scenario: Single choice
- **WHEN** a single choice list has the entries `a` and `b` with `a` selected, and the user presses `Down` and `Space`
- **THEN** the list shows `( ) a` and `(x) b`

#### Scenario: Multi choice
- **WHEN** a multi choice list has the entries `a`, `b` and `c` with no selection, and the user presses `Space`, `Down`, `Down` and `Space`
- **THEN** the list shows `[x] a`, `[ ] b` and `[x] c`

#### Scenario: Clear a single choice
- **WHEN** a single choice list shows `(x) a` with the cursor on `a` and the user presses `Space`
- **THEN** the list shows `( ) a`

### Requirement: Leave a choice list
`down` on the last entry of a choice list SHALL move the focus to the next field or button.
`up` on the first entry SHALL move the focus to the field before.
`form.next` with the key `tab`, and `form.previous` with the key `shift+tab`, SHALL leave the list from each entry.

#### Scenario: Down on the last entry
- **WHEN** the cursor is on the last entry of a choice list and the user presses `Down`
- **THEN** the focus is on the next field

#### Scenario: Tab in the middle of a list
- **WHEN** the cursor is on the first of 5 entries and the user presses `Tab`
- **THEN** the focus is on the next field

### Requirement: Default values
A field SHALL start with the `default` of its property.
A choice list SHALL start with its default entries selected. `lott` SHALL ignore a default that is not an entry of the list.
A field with no default SHALL start empty. A `boolean` field with no default SHALL start with no entry selected.

#### Scenario: Defaults of three fields
- **WHEN** a form has a `string` property with `default` `main`, a `boolean` property with `default` `true` and an `array` property with `default` `["a"]`
- **THEN** the form shows the text `main`, `(x) Yes` and `[x] a`

#### Scenario: Boolean with no default
- **WHEN** a form has a `boolean` property with no `default`
- **THEN** the field shows `( ) Yes` and `( ) No`

#### Scenario: Default that is not an entry
- **WHEN** a `string` property has `enum` `["a","b"]` and `default` `z`
- **THEN** the list shows `( ) a` and `( ) b`

### Requirement: Focus in a form
The first field SHALL have the focus when the form shows. With no field, `Submit` SHALL have the focus.
`form.next` and `form.previous` SHALL move the focus in this order: the fields, `Submit`, `Decline`.
After `Decline`, `form.next` SHALL go to the first field.
`form.accept` on a field SHALL go to the next field or button.

#### Scenario: Enter goes to the next field
- **WHEN** a form has the fields `name` and `port`, the focus is on `name` and the user presses `Enter` after the key guard
- **THEN** the focus is on `port`
- **AND** `lott` sends no response

#### Scenario: Focus goes round
- **WHEN** the focus is on `Decline` and the user presses `Tab`
- **THEN** the focus is on the first field

### Requirement: Checks at submit
`form.accept` on `Submit` SHALL check each field with the check table.
When one field or more has a fault, `lott` SHALL send nothing.
The fault text SHALL show under each field with a fault, and the first such field SHALL get the focus.
The fault text of a field SHALL go away when the user changes that field.

#### Scenario: Check table
- **WHEN** a field has the rule and the value of a row of this table and the user submits the form
- **THEN** the fault text of that row shows under the field
- **AND** `lott` sends no response

| Rule of the property | Value | Fault text |
| --- | --- | --- |
| In `required` | Empty | `Required` |
| `type` `number` | `abc` | `Not a number` |
| `type` `integer` | `1.5` | `Not an integer` |
| `minLength` 3 | `ab` | `Too short (min 3)` |
| `maxLength` 5 | `abcdef` | `Too long (max 5)` |
| `minimum` 1 | `0` | `Too small (min 1)` |
| `maximum` 10 | `11` | `Too large (max 10)` |
| `format` `email` | `a.example` | `Not an email address` |
| `format` `uri` | `not a uri` | `Not a URI` |
| `format` `date` | `2026-02-30` | `Not a date (YYYY-MM-DD)` |
| `format` `date-time` | `tomorrow` | `Not a date and time` |
| `pattern` `^[a-z]+$` | `ABC` | `Does not match the pattern` |
| `minItems` 2 | One entry selected | `Select 2 or more` |
| `maxItems` 2 | Three entries selected | `Select 2 or fewer` |

#### Scenario: Two fields with a fault
- **WHEN** a form has the required fields `name` and `port`, the two are empty and the user submits the form
- **THEN** `Required` shows under `name` and under `port`
- **AND** the focus is on `name`

#### Scenario: Fault goes away
- **WHEN** `Required` shows under the field `name` and the user types `a` in that field
- **THEN** the field `name` shows no fault text

### Requirement: Rules of the checks
An empty field that is not required SHALL pass each check. A length SHALL count characters.
`email` SHALL need one `@` with text on each side and no space. `uri` SHALL need a scheme, `:` and more text.
`date` SHALL need a real date as `YYYY-MM-DD`. `date-time` SHALL need a date and time of RFC 3339.
`lott` SHALL check `pattern` only in v1, as a regular expression of ECMA 262. A pattern that is not valid SHALL pass each value.

#### Scenario: Empty optional field
- **WHEN** a `string` property has `minLength` 3 and `format` `email`, is not in `required`, and its field is empty at submit
- **THEN** the field shows no fault text

#### Scenario: Pattern that is not valid
- **WHEN** a v1 `string` property has `pattern` `[` and its field has the text `abc` at submit
- **THEN** the field shows no fault text

#### Scenario: Valid values
- **WHEN** fields with the formats `email`, `uri`, `date` and `date-time` have the values `a@b.example`, `https://a.example`, `2026-12-06` and `2026-12-06T14:05:09Z` at submit
- **THEN** no field shows a fault text

### Requirement: Accept answer of a form
When each field passes its checks, `lott` SHALL answer with the action `accept` and a `content` object.
`content` SHALL have one member for each field that has a value, with the name of the property.
A text SHALL be a JSON string. A number and an integer SHALL be a JSON number. A `boolean` SHALL be a JSON boolean.
A multi choice SHALL be a list of values in the order of the entries.
A field with no value, and a multi choice with no entry selected, SHALL have no member.

#### Scenario: Answer with each type
- **WHEN** the user submits a form with the fields `name` as `db`, `port` (integer) as `5432`, `tls` (boolean) as `Yes`, `tags` (multi choice of `a`, `b`, `c`) as `a` and `c`, and `note` empty
- **THEN** `lott` answers with `{"action":"accept","content":{"name":"db","port":5432,"tls":true,"tags":["a","c"]}}`
- **AND** the form closes

#### Scenario: Titled single choice
- **WHEN** the user selects `Europe` in a field `region` whose `oneOf` has `const` `eu` with `title` `Europe`, and submits
- **THEN** the `content` of the answer has `"region":"eu"`

### Requirement: Decline and cancel
In each mode, `form.accept` on `Decline` SHALL answer with the action `decline`.
In each mode, `form.cancel` SHALL answer with the action `cancel`.
The two MUST NOT run the checks and MUST NOT interrupt the turn.
The question SHALL then close, and the next request of the queue SHALL show.

#### Scenario: Decline with an empty required field
- **WHEN** a form has an empty required field and the user presses `Enter` on `Decline` after the key guard
- **THEN** `lott` answers with `{"action":"decline"}`

#### Scenario: Esc in a form
- **WHEN** a form is open and the user presses `Esc`
- **THEN** `lott` answers with `{"action":"cancel"}`
- **AND** `lott` sends no `session/cancel`

### Requirement: Question of a tool call
When a question names a tool call that its session has, the line `For: <title>` SHALL show under the message.
The title SHALL be that of the tool call, by the title rule of the capability `tool-calls`.
With an unknown tool call ID, no such line SHALL show.

#### Scenario: Question tied to a tool call
- **WHEN** the session has the tool call `t4` with the title `Deploy to staging` and the agent sends a question with `toolCallId` `t4`
- **THEN** the form shows `For: Deploy to staging` under the message

#### Scenario: Unknown tool call
- **WHEN** the agent sends a question with `toolCallId` `zz` and the session has no such tool call
- **THEN** the form shows no line that starts with `For:`

### Requirement: Question with no session
A question with no session SHALL show over each view when no other dialog is open. This applies also to the start view and to the login view.
It MUST NOT wait for a session to be visible.
Each note of this capability for such a question SHALL show as a footer message with the same text.

#### Scenario: Question during a login
- **WHEN** no session exists, the login view is open and the agent `Fake Agent` sends a URL question with `requestId` 3 and no `sessionId`
- **THEN** the URL question shows with the line `Question from Fake Agent`

#### Scenario: Note of a question with no session
- **WHEN** the user accepts a URL question that has `requestId` 3 and no `sessionId`
- **THEN** the footer shows `Waiting for the browser step`

### Requirement: Long forms
A question SHALL take no more rows than the screen without the footer.
When the fields do not fit, the region of the fields SHALL scroll.
The line `Question from <agent name>` and the buttons SHALL always show.
The field with the focus, and the cursor row of a choice list, SHALL always be in view.

#### Scenario: Thirty fields
- **WHEN** the screen has 24 rows, a form has 30 text fields and the user presses `Tab` 20 times
- **THEN** field 21 is in view and has the focus
- **AND** the buttons `Submit` and `Decline` show

### Requirement: Layout of a URL question
A URL question SHALL show as a band with these parts, in this order: the title row `Question from <agent name>`, the message, the full URL, the line `Host: <host>` and the buttons.
The URL SHALL wrap and MUST NOT be cut.
`lott` MUST NOT load the URL.

#### Scenario: Device login
- **WHEN** the agent `Fake Agent` sends a question with `mode` `url`, `message` `Sign in to continue` and `url` `https://auth.example.com/device?code=ABCD`
- **THEN** the band shows `Question from Fake Agent`, `Sign in to continue`, `https://auth.example.com/device?code=ABCD` and `Host: auth.example.com`
- **AND** `lott` opens no network connection

#### Scenario: Long URL
- **WHEN** the screen is 40 columns wide and the URL has 150 characters
- **THEN** the band shows the 150 characters on 5 rows

### Requirement: Host of the URL
The host line SHALL show the host of the URL, without the user name, the password and the port.
When the host has a character that is not ASCII, the line SHALL also show the Punycode form in parentheses.
When the host has such a character, or a label that starts with `xn--`, the next line SHALL have the warning mark `!` in column 4, with the role `warning`, and `The host name has characters that are not ASCII`.
A URL with no host SHALL show `Host: none`.

#### Scenario: Host with a character that is not ASCII
- **WHEN** the `url` of a question is `https://exämple.com/login`
- **THEN** the band shows `Host: exämple.com (xn--exmple-cua.com)`
- **AND** the band shows `! The host name has characters that are not ASCII`

#### Scenario: Host in Punycode
- **WHEN** the `url` of a question is `https://xn--exmple-cua.com/login`
- **THEN** the band shows `Host: xn--exmple-cua.com` and the warning line

#### Scenario: User name that looks like a host
- **WHEN** the `url` of a question is `https://good.example@evil.example/login`
- **THEN** the band shows `Host: evil.example`

### Requirement: Buttons of a URL question
For a URL with the scheme `https` or `http`, the buttons SHALL be `Open`, `Copy URL` and `Decline`. `Open` SHALL have the focus.
For each other scheme, and for a URL with no host, the buttons SHALL be `Copy URL` and `Decline`. `Copy URL` SHALL have the focus.
A scheme SHALL match with no difference between upper and lower case.

#### Scenario: Web address
- **WHEN** the `url` of a question is `HTTPS://auth.example.com/x`
- **THEN** the dialog shows the buttons `Open`, `Copy URL` and `Decline`

#### Scenario: Other scheme
- **WHEN** the `url` of a question is `file:///etc/passwd`
- **THEN** the dialog shows the buttons `Copy URL` and `Decline`
- **AND** the dialog shows no `Open` button

### Requirement: Open the URL
`form.accept` on `Open` SHALL start the system opener with the URL as its one argument: `open` on macOS and `xdg-open` on Linux.
`lott` SHALL use no shell, and SHALL give the opener no terminal input and no terminal output.
When the opener starts and does not fail in 2 seconds, `lott` SHALL answer with the action `accept` and no `content`.
The 2 seconds are the time that the agent shutdown already uses.

#### Scenario: Opener works
- **WHEN** `xdg-open` is a program that exits with status 0, the URL is `https://auth.example.com/device?code=A&B` and the user presses `Enter` on `Open` after the key guard
- **THEN** `xdg-open` starts with the one argument `https://auth.example.com/device?code=A&B`
- **AND** `lott` answers with `{"action":"accept"}`

### Requirement: Opener that fails
The opener fails when it is missing or cannot start. It also fails when it exits with a status other than 0 in 2 seconds.
`lott` MUST NOT answer then. The URL SHALL stay on the screen with the line `Open it in your browser`.
The button `Continue` SHALL replace `Open`. `form.accept` on `Continue` SHALL answer with the action `accept`.

#### Scenario: No opener
- **WHEN** no `xdg-open` program is in `PATH` and the user presses `Enter` on `Open` after the key guard
- **THEN** the dialog shows `Open it in your browser` and the button `Continue`
- **AND** `lott` sends no response

#### Scenario: User confirms
- **WHEN** the dialog shows `Open it in your browser` and the user presses `Enter` on `Continue`
- **THEN** `lott` answers with `{"action":"accept"}`

### Requirement: Copy the URL
`form.accept` on `Copy URL` SHALL copy the URL and SHALL show the footer message `Copied the URL`.
It MUST NOT answer the question.
For an `https` or `http` URL, the dialog SHALL then show `Open it in your browser`. The button `Continue` SHALL replace `Open`.

#### Scenario: Copy and continue
- **WHEN** a URL question for `https://auth.example.com/x` is open and the user presses `Enter` on `Copy URL` after the key guard
- **THEN** the clipboard holds `https://auth.example.com/x`
- **AND** the footer message starts with `Copied the URL`
- **AND** the dialog stays open and shows the button `Continue`

#### Scenario: Copy a URL of a different scheme
- **WHEN** a URL question for `file:///etc/passwd` is open and the user presses `Enter` on `Copy URL` after the key guard
- **THEN** the clipboard holds `file:///etc/passwd`
- **AND** the dialog shows no `Continue` button

### Requirement: Browser step
After an `accept` answer to a URL question, `lott` SHALL write the note `Waiting for the browser step` in the session of the question.
When `elicitation/complete` arrives with the ID of that question, `lott` SHALL write the note `Browser step done`.
`lott` SHALL ignore `elicitation/complete` with an unknown ID, and with an ID that is already complete.

#### Scenario: Browser step ends
- **WHEN** the user accepts a URL question with `elicitationId` `e1` and the agent then sends `elicitation/complete` with `elicitationId` `e1`
- **THEN** the transcript shows the notes `Waiting for the browser step` and `Browser step done`, in this order

#### Scenario: Unknown and repeated ID
- **WHEN** the agent sends `elicitation/complete` with `elicitationId` `zz`, and then with `e1` a second time
- **THEN** the transcript shows no new note

#### Scenario: Declined question
- **WHEN** the user declines a URL question with `elicitationId` `e2` and the agent sends `elicitation/complete` with `elicitationId` `e2`
- **THEN** the transcript shows no note for it

### Requirement: Unknown mode
For a question with a mode other than `form` and `url`, `lott` SHALL answer with the JSON-RPC error -32602.
`lott` SHALL write the warning note `The agent asked a question in the unknown mode <mode>`.
No dialog SHALL open, and `lott` MUST NOT raise the event `needs_you`.

#### Scenario: Mode that lott does not know
- **WHEN** the agent sends `elicitation/create` with `mode` `voice` for the visible session
- **THEN** `lott` answers with the error code -32602
- **AND** the transcript shows `! The agent asked a question in the unknown mode voice`
- **AND** no dialog opens

### Requirement: Event for a question
Each question that `lott` shows or puts in the queue SHALL raise the event `needs_you` one time, when it arrives.
The capability `terminal-integration` owns the notification.

#### Scenario: Question of a session that is not visible
- **WHEN** the agent sends a form question for a live session that is not visible
- **THEN** `lott` raises `needs_you` one time
- **AND** `lott` does not raise it again when the form shows

### Requirement: No answer without the user
`lott` MUST NOT answer a question with `accept` or `decline` by itself.
`lott` SHALL send exactly one response for each question.
A question SHALL wait with no time limit.

#### Scenario: Long wait
- **WHEN** a form is open and the user presses no key for 10 minutes
- **THEN** `lott` sends no response
- **AND** the form is open

#### Scenario: Cancel after the answer
- **WHEN** the user submitted the form of the request with the JSON-RPC ID 9 and the agent then sends `$/cancel_request` with `requestId` 9
- **THEN** `lott` sends nothing
- **AND** the footer does not show `The agent withdrew the question`

### Requirement: Look of the focus in a form
The label of the field that has the focus SHALL have `❯` (ASCII `>`) in column 2, and SHALL be in bold.
The cursor entry of a choice list SHALL be a selected row, with the plane `selection_background`.
The button that has the focus SHALL have the role `attention` and the style bold. Each other button SHALL have the role `text_dim`. At the colour depth `none`, the button that has the focus SHALL also have the style underline.

#### Scenario: Focus on a field
- **WHEN** a form has the fields `name` and `port` and the focus is on `port`
- **THEN** the row of the label `port` has `❯` in column 2
- **AND** the row of the label `name` has no `❯`

#### Scenario: Focus on a button without colour
- **WHEN** `ui.colors` is `none` and the focus is on `Submit`
- **THEN** `Submit` has the styles bold and underline, and `Decline` has neither

### Requirement: Hints of a form
While a question has the keys, the footer SHALL show its hints by the key rule of the capability `status-line`.
The hints SHALL be: `choose` for `form.toggle`, only while the focus is on a choice; `next` for `form.next`; the verb of `form.accept`; and `cancel` for `form.cancel`.
The verb of `form.accept` SHALL be `next` on a field, and the name of the button in lower case on a button.

#### Scenario: Hints on a choice field
- **WHEN** the configuration changes no key and the focus is on a single choice list
- **THEN** the footer shows `Space choose  Tab next  Enter next  Esc cancel`

#### Scenario: Hints on the submit button
- **WHEN** the configuration changes no key and the focus is on `Submit`
- **THEN** the footer shows `Tab next  Enter submit  Esc cancel`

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
