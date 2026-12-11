//! The `agent-catalog` model: named agent validation, command construction,
//! agent identity, readiness, and the agent picker.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::Path;

use crate::agent::{AgentCommand, safe_text};
pub use crate::settings::Distribution;
use crate::settings::{AgentSettings, Protocol};

/// Whether `name` matches `^[a-z][a-z0-9-]*$`.
pub fn is_valid_agent_name(name: &str) -> bool {
    let bytes = name.as_bytes();
    matches!(bytes.first(), Some(b'a'..=b'z'))
        && bytes
            .iter()
            .all(|byte| matches!(byte, b'a'..=b'z' | b'0'..=b'9' | b'-'))
}

/// Build the [`AgentCommand`] for a named agent, without splitting `command`,
/// using a shell, or expanding `~` or variables.
///
/// `protocol` is the setting `protocol`. The protocol of the agent wins over it.
pub fn named_agent_command(agent: &AgentSettings, protocol: Protocol) -> Option<AgentCommand> {
    let command = agent.command.as_deref().filter(|c| !c.is_empty())?;
    Some(AgentCommand {
        program: OsString::from(command),
        args: agent.args.iter().map(OsString::from).collect(),
        env: agent.env.clone(),
        protocol: agent.protocol.unwrap_or(protocol),
    })
}

/// How the agent of the run was chosen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SelectedAgent {
    Named { name: String },
    Registry { id: String },
    Program { identity: String },
}

impl SelectedAgent {
    /// The identity of the agent for its state files.
    pub fn identity(&self) -> String {
        match self {
            SelectedAgent::Named { name } => name.clone(),
            SelectedAgent::Registry { id } => format!("registry:{id}"),
            SelectedAgent::Program { identity } => identity.clone(),
        }
    }

    /// The name shown on the start view before the handshake completes, if known.
    pub fn display_name(&self) -> Option<&str> {
        match self {
            SelectedAgent::Named { name } => Some(name),
            SelectedAgent::Registry { id } => Some(id),
            SelectedAgent::Program { .. } => None,
        }
    }

    /// Whether the agent is a named agent from the configuration.
    pub fn is_named(&self) -> bool {
        matches!(self, SelectedAgent::Named { .. })
    }
}

/// Format the identity for a program given after `--`.
///
/// `resolved` is the absolute path of `command.program` when found, or `None`
/// when not found (in which case the program text of the command line is used).
pub fn program_identity(command: &AgentCommand, resolved: Option<&Path>) -> String {
    let mut identity = match resolved {
        Some(path) => path.to_string_lossy().into_owned(),
        None => command.program.to_string_lossy().into_owned(),
    };
    for arg in &command.args {
        identity.push(' ');
        identity.push_str(&arg.to_string_lossy());
    }
    identity
}

/// Whether a registry entry can run on this system, and how.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum RegistryAvailability {
    /// Ready to run through `npx` or `uvx`.
    #[default]
    Package,
    /// Uses a `binary` target; `installed_version` is the version in the cache, if any.
    Binary { installed_version: Option<String> },
    /// No kind can run here, with the reasons in `registry.prefer` order.
    Unavailable(Vec<String>),
}

/// One registry entry shown in the agent picker.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RegistryEntry {
    pub id: String,
    pub name: String,
    pub version: String,
    pub description: Option<String>,
    pub license: Option<String>,
    pub quarantine: Option<String>,
    pub availability: RegistryAvailability,
    /// How to start the entry. `None` when the entry cannot run here.
    pub plan: Option<StartPlan>,
}

/// How `lott` starts a registry entry on this system.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StartPlan {
    pub kind: Distribution,
    /// The program, its arguments and its environment. For `binary` the
    /// program is the path of the installed file.
    pub command: AgentCommand,
    /// The `package` of an `npx` or `uvx` distribution.
    pub package: Option<String>,
    /// What to download and check. `Some` for `binary` only, and `None`
    /// for a kept version.
    pub install: Option<InstallRequest>,
    /// The command of the installed version, when it is older than the
    /// version of the index. `Some` for `binary` only.
    pub installed_command: Option<AgentCommand>,
}

