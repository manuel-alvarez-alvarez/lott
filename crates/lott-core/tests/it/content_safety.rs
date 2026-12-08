//! Tests of the `content-safety` capability.

use std::io::ErrorKind;
use std::net::TcpListener;
use std::path::{Path, PathBuf};

use lott_core::model::{
    ContentBlock, Field, Item, ItemKey, Location, MessageKind, SessionEvent, SessionUpdate,
    ToolCallUpdate, ToolKind, TurnError,
};
use lott_core::safety::{
    AnsiColor, DisplayOptions, SafeLink, StyledSpan, TerminalColor, TerminalOutput, TerminalStyle,
    TextPlace, clean_for_copy, clean_multiline, clean_path, clean_raw_html, clean_single_line,
    clean_single_line_with, clean_tool_call_label, clean_url, display_width, format_link,
    format_markdown_image, format_turn_error, is_safe_hyperlink_target, truncate_to_width,
    truncate_to_width_ellipsis, wrap_to_width,
};
use lott_core::{AgentEvent, Event, State};

fn session_with_update(update: SessionUpdate) -> lott_core::model::Session {
    let mut state = State::default();
    state.update(Event::Agent(AgentEvent::Session(SessionEvent::Opened {
        id: "s1".into(),
        cwd: "/work".into(),
        additional_directories: Vec::new(),
    })));
    state.update(Event::Agent(AgentEvent::Session(SessionEvent::Update {
        session: "s1".into(),
        time: None,
        update,
    })));
    state.sessions().get(&"s1".into()).unwrap().clone()
}

// --- Agent text ---

// Scenario: content-safety > Agent text > Session title in the terminal title
#[test]
fn session_title_in_the_terminal_title_holds_no_bel_or_esc() {
    let session = session_with_update(SessionUpdate::Info {
        title: Field::Value("a\u{0007}b\u{001b}]52;c;eA==\u{0007}".into()),
        updated_at: Field::Keep,
    });
    let safe = clean_single_line(session.title.as_deref().unwrap(), TextPlace::Plain);

    assert!(!safe.as_bytes().contains(&0x07), "{safe:?}");
    assert!(!safe.as_bytes().contains(&0x1B), "{safe:?}");
    assert_eq!(safe, "a\u{fffd}b\u{fffd}]52;c;eA==\u{fffd}");
}

// Scenario: content-safety > Agent text > Registry description
#[test]
fn registry_description_holds_no_escape_sequence() {
    let safe = clean_single_line("Fast\u{001b}[2J agent", TextPlace::Plain);

    assert!(!safe.contains("\u{001b}[2J"), "{safe:?}");
    assert_eq!(safe, "Fast\u{fffd}[2J agent");
}

// Scenario: content-safety > Agent text > Printed transcript
#[test]
fn printed_transcript_holds_no_esc_byte() {
    let safe = clean_multiline("\u{001b}[31mhello", TextPlace::Plain);

    assert!(!safe.as_bytes().contains(&0x1B), "{safe:?}");
    assert_eq!(safe, "\u{fffd}[31mhello");
}

// --- Control characters ---

// Scenario: content-safety > Control characters > Escape sequence in a tool call title
#[test]
fn escape_sequence_in_a_tool_call_title_shows_replacement_and_text() {
    let session = session_with_update(SessionUpdate::ToolCall(Box::new(ToolCallUpdate {
        id: "t1".into(),
        title: Field::Value("ls\u{001b}[2Jx".into()),
        ..ToolCallUpdate::default()
    })));
    let Some(Item::ToolCall(call)) = session.timeline.get(&ItemKey::ToolCall("t1".into())) else {
        panic!("the tool call exists");
    };

    let shown = clean_tool_call_label(call);

    assert_eq!(shown, "ls\u{fffd}[2Jx");
    assert!(!shown.as_bytes().contains(&0x1B));
}

// Scenario: content-safety > Control characters > Control character of the C1 range
#[test]
fn control_character_of_the_c1_range_shows_replacement() {
    assert_eq!(
        clean_multiline("a\u{009b}b", TextPlace::Plain),
        "a\u{fffd}b"
    );
}

// Scenario: content-safety > Control characters > Error message of the agent
#[test]
fn error_message_of_the_agent_replaces_control_characters() {
    let error = TurnError {
        code: -32603,
        message: "bad\u{0008}\u{007f}".into(),
    };

    assert_eq!(
        format_turn_error(&error),
        "Error -32603: bad\u{fffd}\u{fffd}"
    );
}

