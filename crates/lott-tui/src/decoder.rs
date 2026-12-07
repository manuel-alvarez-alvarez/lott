//! Raw terminal byte stream decoder.
//!
//! Decodes keys (legacy and Kitty extended keyboard protocol flag 1),
//! bracketed pastes, focus reports and start probe answers. Unknown escape
//! sequences are dropped as a whole so no byte reaches a text input or runs
//! an action.

use std::time::{Duration, Instant};

use lott_core::theme::Tone;
use lott_core::{Key, KeyCode, Modifiers, MouseEvent, MouseKind};

use crate::probe::{ProbeAnswer, parse_rgb};

/// How long a bare `ESC` waits for a following sequence byte before becoming
/// the key `esc`.
pub const ESC_TIMEOUT: Duration = Duration::from_millis(50);

/// Maximum CSI payload size before dropping as malformed.
const MAX_CSI_LEN: usize = 256;
/// Maximum OSC payload size before dropping as oversized.
const MAX_OSC_LEN: usize = 4096;
/// End marker of a bracketed paste (`CSI 201 ~`).
const PASTE_END: &[u8] = b"\x1b[201~";

/// One decoded item from the terminal input stream.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Decoded {
    Key(Key),
    Paste(String),
    Focus(bool),
    Mouse(MouseEvent),
    Probe(ProbeAnswer),
    /// `CSI ? 997 ; 1 n` (dark) or `CSI ? 997 ; 2 n` (light): the palette of
    /// the terminal changed, and mode 2031 is set.
    Palette(Tone),
}

/// Incremental state machine decoding bytes from a raw terminal.
#[derive(Debug, Default)]
pub struct Decoder {
    state: State,
}

#[derive(Debug, Default)]
enum State {
    #[default]
    Ground,
    Utf8 {
        buf: [u8; 4],
        len: usize,
        expected: usize,
        alt: bool,
    },
    Escape {
        since: Instant,
    },
    Ss3 {
        since: Instant,
    },
    Csi {
        buf: Vec<u8>,
    },
    MouseX10 {
        remaining: u8,
    },
    Osc {
        buf: Vec<u8>,
        saw_esc: bool,
        overflow: bool,
    },
    StringSeq {
        saw_esc: bool,
    },
    Paste {
        buf: Vec<u8>,
    },
}

impl Decoder {
    pub fn new() -> Self {
        Self::default()
    }

    /// Feed `bytes` received at `now`, appending decoded items to `out`.
    pub fn push(&mut self, bytes: &[u8], now: Instant, out: &mut Vec<Decoded>) {
        for &byte in bytes {
            self.step(byte, now, out);
        }
    }

    /// Remaining wait time until a pending `ESC` or `SS3` sequence expires, or
    /// `None` if nothing is waiting on a timer.
    pub fn timeout(&self, now: Instant) -> Option<Duration> {
        match self.state {
            State::Escape { since } | State::Ss3 { since } => {
                let deadline = since + ESC_TIMEOUT;
                Some(deadline.saturating_duration_since(now))
            }
            _ => None,
        }
    }

    /// Emit a pending `esc` key if [`ESC_TIMEOUT`] has elapsed by `now`.
    pub fn flush_timeout(&mut self, now: Instant, out: &mut Vec<Decoded>) {
        match self.state {
            State::Escape { since } if now.saturating_duration_since(since) >= ESC_TIMEOUT => {
                self.state = State::Ground;
                out.push(Decoded::Key(Key::plain(KeyCode::Esc)));
            }
            State::Ss3 { since } if now.saturating_duration_since(since) >= ESC_TIMEOUT => {
                // `ESC O` alone with no trailing key byte is `alt+shift+o`.
                self.state = State::Ground;
                out.push(Decoded::Key(Key::new(
                    Modifiers {
                        alt: true,
                        shift: true,
                        ctrl: false,
                    },
                    KeyCode::Char('o'),
                )));
            }
            _ => {}
        }
    }

