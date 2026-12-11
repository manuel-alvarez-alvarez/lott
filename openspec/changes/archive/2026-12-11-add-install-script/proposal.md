## Why

A user who has a checkout of `lott` needs one command that installs the program and one command that removes it.

## What Changes

- Add the script `scripts/install.sh` that builds `lott` from the checkout and copies it to a directory.
- Add the option `--uninstall` that removes the program, and `--purge` that also removes the state and cache directories.
- Add the steps to the `README.md`.
