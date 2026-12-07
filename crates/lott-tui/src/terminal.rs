//! The ownership of the terminal: take it, enable features, suspend and give it back.

use std::io::{self, IsTerminal, Write};
use std::mem::ManuallyDrop;
use std::panic;
use std::sync::Once;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use lott_core::composer::CursorShape;
use lott_core::settings::Mouse;
use ratatui::Terminal;
use ratatui::crossterm::terminal::{disable_raw_mode, enable_raw_mode};

use crate::DefaultTerminal;
use crate::links::LinkBackend;
use signal_hook::consts::SIGTSTP;

use crate::probe::ProbeResults;

const ENTER_ALTERNATE_SCREEN: &[u8] = b"\x1b[?1049h";
const LEAVE_ALTERNATE_SCREEN: &[u8] = b"\x1b[?1049l";
const SHOW_CURSOR: &[u8] = b"\x1b[?25h";
const ENABLE_EXTENDED_KEYBOARD: &[u8] = b"\x1b[>1u";
const DISABLE_EXTENDED_KEYBOARD: &[u8] = b"\x1b[<u";
const ENABLE_BRACKETED_PASTE: &[u8] = b"\x1b[?2004h";
const DISABLE_BRACKETED_PASTE: &[u8] = b"\x1b[?2004l";
const ENABLE_FOCUS_REPORTING: &[u8] = b"\x1b[?1004h";
const DISABLE_FOCUS_REPORTING: &[u8] = b"\x1b[?1004l";
const ENABLE_PALETTE_NOTIFICATIONS: &[u8] = b"\x1b[?2031h";
const DISABLE_PALETTE_NOTIFICATIONS: &[u8] = b"\x1b[?2031l";
const BEGIN_SYNC_OUTPUT: &[u8] = b"\x1b[?2026h";
const END_SYNC_OUTPUT: &[u8] = b"\x1b[?2026l";
/// The steady block cursor: `CSI 2 SP q`.
const CURSOR_BLOCK: &[u8] = b"\x1b[2 q";
/// The steady bar cursor: `CSI 6 SP q`.
const CURSOR_BAR: &[u8] = b"\x1b[6 q";
/// The default cursor shape of the terminal: `CSI 0 SP q`.
const CURSOR_DEFAULT: &[u8] = b"\x1b[0 q";

const MODE_RAW: u32 = 1 << 0;
const MODE_ALTERNATE_SCREEN: u32 = 1 << 1;
const MODE_EXTENDED_KEYBOARD: u32 = 1 << 2;
const MODE_BRACKETED_PASTE: u32 = 1 << 3;
const MODE_FOCUS_REPORTING: u32 = 1 << 4;
const MODE_SYNC_OPEN: u32 = 1 << 5;
const MODE_CURSOR_SHAPE: u32 = 1 << 6;
const MODE_MOUSE_DRAG: u32 = 1 << 7;
const MODE_MOUSE_WHEEL: u32 = 1 << 8;
const MODE_MOUSE_SGR: u32 = 1 << 9;
const MODE_TITLE: u32 = 1 << 10;
const MODE_PROGRESS: u32 = 1 << 11;
const MODE_PROGRAM_STATUS: u32 = 1 << 12;
const MODE_PALETTE_NOTIFICATIONS: u32 = 1 << 13;

const ENABLE_MOUSE_DRAG: &[u8] = b"\x1b[?1002h";
const DISABLE_MOUSE_DRAG: &[u8] = b"\x1b[?1002l";
const ENABLE_MOUSE_WHEEL: &[u8] = b"\x1b[?1000h";
const DISABLE_MOUSE_WHEEL: &[u8] = b"\x1b[?1000l";
const ENABLE_MOUSE_SGR: &[u8] = b"\x1b[?1006h";
const DISABLE_MOUSE_SGR: &[u8] = b"\x1b[?1006l";
const SAVE_TITLE: &[u8] = b"\x1b[22;2t";
const RESTORE_TITLE: &[u8] = b"\x1b[23;2t";
const PROGRESS_CLEAR: &str = "9;4;0";
const PROGRAM_STATUS_CLEAR: &str = "7501;state=clear:app=lott";

