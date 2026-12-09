//! Probe parsing, input decoding and cursor placement tests for
//! `terminal-integration`.

use std::time::{Duration, Instant};

use lott_core::theme::Tone;
use lott_core::{Event, Key, KeyCode, Modifiers, State};
use lott_tui::{
    Decoded, Decoder, ESC_TIMEOUT, ProbeAnswer, ProbeResults, Rgb, write_probe_queries,
};
use ratatui::Terminal;
use ratatui::backend::{Backend, TestBackend};
use ratatui::layout::Position;

fn decode_all(bytes: &[u8]) -> Vec<Decoded> {
    let mut decoder = Decoder::new();
    let mut out = Vec::new();
    decoder.push(bytes, Instant::now(), &mut out);
    out
}

#[test]
fn probe_queries_are_written_in_order_and_skip_program_status_when_disabled() {
    let mut all = Vec::new();
    write_probe_queries(&mut all, true).unwrap();
    assert_eq!(
        all,
        b"\x1b[?u\x1b[?2026$p\x1b]11;?\x1b\\\x1b]7501;?\x1b\\\x1b[c"
    );

    let mut without_status = Vec::new();
    write_probe_queries(&mut without_status, false).unwrap();
    assert_eq!(without_status, b"\x1b[?u\x1b[?2026$p\x1b]11;?\x1b\\\x1b[c");
}

// Scenario: terminal-integration > Form of the sequences > Answer that ends with a bell
#[test]
fn background_answer_ending_with_bell_reads_white() {
    let decoded = decode_all(b"\x1b]11;rgb:ffff/ffff/ffff\x07");
    let mut results = ProbeResults::default();
    for item in decoded {
        if let Decoded::Probe(answer) = item {
            results.record(answer);
        }
    }

    assert_eq!(results.background, Some(Rgb::new(255, 255, 255)));
    assert!(results.answered_any);
}

#[test]
fn all_probe_answers_update_results_and_da1_ends_probes() {
    let input = concat!(
        "\x1b[?0u",
        "\x1b[?2026;2$y",
        "\x1b]11;rgb:1e1e/2e2e/3e3e\x1b\\",
        "\x1b]7501;?version=1\x1b\\",
        "\x1b[?62;1;2c",
    );
    let mut results = ProbeResults::default();
    let mut ended = false;
    for item in decode_all(input.as_bytes()) {
        if let Decoded::Probe(answer) = item {
            assert!(!ended, "DA1 must be the last probe");
            ended = results.record(answer);
        }
    }

    assert!(ended);
    assert_eq!(
        results,
        ProbeResults {
            extended_keyboard: true,
            synchronized_output: true,
            background: Some(Rgb::new(0x1e, 0x2e, 0x3e)),
            program_status: true,
            device_attributes: true,
            answered_any: true,
        }
    );
}

#[test]
fn synchronized_output_accepts_only_status_1_2_or_3() {
    for (status, expected) in [(0, false), (1, true), (2, true), (3, true), (4, false)] {
        let mut results = ProbeResults::default();
        let seq = format!("\x1b[?2026;{status}$y");
        for item in decode_all(seq.as_bytes()) {
            if let Decoded::Probe(answer) = item {
                results.record(answer);
            }
        }
        assert_eq!(results.synchronized_output, expected, "status {status}");
        assert!(results.answered_any);
    }
}

#[test]
fn extended_keyboard_protocol_distinguishes_enter_tab_and_ctrl_letters() {
    let cases = [
        (
            b"\x1b[13;2u".as_slice(),
            Key::new(Modifiers::SHIFT, KeyCode::Enter),
        ),
        (b"\x1b[13;5u", Key::new(Modifiers::CTRL, KeyCode::Enter)),
        (b"\x1b[13u", Key::plain(KeyCode::Enter)),
        (b"\x1b[105;5u", Key::ctrl('i')),
        (b"\x1b[9u", Key::plain(KeyCode::Tab)),
        (b"\x1b[109;5u", Key::ctrl('m')),
        (b"\x1b[27u", Key::plain(KeyCode::Esc)),
    ];
    for (bytes, expected) in cases {
        assert_eq!(
            decode_all(bytes),
            vec![Decoded::Key(expected)],
            "bytes {:?}",
            String::from_utf8_lossy(bytes)
        );
    }
    // Key release events (`:3`) are ignored.
    assert_eq!(decode_all(b"\x1b[13;1:3u"), vec![]);
}

