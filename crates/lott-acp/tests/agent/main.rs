//! The tests of `lott-acp` that need their own `main`, in one binary.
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
#[allow(unused_macros)]
#[path = "../common/mod.rs"]
mod common;

/// The first argument that makes the test binary the fake agent.
pub const FAKE_AGENT: &str = "--fake-agent";

mod acp_v1;
mod acp_v2;
mod diagnostics;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).map(String::as_str) == Some(FAKE_AGENT) {
        // A test gives a script file, or the script in the environment.
        let Some(path) = args.get(2) else {
            return lott_fake_agent::run_from_env();
        };
        let text = std::fs::read_to_string(path).expect("the script file is readable");
        let script: lott_fake_agent::Script =
            serde_json::from_str(&text).expect("the script is valid");
        return lott_fake_agent::run(&script);
    }
    let trials: Vec<Trial> = [acp_v1::trials(), acp_v2::trials(), diagnostics::trials()]
        .into_iter()
        .flatten()
        .collect();
    libtest_mimic::run(&Arguments::from_args(), trials).exit_code()
}
