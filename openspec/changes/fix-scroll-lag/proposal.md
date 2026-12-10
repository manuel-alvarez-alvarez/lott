## Why

The terminal sends many wheel steps in a short time when the user scrolls fast.
`lott` draws one frame for each step, so the screen falls behind the wheel.
On a long timeline, each frame also builds the rows of its items again.
The transcript then continues to move after the user stops, and the movement is not smooth.

## What Changes

- Apply all events that wait, then draw one frame.
- Give the same result for a burst as for the same events with a frame between each two.
- Start at most one frame in 16 ms for wheel steps.
- Draw a frame at least each 50 ms while events continue to arrive.
- While the user scrolls, build the rows of only the items that come into view.
- Keep the wheel step of 3 rows, the clamps at the ends, the sticky prompt, the `↓ N new` row and the viewer cursor.
- The change adds no setting, no key and no animation.

## Capabilities

- `terminal-integration`: the burst of events, the wheel steps in a burst and the frame pacing.
- `transcript`: the scroll of a long timeline in the transcript and in the viewer.
