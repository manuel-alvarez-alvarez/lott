# 0007: ACP v1 is the default, and ACP v2 is an option

- Status: accepted
- Date: 2026-12-06
- Replaces: [0002](0002-acp-v1-behind-a-seam.md)

## Decision

Speak ACP v1 by default. Speak ACP v2 only when the user sets it, while v2 is in Preview.
Give the user interface one data model that has the shape of v2.
Keep each protocol version behind the [seam](../../ARCHITECTURE.md#protocol-seam) in `lott-acp`.

The change `add-conversation-tui` specifies the two adapters.
The v2 adapter can be the last code task.

## Evidence

- All 41 agents that answered the test of the ACP registry speak v1. See the [survey](../research/tui-survey.md#what-the-agents-send).
- v2 is [in Preview](https://agentclientprotocol.com/announcements/acp-v2-preview.md) since 2026-11-20. Its text asks clients to keep v2 an option for users.
- The SDK holds v2 behind the feature `unstable_protocol_v2`.
- v2 gives a client more data: a session state, background work and display terminals. See the [survey](../research/tui-survey.md#what-acp-gives-a-client).
- A model with the shape of v2 can hold v1 data. The opposite is not true.

## Rejected options

| Option | Reason |
| --- | --- |
| v1 only, v2 in a later change | The user wants the two versions as the source of the data. |
| v2 as the default with a fallback to v1 | Most agents speak only v1, and v2 can still change. |
