# 0004: Eight guardrail checks run in `just check` and in CI

- Status: accepted
- Date: 2026-12-06

## Decision

Run these eight checks in `just check` and in CI:

1. Format.
2. Clippy, with warnings as errors.
3. Tests.
4. OpenSpec validation.
5. Layer-boundary check.
6. Dependency and licence audit.
7. Documentation link check.
8. Commit message check.

The [guardrails page](../guardrails.md) tells how each check works.

## Evidence

The OpenAI post on [harness engineering](https://openai.com/index/harness-engineering/) recommends these practices:

- Enforce layer rules as checks.
- Check the documentation in CI.
- Write lint messages that state the fix.

## Rejected options

| Option | Reason |
| --- | --- |
| A core set of four checks | It leaves out half of the selected checks. |
| A minimal set of three checks | It leaves out more than half of the selected checks. |
