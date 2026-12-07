## MODIFIED Requirements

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

## ADDED Requirements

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
