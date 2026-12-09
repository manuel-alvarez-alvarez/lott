//! The gallery: each screen state of `lott` as a scene file of one frame.
//!
//! Each scene builds a [`State`] with the real model code and draws it with
//! [`view_at_time`](crate::view_at_time) on a fixed clock. The module `fixture`
//! holds the helpers that the scenes of each group share. Each group has its
//! own module with the function `scenes`.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::Instant;

use lott_core::State;
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::buffer::Buffer;

mod chrome;
mod dialogs;
pub mod fixture;
mod sheets;
mod start;
mod transcript;
mod variants;

pub use fixture::Setup;

/// The directory of the approach `current`, from the root of the repository.
pub const CURRENT: &str = "gallery/current";

/// The smallest size that an option accepts.
const SMALLEST: (u16, u16) = (40, 10);

/// The colour depth of a scene.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Depth {
    Truecolor,
    Ansi256,
    Ansi16,
    None,
}

impl Depth {
    /// The name in the heading and in the option `--colors`.
    pub fn label(self) -> &'static str {
        match self {
            Depth::Truecolor => "truecolor",
            Depth::Ansi256 => "256",
            Depth::Ansi16 => "16",
            Depth::None => "none",
        }
    }
}

/// The icon form of a scene.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icons {
    Nerd,
    Unicode,
    Ascii,
}

impl Icons {
    /// The name in the heading and in the option `--icons`.
    pub fn label(self) -> &'static str {
        match self {
            Icons::Nerd => "nerd",
            Icons::Unicode => "unicode",
            Icons::Ascii => "ascii",
        }
    }
}

/// The settings that a scene draws with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Look {
    pub columns: u16,
    pub rows: u16,
    pub theme: String,
    pub depth: Depth,
    pub icons: Icons,
}

impl Default for Look {
    /// The base settings of the scenes.
    fn default() -> Self {
        Look {
            columns: 100,
            rows: 30,
            theme: "dark".to_owned(),
            depth: Depth::Truecolor,
            icons: Icons::Unicode,
        }
    }
}

impl Look {
    /// The base settings with another size.
    pub fn sized(columns: u16, rows: u16) -> Self {
        Look {
            columns,
            rows,
            ..Look::default()
        }
    }

    /// The base settings with another theme.
    pub fn themed(theme: &str) -> Self {
        Look {
            theme: theme.to_owned(),
            ..Look::default()
        }
    }

    /// The base settings with another colour depth.
    pub fn depth(depth: Depth) -> Self {
        Look {
            depth,
            ..Look::default()
        }
    }

    /// The base settings with another icon form.
    pub fn icons(icons: Icons) -> Self {
        Look {
            icons,
            ..Look::default()
        }
    }

    /// The text after the id in the heading of a scene file.
    fn label(&self) -> String {
        format!(
            "{}x{} · {} · {} · {}",
            self.columns,
            self.rows,
            self.theme,
            self.depth.label(),
            self.icons.label()
        )
    }
}

/// One screen state.
pub struct Scene {
    /// `<group>-<scene>`, in lowercase kebab-case.
    pub id: String,
    /// The text that the frame must hold. It is the column `Text in the frame`
    /// of the scene table.
    pub text: &'static str,
    /// The settings of a scene that keeps its own. `None`: the settings of the run.
    pub look: Option<Look>,
    /// Build the state of the scene.
    pub build: fn(&Setup) -> State,
}

impl Scene {
    /// A scene that draws with the settings of the run.
    pub fn new(id: &str, text: &'static str, build: fn(&Setup) -> State) -> Self {
        Scene {
            id: id.to_owned(),
            text,
            look: None,
            build,
        }
    }

    /// A scene that keeps the settings `look`.
    pub fn with_look(id: &str, text: &'static str, look: Look, build: fn(&Setup) -> State) -> Self {
        Scene {
            look: Some(look),
            ..Scene::new(id, text, build)
        }
    }
}

/// Each scene of the scene tables, group by group.
pub fn scenes() -> Vec<Scene> {
    let mut all = Vec::new();
    all.extend(start::scenes());
    all.extend(transcript::scenes());
    all.extend(chrome::scenes());
    all.extend(dialogs::scenes());
    all.extend(sheets::scenes());
    all.extend(variants::scenes());
    all
}

/// The settings of `scene` in a run with the settings `base`.
pub fn look_of(scene: &Scene, base: &Look) -> Look {
    scene.look.clone().unwrap_or_else(|| base.clone())
}

/// The heading of the file of `scene`, with no line feed.
pub fn heading(scene: &Scene, base: &Look) -> String {
    format!("{} · {}", scene.id, look_of(scene, base).label())
}