/// Whether the OSC sequences of the restore need the tmux wrap.
static TMUX: AtomicBool = AtomicBool::new(false);

/// Active terminal changes made by this process. `restore` undoes only the
/// bits that are set, so `lott` never undoes a change that it did not make.
static ACTIVE_MODES: AtomicU32 = AtomicU32::new(0);

/// Check that standard input and standard output are terminals.
///
/// # Errors
///
/// Fails when standard input or standard output is not a terminal.
pub fn require_terminal() -> io::Result<()> {
    if io::stdin().is_terminal() && io::stdout().is_terminal() {
        Ok(())
    } else {
        Err(io::Error::other(
            "standard input and standard output must be a terminal",
        ))
    }
}

/// Run `body` on the alternate screen in raw mode.
///
/// The terminal is restored when `body` returns and when it panics. After a
/// panic, the error message comes after the restore.
///
/// # Errors
///
/// Fails when the terminal cannot be taken, and when `body` fails.
pub fn with_terminal<T>(body: impl FnOnce(&mut DefaultTerminal) -> io::Result<T>) -> io::Result<T> {
    restore_on_panic();
    // `restore` does all the work of the drop of a Ratatui terminal. That drop
    // also panics when the terminal is gone, so it must not run.
    let result = take().and_then(|terminal| body(&mut ManuallyDrop::new(terminal)));
    restore();
    result
}

fn take() -> io::Result<DefaultTerminal> {
    take_raw_and_screen()?;
    Terminal::new(LinkBackend::new())
}

fn take_raw_and_screen() -> io::Result<()> {
    enable_raw_mode()?;
    ACTIVE_MODES.fetch_or(MODE_RAW, Ordering::SeqCst);
    let mut out = io::stdout().lock();
    out.write_all(ENTER_ALTERNATE_SCREEN)?;
    out.flush()?;
    ACTIVE_MODES.fetch_or(MODE_ALTERNATE_SCREEN, Ordering::SeqCst);
    Ok(())
}

/// Turn on bracketed paste, focus reporting, palette notifications and (when supported) the extended
/// keyboard protocol flag 1.
///
/// # Errors
///
/// Fails when writing to standard output fails.
pub fn enable_modes(probes: &ProbeResults) -> io::Result<()> {
    let mut out = io::stdout().lock();
    out.write_all(ENABLE_BRACKETED_PASTE)?;
    ACTIVE_MODES.fetch_or(MODE_BRACKETED_PASTE, Ordering::SeqCst);
    out.write_all(ENABLE_FOCUS_REPORTING)?;
    ACTIVE_MODES.fetch_or(MODE_FOCUS_REPORTING, Ordering::SeqCst);
    // A terminal that does not know mode 2031 ignores it and sends no report.
    out.write_all(ENABLE_PALETTE_NOTIFICATIONS)?;
    ACTIVE_MODES.fetch_or(MODE_PALETTE_NOTIFICATIONS, Ordering::SeqCst);
    if probes.extended_keyboard {
        out.write_all(ENABLE_EXTENDED_KEYBOARD)?;
        ACTIVE_MODES.fetch_or(MODE_EXTENDED_KEYBOARD, Ordering::SeqCst);
    }
    out.flush()
}

