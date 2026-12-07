//! Colours, colour values, the colour depth and the colour arithmetic of the
//! `themes` capability.

/// A colour of a role.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Colour {
    /// The default colour of the terminal.
    Default,
    /// One of the 16 ANSI colours, from 0 to 15.
    Ansi(u8),
    /// A colour of the 256-colour palette above 15.
    Indexed(u8),
    /// A 24-bit colour.
    Rgb(u8, u8, u8),
}

impl Colour {
    /// The RGB value that the contrast rule uses. The terminal owns the
    /// default colour and the 16 ANSI colours, so they have none.
    pub fn rgb(self) -> Option<(u8, u8, u8)> {
        match self {
            Colour::Rgb(r, g, b) => Some((r, g, b)),
            Colour::Indexed(index) => Some(palette(index)),
            Colour::Default | Colour::Ansi(_) => None,
        }
    }

    /// The colour as the terminal gets it at `depth`. `None` is no colour
    /// sequence.
    pub fn at_depth(self, depth: Depth) -> Option<Colour> {
        if depth == Depth::None {
            return None;
        }
        Some(match self {
            Colour::Default | Colour::Ansi(_) => self,
            Colour::Rgb(r, g, b) => match depth {
                Depth::Ansi256 => Colour::from_index(nearest((r, g, b), 16..=255)),
                Depth::Ansi16 => Colour::Ansi(nearest((r, g, b), 0..=15)),
                _ => self,
            },
            Colour::Indexed(index) => match depth {
                Depth::Ansi16 => Colour::Ansi(nearest(palette(index), 0..=15)),
                _ => self,
            },
        })
    }

    /// The colour of the index `index` of the 256-colour palette.
    pub fn from_index(index: u8) -> Colour {
        if index < 16 {
            Colour::Ansi(index)
        } else {
            Colour::Indexed(index)
        }
    }
}

/// The five text styles of a role.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Styles {
    pub bold: bool,
    pub dim: bool,
    pub italic: bool,
    pub underline: bool,
    pub reverse: bool,
}

/// The colour and the styles of one role.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Value {
    pub colour: Colour,
    pub styles: Styles,
}

impl Value {
    pub const DEFAULT: Value = Value {
        colour: Colour::Default,
        styles: Styles {
            bold: false,
            dim: false,
            italic: false,
            underline: false,
            reverse: false,
        },
    };

    /// Read a colour value: a colour and then style words, as the text of a
    /// custom theme gives it.
    ///
    /// # Errors
    ///
    /// Fails with the cause, such as `not a colour: redd`.
    pub fn parse(text: &str) -> Result<Value, String> {
        let mut words = text.split_whitespace();
        let first = words.next().unwrap_or_default();
        let colour = parse_colour(first).ok_or_else(|| format!("not a colour: {text}"))?;
        let mut styles = Styles::default();
        for word in words {
            match word {
                "bold" => styles.bold = true,
                "dim" => styles.dim = true,
                "italic" => styles.italic = true,
                "underline" => styles.underline = true,
                "reverse" => styles.reverse = true,
                other => return Err(format!("not a style: {other}")),
            }
        }
        Ok(Value { colour, styles })
    }

    /// The value of an index that a TOML integer gave.
    ///
    /// # Errors
    ///
    /// Fails when the number is not from 0 to 255.
    pub fn from_integer(number: i64) -> Result<Value, String> {
        u8::try_from(number)
            .map(|index| Value {
                colour: Colour::from_index(index),
                styles: Styles::default(),
            })
            .map_err(|_| format!("not a colour: {number}"))
    }
}

const ANSI_NAMES: [&str; 8] = [
    "black", "red", "green", "yellow", "blue", "magenta", "cyan", "white",
];

fn parse_colour(word: &str) -> Option<Colour> {
    if word == "default" {
        return Some(Colour::Default);
    }
    if let Some(hex) = word.strip_prefix('#') {
        return parse_hex(hex);
    }
    if let Ok(index) = word.parse::<u8>() {
        return Some(Colour::from_index(index));
    }
    let (bright, name) = match word.strip_prefix("bright_") {
        Some(name) => (8, name),
        None => (0, word),
    };
    let position = ANSI_NAMES.iter().position(|known| *known == name)?;
    Some(Colour::Ansi(u8::try_from(position).ok()? + bright))
}

fn parse_hex(hex: &str) -> Option<Colour> {
    if !hex.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let part = |text: &str| u8::from_str_radix(text, 16).ok();
    match hex.len() {
        6 => Some(Colour::Rgb(
            part(&hex[0..2])?,
            part(&hex[2..4])?,
            part(&hex[4..6])?,
        )),
        3 => {
            let one = |at: usize| part(&hex[at..=at]).map(|n| n * 17);
            Some(Colour::Rgb(one(0)?, one(1)?, one(2)?))
        }
        _ => None,
    }
}

