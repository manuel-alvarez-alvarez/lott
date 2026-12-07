# Tasks

Each group is one code task. Each code task ends with a program that works and with `just check` green.
Each code task writes one test for each scenario that it implements, and cites the scenario as [spec-workflow.md](../../../../docs/spec-workflow.md) tells.
A code task that implements a part of a capability names the requirements that it leaves for a later task in its report.
The fake agent learns the messages that the scenarios of the task need.

## 1. Foundation

- [x] 1.1 Add the crate `lott-host` with its layer rule in `scripts/check-layers.mjs`, `docs/guardrails.md` and `ARCHITECTURE.md`.
- [x] 1.2 Implement `configuration`: the file, the settings table, the order of the sources, the faults, the reload, and the state and cache directories.
- [x] 1.3 Implement `command-line`. Move the tests of the removed `agent-connection` requirements to it.
- [x] 1.4 Implement the action registry of `commands` and the contexts, key names, default keys and configuration of `keymap`.
- [x] 1.5 Implement the modified and the new requirements of `app-shell`: regions, live area, start view, overlays, layered `Ctrl+C`, quit, redraw.
- [x] 1.6 Implement the start probes, the extended keyboard protocol, the bracketed paste, the synchronized output, the cursor and the suspend of `terminal-integration`.

## 2. Protocol core

- [x] 2.1 Put the model of `design.md` in `lott-core`: sessions, entities, updates, activity, timeline items.
- [x] 2.2 Implement `acp-v1`: the client capabilities, the method gates, the tolerant decoding, the update mapping, the requests of the agent and the extensions.
- [x] 2.3 Implement the modified requirements of `agent-connection`, with the agent restart.
- [x] 2.4 Implement `content-safety`.
- [x] 2.5 Implement the protocol log and the log file of `diagnostics`.

## 3. First conversation

- [x] 3.1 Implement the first session and the session setup of `sessions`.
- [x] 3.2 Implement the editing, the line break, the paste and the placeholder of `composer`.
- [x] 3.3 Implement the submit, the status row, the turn end and the interrupt of `prompt-turn`.
- [x] 3.4 Implement the items, the message assembly, the Markdown, the thoughts, the notes, the follow and the scroll of `transcript`.
- [x] 3.5 Implement `status-line`.

## 4. Tools, permissions and plans

- [x] 4.1 Implement `tool-calls`: rows, detail, groups, diffs, display terminals, locations and stale tool calls.
- [x] 4.2 Implement `permissions`.
- [x] 4.3 Implement `plans`.
- [x] 4.4 Implement the notices and the compaction items of `transcript`.

## 5. Options, commands and queue

- [x] 5.1 Implement `session-config`.
- [x] 5.2 Implement the palette, the slash list, the agent commands and the help of `commands`.
- [x] 5.3 Implement the queue and the send-now action of `prompt-turn`.

## 6. Sessions

- [x] 6.1 Implement the live sessions, the marks, the switch actions and the session list of `sessions`.
- [x] 6.2 Implement open, close, delete, fork and rename, with the local session index.
- [x] 6.3 Implement `--continue`, `--resume`, the lines after the exit, and the sessions after an agent exit or restart.

## 7. Agents and login

- [x] 7.1 Implement the named agents and the agent picker of `agent-catalog`.
- [x] 7.2 Implement the registry index, the quarantine list, the consent, the install and the start commands of `agent-catalog`.
- [x] 7.3 Implement `authentication`.

## 8. Questions and subagents

- [x] 8.1 Implement `elicitation`.
- [x] 8.2 Implement `subagents`.

## 9. Composer and attachments

- [x] 9.1 Implement the history, the history search, the stash, the undo, the kill ring, the paste chips, the external editor and the prompt suggestions of `composer`.
- [x] 9.2 Implement `prompt-attachments`.
- [x] 9.3 Implement `shell-commands`.

## 10. Viewer, review and status

- [x] 10.1 Implement the viewer, the search, the copy, the export and the transcript at the exit of `transcript`.
- [x] 10.2 Implement `diff-review`.
- [x] 10.3 Implement the status view of `diagnostics`.

## 11. Terminal features and themes

- [x] 11.1 Implement `themes`.
- [x] 11.2 Implement the mouse, the clipboard, the notifications, the title, the progress, the program status and the hyperlinks of `terminal-integration`.

## 12. Vim mode

- [x] 12.1 Implement `vim-mode`.

## 13. Accessibility

- [x] 13.1 Implement the switches of `accessibility`.
- [x] 13.2 Implement the screen reader mode of `accessibility`.

## 14. ACP v2

- [x] 14.1 Turn on the SDK feature `unstable_protocol_v2` and implement `acp-v2`.
- [x] 14.2 Run in v2 each scenario of the other capabilities that names no wire name of only one version. The capability `acp-v2` gives the v2 form of each other scenario.

## 15. Archive

- [ ] 15.1 Make sure that a test cites each scenario of this change. Open: 47 scenarios have no test that proves them. The report of the task lists them.
- [x] 15.2 Update `README.md` and `ARCHITECTURE.md` for the new state of `lott`.
- [x] 15.3 Archive this change and validate the tree, as [spec-workflow.md](../../../../docs/spec-workflow.md) tells.