#[test]
fn legacy_bytes_decode_enter_tab_and_fallbacks() {
    assert_eq!(
        decode_all(b"\r"),
        vec![Decoded::Key(Key::plain(KeyCode::Enter))]
    );
    assert_eq!(
        decode_all(b"\t"),
        vec![Decoded::Key(Key::plain(KeyCode::Tab))]
    );
    assert_eq!(decode_all(b"\n"), vec![Decoded::Key(Key::ctrl('j'))]);
    assert_eq!(decode_all(b"\x1f"), vec![Decoded::Key(Key::ctrl('_'))]);
    assert_eq!(
        decode_all(b"\x1b\r"),
        vec![Decoded::Key(Key::new(Modifiers::ALT, KeyCode::Enter))]
    );
}

#[test]
fn bracketed_paste_keeps_embedded_keys_and_escapes_as_one_paste() {
    let decoded = decode_all(b"\x1b[200~a\nb\x03\x1b[A\x1b[201~");

    assert_eq!(decoded, vec![Decoded::Paste("a\nb\x03\x1b[A".into())]);
}

#[test]
fn focus_reports_decode_as_focus_events() {
    assert_eq!(
        decode_all(b"\x1b[O\x1b[I"),
        vec![Decoded::Focus(false), Decoded::Focus(true)]
    );
}

// Scenario: terminal-integration > Palette reports > Dark report
#[test]
fn a_dark_report_decodes_as_a_dark_palette_and_no_key() {
    assert_eq!(
        decode_all(b"\x1b[?997;1n"),
        vec![Decoded::Palette(Tone::Dark)]
    );
}

// Scenario: terminal-integration > Palette reports > Light report
#[test]
fn a_light_report_decodes_as_a_light_palette_and_no_key() {
    assert_eq!(
        decode_all(b"\x1b[?997;2n"),
        vec![Decoded::Palette(Tone::Light)]
    );
}

// Scenario: terminal-integration > Palette reports > Light report
#[test]
fn a_report_in_pieces_and_between_keys_gives_the_palette_and_the_keys() {
    let mut decoder = Decoder::new();
    let mut out = Vec::new();
    let now = Instant::now();
    for piece in [&b"a\x1b[?99"[..], b"7;", b"2", b"nb"] {
        decoder.push(piece, now, &mut out);
    }
    assert_eq!(
        out,
        vec![
            Decoded::Key(Key::plain(KeyCode::Char('a'))),
            Decoded::Palette(Tone::Light),
            Decoded::Key(Key::plain(KeyCode::Char('b'))),
        ]
    );
}

// Scenario: terminal-integration > Palette reports > Dark report
#[test]
fn a_report_with_another_value_gives_nothing() {
    for bytes in [
        &b"\x1b[?997;3n"[..],
        b"\x1b[?997;0n",
        b"\x1b[?997n",
        b"\x1b[?998;1n",
    ] {
        assert_eq!(decode_all(bytes), vec![], "{bytes:?}");
    }
}

#[test]
fn unknown_escape_sequences_are_dropped_as_a_whole() {
    let input = concat!(
        "\x1b[1;2;3;4~",
        "\x1b]999;unknown\x1b\\",
        "\x1b]999;bell\x07",
        "\x1bPignored\x1b\\",
        "\x1b[M !#",
    );
    assert_eq!(decode_all(input.as_bytes()), vec![]);
}

#[test]
fn bare_escape_waits_50_ms_and_split_arrow_does_not_emit_escape() {
    let mut decoder = Decoder::new();
    let t0 = Instant::now();
    let mut out = Vec::new();

    // Split arrow: ESC then 10 ms later `[A`.
    decoder.push(b"\x1b", t0, &mut out);
    assert!(out.is_empty());
    assert_eq!(decoder.timeout(t0), Some(ESC_TIMEOUT));

    decoder.flush_timeout(t0 + Duration::from_millis(10), &mut out);
    assert!(out.is_empty());

    decoder.push(b"[A", t0 + Duration::from_millis(10), &mut out);
    assert_eq!(out, vec![Decoded::Key(Key::plain(KeyCode::Up))]);
    assert_eq!(decoder.timeout(t0 + Duration::from_millis(10)), None);

    // Lone ESC: emits Esc after 50 ms.
    out.clear();
    let t1 = t0 + Duration::from_millis(20);
    decoder.push(b"\x1b", t1, &mut out);
    assert!(out.is_empty());

    decoder.flush_timeout(t1 + Duration::from_millis(49), &mut out);
    assert!(out.is_empty());

    decoder.flush_timeout(t1 + ESC_TIMEOUT, &mut out);
    assert_eq!(out, vec![Decoded::Key(Key::plain(KeyCode::Esc))]);
    assert_eq!(decoder.timeout(t1 + ESC_TIMEOUT), None);
}

