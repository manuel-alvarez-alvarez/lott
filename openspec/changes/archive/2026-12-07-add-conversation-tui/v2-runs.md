# ACP v2 runs of the other capabilities

This page lists each scenario of this change that is not in `acp-v1` or `acp-v2`, and its v2 run. Item 14.2 of [tasks.md](tasks.md) made the runs.

A test that runs in both versions has the trials `v1::<name>` and `v2::<name>`. To see them, run `cargo test -p lott-acp -p lott -- --list`.
A test that does not run in v2 has a comment `// Only v1:` with the reason.

| Result | Scenarios |
| --- | --- |
| Has a v2 run that passes | 398 |
| No v2 run: a wire name of only v1, or another rule in `acp-v2` | 54 |
| No v2 run: a wire name of only v2 | 11 |
| No v2 run: the test starts no agent or checks no ACP message | 43 |
| No v2 run: no test, and no ACP wire | 62 |
| No v2 run: the test has no ACP wire (a model, view, file or terminal rule) | 1326 |

## Scenarios with a v2 run

| Scenario | Runs |
| --- | --- |
| accessibility > Actions as slash commands > Action without a slash name | v1 and v2 |
| accessibility > Actions as slash commands > Actions without effect | v1 and v2 |
| accessibility > Actions as slash commands > Send now | v1 and v2 |
| accessibility > Agent message by paragraphs > Chunks of one paragraph | v1 and v2 |
| accessibility > Agent message by paragraphs > End of the turn | v1 and v2 |
| accessibility > Bell > Bell for a request | v1 and v2 |
| accessibility > Bell > Bell when the agent exits | v1 and v2 |
| accessibility > Bell settings > Bell at the end of a turn | v1 and v2 |
| accessibility > Bell settings > Bell is off | v1 and v2 |
| accessibility > Change of the visible session > Stored session with a long history | v1 and v2 |
| accessibility > Change of the visible session > Switch to a session with a request | v1 and v2 |
| accessibility > End of a form > Cancel command without a form | v1 and v2 |
| accessibility > End of a form > Decline a form | v1 and v2 |
| accessibility > End of a form > Two choices | v1 and v2 |
| accessibility > Escape sequences in the screen reader mode > Dumb terminal | v1 and v2 |
| accessibility > Escape sequences in the screen reader mode > Usual terminal | v1 and v2 |
| accessibility > Form answer that is not valid > Number that is not a choice | v1 and v2 |
| accessibility > Form answer that is not valid > Required field with an empty answer | v1 and v2 |
| accessibility > Forms in the screen reader mode > Two fields | v1 and v2 |
| accessibility > Help and agent commands in the screen reader mode > Agent commands | v1 and v2 |
| accessibility > Help and agent commands in the screen reader mode > Help list | v1 and v2 |
| accessibility > Input line > History | v1 and v2 |
| accessibility > Input line > Key of the full screen key map | v1 and v2 |
| accessibility > Input line > Send a prompt | v1 and v2 |
| accessibility > Input of more than one line > Paste of two lines | v1 and v2 |
| accessibility > Input of more than one line > Two lines | v1 and v2 |
| accessibility > Input while a request waits > Slash command during a request | v1 and v2 |
| accessibility > Input while a request waits > Text in place of a number | v1 and v2 |
| accessibility > Interrupt and quit in the screen reader mode > Clear the line | v1 and v2 |
| accessibility > Interrupt and quit in the screen reader mode > Interrupt a command before the line | v1 and v2 |
| accessibility > Interrupt and quit in the screen reader mode > Interrupt a turn | v1 and v2 |
| accessibility > Interrupt and quit in the screen reader mode > Quit with two keys | v1 and v2 |
| accessibility > Labelled items > Label table | v1 and v2 |
| accessibility > Long menus and row actions > Actions of a queued prompt | v1 and v2 |
| accessibility > Long menus and row actions > Filter a menu | v1 and v2 |
| accessibility > Long menus and row actions > Session list of 45 rows | v1 and v2 |
| accessibility > Mentions and shell commands in the input > Mention of a file | v1 and v2 |
| accessibility > Mentions and shell commands in the input > Shell command | v1 and v2 |
| accessibility > Menus > Cancel a menu | v1 and v2 |
| accessibility > Menus > Mode picker | v1 and v2 |
| accessibility > Menus > Number that is not in the menu | v1 and v2 |
| accessibility > Output during input > Agent writes while the user types | v1 and v2 |
| accessibility > Output during input > Request while the user types | v1 and v2 |
| accessibility > Output of the screen reader mode > Lines in order | v1 and v2 |
| accessibility > Output of the screen reader mode > Resize | v1 and v2 |
| accessibility > Permission requests in the screen reader mode > Cancel a request | v1 and v2 |
| accessibility > Permission requests in the screen reader mode > Long diff | v1 and v2 |
| accessibility > Permission requests in the screen reader mode > Request with a diff | v1 and v2 |
| accessibility > Progress in the screen reader mode > Connection | v1 and v2 |
| accessibility > Prompt of the user in the output > Direct prompt | v1 and v2 |
| accessibility > Prompt of the user in the output > Queued prompt | v1 and v2 |
| accessibility > Same behaviour in the two front ends > Same permission answer | v1 and v2 |
| accessibility > Same behaviour in the two front ends > Same queue rule | v1 and v2 |
| accessibility > Screen reader mode > Mode from the option | v1 and v2 |
| accessibility > Screen reader mode > Mode from the setting | v1 and v2 |
| accessibility > Sessions in the screen reader mode > Other session needs the user | v1 and v2 |
| accessibility > Status lines > Short turn | v1 and v2 |
| accessibility > Status lines > Turn that the user interrupted | v1 and v2 |
| accessibility > Terminal for the screen reader mode > Output on a pipe | v1 and v2 |
| accessibility > Tool calls in the screen reader mode > Completed tool call | v1 and v2 |
| accessibility > Tool calls in the screen reader mode > Failed tool call | v1 and v2 |
| agent-catalog > Environment of a named agent > Entry replaces a variable | v1 and v2 |
| agent-catalog > Faults of a named agent > Entry without a command | v1 and v2 |
| agent-catalog > Installed version > Start without the network | v1 and v2 |
| agent-catalog > Named agent > Named agent with arguments | v1 and v2 |
| agent-catalog > Quarantined agent > Named agent with a quarantined name | v1 and v2 |
| agent-catalog > Resolution order > Configured name hides a registry ID | v1 and v2 |
| agent-catalog > Time of the index request > Program after the separator | v1 and v2 |
| agent-catalog > Use of the agent picker > Start a named agent | v1 and v2 |
| agent-connection > Agent exit > Agent closes its output | v1 and v2 |
| agent-connection > Agent exit > Agent killed by a signal | v1 and v2 |
| agent-connection > Agent exit > Exit after the handshake | v1 and v2 |
| agent-connection > Agent exit > Exit before the response | v1 and v2 |
| agent-connection > Agent name > Agent offers authentication methods | v1 and v2 |
| agent-connection > Agent name > Agent with a title | v1 and v2 |
| agent-connection > Agent name > Agent without a title | v1 and v2 |
| agent-connection > Agent name > Agent without agent information | v1 and v2 |
| agent-connection > Agent restart > Restart after an exit | v1 and v2 |
| agent-connection > Connection state > Agent has not answered | v1 and v2 |
| agent-connection > Connection state > Slow agent | v1 and v2 |
| agent-connection > Handshake failure > Error response | v1 and v2 |
| agent-connection > Handshake failure > Invalid output | v1 and v2 |
| agent-connection > Handshake failure > Invalid result | v1 and v2 |
| agent-connection > Messages after the handshake > Notification and invalid line | v1 and v2 |
| agent-connection > Messages after the handshake > Request from the agent | v1 and v2 |
| agent-connection > One agent process > Agent exits | v1 and v2 |
| agent-connection > One agent process > Successful run | v1 and v2 |
| agent-connection > Quit in each connection state > Quit after a failure | v1 and v2 |
| agent-connection > Quit in each connection state > Quit during the handshake | v1 and v2 |
| app-shell > Quit key > Ctrl+C interrupts a command before the draft | v1 and v2 |
| app-shell > Quit key > Ctrl+C interrupts the turn | v1 and v2 |
| app-shell > Quit key > User presses Ctrl+C | v1 and v2 |
| authentication > Agent during a login command > Update during the login command | v1 and v2 |
| authentication > Auth methods of the agent > Two methods | v1 and v2 |
| authentication > Cancel of a login request > Agent confirms the cancel | v1 and v2 |
| authentication > Cancel of a login request > User cancels the wait | v1 and v2 |
| authentication > Cause of a failed login command > Command killed by a signal | v1 and v2 |
| authentication > End of a login command > Command fails | v1 and v2 |
| authentication > Environment and streams of a login command > Child reads from the terminal | v1 and v2 |
| authentication > Environment and streams of a login command > Entry replaces a variable | v1 and v2 |
| authentication > Environment entries of a login command > User turns an entry off | v1 and v2 |
| authentication > Failed action after a login > Prompt runs again | v1 and v2 |
| authentication > Login need > New session needs a login | v1 and v2 |
| authentication > Login need > Prompt needs a login | v1 and v2 |
| authentication > Login need > Second error while the view is open | v1 and v2 |
| authentication > Login with an agent method > User selects an agent method | v1 and v2 |
| authentication > New agent process after a login command > Login command succeeds | v1 and v2 |
| authentication > New agent process after a login command > New process fails the handshake | v1 and v2 |
| authentication > Result of a login request > Login fails | v1 and v2 |
| authentication > Result of a login request > Login succeeds | v1 and v2 |
| authentication > Risky environment entries > Risky entry stays off | v1 and v2 |
| authentication > Risky environment entries > User turns a risky entry on | v1 and v2 |
| authentication > Second login need for the same action > Agent refuses again | v1 and v2 |
| authentication > Second login need for the same action > New action of the user | v1 and v2 |
| authentication > Sessions after a login command > Failed new session | v1 and v2 |
| authentication > Sessions after a login command > Failed prompt in the visible session | v1 and v2 |
| authentication > Signals and keys during a login command > User presses Ctrl+C | v1 and v2 |
| authentication > Start of a login command > Argument with shell characters | v1 and v2 |
| authentication > Start of a login command > Run of a standard method | v1 and v2 |
| command-line > Agent program after the separator > Command with arguments | v1 and v2 |
| command-line > Agent program after the separator > Option name after the separator | v1 and v2 |
| command-line > Arguments from left to right > Help as a value | v1 and v2 |
| command-line > Command forms > Agent name | v1 and v2 |
| command-line > Command forms > Program after the separator | v1 and v2 |
| command-line > Default agent > Agent name wins over the default | v1 and v2 |
| command-line > Default agent > Default agent from the configuration | v1 and v2 |
| command-line > First prompt option > First prompt after a resume | v1 and v2 |
| command-line > First prompt option > First prompt of a new session | v1 and v2 |
| command-line > First prompt option > Session does not open | v1 and v2 |
| command-line > Session ID of the resume option > No session ID before the separator | v1 and v2 |
| composer > Composer under a dialog > Draft across a permission dialog | v1 and v2 |
| composer > External editor run > Agent works while the editor runs | v1 and v2 |
| composer > External editor run > Screen during and after the editor | v1 and v2 |
| diagnostics > Copy from the log > Copy a message | v1 and v2 |
| diagnostics > Data of a log entry > Entry of a request | v1 and v2 |
| diagnostics > Data of a log entry > Entry of an invalid line | v1 and v2 |
| diagnostics > Fault of the log file > Directory that does not exist | v1 and v2 |
| diagnostics > Fault of the log file > Write fault during the run | v1 and v2 |
| diagnostics > Log file > Invalid line and error output | v1 and v2 |
| diagnostics > Log file > Lines of a handshake | v1 and v2 |
| diagnostics > Log is not in the transcript > Unknown notification | v1 and v2 |
| diagnostics > Long line of the agent error output > Line of 1 MiB | v1 and v2 |
| diagnostics > Marks for ignored messages > Message that lott applies | v1 and v2 |
| diagnostics > Marks for ignored messages > Reason table | v1 and v2 |
| diagnostics > Path and mode of the log file > File that exists | v1 and v2 |
| diagnostics > Path and mode of the log file > New file | v1 and v2 |
| diagnostics > Path and mode of the log file > No log file | v1 and v2 |
| diagnostics > Protocol log in memory > Log after a new agent process | v1 and v2 |
| diagnostics > Protocol log view > Agent that did not start | v1 and v2 |
| diagnostics > Protocol log view > Open with the key | v1 and v2 |
| diagnostics > Secrets in the diagnostics > Environment of a terminal auth method | v1 and v2 |
| elicitation > Accept answer of a form > Answer with each type | v1 and v2 |
| elicitation > Browser step > Browser step ends | v1 and v2 |
| elicitation > Layout of a URL question > Device login | v1 and v2 |
| elicitation > No answer without the user > Cancel after the answer | v1 and v2 |
| elicitation > Open the URL > Opener works | v1 and v2 |
| elicitation > Opener that fails > No opener | v1 and v2 |
| elicitation > Opener that fails > User confirms | v1 and v2 |
| elicitation > Unknown mode > Mode that lott does not know | v1 and v2 |
| permissions > A reject option is an answer > Reject and continue | v1 and v2 |
| permissions > Answer > Answer on the wire | v1 and v2 |
| permissions > Esc interrupts the turn > Esc in a dialog | v1 and v2 |
| permissions > One response for each request > Cancel after the answer | v1 and v2 |
| permissions > Permission request > Request changes the title | v1 and v2 |
| permissions > Permission request > Request for an unknown tool call | v1 and v2 |
| permissions > Withdrawn request > Agent cancels the request | v1 and v2 |
| prompt-attachments > Chips in the user message > User message of a prompt with a file | v1 and v2 |
| prompt-attachments > Embedded file > Small text file | v1 and v2 |
| prompt-attachments > Image block > Prompt with an image | v1 and v2 |
| prompt-attachments > Linked file > Fields of a link | v1 and v2 |
| prompt-attachments > Linked file > Link of a directory | v1 and v2 |
| prompt-attachments > Mention text that the user did not accept > Typed path without an accept | v1 and v2 |
| prompt-attachments > No audio > Dropped audio file | v1 and v2 |
| prompt-turn > Agent command as a prompt > Agent command in a busy session | v1 and v2 |
| prompt-turn > Continue a paused queue > New prompt goes first | v1 and v2 |
| prompt-turn > Continue a paused queue > Send the first queued prompt | v1 and v2 |
| prompt-turn > Interrupt layers > Busy session | v1 and v2 |
| prompt-turn > Interrupt layers > Idle session | v1 and v2 |
| prompt-turn > Interrupt layers > Shell command in a busy session | v1 and v2 |
| prompt-turn > Interrupt of a turn > Interrupt a running turn | v1 and v2 |
| prompt-turn > Interrupt of a turn > Permission request at the interrupt | v1 and v2 |
| prompt-turn > No prompt without the user > Prompt suggestion arrives | v1 and v2 |
| prompt-turn > No prompt without the user > Session message arrives | v1 and v2 |
| prompt-turn > Notification events > Event table | v1 and v2 |
| prompt-turn > Paused queue > Turn ends with an error | v1 and v2 |
| prompt-turn > Paused queue > Turn ends with an interrupt | v1 and v2 |
| prompt-turn > Prompt for a session that is not ready > Prompt while the session starts | v1 and v2 |
| prompt-turn > Prompt for a session that is not ready > Session becomes ready | v1 and v2 |
| prompt-turn > Queue a prompt > Enter in a busy session | v1 and v2 |
| prompt-turn > Queue after a normal end > Session that is not visible | v1 and v2 |
| prompt-turn > Queue after a normal end > Turn ends with a queue | v1 and v2 |
| prompt-turn > Queue of each session > Agent exits with a queue | v1 and v2 |
| prompt-turn > Queue of each session > Pull a prompt back after the agent exited | v1 and v2 |
| prompt-turn > Second interrupt > Two interrupts | v1 and v2 |
| prompt-turn > Sessions that take no prompt > Agent exited | v1 and v2 |
| prompt-turn > Status row > Status table | v1 and v2 |
| prompt-turn > Submit in an idle session > Send a prompt | v1 and v2 |
| prompt-turn > Turn summary > No summary after an error | v1 and v2 |
| prompt-turn > Turn summary > Summary with token use | v1 and v2 |
| session-config > Boolean options > Boolean mode option | v1 and v2 |
| session-config > Change a value in the config list > Boolean option | v1 and v2 |
| session-config > Change that the user asked for > Update while a set request is pending | v1 and v2 |
| session-config > Change that the user asked for > User changes the mode | v1 and v2 |
| session-config > Each list replaces the full list > Change of the model changes the levels | v1 and v2 |
| session-config > Each list replaces the full list > Option leaves the list | v1 and v2 |
| session-config > Order of the values > Values in groups | v1 and v2 |
| session-config > Session defaults > Stored session | v1 and v2 |
| session-config > Set request > Agent refuses the value | v1 and v2 |
| session-config > Set request > Set a model | v1 and v2 |
| sessions > Additional directories > Agent takes more directories | v1 and v2 |
| sessions > Additional directories > Agent takes no more directories | v1 and v2 |
| sessions > Agent part of the resume hint > Argument with a space | v1 and v2 |
| sessions > Agent part of the resume hint > Named agent | v1 and v2 |
| sessions > Close a session > Agent no longer has the session | v1 and v2 |
| sessions > Close a session > Close fails | v1 and v2 |
| sessions > Close a session > Close with the capability | v1 and v2 |
| sessions > Close a session > Disconnected session | v1 and v2 |
| sessions > Close confirmation > Busy session | v1 and v2 |
| sessions > Close confirmation > Idle session with a queue | v1 and v2 |
| sessions > Close confirmation > Idle session with no queue | v1 and v2 |
| sessions > Close confirmation > User answers no | v1 and v2 |
| sessions > Confirmation dialog > Enter | v1 and v2 |
| sessions > Confirmation dialog > Escape | v1 and v2 |
| sessions > Confirmation dialog > Yes with a letter | v1 and v2 |
| sessions > Continue the last session > Newest session on the second page | v1 and v2 |
| sessions > Continue the last session > Very long list | v1 and v2 |
| sessions > Continue with no earlier session > No session in this directory | v1 and v2 |
| sessions > Delete a stored session > Agent cannot delete | v1 and v2 |
| sessions > Delete a stored session > Agent no longer has the session | v1 and v2 |
| sessions > Delete a stored session > Delete a stored session | v1 and v2 |
| sessions > Delete a stored session > User answers no | v1 and v2 |
| sessions > Delete on a live row > Delete key on a live session | v1 and v2 |
| sessions > Draft and queue after a setup failure > New try after a failure | v1 and v2 |
| sessions > Failure of the session list > Error on the second page | v1 and v2 |
| sessions > Failure of the session list > Try again | v1 and v2 |
| sessions > Filter of the session list > Filter by title | v1 and v2 |
| sessions > First session > Session in the directory of the run | v1 and v2 |
| sessions > First session > Session is ready | v1 and v2 |
| sessions > Fork a session > Agent cannot fork | v1 and v2 |
| sessions > Fork a session > Fork a stored session from the list | v1 and v2 |
| sessions > Fork a session > Fork the visible session | v1 and v2 |
| sessions > Live session limit > New session at the limit | v1 and v2 |
| sessions > Local session index > Index is full | v1 and v2 |
| sessions > Local session index > New session is in the index | v1 and v2 |
| sessions > Next session that waits > Jump to the session that waits | v1 and v2 |
| sessions > No resume hint > Session with no prompt | v1 and v2 |
| sessions > No resume hint > Setting is off | v1 and v2 |
| sessions > Open failure > Agent does not know the session | v1 and v2 |
| sessions > Open failure > Other error | v1 and v2 |
| sessions > Open failure at the start > List fails | v1 and v2 |
| sessions > Open failure with a cut history > Agent exits in a replay | v1 and v2 |
| sessions > Open failure with a cut history > Error in the middle of a replay | v1 and v2 |
| sessions > Other sessions after a restart > Open fails after the restart | v1 and v2 |
| sessions > Other sessions after a restart > Three sessions before the restart | v1 and v2 |
| sessions > Rename a session > Agent cannot rename | v1 and v2 |
| sessions > Rename a session > Agent refuses the title | v1 and v2 |
| sessions > Rename a session > Title of the response | v1 and v2 |
| sessions > Rename input > Change the title in the input | v1 and v2 |
| sessions > Rename input > Empty text | v1 and v2 |
| sessions > Rename input > Escape | v1 and v2 |
| sessions > Resume hint at the exit > Disconnected session | v1 and v2 |
| sessions > Resume hint at the exit > One session with a prompt | v1 and v2 |
| sessions > Resume hint at the exit > Two sessions | v1 and v2 |
| sessions > Resume option > Escape makes a new session | v1 and v2 |
| sessions > Resume option > Resume with no ID | v1 and v2 |
| sessions > Session setup states > Agent has not answered | v1 and v2 |
| sessions > Session start failure > Agent needs a login | v1 and v2 |
| sessions > Session start failure > First session fails | v1 and v2 |
| sessions > Session that the agent lost > Prompt for a lost session | v1 and v2 |
| sessions > Sessions after a restart > Agent can resume | v1 and v2 |
| sessions > Sessions after the agent exits > Agent exits in a turn | v1 and v2 |
| sessions > Sessions after the agent exits > Permission dialog is open | v1 and v2 |
| sessions > State of each live session > Update for a session that is not visible | v1 and v2 |
| sessions > Stored sessions from the agent > Change to all directories | v1 and v2 |
| sessions > Stored sessions from the agent > List of this directory | v1 and v2 |
| sessions > Stored sessions from the local index > Agent with a list | v1 and v2 |
| sessions > Time of the last activity > Time that is not valid | v1 and v2 |
| sessions > Timeline of a fork > Fork of a live session | v1 and v2 |
| sessions > Timeline of a fork > Fork of a stored session | v1 and v2 |
| sessions > Timeline of a fork > Tool call that still runs | v1 and v2 |
| sessions > View after a session leaves > Close the first session | v1 and v2 |
| sessions > View after a session leaves > Close the last live session | v1 and v2 |
| sessions > View after a session leaves > Close the second of three sessions | v1 and v2 |
| sessions > View after a session leaves > Escape from the list with no live session | v1 and v2 |
| shell-commands > Commands at a quit and at a close > Quit with a command | v1 and v2 |
| shell-commands > Interrupt of a command > Ctrl+C with a draft | v1 and v2 |
| shell-commands > Kill of a command > Command that ignores the interrupt | v1 and v2 |
| status-line > No footer in the screen reader mode > Screen reader mode | v1 and v2 |
| subagents > Child session that stops > Wait for the agent | v1 and v2 |
| subagents > End of a child session with its parent > Agent exits | v1 and v2 |
| subagents > Interrupt of a parent > Child reports the cancel | v1 and v2 |
| subagents > Interrupt of a parent > Request of a child at the interrupt of the parent | v1 and v2 |
| subagents > Label of a session message > Label table | v1 and v2 |
| subagents > Leave a child view > Back to the parent | v1 and v2 |
| subagents > Open a child view > Open from the list | v1 and v2 |
| subagents > Requests of a child session > Answer for a child | v1 and v2 |
| subagents > Session messages > Message to a child | v1 and v2 |
| subagents > Stop a child session > Stop a child from the list | v1 and v2 |
| subagents > Subagent item > Item of a running child | v1 and v2 |
| subagents > Subagents row > Children that work and wait | v1 and v2 |
| terminal-integration > Agent during a suspend > Agent writes while lott is stopped | v1 and v2 |
| terminal-integration > Automatic notification method > Automatic method table | v1 and v2 |
| terminal-integration > Changed cells only > One footer change | v1 and v2 |
| terminal-integration > Changed cells only > Redraw action | v1 and v2 |
| terminal-integration > Clipboard path > Automatic path on a local system | v1 and v2 |
| terminal-integration > Clipboard path > Automatic path over SSH | v1 and v2 |
| terminal-integration > Clipboard program > No program | v1 and v2 |
| terminal-integration > Clipboard program > Second program of the list | v1 and v2 |
| terminal-integration > Cursor > Cursor in a viewer | v1 and v2 |
| terminal-integration > Cursor > Cursor in the composer | v1 and v2 |
| terminal-integration > Extended keyboard protocol > Protocol off at the exit | v1 and v2 |
| terminal-integration > Extended keyboard protocol > Shift and Enter with the protocol | v1 and v2 |
| terminal-integration > Hyperlink on more than one row > Wrapped link | v1 and v2 |
| terminal-integration > Hyperlinks > Automatic value with a silent terminal | v1 and v2 |
| terminal-integration > Hyperlinks > Automatic value with an answer | v1 and v2 |
| terminal-integration > Hyperlinks > Link in an agent message | v1 and v2 |
| terminal-integration > Input decoding > Escape key alone | v1 and v2 |
| terminal-integration > Input decoding > Split arrow key | v1 and v2 |
| terminal-integration > Input decoding > Unknown sequence | v1 and v2 |
| terminal-integration > Late answers to the probes > Late background answer | v1 and v2 |
| terminal-integration > Message after a copy > Copy text of a different capability | v1 and v2 |
| terminal-integration > Message after a copy > Failed write | v1 and v2 |
| terminal-integration > Message after a copy > One line with a program | v1 and v2 |
| terminal-integration > Message after a copy > Three lines with the terminal clipboard | v1 and v2 |
| terminal-integration > Mouse click > Click during the key guard | v1 and v2 |
| terminal-integration > Mouse click > Click on plain text | v1 and v2 |
| terminal-integration > Mouse click > Click table | v1 and v2 |
| terminal-integration > Mouse selection > Drag over two rows | v1 and v2 |
| terminal-integration > Mouse selection > Key after a selection | v1 and v2 |
| terminal-integration > Mouse setting > Click with the wheel setting | v1 and v2 |
| terminal-integration > Mouse setting > Mouse off | v1 and v2 |
| terminal-integration > Mouse wheel > Wheel over the footer | v1 and v2 |
| terminal-integration > Mouse wheel > Wheel over the transcript | v1 and v2 |
| terminal-integration > No program status without support > Setting is off | v1 and v2 |
| terminal-integration > No program status without support > Terminal without the protocol | v1 and v2 |
| terminal-integration > No text from the clipboard > No clipboard query | v1 and v2 |
| terminal-integration > Notification events > Event table | v1 and v2 |
| terminal-integration > Notification events > Event that is off | v1 and v2 |
| terminal-integration > Notification events > Interrupt by the user | v1 and v2 |
| terminal-integration > Notification methods > Method table | v1 and v2 |
| terminal-integration > Notification text > Long title | v1 and v2 |
| terminal-integration > Notification text > Title with a field separator | v1 and v2 |
| terminal-integration > Notification text > Title with an escape character | v1 and v2 |
| terminal-integration > Paste and focus modes > Focus report | v1 and v2 |
| terminal-integration > Paste and focus modes > Paste with a line break | v1 and v2 |
| terminal-integration > Program status > Blocked wins over working | v1 and v2 |
| terminal-integration > Program status > Clear at the exit | v1 and v2 |
| terminal-integration > Program status > Program status table | v1 and v2 |
| terminal-integration > Progress report > Progress off | v1 and v2 |
| terminal-integration > Progress report > Turn of 25 seconds | v1 and v2 |
| terminal-integration > Progress report > Two sessions | v1 and v2 |
| terminal-integration > Restore of each terminal feature > Nothing to undo | v1 and v2 |
| terminal-integration > Restore of each terminal feature > Restore after a crash | v1 and v2 |
| terminal-integration > Restore of each terminal feature > Restore table | v1 and v2 |
| terminal-integration > Selection with the terminal > Hint in the help | v1 and v2 |
| terminal-integration > Selection with the terminal > No hint with the mouse off | v1 and v2 |
| terminal-integration > Sequences inside tmux > Notification inside tmux | v1 and v2 |
| terminal-integration > Sequences inside tmux > Title inside tmux | v1 and v2 |
| terminal-integration > Start probes > Probe table | v1 and v2 |
| terminal-integration > Start probes > Synchronized output is not known | v1 and v2 |
| terminal-integration > Start probes > Terminal answers only the last probe | v1 and v2 |
| terminal-integration > Suspend > Mouse after a resume | v1 and v2 |
| terminal-integration > Suspend > Suspend and resume | v1 and v2 |
| terminal-integration > Synchronized output > Frame with support | v1 and v2 |
| terminal-integration > Synchronized output > Frame without support | v1 and v2 |
| terminal-integration > Terminal clipboard > Short text | v1 and v2 |
| terminal-integration > Terminal clipboard > Text over the limit | v1 and v2 |
| terminal-integration > Terminal for a different program > External editor | v1 and v2 |
| terminal-integration > Terminal title > Title at the exit | v1 and v2 |
| terminal-integration > Terminal title > Title at the start | v1 and v2 |
| terminal-integration > Terminal title > Title off | v1 and v2 |
| terminal-integration > Terminal without the extended keyboard protocol > No flags without support | v1 and v2 |
| terminal-integration > Terminal without the extended keyboard protocol > Shift and Enter without the protocol | v1 and v2 |
| terminal-integration > Text of a mouse selection > Wrapped line | v1 and v2 |
| terminal-integration > Text of the terminal title > Escape character in a title | v1 and v2 |
| terminal-integration > Text of the terminal title > Title follows the session | v1 and v2 |
| terminal-integration > Text of the terminal title > Title follows the visible session | v1 and v2 |
| terminal-integration > Time limit of the probes > Terminal that does not answer | v1 and v2 |
| terminal-integration > Time of a notification > Terminal has the focus | v1 and v2 |
| terminal-integration > Time of a notification > Terminal lost the focus | v1 and v2 |
| terminal-integration > Time of a notification > Terminal without focus reports | v1 and v2 |
| tool-calls > Result of a stop request > Agent accepts the stop | v1 and v2 |
| tool-calls > Result of a stop request > Agent refuses the stop | v1 and v2 |
| tool-calls > Result of a stop request > Agent refuses the stop of a terminal | v1 and v2 |
| tool-calls > Result of a stop request > Other error of a stop | v1 and v2 |
| tool-calls > Tool calls when the agent exits > Agent exits during a command | v1 and v2 |
| transcript > Compaction items > Compaction table | v1 and v2 |
| transcript > Compaction items > Earlier items stay | v1 and v2 |
| transcript > Compaction items > Summary in chunks and then replaced | v1 and v2 |
| transcript > Notices are not history > Session opened again | v1 and v2 |
| transcript > Notices from the agent > Error notice during a turn | v1 and v2 |
| transcript > Notices from the agent > Unknown severity and Markdown marks | v1 and v2 |
| transcript > Notices from the agent > Warning notice | v1 and v2 |
| transcript > Transcript at the exit > Quit with the setting off | v1 and v2 |
| transcript > Transcript at the exit > Quit with the setting on | v1 and v2 |
| vim-mode > Escape key > Esc drops a pending count | v1 and v2 |
| vim-mode > Escape key > Esc in normal mode interrupts | v1 and v2 |
| vim-mode > Escape key > One Esc does not interrupt | v1 and v2 |

