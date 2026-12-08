//! The configuration file: its path, its faults and its reload.

use std::fmt;
use std::io;
use std::path::{Path, PathBuf};

use lott_core::settings::{Colors, Overrides};
use lott_core::{Note, Settings};

use crate::Environment;
use crate::parse;

/// The exit status for a fault of the configuration file.
pub const FAULT_STATUS: u8 = 2;

/// The configuration file that `lott` reads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConfigFile {
    pub path: PathBuf,
    /// `true` for a path that the user gave. A missing file is then an error.
    /// `false` for a default path. A missing file is then an empty file.
    pub required: bool,
}

impl ConfigFile {
    /// The first path that is set: `command_line`, `LOTT_CONFIG`,
    /// `$XDG_CONFIG_HOME/lott/config.toml`, `~/.config/lott/config.toml`.
    ///
    /// `None` when no path is set: no option, no variable and no home.
    pub fn locate(command_line: Option<&Path>, environment: &Environment) -> Option<Self> {
        let given = command_line
            .map(Path::to_path_buf)
            .or_else(|| environment.path("LOTT_CONFIG"));
        if let Some(path) = given {
            return Some(ConfigFile {
                path,
                required: true,
            });
        }
        let base = environment
            .path("XDG_CONFIG_HOME")
            .or_else(|| Some(environment.path("HOME")?.join(".config")))?;
        Some(ConfigFile {
            path: base.join("lott").join("config.toml"),
            required: false,
        })
    }
}

/// A fault of the configuration file that stops the start.
#[derive(Debug, PartialEq, Eq)]
pub enum ConfigError {
    /// The user gave the path, and the file does not exist.
    Missing { path: PathBuf },
    /// The system did not read the file.
    Read { path: PathBuf, cause: String },
    /// The file is not valid TOML.
    Syntax {
        path: PathBuf,
        line: usize,
        cause: String,
    },
}

impl ConfigError {
    /// The exit status of `lott` after this fault.
    pub fn status(&self) -> u8 {
        FAULT_STATUS
    }
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ConfigError::Missing { path } => {
                write!(
                    f,
                    "{}: the configuration file does not exist",
                    path.display()
                )
            }
            ConfigError::Read { path, cause } => write!(f, "{}: {cause}", path.display()),
            ConfigError::Syntax { path, line, cause } => {
                write!(f, "{}: line {line}: {cause}", path.display())
            }
        }
    }
}

impl std::error::Error for ConfigError {}

/// The configuration in effect.
#[derive(Clone, Debug)]
pub struct Config {
    file: Option<ConfigFile>,
    environment: Overrides,
    command_line: Overrides,
    /// The variables that header values can name.
    variables: Environment,
    settings: Settings,
}

/// The configuration at the start, with the warning notes of the file.
#[derive(Debug)]
pub struct Loaded {
    pub config: Config,
    pub notes: Vec<Note>,
}

impl Config {
    /// Read the configuration at the start.
    ///
    /// `config_option` is the value of `--config`. `command_line` holds the
    /// other options that set a setting.
    ///
    /// # Errors
    ///
    /// Fails when the file is not valid TOML, when the system cannot read it,
    /// and when a path that the user gave has no file.
    pub fn load(
        config_option: Option<&Path>,
        command_line: Overrides,
        environment: &Environment,
    ) -> Result<Loaded, ConfigError> {
        let file = ConfigFile::locate(config_option, environment);
        let (from_file, notes) = read(file.as_ref(), environment)?;
        let config = Config {
            file,
            environment: overrides(environment),
            variables: environment.clone(),
            command_line,
            settings: Settings::default(),
        };
        let settings = config.effective(from_file);
        Ok(Loaded {
            config: Config { settings, ..config },
            notes,
        })
    }

    /// The settings in effect.
    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    /// The configuration file, when a path is set.
    pub fn file(&self) -> Option<&ConfigFile> {
        self.file.as_ref()
    }

    /// Read the configuration file again and apply each setting that changed.
    ///
    /// After a fault of the file, the settings in effect stay. Return the
    /// notes for the user.
    pub fn reload(&mut self) -> Vec<Note> {
        let (from_file, mut notes) = match read(self.file.as_ref(), &self.variables) {
            Ok(read) => read,
            Err(error) => {
                return vec![Note::warning(format!(
                    "{error}; the settings in effect stay"
                ))];
            }
        };
        let (settings, restart) = self.settings.reload(self.effective(from_file));
        self.settings = settings;
        notes.extend(restart);
        notes
    }

    /// Apply the sources before the file, the last of the order first.
    fn effective(&self, mut settings: Settings) -> Settings {
        settings.apply(&self.environment);
        settings.apply(&self.command_line);
        settings
    }
}

/// The settings that the environment variables set.
fn overrides(environment: &Environment) -> Overrides {
    let no_color = environment
        .get("NO_COLOR")
        .is_some_and(|value| !value.is_empty());
    Overrides {
        colors: no_color.then_some(Colors::None),
        ..Overrides::default()
    }
}

fn read(
    file: Option<&ConfigFile>,
    environment: &Environment,
) -> Result<(Settings, Vec<Note>), ConfigError> {
    let Some(file) = file else {
        return Ok((Settings::default(), Vec::new()));
    };
    let path = &file.path;
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            if file.required {
                return Err(ConfigError::Missing { path: path.clone() });
            }
            String::new()
        }
        Err(error) => {
            return Err(ConfigError::Read {
                path: path.clone(),
                cause: error.to_string(),
            });
        }
    };
    let table = text
        .parse::<toml::Table>()
        .map_err(|error| ConfigError::Syntax {
            path: path.clone(),
            line: error.span().map_or(1, |span| line_of(&text, span.start)),
            cause: error.message().trim().to_string(),
        })?;
    Ok(parse::settings(&table, environment))
}

/// The line number of the byte `offset`, from 1.
fn line_of(text: &str, offset: usize) -> usize {
    text.as_bytes()[..offset.min(text.len())]
        .iter()
        .filter(|byte| **byte == b'\n')
        .count()
        + 1
}
