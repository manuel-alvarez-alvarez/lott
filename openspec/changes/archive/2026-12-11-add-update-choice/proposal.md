## Why

When the index names a newer version of an installed `binary` agent, `lott` installs it at the next start.
The user cannot keep the version that works for them, and the start needs the network.
The user must be able to update or keep the installed version at each start.

## What Changes

- Add the update choice dialog. It shows before the consent dialog when a `binary` agent has an older version on disk.
- The dialog shows the agent name, the installed version and the index version, with the actions `Update to <index version>` and `Keep <installed version>`.
- `Update` continues as before: the consent dialog, the download, the install, and the prune after the handshake.
- `Keep` starts the newest installed version. It sends no request to an archive address and removes no version directory.
- `Keep` asks for consent only when `consent.json` has no approval of the installed version and kind.
- `lott` stores no choice. The dialog shows again at each start while the update exists.
- `Esc` goes back to the picker, or quits with status 0 when the user named the agent.
- The key guard applies to the dialog, because `Keep` can start a program at once.
- The gallery has the scene `dialogs-update-choice`.

## Capabilities

- `agent-catalog`: the update choice dialog, its content and its actions, the start of a kept version, and the consent of a kept version.
- `keymap`: the key guard of the update choice dialog.
- `gallery`: the scene `dialogs-update-choice`.
