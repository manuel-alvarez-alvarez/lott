## Why

Both CI jobs fail because checkout initializes SHA-1 for a SHA-256 remote.

## What Changes

- Initialize checkout with SHA-256 on Linux and macOS.
- Test a fetch with the checkout configuration.