## Scenarios that do not apply to v2

| Scenario | Reason |
| --- | --- |
| agent-connection > Handshake failure > Other protocol version | Only v1: `lott` asks for version 1 in the scenario. In v2 the version 2 answer is the correct answer (acp-v2, Version of the response). |
| agent-connection > Initialize request > First message | Only v1: the scenario names `clientInfo`, `clientCapabilities` and `protocolVersion` 1 (acp-v2, Initialize parameters of version 2). |
| authentication > Cause of a failed login command > Program that does not exist | Only v1: the legacy terminal method is the `_meta` key `terminal-auth`, which v2 does not apply (acp-v2 > Meta of version 2). |
| authentication > Logout > Logout fails | Only v1: the scenario names `logout`. In v2, `agent.logout` needs one or more `authMethods`, and `lott` sends `auth/logout` (acp-v2 > Auth of version 2). |
| authentication > Logout > User logs out | Only v1: the scenario names `logout` and a v1 logout capability. In v2, `agent.logout` needs one or more `authMethods`, and `lott` sends `auth/logout` (acp-v2 > Auth of version 2). |
| command-line > Command forms > Option before the separator | The scenario is about the option `--protocol`. The test passes `--protocol 2` itself, so it already speaks v2. A second option is a usage error. |
| diagnostics > Capability lines of the status view > Agent that can load sessions | Only v1: the scenario names a version 1 result and `loadSession`. |
| diagnostics > Capability lines of the status view > Agent with the base of the protocol | Only v1: the scenario names a version 1 result and `agentCapabilities`. |
| diagnostics > Status values that are not known > Agent without agent information | Only v1: the scenario names `agentInfo`. v2 has `info` (acp-v2 > Agent information of version 2). |
| elicitation > Question that ends without the user > Interrupt with a question that waits | Only v1: the scenario names v1. acp-v2 > Waiting requests after an interrupt of version 2 gives the v2 rule. |
| permissions > Withdrawn request > Turn ends with an open request | Only v1: in v2 an `idle` state does not answer a waiting request (acp-v2 > Waiting requests after an interrupt of version 2). |
| prompt-turn > Note at the turn end > Error on the prompt request in v1 | Only v1: the scenario is the v1 rule ("in v1"). In v2 an error on `session/prompt` means that the agent did not take the prompt (acp-v2 > Prompt that the agent does not take). |
| prompt-turn > Prompt that the agent did not take > Error in v1 | Only v1: the scenario names a v1 agent. acp-v2 > Prompt that the agent does not take gives the v2 rule. |
| prompt-turn > Prompt that waits for the agent > Agent has not answered | Only v1: the test uses the v1 steering extension `_session/steering`. |
| prompt-turn > Prompt that waits for the agent > Agent refuses the prompt | Only v1: the test uses the v1 steering extension `_session/steering`. |
| prompt-turn > Prompt that waits for the agent > Agent takes a steered prompt | Only v1: the test uses the v1 steering extension `_session/steering`. |
| prompt-turn > Refusal in v1 > Refused prompt in v1 | Only v1: the scenario names the v1 response. In v2, `lott` does not change these items (prompt-turn > Refusal in v1, and the scenario Refused prompt in v2). |
| prompt-turn > Send now > Agent with steering | Only v1: the test uses the v1 steering extension `_session/steering`. |
| prompt-turn > Send now with an interrupt > Interrupt and send | Only v1: the scenario names a v1 agent. In v2, send now sends `session/prompt` at once (acp-v2 > Prompt request of version 2 > Send now in a running session). |
| prompt-turn > Send now with an interrupt > Turn ends after the interrupt | Only v1: the scenario names a v1 agent. In v2, send now sends `session/prompt` at once (acp-v2 > Prompt request of version 2 > Send now in a running session). |
| session-config > Config options that arrive later > Config options replace the synthetic option | Only v1: the scenario names `session/set_mode`, and v2 has no synthetic option from `modes` (acp-v2, Methods that version 2 does not have). |
| session-config > Config options that arrive later > Mode update for the synthetic option | Only v1: `current_mode_update` and `modes` do not exist in v2. |
| session-config > Config options that arrive later > Mode update with config options | Only v1: `current_mode_update` and `modes` do not exist in v2. |
| session-config > Note for a change by the agent > Agent changes a legacy mode | Only v1: `current_mode_update` and `modes` do not exist in v2. |
| session-config > Set request > Set a legacy mode | Only v1: v2 does not send `session/set_mode` (acp-v2, Methods that version 2 does not have). |
| session-config > Source of the options > Agent gives config options and modes | Only v1: the scenario names `modes`, and a v2 setup result gives no mode option from `modes` (acp-v2, Methods that version 2 does not have). |
| session-config > Source of the options > Agent gives only modes | Only v1: a v2 setup result gives no mode option from `modes` (acp-v2, Methods that version 2 does not have). |
| sessions > Additional directories > Stored session gets the same directories | Only v1: the scenario names `session/load` (acp-v2 > Methods that version 2 does not have). |
| sessions > Close without the capability > Busy session | Only v1: a v2 agent with sessions can always close them (acp-v2 > Capabilities of version 2). |
| sessions > Close without the capability > Idle session | Only v1: a v2 agent with sessions can always close them (acp-v2 > Capabilities of version 2). |
| sessions > Close without the capability > Late update | Only v1: a v2 agent with sessions can always close them, so lott drops no session (acp-v2 > Capabilities of version 2). |
| sessions > Continue the last session > Agent without a list | Only v1: a v2 agent with sessions can always list them (acp-v2, Capabilities of version 2). |
| sessions > Live session limit > Open a stored session at the limit | Only v1: the scenario names `session/load` (acp-v2 > Methods that version 2 does not have). |
| sessions > Loading session > Replay ends | Only v1: the scenario names `session/load` (acp-v2 > Methods that version 2 does not have). |
| sessions > No resume hint > Agent cannot open stored sessions | Only v1: a v2 agent with sessions can always resume them (acp-v2, Capabilities of version 2). |
| sessions > Open a stored session > Agent can do neither | Only v1: a v2 agent with sessions can always resume them (acp-v2 > Capabilities of version 2). |
| sessions > Open a stored session > Agent can load | Only v1: the scenario names `session/load` and a v1 agent. |
| sessions > Open a stored session > Agent can only resume | Only v1: the scenario is for a v1 agent. A v2 resume has a replay (acp-v2 > Open a stored session with a replay). |
| sessions > Open failure at the start > Agent cannot open stored sessions | Only v1: a v2 agent with sessions can always resume them (acp-v2, Capabilities of version 2). |
| sessions > Open failure at the start > Unknown session ID | Only v1: the scenario names a v1 agent and `session/load`. |
| sessions > Resume option > Resume by ID | Only v1: the scenario names a v1 agent and `session/load`. |
| sessions > Resume without history > Stored session opened with resume | Only v1: the scenario is for a v1 agent. A v2 resume has a replay (acp-v2 > Open a stored session with a replay). |
| sessions > Session actions on a session that is not ready > Reason table | Only v1: a row of the table names `session/load` (acp-v2 > Methods that version 2 does not have). |
| sessions > Session actions without a connection > Open a stored session after the agent exited | Only v1: a v2 agent with sessions can always list them, so the local index gives no stored row (acp-v2 > Capabilities of version 2). |
| sessions > Sessions after a restart > Agent can do neither | Only v1: a v2 agent with sessions can always resume them (acp-v2, Capabilities of version 2). |
| sessions > Sessions after a restart > Agent can only load | Only v1: the scenario names a v1 agent and `session/load`. |
| sessions > Stored sessions from the local index > Agent without a list | Only v1: a v2 agent with sessions can always list them (acp-v2 > Capabilities of version 2). |
| sessions > Stored sessions from the local index > Entry of a different agent | Only v1: a v2 agent with sessions can always list them, so the index gives no rows (acp-v2 > Capabilities of version 2). |
| terminal-integration > Text of a mouse selection > Diff with line numbers | Only v1: line numbers come from `oldText` and `newText`. A v2 diff shows its `patch` lines with no line numbers (acp-v2 > Diff content of version 2, tool-calls). |
| tool-calls > Stale tool calls at the end of a v1 turn > Interrupted turn | Only v1: the requirement is for v1 turns, and the scenario names the stop reason of the `session/prompt` response. |
| tool-calls > Stale tool calls at the end of a v1 turn > Turn ends with a tool call in progress | Only v1: the requirement is for v1 turns, and the scenario names the stop reason of the `session/prompt` response. |
| tool-calls > Stale tool calls at the end of a v1 turn > Update after the end of the turn | Only v1: the requirement is for v1 turns, and the scenario names the stop reason of the `session/prompt` response. |
| tool-calls > Tool calls of a session that loads > Replay with a completed tool call | Only v1: the scenario names the v1 update `tool_call` and a v1 load. v2 opens a stored session with `session/resume` (acp-v2 > Open a stored session with a replay). |
| tool-calls > Tool calls of a session that loads > Replay with an open tool call | Only v1: the scenario names `session/load` and the v1 update `tool_call`. v2 opens a stored session with `session/resume` (acp-v2 > Open a stored session with a replay). |