/// Ask the terminal for the mouse events of `mouse`: button, drag and wheel
/// events with `on`, button and wheel events with `wheel`, and none with `off`.
///
/// # Errors
///
/// Fails when writing to standard output fails.
pub fn enable_mouse(mouse: Mouse) -> io::Result<()> {
    let mut out = io::stdout().lock();
    match mouse {
        Mouse::Off => return Ok(()),
        Mouse::On => {
            out.write_all(ENABLE_MOUSE_DRAG)?;
            ACTIVE_MODES.fetch_or(MODE_MOUSE_DRAG, Ordering::SeqCst);
        }
        Mouse::Wheel => {
            out.write_all(ENABLE_MOUSE_WHEEL)?;
            ACTIVE_MODES.fetch_or(MODE_MOUSE_WHEEL, Ordering::SeqCst);
        }
    }
    out.write_all(ENABLE_MOUSE_SGR)?;
    ACTIVE_MODES.fetch_or(MODE_MOUSE_SGR, Ordering::SeqCst);
    out.flush()
}

/// Tell the restore whether the OSC sequences need the tmux wrap.
pub(crate) fn set_tmux(tmux: bool) {
    TMUX.store(tmux, Ordering::SeqCst);
}

/// Write `OSC <body> ST`, wrapped for tmux when `tmux` is true.
pub(crate) fn write_osc(out: &mut impl Write, body: &str, tmux: bool) -> io::Result<()> {
    if tmux {
        write!(out, "\x1bPtmux;\x1b\x1b]{body}\x1b\x1b\\\x1b\\")
    } else {
        write!(out, "\x1b]{body}\x1b\\")
    }
}

/// Save the title of the terminal, so the restore can give it back.
pub(crate) fn save_title(out: &mut impl Write) -> io::Result<()> {
    ACTIVE_MODES.fetch_or(MODE_TITLE, Ordering::SeqCst);
    out.write_all(SAVE_TITLE)
}

/// Note that `OSC 9 ; 4 ; 3` is on the terminal, or that the restore has
/// nothing to clear.
pub(crate) fn note_progress(on: bool) {
    note_mode(MODE_PROGRESS, on);
}

/// Note that a program status report is on the terminal.
pub(crate) fn note_program_status(on: bool) {
    note_mode(MODE_PROGRAM_STATUS, on);
}

fn note_mode(bit: u32, on: bool) {
    if on {
        ACTIVE_MODES.fetch_or(bit, Ordering::SeqCst);
    } else {
        ACTIVE_MODES.fetch_and(!bit, Ordering::SeqCst);
    }
}

/// Begin synchronized output (`CSI ? 2026 h`) for one frame.
pub(crate) fn begin_sync(out: &mut impl Write) -> io::Result<()> {
    ACTIVE_MODES.fetch_or(MODE_SYNC_OPEN, Ordering::SeqCst);
    out.write_all(BEGIN_SYNC_OUTPUT)
}

/// End synchronized output (`CSI ? 2026 l`) for one frame and flush.
pub(crate) fn end_sync(out: &mut impl Write) -> io::Result<()> {
    let result = out.write_all(END_SYNC_OUTPUT).and_then(|()| out.flush());
    ACTIVE_MODES.fetch_and(!MODE_SYNC_OPEN, Ordering::SeqCst);
    result
}

/// The cursor shape that `lott` gave the terminal. The `vim-mode`
/// capability owns the shape.
#[derive(Debug, Default)]
pub struct CursorShaper {
    shown: Option<CursorShape>,
}

impl CursorShaper {
    /// Write the sequence of `wanted` when it is not the shape on the
    /// terminal. `None` gives the terminal its default shape back, when
    /// `lott` changed it.
    ///
    /// # Errors
    ///
    /// Fails when the write fails.
    pub fn update(&mut self, out: &mut impl Write, wanted: Option<CursorShape>) -> io::Result<()> {
        if wanted == self.shown {
            return Ok(());
        }
        match wanted {
            Some(shape) => {
                ACTIVE_MODES.fetch_or(MODE_CURSOR_SHAPE, Ordering::SeqCst);
                out.write_all(match shape {
                    CursorShape::Bar => CURSOR_BAR,
                    CursorShape::Block => CURSOR_BLOCK,
                })?;
            }
            None => {
                out.write_all(CURSOR_DEFAULT)?;
                ACTIVE_MODES.fetch_and(!MODE_CURSOR_SHAPE, Ordering::SeqCst);
            }
        }
        self.shown = wanted;
        out.flush()
    }

