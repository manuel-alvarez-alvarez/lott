//! The tests of `lott-host` that use the standard harness, in one binary.
//! `docs/guardrails.md` tells why the tests share one binary.

#[macro_use]
#[path = "../common/mod.rs"]
mod common;

mod agent_catalog;
mod composer;
mod configuration;
mod diagnostics;
mod install;
mod prompt_attachments;
mod registry;
mod sessions;
mod shell_commands;
mod themes;
mod transcript;
