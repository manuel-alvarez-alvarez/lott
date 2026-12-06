# 0001: The stack is Rust with Ratatui

- Status: accepted
- Date: 2026-12-06

## Decision

Write `lott` in Rust. Build the terminal UI with Ratatui.

## Evidence

- The ACP Rust and TypeScript SDKs [reached 1.0.0](https://agentclientprotocol.com/announcements/sdk-1-0-releases) on 2026-06-25.
- Codex CLI [uses Ratatui](https://github.com/openai/codex/blob/main/codex-rs/tui/Cargo.toml).
- A strict compiler gives agents mechanical feedback.
- Crates check layer boundaries at compile time.

## Rejected options

| Option | Reason |
| --- | --- |
| TypeScript with [OpenTUI](https://github.com/anomalyco/opentui) | It needs Bun and has weaker type checks. See the [correction](#correction-after-the-decision). |
| Go with Bubble Tea | ACP has no official Go SDK. [Community libraries](https://agentclientprotocol.com/libraries/community.md) exist. |
| Python with Textual | It needs a Python runtime. [Toad](https://github.com/batrachianai/toad) already uses it. |

## Correction after the decision

The user decided with the text "needs the Bun runtime".
The [OpenTUI core page](https://github.com/anomalyco/opentui/blob/main/packages/core/README.md) shows that this text is not exact.
`@opentui/core` runs on Bun 1.3.14 or later.
It also runs on Node.js 26.4.0 or later with ECMAScript modules and `--experimental-ffi`.
This correction came after the decision on 2026-12-06.