    /// Forget the shape after a restore of the terminal, so that the next
    /// update writes it again.
    pub fn forget(&mut self) {
        self.shown = None;
    }
}

/// Run `body` with the terminal of the screen reader mode: raw mode on the
/// primary screen, and bracketed paste when `paste`. With no `paste`, `lott`
/// writes no escape sequence.
///
/// The terminal is restored when `body` returns and when it panics.
///
/// # Errors
///
/// Fails when the terminal cannot be taken, and when `body` fails.
pub(crate) fn with_reader_terminal<T>(
    paste: bool,
    body: impl FnOnce() -> io::Result<T>,
) -> io::Result<T> {
    restore_on_panic();
    let result = take_reader(paste).and_then(|()| body());
    restore();
    result
}

/// Take the terminal of the screen reader mode again after [`release`].
pub(crate) fn take_reader(paste: bool) -> io::Result<()> {
    enable_raw_mode()?;
    ACTIVE_MODES.fetch_or(MODE_RAW, Ordering::SeqCst);
    if paste {
        let mut out = io::stdout().lock();
        out.write_all(ENABLE_BRACKETED_PASTE)?;
        out.flush()?;
        ACTIVE_MODES.fetch_or(MODE_BRACKETED_PASTE, Ordering::SeqCst);
    }
    Ok(())
}

/// Give the terminal of the screen reader mode back, stop `lott` with
/// `SIGTSTP`, and after `SIGCONT` take the terminal again.
pub(crate) fn suspend_reader(
    paste: bool,
    pause_input: impl FnOnce(),
    resume_input: impl FnOnce(),
) -> io::Result<()> {
    release(pause_input);
    let stop = signal_hook::low_level::raise(SIGTSTP);
    take_reader(paste)?;
    resume_input();
    stop
}

/// Restore the terminal, stop `lott` with `SIGTSTP`, and after `SIGCONT` take
/// the terminal again with the cached `probes` (without probing again).
pub(crate) fn suspend(
    terminal: &mut DefaultTerminal,
    probes: &ProbeResults,
    mouse: Mouse,
    pause_input: impl FnOnce(),
    resume_input: impl FnOnce(),
) -> io::Result<()> {
    release(pause_input);
    let stop = signal_hook::low_level::raise(SIGTSTP);
    retake(terminal, probes, mouse, resume_input)?;
    stop
}

/// Pause the input and give the terminal back: the primary screen, the
/// cursor, the modes and the earlier input mode.
pub(crate) fn release(pause_input: impl FnOnce()) {
    pause_input();
    restore();
}

/// Take the terminal again after [`release`]: raw mode, the full screen and
/// the modes of the cached `probes`. Force a full redraw of all cells.
pub(crate) fn retake(
    terminal: &mut DefaultTerminal,
    probes: &ProbeResults,
    mouse: Mouse,
    resume_input: impl FnOnce(),
) -> io::Result<()> {
    take_raw_and_screen()?;
    enable_modes(probes)?;
    enable_mouse(mouse)?;
    crate::clear_for_redraw(terminal)?;
    resume_input();
    Ok(())
}

