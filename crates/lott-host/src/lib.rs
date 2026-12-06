//! Host layer of lott. It holds the work on the operating system that is not
//! the terminal and not the agent protocol.
//!
//! It depends on `lott-core` only.

mod config;
mod environment;
mod files;
mod parse;

pub use config::{Config, ConfigError, ConfigFile, FAULT_STATUS, Loaded};
pub use environment::Environment;
pub use files::{Dirs, LottFile, Place};
