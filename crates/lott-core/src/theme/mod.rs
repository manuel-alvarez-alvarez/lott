//! The `themes` capability: the roles, the built-in themes, the custom theme
//! files, the background, the colour depth, the contrast rule and the
//! picker data. It holds no terminal type.

mod builtin;
mod colour;
mod custom;
mod role;

pub use builtin::NAMES as BUILTIN_NAMES;
pub use colour::{
    Colour, Depth, MIN_CONTRAST, Styles, Value, contrast, corrected, hue, luminance, palette,
};
pub use custom::{Catalog, ThemeEntry, ThemeFile, ThemeSource};
pub use role::Role;

use crate::settings::{Background, Colors};

/// The background that the theme assumes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tone {
    #[default]
    Dark,
    Light,
}

impl Tone {
    /// The reference background of the contrast rule.
    pub const fn reference(self) -> (u8, u8, u8) {
        match self {
            Tone::Dark => (0x1e, 0x1e, 0x1e),
            Tone::Light => (0xff, 0xff, 0xff),
        }
    }
}

/// The background of the terminal: the setting, the latest light or dark
/// report of the terminal during the run, the colour that the terminal
/// reported at the start, and the variable `COLORFGBG`. With `auto`, the
/// latest report wins over the other two.
pub fn find_background(
    setting: Background,
    palette: Option<Tone>,
    reported: Option<(u8, u8, u8)>,
    colorfgbg: Option<&str>,
) -> Tone {
    match setting {
        Background::Dark => return Tone::Dark,
        Background::Light => return Tone::Light,
        Background::Auto => {}
    }
    if let Some(tone) = palette {
        return tone;
    }
    if let Some(rgb) = reported {
        return if luminance(rgb) > 0.5 {
            Tone::Light
        } else {
            Tone::Dark
        };
    }
    let number = colorfgbg
        .and_then(|text| text.rsplit(';').next())
        .and_then(|field| field.parse::<u32>().ok());
    match number {
        Some(7 | 9..=15) => Tone::Light,
        _ => Tone::Dark,
    }
}

/// The colour depth: the setting, and the variables `COLORTERM` and `TERM`.
pub fn find_depth(setting: Colors, colorterm: Option<&str>, term: Option<&str>) -> Depth {
    match setting {
        Colors::TrueColor => Depth::TrueColor,
        Colors::Ansi256 => Depth::Ansi256,
        Colors::Ansi16 => Depth::Ansi16,
        Colors::None => Depth::None,
        Colors::Auto => {
            if matches!(colorterm, Some("truecolor" | "24bit")) {
                Depth::TrueColor
            } else if term.is_some_and(|term| term.contains("256color")) {
                Depth::Ansi256
            } else {
                Depth::Ansi16
            }
        }
    }
}

/// A theme: one value for each role.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Theme {
    name: String,
    /// The values that the theme gives.
    given: [Value; Role::COUNT],
    /// The values after the correction against the reference background.
    shown: [Value; Role::COUNT],
    reference: (u8, u8, u8),
}

impl Theme {
    /// The built-in theme `name` for the background `tone`, at the colour
    /// depth `truecolor`.
    pub fn builtin(name: &str, tone: Tone) -> Option<Theme> {
        Theme::builtin_at(name, tone, Depth::TrueColor)
    }

    /// The built-in theme `name` for the background `tone` at `depth`.
    /// Only `duet` has other values at a lower depth.
    pub fn builtin_at(name: &str, tone: Tone, depth: Depth) -> Option<Theme> {
        let values = builtin_values(name, tone, depth)?;
        let reference = builtin_reference(name, tone);
        Some(Theme::new(name, values, reference, name != "terminal"))
    }

    pub(crate) fn new(
        name: &str,
        given: [Value; Role::COUNT],
        reference: (u8, u8, u8),
        correct: bool,
    ) -> Theme {
        let mut shown = given;
        if correct {
            for role in Role::ALL.iter().copied().filter(|r| !r.is_background()) {
                let value = &mut shown[role.index()];
                if let Some(rgb) = value.colour.rgb() {
                    let fixed = corrected(rgb, reference);
                    if fixed != rgb {
                        value.colour = Colour::Rgb(fixed.0, fixed.1, fixed.2);
                    }
                }
            }
        }
        Theme {
            name: name.to_owned(),
            given,
            shown,
            reference,
        }
    }

    /// The name of the theme.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The value of `role` as `lott` draws it on the reference background.
    pub fn value(&self, role: Role) -> Value {
        self.shown[role.index()]
    }

    /// The value that a theme gives to `role`, with no correction.
    pub fn given(&self, role: Role) -> Value {
        self.given[role.index()]
    }

    /// The value of the text role `text` where it shows on the background
    /// role `background`. A pair with two RGB colours and a ratio under
    /// 4.5 gets the correction of this pair only.
    pub fn value_on(&self, text: Role, background: Role) -> Value {
        let mut value = self.value(text);
        let (Some(fg), Some(bg)) = (value.colour.rgb(), self.value(background).colour.rgb()) else {
            return value;
        };
        if self.corrects() {
            let fixed = corrected(fg, bg);
            if fixed != fg {
                value.colour = Colour::Rgb(fixed.0, fixed.1, fixed.2);
            }
        }
        value
    }

    /// The reference background of the contrast rule of this theme.
    pub fn reference(&self) -> (u8, u8, u8) {
        self.reference
    }

    /// Whether the contrast rule applies: not for the theme `terminal`.
    fn corrects(&self) -> bool {
        self.name != "terminal"
    }
}

fn builtin_values(name: &str, tone: Tone, depth: Depth) -> Option<[Value; Role::COUNT]> {
    let parse = |text: &str| Value::parse(text).unwrap_or(Value::DEFAULT);
    let fixed = |table: &[&str; Role::COUNT]| table.map(parse);
    Some(match name {
        "terminal" => builtin::TERMINAL.map(|(dark, light)| {
            parse(match tone {
                Tone::Dark => dark,
                Tone::Light => light,
            })
        }),
        "duet" => builtin::duet(tone, depth),
        "dark" => fixed(&builtin::DARK),
        "light" => fixed(&builtin::LIGHT),
        "dark-colorblind" => fixed(&builtin::DARK_COLORBLIND),
        "light-colorblind" => fixed(&builtin::LIGHT_COLORBLIND),
        _ => return None,
    })
}

/// The reference background of a built-in theme or of a custom theme with
/// this base: the canvas of the variant for `duet`, else the reference of
/// [`builtin_tone`].
pub(crate) fn builtin_reference(name: &str, tone: Tone) -> (u8, u8, u8) {
    if name == "duet" {
        return builtin::duet_canvas(tone);
    }
    builtin_tone(name, tone).reference()
}

/// The theme that `lott` uses with no `ui.theme`, and for a name that no
/// theme has: `terminal` at each colour depth.
pub fn default_name() -> &'static str {
    "terminal"
}

/// The reference background of a built-in theme: `#1e1e1e` for a dark one,
/// `#ffffff` for a light one. The theme `terminal` follows `tone`.
pub(crate) fn builtin_tone(name: &str, tone: Tone) -> Tone {
    match name {
        "dark" | "dark-colorblind" => Tone::Dark,
        "light" | "light-colorblind" => Tone::Light,
        _ => tone,
    }
}
