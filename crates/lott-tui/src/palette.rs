//! The colours of the views: the theme of the state, at the colour depth of
//! the output, as Ratatui styles. The `themes` capability owns the rules.

use std::time::Duration;

use lott_core::State;
use lott_core::safety::{AnsiColor, TerminalColor};
use lott_core::theme::{Colour, Depth, Role, Styles, Theme, Value};
use ratatui::buffer::Buffer;
use ratatui::style::{Color, Modifier, Style};

/// The time of a fade in: 3 steps of 50 ms.
pub const FADE_TIME: Duration = Duration::from_millis(150);
/// The time of one step of a fade in.
const FADE_STEP: Duration = Duration::from_millis(50);

/// The theme of a frame.
#[derive(Clone, Copy)]
pub(crate) struct Palette<'a> {
    theme: &'a Theme,
    depth: Depth,
    animations: bool,
}

impl<'a> Palette<'a> {
    pub(crate) fn of(state: &'a State) -> Self {
        Palette {
            theme: state.theme(),
            depth: state.colour_depth(),
            animations: state.settings().ui.animations,
        }
    }

    /// The colour of the canvas, when the theme paints one.
    pub(crate) fn canvas(&self) -> Option<Color> {
        self.colour(self.theme.given(Role::CanvasBackground).colour)
    }

    /// Paint the canvas under each cell of `buffer` that has no background
    /// of its own. A theme with the canvas `default` paints nothing.
    pub(crate) fn paint_canvas(&self, buffer: &mut Buffer) {
        let Some(canvas) = self.canvas() else {
            return;
        };
        for cell in &mut buffer.content {
            if cell.bg == Color::Reset {
                cell.bg = canvas;
            }
        }
    }

    /// `style` as it shows `age` after its item came: in 3 steps of 50 ms
    /// from the canvas towards its final colours. The fade runs only with
    /// motion and at the colour depth `truecolor`.
    pub(crate) fn faded(&self, style: Style, age: Duration) -> Style {
        if !self.animations || self.depth != Depth::TrueColor || age >= FADE_TIME {
            return style;
        }
        let canvas = match self.theme.given(Role::CanvasBackground).colour {
            Colour::Rgb(r, g, b) => (r, g, b),
            _ => self.theme.reference(),
        };
        let steps = FADE_TIME.as_millis() / FADE_STEP.as_millis() + 1;
        let step = age.as_millis() / FADE_STEP.as_millis() + 1;
        // The share is from 1/4 to 3/4: the item has its final colour only
        // after the fade.
        let share = step as f64 / steps as f64;
        let mix = |colour: Option<Color>| match colour {
            Some(Color::Rgb(r, g, b)) => {
                let channel = |from: u8, to: u8| {
                    let value = f64::from(from) + (f64::from(to) - f64::from(from)) * share;
                    // The value is from 0 to 255.
                    value.round().clamp(0.0, 255.0) as u8
                };
                Some(Color::Rgb(
                    channel(canvas.0, r),
                    channel(canvas.1, g),
                    channel(canvas.2, b),
                ))
            }
            other => other,
        };
        Style {
            fg: mix(style.fg),
            ..style
        }
    }

    /// Whether the output has colour.
    pub(crate) fn colours(&self) -> bool {
        self.depth != Depth::None
    }

    /// The colour as the output has it. The default colour is no colour.
    fn colour(&self, colour: Colour) -> Option<Color> {
        match colour.at_depth(self.depth)? {
            Colour::Default => None,
            Colour::Ansi(index) => Some(ansi(index)),
            Colour::Indexed(index) => Some(Color::Indexed(index)),
            Colour::Rgb(r, g, b) => Some(Color::Rgb(r, g, b)),
        }
    }

    fn styled(&self, value: Value, as_background: bool) -> Style {
        let mut style = Style::new().add_modifier(modifiers(value.styles));
        if let Some(colour) = self.colour(value.colour) {
            style = if as_background {
                style.bg(colour)
            } else {
                style.fg(colour)
            };
        }
        style
    }

    /// The style of text that has the role `role`.
    pub(crate) fn text(&self, role: Role) -> Style {
        self.styled(self.theme.value(role), false)
    }

    /// The style of the text of less weight.
    pub(crate) fn dim(&self) -> Style {
        self.text(Role::TextDim)
    }

