# Architecture

`lott` is a set of layered Rust crates.
The [architecture decision](docs/decisions/0006-layered-architecture.md) gives the reasons.

## Crate map

| Crate | Role |
| --- | --- |
| `lott-core` | Base layer. All other layers of the program build on it. |
| `lott-acp` | Agent connection. It holds the [protocol seam](#protocol-seam). |
| `lott-tui` | Terminal user interface. It also builds the [gallery](docs/gallery.md) and the example program that writes it. |
| `lott-host` | Host work: configuration, state, and other operating system work. It is not the terminal or the protocol. |
| `lott` | The binary. It joins the other layers. |
| `lott-fake-agent` | Test support: a fake agent. |

```text
            lott (binary)
         /        |         \
  lott-acp    lott-tui    lott-host
         \        |         /
            lott-core
```

Each line shows a dependency that points down.

## Layer rules

| Crate | Workspace dependencies | External limits |
| --- | --- | --- |
| `lott-core` | None. | No ACP SDK, Ratatui or Crossterm. |
| `lott-acp` | Depends on `lott-core`. | Can depend on the ACP SDK. |
| `lott-tui` | Depends on `lott-core`. | Can depend on Ratatui and Crossterm. |
| `lott-host` | Depends on `lott-core`. | No ACP SDK, Ratatui or Crossterm. |
| `lott` | Can depend on `lott-core`, `lott-acp`, `lott-host` and `lott-tui`. | See the rules below. |
| `lott-fake-agent` | No rule. | Can depend on the ACP SDK. |

- Only `lott-acp` and `lott-fake-agent` can depend on the ACP SDK.
- Only `lott-tui` can depend on Ratatui or Crossterm.
- Another crate can depend on `lott-fake-agent` for tests only.

## Protocol seam

`lott-acp` is the version-neutral seam between the program and the protocol.
Keep each type and rule of one protocol version inside `lott-acp`.
The [protocol decision](docs/decisions/0007-acp-v1-default-v2-opt-in.md) names the versions.

`lott-core` defines the port to an agent: `AgentPort`, `AgentLink`, `AgentEvent` and `ModelCommand`.
The port holds no protocol type.
`lott-acp` implements the port:

- `process` starts, watches and stops the agent process. It does not depend on the protocol version.
- `v1` holds each type and rule of ACP v1, behind the `Protocol` trait of `process`.
  It reads each message as JSON and takes the known parts, as decision D2 of the [design](openspec/changes/archive/2026-12-07-add-conversation-tui/design.md#d2-tolerant-decoding) tells.
  It takes the JSON-RPC error codes from the official ACP Rust SDK.
- `v2` holds each type and rule of ACP v2, behind the same trait.
  It reuses the readers and writers of `v1` for the values that the two versions share.
  It takes the error codes and the idempotency key from the SDK feature `unstable_protocol_v2`.
  When the agent selects v1, it stops the agent and starts it again for v1, as decision D24 tells.

The protocol of the `AgentCommand` selects the module.
A new protocol version adds a module beside `v1` and `v2`. It changes no other crate.

## UI data flow

The UI data flows in one direction:

1. An event changes the state.
2. The view draws the state.

The view does not change the state.
A new input becomes a new event.

`lott-core` holds the state and the events. `lott-tui` holds the view and the terminal loop.
The screen reader mode is a second front end in `lott-tui`, as decision D21 of the [design](openspec/changes/archive/2026-12-07-add-conversation-tui/design.md#d21-screen-reader-mode-is-a-second-front-end) tells.
It reads the same state and prints lines in order on the primary screen. Its printer keeps only the memory of the lines that it printed.
The keys, the signals and the agent each have a thread that sends events to the loop.
When a timed part of the state ends, the loop sends a tick event.
When the state asks for an agent restart, the loop stops the agent and sends a start event. It then connects again.
The state ignores each agent event between the restart and the start event.
When the terminal size changes, the loop sends a resize event and draws again.
