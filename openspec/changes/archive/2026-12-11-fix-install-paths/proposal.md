## Why

A relative `CARGO_TARGET_DIR` made the script look in the wrong directory. A purge deleted the configuration file when it sat in a purged directory.

## What Changes

- Read the build output from the checkout when `CARGO_TARGET_DIR` is relative.
- Keep the configuration file when `--purge` removes a directory that holds it.
