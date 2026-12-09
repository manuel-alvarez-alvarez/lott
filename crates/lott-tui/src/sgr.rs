//! The bytes of a frame. The Crossterm backend writes an ANSI colour as the
//! 256-colour sequence `CSI 38 ; 5 ; N m`. The theme `terminal` must write
//! the 16 ANSI colours with `CSI 30 m` to `CSI 37 m` and `CSI 90 m` to
//! `CSI 97 m`, so this module writes the cells.

use std::fmt::Write as _;

use ratatui::buffer::{Buffer, Cell};
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier};

/// The bytes that draw `cells` on a terminal that starts with no style.
pub(crate) fn encode<'a>(cells: impl Iterator<Item = (u16, u16, &'a Cell)>) -> Vec<u8> {
    let mut out = String::new();
    let mut at: Option<(u16, u16)> = None;
    let mut fg = Color::Reset;
    let mut bg = Color::Reset;
    let mut modifier = Modifier::empty();
    for (x, y, cell) in cells {
        if at != Some((x.wrapping_sub(1), y)) {
            let _ = write!(out, "\x1b[{};{}H", y + 1, x + 1);
        }
        at = Some((x, y));
        if cell.fg != fg || cell.bg != bg || cell.modifier != modifier {
            fg = cell.fg;
            bg = cell.bg;
            modifier = cell.modifier;
            style(&mut out, fg, bg, modifier);
        }
        out.push_str(cell.symbol());
    }
    if fg != Color::Reset || bg != Color::Reset || !modifier.is_empty() {
        out.push_str("\x1b[0m");
    }
    out.into_bytes()
}

/// The bytes of a whole buffer, as the first frame writes it.
pub fn encode_buffer(buffer: &Buffer) -> Vec<u8> {
    let blank = Buffer::empty(Rect::new(0, 0, buffer.area.width, buffer.area.height));
    encode(blank.diff(buffer).into_iter())
}

/// The lines of a whole buffer, one for each row. Each line starts and ends
/// with a reset, and it holds its cells with SGR sequences only, so a `cat` of
/// two frames shows them one after the other.
pub(crate) fn encode_lines(buffer: &Buffer) -> String {
    let mut out = String::new();
    for y in 0..buffer.area.height {
        out.push_str("\x1b[0m");
        let mut fg = Color::Reset;
        let mut bg = Color::Reset;
        let mut modifier = Modifier::empty();
        let mut covered = 0;
        for x in 0..buffer.area.width {
            if covered > 0 {
                covered -= 1;
                continue;
            }
            let cell = &buffer[(x, y)];
            if cell.fg != fg || cell.bg != bg || cell.modifier != modifier {
                fg = cell.fg;
                bg = cell.bg;
                modifier = cell.modifier;
                style(&mut out, fg, bg, modifier);
            }
            out.push_str(cell.symbol());
            covered = lott_core::safety::display_width(cell.symbol()).saturating_sub(1);
        }
        out.push_str("\x1b[0m\n");
    }
    out
}

fn style(out: &mut String, fg: Color, bg: Color, modifier: Modifier) {
    out.push_str("\x1b[0");
    for (flag, code) in [
        (Modifier::BOLD, 1),
        (Modifier::DIM, 2),
        (Modifier::ITALIC, 3),
        (Modifier::UNDERLINED, 4),
        (Modifier::SLOW_BLINK, 5),
        (Modifier::RAPID_BLINK, 6),
        (Modifier::REVERSED, 7),
        (Modifier::HIDDEN, 8),
        (Modifier::CROSSED_OUT, 9),
    ] {
        if modifier.contains(flag) {
            let _ = write!(out, ";{code}");
        }
    }
    colour(out, fg, 30);
    colour(out, bg, 40);
    out.push('m');
}

/// Write the parameters of `colour`. `base` is 30 for a foreground and 40 for
/// a background.
fn colour(out: &mut String, colour: Color, base: u8) {
    let ansi = |index: u8| {
        if index < 8 {
            base + index
        } else {
            base + 60 + (index - 8)
        }
    };
    let _ = match colour {
        Color::Reset => return,
        Color::Black => write!(out, ";{}", ansi(0)),
        Color::Red => write!(out, ";{}", ansi(1)),
        Color::Green => write!(out, ";{}", ansi(2)),
        Color::Yellow => write!(out, ";{}", ansi(3)),
        Color::Blue => write!(out, ";{}", ansi(4)),
        Color::Magenta => write!(out, ";{}", ansi(5)),
        Color::Cyan => write!(out, ";{}", ansi(6)),
        Color::Gray => write!(out, ";{}", ansi(7)),
        Color::DarkGray => write!(out, ";{}", ansi(8)),
        Color::LightRed => write!(out, ";{}", ansi(9)),
        Color::LightGreen => write!(out, ";{}", ansi(10)),
        Color::LightYellow => write!(out, ";{}", ansi(11)),
        Color::LightBlue => write!(out, ";{}", ansi(12)),
        Color::LightMagenta => write!(out, ";{}", ansi(13)),
        Color::LightCyan => write!(out, ";{}", ansi(14)),
        Color::White => write!(out, ";{}", ansi(15)),
        Color::Indexed(index) => write!(out, ";{};5;{index}", base + 8),
        Color::Rgb(r, g, b) => write!(out, ";{};2;{r};{g};{b}", base + 8),
    };
}