/// Give the primary screen, the cursor, the terminal modes and the earlier
/// input mode back. Undoes only changes recorded in [`ACTIVE_MODES`].
fn restore() {
    let modes = ACTIVE_MODES.swap(0, Ordering::SeqCst);
    if modes == 0 {
        return;
    }
    // Each step runs, also after an error. A terminal that is gone cannot be
    // restored, and the error must not hide the result of the run.
    let mut out = io::stdout().lock();
    if modes & MODE_SYNC_OPEN != 0 {
        let _ = out.write_all(END_SYNC_OUTPUT);
    }
    let tmux = TMUX.load(Ordering::SeqCst);
    if modes & MODE_PROGRAM_STATUS != 0 {
        let _ = write_osc(&mut out, PROGRAM_STATUS_CLEAR, tmux);
    }
    if modes & MODE_PROGRESS != 0 {
        let _ = write_osc(&mut out, PROGRESS_CLEAR, tmux);
    }
    if modes & MODE_EXTENDED_KEYBOARD != 0 {
        let _ = out.write_all(DISABLE_EXTENDED_KEYBOARD);
    }
    if modes & MODE_BRACKETED_PASTE != 0 {
        let _ = out.write_all(DISABLE_BRACKETED_PASTE);
    }
    if modes & MODE_FOCUS_REPORTING != 0 {
        let _ = out.write_all(DISABLE_FOCUS_REPORTING);
    }
    if modes & MODE_PALETTE_NOTIFICATIONS != 0 {
        let _ = out.write_all(DISABLE_PALETTE_NOTIFICATIONS);
    }
    if modes & MODE_MOUSE_SGR != 0 {
        let _ = out.write_all(DISABLE_MOUSE_SGR);
    }
    if modes & MODE_MOUSE_DRAG != 0 {
        let _ = out.write_all(DISABLE_MOUSE_DRAG);
    }
    if modes & MODE_MOUSE_WHEEL != 0 {
        let _ = out.write_all(DISABLE_MOUSE_WHEEL);
    }
    if modes & MODE_TITLE != 0 {
        let _ = out.write_all(RESTORE_TITLE);
    }
    if modes & MODE_CURSOR_SHAPE != 0 {
        let _ = out.write_all(CURSOR_DEFAULT);
    }
    if modes & MODE_ALTERNATE_SCREEN != 0 {
        let _ = out.write_all(LEAVE_ALTERNATE_SCREEN);
        let _ = out.write_all(SHOW_CURSOR);
    }
    let _ = out.flush();
    drop(out);
    if modes & MODE_RAW != 0 {
        let _ = disable_raw_mode();
    }
}

fn restore_on_panic() {
    static HOOK: Once = Once::new();
    HOOK.call_once(|| {
        let report = panic::take_hook();
        panic::set_hook(Box::new(move |info| {
            restore();
            report(info);
        }));
    });
}

/// Maximum payload bytes accepted by the terminal OSC 52 clipboard.
pub(crate) const OSC52_MAX_BYTES: usize = 100_000;

/// Failure writing text via the OSC 52 terminal clipboard sequence.
pub(crate) enum Osc52Error {
    TooLarge,
    Io,
}

/// Write `text` to the terminal clipboard using `OSC 52 ; c ; <base64> ST`,
/// wrapped for tmux passthrough when `tmux` is `true`.
pub(crate) fn write_osc52(out: &mut impl Write, text: &str, tmux: bool) -> Result<(), Osc52Error> {
    if text.len() > OSC52_MAX_BYTES {
        return Err(Osc52Error::TooLarge);
    }
    let encoded = encode_base64(text.as_bytes());
    let written = if tmux {
        write!(out, "\x1bPtmux;\x1b\x1b]52;c;{encoded}\x1b\x1b\\\x1b\\")
    } else {
        write!(out, "\x1b]52;c;{encoded}\x1b\\")
    };
    written
        .and_then(|()| out.flush())
        .map_err(|_| Osc52Error::Io)
}

fn encode_base64(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = u32::from(chunk[0]);
        let b1 = u32::from(*chunk.get(1).unwrap_or(&0));
        let b2 = u32::from(*chunk.get(2).unwrap_or(&0));
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((triple >> 18) & 0x3F) as usize] as char);
        out.push(TABLE[((triple >> 12) & 0x3F) as usize] as char);
        if chunk.len() > 1 {
            out.push(TABLE[((triple >> 6) & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(TABLE[(triple & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}
