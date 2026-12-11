## Why

Test runs left thousands of `fake-agent` processes behind on two hosts. Each process waited for a file in a deleted folder, 100 times a second, with no end.
A test must not leave a process that runs after it ends.

## What Changes

- The fake agent exits when the process that started it ends.
- On Linux, the fake agent asks the kernel for `SIGKILL` when the thread that started it ends.
- A `WaitForFile` step of the fake agent ends after 60 seconds.
- The drop of a test terminal lets `lott` stop its agent, then kills `lott` and waits for its exit.
- `lott` starts each agent process from one thread that runs until `lott` exits.

## Capabilities

- `agent-connection`: the thread that starts each agent process.
- `test-fixtures`: a new capability for the lifetime of the fake agent and the cleanup of the test terminal.
