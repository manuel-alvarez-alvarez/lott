//! The fake agent. `LOTT_FAKE_AGENT_SCRIPT` names the file of its script.

fn main() -> std::process::ExitCode {
    lott_fake_agent::run_from_env()
}