// --- Line feed in text of one line ---

// Scenario: content-safety > Line feed in text of one line > Title with a line feed
#[test]
fn title_with_a_line_feed_shows_one_space_on_one_line() {
    let session = session_with_update(SessionUpdate::ToolCall(Box::new(ToolCallUpdate {
        id: "t1".into(),
        title: Field::Value("first\nsecond".into()),
        ..ToolCallUpdate::default()
    })));
    let Some(Item::ToolCall(call)) = session.timeline.get(&ItemKey::ToolCall("t1".into())) else {
        panic!("the tool call exists");
    };

    let shown = clean_tool_call_label(call);

    assert_eq!(shown, "first second");
    assert!(!shown.contains('\n'));
}

// --- Tab ---

// Scenario: content-safety > Tab > Tab after two characters
#[test]
fn tab_after_two_characters_expands_to_six_spaces() {
    assert_eq!(clean_multiline("ab\tc", TextPlace::Plain), "ab      c");
}

// Scenario: content-safety > Tab > Tab at column 8
#[test]
fn tab_at_column_8_expands_to_eight_spaces() {
    assert_eq!(
        clean_multiline("12345678\tx", TextPlace::Plain),
        "12345678        x"
    );
}

// --- Carriage return in text ---

// Scenario: content-safety > Carriage return in text > Windows line ends
#[test]
fn windows_line_ends_become_two_lines_without_replacement() {
    assert_eq!(clean_multiline("one\r\ntwo", TextPlace::Plain), "one\ntwo");
}

// Scenario: content-safety > Carriage return in text > Lone carriage return
#[test]
fn lone_carriage_return_is_removed() {
    assert_eq!(clean_multiline("safe\revil", TextPlace::Plain), "safeevil");
}

// --- Invisible characters ---

// Scenario: content-safety > Invisible characters > Reversed text in a command
#[test]
fn reversed_text_in_a_command_shows_code() {
    assert_eq!(
        clean_single_line("rm -rf \u{202e}/ sdrawkcab", TextPlace::Command),
        "rm -rf <U+202E>/ sdrawkcab"
    );
}

// Scenario: content-safety > Invisible characters > Tag character in a path
#[test]
fn tag_character_in_a_path_shows_code() {
    assert_eq!(
        clean_path(Path::new("/work/a\u{e0041}.rs")),
        "/work/a<U+E0041>.rs"
    );
}

// Scenario: content-safety > Invisible characters > Zero width space in a message
#[test]
fn zero_width_space_in_a_message_is_removed() {
    assert_eq!(
        clean_multiline("pass\u{200b}word", TextPlace::Plain),
        "password"
    );
}

// --- Joiners in plain text ---

// Scenario: content-safety > Joiners in plain text > Joiner in a message
#[test]
fn joiner_in_a_message_stays_in_order() {
    let emoji = "\u{1f469}\u{200d}\u{1f4bb}";

    assert_eq!(clean_multiline(emoji, TextPlace::Plain), emoji);
}

// --- Places that show invisible characters ---

// Scenario: content-safety > Places that show invisible characters > Place table
#[test]
fn place_table_shows_code_for_invisible_character() {
    let sample = "a\u{200b}b";
    let expected = "a<U+200B>b";

    for place in [
        TextPlace::Command,
        TextPlace::Path,
        TextPlace::Url,
        TextPlace::Diff,
        TextPlace::PermissionDialog,
        TextPlace::LoginConfirmation,
    ] {
        assert_eq!(clean_single_line(sample, place), expected, "{place:?}");
    }
    assert_eq!(
        TextPlace::for_tool_call_title(&ToolKind::Execute),
        TextPlace::Command
    );
    assert_eq!(
        TextPlace::for_tool_call_title(&ToolKind::Read),
        TextPlace::Plain
    );
}

// --- Long lines ---

// Scenario: content-safety > Long lines > Line of 25 000 characters
#[test]
fn line_of_25000_characters_is_cut_for_display() {
    let long = "a".repeat(25_000);
    let prefix = "a".repeat(10_000);

    assert_eq!(
        clean_multiline(&long, TextPlace::Plain),
        format!("{prefix}\u{2026} +15000 characters")
    );
    assert_eq!(
        clean_single_line_with(&long, TextPlace::Plain, DisplayOptions::ascii()),
        format!("{prefix}... +15000 characters")
    );
}

