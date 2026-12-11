//! The registry index: a tolerant parse, the choice of a distribution and the
//! start command of each entry.

use std::collections::{BTreeMap, HashSet};
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

use lott_core::AgentCommand;
use lott_core::catalog::{
    Distribution, InstallRequest, RegistryAvailability, RegistryEntry, StartPlan,
};
use serde_json::{Map, Value};

use crate::{Dirs, Environment, LottFile, resolve_program};

/// The system that runs `lott`: its platform key and its package runners.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Platform {
    /// The key of the platform key table, or `None` for another system.
    pub key: Option<String>,
    pub npx: bool,
    pub uvx: bool,
}

/// The files whose presence marks a musl system.
pub const MUSL_LOADERS: [&str; 2] = ["/lib/ld-musl-x86_64.so.1", "/lib/ld-musl-aarch64.so.1"];

impl Platform {
    /// This system.
    pub fn detect(environment: &Environment) -> Self {
        let musl = MUSL_LOADERS.iter().any(|path| Path::new(path).exists());
        Self::detect_with(
            environment,
            std::env::consts::OS,
            std::env::consts::ARCH,
            musl,
        )
    }

    /// A system with the given operating system and architecture names, as
    /// `std::env::consts` spells them.
    pub fn detect_with(environment: &Environment, os: &str, arch: &str, musl: bool) -> Self {
        let cwd = std::env::current_dir().unwrap_or_default();
        let found = |program: &str| resolve_program(program.as_ref(), &cwd, environment).is_some();
        Platform {
            key: platform_key(os, arch, musl),
            npx: found("npx"),
            uvx: found("uvx"),
        }
    }
}

/// The platform key of the platform key table.
pub fn platform_key(os: &str, arch: &str, musl: bool) -> Option<String> {
    let arch = match arch {
        "aarch64" => "aarch64",
        "x86_64" => "x86_64",
        _ => return None,
    };
    match os {
        "macos" => Some(format!("darwin-{arch}")),
        "linux" if musl => Some(format!("linux-{arch}-musl")),
        "linux" => Some(format!("linux-{arch}")),
        _ => None,
    }
}

/// Whether `id` matches `^[a-z][a-z0-9-]*$`.
pub fn is_valid_id(id: &str) -> bool {
    lott_core::catalog::is_valid_agent_name(id)
}

/// Whether `version` matches `^[0-9]+\.[0-9]+\.[0-9]+$`.
pub fn is_valid_version(version: &str) -> bool {
    parse_version(version).is_some()
}

fn parse_version(version: &str) -> Option<(u64, u64, u64)> {
    let mut parts = version.split('.');
    let mut next = || {
        let part = parts.next()?;
        (!part.is_empty() && part.bytes().all(|b| b.is_ascii_digit()))
            .then(|| part.parse().ok())
            .flatten()
    };
    let version = (next()?, next()?, next()?);
    parts.next().is_none().then_some(version)
}

/// The path of a `cmd` in a version directory, or `None` when the `cmd` is
/// not safe. `\` becomes `/`, and one `./` at the start goes.
pub fn normalize_cmd(cmd: &str) -> Option<String> {
    let cmd = cmd.replace('\\', "/");
    let cmd = cmd.strip_prefix("./").unwrap_or(&cmd);
    if cmd.is_empty() || cmd.starts_with('/') || cmd.split('/').any(|part| part == "..") {
        return None;
    }
    Some(cmd.to_owned())
}

/// The directory of the installed versions of `id`.
pub(crate) fn agent_dir(dirs: &Dirs, id: &str) -> PathBuf {
    dirs.path(LottFile::Agents).join(id)
}

/// The installed version of `id`: the version of the index when installed,
/// else the newest other one.
fn installed_version(dirs: &Dirs, id: &str, wanted: &str) -> Option<String> {
    let mut found: Vec<((u64, u64, u64), String)> = fs::read_dir(agent_dir(dirs, id))
        .ok()?
        .filter_map(Result::ok)
        .filter(|entry| entry.path().is_dir())
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            Some((parse_version(&name)?, name))
        })
        .collect();
    if found.iter().any(|(_, name)| name == wanted) {
        return Some(wanted.to_owned());
    }
    found.sort();
    found.pop().map(|(_, name)| name)
}

struct Package {
    package: String,
    args: Vec<String>,
    env: BTreeMap<String, String>,
}

struct Target {
    archive: String,
    cmd: String,
    sha256: Option<String>,
    args: Vec<String>,
    env: BTreeMap<String, String>,
}

fn strings(value: Option<&Value>) -> Vec<String> {
    value
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|item| item.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default()
}

fn env_of(value: Option<&Value>) -> BTreeMap<String, String> {
    value
        .and_then(Value::as_object)
        .map(|map| {
            map.iter()
                .filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_owned())))
                .collect()
        })
        .unwrap_or_default()
}

fn package_of(value: Option<&Value>) -> Option<Package> {
    let map = value?.as_object()?;
    Some(Package {
        package: map.get("package")?.as_str()?.to_owned(),
        args: strings(map.get("args")),
        env: env_of(map.get("env")),
    })
}

fn targets_of(value: Option<&Value>) -> BTreeMap<String, Target> {
    let Some(map) = value.and_then(Value::as_object) else {
        return BTreeMap::new();
    };
    map.iter()
        .filter_map(|(key, target)| {
            let target = target.as_object()?;
            Some((
                key.clone(),
                Target {
                    archive: target.get("archive")?.as_str()?.to_owned(),
                    cmd: target.get("cmd")?.as_str()?.to_owned(),
                    sha256: target
                        .get("sha256")
                        .and_then(Value::as_str)
                        .map(str::to_owned),
                    args: strings(target.get("args")),
                    env: env_of(target.get("env")),
                },
            ))
        })
        .collect()
}