/// What the host downloads and installs for a `binary` entry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InstallRequest {
    pub id: String,
    pub name: String,
    pub version: String,
    /// The `archive` address.
    pub archive: String,
    pub sha256: Option<String>,
    /// The `cmd` of the target, as the index has it.
    pub cmd: String,
}

/// An approval in `consent.json`: one ID, one version and one kind.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Approval {
    pub id: String,
    pub version: String,
    pub kind: Distribution,
}

/// The result of a load of the registry index and the quarantine list.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct IndexLoad {
    pub entries: Vec<RegistryEntry>,
    pub status: RegistryStatus,
    /// Whether `lott` has a quarantine list, from the server or the cache.
    pub quarantine_available: bool,
}

/// A step of an install, sent by the host.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InstallEvent {
    /// Bytes arrived. `total` is the length that the server gave.
    Downloading { received: u64, total: Option<u64> },
    /// The download ended and the install checks and extracts.
    Installing,
    /// The directory `agents/<id>/<version>/` is complete.
    Done,
    /// The install failed. No directory stays.
    Failed { cause: String },
    /// The user cancelled. No file stays.
    Cancelled,
}

/// A running install, which the user can cancel.
pub trait InstallHandle: Send {
    /// Stop the download and remove its files.
    fn cancel(&self);
}

/// The port to the registry: the index, the downloads, the cache and the
/// consent file. `lott-host` implements it.
pub trait CatalogPort: Send + Sync {
    /// Load the index and the quarantine list in the background and send
    /// the result to `done`.
    fn load_index(
        &self,
        registry: crate::settings::Registry,
        done: Box<dyn FnOnce(IndexLoad) + Send>,
    );

    /// Download and install in the background. Send each step to `events`.
    fn install(
        &self,
        request: InstallRequest,
        events: Box<dyn Fn(InstallEvent) + Send>,
    ) -> Box<dyn InstallHandle>;

    /// Remove each directory of `id` except `agents/<id>/<keep>/`.
    fn prune(&self, id: &str, keep: &str);

    /// Write the approvals to `consent.json`. Return `false` when the write
    /// failed.
    fn save_consents(&self, approvals: &[Approval]) -> bool;
}

impl RegistryEntry {
    /// The first readiness of the readiness table that applies to this entry.
    pub fn readiness(&self) -> String {
        if let Some(reason) = &self.quarantine {
            return format!("quarantined: {}", safe_text(reason));
        }
        match &self.availability {
            RegistryAvailability::Unavailable(reasons) => match reasons.first().map(String::as_str)
            {
                Some("needs npx") => "needs npx".to_owned(),
                Some("needs uvx") => "needs uvx".to_owned(),
                _ => "not available here".to_owned(),
            },
            RegistryAvailability::Package => "ready".to_owned(),
            RegistryAvailability::Binary {
                installed_version: Some(installed),
            } if installed == &self.version => "ready".to_owned(),
            RegistryAvailability::Binary {
                installed_version: Some(_),
            } => "update".to_owned(),
            RegistryAvailability::Binary {
                installed_version: None,
            } => "not installed".to_owned(),
        }
    }
}

/// The status of the registry in the agent picker.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum RegistryStatus {
    /// No status line (registry off or fresh).
    #[default]
    Idle,
    /// An index request is in flight.
    Loading,
    /// The request failed and a cached index from `date` (`YYYY-MM-DD`) is used.
    Cached { date: String },
    /// The request failed and no cache exists.
    Unreachable,
}

impl RegistryStatus {
    /// The status line shown in the agent picker, if any.
    pub fn line(&self) -> Option<String> {
        match self {
            RegistryStatus::Idle => None,
            RegistryStatus::Loading => Some("Loading the registry".to_owned()),
            RegistryStatus::Cached { date } => Some(format!("Registry from {}", safe_text(date))),
            RegistryStatus::Unreachable => Some("Registry not reachable".to_owned()),
        }
    }
}

/// What kind of agent a row of the agent picker represents.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AgentRowKind {
    Named {
        command: String,
    },
    Registry {
        version: String,
        description: Option<String>,
        /// The version on disk of a `binary` agent, if any.
        installed: Option<String>,
    },
}