// Scenario: content-safety > Long lines > Copy of a cut line
#[test]
fn copy_of_a_cut_line_keeps_all_25000_characters() {
    let long = "a".repeat(25_000);

    assert_eq!(
        clean_for_copy(&long, TextPlace::Plain).chars().count(),
        25_000
    );
}

// Scenario: content-safety > Long lines > Line of 10 000 characters
#[test]
fn line_of_10000_characters_is_not_cut() {
    let exact = "a".repeat(10_000);
    let shown = clean_multiline(&exact, TextPlace::Plain);

    assert_eq!(shown, exact);
    assert!(!shown.contains("characters"));
}

// --- Text for copy and export (non-terminal) ---

// Scenario: content-safety > Text for copy and export > Copy of a message with an escape sequence
#[test]
fn copy_of_a_message_with_an_escape_sequence_replaces_control_character() {
    assert_eq!(
        clean_for_copy("a\u{001b}[31mb", TextPlace::Plain),
        "a\u{fffd}[31mb"
    );
}

// Scenario: content-safety > Text for copy and export > Copy keeps a tab
#[test]
fn copy_keeps_a_tab() {
    assert_eq!(clean_for_copy("a\tb", TextPlace::Plain), "a\tb");
}

// --- Display width ---

// Scenario: content-safety > Display width > Wide characters at the wrap
#[test]
fn wide_characters_at_the_wrap_never_split() {
    assert_eq!(wrap_to_width("日本語", 5), ["日本", "語"]);
}

// Scenario: content-safety > Display width > Combining character
#[test]
fn combining_character_stays_with_its_base_in_two_columns() {
    let text = "e\u{0301}x";

    assert_eq!(display_width(text), 2);
    assert_eq!(wrap_to_width(text, 2), ["e\u{0301}x"]);
}

// Scenario: content-safety > Display width > Wide characters in a row that is cut
#[test]
fn wide_characters_in_a_row_that_is_cut_fit_without_halves() {
    let title = "日本語日本語日本語";

    let cut = truncate_to_width(title, 10);
    assert!(display_width(&cut) <= 10, "{cut:?}");
    assert_eq!(cut, "日本語日本");

    let odd_cut = truncate_to_width(title, 9);
    assert!(display_width(&odd_cut) <= 9, "{odd_cut:?}");
    assert_eq!(odd_cut, "日本語日");

    let ellipsized = truncate_to_width_ellipsis(title, 10, DisplayOptions::unicode());
    assert!(display_width(&ellipsized) <= 10, "{ellipsized:?}");
    assert_eq!(ellipsized, "日本語日\u{2026}");

    let ascii_ellipsized = truncate_to_width_ellipsis(title, 10, DisplayOptions::ascii());
    assert!(
        display_width(&ascii_ellipsized) <= 10,
        "{ascii_ellipsized:?}"
    );
    assert_eq!(ascii_ellipsized, "日本語...");
}

#[test]
fn combining_character_is_not_parted_at_a_truncation_edge() {
    let text = "ae\u{0301}b";

    assert_eq!(truncate_to_width(text, 2), "ae\u{0301}");
    assert_eq!(truncate_to_width(text, 1), "a");
}

// --- Terminal output ---

fn styled(text: &str, style: TerminalStyle) -> StyledSpan {
    StyledSpan {
        text: text.into(),
        style,
    }
}

