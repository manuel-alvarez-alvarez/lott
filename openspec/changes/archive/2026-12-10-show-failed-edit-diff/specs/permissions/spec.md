## MODIFIED Requirements

### Requirement: Diff only in the band
While the band of a request shows the diff of a tool call, the transcript MUST NOT show the lines of that diff.
The tool row of that tool call SHALL show no diff until the request ends. After the request, the diff SHALL show where the detail shows a diff: in full detail, under an opened tool row, and under a failed tool call in compact detail.
The reason is that one diff in two places makes the user read it two times.

#### Scenario: Open run during a request
- **WHEN** a permission request for an `edit` tool call with a diff of 3 lines opens
- **THEN** the screen shows the 3 lines of the diff one time, in the band

#### Scenario: Diff after the answer
- **WHEN** the detail is full and the user answers a permission request of an `edit` tool call with a diff of 3 lines, with an option of kind `allow_once`
- **THEN** the 3 lines of the diff show under the tool row of the tool call

#### Scenario: Compact row after the answer
- **WHEN** the detail is compact and the user answers a permission request of an `edit` tool call with a diff of 3 lines, with an option of kind `allow_once`
- **THEN** the transcript shows the tool row of the edit and no line of the diff

#### Scenario: Compact row of an edit that fails after the answer
- **WHEN** the detail is compact, the user answers a permission request of an `edit` tool call with a diff of 3 lines, with an option of kind `allow_once`, and the tool call then gets the status `failed`
- **THEN** the 3 lines of the diff show under the tool row of the edit