/// The colour depth.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Depth {
    #[default]
    TrueColor,
    Ansi256,
    Ansi16,
    None,
}

/// The default values of xterm for the 16 ANSI colours.
const ANSI_RGB: [(u8, u8, u8); 16] = [
    (0, 0, 0),
    (205, 0, 0),
    (0, 205, 0),
    (205, 205, 0),
    (0, 0, 238),
    (205, 0, 205),
    (0, 205, 205),
    (229, 229, 229),
    (127, 127, 127),
    (255, 0, 0),
    (0, 255, 0),
    (255, 255, 0),
    (92, 92, 255),
    (255, 0, 255),
    (0, 255, 255),
    (255, 255, 255),
];

/// The levels of one channel of the colour cube of the 256-colour palette.
const CUBE: [u8; 6] = [0, 95, 135, 175, 215, 255];

/// The RGB value of the colour `index` of the 256-colour palette.
pub fn palette(index: u8) -> (u8, u8, u8) {
    match index {
        0..=15 => ANSI_RGB[usize::from(index)],
        16..=231 => {
            let n = usize::from(index - 16);
            (CUBE[n / 36], CUBE[(n / 6) % 6], CUBE[n % 6])
        }
        232..=255 => {
            let level = 8 + 10 * (index - 232);
            (level, level, level)
        }
    }
}

/// The candidate of `range` with the smallest distance to `rgb`. The lower
/// index wins a tie.
fn nearest(rgb: (u8, u8, u8), range: std::ops::RangeInclusive<u8>) -> u8 {
    let distance = |candidate: (u8, u8, u8)| {
        let d = |a: u8, b: u8| i32::from(a).abs_diff(i32::from(b)).pow(2);
        d(rgb.0, candidate.0) + d(rgb.1, candidate.1) + d(rgb.2, candidate.2)
    };
    let mut best = *range.start();
    let mut best_distance = u32::MAX;
    for index in range {
        let candidate = distance(palette(index));
        if candidate < best_distance {
            best = index;
            best_distance = candidate;
        }
    }
    best
}

/// The relative luminance of WCAG.
pub fn luminance((r, g, b): (u8, u8, u8)) -> f64 {
    let linear = |channel: u8| {
        let c = f64::from(channel) / 255.0;
        if c <= 0.039_28 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * linear(r) + 0.7152 * linear(g) + 0.0722 * linear(b)
}

/// The contrast ratio of WCAG.
pub fn contrast(a: (u8, u8, u8), b: (u8, u8, u8)) -> f64 {
    let (x, y) = (luminance(a), luminance(b));
    let (light, dark) = if x > y { (x, y) } else { (y, x) };
    (light + 0.05) / (dark + 0.05)
}

/// The smallest ratio that a text colour needs.
pub const MIN_CONTRAST: f64 = 4.5;

/// The colour `text` after the correction against `background`: the first
/// mix, in steps of 5 %, with white or with black that has the ratio 4.5.
/// A colour that has the ratio already stays.
pub fn corrected(text: (u8, u8, u8), background: (u8, u8, u8)) -> (u8, u8, u8) {
    if contrast(text, background) >= MIN_CONTRAST {
        return text;
    }
    let target = if contrast((255, 255, 255), background) >= contrast((0, 0, 0), background) {
        255.0
    } else {
        0.0
    };
    for step in 1..=20u8 {
        let share = f64::from(step) * 0.05;
        let mix = |channel: u8| {
            let value = f64::from(channel) * (1.0 - share) + target * share;
            // The value is from 0 to 255.
            value.round().clamp(0.0, 255.0) as u8
        };
        let candidate = (mix(text.0), mix(text.1), mix(text.2));
        if contrast(candidate, background) >= MIN_CONTRAST {
            return candidate;
        }
    }
    (target as u8, target as u8, target as u8)
}

/// The hue of an RGB colour in degrees of the HSL circle.
pub fn hue((r, g, b): (u8, u8, u8)) -> f64 {
    let (r, g, b) = (f64::from(r), f64::from(g), f64::from(b));
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let delta = max - min;
    if delta == 0.0 {
        return 0.0;
    }
    let sector = if max == r {
        ((g - b) / delta).rem_euclid(6.0)
    } else if max == g {
        (b - r) / delta + 2.0
    } else {
        (r - g) / delta + 4.0
    };
    sector * 60.0
}