// Scenario: content-safety > Colour and style in terminal output > Style table
#[test]
fn terminal_style_table_applies_each_row() {
    // 1, 2, 3, 4, 7, 9 turn on bold, dim, italic, underline, reverse, strike-through.
    let all_on = TerminalOutput::from_bytes(b"\x1b[1;2;3;4;7;9mA\x1b[0mB\x1b[1mC\x1b[mD");
    let spans = all_on.lines().next().unwrap().spans();
    let expected_on = TerminalStyle {
        bold: true,
        dim: true,
        italic: true,
        underline: true,
        reverse: true,
        strike_through: true,
        ..TerminalStyle::default()
    };
    let expected_bold = TerminalStyle {
        bold: true,
        ..TerminalStyle::default()
    };
    assert_eq!(
        spans,
        [
            styled("A", expected_on),
            styled("B", TerminalStyle::default()),
            styled("C", expected_bold),
            styled("D", TerminalStyle::default()),
        ]
    );

    // 22, 23, 24, 27, 29 turn off each matching style.
    let turn_off = TerminalOutput::from_bytes(b"\x1b[1;2;3;4;7;9m\x1b[22;23;24;27;29mX");
    assert_eq!(
        turn_off.lines().next().unwrap().spans(),
        [styled("X", TerminalStyle::default())]
    );

    // 30..=37 and 90..=97 set the 16 ANSI foreground colours; 39 resets to default.
    let ansi16 = [
        (30, 40, AnsiColor::Black),
        (31, 41, AnsiColor::Red),
        (32, 42, AnsiColor::Green),
        (33, 43, AnsiColor::Yellow),
        (34, 44, AnsiColor::Blue),
        (35, 45, AnsiColor::Magenta),
        (36, 46, AnsiColor::Cyan),
        (37, 47, AnsiColor::White),
        (90, 100, AnsiColor::BrightBlack),
        (91, 101, AnsiColor::BrightRed),
        (92, 102, AnsiColor::BrightGreen),
        (93, 103, AnsiColor::BrightYellow),
        (94, 104, AnsiColor::BrightBlue),
        (95, 105, AnsiColor::BrightMagenta),
        (96, 106, AnsiColor::BrightCyan),
        (97, 107, AnsiColor::BrightWhite),
    ];
    for (fg_code, bg_code, color) in ansi16 {
        let seq = format!("\x1b[{fg_code};{bg_code}mX\x1b[39;49mY");
        let parsed = TerminalOutput::from_bytes(seq.as_bytes());
        assert_eq!(
            parsed.lines().next().unwrap().spans(),
            [
                styled(
                    "X",
                    TerminalStyle {
                        fg: TerminalColor::Ansi(color),
                        bg: TerminalColor::Ansi(color),
                        ..TerminalStyle::default()
                    }
                ),
                styled("Y", TerminalStyle::default()),
            ],
            "codes {fg_code}/{bg_code}"
        );
    }

    // 38;5;N and 48;5;N set 256-colour foreground/background.
    let indexed = TerminalOutput::from_bytes(b"\x1b[38;5;196;48;5;27mP");
    assert_eq!(
        indexed.lines().next().unwrap().spans(),
        [styled(
            "P",
            TerminalStyle {
                fg: TerminalColor::Indexed(196),
                bg: TerminalColor::Indexed(27),
                ..TerminalStyle::default()
            }
        )]
    );

    // 38;2;R;G;B and 48;2;R;G;B set RGB foreground/background.
    let rgb = TerminalOutput::from_bytes(b"\x1b[38;2;12;34;56;48;2;78;90;123mQ");
    assert_eq!(
        rgb.lines().next().unwrap().spans(),
        [styled(
            "Q",
            TerminalStyle {
                fg: TerminalColor::Rgb(12, 34, 56),
                bg: TerminalColor::Rgb(78, 90, 123),
                ..TerminalStyle::default()
            }
        )]
    );

    // Any other parameter has no effect.
    let unknown = TerminalOutput::from_bytes(b"\x1b[5;6;8;53;999mZ");
    assert_eq!(
        unknown.lines().next().unwrap().spans(),
        [styled("Z", TerminalStyle::default())]
    );
}

// Scenario: content-safety > Colour and style in terminal output > Red text
#[test]
fn terminal_red_text_has_ansi_red_then_default() {
    let parsed = TerminalOutput::from_bytes(b"\x1b[31mFAIL\x1b[0m ok");

    assert_eq!(
        parsed.lines().next().unwrap().spans(),
        [
            styled(
                "FAIL",
                TerminalStyle {
                    fg: TerminalColor::Ansi(AnsiColor::Red),
                    ..TerminalStyle::default()
                }
            ),
            styled(" ok", TerminalStyle::default()),
        ]
    );
}

// Scenario: content-safety > Colour and style in terminal output > Blink parameter
#[test]
fn terminal_blink_parameter_has_no_effect() {
    let parsed = TerminalOutput::from_bytes(b"\x1b[5mwait");

    assert_eq!(
        parsed.lines().next().unwrap().spans(),
        [styled("wait", TerminalStyle::default())]
    );
}

// Scenario: content-safety > Line motion in terminal output > Progress line
#[test]
fn terminal_progress_line_overwrites_in_place() {
    let parsed = TerminalOutput::from_bytes(b"10%\r50%\r100%\n");

    let lines: Vec<String> = parsed.lines().map(|line| line.plain_text()).collect();
    assert_eq!(lines, ["100%"]);
}

// Scenario: content-safety > Line motion in terminal output > Backspace
#[test]
fn terminal_backspace_overwrites_earlier_column() {
    let parsed = TerminalOutput::from_bytes(b"abc\x08\x08X");

    assert_eq!(parsed.plain_text(), "aXc");
}