/// The entries of `index` that `lott` can list. `quarantine` maps an ID to a
/// reason.
pub fn parse_entries(
    index: &Value,
    quarantine: Option<&Map<String, Value>>,
    prefer: &[Distribution],
    platform: &Platform,
    dirs: &Dirs,
) -> Vec<RegistryEntry> {
    let Some(agents) = index.get("agents").and_then(Value::as_array) else {
        return Vec::new();
    };
    let mut seen = HashSet::new();
    let mut entries = Vec::new();
    for agent in agents {
        let Some(map) = agent.as_object() else {
            continue;
        };
        let text = |key: &str| map.get(key).and_then(Value::as_str);
        let (Some(id), Some(name), Some(version)) = (text("id"), text("name"), text("version"))
        else {
            continue;
        };
        if !is_valid_id(id) || !is_valid_version(version) || !seen.insert(id.to_owned()) {
            continue;
        }
        let distribution = map.get("distribution").and_then(Value::as_object);
        let npx = package_of(distribution.and_then(|d| d.get("npx")));
        let uvx = package_of(distribution.and_then(|d| d.get("uvx")));
        let targets = targets_of(distribution.and_then(|d| d.get("binary")));
        if npx.is_none() && uvx.is_none() && targets.is_empty() {
            seen.remove(id);
            continue;
        }
        let have = |kind: Distribution| match kind {
            Distribution::Npx => npx.is_some(),
            Distribution::Uvx => uvx.is_some(),
            Distribution::Binary => !targets.is_empty(),
        };
        let target = platform.key.as_ref().and_then(|key| targets.get(key));
        let runnable = |kind: Distribution| match kind {
            Distribution::Npx => npx.is_some() && platform.npx,
            Distribution::Uvx => uvx.is_some() && platform.uvx,
            Distribution::Binary => target.is_some(),
        };
        let mut entry = RegistryEntry {
            id: id.to_owned(),
            name: name.to_owned(),
            version: version.to_owned(),
            description: text("description").map(str::to_owned),
            license: text("license").map(str::to_owned),
            quarantine: quarantine
                .and_then(|list| list.get(id))
                .map(|reason| reason.as_str().unwrap_or("no reason given").to_owned()),
            ..RegistryEntry::default()
        };
        let present: Vec<Distribution> = prefer.iter().copied().filter(|k| have(*k)).collect();
        if let Some(kind) = present.iter().copied().find(|k| runnable(*k)) {
            // An unsafe `cmd` never starts, also in an installed version: the
            // install then fails with `unsafe cmd`.
            let installed = target
                .filter(|t| kind == Distribution::Binary && normalize_cmd(&t.cmd).is_some())
                .and_then(|_| installed_version(dirs, id, version));
            let (command, package, install, installed_command) = match kind {
                Distribution::Npx | Distribution::Uvx => {
                    let (runner, package) = if kind == Distribution::Npx {
                        (&["npx", "--yes"][..], npx.as_ref())
                    } else {
                        (&["uvx"][..], uvx.as_ref())
                    };
                    let package = package.expect("the kind is present");
                    let mut args: Vec<OsString> = runner.iter().map(OsString::from).collect();
                    args.push(OsString::from(&package.package));
                    args.extend(package.args.iter().map(OsString::from));
                    let program = args.remove(0);
                    (
                        AgentCommand {
                            program,
                            args,
                            env: package.env.clone(),
                            ..AgentCommand::default()
                        },
                        Some(package.package.clone()),
                        None,
                        None,
                    )
                }
                Distribution::Binary => {
                    let target = target.expect("the target exists");
                    // The command of `version`. An older version runs the
                    // target of the index too, as the index names no other.
                    let command_of = |version: &str| {
                        let version_dir = agent_dir(dirs, id).join(version);
                        let program = match normalize_cmd(&target.cmd) {
                            Some(path) => version_dir.join(path).into_os_string(),
                            None => OsString::from(&target.cmd),
                        };
                        AgentCommand {
                            program,
                            args: target.args.iter().map(OsString::from).collect(),
                            env: target.env.clone(),
                            ..AgentCommand::default()
                        }
                    };
                    let older = installed
                        .as_deref()
                        .filter(|installed| parse_version(installed) < parse_version(version));
                    (
                        command_of(version),
                        None,
                        Some(InstallRequest {
                            id: id.to_owned(),
                            name: name.to_owned(),
                            version: version.to_owned(),
                            archive: target.archive.clone(),
                            sha256: target.sha256.clone(),
                            cmd: target.cmd.clone(),
                        }),
                        older.map(command_of),
                    )
                }
            };
            entry.availability = match kind {
                Distribution::Binary => RegistryAvailability::Binary {
                    installed_version: installed,
                },
                _ => RegistryAvailability::Package,
            };
            entry.plan = Some(StartPlan {
                kind,
                command,
                package,
                install,
                installed_command,
            });
        } else {
            entry.availability = RegistryAvailability::Unavailable(if present.is_empty() {
                vec!["no distribution in registry.prefer".to_owned()]
            } else {
                present
                    .iter()
                    .map(|kind| match kind {
                        Distribution::Npx => "needs npx".to_owned(),
                        Distribution::Uvx => "needs uvx".to_owned(),
                        Distribution::Binary => match &platform.key {
                            Some(key) => format!("no build for {key}"),
                            None => "no build for this system".to_owned(),
                        },
                    })
                    .collect()
            });
        }
        entries.push(entry);
    }
    entries
}
