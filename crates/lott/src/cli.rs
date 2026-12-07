//! The `command-line` capability: parsing, help, version, usage errors and
//! unknown agent reports.

use std::ffi::{OsStr, OsString};
use std::fmt;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

use lott_core::AgentCommand;
use lott_core::settings::{Overrides, Protocol};

/// The usage line of `lott`.
pub const USAGE: &str =
    "usage: lott [options] [<agent>] | lott [options] -- <program> [<argument>...]";

/// The help text printed for `-h` and `--help`.
pub const HELP: &str = "\
usage: lott [options] [<agent>] | lott [options] -- <program> [<argument>...]

Options:
  -c, --continue           Open the newest stored session of the directory where lott started
  -r, --resume [<id>]      Open the stored session with that ID, or the session list
      --add-dir <path>     Add one directory to each session that lott makes
      --prompt <text>      Send the text as the first prompt
      --protocol <1|2>     Set the ACP version that lott asks for
      --config <file>      Read this configuration file
      --log <file>         Write the protocol log to this file
      --screen-reader      Use the screen reader mode
  -h, --help               Print the help and exit
  -V, --version            Print the version and exit
";

/// Exit status for a usage error.
pub const USAGE_ERROR_STATUS: u8 = 2;

/// Exit status for an unknown agent name.
pub const UNKNOWN_AGENT_STATUS: u8 = 2;

/// The one-line version output for `-V` and `--version`.
pub fn version_line(version: &str) -> String {
    format!("lott {version}")
}

/// The target on the command line before checking `default_agent`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Target {
    /// No `<agent>` and no `--`.
    #[default]
    Default,
    /// An agent name `<agent>`.
    Agent(String),
    /// A program and its arguments after `--`.
    Program(AgentCommand),
}

/// The target after applying `default_agent` from the configuration.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ResolvedTarget {
    /// Start this program directly.
    Program(AgentCommand),
    /// Look up this agent name in `agent-catalog`.
    Agent(String),
    /// Open the agent picker.
    Picker,
}

/// Which session `lott` opens at the start.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum SessionStart {
    /// Start a new session.
    #[default]
    New,
    /// `-c` or `--continue`: open the newest stored session of the start directory.
    Continue,
    /// `-r` or `--resume [<id>]`: open that stored session, or the session list.
    Resume(Option<String>),
}

/// The parsed command line for a run of `lott`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CommandLine {
    pub target: Target,
    pub session: SessionStart,
    pub add_dirs: Vec<PathBuf>,
    pub prompt: Option<String>,
    pub protocol: Option<Protocol>,
    pub config: Option<PathBuf>,
    pub log: Option<PathBuf>,
    pub screen_reader: bool,
}

impl CommandLine {
    /// The settings that command-line options override.
    pub fn overrides(&self) -> Overrides {
        Overrides {
            protocol: self.protocol,
            screen_reader: self.screen_reader.then_some(true),
            log_file: self.log.clone(),
            colors: None,
        }
    }

    /// Resolve the command-line target against `default_agent` from the settings.
    pub fn resolve_target(&self, default_agent: Option<&str>) -> ResolvedTarget {
        match &self.target {
            Target::Program(command) => ResolvedTarget::Program(command.clone()),
            Target::Agent(name) => ResolvedTarget::Agent(name.clone()),
            Target::Default => match default_agent {
                Some(name) => ResolvedTarget::Agent(name.to_owned()),
                None => ResolvedTarget::Picker,
            },
        }
    }
}

/// What `lott` should do after reading the command line.
#[derive(Clone, Debug, PartialEq, Eq)]
// The parse makes one action for each run, so its size does not matter.
#[allow(clippy::large_enum_variant)]
pub enum Action {
    Help,
    Version,
    Run(CommandLine),
}

/// A usage error on the command line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UsageError {
    cause: String,
}

impl UsageError {
    fn new(cause: impl Into<String>) -> Self {
        UsageError {
            cause: cause.into(),
        }
    }

    /// The short cause after `lott: `.
    pub fn cause(&self) -> &str {
        &self.cause
    }

    /// The exit status of `lott` after a usage error.
    pub fn status(&self) -> u8 {
        USAGE_ERROR_STATUS
    }
}

impl fmt::Display for UsageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "lott: {}\n{USAGE}", self.cause)
    }
}

impl std::error::Error for UsageError {}