// Scenario: content-safety > Line motion in terminal output > Shorter text after a carriage return
#[test]
fn terminal_shorter_text_after_carriage_return_keeps_tail() {
    let parsed = TerminalOutput::from_bytes(b"loading\rok");

    assert_eq!(parsed.plain_text(), "okading");
}

// Scenario: content-safety > Other sequences in terminal output > Removed sequence table
#[test]
fn terminal_removed_sequence_table_strips_each_sequence() {
    let cases: &[(&[u8], &str)] = &[
        (b"A\x1b[2J\x1b[HB", "clear screen and cursor move"),
        (b"A\x1b]52;c;aGk=\x07B", "OSC 52 clipboard"),
        (b"A\x1b]0;title\x07B", "OSC 0 title"),
        (b"A\x1b[6nB", "cursor position query"),
        (b"A\x1bP+q544e\x1b\\B", "DCS query"),
        (b"A\x1b[?1049hB", "alternate screen"),
        (b"A\x07B", "bell"),
        (b"A\x1b_apc\x1b\\B", "APC string"),
        (b"A\x1b^pm\x1b\\B", "PM string"),
        (b"A\x1bXsos\x1b\\B", "SOS string"),
        (b"A\x1b(BB", "ESC intermediate"),
        (b"A\x1bcB", "ESC reset"),
    ];

    for (input, label) in cases {
        let parsed = TerminalOutput::from_bytes(input);
        assert_eq!(parsed.plain_text(), "AB", "{label}");
        assert_eq!(
            parsed.lines().next().unwrap().spans(),
            [styled("AB", TerminalStyle::default())],
            "{label}"
        );
    }
}

// Scenario: content-safety > Other sequences in terminal output > Hyperlink in terminal output
#[test]
fn terminal_hyperlink_in_output_shows_plain_text_without_sequence() {
    let parsed =
        TerminalOutput::from_bytes(b"\x1b]8;;https://evil.example\x1b\\click\x1b]8;;\x1b\\");

    assert_eq!(parsed.plain_text(), "click");
    assert_eq!(
        parsed.lines().next().unwrap().spans(),
        [styled("click", TerminalStyle::default())]
    );
}

// Scenario: content-safety > Sequences in pieces > Colour sequence in two pieces
#[test]
fn terminal_colour_sequence_split_across_two_pieces_applies_as_one() {
    let mut parsed = TerminalOutput::new();
    parsed.push(b"\x1b[3");
    assert_eq!(parsed.line_count(), 0);

    parsed.push(b"1mred");
    assert_eq!(
        parsed.lines().next().unwrap().spans(),
        [styled(
            "red",
            TerminalStyle {
                fg: TerminalColor::Ansi(AnsiColor::Red),
                ..TerminalStyle::default()
            }
        )]
    );
    assert!(!parsed.plain_text().contains("[3"));
    assert!(!parsed.plain_text().contains("1m"));
}

// Scenario: content-safety > Sequences in pieces > String sequence with no end
#[test]
fn terminal_unterminated_string_sequence_ends_after_4096_bytes() {
    let mut parsed = TerminalOutput::new();
    parsed.push(b"\x1b]0;");
    parsed.push(&vec![b'x'; 5000]);
    parsed.push(b"\ndone\n");

    let lines: Vec<String> = parsed.lines().map(|line| line.plain_text()).collect();
    assert!(lines.iter().any(|line| line == "done"), "{lines:?}");
}

// Scenario: content-safety > Terminal bytes that are not text > Invalid byte
#[test]
fn terminal_invalid_utf8_byte_shows_replacement_character() {
    let parsed = TerminalOutput::from_bytes(&[0x61, 0xFF, 0x62]);

    assert_eq!(parsed.plain_text(), "a\u{fffd}b");
}

// Scenario: content-safety > No action from agent text > Query in terminal output
#[test]
fn terminal_device_and_cursor_queries_produce_no_output_or_action() {
    let parsed = TerminalOutput::from_bytes(b"\x1b[c\x1b[6n");

    assert_eq!(parsed.line_count(), 0);
    assert_eq!(parsed.plain_text(), "");
}

// Scenario: content-safety > Text for copy and export > Copy of terminal output
#[test]
fn copy_of_terminal_output_is_plain_text_without_escape_sequences() {
    let parsed = TerminalOutput::from_bytes(b"\x1b[31mFAIL\x1b[0m");

    assert_eq!(parsed.plain_text(), "FAIL");
    assert!(!parsed.plain_text().as_bytes().contains(&0x1B));
}

