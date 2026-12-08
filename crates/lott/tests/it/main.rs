//! The tests of `lott` that use the standard harness, in one binary.
//! `docs/guardrails.md` tells why the tests share one binary.

// The two test binaries of the crate share the module. Each uses a part of it.
#[macro_use]
#[allow(dead_code, unused_macros)]
#[path = "../common/mod.rs"]
mod common;

mod app_shell;
mod configuration;