    /// The style of the role `background`, as a background.
    pub(crate) fn fill(&self, background: Role) -> Style {
        self.styled(self.theme.given(background), true)
    }

    /// The style of text with the role `text` on the role `background`.
    pub(crate) fn on(&self, text: Role, background: Role) -> Style {
        let fg = self.styled(self.theme.value_on(text, background), false);
        fg.patch(self.fill(background))
    }

    /// The selected row, or selected text: the roles `selection_background`
    /// and `selection_text`. With no colour it is reverse video.
    pub(crate) fn selected(&self) -> Style {
        if !self.colours() {
            return Style::new()
                .add_modifier(modifiers(self.theme.value(Role::SelectionText).styles))
                .add_modifier(Modifier::REVERSED);
        }
        self.on(Role::SelectionText, Role::SelectionBackground)
    }

    /// A match of a search: the roles `match_background` and
    /// `match_current_background`.
    pub(crate) fn found(&self, current: bool) -> Style {
        if !self.colours() {
            let style = Style::new().add_modifier(Modifier::REVERSED);
            return if current {
                style.add_modifier(Modifier::UNDERLINED)
            } else {
                style
            };
        }
        let role = if current {
            Role::MatchCurrentBackground
        } else {
            Role::MatchBackground
        };
        let sixteen = self.depth == Depth::Ansi16;
        if self.theme.name() == "terminal" || (self.theme.name() == "duet" && sixteen) {
            // The theme `terminal`, and the theme `duet` at 16 colours, draw
            // the text of a match in black.
            return self.fill(role).fg(Color::Black);
        }
        self.on(Role::Text, role)
    }

    /// The colour that terminal output asked for, at the depth of the output.
    pub(crate) fn output(&self, colour: TerminalColor) -> Option<Color> {
        self.colour(match colour {
            TerminalColor::Default => Colour::Default,
            TerminalColor::Indexed(index) => Colour::from_index(index),
            TerminalColor::Rgb(r, g, b) => Colour::Rgb(r, g, b),
            TerminalColor::Ansi(color) => Colour::Ansi(ansi_index(color)),
        })
    }
}

fn modifiers(styles: Styles) -> Modifier {
    let mut out = Modifier::empty();
    if styles.bold {
        out |= Modifier::BOLD;
    }
    if styles.dim {
        out |= Modifier::DIM;
    }
    if styles.italic {
        out |= Modifier::ITALIC;
    }
    if styles.underline {
        out |= Modifier::UNDERLINED;
    }
    if styles.reverse {
        out |= Modifier::REVERSED;
    }
    out
}

/// The Ratatui colour of the ANSI colour `index`.
fn ansi(index: u8) -> Color {
    match index {
        0 => Color::Black,
        1 => Color::Red,
        2 => Color::Green,
        3 => Color::Yellow,
        4 => Color::Blue,
        5 => Color::Magenta,
        6 => Color::Cyan,
        7 => Color::Gray,
        8 => Color::DarkGray,
        9 => Color::LightRed,
        10 => Color::LightGreen,
        11 => Color::LightYellow,
        12 => Color::LightBlue,
        13 => Color::LightMagenta,
        14 => Color::LightCyan,
        _ => Color::White,
    }
}

fn ansi_index(color: AnsiColor) -> u8 {
    match color {
        AnsiColor::Black => 0,
        AnsiColor::Red => 1,
        AnsiColor::Green => 2,
        AnsiColor::Yellow => 3,
        AnsiColor::Blue => 4,
        AnsiColor::Magenta => 5,
        AnsiColor::Cyan => 6,
        AnsiColor::White => 7,
        AnsiColor::BrightBlack => 8,
        AnsiColor::BrightRed => 9,
        AnsiColor::BrightGreen => 10,
        AnsiColor::BrightYellow => 11,
        AnsiColor::BrightBlue => 12,
        AnsiColor::BrightMagenta => 13,
        AnsiColor::BrightCyan => 14,
        AnsiColor::BrightWhite => 15,
    }
}

/// `style` as it shows `age` after its item came, in the theme of `state`.
/// The fade in of the `app-shell` capability: 150 ms in 3 steps, only with
/// `ui.animations` and at the colour depth `truecolor`.
pub fn fade(state: &State, style: Style, age: Duration) -> Style {
    Palette::of(state).faded(style, age)
}
