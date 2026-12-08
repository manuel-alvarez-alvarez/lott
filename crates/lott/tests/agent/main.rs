//! The tests of `lott` that need their own `main`, in one binary.
//! The binary is also the fake agent. `docs/guardrails.md` tells why
//! the tests share one binary.

use std::process::ExitCode;

use libtest_mimic::{Arguments, Trial};

/// A trial named `<module>::<name>`, so that a filter selects one module.
macro_rules! test_trial {
    ($name:expr, $run:expr $(,)?) => {
        libtest_mimic::Trial::test(crate::common::trial_name(module_path!(), $name), $run)
    };
}

// The two test binaries of the crate share the module. Each uses a part of it.
#[macro_use]
#[allow(dead_code, unused_macros)]
#[path = "../common/mod.rs"]
mod common;

mod acp_v2;
mod agent_catalog;
mod agent_connection;
mod authentication;
mod command_line;
mod composer;
mod crash;
mod diagnostics;
mod elicitation;
mod permissions;
mod prompt_attachments;
mod prompt_turn;
mod screen_reader;
mod session_config;
mod sessions;
mod shell_commands;
mod subagents;
mod terminal_features;
mod terminal_integration;
mod tool_calls;
mod transcript;

fn main() -> ExitCode {
    crash::helper();
    if let Some(code) = terminal_integration::helper() {
        return code;
    }
    if std::env::var_os(lott_fake_agent::SCRIPT_VARIABLE).is_some() {
        return lott_fake_agent::run_from_env();
    }
    let trials: Vec<Trial> = [
        acp_v2::trials(),
        agent_catalog::trials(),
        agent_connection::trials(),
        authentication::trials(),
        command_line::trials(),
        composer::trials(),
        crash::trials(),
        diagnostics::trials(),
        elicitation::trials(),
        permissions::trials(),
        prompt_attachments::trials(),
        prompt_turn::trials(),
        screen_reader::trials(),
        session_config::trials(),
        sessions::trials(),
        shell_commands::trials(),
        subagents::trials(),
        terminal_features::trials(),
        terminal_integration::trials(),
        tool_calls::trials(),
        transcript::trials(),
    ]
    .into_iter()
    .flatten()
    .collect();
    libtest_mimic::run(&Arguments::from_args(), trials).exit_code()
}
