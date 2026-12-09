//! The tests of `lott-tui` that use the standard harness, in one binary.
//! `docs/guardrails.md` tells why the tests share one binary.

#[path = "support/rgb_theme.rs"]
mod rgb_theme;

mod accessibility;
mod agent_catalog;
mod agent_connection;
mod app_shell;
mod authentication;
mod commands;
mod composer;
mod diagnostics;
mod dialogs;
mod diff_review;
mod elicitation;
mod gallery;
mod keymap;
mod keys;
mod main_screen;
mod overlays;
mod permissions;
mod plans;
mod primitives;
mod prompt_attachments;
mod prompt_turn;
mod providers;
mod registry_start;
mod screen;
mod screen_reader;
mod session_config;
mod sessions;
mod shell_commands;
mod status;
mod status_line;
mod subagents;
mod terminal_integration;
mod themes;
mod transcript;
mod viewer;
mod vim_mode;
