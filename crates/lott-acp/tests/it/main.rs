//! The tests of `lott-acp` that use the standard harness, in one binary.
//! `docs/guardrails.md` tells why the tests share one binary.

// The two test binaries of the crate share the module. Each uses a part of it.
#[macro_use]
#[allow(unused_macros)]
#[path = "../common/mod.rs"]
mod common;

mod app_shell;
mod authentication;
mod composer;
mod mcp_servers;
mod permissions;
mod plans;
mod prompt_attachments;
mod prompt_turn;
mod providers;
mod session_config;
mod session_cursors;
mod session_start;
mod sessions;
mod tool_calls;
mod transcript;
mod vim_mode;
