## Terms

| Term | Meaning |
| --- | --- |
| Parent-death signal | The Linux signal that `prctl(PR_SET_PDEATHSIG)` asks for. The kernel sends it when the thread that started the process ends. |
| Starter thread | The thread of `lott-acp` that starts each agent process. |

## Decisions

### The fake agent uses the parent-death signal on Linux and a parent check on each system

| Option | Reason |
| --- | --- |
| Chosen: the signal on Linux, and a check of `getppid()` in each wait on each system | The signal stops an agent in a blocked read. The check covers macOS, and a parent that ended before the agent asked for the signal. |
| Only the check of `getppid()` | A read that blocks never checks. On Linux the signal costs one call. |
| Only the signal | macOS has no such signal. |

### `lott` starts each agent from one long thread

The kernel sends the parent-death signal when the starting thread ends, not when the process ends.
The supervisor thread starts the v1 agent after a downgrade, and then ends. That agent would then get `SIGKILL` while `lott` uses it.

| Option | Reason |
| --- | --- |
| Chosen: one starter thread that runs until `lott` exits | Each agent then gets the signal only at the end of `lott`. The change is local to `process.rs`. |
| The fake agent asks for no signal | The task asks for the signal on Linux. |
| Each caller keeps its thread alive | The supervisor would need to live as long as the agent that it did not start. |

### The wait limit has a variable

`LOTT_FAKE_AGENT_WAIT_LIMIT_MS` sets the limit of `WaitForFile`. A test can then prove the limit in less than one second.
The default stays 60 seconds.

### `lott` keeps its shutdown

`lott` already stops its agent on quit, `SIGINT`, `SIGTERM` and `SIGHUP`. It closes the input, waits 2 seconds and then kills the agent.
A `SIGKILL` of `lott` closes the input of the agent. An ACP agent ends at the end of its input. So `lott` gets no other change.