    fn step(&mut self, byte: u8, now: Instant, out: &mut Vec<Decoded>) {
        let state = std::mem::take(&mut self.state);
        match state {
            State::Ground => self.ground(byte, now, out),
            State::Utf8 {
                mut buf,
                mut len,
                expected,
                alt,
            } => {
                if (byte & 0b1100_0000) == 0b1000_0000 {
                    buf[len] = byte;
                    len += 1;
                    if len == expected {
                        if let Ok(text) = std::str::from_utf8(&buf[..len])
                            && let Some(ch) = text.chars().next()
                            && !ch.is_control()
                        {
                            let modifiers = if alt { Modifiers::ALT } else { Modifiers::NONE };
                            out.push(Decoded::Key(Key::new(modifiers, KeyCode::Char(ch))));
                        }
                    } else {
                        self.state = State::Utf8 {
                            buf,
                            len,
                            expected,
                            alt,
                        };
                    }
                } else {
                    // Invalid UTF-8 continuation: drop partial bytes and re-process `byte`.
                    self.ground(byte, now, out);
                }
            }
            State::Escape { .. } => self.escape(byte, now, out),
            State::Ss3 { .. } => {
                if let Some(code) = ss3_code(byte) {
                    out.push(Decoded::Key(Key::plain(code)));
                }
                // Unknown SS3 final byte is dropped as a whole.
            }
            State::Csi { mut buf } => {
                if byte == 0x1b {
                    // Interrupted CSI: drop it and start fresh ESC.
                    self.state = State::Escape { since: now };
                } else if (0x40..=0x7e).contains(&byte) {
                    self.finish_csi(&buf, byte, out);
                } else if (0x20..=0x3f).contains(&byte) && buf.len() < MAX_CSI_LEN {
                    buf.push(byte);
                    self.state = State::Csi { buf };
                }
                // Unexpected control byte inside CSI: drop and return to Ground.
            }
            State::MouseX10 { remaining } => {
                if remaining > 1 {
                    self.state = State::MouseX10 {
                        remaining: remaining - 1,
                    };
                }
            }
            State::Osc {
                mut buf,
                saw_esc,
                overflow,
            } => {
                if byte == 0x07 {
                    if !overflow && let Some(item) = decode_osc(&buf) {
                        out.push(item);
                    }
                } else if saw_esc {
                    if byte == b'\\' {
                        if !overflow && let Some(item) = decode_osc(&buf) {
                            out.push(item);
                        }
                    } else {
                        // Malformed ESC inside OSC: drop OSC and handle ESC + byte.
                        self.escape(byte, now, out);
                    }
                } else if byte == 0x1b {
                    self.state = State::Osc {
                        buf,
                        saw_esc: true,
                        overflow,
                    };
                } else {
                    let overflow = overflow || buf.len() >= MAX_OSC_LEN;
                    if !overflow {
                        buf.push(byte);
                    }
                    self.state = State::Osc {
                        buf,
                        saw_esc: false,
                        overflow,
                    };
                }
            }
            State::StringSeq { saw_esc } => {
                if saw_esc && byte == b'\\' {
                    // Terminated DCS/SOS/PM/APC: drop as a whole.
                } else {
                    self.state = State::StringSeq {
                        saw_esc: byte == 0x1b,
                    };
                }
            }
            State::Paste { mut buf } => {
                buf.push(byte);
                if buf.ends_with(PASTE_END) {
                    buf.truncate(buf.len() - PASTE_END.len());
                    let text = String::from_utf8_lossy(&buf).into_owned();
                    out.push(Decoded::Paste(text));
                } else {
                    self.state = State::Paste { buf };
                }
            }
        }
    }

    fn ground(&mut self, byte: u8, now: Instant, out: &mut Vec<Decoded>) {
        match byte {
            0x1b => self.state = State::Escape { since: now },
            b if b >= 0x80 => self.start_utf8(b, false),
            b => {
                if let Some(key) = legacy_byte(b, false) {
                    out.push(Decoded::Key(key));
                }
            }
        }
    }