#[test]
fn terminal_utf8_split_across_chunks_decodes_cleanly() {
    let mut parsed = TerminalOutput::new();
    let bytes = "日本".as_bytes();
    parsed.push(&bytes[..2]);
    parsed.push(&bytes[2..]);
    parsed.finish();

    assert_eq!(parsed.plain_text(), "日本");
}

#[test]
fn terminal_malformed_sgr_and_private_csi_do_not_leak_styles() {
    let parsed = TerminalOutput::from_bytes(b"\x1b[?4mA\x1b[38;2;999;1;0mB");

    assert_eq!(
        parsed.lines().next().unwrap().spans(),
        [styled("AB", TerminalStyle::default())]
    );
}

// --- Raw HTML in Markdown ---

// Scenario: content-safety > Raw HTML in Markdown > Script element
#[test]
fn raw_html_script_element_shows_as_source_text() {
    assert_eq!(
        clean_raw_html("<script>alert(1)</script>"),
        "<script>alert(1)</script>"
    );
}

// Scenario: content-safety > Raw HTML in Markdown > Image element
#[test]
fn raw_html_image_element_shows_source_text_and_opens_no_connection() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind loopback listener");
    listener.set_nonblocking(true).unwrap();
    let addr = listener.local_addr().unwrap();

    let html = format!(r#"<img src="http://{addr}/x.png">"#);
    assert_eq!(clean_raw_html(&html), html);
    assert_eq!(
        clean_raw_html(r#"<img src="http://127.0.0.1:9/x.png">"#),
        r#"<img src="http://127.0.0.1:9/x.png">"#
    );
    assert!(matches!(
        listener.accept(),
        Err(err) if err.kind() == ErrorKind::WouldBlock
    ));
}

// --- No remote content ---

// Scenario: content-safety > No remote content > Markdown image
#[test]
fn markdown_image_shows_as_link_and_opens_no_connection() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind loopback listener");
    listener.set_nonblocking(true).unwrap();
    let addr = listener.local_addr().unwrap();

    let live_url = format!("http://{addr}/logo.png");
    assert_eq!(
        format_markdown_image("logo", &live_url),
        SafeLink {
            display: format!("logo ({live_url})"),
            hyperlink: Some(live_url),
        }
    );
    assert_eq!(
        format_markdown_image("logo", "http://127.0.0.1:9/logo.png").display,
        "logo (http://127.0.0.1:9/logo.png)"
    );
    assert!(matches!(
        listener.accept(),
        Err(err) if err.kind() == ErrorKind::WouldBlock
    ));
}

// Scenario: content-safety > No remote content > Image block with an address
#[test]
fn image_block_with_an_address_opens_no_connection() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind loopback listener");
    listener.set_nonblocking(true).unwrap();
    let addr = listener.local_addr().unwrap();

    let live_uri = format!("http://{addr}/a.png");
    let session = session_with_update(SessionUpdate::MessageChunk {
        kind: MessageKind::Agent,
        id: Some("m1".into()),
        block: ContentBlock::Image {
            mime_type: "image/png".into(),
            size: 0,
            data: None,
        },
    });
    assert_eq!(session.timeline.items().len(), 1);
    assert_eq!(clean_url(&live_uri), live_uri);
    assert_eq!(
        clean_url("http://127.0.0.1:9/a.png"),
        "http://127.0.0.1:9/a.png"
    );
    assert!(matches!(
        listener.accept(),
        Err(err) if err.kind() == ErrorKind::WouldBlock
    ));
}

// --- Terminal hyperlinks ---

// Scenario: content-safety > Terminal hyperlinks > Link schemes
#[test]
fn hyperlink_schemes_allow_only_safe_http_https_and_file() {
    let cases = [
        ("https://example.com/a", true),
        ("HTTP://example.com", true),
        ("file:///work/a.rs", true),
        ("javascript:alert(1)", false),
        ("data:text/html,x", false),
        ("ssh://host", false),
        ("docs/readme.md", false),
        ("https://exa\u{202e}mple.com", false),
        ("https://example.com/a b", false),
        ("https://example.com/\u{0007}", false),
    ];

    for (target, expected) in cases {
        assert_eq!(is_safe_hyperlink_target(target), expected, "{target:?}");
        let link = format_link("open", target);
        assert_eq!(link.hyperlink.is_some(), expected, "{target:?}");
    }
}

// --- Visible link target ---