/// The report written to standard error when an agent name is not found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnknownAgent {
    pub name: String,
    /// Configured agent names, in alphabetical order.
    pub configured: Vec<String>,
    /// `true` when the registry could not be reached and no cache existed.
    pub registry_unreachable: bool,
}

impl UnknownAgent {
    pub fn new(
        name: impl Into<String>,
        configured: impl IntoIterator<Item = String>,
        registry_unreachable: bool,
    ) -> Self {
        let mut configured: Vec<String> = configured.into_iter().collect();
        configured.sort();
        UnknownAgent {
            name: name.into(),
            configured,
            registry_unreachable,
        }
    }

    /// The exit status of `lott` after an unknown agent name.
    pub fn status(&self) -> u8 {
        UNKNOWN_AGENT_STATUS
    }
}

impl fmt::Display for UnknownAgent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "lott: unknown agent {}", self.name)?;
        if self.configured.is_empty() {
            write!(f, "configured agents: none")?;
        } else {
            write!(f, "configured agents: {}", self.configured.join(", "))?;
        }
        if self.registry_unreachable {
            write!(f, "\nregistry not reachable")?;
        }
        Ok(())
    }
}

impl std::error::Error for UnknownAgent {}

/// Parse the arguments of `lott` (without the program name) from left to right.
///
/// Relative paths for `--add-dir` are resolved against `cwd`.
///
/// # Errors
///
/// Fails with [`UsageError`] at the first fault from left to right.
pub fn parse(args: impl IntoIterator<Item = OsString>, cwd: &Path) -> Result<Action, UsageError> {
    let mut iter = args.into_iter().peekable();
    let mut cli = CommandLine::default();
    let mut seen_continue = false;
    let mut seen_resume = false;

    while let Some(arg) = iter.next() {
        if matches!(cli.target, Target::Agent(_)) {
            if arg == "--" {
                return Err(UsageError::new("an agent name and -- exclude each other"));
            }
            return Err(UsageError::new(format!(
                "unexpected argument {}",
                arg.to_string_lossy()
            )));
        }

        if arg == "--" {
            let Some(program) = iter.next() else {
                return Err(UsageError::new("no program after --"));
            };
            cli.target = Target::Program(AgentCommand {
                program,
                args: iter.collect(),
                ..AgentCommand::default()
            });
            break;
        }

        let bytes = arg.as_bytes();
        if bytes.starts_with(b"--") {
            let (name, inline) = split_long(&arg);
            match name {
                b"--help" => {
                    reject_value("--help", inline)?;
                    return Ok(Action::Help);
                }
                b"--version" => {
                    reject_value("--version", inline)?;
                    return Ok(Action::Version);
                }
                b"--continue" => {
                    reject_value("--continue", inline)?;
                    apply_continue(&mut cli, &mut seen_continue, seen_resume)?;
                }
                b"--resume" => {
                    apply_resume(&mut cli, inline, &mut iter, seen_continue, &mut seen_resume)?;
                }
                b"--screen-reader" => {
                    reject_value("--screen-reader", inline)?;
                    if cli.screen_reader {
                        return Err(UsageError::new("option --screen-reader given two times"));
                    }
                    cli.screen_reader = true;
                }
                b"--add-dir" => {
                    let raw = take_value("--add-dir", inline, &mut iter)?;
                    let dir = resolve_dir(&raw, cwd)?;
                    if !cli.add_dirs.contains(&dir) {
                        cli.add_dirs.push(dir);
                    }
                }
                b"--prompt" => {
                    let raw = take_value("--prompt", inline, &mut iter)?;
                    if cli.prompt.is_some() {
                        return Err(UsageError::new("option --prompt given two times"));
                    }
                    let text = raw.to_string_lossy().into_owned();
                    if text.trim().is_empty() {
                        return Err(UsageError::new("--prompt needs a text"));
                    }
                    cli.prompt = Some(text);
                }
                b"--protocol" => {
                    let raw = take_value("--protocol", inline, &mut iter)?;
                    if cli.protocol.is_some() {
                        return Err(UsageError::new("option --protocol given two times"));
                    }
                    cli.protocol = Some(match raw.to_str() {
                        Some("1") => Protocol::V1,
                        Some("2") => Protocol::V2,
                        _ => return Err(UsageError::new("--protocol must be 1 or 2")),
                    });
                }
                b"--config" => {
                    let raw = take_value("--config", inline, &mut iter)?;
                    if cli.config.is_some() {
                        return Err(UsageError::new("option --config given two times"));
                    }
                    cli.config = Some(PathBuf::from(raw));
                }
                b"--log" => {
                    let raw = take_value("--log", inline, &mut iter)?;
                    if cli.log.is_some() {
                        return Err(UsageError::new("option --log given two times"));
                    }
                    cli.log = Some(PathBuf::from(raw));
                }
                _ => {
                    let option = OsStr::from_bytes(name).to_string_lossy();
                    return Err(UsageError::new(format!("unknown option {option}")));
                }
            }
        } else if bytes.starts_with(b"-") {
            match bytes {
                b"-h" => return Ok(Action::Help),
                b"-V" => return Ok(Action::Version),
                b"-c" => apply_continue(&mut cli, &mut seen_continue, seen_resume)?,
                b"-r" => apply_resume(&mut cli, None, &mut iter, seen_continue, &mut seen_resume)?,
                _ => {
                    return Err(UsageError::new(format!(
                        "unknown option {}",
                        arg.to_string_lossy()
                    )));
                }
            }
        } else {
            cli.target = Target::Agent(arg.to_string_lossy().into_owned());
        }
    }

    Ok(Action::Run(cli))
}