    fn escape(&mut self, byte: u8, now: Instant, out: &mut Vec<Decoded>) {
        match byte {
            b'[' => self.state = State::Csi { buf: Vec::new() },
            b']' => {
                self.state = State::Osc {
                    buf: Vec::new(),
                    saw_esc: false,
                    overflow: false,
                };
            }
            b'O' => self.state = State::Ss3 { since: now },
            b'P' | b'X' | b'^' | b'_' => self.state = State::StringSeq { saw_esc: false },
            0x1b => {
                out.push(Decoded::Key(Key::plain(KeyCode::Esc)));
                self.state = State::Escape { since: now };
            }
            b if b >= 0x80 => self.start_utf8(b, true),
            b => {
                if let Some(key) = legacy_byte(b, true) {
                    out.push(Decoded::Key(key));
                }
            }
        }
    }

    fn start_utf8(&mut self, lead: u8, alt: bool) {
        let expected = if (lead & 0b1110_0000) == 0b1100_0000 {
            2
        } else if (lead & 0b1111_0000) == 0b1110_0000 {
            3
        } else if (lead & 0b1111_1000) == 0b1111_0000 {
            4
        } else {
            return;
        };
        let mut buf = [0u8; 4];
        buf[0] = lead;
        self.state = State::Utf8 {
            buf,
            len: 1,
            expected,
            alt,
        };
    }

    fn finish_csi(&mut self, params: &[u8], final_byte: u8, out: &mut Vec<Decoded>) {
        // Bracketed paste start (`CSI 200 ~`).
        if params == b"200" && final_byte == b'~' {
            self.state = State::Paste { buf: Vec::new() };
            return;
        }
        // X10 mouse event (`CSI M` followed by 3 raw bytes): drop all 3 bytes.
        if params.is_empty() && final_byte == b'M' {
            self.state = State::MouseX10 { remaining: 3 };
            return;
        }
        if let Some(item) = decode_csi(params, final_byte) {
            out.push(item);
        }
    }
}

fn legacy_byte(byte: u8, alt: bool) -> Option<Key> {
    let base = if alt { Modifiers::ALT } else { Modifiers::NONE };
    match byte {
        0x08 => Some(Key::new(
            Modifiers { ctrl: true, ..base },
            KeyCode::Char('h'),
        )),
        0x09 => Some(Key::new(base, KeyCode::Tab)),
        0x0a => Some(Key::new(
            Modifiers { ctrl: true, ..base },
            KeyCode::Char('j'),
        )),
        0x0d => Some(Key::new(base, KeyCode::Enter)),
        0x01..=0x1a => {
            let ch = (byte + b'a' - 1) as char;
            Some(Key::new(
                Modifiers { ctrl: true, ..base },
                KeyCode::Char(ch),
            ))
        }
        0x1f => Some(Key::new(
            Modifiers { ctrl: true, ..base },
            KeyCode::Char('_'),
        )),
        0x7f => Some(Key::new(base, KeyCode::Backspace)),
        0x20..=0x7e => {
            let ch = byte as char;
            Some(Key::new(base, KeyCode::Char(ch)))
        }
        _ => None,
    }
}

fn ss3_code(byte: u8) -> Option<KeyCode> {
    match byte {
        b'A' => Some(KeyCode::Up),
        b'B' => Some(KeyCode::Down),
        b'C' => Some(KeyCode::Right),
        b'D' => Some(KeyCode::Left),
        b'H' => Some(KeyCode::Home),
        b'F' => Some(KeyCode::End),
        b'P' => Some(KeyCode::F(1)),
        b'Q' => Some(KeyCode::F(2)),
        b'R' => Some(KeyCode::F(3)),
        b'S' => Some(KeyCode::F(4)),
        _ => None,
    }
}

