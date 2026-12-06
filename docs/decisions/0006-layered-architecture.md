# 0006: The architecture is layered crates with one-direction UI data flow

- Status: accepted
- Date: 2026-12-06

## Decision

Split `lott` into layered crates. Move the UI data in one direction.
The [architecture page](../../ARCHITECTURE.md) gives the crates, the rules and the flow.

## Evidence

- Ratatui is [a library](https://ratatui.rs/), so the project owns its structure.
- Snapshot tests can easily prove a view that only draws state.

## Rejected options

No rejected option is on record.

- The orchestrator put no alternative to the user for this decision.
- The orchestrator proposed it as a convention of the plan.
- The user accepted it with the plan on 2026-12-06.
