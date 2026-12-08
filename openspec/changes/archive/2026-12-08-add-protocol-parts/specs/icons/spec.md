## ADDED Requirements

### Requirement: Fork icon
The icon of the fork fact SHALL come from the fork icon table, in the column of the icon form in effect.
The capability `session-cursors` owns its place and its colour. The change `revamp-look` adds no row for this meaning.

#### Scenario: Fork icon table
- **WHEN** `lott` draws the fork fact in the icon form of a column
- **THEN** the icon is the character of that column

| Meaning | Nerd Font name | Nerd Font code point | Unicode | ASCII |
| --- | --- | --- | --- | --- |
| Fork point | `nf-md-source_fork` | U+F0617 | `⑂` | `Y` |

#### Scenario: Width of the fork icon
- **WHEN** the fork fact shows in each icon form
- **THEN** the icon takes 1 column