fn decode_csi(params: &[u8], final_byte: u8) -> Option<Decoded> {
    let text = std::str::from_utf8(params).ok()?;

    // Focus reports (`CSI I` and `CSI O`).
    if text.is_empty() {
        match final_byte {
            b'I' => return Some(Decoded::Focus(true)),
            b'O' => return Some(Decoded::Focus(false)),
            b'Z' => return Some(Decoded::Key(Key::new(Modifiers::SHIFT, KeyCode::Tab))),
            _ => {}
        }
    }

    // SGR mouse events (`CSI < <button> ; <column> ; <row> M/m`).
    if let Some(rest) = text.strip_prefix('<')
        && matches!(final_byte, b'M' | b'm')
    {
        return decode_mouse(rest, final_byte == b'm').map(Decoded::Mouse);
    }

    // Probe answers with leading `?`.
    if let Some(rest) = text.strip_prefix('?') {
        return decode_csi_private(rest, final_byte);
    }

    // Secondary device attributes (`CSI > ... c`) or other private prefixes: drop.
    if text.starts_with(['>', '=', '<']) {
        return None;
    }

    // Kitty extended keyboard protocol (`CSI <code> [; <mods>] u`).
    if final_byte == b'u' {
        return decode_csi_u(text).map(Decoded::Key);
    }

    decode_csi_key(text, final_byte).map(Decoded::Key)
}

/// The mouse event of the SGR parameters `button ; column ; row`. An event
/// with the Shift key is for the selection of the terminal, and a button
/// other than the left button and the wheel does nothing: both give `None`.
fn decode_mouse(params: &str, release: bool) -> Option<MouseEvent> {
    let mut fields = params.split(';').map(|field| field.parse::<u16>().ok());
    let button = fields.next()??;
    let column = fields.next()??.checked_sub(1)?;
    let row = fields.next()??.checked_sub(1)?;
    if fields.next().is_some() || button & 4 != 0 {
        return None;
    }
    let kind = if button & 64 != 0 {
        match button & 3 {
            0 => MouseKind::WheelUp,
            1 => MouseKind::WheelDown,
            _ => return None,
        }
    } else if button & 3 != 0 {
        return None;
    } else if release {
        MouseKind::Up
    } else if button & 32 != 0 {
        MouseKind::Drag
    } else {
        MouseKind::Down
    };
    Some(MouseEvent { kind, column, row })
}

fn decode_csi_private(rest: &str, final_byte: u8) -> Option<Decoded> {
    match final_byte {
        // Extended keyboard query response: `CSI ? <flags> u`
        b'u' => {
            let flags = rest.parse::<u32>().ok()?;
            Some(Decoded::Probe(ProbeAnswer::ExtendedKeyboard(flags)))
        }
        // DECRPM synchronized output response: `CSI ? 2026 ; <n> $ y`
        b'y' => {
            let body = rest.strip_suffix('$')?;
            let (mode, status) = body.split_once(';')?;
            if mode == "2026" {
                let status = status.parse::<u32>().ok()?;
                Some(Decoded::Probe(ProbeAnswer::SynchronizedOutput(status)))
            } else {
                None
            }
        }
        // Palette report: `CSI ? 997 ; <1 dark | 2 light> n`
        b'n' => match rest {
            "997;1" => Some(Decoded::Palette(Tone::Dark)),
            "997;2" => Some(Decoded::Palette(Tone::Light)),
            _ => None,
        },
        // Primary device attributes: `CSI ? <attributes> c`
        b'c' => {
            if rest.bytes().all(|b| b.is_ascii_digit() || b == b';') {
                Some(Decoded::Probe(ProbeAnswer::DeviceAttributes))
            } else {
                None
            }
        }
        _ => None,
    }
}