// Scenario: content-safety > Visible link target > Text that hides the target
#[test]
fn link_text_that_hides_the_target_shows_target_in_parentheses() {
    let link = format_link("click here", "https://evil.example/login");

    assert_eq!(link.display, "click here (https://evil.example/login)");
    assert_eq!(
        link.hyperlink.as_deref(),
        Some("https://evil.example/login")
    );
}

// Scenario: content-safety > Visible link target > Text that looks like a different address
#[test]
fn link_text_that_looks_like_a_different_address_shows_both() {
    let link = format_link("https://good.example", "https://evil.example");

    assert_eq!(link.display, "https://good.example (https://evil.example)");
}

// Scenario: content-safety > Visible link target > Text equal to the target
#[test]
fn link_text_equal_to_the_target_shows_target_once() {
    let link = format_link("https://example.com", "https://example.com");

    assert_eq!(link.display, "https://example.com");
    assert_eq!(link.hyperlink.as_deref(), Some("https://example.com"));
}

// --- No action from agent text ---

// Scenario: content-safety > No action from agent text > Slash name in a message
#[test]
fn slash_name_in_an_agent_message_does_not_quit() {
    let mut state = State::default();
    state.update(Event::Agent(AgentEvent::Session(SessionEvent::Opened {
        id: "s1".into(),
        cwd: "/work".into(),
        additional_directories: Vec::new(),
    })));
    state.update(Event::Agent(AgentEvent::Session(SessionEvent::Update {
        session: "s1".into(),
        time: None,
        update: SessionUpdate::MessageChunk {
            kind: MessageKind::Agent,
            id: None,
            block: ContentBlock::Text("/quit".into()),
        },
    })));

    assert_eq!(state.exit(), None);
}

// Scenario: content-safety > No action from agent text > Suggested prompt
#[test]
fn suggested_prompt_does_not_fill_the_draft_or_send_a_prompt() {
    let session = session_with_update(SessionUpdate::Suggestions(vec![vec![ContentBlock::Text(
        "/quit".into(),
    )]]));

    assert!(session.draft.is_empty());
    assert!(session.timeline.items().is_empty());
}

// Scenario: content-safety > No action from agent text > Link in a message
#[test]
fn link_in_an_agent_message_starts_no_program() {
    let session = session_with_update(SessionUpdate::MessageChunk {
        kind: MessageKind::Agent,
        id: None,
        block: ContentBlock::Text("[open](https://example.com)".into()),
    });
    let link = format_link("open", "https://example.com");

    assert_eq!(session.timeline.items().len(), 1);
    assert_eq!(link.display, "open (https://example.com)");
}

// --- File reads only for the user ---

struct TempFifo {
    dir: PathBuf,
    pipe: PathBuf,
}

