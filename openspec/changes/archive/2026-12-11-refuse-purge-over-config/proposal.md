## Why

The user changed the rule for a configuration file inside a purged directory. The script must not try to keep the file in place. It must refuse the purge, so that the user decides.

## What Changes

- Remove the logic that keeps a configuration file inside a purged directory.
- Resolve the configuration path and the state and cache directories through every symbolic link.
- Refuse `--uninstall --purge`, and delete nothing, when the configuration file is inside the state or cache directory.