impl AgentRowKind {
    /// The version cell of a registry row: `<installed> → <index>` for an
    /// installed version that differs from the index (ASCII `->`), else the
    /// index version. `None` for a named agent.
    pub fn version_cell(&self, ascii: bool) -> Option<String> {
        match self {
            AgentRowKind::Named { .. } => None,
            AgentRowKind::Registry {
                version, installed, ..
            } => Some(match installed {
                Some(installed) if installed != version => {
                    let arrow = if ascii { "->" } else { "→" };
                    format!("{installed} {arrow} {version}")
                }
                _ => version.clone(),
            }),
        }
    }
}

/// One row of the agent picker.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AgentPickerRow {
    /// The agent name (for a named agent) or ID (for a registry agent).
    pub id: String,
    /// The display name: the agent name (named) or `name` (registry).
    pub name: String,
    /// The readiness text from the readiness table.
    pub readiness: String,
    pub kind: AgentRowKind,
}

/// The agent picker view state, read by `lott-tui`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AgentPickerView {
    pub filter: String,
    pub rows: Vec<AgentPickerRow>,
    pub selected: usize,
    pub status: RegistryStatus,
    /// Whether there is at least one agent before filtering.
    pub has_any_agent: bool,
}

impl AgentPickerView {
    /// The empty-state text shown when `rows` is empty, if any.
    pub fn empty_message(&self) -> Option<&'static str> {
        if !self.rows.is_empty() {
            return None;
        }
        if self.has_any_agent || !self.filter.is_empty() {
            Some("No agent matches")
        } else if self.status == RegistryStatus::Loading {
            None
        } else {
            Some("No agents. Add [agents.<name>] to the configuration.")
        }
    }
}

/// Build the ordered, filtered rows of the agent picker, along with whether any
/// agent exists before filtering.
pub(crate) fn picker_rows(
    agents: &BTreeMap<String, AgentSettings>,
    registry: &[RegistryEntry],
    filter: &str,
) -> (Vec<AgentPickerRow>, bool) {
    let query = filter.to_lowercase();

    // Named agents in alphabetical order (BTreeMap keys).
    let named: Vec<(&String, &str)> = agents
        .iter()
        .filter(|(name, _)| is_valid_agent_name(name))
        .filter_map(|(name, settings)| {
            let cmd = settings.command.as_deref().filter(|c| !c.is_empty())?;
            Some((name, cmd))
        })
        .collect();

    // Registry agents not hidden by a named agent, ordered by name case-insensitively.
    let mut reg: Vec<&RegistryEntry> = registry
        .iter()
        .filter(|entry| !named.iter().any(|(name, _)| *name == &entry.id))
        .collect();
    reg.sort_by(|a, b| {
        a.name
            .to_lowercase()
            .cmp(&b.name.to_lowercase())
            .then_with(|| a.id.cmp(&b.id))
    });

    let has_any = !named.is_empty() || !reg.is_empty();

    let mut rows = Vec::new();
    for (name, cmd) in named {
        if query.is_empty() || name.to_lowercase().contains(&query) {
            rows.push(AgentPickerRow {
                id: name.clone(),
                name: name.clone(),
                readiness: "ready".to_owned(),
                kind: AgentRowKind::Named {
                    command: safe_text(cmd),
                },
            });
        }
    }
    for entry in reg {
        let name = safe_text(&entry.name);
        let id = safe_text(&entry.id);
        if query.is_empty()
            || name.to_lowercase().contains(&query)
            || id.to_lowercase().contains(&query)
        {
            let description = entry
                .description
                .as_deref()
                .and_then(|d| d.lines().next())
                .map(safe_text)
                .filter(|s| !s.is_empty());
            rows.push(AgentPickerRow {
                id,
                name,
                readiness: entry.readiness(),
                kind: AgentRowKind::Registry {
                    version: safe_text(&entry.version),
                    description,
                    installed: match &entry.availability {
                        RegistryAvailability::Binary {
                            installed_version: Some(installed),
                        } => Some(safe_text(installed)),
                        _ => None,
                    },
                },
            });
        }
    }

    (rows, has_any)
}

