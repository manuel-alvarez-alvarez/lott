# 0003: The spec framework is OpenSpec

- Status: accepted
- Date: 2026-12-06

## Decision

Write the specs with [OpenSpec](https://github.com/Fission-AI/OpenSpec).
The [spec workflow](../spec-workflow.md) tells how to use it.

## Evidence

- It keeps one living spec for each capability.
- A reviewer reviews each change as a delta against that spec. See the [Thoughtworks Radar entry](https://www.thoughtworks.com/radar/tools/openspec).
- It has a [validator](https://openspec.dev/docs/cli) that CI can run.
- Its format is neutral between agent vendors.

## Rejected options

| Option | Reason |
| --- | --- |
| [GitHub Spec Kit](https://github.com/github/spec-kit) | Its plan and task stages repeat the work of the orchestrator. |
| A plain convention | It needs its own validator. |
