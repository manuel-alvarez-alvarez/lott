## Why

A purge copied one configuration file to a temporary directory, which a purged directory could contain. It also ignored the other configuration path.

## What Changes

- Keep each configuration file in place during a purge. Keep the file that `LOTT_CONFIG` names and the file in `XDG_CONFIG_HOME` or `~/.config`.
