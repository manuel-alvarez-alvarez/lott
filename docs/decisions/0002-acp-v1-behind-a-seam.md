# 0002: The protocol is ACP v1 behind a version-neutral seam

- Status: replaced by [0007](0007-acp-v1-default-v2-opt-in.md)
- Date: 2026-12-06

## Decision

Speak ACP v1. Put a version-neutral [seam](../../ARCHITECTURE.md#protocol-seam) in `lott-acp`.

## Evidence

- v1 is stable, and the registry agents speak it.
- v2 is [in Preview](https://agentclientprotocol.com/announcements/acp-v2-preview.md) since 2026-11-20. It is not frozen.
- v2 [removes the client file and terminal methods](https://agentclientprotocol.com/protocol/v2/migration.md).

## Rejected options

| Option | Reason |
| --- | --- |
| v2 only | v2 is not frozen, and the registry agents speak v1. |
| v1 and v2 together | It supports a second version that can still change. |
