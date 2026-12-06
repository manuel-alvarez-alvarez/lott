# lott

`lott` is a terminal user interface (TUI) for coding agents.
Its goal is to talk to coding agents through the [Agent Client Protocol](https://agentclientprotocol.com/) (ACP).

## Status

`lott` is in early development. No release exists.
`lott` starts one agent, does the ACP v1 handshake and shows the agent name.
It quits when you press `Ctrl+C` two times within 2 seconds. It does not open a session yet.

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