#[test]
fn cursor_is_shown_at_caret_in_composer_and_hidden_in_viewer() {
    let mut state = State::default();
    for c in "abc".chars() {
        state.update(Event::Key(Key::plain(KeyCode::Char(c))));
    }
    state.update(Event::Key(Key::plain(KeyCode::Left)));

    let mut terminal = Terminal::new(TestBackend::new(40, 10)).unwrap();
    terminal
        .draw(|frame| lott_tui::view(&state, frame))
        .unwrap();
    let regions = lott_tui::regions(&state, ratatui::layout::Rect::new(0, 0, 40, 10));
    // The draft starts in column 4: `a` is at x+4, `b` at x+5, `c` at x+6.
    assert_eq!(
        terminal.backend_mut().get_cursor_position().unwrap(),
        Position::new(regions.composer.x + 4 + 2, regions.composer.y + 1)
    );

    // Open the transcript viewer: no cursor position is set, so the cursor is hidden.
    state.update(Event::Key(Key::plain(KeyCode::F(3))));
    terminal
        .draw(|frame| lott_tui::view(&state, frame))
        .unwrap();
    assert!(!terminal.backend().cursor_visible());
}

#[test]
fn probe_answer_enum_covers_da1() {
    assert_eq!(
        decode_all(b"\x1b[?64;1;2c"),
        vec![Decoded::Probe(ProbeAnswer::DeviceAttributes)]
    );
}

/// The rows of the screen after a draw of `state` on a terminal of this size.
fn screen_rows(state: &State, columns: u16, rows: u16) -> Vec<String> {
    let mut terminal = Terminal::new(TestBackend::new(columns, rows)).unwrap();
    terminal
        .draw(|frame| lott_tui::view(state, frame))
        .expect("the screen draws");
    let buffer = terminal.backend().buffer();
    buffer
        .content
        .chunks(usize::from(columns))
        .map(|row| row.iter().map(|cell| cell.symbol()).collect::<String>())
        .collect()
}

fn resize(state: &mut State, columns: u16, rows: u16) {
    state.update(Event::Resize { columns, rows });
}

// Scenario: terminal-integration > Screen that is too small > Shrink and grow
#[test]
fn a_small_screen_shows_one_line_and_keeps_the_draft() {
    let mut state = State::default();
    for c in "abc".chars() {
        state.update(Event::Key(Key::plain(KeyCode::Char(c))));
    }

    resize(&mut state, 30, 8);
    let small = screen_rows(&state, 30, 8);
    let shown: Vec<&str> = small
        .iter()
        .map(|row| row.trim())
        .filter(|row| !row.is_empty())
        .collect();
    assert_eq!(shown, ["Terminal too small"], "{small:#?}");
    state.update(Event::Key(Key::plain(KeyCode::Char('x'))));

    resize(&mut state, 80, 24);
    let large = screen_rows(&state, 80, 24);
    assert!(
        large.iter().any(|row| row.starts_with(" »  abc ")),
        "the composer shows the draft: {large:#?}"
    );
    assert_eq!(state.draft(), "abc");
}

// Scenario: terminal-integration > Screen that is too small > Smallest screen
#[test]
fn the_smallest_screen_shows_the_composer_and_the_footer() {
    let mut state = State::default();
    resize(&mut state, 40, 10);
    let rows = screen_rows(&state, 40, 10);
    assert!(
        !rows.iter().any(|row| row.contains("Terminal too small")),
        "{rows:#?}"
    );
    // The composer rule, the composer row, the footer rule and the footer
    // are the last rows.
    assert!(
        rows[6].starts_with('─') && rows[7].starts_with(" »") && rows[8].starts_with('─'),
        "{rows:#?}"
    );
    assert!(rows[9].starts_with(" Enter send"), "{rows:#?}");
}
