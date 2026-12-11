# test-fixtures Specification

## Purpose

The test fixtures start `lott` and the fake agent for the tests, and stop each process that they start.

## Requirements

### Requirement: Fake agent lifetime
The fake agent SHALL exit with status 125 when the process that started it ends during a `Sleep` or a `WaitForFile` step.
On Linux, the fake agent SHALL ask for `SIGKILL` when the thread that started it ends.
A `WaitForFile` step SHALL end after 60 seconds, or after the milliseconds of `LOTT_FAKE_AGENT_WAIT_LIMIT_MS`, with status 124 and a message on standard error.

#### Scenario: Parent ends during a wait
- **WHEN** the agent waits for a file and its `lott` gets `SIGKILL`
- **THEN** the agent process stops within 10 seconds

#### Scenario: Starting thread ends on Linux
- **WHEN** the agent reads its open input and the thread that started it ends
- **THEN** the agent process stops with `SIGKILL`

#### Scenario: File wait reaches its limit
- **WHEN** `LOTT_FAKE_AGENT_WAIT_LIMIT_MS` is `200` and the agent waits for a file that does not come
- **THEN** the agent exits with status 124 within 10 seconds
- **AND** standard error shows `fake-agent: timeout: never did not appear in 200 ms`

### Requirement: Test terminal cleanup
The drop of a test terminal SHALL send `SIGHUP` to its process, so that `lott` stops its agent.
If the process still runs after 5 seconds, the drop SHALL kill it. The drop SHALL then wait for its exit.

#### Scenario: Test ends while the agent waits
- **WHEN** a test drops its terminal while the agent of `lott` waits for a file
- **THEN** the agent process stops within 10 seconds
