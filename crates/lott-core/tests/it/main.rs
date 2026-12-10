//! The tests of `lott-core` that use the standard harness, in one binary.
//! `docs/guardrails.md` tells why the tests share one binary.

mod accessibility;
mod agent_catalog;
mod agent_connection;
mod app_shell;
mod authentication;
mod commands;
mod composer;
mod content_safety;
mod diagnostics;
mod diff_review;
mod elicitation;
mod icons;
mod keymap;
mod keymap_effects;
mod keymap_views;
mod mcp_servers;
mod model;
mod permissions;
mod plans;
mod prompt_attachments;
mod prompt_turn;
mod providers;
mod registry_start;
mod session_config;
mod session_cursors;
mod sessions;
mod shell_commands;
mod state;
mod subagents;
mod themes;
mod tool_calls;
mod transcript;
mod transcript_export;
mod vim_mode;
mod wheel;
