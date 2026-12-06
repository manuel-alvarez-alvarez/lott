//! Start probes of the terminal: queries, answers and timeout.
//!
//! Directly after `lott` takes the terminal, it writes the queries of the
//! probe table in order and waits at most [`PROBE_TIMEOUT`] (or until the
//! device attributes answer arrives).

use std::io::{self, Write};
use std::time::Duration;

/// The time limit for all start probes together.
pub const PROBE_TIMEOUT: Duration = Duration::from_millis(100);

/// Query support for the extended keyboard protocol (`CSI ? u`).
pub const QUERY_EXTENDED_KEYBOARD: &[u8] = b"\x1b[?u";
/// Query support for synchronized output (`CSI ? 2026 $ p`).
pub const QUERY_SYNC_OUTPUT: &[u8] = b"\x1b[?2026$p";
/// Query the terminal background colour (`OSC 11 ; ? ST`).
pub const QUERY_BACKGROUND: &[u8] = b"\x1b]11;?\x1b\\";
/// Query support for the program status protocol (`OSC 7501 ; ? ST`).
pub const QUERY_PROGRAM_STATUS: &[u8] = b"\x1b]7501;?\x1b\\";
/// Primary device attributes query (`CSI c`). Always written last.
pub const QUERY_DEVICE_ATTRIBUTES: &[u8] = b"\x1b[c";

/// An 8-bit RGB colour reported by the terminal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Rgb {
    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }
}

/// One decoded answer to a start probe.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProbeAnswer {
    /// `CSI ? <flags> u`
    ExtendedKeyboard(u32),
    /// `CSI ? 2026 ; <status> $ y`
    SynchronizedOutput(u32),
    /// `OSC 11 ; rgb:<r>/<g>/<b> (ST|BEL)`
    Background(Rgb),
    /// `OSC 7501 ; ? ... (ST|BEL)`
    ProgramStatus,
    /// `CSI ? <attributes> c`
    DeviceAttributes,
}

/// The results of the start probes.
///
/// The probes run once per run of `lott`. Task 11.1 reads `background` for
/// automatic theme selection, and task 11.2 reads `program_status` and
/// `answered_any` for program status and automatic hyperlinks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ProbeResults {
    /// Whether the terminal answered `CSI ? u` with `CSI ? <flags> u`.
    pub extended_keyboard: bool,
    /// Whether the terminal answered `CSI ? 2026 $ p` with status 1, 2 or 3.
    pub synchronized_output: bool,
    /// The background colour reported by `OSC 11 ; rgb:<r>/<g>/<b>`.
    pub background: Option<Rgb>,
    /// Whether the terminal answered `OSC 7501 ; ? ST`.
    pub program_status: bool,
    /// Whether the terminal answered the device attributes query `CSI c`.
    pub device_attributes: bool,
    /// Whether the terminal answered at least one of the start probes.
    pub answered_any: bool,
}

impl ProbeResults {
    /// Record one probe answer. Return `true` when the answer is device
    /// attributes and ends the probes.
    pub fn record(&mut self, answer: ProbeAnswer) -> bool {
        self.answered_any = true;
        match answer {
            ProbeAnswer::ExtendedKeyboard(_) => {
                self.extended_keyboard = true;
                false
            }
            ProbeAnswer::SynchronizedOutput(status) => {
                if matches!(status, 1..=3) {
                    self.synchronized_output = true;
                }
                false
            }
            ProbeAnswer::Background(rgb) => {
                self.background = Some(rgb);
                false
            }
            ProbeAnswer::ProgramStatus => {
                self.program_status = true;
                false
            }
            ProbeAnswer::DeviceAttributes => {
                self.device_attributes = true;
                true
            }
        }
    }
}

/// Write the start probe queries to `out`, in the order of the probe table.
///
/// Omits the program status query when `program_status` is `false`.
///
/// # Errors
///
/// Fails when writing or flushing `out` fails.
pub fn write_probe_queries(out: &mut impl Write, program_status: bool) -> io::Result<()> {
    out.write_all(QUERY_EXTENDED_KEYBOARD)?;
    out.write_all(QUERY_SYNC_OUTPUT)?;
    out.write_all(QUERY_BACKGROUND)?;
    if program_status {
        out.write_all(QUERY_PROGRAM_STATUS)?;
    }
    out.write_all(QUERY_DEVICE_ATTRIBUTES)?;
    out.flush()
}

/// Parse an XParseColor `r/g/b` hex triplet (1 to 4 hex digits per channel)
/// into an 8-bit [`Rgb`].
pub(crate) fn parse_rgb(spec: &str) -> Option<Rgb> {
    let mut parts = spec.split('/');
    let r = parse_channel(parts.next()?)?;
    let g = parse_channel(parts.next()?)?;
    let b = parse_channel(parts.next()?)?;
    if parts.next().is_some() {
        return None;
    }
    Some(Rgb::new(r, g, b))
}

fn parse_channel(hex: &str) -> Option<u8> {
    if !(1..=4).contains(&hex.len()) || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let value = u16::from_str_radix(hex, 16).ok()?;
    let scaled = match hex.len() {
        1 => (value << 4) | value,
        2 => value,
        3 => value >> 4,
        4 => value >> 8,
        _ => unreachable!(),
    };
    u8::try_from(scaled).ok()
}