/// Quote an argument of the command line of the consent dialog: single quotes
/// for an argument that is empty or has a space.
fn shown_argument(argument: &str) -> String {
    if argument.is_empty() || argument.contains(' ') {
        format!("'{argument}'")
    } else {
        argument.to_owned()
    }
}

/// The lines of the consent dialog of `entry`, in the order of the consent
/// line table. `None` when the entry has no start plan.
pub fn consent_lines(entry: &RegistryEntry, quarantine_available: bool) -> Option<Vec<String>> {
    let plan = entry.plan.as_ref()?;
    let mut command = plan.command.program.to_string_lossy().into_owned();
    for arg in &plan.command.args {
        command.push(' ');
        command.push_str(&shown_argument(&arg.to_string_lossy()));
    }
    let mut lines = vec![
        format!("Start {}?", entry.name),
        format!("ID: {}", entry.id),
        format!("Version: {}", entry.version),
        format!("Command: {command}"),
    ];
    for (key, value) in &plan.command.env {
        lines.push(format!("Environment: {key}={value}"));
    }
    // A `binary` plan with nothing to install is a kept version.
    let kept = plan.kind == Distribution::Binary && plan.install.is_none();
    match (&plan.install, &plan.package) {
        (Some(install), _) => lines.push(format!("Download: {}", install.archive)),
        (None, Some(package)) => lines.push(format!("Package: {package}")),
        (None, None) if kept => lines.push("Download: none, installed".to_owned()),
        (None, None) => {}
    }
    if !kept {
        let checksum = plan.install.as_ref().is_some_and(|i| i.sha256.is_some());
        lines.push(
            if checksum {
                "sha256: yes"
            } else {
                "no checksum"
            }
            .to_owned(),
        );
    }
    lines.push(match &entry.license {
        Some(license) => format!("Licence: {license}"),
        None => "Licence: not given".to_owned(),
    });
    lines.push(
        if quarantine_available {
            "Quarantine: not listed"
        } else {
            "The quarantine list is not available"
        }
        .to_owned(),
    );
    Some(lines.iter().map(|line| safe_text(line)).collect())
}

/// The text of a size in MiB with one decimal place.
pub fn mebibytes(bytes: u64) -> String {
    #[allow(clippy::cast_precision_loss)]
    let value = bytes as f64 / 1_048_576.0;
    format!("{value:.1} MiB")
}

/// The rows that `text` takes after a wrap at the spaces, where a word wider
/// than `width` takes more than one row.
pub fn wrapped_rows(text: &str, width: usize) -> usize {
    let width = width.max(1);
    let mut rows = 1;
    let mut used = 0;
    for word in text.split(' ') {
        let mut length = crate::safety::display_width(word);
        if used > 0 && used + 1 + length <= width {
            used += 1 + length;
            continue;
        }
        if used > 0 {
            rows += 1;
        }
        while length > width {
            rows += 1;
            length -= width;
        }
        used = length;
    }
    rows
}

/// The rows of `text` after a wrap at the spaces. A word wider than `width`
/// breaks over more than one row. The count of rows is [`wrapped_rows`].
pub fn wrap_words(text: &str, width: usize) -> Vec<String> {
    let width = width.max(1);
    let mut rows = Vec::new();
    let mut row = String::new();
    let mut used = 0;
    for word in text.split(' ') {
        let length = crate::safety::display_width(word);
        if used > 0 && used + 1 + length <= width {
            row.push(' ');
            row.push_str(word);
            used += 1 + length;
            continue;
        }
        if used > 0 {
            rows.push(std::mem::take(&mut row));
        }
        // A word that is wider than the row breaks into pieces of `width`.
        let mut rest = word;
        while crate::safety::display_width(rest) > width {
            let piece = crate::safety::truncate_to_width(rest, width);
            let cut = piece
                .len()
                .max(rest.chars().next().map_or(1, char::len_utf8));
            rows.push(rest[..cut].to_owned());
            rest = &rest[cut..];
        }
        row = rest.to_owned();
        used = crate::safety::display_width(rest);
    }
    rows.push(row);
    rows
}
