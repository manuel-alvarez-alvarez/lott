//! One machine for the tests of each protocol version.
//!
//! A test of a capability writes the lines of the agent in the ACP v1 form.
//! With [`Version::V2`], the [`Machine`] runs the v2 machine of `lott-acp`
//! through the [`Bridge`] of the fake agent. The bridge gives the v2 form of
//! each line of the agent, and the v1 view of each line of `lott`. Thus one
//! test runs a scenario in both versions.
//!
//! [`in_both_versions!`] makes one test for each version from a function
//! that takes the [`Version`].

// Each test file uses a different part of this module.
#![allow(dead_code)]

use lott_acp::{v1, v2};
use lott_core::diagnostics::WireItem;
use lott_core::{AgentEvent, ModelCommand};
use lott_fake_agent::Bridge;

/// The version of ACP that a test run speaks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Version {
    V1,
    V2,
}

/// The outputs of the machine, as the v1 machine gives them.
#[derive(Debug)]
pub enum Output {
    /// A line to write to the agent, in the v1 view.
    Line(String),
    Event(AgentEvent),
    Ignored(String),
    HandshakeFailed(String),
}

/// The machine of one version. The v2 machine has a bridge.
pub enum Machine {
    V1(v1::Machine),
    V2(Box<v2::Machine>, Bridge),
}

impl Machine {
    pub fn new(version: Version, program: &str) -> Self {
        match version {
            Version::V1 => Machine::V1(v1::Machine::new(program)),
            Version::V2 => Machine::V2(Box::new(v2::Machine::new(program)), Bridge::new()),
        }
    }

    pub fn version(&self) -> Version {
        match self {
            Machine::V1(_) => Version::V1,
            Machine::V2(..) => Version::V2,
        }
    }

    pub fn start(&mut self) -> Vec<Output> {
        match self {
            Machine::V1(machine) => machine.start().into_iter().map(from_v1).collect(),
            Machine::V2(machine, _) => {
                let outputs = machine.start();
                self.translate(outputs)
            }
        }
    }

    /// Take one line of the agent in the v1 form.
    pub fn receive(&mut self, line: &str) -> Vec<Output> {
        match self {
            Machine::V1(machine) => machine.receive(line).into_iter().map(from_v1).collect(),
            Machine::V2(machine, bridge) => {
                let mut outputs = Vec::new();
                for line in bridge.from_agent(line) {
                    outputs.extend(machine.receive(&line));
                }
                self.translate(outputs)
            }
        }
    }

    pub fn command(&mut self, command: ModelCommand) -> Vec<Output> {
        match self {
            Machine::V1(machine) => machine.command(command).into_iter().map(from_v1).collect(),
            Machine::V2(machine, _) => {
                let outputs = machine.command(command);
                self.translate(outputs)
            }
        }
    }

    pub fn take_wire(&mut self) -> Vec<WireItem> {
        match self {
            Machine::V1(machine) => machine.take_wire(),
            Machine::V2(machine, _) => machine.take_wire(),
        }
    }

    /// The outputs of the v2 machine in the v1 view. The lines that the
    /// bridge answers at once go back into the machine.
    fn translate(&mut self, outputs: Vec<v2::Output>) -> Vec<Output> {
        let Machine::V2(machine, bridge) = self else {
            unreachable!("only the v2 machine has v2 outputs");
        };
        let mut done = Vec::new();
        let mut work: std::collections::VecDeque<v2::Output> = outputs.into();
        while let Some(output) = work.pop_front() {
            match output {
                v2::Output::Line(line) => {
                    let (view, replies) = bridge.from_client(&line);
                    done.push(Output::Line(view));
                    for reply in replies {
                        work.extend(machine.receive(&reply));
                    }
                }
                v2::Output::Event(event) => done.push(Output::Event(event)),
                v2::Output::Ignored(line) => done.push(Output::Ignored(line)),
                v2::Output::HandshakeFailed(cause) => done.push(Output::HandshakeFailed(cause)),
                v2::Output::Downgrade => panic!("the v2 machine fell back to v1"),
            }
        }
        done
    }
}

fn from_v1(output: v1::Output) -> Output {
    match output {
        v1::Output::Line(line) => Output::Line(line),
        v1::Output::Event(event) => Output::Event(event),
        v1::Output::Ignored(line) => Output::Ignored(line),
        v1::Output::HandshakeFailed(cause) => Output::HandshakeFailed(cause),
    }
}

/// Make the modules `v1` and `v2`, with one test for each function and
/// version. Each function takes the [`Version`] of its run. A test file
/// declares `#[macro_use] mod common;` to use it.
macro_rules! in_both_versions {
    ($($name:ident),* $(,)?) => {
        mod v1 {
            $(#[test]
            fn $name() {
                super::$name(crate::common::Version::V1);
            })*
        }
        mod v2 {
            $(#[test]
            fn $name() {
                super::$name(crate::common::Version::V2);
            })*
        }
    };
}

/// The name `<module>::<name>` of a trial of the module `module`, as
/// `module_path!` gives it. A filter on the module selects its tests.
pub fn trial_name(module: &str, name: impl std::fmt::Display) -> String {
    let module = module.rsplit("::").next().unwrap_or(module);
    format!("{module}::{name}")
}
