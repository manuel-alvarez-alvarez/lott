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

## Install

`lott` builds from a checkout. You need [Rust](https://rustup.rs) with `cargo`.

```sh
scripts/install.sh                  # installs to ~/.local/bin/lott
scripts/install.sh --prefix <dir>   # installs to <dir>/lott
```

The script warns when the directory is not in `PATH`.

## Uninstall

```sh
scripts/install.sh --uninstall                  # removes the program
scripts/install.sh --uninstall --purge          # also removes the state and cache directories
```

Add `--prefix <dir>` when you installed with it. `--purge` removes `$XDG_STATE_HOME/lott` and `$XDG_CACHE_HOME/lott`, or `~/.local/state/lott` and `~/.cache/lott`. The configuration file stays.
When the configuration path passes through the state or cache directory, also by a symbolic link, `--purge` fails and removes nothing. Move the file, then run the command again.
When the state or cache directory is a symbolic link, `--purge` removes the directory that it names and the link. It refuses a link to `/` or to the home directory.

## Development

AI agents write and review all changes. Specs come before code.

- Agents start at [AGENTS.md](AGENTS.md).
- The design is in [ARCHITECTURE.md](ARCHITECTURE.md).
- All other pages are in the [documentation index](docs/index.md).

## License

[Apache License 2.0](LICENSE)
