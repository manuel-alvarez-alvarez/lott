## ADDED Requirements

### Requirement: Burst of events
An event waits when `lott` read it and did not apply it.
`lott` SHALL apply all events that wait, in the order of arrival, and then draw one frame for them.
The state and the effects of a burst SHALL be the same as for the same events with a frame between each two.

#### Scenario: Wheel steps in one write
- **WHEN** the terminal has synchronized output, the timeline has 500 rows and the terminal sends 40 wheel up steps over the transcript in one write
- **THEN** the screen shows the transcript 120 rows above the end
- **AND** `lott` writes 4 frames or fewer for the 40 steps

#### Scenario: Click after a wheel step in one write
- **WHEN** `ui.mouse` is `on` and one write has a wheel up step and then a click on the cell where a run row shows after that step
- **THEN** the run row opens

#### Scenario: Key after wheel steps in one write
- **WHEN** one write has 5 wheel up steps over the transcript and then the key `x`
- **THEN** the screen shows the transcript 15 rows above the end
- **AND** the draft is `x`

### Requirement: Wheel steps in a burst
Each wheel step of a burst SHALL scroll by 3 rows, with the clamp at each end applied to that step.
`lott` MUST NOT keep the part of a step that goes past an end.

#### Scenario: Steps past the top
- **WHEN** one write has 100 wheel up steps over a transcript of 60 rows of timeline and a view of 20 rows, and then one wheel down step
- **THEN** the view starts 3 rows below the first row of the timeline

#### Scenario: Change of direction
- **WHEN** the view is at the end of a timeline of 500 rows and one write has 10 wheel up steps and then 4 wheel down steps
- **THEN** the view is 18 rows above the end

#### Scenario: Steps past the end
- **WHEN** the view is 6 rows above the end and one write has 10 wheel down steps
- **THEN** the view is at the end and follows

### Requirement: Frame pacing
A wheel step MUST NOT make `lott` start a frame sooner than 16 ms after the start of the frame before (reason: one frame of a 60 Hz screen).
When 16 ms passed since that start, `lott` MUST NOT wait for more events before it draws.
While events continue to arrive, `lott` SHALL draw a frame at least each 50 ms (reason: a longer time shows as a stop).

#### Scenario: One step after a quiet time
- **WHEN** no frame started for 1 second and the terminal sends one wheel up step and nothing more
- **THEN** the screen shows the transcript 3 rows above the end

#### Scenario: Steps with short times between them
- **WHEN** the terminal has synchronized output, the timeline has 500 rows and the terminal sends 100 wheel up steps, one each 2 ms
- **THEN** `lott` writes no more frames than one for each 16 ms of that time, and one more

#### Scenario: Steps with no pause
- **WHEN** the terminal continues to send wheel up steps with no pause on a long timeline
- **THEN** `lott` writes a frame while the steps still arrive
