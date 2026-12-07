//! The host rules of `agent-catalog`: named agent configuration faults and
//! agent identity path resolution, tested with temporary directories.

use std::collections::BTreeMap;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use lott_core::AgentCommand;
use lott_core::catalog::SelectedAgent;
use lott_core::settings::Overrides;
use lott_host::{Config, Environment, program_identity};
use tempfile::TempDir;

fn load_config(toml: &str) -> lott_host::Loaded {
    let dir = TempDir::new().expect("a temporary directory");
    let config = dir.path().join(".config/lott/config.toml");
    fs::create_dir_all(config.parent().unwrap()).unwrap();
    fs::write(&config, toml).unwrap();
    let env: Environment = [("HOME", dir.path().as_os_str())].into_iter().collect();
    Config::load(None, Overrides::default(), &env).expect("config loads")
}

fn make_executable(path: &Path) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, "#!/bin/sh\n").unwrap();
    let mut perms = fs::metadata(path).unwrap().permissions();
    perms.set_mode(0o755);
    fs::set_permissions(path, perms).unwrap();
}

// Scenario: agent-catalog > Faults of a named agent > Entry without a command
#[test]
fn entry_without_a_command_is_ignored_with_a_note_and_other_entries_apply() {
    let loaded = load_config(
        r#"
[agents.broken]
args = ["x"]

[agents.fake]
command = "fake-agent"
"#,
    );

    let notes: Vec<&str> = loaded.notes.iter().map(|n| n.text.as_str()).collect();
    assert_eq!(notes, ["agents.broken: no command"]);
    let agents = &loaded.config.settings().agents;
    assert!(!agents.contains_key("broken"));
    assert_eq!(agents["fake"].command.as_deref(), Some("fake-agent"));
}

// Scenario: agent-catalog > Faults of a named agent > Name that is not valid
#[test]
fn agent_with_invalid_name_is_ignored_with_a_note() {
    let loaded = load_config(
        r#"
[agents.My_Agent]
command = "fake-agent"
"#,
    );

    let notes: Vec<&str> = loaded.notes.iter().map(|n| n.text.as_str()).collect();
    assert_eq!(notes, ["agents.My_Agent: name is not valid"]);
    assert!(!loaded.config.settings().agents.contains_key("My_Agent"));
}

// Scenario: agent-catalog > Agent identity > Agent identity table
#[test]
fn agent_identity_matches_each_row_of_the_table() {
    let dir = TempDir::new().expect("a temporary directory");
    let opt_bin = dir.path().join("opt/bin");
    let usr_bin = dir.path().join("usr/bin");
    let work_app = dir.path().join("work/app");
    make_executable(&opt_bin.join("fake-agent"));
    make_executable(&usr_bin.join("npx"));
    make_executable(&work_app.join("bin/agent"));

    let path_var = std::env::join_paths([&opt_bin, &usr_bin]).unwrap();
    let env: Environment = [("PATH", path_var.as_os_str())].into_iter().collect();

    // 1. Named agent `fake`
    assert_eq!(
        SelectedAgent::Named {
            name: "fake".into()
        }
        .identity(),
        "fake"
    );

    // 2. Registry agent `amp-acp`
    assert_eq!(
        SelectedAgent::Registry {
            id: "amp-acp".into()
        }
        .identity(),
        "registry:amp-acp"
    );

    // 3. `lott -- fake-agent`, with `fake-agent` in `/opt/bin`
    let cmd_fake = AgentCommand {
        program: "fake-agent".into(),
        args: Vec::new(),
        env: BTreeMap::new(),
        protocol: Default::default(),
    };
    assert_eq!(
        program_identity(&cmd_fake, &work_app, &env),
        opt_bin.join("fake-agent").to_string_lossy()
    );

    // 4. `lott -- ./bin/agent`, started in `/work/app`
    let cmd_rel = AgentCommand {
        program: "./bin/agent".into(),
        args: Vec::new(),
        env: BTreeMap::new(),
        protocol: Default::default(),
    };
    assert_eq!(
        program_identity(&cmd_rel, &work_app, &env),
        work_app.join("bin/agent").to_string_lossy()
    );

    // 5. `lott -- npx --yes pkg-a`, with `npx` in `/usr/bin`
    let cmd_npx = AgentCommand {
        program: "npx".into(),
        args: vec!["--yes".into(), "pkg-a".into()],
        env: BTreeMap::new(),
        protocol: Default::default(),
    };
    assert_eq!(
        program_identity(&cmd_npx, &work_app, &env),
        format!("{} --yes pkg-a", usr_bin.join("npx").to_string_lossy())
    );

    // Fallback when program is not found: program text of the command line.
    let cmd_missing = AgentCommand {
        program: "no-such-program".into(),
        args: vec!["--flag".into()],
        env: BTreeMap::new(),
        protocol: Default::default(),
    };
    assert_eq!(
        program_identity(&cmd_missing, &work_app, &env),
        "no-such-program --flag"
    );
    let cmd_missing_rel = AgentCommand {
        program: "./bin/missing".into(),
        args: Vec::new(),
        env: BTreeMap::new(),
        protocol: Default::default(),
    };
    assert_eq!(
        program_identity(&cmd_missing_rel, &work_app, &env),
        "./bin/missing"
    );
}