## Scenarios of v2 only

| Scenario | Reason |
| --- | --- |
| permissions > Subjects of a v2 request > Tool call subject | The scenario names `subject`, a wire name of only v2. It is not a run of item 14.2. No test cites it yet (item 15.1). |
| prompt-turn > Background work row > Empty list | The scenario names `state_update` and `background`, a wire name of only v2. It is not a run of item 14.2. No test cites it yet (item 15.1). |
| prompt-turn > Background work row > No report | The scenario names `state_update` and `background`, a wire name of only v2. It is not a run of item 14.2. No test cites it yet (item 15.1). |
| prompt-turn > Background work row > Three types of background work | The scenario names `state_update` and `background`, a wire name of only v2. It is not a run of item 14.2. No test cites it yet (item 15.1). |
| prompt-turn > Background work row > Word table | The scenario names `background`, a wire name of only v2. It is not a run of item 14.2. No test cites it yet (item 15.1). |
| prompt-turn > Event for a state that needs the user > State after a request | The scenario names `state_update`, a wire name of only v2. It is not a run of item 14.2. No test cites it yet (item 15.1). |
| prompt-turn > Event for a state that needs the user > State that needs the user in v2 | The scenario names `state_update`, a wire name of only v2. It is not a run of item 14.2. No test cites it yet (item 15.1). |
| prompt-turn > Notification events > Turn end in a replay | The scenario names `state_update`, a wire name of only v2. It is not a run of item 14.2. No test cites it yet (item 15.1). |
| prompt-turn > Prompt that the agent did not take > Error in v2 | The scenario names a v2 agent, a wire name of only v2. It is not a run of item 14.2. No test cites it yet (item 15.1). |
| prompt-turn > Prompt that waits for the agent > Agent of v2 takes the prompt | The scenario names a v2 agent and `messageId`, a wire name of only v2. It is not a run of item 14.2. No test cites it yet (item 15.1). |
| prompt-turn > Send now > Agent of v2 | The scenario names a v2 session, a wire name of only v2. It is not a run of item 14.2. No test cites it yet (item 15.1). |

## Scenarios whose test starts no agent

| Scenario | Reason |
| --- | --- |
| accessibility > Progress in the screen reader mode > Start failure | The test starts no agent, or checks no ACP message: screen_reader.rs |
| agent-catalog > Agent picker > No agent at all | The test starts no agent, or checks no ACP message: agent_catalog.rs |
| agent-catalog > Back from a consent or a download > Back with a named agent | The test starts no agent, or checks no ACP message: agent_catalog.rs |
| agent-catalog > Consent dialog > First start asks | The test starts no agent, or checks no ACP message: agent_catalog.rs |
| agent-catalog > Failure hints > Named agent without its program | The test starts no agent, or checks no ACP message: agent_catalog.rs |
| agent-catalog > Failure hints > Registry agent without npx | The test starts no agent, or checks no ACP message: agent_catalog.rs |
| agent-catalog > Faults of a named agent > Name that is not valid | The test starts no agent, or checks no ACP message: agent_catalog.rs |
| agent-catalog > Named agent > Command with a space | The test starts no agent, or checks no ACP message: agent_catalog.rs |
| agent-catalog > Quarantined agent > Quarantined agent on the command line | The test starts no agent, or checks no ACP message: agent_catalog.rs |
| agent-catalog > Registry switch > Registry off | The test starts no agent, or checks no ACP message: agent_catalog.rs |
| agent-catalog > Registry text is agent text > Escape sequence in a description | The test starts no agent, or checks no ACP message: agent_catalog.rs |
| agent-catalog > Resolution order > Name only in the registry | The test starts no agent, or checks no ACP message: agent_catalog.rs |
| agent-catalog > Use of the agent picker > Leave the picker | The test starts no agent, or checks no ACP message: agent_catalog.rs |
| app-shell > First screen > Start in a terminal | The test starts no agent, or checks no ACP message: app_shell.rs |
| app-shell > Lines after the exit > No session with a prompt | The test starts no agent, or checks no ACP message: app_shell.rs |
| app-shell > Terminal size change > Terminal shrinks | The test starts no agent, or checks no ACP message: app_shell.rs |
| command-line > Additional directories > Relative path | The test starts no agent, or checks no ACP message: command_line.rs |
| command-line > Additional directories > Same directory two times | The test starts no agent, or checks no ACP message: command_line.rs |
| command-line > Arguments from left to right > Fault before help | The test starts no agent, or checks no ACP message: command_line.rs |
| command-line > Arguments from left to right > Help before a fault | The test starts no agent, or checks no ACP message: command_line.rs |
| command-line > Default agent > Default agent that does not exist | The test starts no agent, or checks no ACP message: command_line.rs |
| command-line > Exit statuses > Exit status table | The test starts no agent, or checks no ACP message: command_line.rs |
| command-line > Exit statuses > Quit after an agent failure | The test starts no agent, or checks no ACP message: command_line.rs |
| command-line > Help option > Help on a pipe | The test starts no agent, or checks no ACP message: command_line.rs |
| command-line > Help option > Help with a broken configuration file | The test starts no agent, or checks no ACP message: command_line.rs |
| command-line > Options > Option table | The test starts no agent, or checks no ACP message: command_line.rs |
| command-line > Options > Value that starts with a hyphen | The test starts no agent, or checks no ACP message: command_line.rs |
| command-line > Options > Value with an equals sign | The test starts no agent, or checks no ACP message: command_line.rs |
| command-line > Order of the checks at the start > Configuration fault before the terminal check | The test starts no agent, or checks no ACP message: command_line.rs |
| command-line > Order of the checks at the start > Terminal check before the agent name | The test starts no agent, or checks no ACP message: command_line.rs |
| command-line > Order of the checks at the start > Usage error before the configuration file | The test starts no agent, or checks no ACP message: command_line.rs |
| command-line > Run with no agent > No agent and output on a pipe | The test starts no agent, or checks no ACP message: command_line.rs |
| command-line > Run with no agent > No agent in a terminal | The test starts no agent, or checks no ACP message: command_line.rs |
| command-line > Session ID of the resume option > One word after the resume option | The test starts no agent, or checks no ACP message: command_line.rs |
| command-line > Session ID of the resume option > Session ID before the separator | The test starts no agent, or checks no ACP message: command_line.rs |
| command-line > Unknown agent name > Name that nobody has | The test starts no agent, or checks no ACP message: command_line.rs |
| command-line > Unknown agent name > No configured agent and no registry | The test starts no agent, or checks no ACP message: command_line.rs |
| command-line > Unknown agent name > Registry is off | The test starts no agent, or checks no ACP message: command_line.rs |
| command-line > Usage error > Terminal and agent stay untouched | The test starts no agent, or checks no ACP message: command_line.rs |
| command-line > Usage error > Usage error and output on a pipe | The test starts no agent, or checks no ACP message: command_line.rs |
| command-line > Usage error > Usage error table | The test starts no agent, or checks no ACP message: command_line.rs |
| command-line > Version option > Version on a pipe | The test starts no agent, or checks no ACP message: command_line.rs |
| configuration > File that is not valid TOML at the start > Syntax fault | The test starts no agent, or checks no ACP message: configuration.rs |

## Scenarios with no test and no ACP wire

| Scenario | Reason |
| --- | --- |
| accessibility > Real cursor in a text input > Caret in a form field | No test cites it yet (item 15.1). It has no ACP wire: a key, view, file or terminal rule. |
| app-shell > Quit > Quit with no work | No test cites it yet (item 15.1). It has no ACP wire: a key, view, file or terminal rule. |
| composer > Draft of each session > Switch between two sessions | No test cites it yet (item 15.1). It has no ACP wire: a key, view, file or terminal rule. |
| composer > Trigger characters > Trigger table | No test cites it yet (item 15.1). It has no ACP wire: a key, view, file or terminal rule. |
| diagnostics > Secrets in the diagnostics > Environment of a named agent | No test cites it yet (item 15.1). It has no ACP wire: a key, view, file or terminal rule. |
| keymap > Contexts > Context key hides a global key | No test cites it yet (item 15.1). It has no ACP wire: a key, view, file or terminal rule. |
| keymap > Contexts > Context table | No test cites it yet (item 15.1). It has no ACP wire: a key, view, file or terminal rule. |
| keymap > Contexts > Dialog that opens under an overlay | No test cites it yet (item 15.1). It has no ACP wire: a key, view, file or terminal rule. |
| keymap > Contexts > Global key in an overlay | No test cites it yet (item 15.1). It has no ACP wire: a key, view, file or terminal rule. |
| keymap > Contexts > Viewer over a dialog | No test cites it yet (item 15.1). It has no ACP wire: a key, view, file or terminal rule. |
| keymap > Default keys of confirmations > Confirm with a letter | No test cites it yet (item 15.1). It has no ACP wire: a key, view, file or terminal rule. |
| keymap > Default keys of confirmations > Confirmation key table | No test cites it yet (item 15.1). It has no ACP wire: a key, view, file or terminal rule. |
| keymap > Default keys of confirmations > Digit in a confirmation | No test cites it yet (item 15.1). It has no ACP wire: a key, view, file or terminal rule. |
| keymap > Default keys of confirmations > Space in a confirmation with no list | No test cites it yet (item 15.1). It has no ACP wire: a key, view, file or terminal rule. |
| keymap > Default keys of dialogs > Dialog key table | No test cites it yet (item 15.1). It has no ACP wire: a key, view, file or terminal rule. |
| keymap > Default keys of dialogs > Digit answers a request | No test cites it yet (item 15.1). It has no ACP wire: a key, view, file or terminal rule. |
| keymap > Default keys of forms > Form key table | No test cites it yet (item 15.1). It has no ACP wire: a key, view, file or terminal rule. |
| keymap > Default keys of forms > Space in a text field | No test cites it yet (item 15.1). It has no ACP wire: a key, view, file or terminal rule. |
| keymap > Default keys of lists and popups > Letter x in the subagent list | No test cites it yet (item 15.1). It has no ACP wire: a key, view, file or terminal rule. |
| keymap > Default keys of lists and popups > List key table | No test cites it yet (item 15.1). It has no ACP wire: a key, view, file or terminal rule. |
| keymap > Default keys of lists and popups > Popup key table | No test cites it yet (item 15.1). It has no ACP wire: a key, view, file or terminal rule. |
| keymap > Default keys of the composer > Composer key table | No test cites it yet (item 15.1). It has no ACP wire: a key, view, file or terminal rule. |
| keymap > Default keys of the composer > Line break without the extended keyboard protocol | No test cites it yet (item 15.1). It has no ACP wire: a key, view, file or terminal rule. |
| keymap > Default keys of the composer > Send now without the extended keyboard protocol | No test cites it yet (item 15.1). It has no ACP wire: a key, view, file or terminal rule. |
| keymap > Default keys of the global context > Global key table | No test cites it yet (item 15.1). It has no ACP wire: a key, view, file or terminal rule. |
| keymap > Default keys of the global context > Mode key | No test cites it yet (item 15.1). It has no ACP wire: a key, view, file or terminal rule. |
| keymap > Default keys of the global context > Palette key | No test cites it yet (item 15.1). It has no ACP wire: a key, view, file or terminal rule. |
| keymap > Default keys of the review > Review key table | No test cites it yet (item 15.1). It has no ACP wire: a key, view, file or terminal rule. |
| keymap > Default keys of the session list > Session list key table | No test cites it yet (item 15.1). It has no ACP wire: a key, view, file or terminal rule. |
| keymap > Default keys of the viewer > Jump between prompts | No test cites it yet (item 15.1). It has no ACP wire: a key, view, file or terminal rule. |
| keymap > Default keys of the viewer > Viewer key table | No test cites it yet (item 15.1). It has no ACP wire: a key, view, file or terminal rule. |
| keymap > Faults in the key configuration > Unknown action | No test cites it yet (item 15.1). It has no ACP wire: a key, view, file or terminal rule. |
| keymap > Filter text of a list > Backspace in the filter | No test cites it yet (item 15.1). It has no ACP wire: a key, view, file or terminal rule. |
| keymap > Filter text of a list > Text filters a list | No test cites it yet (item 15.1). It has no ACP wire: a key, view, file or terminal rule. |
| keymap > Key guard of a confirmation > Esc during the guard | No test cites it yet (item 15.1). It has no ACP wire: a key, view, file or terminal rule. |
| keymap > Key guard of a confirmation > Space during the guard | No test cites it yet (item 15.1). It has no ACP wire: a key, view, file or terminal rule. |
| keymap > Key names > Upper case letter | No test cites it yet (item 15.1). It has no ACP wire: a key, view, file or terminal rule. |
| keymap > Keys in a popup > Backspace in the slash list | No test cites it yet (item 15.1). It has no ACP wire: a key, view, file or terminal rule. |
| keymap > Keys in a popup > Global key in a popup | No test cites it yet (item 15.1). It has no ACP wire: a key, view, file or terminal rule. |
| keymap > Keys in a popup > Typing in the slash list | No test cites it yet (item 15.1). It has no ACP wire: a key, view, file or terminal rule. |
| keymap > Keys in the configuration file > Remove a key | No test cites it yet (item 15.1). It has no ACP wire: a key, view, file or terminal rule. |
| keymap > Keys in the configuration file > Replace a key | No test cites it yet (item 15.1). It has no ACP wire: a key, view, file or terminal rule. |
| keymap > Keys in the configuration file > Take the key of a default action | No test cites it yet (item 15.1). It has no ACP wire: a key, view, file or terminal rule. |
| keymap > Keys that make text > Letter in the composer | No test cites it yet (item 15.1). It has no ACP wire: a key, view, file or terminal rule. |
| keymap > Keys that make text > Letter in the viewer | No test cites it yet (item 15.1). It has no ACP wire: a key, view, file or terminal rule. |
| keymap > Views with a key guard > No guard for a confirmation that the user opens | No test cites it yet (item 15.1). It has no ACP wire: a key, view, file or terminal rule. |
| status-line > Key names in the hints > Key in the status row | No test cites it yet (item 15.1). It has no ACP wire: a key, view, file or terminal rule. |
| status-line > Session on screen > Change of the visible session | No test cites it yet (item 15.1). It has no ACP wire: a key, view, file or terminal rule. |
| status-line > Session on screen > Child view | No test cites it yet (item 15.1). It has no ACP wire: a key, view, file or terminal rule. |
| terminal-integration > Form of the sequences > End of a written sequence | No test cites it yet (item 15.1). It has no ACP wire: a key, view, file or terminal rule. |
| terminal-integration > Screen that is too small > Quit on a small screen | No test cites it yet (item 15.1). It has no ACP wire: a key, view, file or terminal rule. |
| terminal-integration > Screen that is too small > Shrink and grow | No test cites it yet (item 15.1). It has no ACP wire: a key, view, file or terminal rule. |
| terminal-integration > Screen that is too small > Smallest screen | No test cites it yet (item 15.1). It has no ACP wire: a key, view, file or terminal rule. |
| terminal-integration > Terminal that cannot show the screen > Dumb terminal | No test cites it yet (item 15.1). It has no ACP wire: a key, view, file or terminal rule. |
| terminal-integration > Terminal that cannot show the screen > Dumb terminal with the screen reader mode | No test cites it yet (item 15.1). It has no ACP wire: a key, view, file or terminal rule. |
| transcript > Items that the user opened or folded > Detail toggle clears the state | No test cites it yet (item 15.1). It has no ACP wire: a key, view, file or terminal rule. |
| transcript > Items that the user opened or folded > Opened item stays open | No test cites it yet (item 15.1). It has no ACP wire: a key, view, file or terminal rule. |
| vim-mode > Change of the vim setting > Turn the vim mode off in normal mode | No test cites it yet (item 15.1). It has no ACP wire: a key, view, file or terminal rule. |
| vim-mode > Change of the vim setting > Turn the vim mode on with a draft | No test cites it yet (item 15.1). It has no ACP wire: a key, view, file or terminal rule. |
| vim-mode > Key order outside insert mode > Global key in normal mode | No test cites it yet (item 15.1). It has no ACP wire: a key, view, file or terminal rule. |
| vim-mode > Popups in the vim mode > Esc with an open popup | No test cites it yet (item 15.1). It has no ACP wire: a key, view, file or terminal rule. |
| vim-mode > Trigger characters in the vim mode > Slash in insert mode | No test cites it yet (item 15.1). It has no ACP wire: a key, view, file or terminal rule. |