/// Draw `scene` into a buffer, with the real drawing code and a fixed clock.
pub fn draw(scene: &Scene, base: &Look) -> Buffer {
    let look = look_of(scene, base);
    let setup = Setup::new(look.clone());
    let state = (scene.build)(&setup);
    let mut terminal = Terminal::new(TestBackend::new(look.columns, look.rows))
        .expect("a backend in memory has no error");
    terminal
        .draw(|frame| crate::view_at_time(&state, frame, setup.now(), setup.wall()))
        .expect("a backend in memory has no error");
    terminal.backend().buffer().clone()
}

/// The text of the file of `scene`: the heading, then the frame as lines.
pub fn file(scene: &Scene, base: &Look) -> String {
    let mut text = heading(scene, base);
    text.push('\n');
    text.push_str(&crate::sgr::encode_lines(&draw(scene, base)));
    text
}

/// What the user chose for one run of the command.
#[derive(Clone, Debug)]
pub struct Options {
    pub look: Look,
    pub out: PathBuf,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            look: Look::default(),
            out: PathBuf::from(CURRENT),
        }
    }
}

impl Options {
    /// Read the arguments of the command. An error names the option.
    pub fn parse<I: IntoIterator<Item = String>>(args: I) -> Result<Self, String> {
        let mut options = Options::default();
        let mut args = args.into_iter();
        while let Some(name) = args.next() {
            let (name, inline) = match name.split_once('=') {
                Some((name, value)) => (name.to_owned(), Some(value.to_owned())),
                None => (name, None),
            };
            if !matches!(
                name.as_str(),
                "--theme" | "--colors" | "--icons" | "--size" | "--out"
            ) {
                return Err(format!("{name}: unknown option"));
            }
            let value = inline
                .or_else(|| args.next())
                .ok_or_else(|| format!("{name}: a value is missing"))?;
            match name.as_str() {
                "--theme" => options.look.theme = theme(&value)?,
                "--colors" => options.look.depth = depth(&value)?,
                "--icons" => options.look.icons = icons(&value)?,
                "--size" => (options.look.columns, options.look.rows) = size(&value)?,
                _ => options.out = PathBuf::from(value),
            }
        }
        Ok(options)
    }
}

fn theme(value: &str) -> Result<String, String> {
    if lott_core::theme::BUILTIN_NAMES.contains(&value) {
        Ok(value.to_owned())
    } else {
        Err(format!(
            "--theme: `{value}` is not one of {}",
            lott_core::theme::BUILTIN_NAMES.join(", ")
        ))
    }
}

fn depth(value: &str) -> Result<Depth, String> {
    match value {
        "truecolor" => Ok(Depth::Truecolor),
        "256" => Ok(Depth::Ansi256),
        "16" => Ok(Depth::Ansi16),
        "none" => Ok(Depth::None),
        _ => Err(format!(
            "--colors: `{value}` is not one of truecolor, 256, 16, none"
        )),
    }
}

fn icons(value: &str) -> Result<Icons, String> {
    match value {
        "nerd" => Ok(Icons::Nerd),
        "unicode" => Ok(Icons::Unicode),
        "ascii" => Ok(Icons::Ascii),
        _ => Err(format!(
            "--icons: `{value}` is not one of nerd, unicode, ascii"
        )),
    }
}

fn size(value: &str) -> Result<(u16, u16), String> {
    let wrong = || {
        format!(
            "--size: `{value}` is not <columns>x<rows> of {}x{} or more",
            SMALLEST.0, SMALLEST.1
        )
    };
    let (columns, rows) = value.split_once('x').ok_or_else(wrong)?;
    let columns: u16 = columns.parse().map_err(|_| wrong())?;
    let rows: u16 = rows.parse().map_err(|_| wrong())?;
    if columns < SMALLEST.0 || rows < SMALLEST.1 {
        return Err(wrong());
    }
    Ok((columns, rows))
}

/// Write each scene into `options.out`, after it removes the `.ansi` files of
/// that directory. Return the count of the files.
pub fn write(options: &Options) -> io::Result<usize> {
    let dir: &Path = &options.out;
    fs::create_dir_all(dir)?;
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if path
            .extension()
            .is_some_and(|extension| extension == "ansi")
        {
            fs::remove_file(path)?;
        }
    }
    let scenes = scenes();
    for scene in &scenes {
        fs::write(
            dir.join(format!("{}.ansi", scene.id)),
            file(scene, &options.look),
        )?;
    }
    Ok(scenes.len())
}

/// The one clock of a run. A scene reads it through its [`Setup`].
pub(crate) fn clock() -> Instant {
    use std::sync::OnceLock;
    static START: OnceLock<Instant> = OnceLock::new();
    *START.get_or_init(Instant::now)
}