fn split_long(arg: &OsStr) -> (&[u8], Option<&OsStr>) {
    let bytes = arg.as_bytes();
    match bytes.iter().position(|&byte| byte == b'=') {
        Some(pos) => (&bytes[..pos], Some(OsStr::from_bytes(&bytes[pos + 1..]))),
        None => (bytes, None),
    }
}

fn reject_value(name: &str, inline: Option<&OsStr>) -> Result<(), UsageError> {
    if inline.is_some() {
        Err(UsageError::new(format!("option {name} takes no value")))
    } else {
        Ok(())
    }
}

fn take_value(
    name: &str,
    inline: Option<&OsStr>,
    iter: &mut impl Iterator<Item = OsString>,
) -> Result<OsString, UsageError> {
    if let Some(value) = inline {
        return Ok(value.to_os_string());
    }
    iter.next()
        .ok_or_else(|| UsageError::new(format!("option {name} needs a value")))
}

fn apply_continue(
    cli: &mut CommandLine,
    seen_continue: &mut bool,
    seen_resume: bool,
) -> Result<(), UsageError> {
    if *seen_continue {
        return Err(UsageError::new("option --continue given two times"));
    }
    if seen_resume {
        return Err(UsageError::new(
            "--continue and --resume exclude each other",
        ));
    }
    *seen_continue = true;
    cli.session = SessionStart::Continue;
    Ok(())
}

fn apply_resume(
    cli: &mut CommandLine,
    inline: Option<&OsStr>,
    iter: &mut std::iter::Peekable<impl Iterator<Item = OsString>>,
    seen_continue: bool,
    seen_resume: &mut bool,
) -> Result<(), UsageError> {
    if *seen_resume {
        return Err(UsageError::new("option --resume given two times"));
    }
    if seen_continue {
        return Err(UsageError::new(
            "--continue and --resume exclude each other",
        ));
    }
    let id = if let Some(value) = inline {
        let text = value.to_string_lossy().into_owned();
        (!text.is_empty()).then_some(text)
    } else if iter
        .peek()
        .is_some_and(|next| !next.as_bytes().starts_with(b"-"))
    {
        let next = iter.next().expect("peeked argument exists");
        let text = next.to_string_lossy().into_owned();
        (!text.is_empty()).then_some(text)
    } else {
        None
    };
    *seen_resume = true;
    cli.session = SessionStart::Resume(id);
    Ok(())
}

fn resolve_dir(raw: &OsStr, cwd: &Path) -> Result<PathBuf, UsageError> {
    let error = || {
        UsageError::new(format!(
            "--add-dir: not a directory: {}",
            raw.to_string_lossy()
        ))
    };
    if raw.is_empty() {
        return Err(error());
    }
    let path = Path::new(raw);
    let candidate = if path.is_absolute() {
        path.to_path_buf()
    } else {
        cwd.join(path)
    };
    let canonical = std::fs::canonicalize(candidate).map_err(|_| error())?;
    if !canonical.is_dir() {
        return Err(error());
    }
    Ok(canonical)
}