## Scenarios with no ACP wire

The version cannot change these results. The column gives the crate of the test.

| Scenario | Crate of the test |
| --- | --- |
| accessibility > ASCII symbols > Agent text stays | lott-tui |
| accessibility > ASCII symbols > Screen with only ASCII | lott-tui |
| accessibility > ASCII symbols > Shared ASCII forms | lott-tui |
| accessibility > Colour is never the only signal > Failed tool call without colour | lott-tui |
| accessibility > Colour is never the only signal > Selected row without colour | lott-tui |
| accessibility > Colour is never the only signal > Signal table | lott-tui |
| accessibility > Compaction in the screen reader mode > Compaction line table | lott-tui |
| accessibility > Elapsed time > One update for each second | lott-tui |
| accessibility > Labelled items > Note line | lott-tui |
| accessibility > List of footer messages > Message that the user missed | lott-tui |
| accessibility > List of footer messages > More than 20 messages | lott-tui |
| accessibility > Long output in the screen reader mode > Full output | lott-tui |
| accessibility > Long output in the screen reader mode > Output of 100 lines | lott-tui |
| accessibility > Markdown as plain text > Code block | lott-tui |
| accessibility > Markdown as plain text > Plain text table | lott-tui |
| accessibility > No animation > Busy turn with motion | lott-tui |
| accessibility > No animation > Busy turn without motion | lott-tui |
| accessibility > No time limit for the user > Permission dialog waits | lott-tui |
| accessibility > Notes in the screen reader mode > Note kind table | lott-tui |
| accessibility > Notices in the screen reader mode > Notice severity table | lott-tui |
| accessibility > Notices in the screen reader mode > Notice with no description | lott-tui |
| accessibility > Plan in the screen reader mode > Entry line table | lott-tui |
| accessibility > Plan in the screen reader mode > Markdown plan | lott-tui |
| accessibility > Plan in the screen reader mode > Plan at the end of the turn | lott-tui |
| accessibility > Plan in the screen reader mode > Plan did not change | lott-tui |
| accessibility > Plan in the screen reader mode > Plan of an unknown kind | lott-tui |
| accessibility > Real cursor in a list > Cursor follows the selection | lott-tui |
| accessibility > Real cursor in a list > Filter with no row | lott-tui |
| accessibility > Session messages in the screen reader mode > Session message line table | lott-tui |
| accessibility > Sessions in the screen reader mode > Other session ends a turn | lott-tui |
| accessibility > Shell commands in the screen reader mode > Shell state table | lott-tui |
| accessibility > Status command > Agent that reports nothing | lott-tui |
| accessibility > Status command > Status line table | lott-tui |
| accessibility > Status lines > Long turn | lott-tui |
| accessibility > Subagents in the screen reader mode > Subagent starts and ends | lott-tui |
| accessibility > Subagents in the screen reader mode > Subagent state table | lott-tui |
| accessibility > Thoughts in the screen reader mode > Thoughts folded | lott-tui |
| accessibility > Thoughts in the screen reader mode > Thoughts shown | lott-tui |
| accessibility > Tool calls in the screen reader mode > Tool call status table | lott-tui |
| accessibility > Tool calls in the screen reader mode > Update after stopped | lott-tui |
| accessibility > Use at the smallest screen > Palette at the smallest screen | lott-tui |
| accessibility > Use at the smallest screen > Permission dialog at the smallest screen | lott-tui |
| accessibility > Views as printed text > Printed view table | lott-tui |
| agent-catalog > Agent identity > Agent identity table | lott-host |
| agent-catalog > Agent picker > Order of the rows | lott-core |
| agent-catalog > Agent picker during the index request > Slow registry | lott-core |
| agent-catalog > Archive download > Archive that is too large | lott-host |
| agent-catalog > Archive download > Connection that stops | lott-host |
| agent-catalog > Archive format > Archive format table | lott-host |
| agent-catalog > Back from a consent or a download > Back to the picker | lott-core |
| agent-catalog > Back from a consent or a download > Cancelled download with a named agent | lott-core |
| agent-catalog > Checksum > Checksum in upper case | lott-host |
| agent-catalog > Checksum > No checksum | lott-host |
| agent-catalog > Checksum > Wrong checksum | lott-host |
| agent-catalog > Complete install or no install > Install that fails | lott-host |
| agent-catalog > Consent dialog > Approve | lott-core |
| agent-catalog > Consent dialog > Go back | lott-core |
| agent-catalog > Consent record > Different kind asks again | lott-core |
| agent-catalog > Consent record > New version asks again | lott-core |
| agent-catalog > Consent record > Second start of the same version | lott-core |
| agent-catalog > Content of the consent dialog > Consent line table | lott-core, lott-tui |
| agent-catalog > Content of the consent dialog > Long address on a narrow screen | lott-tui |
| agent-catalog > Content of the consent dialog > Package agent | lott-core, lott-tui |
| agent-catalog > Distribution choice > Binary first | lott-host |
| agent-catalog > Distribution choice > No target for this platform | lott-host |
| agent-catalog > Distribution choice > Order from the configuration | lott-host |
| agent-catalog > Download progress > Cancel a download | lott-core, lott-host |
| agent-catalog > Download progress > Server gives a length | lott-core, lott-host, lott-tui |
| agent-catalog > Download progress > Server gives no length | lott-core, lott-host |
| agent-catalog > Entry that cannot run here > Kind that the user removed | lott-host |
| agent-catalog > Entry that cannot run here > Two reasons in the order of the setting | lott-host |
| agent-catalog > Environment of a registry agent > Entry of the index | lott-host |
| agent-catalog > Index cache > New index | lott-host |
| agent-catalog > Index cache > Not modified | lott-host |
| agent-catalog > Install failure > Install failure from the picker | lott-core |
| agent-catalog > Install failure > Install failure of a named agent | lott-core, lott-tui |
| agent-catalog > Network rules > Plain HTTP address in the configuration | lott-host |
| agent-catalog > Network rules > Redirect to plain HTTP | lott-host |
| agent-catalog > New version of an installed agent > Handshake of the new version fails | lott-core |
| agent-catalog > New version of an installed agent > Old version goes after the handshake | lott-core, lott-host |
| agent-catalog > No change without the user > Other agents stay | lott-host |
| agent-catalog > No change without the user > Picker installs nothing | lott-core |
| agent-catalog > One agent for each run > No agent change in the palette | lott-core |
| agent-catalog > Platform key > Musl system without a musl target | lott-host |
| agent-catalog > Platform key > Platform key table | lott-host |
| agent-catalog > Program of a binary target > Command path table | lott-host |
| agent-catalog > Program of a binary target > Program is not in the archive | lott-host |
| agent-catalog > Quarantine list > Quarantine list from the server | lott-host |
| agent-catalog > Quarantine list > Quarantine server fails with a cache | lott-host |
| agent-catalog > Quarantine list that is not available > No quarantine list | lott-core, lott-host |
| agent-catalog > Quarantined agent > Quarantined agent in the picker | lott-core |
| agent-catalog > Raw binary > Raw binary with a name | lott-host |
| agent-catalog > Readiness > Newer version in the index | lott-core |
| agent-catalog > Readiness > Readiness table | lott-core |
| agent-catalog > Registry index request > Body that is not an index | lott-host |
| agent-catalog > Registry index request > Body that is too large | lott-host |
| agent-catalog > Registry index request > Slow registry server | lott-host |
| agent-catalog > Registry that is not reachable > Offline with a cache | lott-host |
| agent-catalog > Registry that is not reachable > Offline without a cache | lott-host |
| agent-catalog > Rows of the agent picker > Narrow screen | lott-tui |
| agent-catalog > Rows of the agent picker > Registry row | lott-tui |
| agent-catalog > Safe extraction > Entry with a parent part | lott-host |
| agent-catalog > Safe extraction > Link that points outside | lott-host |
| agent-catalog > Selection of an entry that cannot run > Missing program and missing build | lott-core |
| agent-catalog > Start command of a binary agent > Binary with arguments | lott-host |
| agent-catalog > Start command of a package agent > Package with arguments | lott-host |
| agent-catalog > Start command of a package agent > Python package | lott-host |
| agent-catalog > Start text of a package agent > Package agent before the handshake | lott-core, lott-tui |
| agent-catalog > Time of the index request > Fresh cache | lott-host |
| agent-catalog > Time of the index request > Old cache | lott-host |
| agent-catalog > Tolerant index format > Entry that is not complete | lott-host |
| agent-catalog > Tolerant index format > Unknown keys | lott-host |
| agent-catalog > Tolerant index format > Version that is not a version | lott-host |
| agent-catalog > Usable distribution > One usable kind of two | lott-host |
| agent-catalog > Usable distribution > Unknown kind only | lott-host |
| agent-catalog > Use of the agent picker > Filter by ID | lott-core |
| agent-connection > Agent exit > Exit with a visible session | lott-core |
| agent-connection > Agent restart > Restart while a session works | lott-tui |
| agent-connection > Failure of a restart > Program is gone at the restart | lott-core |
| app-shell > Live area rows > Order of the rows | lott-tui |
| app-shell > Live area rows > Short terminal | lott-tui |
| app-shell > Main screen regions > Idle session with an empty draft | lott-tui |
| app-shell > Main screen regions > Narrow terminal | lott-tui |
| app-shell > Overlays > Footer under an overlay | lott-tui |
| app-shell > Overlays > Second overlay | lott-core |
| app-shell > Quit > Quit while a session works | lott-core, lott-tui |
| app-shell > Quit > Stay | lott-core |
| app-shell > Quit key > Cancel table | lott-core |
| app-shell > Quit key > Ctrl+C clears the draft | lott-core |
| app-shell > Quit key > One Ctrl+C | lott-core |
| app-shell > Quit key > Slow second Ctrl+C | lott-core |
| app-shell > Quit key > User presses q | lott-core |
| app-shell > Redraw > Redraw after stray output | lott-tui |
| app-shell > Start view > Agent that does not answer the session request | lott-tui |
| app-shell > Start view > Configuration fault before a session | lott-tui |
| authentication > Close of the login view > Agent command with the same name | lott-core |
| authentication > Close of the login view > Close after a failed new session | lott-tui |
| authentication > Close of the login view > Close after a failed prompt | lott-core |
| authentication > Command line of a login command > Argument with a space | lott-tui |
| authentication > Command line of a login command > Legacy method | lott-tui |
| authentication > Command line of a login command > Long command on a narrow screen | lott-tui |
| authentication > Command line of a login command > Standard method | lott-tui |
| authentication > Confirmation of a login command > Dialog before the run | lott-tui |
| authentication > Confirmation of a login command > Go back | lott-core |
| authentication > Confirmation of a login command > Two fast Enter keys | lott-core |
| authentication > Environment entries of a login command > Entry that is on | lott-tui |
| authentication > Environment entries of a login command > Method without entries | lott-tui |
| authentication > Failed action after a login > Login from the action | lott-core |
| authentication > Keys and prompts during a login > Queue during a login | lott-core |
| authentication > Keys and prompts during a login > Typing in the login view | lott-core |
| authentication > Live sessions in the confirmation > No live session | lott-tui |
| authentication > Live sessions in the confirmation > Three live sessions | lott-tui |
| authentication > Login action > Agent that exited | lott-core |
| authentication > Login action > Login from the slash name | lott-core |
| authentication > Login view > Long description | lott-tui |
| authentication > Login view > View with two methods | lott-tui |
| authentication > Logout > Sessions after a logout | lott-core |
| authentication > Logout > User does not confirm | lott-tui |
| authentication > Logout action > Agent without logout | lott-core |
| authentication > No login method > Agent without methods | lott-tui |
| authentication > One method > Agent with one terminal method | lott-core |
| authentication > Question during a login > Device login with a URL | lott-tui |
| authentication > Risky environment entries > Risky set | lott-core |
| commands > Action registry > Action that is not available | lott-core |
| commands > Action registry > Help shows a changed key | lott-core |
| commands > Agent command as a prompt > Send an agent command | lott-core |
| commands > Agent command list > Commands of a child session | lott-core |
| commands > Agent command list > New list replaces the old list | lott-core |
| commands > Client commands > Argument of a client command | lott-core |
| commands > Client commands > Client command table | lott-core |
| commands > Client commands > Slash name runs the action | lott-core |
| commands > Command palette > Palette keeps the draft | lott-core |
| commands > Command palette > Run an action from the palette | lott-core |
| commands > Help > Question mark in a draft with text | lott-core |
| commands > Help > Question mark in an empty draft | lott-core |
| commands > Palette filter > Filter by words | lott-core |
| commands > Palette filter > Row that is not available | lott-core |
| commands > Same name for an agent command and a client command > Agent offers `model` | lott-core |
| commands > Slash list > No slash list in the middle of a draft | lott-core |
| commands > Slash list > Slash at the start of the draft | lott-core |
| commands > Slash list filter > Filter by the start of the name | lott-core |
| commands > Slash list selection > Complete a name | lott-core |
| commands > Slash list selection > Enter on an agent command | lott-core |
| commands > Slash list selection > Input hint | lott-core |
| commands > Unknown slash text > Command that nobody advertised | lott-core |
| composer > Accept a prompt suggestion > Accept with Tab | lott-core |
| composer > Accept a prompt suggestion > Enter does not send a suggestion | lott-core |
| composer > Accept a prompt suggestion > Tab without a suggestion | lott-core |
| composer > Border colour > No colours | lott-tui |
| composer > Border labels > First mode | lott-core |
| composer > Border labels > Mode that is not the first | lott-core |
| composer > Border labels > Session without a mode option | lott-tui |
| composer > Change of a shown history entry > Edit a shown entry | lott-core |
| composer > Chip as one unit > Backspace removes a chip | lott-core |
| composer > Chip as one unit > Cursor steps over a chip | lott-core |
| composer > Chips after the external editor > Chip text removed in the editor | lott-core |
| composer > Chips after the external editor > Image chip stays | lott-core |
| composer > Clean pasted text > Paste with control characters | lott-core |
| composer > Clean pasted text > Paste with old line ends | lott-core |
| composer > Cleared draft in the history > Clear and bring back | lott-core |
| composer > Column of vertical movement > Short row between long rows | lott-core |
| composer > Composer rows > Draft of four lines | lott-tui |
| composer > Composer rows > Empty draft | lott-tui |
| composer > Composer rows > Limit of a short screen | lott-tui |
| composer > Cursor actions > Cursor action table | lott-core |
| composer > Cursor actions > Line start of a wrapped line | lott-core |
| composer > Cursor actions > Word movement | lott-core |
| composer > Cursor after a history step > Entry of two lines | lott-core |
| composer > Delete actions > Delete a word back | lott-core |
| composer > Delete actions > Delete action table | lott-core |
| composer > Delete actions > Kill at the end of a line | lott-core |
| composer > Delete forward in an empty draft > Ctrl+D at the end of a draft with text | lott-core |
| composer > Delete forward in an empty draft > Ctrl+D in a draft with text | lott-core |
| composer > Delete forward in an empty draft > Ctrl+D in an empty draft | lott-core |
| composer > Delete forward in an empty draft > Delete in an empty draft | lott-core |
| composer > Draft after a submit > Composer after a prompt | lott-core |
| composer > Draft in the external editor > Content of the file | lott-host |
| composer > Draft in the external editor > File after a failed editor | lott-host |
| composer > Draft in the external editor > Slash name of the action | lott-core |
| composer > Draft longer than the composer > Cursor at the end of a long draft | lott-tui |
| composer > Draft longer than the composer > Cursor moves above the view | lott-tui |
| composer > Draft of each session > Draft across an overlay | lott-core |
| composer > Draft size > Paste of 1 MiB | lott-core |
| composer > Edit groups > Paste is one group | lott-core |
| composer > Edit groups > Typing with a pause | lott-core |
| composer > Edit groups > Typing without a pause | lott-core |
| composer > Editor file that is not text > Bytes that are not UTF-8 | lott-core |
| composer > End of a prompt suggestion > Empty list | lott-core |
| composer > End of a prompt suggestion > Suggestion of a child session | lott-core |
| composer > End of a prompt suggestion > Typing drops the suggestion | lott-core |
| composer > Expand a paste chip > Expand the chip before the cursor | lott-core |
| composer > Expand a paste chip > No chip at the cursor | lott-core |
| composer > External editor program > Editor with an argument | lott-host |
| composer > External editor program > No editor | lott-host |
| composer > External editor run > Editor program does not exist | lott-host |
| composer > Full stash > Second stash | lott-core |
| composer > Grapheme clusters > Combined character | lott-core |
| composer > Grapheme clusters > Wide character | lott-tui |
| composer > History entry > Entry of a draft with chips | lott-core |
| composer > History entry > Fields of an entry | lott-host |
| composer > History limits > Full history | lott-host |
| composer > History limits > Same prompt two times | lott-core |
| composer > History of earlier runs > Broken line | lott-host |
| composer > History of earlier runs > Entry of an earlier run in a different directory | lott-host |
| composer > History search > Empty history | lott-core |
| composer > History search > Filter the history | lott-core |
| composer > History search > Match in a later line | lott-core |
| composer > History steps > Movement inside a draft of two rows | lott-core |
| composer > History steps > Oldest entry | lott-core |
| composer > History steps > Step back and forward | lott-core |
| composer > History turned off > No history file | lott-host |
| composer > Invisible characters > Clean draft | lott-core |
| composer > Invisible characters > Hidden direction change | lott-core |
| composer > Invisible characters > Tag characters in a paste chip | lott-core |
| composer > Kill ring > Eleventh kill | lott-core |
| composer > Kill ring > Kill and yank | lott-core |
| composer > Kill ring > Yank with an empty ring | lott-core |
| composer > Line break > Backslash and Enter | lott-core |
| composer > Line break > Backslash that is not before the cursor | lott-core |
| composer > Line break > New line action | lott-core |
| composer > Line wrap > Long word | lott-tui |
| composer > Line wrap > Wrap at a word boundary | lott-tui |
| composer > Long mode name > Mode name of 30 characters | lott-core |
| composer > Paste as text > Paste of a slash name | lott-core |
| composer > Paste as text > Paste with line breaks | lott-core |
| composer > Paste chip > Paste of many lines | lott-core |
| composer > Paste chip > Paste of one long line | lott-core |
| composer > Paste chip > Small paste | lott-core |
| composer > Paste chip in the prompt > Prompt with a chip | lott-core |
| composer > Paste chip numbers > Chip in the next draft | lott-core |
| composer > Paste chip numbers > Two chips in one draft | lott-core |
| composer > Placeholder > Agent name in the placeholder | lott-tui |
| composer > Placeholder > Placeholder goes with the first character | lott-tui |
| composer > Prompt suggestion > No usable suggestion | lott-core |
| composer > Prompt suggestion > Suggestion as dim text | lott-tui |
| composer > Prompt suggestion > Suggestion with a block that is not text | lott-core |
| composer > Reason that the session takes no prompt > Reason table | lott-tui |
| composer > Reason that the session takes no prompt > Typing while the agent connects | lott-core |
| composer > Result of the external editor > Editor fails | lott-host |
| composer > Result of the external editor > Editor is killed | lott-host |
| composer > Result of the external editor > Editor saves a new text | lott-core |
| composer > Stash > Nothing to stash | lott-core |
| composer > Stash > Stash and bring back | lott-core |
| composer > Tab character > Pasted tab | lott-tui |
| composer > Terminal cursor at the caret > Cursor after typed text | lott-tui |
| composer > Terminal cursor at the caret > Cursor in the middle | lott-tui |
| composer > Trigger characters > Pasted trigger character | lott-core |
| composer > Trigger characters > Trigger character at a different place | lott-core |
| composer > Typed text > Type in the middle | lott-core |
| composer > Undo and redo > New change after an undo | lott-core |
| composer > Undo and redo > Undo and redo of a kill | lott-core |
| composer > Undo depth > More than 100 groups | lott-core |
| composer > Undo depth > Undo after a submit | lott-core |
| composer > Use of a found history entry > Accept with a draft | lott-core |
| composer > Use of a found history entry > Accept with an empty draft | lott-core |
| composer > Use of a found history entry > Cancel the search | lott-core |
| composer > Yank cycle > Cycle to the kill before | lott-core |
| composer > Yank cycle > Cycle without a yank | lott-core |
| configuration > Configuration file > File from the command line | lott-host |
| configuration > Configuration file > Missing file from the command line | lott-host |
| configuration > Configuration file > No configuration file | lott-host |
| configuration > Order of the sources > No colour | lott-host |
| configuration > Order of the sources > Option wins over the file | lott-host |
| configuration > Order of the sources > Sources of settings | lott-host |
| configuration > Reload > Reload a broken file | lott-host |
| configuration > Reload > Reload a theme setting | lott-host |
| configuration > Safe writes of state files > Broken state file | lott-host |
| configuration > Setting that is not valid > Unknown setting | lott-host |
| configuration > Setting that is not valid > Value outside the range | lott-host |
| configuration > Settings > Default value | lott-host |
| configuration > Settings > Settings table | lott-host |
| configuration > Settings > Value from the file | lott-host |
| configuration > State and cache directories > Files of lott | lott-host |
| configuration > State and cache directories > State directory from the variable | lott-host |
| content-safety > Agent text > Printed transcript | lott-core |
| content-safety > Agent text > Registry description | lott-core |
| content-safety > Agent text > Session title in the terminal title | lott-core |
| content-safety > Carriage return in text > Lone carriage return | lott-core |
| content-safety > Carriage return in text > Windows line ends | lott-core |
| content-safety > Colour and style in terminal output > Blink parameter | lott-core |
| content-safety > Colour and style in terminal output > Red text | lott-core, lott-tui |
| content-safety > Colour and style in terminal output > Style table | lott-core, lott-tui |
| content-safety > Control characters > Control character of the C1 range | lott-core |
| content-safety > Control characters > Error message of the agent | lott-core |
| content-safety > Control characters > Escape sequence in a tool call title | lott-core |
| content-safety > Display width > Combining character | lott-core |
| content-safety > Display width > Wide characters at the wrap | lott-core |
| content-safety > Display width > Wide characters in a row that is cut | lott-core |
| content-safety > File reads only for the user > Location of a tool call | lott-core |
| content-safety > File reads only for the user > Resource link to a local file | lott-core |
| content-safety > Invisible characters > Reversed text in a command | lott-core |
| content-safety > Invisible characters > Tag character in a path | lott-core |
| content-safety > Invisible characters > Zero width space in a message | lott-core |
| content-safety > Joiners in plain text > Joiner in a message | lott-core |
| content-safety > Line feed in text of one line > Title with a line feed | lott-core |
| content-safety > Line motion in terminal output > Backspace | lott-core |
| content-safety > Line motion in terminal output > Progress line | lott-core |
| content-safety > Line motion in terminal output > Shorter text after a carriage return | lott-core |
| content-safety > Long lines > Copy of a cut line | lott-core |
| content-safety > Long lines > Line of 10 000 characters | lott-core |
| content-safety > Long lines > Line of 25 000 characters | lott-core |
| content-safety > No action from agent text > Link in a message | lott-core |
| content-safety > No action from agent text > Query in terminal output | lott-core |
| content-safety > No action from agent text > Slash name in a message | lott-core |
| content-safety > No action from agent text > Suggested prompt | lott-core |
| content-safety > No remote content > Image block with an address | lott-core |
| content-safety > No remote content > Markdown image | lott-core |
| content-safety > Other sequences in terminal output > Hyperlink in terminal output | lott-core |
| content-safety > Other sequences in terminal output > Removed sequence table | lott-core |
| content-safety > Places that show invisible characters > Place table | lott-core |
| content-safety > Raw HTML in Markdown > Image element | lott-core |
| content-safety > Raw HTML in Markdown > Script element | lott-core |
| content-safety > Sequences in pieces > Colour sequence in two pieces | lott-core |
| content-safety > Sequences in pieces > String sequence with no end | lott-core |
| content-safety > Tab > Tab after two characters | lott-core |
| content-safety > Tab > Tab at column 8 | lott-core |
| content-safety > Terminal bytes that are not text > Invalid byte | lott-core |
| content-safety > Terminal hyperlinks > Link schemes | lott-core |
| content-safety > Text for copy and export > Copy keeps a tab | lott-core |
| content-safety > Text for copy and export > Copy of a message with an escape sequence | lott-core |
| content-safety > Text for copy and export > Copy of terminal output | lott-core |
| content-safety > Visible link target > Text equal to the target | lott-core |
| content-safety > Visible link target > Text that hides the target | lott-core |
| content-safety > Visible link target > Text that looks like a different address | lott-core |
| diagnostics > Agent error output section > Agent that wrote nothing | lott-tui |
| diagnostics > Agent error output section > Change of the section | lott-tui |
| diagnostics > Agent error output section > More than 200 lines | lott-core |
| diagnostics > Capability lines of the status view > Capability line table | lott-tui |
| diagnostics > Close the log > Action for a tool call | lott-core |
| diagnostics > Close the log > Close with q | lott-core |
| diagnostics > Copy of the status > Copy the status | lott-tui |
| diagnostics > Follow of new entries > Log follows the agent | lott-core |
| diagnostics > Follow of new entries > User reads older rows | lott-core |
| diagnostics > Large message in the log > Prompt with an image | lott-core |
| diagnostics > Log file > Large message in the file | lott-host |
| diagnostics > Log file > Time format | lott-host |
| diagnostics > Log file at a reload > New path at a reload | lott-host |
| diagnostics > Log rows on a narrow screen > Screen of 40 columns | lott-tui |
| diagnostics > Marks for ignored messages > Unknown update | lott-tui |
| diagnostics > Message detail > Detail of a cut entry | lott-tui |
| diagnostics > Message detail > Detail of a request | lott-tui |
| diagnostics > Message detail > Escape sequence in a message | lott-tui |
| diagnostics > Protocol log in memory > Oldest entry drops | lott-core |
| diagnostics > Protocol log view > Open with the slash name | lott-core |
| diagnostics > Protocol log view > Same key closes the view | lott-core |
| diagnostics > Rows of responses and invalid lines > Row of an error response | lott-tui |
| diagnostics > Rows of responses and invalid lines > Row of an invalid line | lott-tui |
| diagnostics > Rows of the log > ASCII symbols | lott-tui |
| diagnostics > Rows of the log > Row of a request | lott-tui |
| diagnostics > Rows of the log > Row of an update | lott-tui |
| diagnostics > Search in the log > No match | lott-core |
| diagnostics > Search in the log > Search for a method | lott-core |
| diagnostics > Search in the log > Search for ignored messages | lott-core |
| diagnostics > Status values that are not known > Before the handshake | lott-tui |
| diagnostics > Status view > Open with the slash name | lott-tui |
| diagnostics > Status view > Status table | lott-tui |
| diff-review > Anchor of a comment > Comment on a removed line | lott-core |
| diff-review > Base and current text > Texts that do not join | lott-core |
| diff-review > Base and current text > Two edits of one file | lott-core |
| diff-review > Changes of ACP v2 > Operation table | lott-core |
| diff-review > Changes of ACP v2 > Two tool calls for one path | lott-core |
| diff-review > Close and open again > Selection across a close | lott-core |
| diff-review > Close and open again > Session switch | lott-core |
| diff-review > Comment input > Cancel the input | lott-core |
| diff-review > Comment input > Comment of two lines | lott-core |
| diff-review > Comment input > Letters in the input | lott-core |
| diff-review > Comment input > Write a comment | lott-core |
| diff-review > Comment on a line > Change a comment | lott-core |
| diff-review > Comment on a line > Comment shows below its line | lott-core, lott-tui |
| diff-review > Comment on a line > Save an empty text | lott-core |
| diff-review > Copy of a diff > Copy a change with no text | lott-core |
| diff-review > Copy of a diff > Copy a changed file | lott-core |
| diff-review > Delete a comment > Line with no comment | lott-core |
| diff-review > Delete a comment > Remove a comment | lott-core |
| diff-review > Diff of the selected file > Line numbers of the two sides | lott-core |
| diff-review > Editing in the comment input > Delete a word in the input | lott-core |
| diff-review > File list > Change that the agent took back | lott-core |
| diff-review > File list > New file and changed file | lott-core, lott-tui |
| diff-review > Large diff > Diff of 5000 lines | lott-core |
| diff-review > Life of the comments > Comments across a close of the review | lott-core |
| diff-review > Line cursor > Last line | lott-core |
| diff-review > Line cursor > Move down over a hunk header | lott-core |
| diff-review > Lines that take no comment > Change with no text | lott-core |
| diff-review > Lines that take no comment > Header line of a patch | lott-core |
| diff-review > Live update of the review > Tool call completes while the review is open | lott-core |
| diff-review > Movement between files > Wrap at the first file | lott-core |
| diff-review > Movement between files > Wrap at the last file | lott-core |
| diff-review > Movement between hunks > Next hunk | lott-core |
| diff-review > Movement between hunks > No next hunk | lott-core |
| diff-review > Order of the submitted comments > Comments in two files | lott-core |
| diff-review > Outdated comments > Line that changes | lott-core |
| diff-review > Outdated comments > Line that stays | lott-core |
| diff-review > Path with comments stays > Agent takes back a commented change | lott-core |
| diff-review > Paths in the review > Long path on a narrow screen | lott-core, lott-tui |
| diff-review > Paths in the review > Path inside and outside the session directory | lott-core |
| diff-review > Reported changes only > File on the disk is different | lott-core |
| diff-review > Review header > Header for one file | lott-core |
| diff-review > Review header > Header for three files | lott-core, lott-tui |
| diff-review > Review of a child session > Changes of a child | lott-core |
| diff-review > Review of a child session > Comment in a child review | lott-core |
| diff-review > Review of a loaded session > Replay with a diff | lott-core |
| diff-review > Review overlay > No session | lott-core |
| diff-review > Review overlay > Open the review | lott-core |
| diff-review > Review overlay > Open the review by its slash name | lott-core |
| diff-review > Review with no change > Session with no diff | lott-core, lott-tui |
| diff-review > Size of the file list > Many files | lott-core |
| diff-review > Submit of the comments > Comments after a submit | lott-core |
| diff-review > Submit of the comments > Submit into a draft with text | lott-core |
| diff-review > Submit of the comments > Submit into an empty draft | lott-core |
| diff-review > Submit with no comment > Nothing to submit | lott-core |
| diff-review > Text of a change of ACP v2 > Change with no text | lott-core |
| diff-review > Text of a change of ACP v2 > Patch of one tool call | lott-core |
| diff-review > Text of a change of ACP v2 > Unknown patch format | lott-core |
| diff-review > Text of the submitted comments > Comment on a removed line | lott-core |
| diff-review > Text of the submitted comments > One comment | lott-core |
| diff-review > Text of the submitted comments > Outdated comment | lott-core |
| diff-review > Tool calls that count > Completed and failed tool calls | lott-core |
| diff-review > Tool calls that count > Stopped tool call | lott-core |
| diff-review > Tool calls that count > Tool call that is not final | lott-core |
| elicitation > Accept answer of a form > Titled single choice | lott-core |
| elicitation > Browser step > Declined question | lott-core |
| elicitation > Browser step > Unknown and repeated ID | lott-core |
| elicitation > Buttons of a URL question > Other scheme | lott-core |
| elicitation > Buttons of a URL question > Web address | lott-core |
| elicitation > Checks at submit > Check table | lott-core |
| elicitation > Checks at submit > Fault goes away | lott-core |
| elicitation > Checks at submit > Two fields with a fault | lott-core |
| elicitation > Choice fields > Clear a single choice | lott-core |
| elicitation > Choice fields > Multi choice | lott-core |
| elicitation > Choice fields > Single choice | lott-core |
| elicitation > Copy the URL > Copy a URL of a different scheme | lott-core |
| elicitation > Copy the URL > Copy and continue | lott-core |
| elicitation > Decline and cancel > Decline with an empty required field | lott-core |
| elicitation > Decline and cancel > Esc in a form | lott-core |
| elicitation > Default values > Boolean with no default | lott-core |
| elicitation > Default values > Default that is not an entry | lott-core |
| elicitation > Default values > Defaults of three fields | lott-core |
| elicitation > Event for a question > Question of a session that is not visible | lott-core |
| elicitation > Field types > Field table | lott-core |
| elicitation > Focus in a form > Enter goes to the next field | lott-core |
| elicitation > Focus in a form > Focus goes round | lott-core |
| elicitation > Host of the URL > Host in Punycode | lott-core |
| elicitation > Host of the URL > Host with a character that is not ASCII | lott-core |
| elicitation > Host of the URL > User name that looks like a host | lott-core |
| elicitation > Key guard of a question > Enter after the guard | lott-core |
| elicitation > Key guard of a question > Enter during the guard | lott-core |
| elicitation > Label of a field > Field with no title | lott-core |
| elicitation > Label of a field > Required field with a title | lott-core |
| elicitation > Layout of a URL question > Long URL | lott-core |
| elicitation > Layout of a form > Form with one field | lott-core |
| elicitation > Layout of a form > Markdown marks in the message | lott-core |
| elicitation > Layout of a form > Schema with a title and a description | lott-core |
| elicitation > Leave a choice list > Down on the last entry | lott-core |
| elicitation > Leave a choice list > Tab in the middle of a list | lott-core |
| elicitation > Long forms > Thirty fields | lott-core |
| elicitation > No answer without the user > Long wait | lott-core |
| elicitation > No links in a question > URL in the message of a form | lott-core |
| elicitation > Order of the fields > Keys that are not in alphabetical order | lott-core |
| elicitation > Order of the fields > No property | lott-core |
| elicitation > Question > Form question of the visible session | lott-core |
| elicitation > Question of a tool call > Question tied to a tool call | lott-core |
| elicitation > Question of a tool call > Unknown tool call | lott-core |
| elicitation > Question that ends without the user > Agent cancels the question | lott-core |
| elicitation > Question that lott cannot show > Array of numbers | lott-core |
| elicitation > Question that lott cannot show > Property of an unknown type | lott-core |
| elicitation > Question with no session > Note of a question with no session | lott-core |
| elicitation > Question with no session > Question during a login | lott-core |
| elicitation > Questions in the queue of requests > Permission request before a question | lott-core |
| elicitation > Questions in the queue of requests > Question of a child session | lott-core |
| elicitation > Questions in the queue of requests > Question of a session that is not visible | lott-core |
| elicitation > Questions in the queue of requests > Viewer over a form | lott-core |
| elicitation > Rules of the checks > Empty optional field | lott-core |
| elicitation > Rules of the checks > Pattern that is not valid | lott-core |
| elicitation > Rules of the checks > Valid values | lott-core |
| elicitation > Text fields > Paste with two lines | lott-core |
| elicitation > Text fields > Text shows as typed | lott-core |
| keymap > A key to quit always exists > User removes the quit key | lott-core |
| keymap > Faults in the key configuration > One key for two actions | lott-core |
| keymap > Filter text of a list > Backspace on an empty filter | lott-core |
| keymap > Views with a key guard > Guard of the consent dialog | lott-core |
| permissions > Agent text in the dialog > Escape sequence in an option name | lott-core |
| permissions > Agent text in the dialog > Long command | lott-core |
| permissions > Answer > Next request | lott-core |
| permissions > Dialog and a change of the visible session > Leave and come back | lott-core |
| permissions > Dialog on a small screen > More options than rows | lott-core |
| permissions > Dialog on a small screen > Smallest screen with a diff | lott-core |
| permissions > Digit keys > Digit with no option | lott-core |
| permissions > Digit keys > Eleventh option | lott-core |
| permissions > Draft during a dialog > User types while a dialog opens | lott-core |
| permissions > Event for a request > Request of a session that is not visible | lott-core |
| permissions > Full view > Esc in the full view | lott-core |
| permissions > Full view > Open the full view | lott-core |
| permissions > Full view > Raw input in the full view | lott-core |
| permissions > Hint row > One request | lott-core |
| permissions > Hint row > Three requests | lott-core |
| permissions > Key guard > Full view during the guard | lott-core |
| permissions > Key guard > Key after the guard | lott-core |
| permissions > Key guard > Key during the guard | lott-core |
| permissions > Key guard > Two fast keys with two requests | lott-core |
| permissions > Keys of the full view > Answer in the full view | lott-core |
| permissions > Keys of the full view > Scroll in the full view | lott-core |
| permissions > Letter keys > One option for each kind | lott-core |
| permissions > Letter keys > Three options of one kind | lott-core |
| permissions > Letter keys > Unknown kind | lott-core |
| permissions > Locations in the dialog > Delete with a location | lott-core |
| permissions > No answer without the user > Long wait | lott-core |
| permissions > No answer without the user > Same request after an allow always answer | lott-core |
| permissions > One response for each request > Two fast keys with one request | lott-core |
| permissions > Option rows > Order of the agent | lott-core |
| permissions > Option rows > Three options | lott-core |
| permissions > Permission dialog > Request of the visible session | lott-core |
| permissions > Permission dialog > Request while a confirmation is open | lott-core |
| permissions > Queue of requests > Request of a session that is not visible | lott-core |
| permissions > Queue of requests > Two requests of the visible session | lott-core |
| permissions > Request of a child session > Answer for a subagent | lott-core |
| permissions > Request of a child session > Request from a subagent | lott-core |
| permissions > Request with no option > Empty option list | lott-core |
| permissions > Request with no option > Esc with no option | lott-core |
| permissions > Requests when the agent exits > Agent exits with an open dialog | lott-core |
| permissions > Selection of an option > Down at the last option | lott-core |
| permissions > Selection of an option > Select with the arrow keys | lott-core |
| permissions > Subject limit > Changed key | lott-core |
| permissions > Subject limit > Long diff | lott-core |
| permissions > Subject of the request > Diff and text | lott-core |
| permissions > Subject of the request > Edit with a diff | lott-core |
| permissions > Subject of the request > No subject | lott-core |
| permissions > Subject of the request > Only text content | lott-core |
| permissions > Subjects of a v2 request > Command subject | lott-core |
| permissions > Subjects of a v2 request > No subject | lott-core |
| permissions > Subjects of a v2 request > Unknown subject | lott-core |
| permissions > Title line of the dialog > Long title | lott-core |
| permissions > Title line of the dialog > Title of the tool call | lott-core |
| permissions > Views over a dialog > Back to the dialog | lott-core |
| permissions > Views over a dialog > Request that arrives under an overlay | lott-core |
| permissions > Views over a dialog > Session list over a dialog | lott-core |
| permissions > Views over a dialog > Viewer over a dialog | lott-core |
| permissions > Withdrawn request > Request that waited | lott-core |
| plans > A plan is not a timeline item > Plan update during a turn | lott-core |
| plans > An update replaces the plan > Kind changes | lott-core |
| plans > An update replaces the plan > Other plan stays | lott-core |
| plans > An update replaces the plan > Update with fewer entries | lott-core |
| plans > Copy a plan > Copy a Markdown plan | lott-core |
| plans > Copy a plan > Copy an items plan | lott-core |
| plans > Entry marks > Entry table | lott-tui |
| plans > Entry priority > High priority | lott-core |
| plans > Entry priority > Low and unknown priority | lott-core |
| plans > Keys of the plan view > Close the plan view | lott-core |
| plans > Keys of the plan view > Key with no effect | lott-core |
| plans > More than one plan > Newest plan removed | lott-core |
| plans > More than one plan > Three plans | lott-core |
| plans > One line in the plan row > Long entry | lott-tui |
| plans > One line in the plan row > Markdown in an entry | lott-tui |
| plans > Open form of a Markdown plan > Long Markdown plan | lott-core |
| plans > Open plan with many entries > Entry at the end | lott-core |
| plans > Open plan with many entries > Entry at the start | lott-core |
| plans > Open plan with many entries > Entry in the middle | lott-core |
| plans > Path of a Markdown plan > Plan with a path | lott-core |
| plans > Path of a Markdown plan > Plan with a path that does not exist | lott-core |
| plans > Plan removed > Remove a plan | lott-core |
| plans > Plan removed > Unknown ID | lott-core |
| plans > Plan row goes away > New plan update | lott-core |
| plans > Plan row goes away > Next turn with no plan update | lott-core |
| plans > Plan row goes away > Plan done at the end of the turn | lott-core |
| plans > Plan row goes away > Plan with work left | lott-core |
| plans > Plan row of a Markdown plan > Empty content | lott-core |
| plans > Plan row of a Markdown plan > Heading as the first line | lott-core |
| plans > Plan row of an items plan > All entries completed during a turn | lott-core |
| plans > Plan row of an items plan > Cancelled entry | lott-core |
| plans > Plan row of an items plan > Entry in progress | lott-core |
| plans > Plan row of an items plan > No entry in progress | lott-core |
| plans > Plan rows are optional > Smallest screen | lott-tui |
| plans > Plan toggle > Fold the plan again | lott-core |
| plans > Plan toggle > Open a plan of four entries | lott-core |
| plans > Plan toggle > Other session view | lott-core |
| plans > Plan toggle with no plan row > No plan | lott-core |
| plans > Plan toggle with no plan row > Plan that is done | lott-core |
| plans > Plan view > Items plan in the plan view | lott-core |
| plans > Plan view > Long entry | lott-core |
| plans > Plan view > Markdown plan in the plan view | lott-core |
| plans > Plan view follows the updates > Entry completes while the view is open | lott-core |
| plans > Plan view with no plan > Agent sent no plan | lott-core |
| plans > Plan view with no plan > Plan removed while the view is open | lott-core |
| plans > Plans from a replay > Two plan updates in a replay | lott-core |
| plans > Plans of a child session > Child view | lott-core |
| plans > Plans of a child session > Plan from a subagent | lott-core |
| plans > Plans of a session > Legacy plan and a plan with an ID | lott-core |
| plans > Plans of a session > Legacy plan two times | lott-core |
| plans > Plans that do not show > Plan with no entries | lott-core |
| plans > Plans that do not show > Unknown kind | lott-core |
| prompt-attachments > Chips in a slash command > Agent command with a mention | lott-core |
| prompt-attachments > Chips in a slash command > Client command with a mention | lott-core |
| prompt-attachments > Chips in the stash and in the history > Image across the stash | lott-core |
| prompt-attachments > Chips in the stash and in the history > Mention from the history | lott-core |
| prompt-attachments > Chips in the stash and in the history > Prompt from the history | lott-core |
| prompt-attachments > Clipboard programs on Linux > No clipboard program | lott-host |
| prompt-attachments > Clipboard programs on Linux > Wayland session | lott-host |
| prompt-attachments > Close of the mention popup > Delete the at sign | lott-core |
| prompt-attachments > Close of the mention popup > Esc keeps the text | lott-core |
| prompt-attachments > Close of the mention popup > Space closes the popup | lott-core |
| prompt-attachments > Complete a directory > Tab on a directory row | lott-core |
| prompt-attachments > Complete a directory > Tab on a file row | lott-core |
| prompt-attachments > Directory read at the index limit > File that the index does not hold | lott-host |
| prompt-attachments > File address and paths with spaces > File name with a space | lott-core |
| prompt-attachments > File content at the submit > File changes before the submit | lott-host |
| prompt-attachments > File content at the submit > File changes while the prompt is in the queue | lott-host |
| prompt-attachments > File index > File of an additional directory | lott-host |
| prompt-attachments > File index > Files of the run directory | lott-host |
| prompt-attachments > File that is gone at the submit > One file is gone | lott-core |
| prompt-attachments > File that is gone at the submit > Three files are gone | lott-core |
| prompt-attachments > Hidden files > Hidden directory inside a path | lott-core |
| prompt-attachments > Hidden files > Hidden file with a plain query | lott-core |
| prompt-attachments > Hidden files > Query that starts with a dot | lott-core |
| prompt-attachments > Ignore rules of the index > Git directory | lott-host |
| prompt-attachments > Ignore rules of the index > Ignored directory | lott-host |
| prompt-attachments > Ignore rules of the index > Rule of an ignore file | lott-host |
| prompt-attachments > Image chip > Image file changes after the attach | lott-host |
| prompt-attachments > Image chip > Two images | lott-core |
| prompt-attachments > Image formats > Clipboard with a TIFF image | lott-core |
| prompt-attachments > Image formats > Format from the content | lott-host |
| prompt-attachments > Image from the clipboard > Clipboard does not answer | lott-host |
| prompt-attachments > Image from the clipboard > Image in the clipboard | lott-core |
| prompt-attachments > Image from the clipboard > Text in the clipboard | lott-core |
| prompt-attachments > Image gates > Agent that is not connected | lott-core |
| prompt-attachments > Image gates > Agent without the image capability | lott-core |
| prompt-attachments > Image gates > Image over the limit | lott-core |
| prompt-attachments > Index build > Build is complete | lott-core |
| prompt-attachments > Index build > Popup during the first build | lott-core |
| prompt-attachments > Index limit > Tree with more files than the limit | lott-host |
| prompt-attachments > Index refresh > New file after the first build | lott-core |
| prompt-attachments > Index refresh > Second trigger within 5 seconds | lott-core |
| prompt-attachments > Linked file > Cases of a linked file | lott-host |
| prompt-attachments > MIME type of a file > Extension that the table does not have | lott-core |
| prompt-attachments > MIME type of a file > MIME type table | lott-core |
| prompt-attachments > Match of a query > Characters with gaps | lott-core |
| prompt-attachments > Match of a query > Upper case in the path | lott-core |
| prompt-attachments > Mention chip > Accept a directory | lott-core |
| prompt-attachments > Mention chip > Accept a file | lott-core |
| prompt-attachments > Mention chip > Delete a mention chip | lott-core |
| prompt-attachments > Mention query > Backspace in the query | lott-core |
| prompt-attachments > Mention query > Query narrows the rows | lott-core |
| prompt-attachments > Mention trigger > At sign inside a word | lott-core |
| prompt-attachments > Mention trigger > Mention after a space | lott-core |
| prompt-attachments > Mention trigger > Mention at the start of the draft | lott-core |
| prompt-attachments > Only the user attaches > Pasted mention text | lott-core |
| prompt-attachments > Only the user attaches > Suggestion with a mention text | lott-core |
| prompt-attachments > Order of the blocks > Chip between two texts | lott-core |
| prompt-attachments > Order of the blocks > Paste chip next to a mention chip | lott-core |
| prompt-attachments > Order of the blocks > Two chips with one space between them | lott-core |
| prompt-attachments > Order of the matches > Empty query | lott-core |
| prompt-attachments > Order of the matches > Three matches of one query | lott-core |
| prompt-attachments > Pasted path of a different file > Dropped file of the project | lott-core |
| prompt-attachments > Pasted path of a different file > Dropped file outside the project | lott-core |
| prompt-attachments > Pasted path of a different file > Path of a file that does not exist | lott-core |
| prompt-attachments > Pasted path of an image > Dropped image and an agent without the capability | lott-core |
| prompt-attachments > Pasted path of an image > Image file dropped on the terminal | lott-core |
| prompt-attachments > Path cleaning of a paste > Path cleaning table | lott-core |
| prompt-attachments > Path cleaning of a paste > Relative path | lott-core |
| prompt-attachments > Path cleaning of a paste > Two dropped files | lott-core |
| prompt-attachments > Query with no match > Enter with no match | lott-core |
| prompt-attachments > Rows of the mention popup > Long path on a narrow screen | lott-tui |
| prompt-attachments > Rows of the mention popup > More than 8 matches | lott-tui |
| prompt-attachments > Size text of an image > Image just over the limit | lott-core |
| prompt-attachments > Symbolic links > Link to a directory outside the tree | lott-host |
| prompt-turn > Continue a paused queue > Nothing to send | lott-core |
| prompt-turn > Elapsed time > Time format table | lott-core |
| prompt-turn > Elapsed time > Time while the session waits for the user | lott-core |
| prompt-turn > Empty draft > Draft with only an image | lott-core |
| prompt-turn > Empty draft > Draft with only spaces | lott-core |
| prompt-turn > Interrupt layers > Interrupt table | lott-core |
| prompt-turn > Interrupt layers > Overlay in a busy session | lott-core |
| prompt-turn > Interrupt of a turn > Turn ends after the interrupt | lott-core |
| prompt-turn > Interrupt of a turn > Update after the interrupt | lott-core |
| prompt-turn > Note at the turn end > Idle state two times | lott-core |
| prompt-turn > Note at the turn end > Stop reason table | lott-core |
| prompt-turn > One prompt that waits for the agent > Enter before the answer | lott-core, lott-tui |
| prompt-turn > One prompt that waits for the agent > Second send now before the answer | lott-core |
| prompt-turn > Paused queue > Paused and empty | lott-core |
| prompt-turn > Prompt that the agent did not take > Prompt comes back from the history | lott-core |
| prompt-turn > Pull the last queued prompt > Draft has text | lott-core |
| prompt-turn > Pull the last queued prompt > Empty queue | lott-core |
| prompt-turn > Pull the last queued prompt > Pull into an empty draft | lott-core |
| prompt-turn > Queue a prompt > Enter while the session waits for the user | lott-core |
| prompt-turn > Queue after a normal end > Idle state with no stop reason in v2 | lott-core |
| prompt-turn > Queue of each session > Change of the visible session | lott-core |
| prompt-turn > Queue overlay > Edit a queued prompt | lott-core |
| prompt-turn > Queue overlay > Empty queue | lott-tui |
| prompt-turn > Queue overlay > Open the queue | lott-core, lott-tui |
| prompt-turn > Queue rows > Five queued prompts | lott-core, lott-tui |
| prompt-turn > Queue rows > Prompt with many lines | lott-core |
| prompt-turn > Queue rows > Prompt with only an image | lott-core, lott-tui |
| prompt-turn > Queue rows > Two queued prompts | lott-core, lott-tui |
| prompt-turn > Refusal in v1 > Refused prompt in v2 | lott-core |
| prompt-turn > Remove and move queued prompts > Move a prompt up | lott-core |
| prompt-turn > Remove and move queued prompts > Move past the end | lott-core |
| prompt-turn > Remove and move queued prompts > Remove a prompt | lott-core |
| prompt-turn > Second interrupt > Agent does not stop | lott-core |
| prompt-turn > Send now > Idle session | lott-core |
| prompt-turn > Send now with an interrupt > Second send now | lott-core |
| prompt-turn > Send-now hint > Send-now hint table | lott-core, lott-tui |
| prompt-turn > Sessions that take no prompt > Reason table | lott-core |
| prompt-turn > Spinner > ASCII spinner | lott-tui |
| prompt-turn > Spinner > Spinner moves | lott-tui |
| prompt-turn > Status row > Changed interrupt key | lott-core |
| prompt-turn > Token count format > Count format table | lott-core |
| prompt-turn > Turn summary > Summary after an interrupt | lott-core |
| prompt-turn > Turn summary > Summary with no token use | lott-core |
| session-config > Boolean options > Boolean value by name | lott-core |
| session-config > Change a value in the config list > Select option | lott-core |
| session-config > Change at any time > Mode change in a turn | lott-core |
| session-config > Change that the user asked for > First list of a session | lott-core |
| session-config > Config list > Option of an unknown type | lott-tui |
| session-config > Config list > Options in the order of the agent | lott-tui |
| session-config > Descriptions > Description with Markdown | lott-tui |
| session-config > Descriptions > Value with no description | lott-tui |
| session-config > Ends of the thought levels > Highest level | lott-core |
| session-config > Ends of the thought levels > Lowest level | lott-core |
| session-config > Keys of a value picker > Escape | lott-core |
| session-config > Keys of a value picker > Filter the values | lott-core |
| session-config > Keys of a value picker > Select a value | lott-core |
| session-config > Mode cycle > Last mode goes to the first mode | lott-core |
| session-config > Mode cycle > Next mode | lott-core |
| session-config > Mode cycle > Session with no mode option | lott-core |
| session-config > Note for a change by the agent > Agent changes the model | lott-core |
| session-config > Note for a change by the agent > Agent changes the thought level | lott-core |
| session-config > Note for a change by the agent > Agent leaves the plan mode | lott-core |
| session-config > One entry of the session defaults > Agent refuses a default | lott-core |
| session-config > One entry of the session defaults > Category that the agent does not have | lott-core |
| session-config > One entry of the session defaults > Value is current | lott-core |
| session-config > One entry of the session defaults > Value that the agent does not have | lott-core |
| session-config > Options by category > Option with an unknown category | lott-core |
| session-config > Options by category > Two options of the category mode | lott-core |
| session-config > Options of a child session > Config list of a child | lott-tui |
| session-config > Options of a child session > Mode key in a child view | lott-core |
| session-config > Pending value > Two steps before the first response | lott-core |
| session-config > Raise and lower the thought level > Lower the level | lott-core |
| session-config > Raise and lower the thought level > Raise the level | lott-core |
| session-config > Session defaults > Defaults of a named agent | lott-core |
| session-config > Session defaults before the first prompt > No note for a default | lott-core |
| session-config > Session defaults before the first prompt > Prompt while the defaults apply | lott-core |
| session-config > Session with no option of a category > No model option | lott-core |
| session-config > Session with no option of a category > No thought level option | lott-core |
| session-config > Set actions without a ready session > Reason table | lott-core |
| session-config > Source of the options > Agent gives neither | lott-tui |
| session-config > Thought level in the model picker > Change the level in the picker | lott-core |
| session-config > Thought level in the model picker > Level on the row of the current model | lott-tui |
| session-config > Thought level in the model picker > Model with no thought level | lott-core |
| session-config > Value by argument > Unknown value | lott-core |
| session-config > Value by argument > Value by ID | lott-core |
| session-config > Value by argument > Value by name | lott-core |
| session-config > Value pickers > Model picker | lott-tui |
| session-config > Value pickers > Picker with groups | lott-tui |
| session-config > Value that is not in the list > Current value outside the list | lott-tui |
| session-config > Value that is not in the list > Cycle from an unknown value | lott-core |
| sessions > Draft and queue after a setup failure > Draft stays after the first failure | lott-core |
| sessions > Draft before the first session > Text typed during the handshake | lott-core |
| sessions > Failure of the session list > Agent exited | lott-core |
| sessions > Filter of the session list > Filter by directory | lott-core |
| sessions > Filter of the session list > Filter loads more rows | lott-core |
| sessions > Format of the local index > Entry of a session | lott-host |
| sessions > Format of the local index > File of a later version | lott-host |
| sessions > Header of the session list > Enter on the loading row | lott-core |
| sessions > Header of the session list > Header with an agent list | lott-core, lott-tui |
| sessions > Header of the session list > Header with the local index | lott-core |
| sessions > Loading session > Replay is pending | lott-tui |
| sessions > Long rows of the session list > Row on a screen of 40 columns | lott-core, lott-tui |
| sessions > New session action > Draft of the old session stays | lott-core |
| sessions > New session action > Second session | lott-core |
| sessions > Next and previous session > Next wraps to the first session | lott-core |
| sessions > Next and previous session > One live session | lott-core |
| sessions > Next and previous session > Previous wraps to the last session | lott-core |
| sessions > Next session that waits > No session waits | lott-core |
| sessions > Open a stored session > Live row | lott-core |
| sessions > Pages of the session list > End of the list | lott-core |
| sessions > Pages of the session list > Next page | lott-core |
| sessions > Pages of the session list > Short first page | lott-core |
| sessions > Row of the session list > Directory in the scope all directories | lott-core, lott-tui |
| sessions > Row of the session list > Relative time table | lott-core |
| sessions > Row of the session list > Stored session with no time | lott-core |
| sessions > Session actions without a connection > New session after the agent exited | lott-core |
| sessions > Session list > Empty list | lott-core |
| sessions > Session list > Order of the rows | lott-core |
| sessions > Session marks > Request wins over work | lott-core, lott-tui |
| sessions > Session marks > Session mark table | lott-core |
| sessions > Session setup states > Draft typed while the session starts | lott-core |
| sessions > Session start failure > Second session fails | lott-core, lott-tui |
| sessions > Session title > Agent clears the title | lott-core |
| sessions > Session title > Session with no title and no message | lott-core |
| sessions > Session title > Stored session with no title | lott-core |
| sessions > Session title > Title from the agent | lott-core |
| sessions > State of each live session > Scroll position and detail stay | lott-core |
| sessions > Stored sessions from the agent > Change back | lott-core |
| sessions > Time of the last activity > Session info update without a time | lott-core |
| sessions > Time of the last activity > Time from the agent | lott-core |
| sessions > Time of the last activity > Time from the clock | lott-core |
| sessions > Unread flag > Turn ends in a session that is not visible | lott-core |
| sessions > Unread flag > User reads the session | lott-core |
| shell-commands > Attach turned off > No chip | lott-core |
| shell-commands > Command that runs at the submit > Prompt during a long command | lott-core |
| shell-commands > Commands and the agent > Command during a turn | lott-core |
| shell-commands > Commands and the agent > Prompt during a command | lott-core |
| shell-commands > Commands at a quit and at a close > Close of the session | lott-core |
| shell-commands > Composer features in shell mode > At sign in shell mode | lott-core |
| shell-commands > Composer features in shell mode > Dropped file in shell mode | lott-core |
| shell-commands > Composer features in shell mode > Slash in shell mode | lott-core |
| shell-commands > Composer features in shell mode > Suggestion in shell mode | lott-core |
| shell-commands > Duration of a command > Fast command | lott-tui |
| shell-commands > Duration of a command > Slow command | lott-tui |
| shell-commands > End of a command > Command with a background process | lott-host |
| shell-commands > Fence of the attached output > Attached command with no output | lott-core |
| shell-commands > Fence of the attached output > Output with a code fence | lott-core |
| shell-commands > Interrupt of a command > Children of the command | lott-host |
| shell-commands > Interrupt of a command > Esc stops a command | lott-core |
| shell-commands > Kept output > Output of 3 MiB | lott-core |
| shell-commands > Kill of a command > Second Esc | lott-core |
| shell-commands > Leave shell mode > Backspace in an empty shell draft | lott-core |
| shell-commands > Leave shell mode > Ctrl+C in an empty shell draft | lott-core |
| shell-commands > Leave shell mode > Esc keeps the text | lott-core |
| shell-commands > Leave shell mode > Mode after a command starts | lott-core |
| shell-commands > One command for each session > Second command | lott-core |
| shell-commands > Only the user starts a command > Agent message with a command | lott-core |
| shell-commands > Only the user starts a command > Pasted command | lott-core |
| shell-commands > Only the user starts a command > Suggestion with an exclamation mark | lott-core |
| shell-commands > Output of a command > Live output | lott-tui |
| shell-commands > Output of a command > Long output in compact detail | lott-tui |
| shell-commands > Output of a command > Long output in full detail | lott-tui |
| shell-commands > Output of a command > Silent command | lott-tui |
| shell-commands > Run the draft as a command > Empty command | lott-core |
| shell-commands > Run the draft as a command > Run a command | lott-core |
| shell-commands > Safe output > Colour in the output | lott-tui |
| shell-commands > Safe output > Title sequence in the output | lott-tui |
| shell-commands > Shell chip > Chip of a long command | lott-core |
| shell-commands > Shell chip > Chip of a short command | lott-core |
| shell-commands > Shell chip > Two commands | lott-core |
| shell-commands > Shell chips and the draft > Chip across a clear | lott-core |
| shell-commands > Shell chips and the draft > Remove a chip | lott-core |
| shell-commands > Shell chips and the draft > Slash list with a shell chip | lott-core |
| shell-commands > Shell command item > Command of two lines | lott-tui |
| shell-commands > Shell command item > Item of a new command | lott-tui |
| shell-commands > Shell commands stay local > Nothing on the wire | lott-core |
| shell-commands > Shell commands stay local > User removes the chip | lott-core |
| shell-commands > Shell history > Entry of a command | lott-core |
| shell-commands > Shell history > Up in shell mode | lott-core |
| shell-commands > Shell history > Up outside shell mode | lott-core |
| shell-commands > Shell mode in the stash > Stash a shell draft | lott-core |
| shell-commands > Shell output in the prompt > Client command keeps the chips | lott-core |
| shell-commands > Shell output in the prompt > Command that a signal ended | lott-core |
| shell-commands > Shell output in the prompt > Prompt after a command | lott-core |
| shell-commands > Shell program > No shell variable | lott-host |
| shell-commands > Shell program > Shell of the user | lott-host |
| shell-commands > Shell program > Working directory | lott-host |
| shell-commands > Shell program that does not start > Shell that does not exist | lott-tui |
| shell-commands > Shell setting > Shell commands turned off | lott-core |
| shell-commands > Size of the attached output > Colour in attached output | lott-core |
| shell-commands > Size of the attached output > Output over the limit | lott-core |
| shell-commands > Start of shell mode > Exclamation mark in a draft with text | lott-core |
| shell-commands > Start of shell mode > Exclamation mark in an empty draft | lott-core |
| shell-commands > State of a command > Command state table | lott-tui |
| shell-commands > State of a command > Failed command | lott-tui |
| shell-commands > State of a command > Unknown command | lott-tui |
| shell-commands > Streams and process group > Command that reads its input | lott-host |
| shell-commands > Streams and process group > Command that tests for a terminal | lott-host |
| shell-commands > Streams and process group > Output and error output | lott-host |
| shell-commands > Where shell mode can start > Agent exited | lott-core |
| shell-commands > Where shell mode can start > Child view | lott-core |
| shell-commands > Where shell mode can start > No visible session | lott-core |
| status-line > Context item > Context use | lott-tui |
| status-line > Context item > New update replaces the values | lott-tui |
| status-line > Context item > Round down | lott-tui |
| status-line > Context item > Size of zero | lott-tui |
| status-line > Context warning > No colour | lott-tui |
| status-line > Context warning > Warning table | lott-tui |
| status-line > Cost item > Agent reports no cost | lott-tui |
| status-line > Cost item > Cost in dollars | lott-tui |
| status-line > Cost item > Other currency | lott-tui |
| status-line > Cost item > Update with no cost | lott-tui |
| status-line > Footer items > Directory and protocol | lott-tui |
| status-line > Footer items > Footer item table | lott-tui |
| status-line > Footer message > Message goes after 5 seconds | lott-tui |
| status-line > Footer message > Message goes at the next key | lott-tui |
| status-line > Footer message > Message with a line break | lott-tui |
| status-line > Footer message > New message | lott-tui |
| status-line > Footer message on a narrow screen > Long message at 40 columns | lott-tui |
| status-line > Footer row > Default footer | lott-tui |
| status-line > Footer row > Footer under an overlay | lott-tui |
| status-line > Footer row > Order from the setting | lott-tui |
| status-line > Hints > Busy session | lott-tui |
| status-line > Hints > Draft with text | lott-tui |
| status-line > Hints > Hint table | lott-tui |
| status-line > Hints > No session | lott-tui |
| status-line > Item names that are not valid > Name two times | lott-tui |
| status-line > Item names that are not valid > Unknown item | lott-tui |
| status-line > Key names in the hints > Key name table | lott-tui |
| status-line > Keys in the hints > Action with no key | lott-tui |
| status-line > Keys in the hints > Changed key | lott-tui |
| status-line > Keys in the hints > Last key of the list | lott-tui |
| status-line > Long agent text > Long agent name | lott-tui |
| status-line > Long agent text > Long model name | lott-tui |
| status-line > Narrow screen > Hints leave for a long mode name | lott-tui |
| status-line > Narrow screen > Items leave at 80 columns | lott-tui |
| status-line > Narrow screen > Mode stays at 40 columns | lott-tui |
| status-line > Option items > Agent with no model option | lott-tui |
| status-line > Option items > Boolean option | lott-tui |
| status-line > Option items > Select option | lott-tui |
| status-line > Pending value > Agent answers | lott-tui |
| status-line > Pending value > Agent refuses | lott-tui |
| status-line > Pending value > Mode change is pending | lott-tui |
| status-line > Session on screen > No session | lott-tui |
| status-line > Sessions item > One live session | lott-tui |
| status-line > Sessions item > One session waits | lott-tui |
| status-line > Sessions item > Three live sessions | lott-tui |
| status-line > Tokens item > Agent reports no token use | lott-tui |
| status-line > Tokens item > Token use of the last turn | lott-tui |
| status-line > Values of one session only > Parent with a child | lott-tui |
| status-line > Values of one session only > Two live sessions | lott-tui |
| subagents > Actions that are not possible for a child session > Close in a child view | lott-core |
| subagents > Actions that are not possible for a child session > Fork in a child view | lott-core |
| subagents > Announcement of a child session > Child of a child | lott-core |
| subagents > Announcement of a child session > First announcement | lott-core |
| subagents > Announcements in a replay > Announcement after the replay | lott-core |
| subagents > Announcements in a replay > Replay of a running child | lott-core |
| subagents > Child session that stops > Agent confirms the stop | lott-core |
| subagents > Child session that stops > Second stop | lott-core |
| subagents > Child session with an unknown state > Agent loses sight of a child | lott-core, lott-tui |
| subagents > Child sessions and the live sessions > Limit with children | lott-core |
| subagents > Child sessions and the live sessions > Session list with a child | lott-core |
| subagents > Child view > Row of the child view | lott-core, lott-tui |
| subagents > Child view > Text in a child view | lott-core, lott-tui |
| subagents > Directories of a child session > Child takes the directory of the parent | lott-core |
| subagents > Directories of a child session > Child with its own directory | lott-core |
| subagents > End of a child session with its parent > Parent closes | lott-core |
| subagents > Fields of an announcement > Cancel permission goes away | lott-core |
| subagents > Fields of an announcement > Field that the update does not give | lott-core |
| subagents > Fields of an announcement > Field with null | lott-core |
| subagents > Leave a child view > Back from a child of a child | lott-core |
| subagents > Leave a child view > Next session from a child view | lott-core |
| subagents > Open a child view > Open from a tool call | lott-core |
| subagents > Open a child view > Unknown session in a tool call | lott-core |
| subagents > Parent that opens again > New announcement after the resume | lott-core |
| subagents > Parent that opens again > Parent that loads again | lott-core |
| subagents > Parent that opens again > Resume after a restart of the agent | lott-core |
| subagents > Requests of a child session > Permission request of a child | lott-core, lott-tui |
| subagents > Requests of a child session > Root session that is not visible | lott-core |
| subagents > Session messages > Chunk before the message | lott-core |
| subagents > Session messages > Chunks and a replacement | lott-core |
| subagents > State of a child session > Child state table | lott-core |
| subagents > Stop a child session > Child that the user cannot stop | lott-core |
| subagents > Stop a child session > Stop a child from the viewer | lott-core |
| subagents > Stop reason of a child session > Child ends with an error | lott-core |
| subagents > Stop reason of a child session > Child ends with no stop reason | lott-core |
| subagents > Subagent item > Later update does not move the item | lott-core |
| subagents > Subagent item > No preview in compact detail | lott-core |
| subagents > Subagent item > Preview in full detail | lott-core |
| subagents > Subagent list > List with a child of a child | lott-core, lott-tui |
| subagents > Subagent list > Session with no child | lott-core |
| subagents > Subagents row > All children are idle | lott-core, lott-tui |
| subagents > Subagents row > Child with an unknown state | lott-core |
| subagents > Timeline of a child session > Same tool call ID in two sessions | lott-core |
| subagents > Timeline of a child session > Update of a child | lott-core |
| subagents > Transcript actions in a child view > Copy in a child view | lott-core |
| subagents > Transcript actions in a child view > Viewer in a child view | lott-core |
| subagents > Use data of a child session > Child with no cost | lott-tui |
| subagents > Use data of a child session > Cost of a child | lott-tui |
| terminal-integration > Form of the sequences > Answer that ends with a bell | lott-tui |
| themes > Background > Background table | lott-core |
| themes > Background > Setting wins over the terminal | lott-core |
| themes > Built-in themes > Complete built-in themes | lott-core |
| themes > Built-in themes > Default theme | lott-core |
| themes > Colour depth > Colour depth table | lott-core |
| themes > Colour depth > Setting wins over the variables | lott-core |
| themes > Colour roles > Custom colour reaches the screen | lott-tui |
| themes > Colour roles > Role table | lott-core |
| themes > Colour values > Colour value table | lott-core, lott-host |
| themes > Colour-blind themes > Hues of the colour-blind themes | lott-core |
| themes > Colours at a lower depth > ANSI name with true colour | lott-core |
| themes > Colours at a lower depth > Red at each depth | lott-core |
| themes > Colours of the terminal theme > No RGB with true colour | lott-core, lott-tui |
| themes > Contrast > Contrast pair table | lott-core |
| themes > Contrast > Text that has sufficient contrast | lott-core |
| themes > Contrast correction > Correction for one pair | lott-core |
| themes > Contrast correction > Dim text that is too dark | lott-core |
| themes > Custom theme files > Name of a built-in theme | lott-core |
| themes > Custom theme files > New file while lott runs | lott-core, lott-host |
| themes > Custom theme files > Theme beside the configuration file | lott-core, lott-host |
| themes > Custom theme format > No base | lott-core |
| themes > Custom theme format > One role on a base | lott-core |
| themes > Faults of a custom theme > Bad colour | lott-core |
| themes > Faults of a custom theme > Broken theme file | lott-core, lott-host |
| themes > Faults of a custom theme > Unknown role | lott-core |
| themes > Fixed themes > Fixed theme on a light terminal | lott-core |
| themes > Fixed themes > Fixed values | lott-core |
| themes > Life of a theme choice > Next run | lott-core, lott-host |
| themes > Nearest colour > Exact grey | lott-core |
| themes > Nearest colour > Two greys at the same distance | lott-core |
| themes > No colour > No colour sequence | lott-tui |
| themes > No contrast correction for terminal colours > ANSI colour in a custom theme | lott-core |
| themes > Redraw after a theme change > Theme from a reload | lott-tui |
| themes > Role values of the terminal theme > Added line in the terminal theme | lott-tui |
| themes > Role values of the terminal theme > Search match in the terminal theme | lott-tui |
| themes > Role values of the terminal theme > Terminal theme table | lott-core |
| themes > Syntax highlight > Keyword and string | lott-tui |
| themes > Syntax highlight > Language table | lott-core, lott-tui |
| themes > Syntax highlight > Unknown language | lott-tui |
| themes > Theme by name > Theme from the slash command | lott-core, lott-tui |
| themes > Theme by name > Unknown name in the slash command | lott-core |
| themes > Theme picker > Cancel the picker | lott-core, lott-tui |
| themes > Theme picker > Keep a theme | lott-core, lott-tui |
| themes > Theme picker > Live preview | lott-core, lott-tui |
| themes > Theme setting > Built-in theme by name | lott-core |
| themes > Theme setting > Unknown theme | lott-core |
| themes > Use of the background > Tint on a dark terminal | lott-core |
| themes > Use of the background > Tint on a light terminal | lott-core |
| tool-calls > Changes of a v2 diff > Change table | lott-core |
| tool-calls > Colours of a diff > Changed word | lott-core, lott-tui |
| tool-calls > Colours of a diff > Diff with no colour | lott-core |
| tool-calls > Compact detail > Completed read | lott-core |
| tool-calls > Content blocks of a tool call > Image content | lott-core |
| tool-calls > Content blocks of a tool call > Markdown text | lott-core |
| tool-calls > Content blocks of a tool call > Unknown content type | lott-core |
| tool-calls > Diff counts > New file | lott-core |
| tool-calls > Diff counts > One changed line | lott-core |
| tool-calls > Diff counts > Patch of a v2 diff | lott-core |
| tool-calls > Diff from two texts > One changed line in a long file | lott-core |
| tool-calls > Diff from two texts > Only the line ends differ | lott-core |
| tool-calls > Diff from two texts > Two hunks | lott-core |
| tool-calls > Diff in compact detail > Diff longer than the limit | lott-core |
| tool-calls > Diff in compact detail > Diff of a pending tool call | lott-core |
| tool-calls > Diff of a change that did not happen > Completed edit | lott-core |
| tool-calls > Diff of a change that did not happen > Failed edit | lott-core |
| tool-calls > Diff of a change that did not happen > Rejected edit | lott-core |
| tool-calls > Diff that is too large > Two large texts | lott-core |
| tool-calls > Diff with no change > Equal texts | lott-core |
| tool-calls > Display terminal > Terminal of a v2 agent | lott-core |
| tool-calls > Display terminal > Terminal of the v1 extension | lott-core |
| tool-calls > Display terminal > Terminal that a signal ended | lott-core |
| tool-calls > Duration > Duration from the start of the work | lott-core |
| tool-calls > Duration > Time of a permission request | lott-core |
| tool-calls > Duration > Tool call with no in progress status | lott-core |
| tool-calls > Duration format > Duration table | lott-core |
| tool-calls > Duration format > Stopped tool call | lott-core |
| tool-calls > Exit status fact > Exit table | lott-core |
| tool-calls > Failed tool call in compact detail > Failed command | lott-core |
| tool-calls > Failed tool call in compact detail > Long error text | lott-core |
| tool-calls > Failed tool call in compact detail > Short error text | lott-core |
| tool-calls > Full detail > Completed tool call in full detail | lott-core |
| tool-calls > Full detail > Long diff in full detail | lott-core |
| tool-calls > Group in the viewer > Open a group | lott-core, lott-tui |
| tool-calls > Groups of tool calls > Hidden thought between two reads | lott-core |
| tool-calls > Groups of tool calls > One read alone | lott-core |
| tool-calls > Groups of tool calls > Only reads | lott-core |
| tool-calls > Groups of tool calls > Reads and a search | lott-core |
| tool-calls > Header of a diff > New file | lott-core |
| tool-calls > Header of a diff > Path inside the session directory | lott-core |
| tool-calls > Header of a diff > Path outside the session directory | lott-core |
| tool-calls > Kinds > Kind table | lott-core |
| tool-calls > Kinds > Think tool call with hidden thoughts | lott-core |
| tool-calls > Limit of terminal output > Two mebibytes of output | lott-core |
| tool-calls > Locations > Location with a line | lott-core |
| tool-calls > Locations > Location with no line | lott-core |
| tool-calls > Order of content > New content list | lott-core |
| tool-calls > Order of content > Three content items | lott-core |
| tool-calls > Patch of a v2 diff > Git patch | lott-core |
| tool-calls > Patch of a v2 diff > No patch | lott-core |
| tool-calls > Patch of a v2 diff > Unknown patch format | lott-core |
| tool-calls > Permission outcome > Cancelled request | lott-core |
| tool-calls > Permission outcome > Selected option | lott-core |
| tool-calls > Raw data is not parsed > Command only in the raw input | lott-core |
| tool-calls > Raw input and raw output > Large raw output | lott-core |
| tool-calls > Raw input and raw output > Small raw input | lott-core |
| tool-calls > Row of a tool call > Row with no fact | lott-core |
| tool-calls > Row of a tool call > Row with two facts | lott-core |
| tool-calls > Running terminal in compact detail > Command that ends well | lott-core |
| tool-calls > Running terminal in compact detail > Command that prints | lott-core |
| tool-calls > Session content > Child session with no title | lott-core |
| tool-calls > Session content > Tool call that starts a subagent | lott-core |
| tool-calls > Status marks > No colour | lott-core |
| tool-calls > Status marks > Status table | lott-core, lott-tui |
| tool-calls > Stop one tool call or terminal > Terminal with the cancel capability | lott-core |
| tool-calls > Stop one tool call or terminal > Tool call with the cancel capability | lott-core |
| tool-calls > Stop one tool call or terminal > v1 tool call | lott-core |
| tool-calls > Syntax colour of a diff > Rust file | lott-core, lott-tui |
| tool-calls > Syntax colour of a diff > Unknown extension | lott-core, lott-tui |
| tool-calls > Terminal with no output > Silent command | lott-core |
| tool-calls > Terminal with no output > Unknown terminal ID | lott-core |
| tool-calls > Title > Empty title | lott-core |
| tool-calls > Title > Long title in compact detail | lott-core |
| tool-calls > Title > Long title in full detail | lott-core |
| tool-calls > Title > No title and no name | lott-core |
| tool-calls > Tool call entity > Title that arrives later | lott-core |
| tool-calls > Tool call entity > Update for an unknown ID | lott-core |
| tool-calls > Tool call entity > Update with one field | lott-core |
| tool-calls > Tool calls that are not in a group > Failed read between reads | lott-core |
| tool-calls > Tool calls that are not in a group > Full detail | lott-core |
| tool-calls > Updates of a group > New content for a read of a group | lott-core |
| tool-calls > Updates of a group > Read that completes | lott-core |
| tool-calls > Working directory of a terminal > Directory inside the session directory | lott-core |
| transcript > Attachments in a user message > File and image | lott-tui |
| transcript > Attachments in a user message > File outside the session directory | lott-tui |
| transcript > Blocks of one message > Image between two texts | lott-tui |
| transcript > Blocks of one message > Text in three chunks | lott-tui |
| transcript > Blocks that are not text > Block table | lott-tui |
| transcript > Chunks with a message ID > One ID for a thought and a message | lott-core, lott-tui |
| transcript > Chunks with a message ID > Two messages that interleave | lott-core, lott-tui |
| transcript > Chunks without a message ID > Chunk after an item with an ID | lott-core, lott-tui |
| transcript > Chunks without a message ID > Chunks of one message | lott-core, lott-tui |
| transcript > Chunks without a message ID > Tool call between two chunks | lott-core, lott-tui |
| transcript > Code blocks > Block with no label | lott-tui |
| transcript > Code blocks > Long line | lott-tui |
| transcript > Copy a code block > No code block | lott-tui |
| transcript > Copy a code block > One code block | lott-tui |
| transcript > Copy a code block > Two code blocks | lott-tui |
| transcript > Copy an item > Copy a user message | lott-tui |
| transcript > Copy an item > Copy an agent message | lott-tui |
| transcript > Copy the last agent message > Copy from the composer | lott-core |
| transcript > Copy the last agent message > No agent message | lott-core |
| transcript > Current match > Count in the status row | lott-tui |
| transcript > Current match > Match opens a folded item | lott-tui |
| transcript > Default export file > Default name | lott-core, lott-host |
| transcript > Default export file > Session ID with a path separator | lott-host |
| transcript > Detail of a session view > Full detail shows a folded thought | lott-core, lott-tui |
| transcript > Detail toggle > Other session keeps its detail | lott-core, lott-tui |
| transcript > Detail toggle > Toggle to full detail | lott-core, lott-tui |
| transcript > Draw only what changed > One chunk in a long timeline | lott-tui |
| transcript > Echo of the prompt in v1 > Echo in two chunks with other text | lott-core |
| transcript > Echo of the prompt in v1 > Echo with the same text | lott-core |
| transcript > Embedded text resource > Open an embedded text | lott-tui |
| transcript > Empty session > First item | lott-tui |
| transcript > Empty session > New session | lott-tui |
| transcript > Export text > Export table | lott-core |
| transcript > Export text > Small session | lott-core |
| transcript > Export to a file > Directory that does not exist | lott-host |
| transcript > Export to a file > Export to a path | lott-core, lott-host |
| transcript > Export to a file > File that exists | lott-host |
| transcript > Find action > Find with no text | lott-tui |
| transcript > Find action > Find with text | lott-tui |
| transcript > Folded thoughts > Long first line | lott-tui |
| transcript > Folded thoughts > Thought that ended | lott-tui |
| transcript > Folded thoughts > Thought that streams | lott-tui |
| transcript > Follow the end > New text after a scroll up | lott-core, lott-tui |
| transcript > Follow the end > New text while the view follows | lott-core, lott-tui |
| transcript > Jumps in the viewer > Next tool call | lott-tui |
| transcript > Jumps in the viewer > No earlier prompt | lott-tui |
| transcript > Look of a user message > Markdown marks in a prompt | lott-tui |
| transcript > Look of a user message > Prompt with two lines | lott-tui |
| transcript > Markdown in an agent message > Construct that is not in the table | lott-tui |
| transcript > Markdown in an agent message > Markdown table | lott-tui |
| transcript > Markdown of a message that is not complete > Fence that closes later | lott-tui |
| transcript > Markdown of a message that is not complete > Open bold | lott-tui |
| transcript > Markdown of a message that is not complete > Open code fence | lott-tui |
| transcript > Movement in the viewer > Half a page down | lott-tui |
| transcript > Movement in the viewer > Up at the first item | lott-tui |
| transcript > New items row > Back to the end | lott-core, lott-tui |
| transcript > New items row > Item that grows | lott-core, lott-tui |
| transcript > New items row > Three new items | lott-core, lott-tui |
| transcript > Next and previous match > Wrap at the end | lott-tui |
| transcript > Next and previous match > Wrap at the start | lott-tui |
| transcript > Notes > Note kinds | lott-tui |
| transcript > Open and fold in the viewer > Open all and fold all | lott-tui |
| transcript > Open and fold in the viewer > Open one thought | lott-tui |
| transcript > Order of items > Late update of an earlier tool call | lott-core, lott-tui |
| transcript > Prompt of the user in the timeline > Agent that sends no echo | lott-core, lott-tui |
| transcript > Prompt with a message ID > Response before the user message | lott-core |
| transcript > Prompt with a message ID > User message before the response | lott-core |
| transcript > Resize > Resize after a scroll up | lott-core, lott-tui |
| transcript > Resize > Resize while the view follows | lott-core, lott-tui |
| transcript > Scroll actions > Half a page | lott-core, lott-tui |
| transcript > Scroll actions > Scroll while a permission dialog is open | lott-core, lott-tui |
| transcript > Search input > Leave the input | lott-tui |
| transcript > Search input > Run a search | lott-tui |
| transcript > Search matches > Lower case text | lott-tui |
| transcript > Search matches > Match in folded detail | lott-tui |
| transcript > Search matches > Text with an upper case letter | lott-tui |
| transcript > Search with no match > No match | lott-tui |
| transcript > Session that loads > End of a load | lott-core, lott-tui |
| transcript > Shown and hidden thoughts > Hidden thought | lott-tui |
| transcript > Shown and hidden thoughts > Shown thought | lott-tui |
| transcript > Space between items > Message, two tool calls, message | lott-tui |
| transcript > Sticky prompt > Long answer | lott-tui |
| transcript > Sticky prompt > Prompt in view | lott-tui |
| transcript > Syntax colour > Known label | lott-tui |
| transcript > Syntax colour > Setting is off | lott-tui |
| transcript > Syntax colour > Unknown language | lott-tui |
| transcript > Tables > Table that fits | lott-tui |
| transcript > Tables > Wide cell | lott-tui |
| transcript > Tables as stacked records > Ten columns on a narrow screen | lott-tui |
| transcript > Text width > Limit larger than the screen | lott-tui |
| transcript > Text width > Wide screen with a limit | lott-tui |
| transcript > Thoughts toggle > Other session keeps its mode | lott-core, lott-tui |
| transcript > Thoughts toggle > Show the thoughts | lott-core, lott-tui |
| transcript > Transcript in the external editor > Open and close the editor | lott-core, lott-host |
| transcript > Transcript viewer > Close the viewer | lott-tui |
| transcript > Transcript viewer > Open the viewer | lott-tui |
| transcript > Transcript viewer > Viewer with no item | lott-tui |
| transcript > User chunks at other times > Replay of a stored session | lott-core, lott-tui |
| transcript > User chunks at other times > User chunk after the answer started | lott-core, lott-tui |
| transcript > Viewer actions with no target > Stop on a message | lott-tui |
| transcript > Viewer keeps its position > Items arrive while the viewer is open | lott-tui |
| vim-mode > Alias keys > Alias key table | lott-core |
| vim-mode > Alias keys > Backspace in normal mode | lott-core |
| vim-mode > Chips and character clusters > Delete a chip with x | lott-core |
| vim-mode > Chips and character clusters > Put a chip back | lott-core |
| vim-mode > Chips and character clusters > Wide character | lott-core |
| vim-mode > Commands of the visual modes > Change between the visual modes | lott-core |
| vim-mode > Commands of the visual modes > Other end of the selection | lott-core |
| vim-mode > Commands of the visual modes > Replace the selection with the register | lott-core |
| vim-mode > Commands of the visual modes > Visual command table | lott-core |
| vim-mode > Commands that start insert mode > Append at the end of the line | lott-core |
| vim-mode > Commands that start insert mode > Change a full line | lott-core |
| vim-mode > Commands that start insert mode > Insert command table | lott-core |
| vim-mode > Commands that start insert mode > Open a line below | lott-core |
| vim-mode > Commands without a count > Count before i | lott-core |
| vim-mode > Counts > Count before a doubled operator | lott-core |
| vim-mode > Counts > Count before a motion | lott-core |
| vim-mode > Counts > Count inside an operator | lott-core |
| vim-mode > Counts > Zero as a motion and as a digit | lott-core |
| vim-mode > Cursor shape and place > Cursor at the end of a line | lott-core |
| vim-mode > Cursor shape and place > Shape in two modes | lott-core |
| vim-mode > Escape key > Esc cancels an operator | lott-core |
| vim-mode > History from normal mode > Older prompt with k | lott-core |
| vim-mode > History from normal mode > Operator on the last line | lott-core |
| vim-mode > Join of lines > Join two lines | lott-core |
| vim-mode > Join of lines > Join with an empty line | lott-core |
| vim-mode > Key order outside insert mode > Composer action in normal mode | lott-core |
| vim-mode > Key order outside insert mode > Edit key in normal mode | lott-core |
| vim-mode > Key order outside insert mode > Vim key wins over a composer key | lott-core |
| vim-mode > Key that ends an operator > Wrong key after an operator | lott-core |
| vim-mode > Keys of insert mode > Composer keys in insert mode | lott-core |
| vim-mode > Keys of insert mode > History search in insert mode | lott-core |
| vim-mode > Keys with no command > Letter with no command | lott-core |
| vim-mode > Line forms of the operators > Delete the only line | lott-core |
| vim-mode > Line forms of the operators > Delete to the end of the line | lott-core |
| vim-mode > Line forms of the operators > Line form table | lott-core |
| vim-mode > Lines and words > Line motion on a wrapped line | lott-core |
| vim-mode > Lines and words > Word and WORD | lott-core |
| vim-mode > Mode label > Mode label table | lott-core |
| vim-mode > Modes > Insert mode after a submit | lott-core |
| vim-mode > Modes > Mode after the stash | lott-core |
| vim-mode > Modes > Start mode | lott-core |
| vim-mode > Motion that cannot move > Character that is not in the line | lott-core |
| vim-mode > Motion that cannot move > Count larger than the draft | lott-core |
| vim-mode > Motions > Find a character | lott-core |
| vim-mode > Motions > Line number | lott-core |
| vim-mode > Motions > Matching bracket | lott-core |
| vim-mode > Motions > Motion table | lott-core |
| vim-mode > Operators > Change to the end of a word | lott-core |
| vim-mode > Operators > Delete a word | lott-core |
| vim-mode > Operators > Yank changes no text | lott-core |
| vim-mode > Other commands of normal mode > Change of case | lott-core |
| vim-mode > Other commands of normal mode > Indent and remove the indent | lott-core |
| vim-mode > Other commands of normal mode > Normal command table | lott-core |
| vim-mode > Other commands of normal mode > Replace a character | lott-core |
| vim-mode > Pairs of text objects > Brackets on two lines | lott-core |
| vim-mode > Pairs of text objects > Nested brackets | lott-core |
| vim-mode > Pairs of text objects > Quote object from before the quote | lott-core |
| vim-mode > Pairs of text objects > Quote object with its space | lott-core |
| vim-mode > Paste outside insert mode > Paste in normal mode | lott-core |
| vim-mode > Paste outside insert mode > Pasted text is no command | lott-core |
| vim-mode > Quit key outside insert mode > Ctrl+D in normal mode with an empty draft | lott-core |
| vim-mode > Quit key outside insert mode > Ctrl+D in normal mode with text | lott-core |
| vim-mode > Range of a motion > Exclusive motion | lott-core |
| vim-mode > Range of a motion > Inclusive motion | lott-core |
| vim-mode > Range of a motion > Linewise motion | lott-core |
| vim-mode > Register > Kill in insert mode and put in normal mode | lott-core |
| vim-mode > Register > Put text that is not linewise | lott-core |
| vim-mode > Register > Yank a line and put it | lott-core |
| vim-mode > Register > Yank in normal mode and the yank action | lott-core |
| vim-mode > Repeat of a visual change > Repeat a delete of two characters | lott-core |
| vim-mode > Repeat of the last change > New count for a repeat | lott-core |
| vim-mode > Repeat of the last change > Repeat a change with typed text | lott-core |
| vim-mode > Repeat of the last change > Repeat a delete | lott-core |
| vim-mode > Submit from the vim mode > Enter after an operator | lott-core |
| vim-mode > Submit from the vim mode > Enter in normal mode | lott-core |
| vim-mode > Text objects > Change inside a word | lott-core |
| vim-mode > Text objects > Delete a word with its space | lott-core |
| vim-mode > Text objects > No bracket around the cursor | lott-core |
| vim-mode > Text objects > Text object table | lott-core |
| vim-mode > Trigger characters in the vim mode > Slash in normal mode | lott-core |
| vim-mode > Undo steps in the vim mode > Redo | lott-core |
| vim-mode > Undo steps in the vim mode > Undo a change command | lott-core |
| vim-mode > Undo steps in the vim mode > Undo one stay in insert mode | lott-core |
| vim-mode > Vim mode setting > Key map does not change a vim key | lott-core |
| vim-mode > Vim mode setting > Vim mode off | lott-core |
| vim-mode > Visual modes > Select and delete characters | lott-core |
| vim-mode > Visual modes > Select and yank lines | lott-core |
| vim-mode > Visual modes > Text object in visual mode | lott-core |
| vim-mode > Word motions after an operator > Change a word keeps the space | lott-core |
| vim-mode > Word motions after an operator > Delete the last word of a line | lott-core |
