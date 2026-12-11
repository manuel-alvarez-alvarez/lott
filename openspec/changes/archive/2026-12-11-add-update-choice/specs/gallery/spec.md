## MODIFIED Requirements

### Requirement: Scenes of the group dialogs
The group `dialogs` SHALL show each dialog band and the note of the composer row under a band.

#### Scenario: Scene table of the group dialogs
- **WHEN** the gallery command writes the group `dialogs`
- **THEN** it writes a scene for each row of this table, which shows the content of its row

| Id | Content | Text in the frame |
| --- | --- | --- |
| `dialogs-permission-edit` | The permission band of an edit with its diff, its options and the selected option. | `Permission · Edit src/parser.rs` |
| `dialogs-permission-execute` | The permission band of a command, with its locations. | `cargo test` |
| `dialogs-permission-queue` | A permission band with a second request that waits, as the position fact shows. | `1 of 2` |
| `dialogs-permission-no-option` | A permission request with no option. | `Permission` |
| `dialogs-permission-full` | The full view of a permission request. | `Edit src/parser.rs` |
| `dialogs-permission-aside` | The composer note while the user puts a permission request aside. | `Permission` |
| `dialogs-question-form` | A form question with a text field, a choice field and a boolean field, and the focus on the choice. | `Question` |
| `dialogs-question-errors` | A form question after a submit that failed the checks. | `required` |
| `dialogs-question-url` | A URL question with its host and buttons. | `example.com` |
| `dialogs-question-unsupported` | A question that `lott` cannot show. | `Question` |
| `dialogs-quit` | The quit confirmation with two sessions that still work. | `Quit` |
| `dialogs-restart` | The restart confirmation. | `Restart` |
| `dialogs-consent` | The consent of a registry agent with its lines. | `Fake Agent` |
| `dialogs-update-choice` | The update choice of an installed registry agent, with the row `Update` selected. | `Update available` |
| `dialogs-login-command` | The confirmation of a login command with its command line and a risky environment entry. | `login` |
| `dialogs-logout` | The logout confirmation. | `Log out` |
| `dialogs-close-session` | The confirmation of the close of a busy session. | `Close this session? It still works.` |
| `dialogs-delete-session` | The confirmation of the delete of a stored session. | `Delete` |
| `dialogs-archive-session` | The confirmation of the archive of a live session. | `Archive` |
| `dialogs-rename` | The rename input with a title. | `Rename` |
