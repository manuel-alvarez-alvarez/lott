## Why

When the state or cache path of `lott` was a link to `/`, the guard compared against `//*` and let the purge run `rm -rf /`.

## What Changes

- Refuse a purge of `/` with its own test in the script, before any removal.
- Add a scenario and a test that uses a stub `rm`, so that no test can remove the root.