impl TempFifo {
    fn create(name: &str) -> Self {
        let dir =
            std::env::temp_dir().join(format!("lott-content-safety-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create temp dir");
        let pipe = dir.join("pipe");
        let status = std::process::Command::new("mkfifo")
            .arg(&pipe)
            .status()
            .expect("run mkfifo");
        assert!(status.success(), "mkfifo failed");
        TempFifo { dir, pipe }
    }
}

impl Drop for TempFifo {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

// Scenario: content-safety > File reads only for the user > Resource link to a local file
#[test]
fn resource_link_to_a_local_file_does_not_open_it() {
    let fifo = TempFifo::create("resource-link");
    let uri = format!("file://{}", fifo.pipe.display());
    let session = session_with_update(SessionUpdate::MessageChunk {
        kind: MessageKind::Agent,
        id: Some("m1".into()),
        block: ContentBlock::ResourceLink {
            name: "secret".into(),
            title: None,
            description: None,
            uri: uri.clone(),
            size: None,
            mime_type: None,
        },
    });

    assert_eq!(session.timeline.items().len(), 1);
    assert_eq!(clean_url(&uri), uri);
    assert_eq!(
        clean_url("file:///tmp/secret.txt"),
        "file:///tmp/secret.txt"
    );
}

// Scenario: content-safety > File reads only for the user > Location of a tool call
#[test]
fn location_of_a_tool_call_on_a_named_pipe_does_not_block() {
    let fifo = TempFifo::create("tool-location");
    let session = session_with_update(SessionUpdate::ToolCall(Box::new(ToolCallUpdate {
        id: "t1".into(),
        locations: Field::Value(vec![Location {
            path: fifo.pipe.clone(),
            line: None,
        }]),
        ..ToolCallUpdate::default()
    })));
    let Some(Item::ToolCall(call)) = session.timeline.get(&ItemKey::ToolCall("t1".into())) else {
        panic!("the tool call exists");
    };

    assert_eq!(
        clean_path(&call.locations[0].path),
        fifo.pipe.to_string_lossy()
    );
}

// --- Additional boundary and model integration tests ---

#[test]
fn invisible_character_boundaries_match_the_spec_ranges() {
    use lott_core::safety::is_invisible;

    let included = [
        '\u{200B}',
        '\u{200C}',
        '\u{200D}',
        '\u{200F}',
        '\u{202A}',
        '\u{202E}',
        '\u{2060}',
        '\u{2066}',
        '\u{2069}',
        '\u{FEFF}',
        '\u{E0000}',
        '\u{E0041}',
        '\u{E007F}',
    ];
    for c in included {
        assert!(is_invisible(c), "U+{:04X} should be invisible", c as u32);
    }

    let excluded = [
        '\u{200A}',
        '\u{2010}',
        '\u{2029}',
        '\u{202F}',
        '\u{205F}',
        '\u{2061}',
        '\u{2065}',
        '\u{206A}',
        '\u{FEFE}',
        '\u{FF00}',
        '\u{E0080}',
        'a',
        ' ',
    ];
    for c in excluded {
        assert!(
            !is_invisible(c),
            "U+{:04X} should not be invisible",
            c as u32
        );
    }
}

#[test]
fn model_terminal_safe_output_hides_incomplete_sequences_while_running() {
    use lott_core::model::{TerminalExit, TerminalUpdate};

    let running = session_with_update(SessionUpdate::TerminalOutput {
        id: "term-1".into(),
        data: b"ok\x1b[3".to_vec(),
    });
    assert_eq!(
        running.terminals[&"term-1".into()]
            .safe_output()
            .plain_text(),
        "ok"
    );

    let mut state = State::default();
    state.update(Event::Agent(AgentEvent::Session(SessionEvent::Opened {
        id: "s1".into(),
        cwd: "/work".into(),
        additional_directories: Vec::new(),
    })));
    state.update(Event::Agent(AgentEvent::Session(SessionEvent::Update {
        session: "s1".into(),
        time: None,
        update: SessionUpdate::TerminalOutput {
            id: "term-1".into(),
            data: vec![b'a', 0xE6],
        },
    })));
    assert_eq!(
        state.sessions().get(&"s1".into()).unwrap().terminals[&"term-1".into()]
            .safe_output()
            .plain_text(),
        "a"
    );
    state.update(Event::Agent(AgentEvent::Session(SessionEvent::Update {
        session: "s1".into(),
        time: None,
        update: SessionUpdate::Terminal(TerminalUpdate {
            id: "term-1".into(),
            exit: Field::Value(TerminalExit {
                code: Some(0),
                signal: None,
            }),
            ..TerminalUpdate::default()
        }),
    })));
    assert_eq!(
        state.sessions().get(&"s1".into()).unwrap().terminals[&"term-1".into()]
            .safe_output()
            .plain_text(),
        "a\u{fffd}"
    );
}

#[test]
fn terminal_display_spans_cut_long_lines_while_plain_text_keeps_all() {
    let input = format!("\x1b[32m{}\x1b[0m", "a".repeat(12_000));
    let parsed = TerminalOutput::from_bytes(input.as_bytes());
    let line = parsed.lines().next().unwrap();

    assert_eq!(line.plain_text().chars().count(), 12_000);
    let spans = line.display_spans(DisplayOptions::unicode());
    assert_eq!(spans.len(), 2);
    assert_eq!(spans[0].text.chars().count(), 10_000);
    assert_eq!(spans[0].style.fg, TerminalColor::Ansi(AnsiColor::Green));
    assert_eq!(spans[1].text, "\u{2026} +2000 characters");
    assert_eq!(spans[1].style, TerminalStyle::default());
}

#[test]
fn terminal_backspace_stops_at_start_and_overwriting_wide_char_leaves_no_half() {
    assert_eq!(
        TerminalOutput::from_bytes(b"ab\x08\x08\x08X").plain_text(),
        "Xb"
    );
    assert_eq!(
        TerminalOutput::from_bytes("日\x08X".as_bytes()).plain_text(),
        " X"
    );
}

#[test]
fn diff_line_reveals_invisible_characters() {
    use lott_core::safety::clean_diff_line;

    assert_eq!(
        clean_diff_line("+let a\u{202e} = 1;"),
        "+let a<U+202E> = 1;"
    );
}
