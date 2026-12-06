# 0005: The supported platforms are Linux and macOS

- Status: accepted
- Date: 2026-12-06

## Decision

Support Linux and macOS. Do not support Windows.

## Evidence

- The hosts of the agents run Unix.
- Agents cannot reproduce a Windows failure.

## Rejected options

| Option | Reason |
| --- | --- |
| Linux, macOS and Windows | Agents cannot reproduce a Windows failure. |
| macOS only | It leaves out Linux. |