fn decode_csi_u(text: &str) -> Option<Key> {
    let mut parts = text.split(';');
    let code_field = parts.next()?;
    let mods_field = parts.next();
    if parts.next().is_some() {
        return None;
    }
    let cp_str = code_field.split(':').next()?;
    let cp = cp_str.parse::<u32>().ok()?;
    let mut modifiers = parse_csi_modifiers(mods_field)?;

    let code = match cp {
        9 => KeyCode::Tab,
        13 => KeyCode::Enter,
        27 => KeyCode::Esc,
        32 => KeyCode::Space,
        127 => KeyCode::Backspace,
        _ => {
            let ch = char::from_u32(cp)?;
            if ch.is_control() {
                return None;
            }
            if !ch.is_alphabetic() {
                modifiers.shift = false;
            }
            KeyCode::Char(ch)
        }
    };
    Some(Key::new(modifiers, code))
}

fn decode_csi_key(text: &str, final_byte: u8) -> Option<Key> {
    if final_byte == b'~' {
        let mut parts = text.split(';');
        let num = parts.next()?.parse::<u32>().ok()?;
        let mods_field = parts.next();
        if parts.next().is_some() {
            return None;
        }
        let modifiers = parse_csi_modifiers(mods_field)?;
        let code = match num {
            1 | 7 => KeyCode::Home,
            2 => KeyCode::Insert,
            3 => KeyCode::Delete,
            4 | 8 => KeyCode::End,
            5 => KeyCode::PageUp,
            6 => KeyCode::PageDown,
            11 => KeyCode::F(1),
            12 => KeyCode::F(2),
            13 => KeyCode::F(3),
            14 => KeyCode::F(4),
            15 => KeyCode::F(5),
            17 => KeyCode::F(6),
            18 => KeyCode::F(7),
            19 => KeyCode::F(8),
            20 => KeyCode::F(9),
            21 => KeyCode::F(10),
            23 => KeyCode::F(11),
            24 => KeyCode::F(12),
            _ => return None,
        };
        return Some(Key::new(modifiers, code));
    }

    let code = match final_byte {
        b'A' => KeyCode::Up,
        b'B' => KeyCode::Down,
        b'C' => KeyCode::Right,
        b'D' => KeyCode::Left,
        b'H' => KeyCode::Home,
        b'F' => KeyCode::End,
        b'P' => KeyCode::F(1),
        b'Q' => KeyCode::F(2),
        b'R' => KeyCode::F(3),
        b'S' => KeyCode::F(4),
        _ => return None,
    };

    let modifiers = if text.is_empty() {
        Modifiers::NONE
    } else {
        let (first, mods_field) = text.split_once(';')?;
        if first != "1" || mods_field.contains(';') {
            return None;
        }
        parse_csi_modifiers(Some(mods_field))?
    };
    Some(Key::new(modifiers, code))
}

/// Parse CSI modifier field `<mods>[:<event_type>]`.
/// Returns `None` for release events (`:3`) or unsupported modifiers.
fn parse_csi_modifiers(field: Option<&str>) -> Option<Modifiers> {
    let Some(field) = field else {
        return Some(Modifiers::NONE);
    };
    let mut sub = field.split(':');
    let mods = sub.next()?.parse::<u32>().ok()?;
    if let Some(event_type) = sub.next() {
        let kind = event_type.parse::<u32>().ok()?;
        // 1 = press, 2 = repeat, 3 = release.
        if kind == 3 {
            return None;
        }
    }
    if sub.next().is_some() || mods == 0 {
        return None;
    }
    let bits = mods - 1;
    // Ignore CapsLock (64) and NumLock (128).
    let active = bits & !(64 | 128);
    // Reject Super/Hyper/Meta bits that `lott` does not model.
    if active & !0b111 != 0 {
        return None;
    }
    Some(Modifiers {
        shift: active & 1 != 0,
        alt: active & 2 != 0,
        ctrl: active & 4 != 0,
    })
}

fn decode_osc(payload: &[u8]) -> Option<Decoded> {
    let text = std::str::from_utf8(payload).ok()?;
    if let Some(rgb) = text.strip_prefix("11;rgb:") {
        return parse_rgb(rgb).map(|c| Decoded::Probe(ProbeAnswer::Background(c)));
    }
    if text.starts_with("7501;?") {
        return Some(Decoded::Probe(ProbeAnswer::ProgramStatus));
    }
    None
}
