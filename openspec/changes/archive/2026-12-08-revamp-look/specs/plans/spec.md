## MODIFIED Requirements

### Requirement: Entry priority
An entry with the priority `high` SHALL show `!` and a space before its content, in each place that shows the content.
An entry with the priority `low` SHALL show `↓` (ASCII `v`) and a space before its content, in each place that shows the content.
An entry with the priority `medium` SHALL show no priority mark. An unknown priority SHALL show as `medium`.

#### Scenario: High priority
- **WHEN** the plan row shows the pending entry `Fix the build` with the priority `high` in a plan of 2 entries
- **THEN** the live area shows `Plan 0/2 ▸ ! Fix the build`

#### Scenario: Low and unknown priority
- **WHEN** the open plan has the pending entries `a` with the priority `low` and `b` with the priority `urgent`
- **THEN** the entries show `□ ↓ a` and `□ b`

#### Scenario: Low priority in ASCII
- **WHEN** `ui.ascii` is true and the open plan has the pending entry `a` with the priority `low`
- **THEN** the entry shows `[ ] v a`
