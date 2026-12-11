## MODIFIED Requirements

### Requirement: Icon set
Each icon that `lott` draws SHALL come from the icon table. Each icon SHALL have one meaning.
The icon form in effect SHALL select the column of the table: `nerd`, `unicode` or `ascii`.
The capability that draws an icon owns its place and its colour.
The code points are those of Nerd Fonts 3.5.1, Material Design icons (reason: the user selected the direction Duet, which uses them).

#### Scenario: Icon table
- **WHEN** `lott` draws the icon of a meaning of this table
- **THEN** the cell holds the character of its row, from the column of the icon form in effect

| Meaning | Nerd Font name | Nerd Font code point | Unicode | ASCII |
| --- | --- | --- | --- | --- |
| User message, composer | `nf-md-account_outline` | U+F0013 | `»` | `>` |
| Agent message | `nf-md-robot_outline` | U+F167A | `◇` | `~` |
| Thought | `nf-md-head_lightbulb_outline` | U+F1345 | `∴` | `:` |
| Question of the agent | `nf-md-chat_question_outline` | U+F1739 | `?` | `?` |
| Permission request | `nf-md-shield_key_outline` | U+F0BC5 | `⚑` | `!` |
| Tool kind `read` | `nf-md-file_document_outline` | U+F09EE | `≡` | `r` |
| Tool kind `edit` | `nf-md-pencil_outline` | U+F0CB6 | `✎` | `e` |
| Tool kind `delete` | `nf-md-delete_outline` | U+F09E7 | `⌫` | `d` |
| Tool kind `move` | `nf-md-file_move_outline` | U+F1031 | `⇄` | `m` |
| Tool kind `search` | `nf-md-magnify` | U+F0349 | `⌕` | `s` |
| Tool kind `execute` | `nf-md-console_line` | U+F07B7 | `▷` | `$` |
| Tool kind `fetch` | `nf-md-web` | U+F059F | `⇣` | `f` |
| Mode switch, tool kind `switch_mode` | `nf-md-circle_half_full` | U+F1396 | `◐` | `%` |
| Each other tool kind | `nf-md-wrench_outline` | U+F0BE0 | `•` | `t` |
| Subagent | `nf-md-rhombus_split_outline` | U+F14DD | `◈` | `&` |
| Image | `nf-md-image_outline` | U+F0976 | `▣` | `i` |
| Audio | `nf-md-volume_high` | U+F057E | `♪` | `a` |
| Resource link | `nf-md-open_in_new` | U+F03CC | `↗` | `^` |
| Folded item | `nf-md-chevron_right` | U+F0142 | `▸` | `>` |
| Open item | `nf-md-chevron_down` | U+F0140 | `▾` | `v` |
| Send | `nf-md-send_outline` | U+F1165 | `⏎` | `<` |
| Status `pending` | `nf-md-circle_outline` | U+F0766 | `○` | `o` |
| Status `in progress` | `nf-md-loading` | U+F0772 | `●` | `*` |
| Status `completed` | `nf-md-check_circle_outline` | U+F05E1 | `✓` | `+` |
| Status `failed` | `nf-md-close_circle_outline` | U+F015A | `✗` | `x` |
| Status `cancelled` | `nf-md-cancel` | U+F073A | `⊘` | `-` |
| Status `stopped` | `nf-md-stop_circle_outline` | U+F0667 | `◌` | `.` |
| Status `paused` | `nf-md-pause_circle_outline` | U+F03E6 | `‖` | `=` |
| Installed agent | `nf-md-check_circle` | U+F05E0 | `●` | `*` |

#### Scenario: Agent icon in each form
- **WHEN** the agent sends the message `ok` and the icon form is `nerd`, then `unicode`, then `ascii`
- **THEN** the gutter of the message holds U+F167A, then `◇`, then `~`

#### Scenario: Icons of the new rows
- **WHEN** the icon form is `nerd`, then `unicode`, then `ascii`, and the transcript shows the tool row of a search, a mode switch row and a Subagent item
- **THEN** column 1 of the tool row of the search holds U+F0349, then `⌕`, then `s`
- **AND** column 1 of the mode switch row holds U+F1396, then `◐`, then `%`
- **AND** column 1 of the Subagent item holds U+F14DD, then `◈`, then `&`

#### Scenario: No icon of a run
- **WHEN** a test reads the icon table
- **THEN** the table has no meaning `Run of tool calls`
