## Terms

| Term | Meaning |
| --- | --- |
| Update choice dialog | The dialog that asks the user to update an installed `binary` agent or to keep its installed version. |
| Installed version | The newest version directory in `agents/<id>/`, when the index version is not on disk. |
| Kept version | The installed version after the user chose `Keep`. |

## Decisions

### The dialog is a confirmation with two selectable rows

The dialog has three outcomes: update, keep and back. The `confirm` context has only `confirm.yes` and `confirm.no`.

| Option | Reason |
| --- | --- |
| Chosen: two rows that `list.up` and `list.down` select, `confirm.yes` runs the selected row, `confirm.no` goes back | It uses the keys that the `confirm` context has. The login command confirmation already selects rows with them. |
| New actions `confirm.update` and `confirm.keep` | They add two actions and two default keys to the keymap for one dialog. |
| `confirm.no` keeps the installed version | `Esc` must go back, as for the consent dialog. |

The row `Update to <index version>` is selected when the dialog shows, so that `Enter` does what `lott` did before.

### The key guard applies

`Keep` can start a program with no other dialog, when `consent.json` approves the installed version.
The key guard rule of `keymap` covers each view that starts a program. So the guard applies to this dialog too.

### Only a newer index version asks

The task names "a different, newer version".
The host compares the versions as `major.minor.patch` numbers, as the index requires.
When the installed version is newer than the index version, no dialog shows, and the start installs the index version as before.

### The kept version uses the index target

The index describes only its own version.
The kept version starts the `cmd` of the index target in the directory of the kept version, with the `args` and the `env` of the index.
The host builds this command beside the command of the index version, in `StartPlan`.
`RegistryAvailability` keeps its shape, because the task "Mark installed agents in the agent picker" reads it.

### The consent of a kept version shows no download

The consent dialog of a kept version names the kept version and its command.
It shows `Download: none, installed` in place of the archive address, because `lott` downloads nothing.
It shows no checksum line: the checksum of the index target is of a different archive.

### No prune after a kept version

The prune after the handshake removes each other version. After `Keep`, the index version is not on disk, so a prune has nothing to keep.
`lott` therefore removes no version directory after a start of a kept version.
