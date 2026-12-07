# lott

`lott` is a terminal user interface (TUI) for coding agents.
Its goal is to talk to coding agents through the [Agent Client Protocol](https://agentclientprotocol.com/) (ACP).

## Status

`lott` is in early development. No release exists.
`lott` is a conversation TUI. It starts an agent, and you talk to it in a session.
It speaks ACP v1 by default. ACP v2 is an option.
It has a transcript, a composer, permission dialogs, diffs, plans, subagents, shell commands, a command palette, themes, a vim mode and a screen reader mode.
You can pick an agent by name from a registry.
The specs in [openspec/specs/](openspec/specs/) state each behavior.

Start `lott` with the agent command after `--`:

```sh
lott -- <program> [<argument>...]
```

## Supported platforms

- Linux
- macOS

`lott` does not support Windows. See the [platform decision](docs/decisions/0005-platforms.md).

## Development

AI agents write and review all changes. Specs come before code.

- Agents start at [AGENTS.md](AGENTS.md).
- The design is in [ARCHITECTURE.md](ARCHITECTURE.md).
- All other pages are in the [documentation index](docs/index.md).

## License

[Apache License 2.0](LICENSE)
