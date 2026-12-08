# Tasks

Each group is one code task. Each code task ends with a program that works and with `just check` green.
Each code task writes or updates one test for each scenario of its requirements, and cites the scenario as [spec-workflow.md](../../../../docs/spec-workflow.md) tells.
Each requirement of the delta specs is in one group only.
Each test is in the crate that owns its seam, by the layer rules of [guardrails.md](../../../../docs/guardrails.md#layer-rules): `lott-host` for the configuration file, `lott-acp` for the wire, `lott-core` for the model and the keys, and `lott-tui` for the drawing.
In the test tables, `(new)` marks a test that does not exist yet. A scenario that the table does not name keeps its present test, which the task updates.
The groups are independent, with two links. The group `providers` owns the gate rows of `session/archive` in `Method gates`. The group `MCP servers` owns the gate rows of `session.mcp` and `session.archive` in `Capabilities of version 2`. The group `archive` writes its code against these rows.

## 1. MCP servers

Part `MCP servers`.

- [x] 1.1 Read the tables `mcp_servers` and drop the tables that are not valid.
- [x] 1.2 Send the servers that the agent accepts in each setup request, by the gates of version 1 and version 2, in their wire form.
- [x] 1.3 Show the servers in the status view.
- [x] 1.4 Send the setup request again with no server when the agent rejects the servers, and write the warning note.

Requirements:

- `mcp-servers`: Servers in the configuration file, Servers that are not valid, Servers in a setup request, Wire form of a server, Transports that the agent accepts, Servers in the status view, Servers that the agent rejects, Second request that fails
- `configuration`: Tables of servers and providers
- `diagnostics`: Headings of the status view
- `acp-v1`: Session setup parameters
- `acp-v2`: Capabilities of version 2

| Scenario | Test file | Test name |
| --- | --- | --- |
| `mcp-servers` > Servers in the configuration file > Server of each transport | `crates/lott-host/tests/it/configuration.rs` | `server_of_each_transport` (new) |
| `mcp-servers` > Servers in the configuration file > Type left out | `crates/lott-host/tests/it/configuration.rs` | `type_left_out` (new) |
| `mcp-servers` > Servers that are not valid > Stdio server with no command | `crates/lott-host/tests/it/configuration.rs` | `stdio_server_with_no_command` (new) |
| `mcp-servers` > Servers that are not valid > Unknown type | `crates/lott-host/tests/it/configuration.rs` | `unknown_type` (new) |
| `mcp-servers` > Servers in a setup request > No server configured | `crates/lott-acp/tests/it/mcp_servers.rs` | `no_server_configured` (new) |
| `mcp-servers` > Wire form of a server > Stdio server in a new session | `crates/lott-acp/tests/it/mcp_servers.rs` | `stdio_server_in_a_new_session` (new) |
| `mcp-servers` > Wire form of a server > Stdio server in version 2 | `crates/lott-acp/tests/it/mcp_servers.rs` | `stdio_server_in_version_2` (new) |
| `mcp-servers` > Wire form of a server > Http server in a stored session | `crates/lott-acp/tests/it/mcp_servers.rs` | `http_server_in_a_stored_session` (new) |
| `mcp-servers` > Transports that the agent accepts > Gate table | `crates/lott-acp/tests/it/mcp_servers.rs` | `gate_table` (new) |
| `mcp-servers` > Transports that the agent accepts > Version 1 agent without http | `crates/lott-acp/tests/it/mcp_servers.rs` | `version_1_agent_without_http` (new) |
| `mcp-servers` > Transports that the agent accepts > Version 1 agent with no capability | `crates/lott-acp/tests/it/mcp_servers.rs` | `version_1_agent_with_no_capability` (new) |
| `mcp-servers` > Transports that the agent accepts > Version 2 agent | `crates/lott-acp/tests/it/mcp_servers.rs` | `version_2_agent` (new) |
| `mcp-servers` > Servers in the status view > Sent and skipped | `crates/lott-tui/tests/it/status.rs` | `sent_and_skipped` (new) |
| `mcp-servers` > Servers in the status view > No server | `crates/lott-tui/tests/it/status.rs` | `no_server` (new) |
| `mcp-servers` > Servers in the status view > Secret in a header | `crates/lott-tui/tests/it/status.rs` | `secret_in_a_header` (new) |
| `mcp-servers` > Servers that the agent rejects > Agent rejects the servers | `crates/lott-acp/tests/it/mcp_servers.rs` | `agent_rejects_the_servers` (new) |
| `mcp-servers` > Servers that the agent rejects > Other error | `crates/lott-acp/tests/it/mcp_servers.rs` | `other_error` (new) |
| `mcp-servers` > Second request that fails > Second request fails | `crates/lott-acp/tests/it/mcp_servers.rs` | `second_request_fails` (new) |
| `configuration` > Tables of servers and providers > Reload of a server | `crates/lott-host/tests/it/configuration.rs` | `reload_of_a_server` (new) |
| `configuration` > Tables of servers and providers > Unknown field of a server | `crates/lott-host/tests/it/configuration.rs` | `unknown_field_of_a_server` (new) |
| `diagnostics` > Headings of the status view > Headings in order | `crates/lott-tui/tests/it/status.rs` | `headings_in_order` (new) |
| `acp-v1` > Session setup parameters > New session | `crates/lott-acp/tests/agent/acp_v1.rs` | `new_session` (new) |
| `acp-v1` > Session setup parameters > Additional directory with the capability | `crates/lott-acp/tests/agent/acp_v1.rs` | `additional_directory_with_the_capability` (new) |
| `acp-v1` > Session setup parameters > Additional directory without the capability | `crates/lott-acp/tests/agent/acp_v1.rs` | `additional_directory_without_the_capability` (new) |
| `acp-v1` > Session setup parameters > Resume sends the server list | `crates/lott-acp/tests/agent/acp_v1.rs` | `resume_sends_the_server_list` (new) |
| `acp-v2` > Capabilities of version 2 > Capability table | `crates/lott-acp/tests/agent/acp_v2.rs` | `capability_table` (new) |
| `acp-v2` > Capabilities of version 2 > Agent with sessions and no delete | `crates/lott-acp/tests/agent/acp_v2.rs` | `agent_with_sessions_and_no_delete` (new) |
| `acp-v2` > Capabilities of version 2 > Boolean in place of an object | `crates/lott-acp/tests/agent/acp_v2.rs` | `boolean_in_place_of_an_object` (new) |
| `acp-v2` > Capabilities of version 2 > Agent with archive | `crates/lott-acp/tests/agent/acp_v2.rs` | `agent_with_archive` (new) |
| `acp-v2` > Capabilities of version 2 > Agent with MCP | `crates/lott-acp/tests/agent/acp_v2.rs` | `agent_with_mcp` (new) |

## 2. Providers

Part `providers`.

- [x] 2.1 Read the tables `agents.<name>.providers.<id>` and the header values from the environment.
- [x] 2.2 Send `providers/set` after the `initialize` result and after each restart, with the gates of both versions.
- [x] 2.3 Show the sheet `/providers` with its states, and add the action `providers.view` to the action table and to the groups of the palette.
- [x] 2.4 Add the context `providers` and disable a provider that is not required, with `providers.disable`.
- [x] 2.5 Hide each header value in the logs, the status view and the sheet. Add the capability lines `session/archive` and `providers` to the status view.

Requirements:

- `providers`: Providers in the configuration file, Header values from the environment, Provider settings at the start, Provider settings after a restart, Provider sheet, States of the provider sheet, Provider sheet without the capability, Disable a provider
- `diagnostics`: Secrets of servers and providers, Capability lines of the status view
- `acp-v1`: Method gates
- `commands`: Client commands, Groups of the palette and the help
- `keymap`: Contexts, Default keys of the provider sheet

| Scenario | Test file | Test name |
| --- | --- | --- |
| `providers` > Providers in the configuration file > Provider of a named agent | `crates/lott-host/tests/it/configuration.rs` | `provider_of_a_named_agent` (new) |
| `providers` > Providers in the configuration file > Provider of a different agent | `crates/lott-host/tests/it/configuration.rs` | `provider_of_a_different_agent` (new) |
| `providers` > Providers in the configuration file > Provider with no base URL | `crates/lott-host/tests/it/configuration.rs` | `provider_with_no_base_url` (new) |
| `providers` > Header values from the environment > Value from a variable | `crates/lott-host/tests/it/configuration.rs` | `value_from_a_variable` (new) |
| `providers` > Header values from the environment > Variable not set | `crates/lott-host/tests/it/configuration.rs` | `variable_not_set` (new) |
| `providers` > Header values from the environment > Variable of a server | `crates/lott-host/tests/it/configuration.rs` | `variable_of_a_server` (new) |
| `providers` > Provider settings at the start > Provider set after the handshake | `crates/lott-acp/tests/it/providers.rs` | `provider_set_after_the_handshake` (new) |
| `providers` > Provider settings at the start > Agent without the capability | `crates/lott-acp/tests/it/providers.rs` | `agent_without_the_capability` (new) |
| `providers` > Provider settings after a restart > Restart of the agent | `crates/lott-acp/tests/it/providers.rs` | `restart_of_the_agent` (new) |
| `providers` > Provider settings after a restart > Agent refuses | `crates/lott-acp/tests/it/providers.rs` | `agent_refuses` (new) |
| `providers` > Provider sheet > Sheet with two providers | `crates/lott-tui/tests/it/providers.rs` | `sheet_with_two_providers` (new) |
| `providers` > Provider sheet > Required provider | `crates/lott-tui/tests/it/providers.rs` | `required_provider` (new) |
| `providers` > Provider sheet > Header value in the sheet | `crates/lott-tui/tests/it/providers.rs` | `header_value_in_the_sheet` (new) |
| `providers` > States of the provider sheet > Loading | `crates/lott-tui/tests/it/providers.rs` | `loading` (new) |
| `providers` > States of the provider sheet > Empty list | `crates/lott-tui/tests/it/providers.rs` | `empty_list` (new) |
| `providers` > States of the provider sheet > List fails | `crates/lott-tui/tests/it/providers.rs` | `list_fails` (new) |
| `providers` > Provider sheet without the capability > Agent without providers | `crates/lott-core/tests/it/providers.rs` | `agent_without_providers` (new) |
| `providers` > Disable a provider > Disable a provider | `crates/lott-acp/tests/it/providers.rs` | `disable_a_provider` (new) |
| `providers` > Disable a provider > Required provider | `crates/lott-acp/tests/it/providers.rs` | `required_provider` (new) |
| `providers` > Disable a provider > Disable lasts until the restart | `crates/lott-acp/tests/it/providers.rs` | `disable_lasts_until_the_restart` (new) |
| `diagnostics` > Secrets of servers and providers > Header of a provider in the log | `crates/lott-acp/tests/agent/diagnostics.rs` | `header_of_a_provider_in_the_log` (new) |
| `diagnostics` > Secrets of servers and providers > Servers in the log | `crates/lott-acp/tests/agent/diagnostics.rs` | `servers_in_the_log` (new) |
| `diagnostics` > Secrets of servers and providers > Status view | `crates/lott-acp/tests/agent/diagnostics.rs` | `status_view` (new) |
| `diagnostics` > Capability lines of the status view > Capability line table | `crates/lott-tui/tests/it/status.rs` | `capability_line_table` (new) |
| `diagnostics` > Capability lines of the status view > Agent with the base of the protocol | `crates/lott-tui/tests/it/status.rs` | `agent_with_the_base_of_the_protocol` (new) |
| `diagnostics` > Capability lines of the status view > Agent that can load sessions | `crates/lott-tui/tests/it/status.rs` | `agent_that_can_load_sessions` (new) |
| `acp-v1` > Method gates > Method table | `crates/lott-acp/tests/agent/acp_v1.rs` | `method_table` (new) |
| `acp-v1` > Method gates > Agent without session load | `crates/lott-acp/tests/agent/acp_v1.rs` | `agent_without_session_load` (new) |
| `acp-v1` > Method gates > Agent with session fork | `crates/lott-acp/tests/agent/acp_v1.rs` | `agent_with_session_fork` (new) |
| `acp-v1` > Method gates > Agent with archive | `crates/lott-acp/tests/agent/acp_v1.rs` | `agent_with_archive` (new) |
| `acp-v1` > Method gates > Agent with providers | `crates/lott-acp/tests/agent/acp_v1.rs` | `agent_with_providers` (new) |
| `commands` > Client commands > Client command table | `crates/lott-core/tests/it/commands.rs` | `client_command_table` (new) |
| `commands` > Client commands > Slash name runs the action | `crates/lott-core/tests/it/commands.rs` | `slash_name_runs_the_action` (new) |
| `commands` > Client commands > Argument of a client command | `crates/lott-core/tests/it/commands.rs` | `argument_of_a_client_command` (new) |
| `commands` > Groups of the palette and the help > Group table | `crates/lott-core/tests/it/commands.rs` | `group_table` (new) |
| `keymap` > Contexts > Context table | `crates/lott-core/tests/it/keymap.rs` | `context_table` (new) |
| `keymap` > Contexts > Global key in an overlay | `crates/lott-core/tests/it/keymap.rs` | `global_key_in_an_overlay` (new) |
| `keymap` > Contexts > Context key hides a global key | `crates/lott-core/tests/it/keymap.rs` | `context_key_hides_a_global_key` (new) |
| `keymap` > Contexts > Viewer over a dialog | `crates/lott-core/tests/it/keymap.rs` | `viewer_over_a_dialog` (new) |
| `keymap` > Contexts > Dialog that opens under an overlay | `crates/lott-core/tests/it/keymap.rs` | `dialog_that_opens_under_an_overlay` (new) |
| `keymap` > Default keys of the provider sheet > Provider key table | `crates/lott-core/tests/it/keymap.rs` | `provider_key_table` (new) |
| `keymap` > Default keys of the provider sheet > Letter x elsewhere | `crates/lott-core/tests/it/keymap.rs` | `letter_x_elsewhere` (new) |

## 3. Archive

Part `archive`.

- [x] 3.1 Archive the selected row with `session.archive`, with the confirmation of a live row.
- [x] 3.2 Add the scope `Archived` to the cycle of `sessions.scope`, with the filter `archived`, and put a session back with the same key.
- [x] 3.3 Open an archived row by `session/unarchive` and then the open request.
- [x] 3.4 Hide the actions, the scope and the filter when the agent has no archive capability.

Requirements:

- `sessions`: Stored sessions from the agent, Header of the session list, Confirmation dialog, Cycle of the scopes, Archive a session, Archive of a live session, Archived scope, Put a session back, Open an archived session, Archive without the capability
- `keymap`: Default keys of the session list

| Scenario | Test file | Test name |
| --- | --- | --- |
| `sessions` > Stored sessions from the agent > List of this directory | `crates/lott-acp/tests/it/sessions.rs` | `list_of_this_directory` (new) |
| `sessions` > Stored sessions from the agent > Change to all directories | `crates/lott-acp/tests/it/sessions.rs` | `change_to_all_directories` (new) |
| `sessions` > Stored sessions from the agent > Change back | `crates/lott-acp/tests/it/sessions.rs` | `change_back` (new) |
| `sessions` > Header of the session list > Header with an agent list | `crates/lott-tui/tests/it/sessions.rs` | `header_with_an_agent_list` (new) |
| `sessions` > Header of the session list > Enter on the loading row | `crates/lott-tui/tests/it/sessions.rs` | `enter_on_the_loading_row` (new) |
| `sessions` > Header of the session list > Header with the local index | `crates/lott-tui/tests/it/sessions.rs` | `header_with_the_local_index` (new) |
| `sessions` > Confirmation dialog > Yes with a letter | `crates/lott-tui/tests/it/dialogs.rs` | `yes_with_a_letter` (new) |
| `sessions` > Confirmation dialog > Enter | `crates/lott-tui/tests/it/dialogs.rs` | `enter` (new) |
| `sessions` > Confirmation dialog > Escape | `crates/lott-tui/tests/it/dialogs.rs` | `escape` (new) |
| `sessions` > Confirmation dialog > Title table | `crates/lott-tui/tests/it/dialogs.rs` | `title_table` (new) |
| `sessions` > Cycle of the scopes > Full cycle | `crates/lott-acp/tests/it/sessions.rs` | `full_cycle` (new) |
| `sessions` > Archive a session > Archive a stored row | `crates/lott-acp/tests/it/sessions.rs` | `archive_a_stored_row` (new) |
| `sessions` > Archive a session > Archive fails | `crates/lott-acp/tests/it/sessions.rs` | `archive_fails` (new) |
| `sessions` > Archive of a live session > Archive a live row | `crates/lott-acp/tests/it/sessions.rs` | `archive_a_live_row` (new) |
| `sessions` > Archive of a live session > Live row confirmed | `crates/lott-acp/tests/it/sessions.rs` | `live_row_confirmed` (new) |
| `sessions` > Archive of a live session > User answers no | `crates/lott-acp/tests/it/sessions.rs` | `user_answers_no` (new) |
| `sessions` > Archived scope > Open the scope | `crates/lott-acp/tests/it/sessions.rs` | `open_the_scope` (new) |
| `sessions` > Archived scope > Live session in the scope | `crates/lott-acp/tests/it/sessions.rs` | `live_session_in_the_scope` (new) |
| `sessions` > Archived scope > Other scopes | `crates/lott-acp/tests/it/sessions.rs` | `other_scopes` (new) |
| `sessions` > Archived scope > Cycle back | `crates/lott-acp/tests/it/sessions.rs` | `cycle_back` (new) |
| `sessions` > Put a session back > Put a session back | `crates/lott-acp/tests/it/sessions.rs` | `put_a_session_back` (new) |
| `sessions` > Open an archived session > Enter on an archived row | `crates/lott-acp/tests/it/sessions.rs` | `enter_on_an_archived_row` (new) |
| `sessions` > Open an archived session > Put back fails | `crates/lott-acp/tests/it/sessions.rs` | `put_back_fails` (new) |
| `sessions` > Archive without the capability > Tab without the capability | `crates/lott-acp/tests/it/sessions.rs` | `tab_without_the_capability` (new) |
| `sessions` > Archive without the capability > Archive key without the capability | `crates/lott-acp/tests/it/sessions.rs` | `archive_key_without_the_capability` (new) |
| `keymap` > Default keys of the session list > Session list key table | `crates/lott-core/tests/it/keymap.rs` | `session_list_key_table` (new) |

## 4. Cursors

Part `cursors`.

- [x] 4.1 Advertise `session.cursors` in version 1, store each cursor of a `cursor_update` with the patch rules, and stop the log from marking `cursor_update` as unknown.
- [x] 4.2 Add the fork icon to the icon table of the code and show the fork fact in the viewer. Place each anchor by the anchor table.
- [x] 4.3 Fork at the cursor of the item with `view.fork_here`, and build the timeline of that fork.
- [x] 4.4 Show no fact and no action for an item with no usable cursor.

Requirements:

- `session-cursors`: Stored cursors, Patch of cursor capabilities, Fork fact, Fork at a cursor, Availability of the fork at a cursor, Timeline of a fork at a cursor, Items with no usable cursor
- `icons`: Fork icon
- `acp-v1`: Initialize parameters, Session updates, Unknown and malformed updates
- `diagnostics`: Marks for ignored messages
- `acp-v2`: Updates without a capability
- `keymap`: Default keys of the viewer fork

| Scenario | Test file | Test name |
| --- | --- | --- |
| `session-cursors` > Stored cursors > Cursor with a fork capability | `crates/lott-core/tests/it/session_cursors.rs` | `a_cursor_with_a_fork_capability_is_stored_and_forkable` |
| `session-cursors` > Stored cursors > Anchor does not change | `crates/lott-core/tests/it/session_cursors.rs` | `a_later_update_does_not_change_the_anchor` |
| `session-cursors` > Stored cursors > First update with no anchor | `crates/lott-core/tests/it/session_cursors.rs` | `a_first_update_with_no_anchor_makes_no_cursor` |
| `session-cursors` > Patch of cursor capabilities > Update with no capabilities key | `crates/lott-core/tests/it/session_cursors.rs` | `an_update_with_no_capabilities_key_keeps_the_cursor_forkable` |
| `session-cursors` > Patch of cursor capabilities > Capabilities cleared | `crates/lott-core/tests/it/session_cursors.rs` | `capabilities_of_null_make_the_cursor_not_forkable` |
| `session-cursors` > Patch of cursor capabilities > Capabilities replaced | `crates/lott-core/tests/it/session_cursors.rs` | `an_object_without_fork_replaces_the_capabilities` |
| `session-cursors` > Fork fact > Anchor table | `crates/lott-tui/tests/it/viewer.rs` | `anchor_table` |
| `session-cursors` > Fork fact > Fact after a message | `crates/lott-tui/tests/it/viewer.rs` | `fact_after_a_message` |
| `session-cursors` > Fork fact > Fact before a tool call | `crates/lott-tui/tests/it/viewer.rs` | `fact_before_a_tool_call` |
| `session-cursors` > Fork fact > Fact in each icon form | `crates/lott-tui/tests/it/viewer.rs` | `fact_in_each_icon_form` |
| `session-cursors` > Fork fact > Both positions | `crates/lott-tui/tests/it/viewer.rs` | `both_positions` |
| `session-cursors` > Fork fact > Main view | `crates/lott-tui/tests/it/viewer.rs` | `main_view` |
| `session-cursors` > Fork at a cursor > Fork at an item | `crates/lott-acp/tests/it/session_cursors.rs` | `fork_at_an_item` |
| `session-cursors` > Fork at a cursor > Fork request fails | `crates/lott-acp/tests/it/session_cursors.rs` | `a_failed_fork_writes_an_error_note_in_the_source` |
| `session-cursors` > Availability of the fork at a cursor > Item with no cursor | `crates/lott-acp/tests/it/session_cursors.rs` | `item_with_no_cursor` |
| `session-cursors` > Availability of the fork at a cursor > Cursor that lost the capability | `crates/lott-acp/tests/it/session_cursors.rs` | `cursor_that_lost_the_capability` |
| `session-cursors` > Availability of the fork at a cursor > Agent cannot fork | `crates/lott-acp/tests/it/session_cursors.rs` | `agent_cannot_fork` |
| `session-cursors` > Timeline of a fork at a cursor > Fork after a message | `crates/lott-core/tests/it/session_cursors.rs` | `a_fork_after_a_message_has_the_items_up_to_it_and_the_note` |
| `session-cursors` > Timeline of a fork at a cursor > Fork before a message | `crates/lott-core/tests/it/session_cursors.rs` | `a_fork_before_a_message_has_the_items_before_it_and_the_note` |
| `session-cursors` > Items with no usable cursor > Unknown anchor type | `crates/lott-tui/tests/it/viewer.rs` | `unknown_anchor_type` |
| `session-cursors` > Items with no usable cursor > Unknown position | `crates/lott-tui/tests/it/viewer.rs` | `unknown_position` |
| `session-cursors` > Items with no usable cursor > Message not in the timeline | `crates/lott-tui/tests/it/viewer.rs` | `message_not_in_the_timeline` |
| `icons` > Fork icon > Fork icon table | `crates/lott-core/tests/it/icons.rs` | `the_fork_icon_has_the_character_of_its_row_in_each_form` |
| `icons` > Fork icon > Width of the fork icon | `crates/lott-core/tests/it/icons.rs` | `the_fork_icon_takes_one_column_in_each_form` |
| `acp-v1` > Initialize parameters > Parameters of the request | `crates/lott-acp/tests/agent/acp_v1.rs` | `initialize_has_the_client_capabilities_of_the_spec` |
| `acp-v1` > Initialize parameters > No session cursors | `crates/lott-acp/tests/agent/acp_v1.rs` | `initialize_has_session_cursors` |
| `acp-v1` > Session updates > Session update table | `crates/lott-acp/tests/agent/acp_v1.rs` | `each_session_update_has_its_model_effect` |
| `acp-v1` > Session updates > Update after the turn | `crates/lott-acp/tests/agent/acp_v1.rs` | `an_update_applies_after_the_turn` |
| `acp-v1` > Session updates > Cursor update | `crates/lott-acp/tests/agent/acp_v1.rs` | `a_cursor_update_makes_the_cursor` |
| `acp-v1` > Unknown and malformed updates > Unknown update | `crates/lott-acp/tests/agent/acp_v1.rs` | `an_unknown_update_changes_nothing` |
| `acp-v1` > Unknown and malformed updates > Tool call without an ID | `crates/lott-acp/tests/agent/acp_v1.rs` | `tool_call_without_an_id` |
| `diagnostics` > Marks for ignored messages > Reason table | `crates/lott-acp/tests/agent/diagnostics.rs` | `reason_table` |
| `diagnostics` > Marks for ignored messages > Unknown update | `crates/lott-acp/tests/agent/diagnostics.rs` | `unknown_update` |
| `diagnostics` > Marks for ignored messages > Message that lott applies | `crates/lott-acp/tests/agent/diagnostics.rs` | `message_that_lott_applies` |
| `acp-v2` > Updates without a capability > Notice on a version 2 connection | `crates/lott-acp/tests/agent/acp_v2.rs` | `notice_on_a_version_2_connection` |
| `acp-v2` > Updates without a capability > Compaction update without a status | `crates/lott-acp/tests/agent/acp_v2.rs` | `compaction_update_without_a_status` |
| `acp-v2` > Updates without a capability > Compaction status of null | `crates/lott-acp/tests/agent/acp_v2.rs` | `compaction_status_of_null` |
| `acp-v2` > Updates without a capability > Cursor update on a version 2 connection | `crates/lott-acp/tests/agent/acp_v2.rs` | `a_cursor_update_makes_the_cursor_with_no_capability` |
| `keymap` > Default keys of the viewer fork > Key of the fork | `crates/lott-core/tests/it/session_cursors.rs` | `the_key_f_runs_the_fork_at_the_cursor_of_the_item` |
| `keymap` > Default keys of the viewer fork > Letter f in the viewer search | `crates/lott-core/tests/it/session_cursors.rs` | `the_letter_f_in_the_viewer_search_is_text` |

