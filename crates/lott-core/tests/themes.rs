//! The `themes` capability, proved on the state and the pure theme API.

use std::path::PathBuf;

use lott_core::look::ColourEnvironment;
use lott_core::model::SessionEvent;
use lott_core::settings::{Background, Colors, Settings};
use lott_core::theme::{
    Catalog, Colour, Depth, Role, Theme, ThemeEntry, ThemeFile, ThemeSource, Tone, Value, contrast,
    find_background, find_depth, hue,
};
use lott_core::transcript::Language;
use lott_core::{AgentEvent, Event, Key, KeyCode, State};

fn state_of(edit: impl FnOnce(&mut Settings)) -> State {
    let mut settings = Settings::default();
    settings.ui.animations = false;
    edit(&mut settings);
    let mut state = State::new(settings, Vec::new());
    state.set_theme_files(Vec::new());
    state.update(Event::Agent(AgentEvent::Session(SessionEvent::Opened {
        id: "s1".into(),
        cwd: PathBuf::from("/work"),
        additional_directories: Vec::new(),
    })));
    state.update(Event::Resize {
        columns: 60,
        rows: 14,
    });
    state
}

fn press(state: &mut State, name: &str) {
    state.update(Event::Key(Key::parse(name).expect("valid key name")));
}

fn send(state: &mut State, text: &str) {
    for c in text.chars() {
        let code = if c == ' ' {
            KeyCode::Space
        } else {
            KeyCode::Char(c)
        };
        state.update(Event::Key(Key::plain(code)));
    }
    press(state, "enter");
}

fn file(name: &str, text: &str) -> ThemeFile {
    let table = text.parse::<toml_like::Doc>().expect("a test file");
    ThemeFile {
        name: name.to_owned(),
        source: Ok(table.into_source()),
    }
}

/// A reader for the small theme files of these tests: `base = "x"` and a
/// table `[colors]` of `key = "value"` or `key = number` lines.
mod toml_like {
    use super::{ThemeEntry, ThemeSource};
    use std::str::FromStr;

    pub struct Doc(ThemeSource);

    impl Doc {
        pub fn into_source(self) -> ThemeSource {
            self.0
        }
    }

    impl FromStr for Doc {
        type Err = String;

        fn from_str(text: &str) -> Result<Doc, String> {
            let mut source = ThemeSource::default();
            let mut in_colors = false;
            for line in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
                if line == "[colors]" {
                    in_colors = true;
                    continue;
                }
                let (key, value) = line.split_once('=').ok_or("no =")?;
                let (key, value) = (key.trim(), value.trim());
                let entry = if let Some(text) = value.strip_prefix('"') {
                    ThemeEntry::Text(text.trim_end_matches('"').to_owned())
                } else {
                    ThemeEntry::Integer(value.parse().map_err(|_| "number")?)
                };
                if in_colors {
                    source.colours.push((key.to_owned(), entry));
                } else if let ThemeEntry::Text(base) = entry {
                    source.base = Some(base);
                }
            }
            Ok(Doc(source))
        }
    }
}

fn dark() -> Theme {
    Theme::builtin("dark", Tone::Dark).expect("a built-in theme")
}

fn custom(files: Vec<ThemeFile>, name: &str, tone: Tone) -> (Theme, Vec<String>) {
    let (catalog, notes) = Catalog::from_files(files);
    (catalog.theme(name, tone).expect("the theme"), notes)
}

fn rgb(theme: &Theme, role: Role) -> (u8, u8, u8) {
    theme.value(role).colour.rgb().expect("an RGB colour")
}

const ROLE_NAMES: [&str; 45] = [
    "text",
    "text_dim",
    "accent",
    "user",
    "user_background",
    "agent",
    "thought",
    "success",
    "warning",
    "error",
    "info",
    "border",
    "border_focus",
    "selection_background",
    "selection_text",
    "match_background",
    "match_current_background",
    "diff_added",
    "diff_removed",
    "diff_added_background",
    "diff_removed_background",
    "diff_added_word_background",
    "diff_removed_word_background",
    "diff_context",
    "mode_default",
    "mode_other",
    "shell",
    "code_background",
    "link",
    "syntax_keyword",
    "syntax_string",
    "syntax_comment",
    "syntax_number",
    "syntax_type",
    "syntax_function",
    "syntax_constant",
    "syntax_operator",
    "syntax_punctuation",
    "canvas_background",
    "thought_background",
    "attention",
    "attention_background",
    "avatar",
    "gutter",
    "tool_text",
];

// Scenario: themes > Colour roles > Role table
#[test]
fn the_roles_are_the_rows_of_the_role_table() {
    let names: Vec<&str> = Role::ALL.iter().map(|role| role.name()).collect();
    assert_eq!(names, ROLE_NAMES);
    for name in ROLE_NAMES {
        assert_eq!(Role::from_name(name).map(Role::name), Some(name));
    }
}

// Scenario: themes > Built-in themes > Default theme
#[test]
fn the_default_theme_is_terminal() {
    let state = state_of(|_| {});
    assert_eq!(state.theme().name(), "terminal");
}

// Scenario: themes > Built-in themes > Complete built-in themes
#[test]
fn each_built_in_theme_gives_a_value_to_each_role() {
    let mut names = lott_core::theme::BUILTIN_NAMES.to_vec();
    names.sort_unstable();
    assert_eq!(
        names,
        [
            "dark",
            "dark-colorblind",
            "duet",
            "light",
            "light-colorblind",
            "terminal"
        ]
    );
    // The fixed themes paint no canvas, no card and no band.
    let painted = |role: Role| {
        !matches!(
            role,
            Role::CanvasBackground | Role::ThoughtBackground | Role::AttentionBackground
        )
    };
    for name in names {
        let theme = Theme::builtin(name, Tone::Dark).expect("a built-in theme");
        for role in Role::ALL {
            let value = theme.given(*role);
            if name == "duet" || (name != "terminal" && painted(*role)) {
                assert!(
                    matches!(value.colour, Colour::Rgb(..)),
                    "{name} {} has an RGB colour",
                    role.name()
                );
            }
        }
    }
}

type Expected = (&'static str, &'static str, &'static str);

/// The terminal theme table: the role, the value on a dark background and
/// the value on a light one.
const TERMINAL_TABLE: [Expected; 45] = [
    ("text", "default", "default"),
    ("text_dim", "default dim", "default dim"),
    ("accent", "cyan", "cyan"),
    ("user", "default bold", "default bold"),
    ("user_background", "bright_black", "white"),
    ("agent", "default", "default"),
    ("thought", "default dim italic", "default dim italic"),
    ("success", "green", "green"),
    ("warning", "yellow", "yellow"),
    ("error", "red", "red"),
    ("info", "blue", "blue"),
    ("border", "default dim", "default dim"),
    ("border_focus", "cyan", "cyan"),
    ("selection_background", "default reverse", "default reverse"),
    ("selection_text", "default", "default"),
    ("match_background", "yellow", "yellow"),
    ("match_current_background", "cyan", "cyan"),
    ("diff_added", "green", "green"),
    ("diff_removed", "red", "red"),
    ("diff_added_background", "default", "default"),
    ("diff_removed_background", "default", "default"),
    (
        "diff_added_word_background",
        "default reverse",
        "default reverse",
    ),
    (
        "diff_removed_word_background",
        "default reverse",
        "default reverse",
    ),
    ("diff_context", "default dim", "default dim"),
    ("mode_default", "default dim", "default dim"),
    ("mode_other", "yellow", "yellow"),
    ("shell", "magenta", "magenta"),
    ("code_background", "default", "default"),
    ("link", "cyan underline", "cyan underline"),
    ("syntax_keyword", "bright_magenta", "magenta"),
    ("syntax_string", "bright_green", "green"),
    ("syntax_comment", "default dim italic", "default dim italic"),
    ("syntax_number", "bright_cyan", "cyan"),
    ("syntax_type", "bright_yellow", "yellow"),
    ("syntax_function", "bright_blue", "blue"),
    ("syntax_constant", "bright_cyan", "cyan"),
    ("syntax_operator", "default", "default"),
    ("syntax_punctuation", "default dim", "default dim"),
    ("canvas_background", "default", "default"),
    ("thought_background", "default", "default"),
    ("attention", "yellow bold", "yellow bold"),
    ("attention_background", "default", "default"),
    ("avatar", "cyan bold", "cyan bold"),
    ("gutter", "default dim", "default dim"),
    ("tool_text", "default dim", "default dim"),
];

// Scenario: themes > Role values of the terminal theme > Terminal theme table
#[test]
fn the_terminal_theme_has_the_value_of_each_row_of_its_table() {
    for (tone, column) in [(Tone::Dark, 1), (Tone::Light, 2)] {
        let theme = Theme::builtin("terminal", tone).expect("the terminal theme");
        for row in TERMINAL_TABLE {
            let text = if column == 1 { row.1 } else { row.2 };
            let expected = Value::parse(text).expect("a value of the table");
            let role = Role::from_name(row.0).expect("a role");
            assert_eq!(theme.value(role), expected, "{} on {tone:?}", row.0);
        }
    }
}

// Scenario: themes > Colours of the terminal theme > No RGB with true colour
#[test]
fn the_terminal_theme_has_no_rgb_and_no_palette_colour() {
    for tone in [Tone::Dark, Tone::Light] {
        let theme = Theme::builtin("terminal", tone).expect("the terminal theme");
        for role in Role::ALL {
            let colour = theme.value(*role).colour;
            assert!(
                matches!(colour, Colour::Default | Colour::Ansi(_)),
                "{} is the default colour or an ANSI colour",
                role.name()
            );
        }
    }
}

// Scenario: themes > Fixed themes > Fixed values
#[test]
fn the_fixed_themes_have_one_rgb_value_for_each_role_and_need_no_correction() {
    let pairs: Vec<(Role, Role)> = [
        (Role::User, Role::UserBackground),
        (Role::SelectionText, Role::SelectionBackground),
        (Role::Text, Role::MatchBackground),
        (Role::Text, Role::MatchCurrentBackground),
        (Role::DiffAdded, Role::DiffAddedBackground),
        (Role::DiffAdded, Role::DiffAddedWordBackground),
        (Role::DiffRemoved, Role::DiffRemovedBackground),
        (Role::DiffRemoved, Role::DiffRemovedWordBackground),
        (Role::Text, Role::CodeBackground),
    ]
    .into_iter()
    .chain(
        Role::ALL
            .iter()
            .copied()
            .filter(|role| role.name().starts_with("syntax_"))
            .map(|role| (role, Role::CodeBackground)),
    )
    .collect();
    for (name, reference) in [
        ("dark", (0x1e, 0x1e, 0x1e)),
        ("light", (0xff, 0xff, 0xff)),
        ("dark-colorblind", (0x1e, 0x1e, 0x1e)),
        ("light-colorblind", (0xff, 0xff, 0xff)),
    ] {
        let theme = Theme::builtin(name, Tone::Dark).expect("a built-in theme");
        assert_eq!(theme.reference(), reference);
        for role in Role::ALL {
            let given = theme.given(*role);
            if matches!(
                role,
                Role::CanvasBackground | Role::ThoughtBackground | Role::AttentionBackground
            ) {
                assert_eq!(given.colour, Colour::Default, "{name} {}", role.name());
                continue;
            }
            assert!(
                matches!(given.colour, Colour::Rgb(..)),
                "{name} {}",
                role.name()
            );
            assert_eq!(
                theme.value(*role),
                given,
                "{name} {} needs no correction",
                role.name()
            );
            if !role.is_background() {
                let ratio = contrast(rgb(&theme, *role), reference);
                assert!(ratio >= 4.5, "{name} {} has {ratio}", role.name());
            }
        }
        for (text, background) in &pairs {
            let ratio = contrast(rgb(&theme, *text), rgb(&theme, *background));
            assert!(
                ratio >= 4.5,
                "{name}: {} on {} has {ratio}",
                text.name(),
                background.name()
            );
            assert_eq!(theme.value_on(*text, *background), theme.value(*text));
        }
    }
}

// Scenario: themes > Fixed themes > Fixed theme on a light terminal
#[test]
fn a_fixed_theme_does_not_change_with_the_background() {
    for name in ["dark", "light", "dark-colorblind", "light-colorblind"] {
        let on_light = Theme::builtin(name, Tone::Light).expect("a theme");
        let on_dark = Theme::builtin(name, Tone::Dark).expect("a theme");
        for role in Role::ALL {
            assert_eq!(on_light.value(*role), on_dark.value(*role), "{name}");
        }
    }
    let mut state = state_of(|settings| settings.ui.theme = Some("dark".into()));
    state.set_colour_environment(ColourEnvironment {
        reported_background: Some((255, 255, 255)),
        ..ColourEnvironment::default()
    });
    let reported_white = state.theme().clone();
    state.set_colour_environment(ColourEnvironment {
        reported_background: Some((0, 0, 0)),
        ..ColourEnvironment::default()
    });
    assert_eq!(&reported_white, state.theme());
}

// Scenario: themes > Colour-blind themes > Hues of the colour-blind themes
#[test]
fn the_colour_blind_themes_use_blue_for_added_and_orange_for_removed() {
    for name in ["dark-colorblind", "light-colorblind"] {
        let theme = Theme::builtin(name, Tone::Dark).expect("a theme");
        for role in [
            Role::DiffAdded,
            Role::DiffAddedBackground,
            Role::DiffAddedWordBackground,
            Role::Success,
        ] {
            let h = hue(theme.given(role).colour.rgb().expect("RGB"));
            assert!(
                (190.0..=250.0).contains(&h),
                "{name} {} has hue {h}",
                role.name()
            );
        }
        for role in [
            Role::DiffRemoved,
            Role::DiffRemovedBackground,
            Role::DiffRemovedWordBackground,
            Role::Error,
        ] {
            let h = hue(theme.given(role).colour.rgb().expect("RGB"));
            assert!(
                (15.0..=45.0).contains(&h),
                "{name} {} has hue {h}",
                role.name()
            );
        }
    }
}

// Scenario: themes > Theme setting > Built-in theme by name
#[test]
fn the_setting_names_a_built_in_theme() {
    let state = state_of(|settings| settings.ui.theme = Some("light-colorblind".into()));
    assert_eq!(state.theme().name(), "light-colorblind");
}

// Scenario: themes > Theme setting > Unknown theme
#[test]
fn an_unknown_theme_gives_a_note_and_the_terminal_theme() {
    let state = state_of(|settings| settings.ui.theme = Some("solar".into()));
    assert!(
        state
            .notes()
            .iter()
            .any(|note| note.text == "Unknown theme solar. Using terminal.")
    );
    assert_eq!(state.theme().name(), "terminal");
}

// Scenario: themes > Custom theme files > Theme beside the configuration file
#[test]
fn a_custom_theme_file_gives_the_theme_of_its_name() {
    let mut settings = Settings::default();
    settings.ui.theme = Some("sea".into());
    let mut state = State::new(settings, Vec::new());
    state.set_theme_files(vec![file(
        "sea",
        "base = \"dark\"\n[colors]\naccent = \"#00aaff\"",
    )]);
    assert_eq!(state.theme().name(), "sea");
    assert!(state.notes().is_empty());
}

// Scenario: themes > Custom theme files > Name of a built-in theme
#[test]
fn a_file_with_the_name_of_a_built_in_theme_is_ignored_with_a_note() {
    let (catalog, notes) = Catalog::from_files(vec![file("dark", "[colors]\ntext = \"#ff0000\"")]);
    assert_eq!(notes, ["themes/dark.toml: a built-in theme has this name"]);
    let theme = catalog
        .theme("dark", Tone::Dark)
        .expect("the built-in theme");
    assert_eq!(theme, dark());
    assert_ne!(theme.value(Role::Text).colour, Colour::Rgb(255, 0, 0));
}

// Scenario: themes > Custom theme files > New file while lott runs
#[test]
fn the_picker_reads_the_theme_files_again_each_time_it_opens() {
    let mut state = state_of(|_| {});
    send(&mut state, "/theme");
    assert!(state.take_theme_scan(), "the picker asks for the files");
    state.set_theme_files(vec![file("sea", "[colors]\naccent = \"magenta\"")]);
    let picker = state.theme_picker().expect("the picker is open");
    assert_eq!(
        picker.names,
        [
            "duet",
            "terminal",
            "dark",
            "light",
            "dark-colorblind",
            "light-colorblind",
            "sea"
        ]
    );
}

// Requirement: themes > Custom theme files (a name that does not match the pattern)
#[test]
fn a_file_name_that_does_not_match_the_pattern_is_ignored() {
    let (catalog, notes) = Catalog::from_files(vec![
        file("Sea", "[colors]\naccent = \"magenta\""),
        file("1sea", "[colors]\naccent = \"magenta\""),
        file("sea_x", "[colors]\naccent = \"magenta\""),
    ]);
    assert!(notes.is_empty());
    assert_eq!(catalog.names().len(), 6);
}

// Scenario: themes > Custom theme format > One role on a base
#[test]
fn a_custom_theme_changes_one_role_of_its_base() {
    let (theme, notes) = custom(
        vec![file(
            "sea",
            "base = \"dark\"\n[colors]\naccent = \"#00aaff\"",
        )],
        "sea",
        Tone::Dark,
    );
    assert!(notes.is_empty());
    assert_eq!(theme.value(Role::Accent).colour, Colour::Rgb(0, 0xaa, 0xff));
    for role in Role::ALL.iter().filter(|role| **role != Role::Accent) {
        assert_eq!(theme.value(*role), dark().value(*role), "{}", role.name());
    }
}

// Scenario: themes > Custom theme format > No base
#[test]
fn a_custom_theme_without_a_base_has_the_base_terminal() {
    let (theme, _) = custom(
        vec![file("plain", "[colors]\naccent = \"magenta\"")],
        "plain",
        Tone::Dark,
    );
    let terminal = Theme::builtin("terminal", Tone::Dark).expect("terminal");
    assert_eq!(theme.value(Role::Accent).colour, Colour::Ansi(5));
    for role in Role::ALL.iter().filter(|role| **role != Role::Accent) {
        assert_eq!(theme.value(*role), terminal.value(*role), "{}", role.name());
    }
}

fn styles(value: Value) -> Vec<&'static str> {
    let s = value.styles;
    [
        (s.bold, "bold"),
        (s.dim, "dim"),
        (s.italic, "italic"),
        (s.underline, "underline"),
        (s.reverse, "reverse"),
    ]
    .into_iter()
    .filter_map(|(on, name)| on.then_some(name))
    .collect()
}

// Scenario: themes > Colour values > Colour value table
#[test]
fn a_colour_value_gives_a_colour_and_its_styles() {
    let rows: [(&str, Colour, Vec<&str>); 5] = [
        ("#ff8800 bold", Colour::Rgb(255, 136, 0), vec!["bold"]),
        ("#f80", Colour::Rgb(255, 136, 0), vec![]),
        ("bright_red", Colour::Ansi(9), vec![]),
        ("default dim italic", Colour::Default, vec!["dim", "italic"]),
        ("214 underline", Colour::Indexed(214), vec!["underline"]),
    ];
    for (text, colour, expected) in rows {
        let value = Value::parse(text).expect("a valid value");
        assert_eq!(value.colour, colour, "{text}");
        assert_eq!(styles(value), expected, "{text}");
    }
    let integer = Value::from_integer(214).expect("an index");
    assert_eq!(integer.colour, Colour::Indexed(214));
    assert!(styles(integer).is_empty());
}

// Scenario: themes > Faults of a custom theme > Bad colour
#[test]
fn a_bad_colour_gives_a_note_and_the_value_of_the_base() {
    let (theme, notes) = custom(
        vec![file(
            "sea",
            "[colors]\naccent = \"#00aaff\"\nerror = \"redd\"",
        )],
        "sea",
        Tone::Dark,
    );
    assert_eq!(notes, ["themes/sea.toml: error: not a colour: redd"]);
    let terminal = Theme::builtin("terminal", Tone::Dark).expect("terminal");
    assert_eq!(theme.value(Role::Error), terminal.value(Role::Error));
    assert_eq!(theme.value(Role::Accent).colour, Colour::Rgb(0, 0xaa, 0xff));
}

// Scenario: themes > Faults of a custom theme > Unknown role
#[test]
fn an_unknown_role_gives_a_note() {
    let (_, notes) = custom(
        vec![file("sea", "[colors]\nsparkle = \"#ffffff\"")],
        "sea",
        Tone::Dark,
    );
    assert_eq!(notes, ["themes/sea.toml: unknown role sparkle"]);
}

// Scenario: themes > Faults of a custom theme > Broken theme file
#[test]
fn a_broken_theme_file_gives_no_theme_and_a_note_with_its_line() {
    let mut state = state_of(|settings| settings.ui.theme = Some("sea".into()));
    state.set_theme_files(vec![ThemeFile {
        name: "sea".into(),
        source: Err("line 2: invalid table header".into()),
    }]);
    let note = state
        .notes()
        .iter()
        .find(|note| note.text.contains("themes/sea.toml"))
        .expect("a note");
    assert!(note.text.contains("line 2"));
    assert_eq!(state.theme().name(), "terminal");
}

// Requirement: themes > Faults of a custom theme (an unknown base)
#[test]
fn an_unknown_base_uses_terminal_and_gives_a_note() {
    let (theme, notes) = custom(
        vec![file(
            "sea",
            "base = \"solar\"\n[colors]\naccent = \"magenta\"",
        )],
        "sea",
        Tone::Dark,
    );
    assert_eq!(notes, ["themes/sea.toml: unknown base solar"]);
    assert_eq!(theme.value(Role::Text), Value::DEFAULT);
}

// Scenario: themes > Background > Background table
#[test]
fn the_background_follows_the_table() {
    type Row = (Option<(u8, u8, u8)>, Option<&'static str>, Tone);
    let rows: [Row; 7] = [
        (Some((255, 255, 255)), Some("15;0"), Tone::Light),
        (Some((0x1e, 0x1e, 0x1e)), None, Tone::Dark),
        (None, Some("0;15"), Tone::Light),
        (None, Some("15;0"), Tone::Dark),
        (None, Some("0;default;7"), Tone::Light),
        (None, Some("x"), Tone::Dark),
        (None, None, Tone::Dark),
    ];
    for (reported, variable, expected) in rows {
        assert_eq!(
            find_background(Background::Auto, None, reported, variable),
            expected,
            "{reported:?} {variable:?}"
        );
    }
}

// Scenario: themes > Background > Setting wins over the terminal
#[test]
fn the_background_setting_wins_over_the_terminal() {
    assert_eq!(
        find_background(Background::Light, None, Some((0, 0, 0)), None),
        Tone::Light
    );
}

// Scenario: themes > Use of the background > Tint on a light terminal
#[test]
fn the_terminal_theme_has_the_light_column_on_a_light_background() {
    let mut state = state_of(|settings| settings.ui.background = Background::Light);
    state.set_theme_files(Vec::new());
    let theme = state.theme();
    assert_eq!(theme.value(Role::UserBackground).colour, Colour::Ansi(7));
    assert_eq!(theme.value(Role::SyntaxKeyword).colour, Colour::Ansi(5));
}

// Scenario: themes > Use of the background > Tint on a dark terminal
#[test]
fn the_terminal_theme_has_the_dark_column_on_a_dark_background() {
    let state = state_of(|settings| settings.ui.background = Background::Dark);
    let theme = state.theme();
    assert_eq!(theme.value(Role::UserBackground).colour, Colour::Ansi(8));
    assert_eq!(theme.value(Role::SyntaxKeyword).colour, Colour::Ansi(13));
}

// Scenario: themes > Colour depth > Colour depth table
#[test]
fn the_colour_depth_follows_the_variables() {
    let rows: [(Option<&str>, &str, Depth); 5] = [
        (Some("truecolor"), "xterm-256color", Depth::TrueColor),
        (Some("24bit"), "xterm", Depth::TrueColor),
        (None, "xterm-256color", Depth::Ansi256),
        (Some("yes"), "screen-256color", Depth::Ansi256),
        (None, "xterm", Depth::Ansi16),
    ];
    for (colorterm, term, expected) in rows {
        assert_eq!(
            find_depth(Colors::Auto, colorterm, Some(term)),
            expected,
            "{colorterm:?} {term}"
        );
    }
}

// Scenario: themes > Colour depth > Setting wins over the variables
#[test]
fn the_colour_setting_wins_over_the_variables() {
    assert_eq!(
        find_depth(Colors::Ansi16, Some("truecolor"), Some("xterm-256color")),
        Depth::Ansi16
    );
}

// Scenario: themes > Colours at a lower depth > Red at each depth
#[test]
fn a_red_rgb_colour_reaches_each_depth() {
    let red = Colour::Rgb(255, 0, 0);
    assert_eq!(red.at_depth(Depth::TrueColor), Some(Colour::Rgb(255, 0, 0)));
    assert_eq!(red.at_depth(Depth::Ansi256), Some(Colour::Indexed(196)));
    assert_eq!(red.at_depth(Depth::Ansi16), Some(Colour::Ansi(9)));
    assert_eq!(red.at_depth(Depth::None), None);
    // An index above 15 reduces at the depth 16 in the same way.
    assert_eq!(
        Colour::Indexed(196).at_depth(Depth::Ansi16),
        Some(Colour::Ansi(9))
    );
}

// Scenario: themes > Colours at a lower depth > ANSI name with true colour
#[test]
fn an_ansi_name_stays_the_same_at_each_depth() {
    let red = Value::parse("red").expect("a colour").colour;
    for depth in [Depth::TrueColor, Depth::Ansi256, Depth::Ansi16] {
        assert_eq!(red.at_depth(depth), Some(Colour::Ansi(1)));
    }
    assert_eq!(
        Colour::Default.at_depth(Depth::Ansi16),
        Some(Colour::Default)
    );
}

// Scenario: themes > Nearest colour > Exact grey
#[test]
fn an_exact_grey_has_its_palette_colour() {
    assert_eq!(
        Colour::Rgb(0x80, 0x80, 0x80).at_depth(Depth::Ansi256),
        Some(Colour::Indexed(244))
    );
}

// Scenario: themes > Nearest colour > Two greys at the same distance
#[test]
fn two_greys_at_the_same_distance_give_the_lower_index() {
    assert_eq!(
        Colour::Rgb(0x0d, 0x0d, 0x0d).at_depth(Depth::Ansi256),
        Some(Colour::Indexed(232))
    );
}

// Scenario: themes > Contrast > Contrast pair table
#[test]
fn a_custom_theme_with_rgb_pairs_has_a_ratio_of_4_5_or_more() {
    let (theme, _) = custom(
        vec![file(
            "sea",
            "base = \"dark\"\n[colors]\nuser = \"#444444\"\nuser_background = \"#303030\"\ncode_background = \"#cccccc\"\nsyntax_keyword = \"#dddddd\"",
        )],
        "sea",
        Tone::Dark,
    );
    let ratio = |text: Role, background: Role| {
        contrast(
            theme.value_on(text, background).colour.rgb().expect("RGB"),
            rgb(&theme, background),
        )
    };
    assert!(ratio(Role::User, Role::UserBackground) >= 4.5);
    assert!(ratio(Role::SyntaxKeyword, Role::CodeBackground) >= 4.5);
    assert!(ratio(Role::Text, Role::CodeBackground) >= 4.5);
    for role in Role::ALL.iter().filter(|role| !role.is_background()) {
        assert!(
            contrast(rgb(&theme, *role), theme.reference()) >= 4.5,
            "{}",
            role.name()
        );
    }
}

// Scenario: themes > Contrast > Text that has sufficient contrast
#[test]
fn a_colour_with_enough_contrast_stays() {
    let (theme, _) = custom(
        vec![file(
            "sea",
            "base = \"dark\"\n[colors]\naccent = \"#00aaff\"",
        )],
        "sea",
        Tone::Dark,
    );
    assert_eq!(theme.value(Role::Accent).colour, Colour::Rgb(0, 0xaa, 0xff));
}

// Scenario: themes > Contrast correction > Dim text that is too dark
#[test]
fn dim_text_that_is_too_dark_gets_the_first_mix_with_white_that_passes() {
    let (theme, _) = custom(
        vec![file(
            "sea",
            "base = \"dark\"\n[colors]\ntext_dim = \"#333333\"",
        )],
        "sea",
        Tone::Dark,
    );
    let fixed = rgb(&theme, Role::TextDim);
    let background = (0x1e, 0x1e, 0x1e);
    assert!(contrast(fixed, background) >= 4.5);
    // The mix of #333333 with white in steps of 5 % has equal channels.
    assert!(fixed.0 == fixed.1 && fixed.1 == fixed.2);
    // 5 % less white: the grey value 5 % of 204 lower in the mix.
    let share_steps = (f64::from(fixed.0) - 51.0) / 204.0 / 0.05;
    assert!(
        (share_steps - share_steps.round()).abs() < 0.2,
        "a whole step of 5 %"
    );
    let before = (51.0 + (share_steps.round() - 1.0) * 0.05 * 204.0).round() as u8;
    assert!(contrast((before, before, before), background) < 4.5);
    for role in Role::ALL.iter().filter(|role| **role != Role::TextDim) {
        assert_eq!(theme.value(*role), dark().value(*role), "{}", role.name());
    }
}

// Scenario: themes > Contrast correction > Correction for one pair
#[test]
fn a_correction_applies_to_one_pair_only() {
    let (theme, _) = custom(
        vec![file(
            "sea",
            "base = \"dark\"\n[colors]\ntext = \"#aaaaaa\"\ncode_background = \"#888888\"",
        )],
        "sea",
        Tone::Dark,
    );
    let in_code = theme.value_on(Role::Text, Role::CodeBackground);
    assert!(contrast(in_code.colour.rgb().expect("RGB"), (0x88, 0x88, 0x88)) >= 4.5);
    assert_eq!(
        theme.value(Role::Text).colour,
        Colour::Rgb(0xaa, 0xaa, 0xaa)
    );
}

// Scenario: themes > No contrast correction for terminal colours > ANSI colour in a custom theme
#[test]
fn an_ansi_colour_is_never_corrected() {
    let (theme, _) = custom(
        vec![file(
            "sea",
            "base = \"dark\"\n[colors]\ntext_dim = \"bright_black\"",
        )],
        "sea",
        Tone::Dark,
    );
    assert_eq!(
        theme.value(Role::TextDim).colour.at_depth(Depth::TrueColor),
        Some(Colour::Ansi(8))
    );
}

fn picker_state() -> State {
    let mut state = state_of(|_| {});
    send(&mut state, "/theme");
    assert!(state.take_theme_scan());
    state.set_theme_files(Vec::new());
    state
}

// Scenario: themes > Theme picker > Live preview
#[test]
fn moving_the_selection_shows_the_theme_at_once() {
    let mut state = picker_state();
    // The theme in effect is `terminal`, the second row after `duet`.
    assert_eq!(state.theme_picker().expect("open").selected, 1);
    press(&mut state, "down");
    press(&mut state, "down");
    let picker = state.theme_picker().expect("the picker stays open");
    assert_eq!(picker.names[picker.selected], "light");
    assert_eq!(state.theme().name(), "light");
}

// Scenario: themes > Theme picker > Duet in the theme picker
#[test]
fn the_picker_lists_duet_first_and_shows_duet_when_selected() {
    let mut state = picker_state();
    assert_eq!(state.theme().name(), "terminal");
    press(&mut state, "up");
    let picker = state.theme_picker().expect("the picker stays open");
    assert_eq!(picker.names[0], "duet");
    assert_eq!(picker.names[picker.selected], "duet");
    assert_eq!(state.theme().name(), "duet");
}

// Scenario: themes > Theme picker > Cancel the picker
#[test]
fn escape_restores_the_theme_from_before_the_picker() {
    let mut state = picker_state();
    press(&mut state, "down");
    press(&mut state, "down");
    assert_eq!(state.theme().name(), "light");
    press(&mut state, "esc");
    assert!(state.theme_picker().is_none());
    assert_eq!(state.theme().name(), "terminal");
}

// Scenario: themes > Theme picker > Keep a theme
#[test]
fn enter_keeps_the_selected_theme_and_tells_how_to_keep_it() {
    let mut state = picker_state();
    press(&mut state, "down");
    press(&mut state, "down");
    press(&mut state, "enter");
    assert!(state.theme_picker().is_none());
    assert_eq!(state.theme().name(), "light");
    assert_eq!(
        state.footer_message(),
        Some("Set ui.theme = \"light\" in the configuration to keep it")
    );
}

// Scenario: themes > Theme by name > Theme from the slash command
#[test]
fn the_slash_command_sets_the_theme_by_name() {
    let mut state = state_of(|_| {});
    send(&mut state, "/theme dark-colorblind");
    assert_eq!(state.theme().name(), "dark-colorblind");
    assert!(state.theme_picker().is_none());
    assert_eq!(
        state.footer_message(),
        Some("Set ui.theme = \"dark-colorblind\" in the configuration to keep it")
    );
}

// Scenario: themes > Theme by name > Unknown name in the slash command
#[test]
fn the_slash_command_with_an_unknown_name_keeps_the_theme() {
    let mut state = state_of(|_| {});
    send(&mut state, "/theme solar");
    assert_eq!(state.footer_message(), Some("Unknown theme solar"));
    assert_eq!(state.theme().name(), "terminal");
}

// Scenario: themes > Life of a theme choice > Next run
#[test]
fn a_chosen_theme_does_not_reach_the_next_run() {
    let mut state = state_of(|_| {});
    send(&mut state, "/theme light");
    assert_eq!(state.theme().name(), "light");
    // The next run starts from the same configuration.
    let next = state_of(|_| {});
    assert_eq!(next.theme().name(), "terminal");
}

// Requirement: themes > Life of a theme choice (a reload with a changed ui.theme)
#[test]
fn a_chosen_theme_stays_until_a_reload_reads_a_changed_theme() {
    let mut state = state_of(|_| {});
    send(&mut state, "/theme light");
    state.apply_reload(Settings::default(), Vec::new(), None);
    assert_eq!(
        state.theme().name(),
        "light",
        "the same ui.theme keeps the choice"
    );
    let mut changed = Settings::default();
    changed.ui.theme = Some("dark".into());
    state.apply_reload(changed, Vec::new(), None);
    assert_eq!(state.theme().name(), "dark");
}

// Scenario: themes > Syntax highlight > Language table
#[test]
fn the_language_table_names_and_extensions() {
    let rows: [(Language, &[&str], &[&str]); 17] = [
        (Language::Rust, &["rust", "rs"], &["a.rs"]),
        (Language::Python, &["python", "py"], &["a.py"]),
        (
            Language::JavaScript,
            &["javascript", "js", "jsx"],
            &["a.js", "a.mjs", "a.cjs", "a.jsx"],
        ),
        (
            Language::TypeScript,
            &["typescript", "ts", "tsx"],
            &["a.ts", "a.tsx"],
        ),
        (Language::Go, &["go", "golang"], &["a.go"]),
        (Language::C, &["c", "h"], &["a.c", "a.h"]),
        (
            Language::Cpp,
            &["cpp", "c++", "cc", "cxx", "hpp"],
            &["a.cpp", "a.cc", "a.cxx", "a.hpp"],
        ),
        (Language::Java, &["java"], &["a.java"]),
        (Language::Json, &["json", "jsonc"], &["a.json", "a.jsonc"]),
        (Language::Toml, &["toml"], &["a.toml"]),
        (Language::Yaml, &["yaml", "yml"], &["a.yaml", "a.yml"]),
        (Language::Markdown, &["markdown", "md"], &["a.md"]),
        (
            Language::Bash,
            &["bash", "sh", "shell", "zsh"],
            &["a.sh", "a.bash", "a.zsh"],
        ),
        (Language::Html, &["html", "htm"], &["a.html", "a.htm"]),
        (Language::Css, &["css"], &["a.css"]),
        (Language::Sql, &["sql"], &["a.sql"]),
        (Language::Diff, &["diff", "patch"], &["a.diff", "a.patch"]),
    ];
    for (language, names, paths) in rows {
        for name in names {
            assert_eq!(Language::from_label(name), Some(language), "{name}");
            assert_eq!(
                Language::from_label(&name.to_uppercase()),
                Some(language),
                "{name} in upper case"
            );
        }
        for path in paths {
            assert_eq!(Language::from_uri_or_path(path), Some(language), "{path}");
        }
    }
    assert_eq!(Language::from_label("brainfuck"), None);
    assert_eq!(Language::from_uri_or_path("/work/data.xyz"), None);
}

/// A state with no `ui.theme` in a terminal of `colorterm` and `term`.
fn state_in(
    edit: impl FnOnce(&mut Settings),
    colorterm: Option<&str>,
    term: Option<&str>,
) -> State {
    let mut state = state_of(edit);
    state.set_colour_environment(ColourEnvironment {
        colorterm: colorterm.map(str::to_owned),
        term: term.map(str::to_owned),
        ..ColourEnvironment::default()
    });
    state
}

fn truecolor_state(edit: impl FnOnce(&mut Settings)) -> State {
    state_in(edit, Some("truecolor"), None)
}

// Scenario: themes > Built-in themes > Default theme on a truecolor terminal
#[test]
fn the_default_theme_on_a_truecolor_terminal_is_terminal() {
    let state = truecolor_state(|_| {});
    assert_eq!(state.theme().name(), "terminal");
    // The output writes no colour above the 16 ANSI colours.
    assert_eq!(state.colour_depth(), Depth::Ansi16);
}

// Scenario: themes > Built-in themes > Default theme at 256 colours
#[test]
fn the_default_theme_at_256_colours_is_terminal() {
    let state = state_in(|_| {}, None, Some("xterm-256color"));
    assert_eq!(state.theme().name(), "terminal");
}

// Scenario: themes > Theme setting > Unknown theme on a truecolor terminal
#[test]
fn an_unknown_theme_on_a_truecolor_terminal_gives_terminal() {
    let state = truecolor_state(|settings| settings.ui.theme = Some("solar".into()));
    assert!(
        state
            .notes()
            .iter()
            .any(|note| note.text == "Unknown theme solar. Using terminal.")
    );
    assert_eq!(state.theme().name(), "terminal");
}

// Scenario: themes > Theme setting > Terminal theme on a truecolor terminal
#[test]
fn the_terminal_theme_wins_over_the_default_on_a_truecolor_terminal() {
    let state = truecolor_state(|settings| settings.ui.theme = Some("terminal".into()));
    assert_eq!(state.theme().name(), "terminal");
    // The output writes no colour above the 16 ANSI colours.
    assert_eq!(state.colour_depth(), Depth::Ansi16);
}

// Scenario: themes > Theme setting > Duet theme on a truecolor terminal
#[test]
fn the_duet_theme_on_a_truecolor_terminal_is_duet() {
    let state = truecolor_state(|settings| settings.ui.theme = Some("duet".into()));
    assert_eq!(state.colour_depth(), Depth::TrueColor);
    assert_eq!(state.theme().name(), "duet");
}

// Scenario: themes > Theme setting > Duet theme on a 16-colour terminal
#[test]
fn the_duet_theme_on_a_16_colour_terminal_has_its_16_colour_values() {
    let state = state_in(
        |settings| settings.ui.theme = Some("duet".into()),
        None,
        None,
    );
    assert_eq!(state.colour_depth(), Depth::Ansi16);
    assert_eq!(state.theme().name(), "duet");
    assert_eq!(
        state.theme().value(Role::Avatar),
        Value::parse("bright_green bold").unwrap()
    );
}

// Scenario: themes > Faults of a custom theme > Broken theme file on a truecolor terminal
#[test]
fn a_broken_theme_file_on_a_truecolor_terminal_gives_terminal() {
    let mut state = truecolor_state(|settings| settings.ui.theme = Some("sea".into()));
    state.set_theme_files(vec![ThemeFile {
        name: "sea".into(),
        source: Err("line 2: invalid table header".into()),
    }]);
    let note = state
        .notes()
        .iter()
        .find(|note| note.text.contains("themes/sea.toml"))
        .expect("a note");
    assert!(note.text.contains("line 2"));
    assert_eq!(state.theme().name(), "terminal");
}

/// The Duet table: the swatch, its dark and light values, and its roles.
const DUET_TABLE: [(&str, &str, &str, &[&str]); 27] = [
    ("canvas", "#111214", "#fcfcfb", &["canvas_background"]),
    (
        "fg",
        "#e4e6e9",
        "#1b1d20",
        &["text", "agent", "syntax_operator"],
    ),
    ("strong", "#ffffff", "#000000", &["user", "selection_text"]),
    ("thought", "#bcc1c8", "#454a52", &["thought"]),
    (
        "dim",
        "#90959d",
        "#5e636b",
        &[
            "text_dim",
            "diff_context",
            "mode_default",
            "syntax_comment",
            "syntax_punctuation",
            "border",
            "gutter",
            "tool_text",
        ],
    ),
    (
        "jade",
        "#3fd6a0",
        "#0a7350",
        &["accent", "border_focus", "avatar"],
    ),
    (
        "amber",
        "#ffb02e",
        "#8a5300",
        &["attention", "warning", "mode_other"],
    ),
    ("user_bg", "#1f2227", "#eef0f2", &["user_background"]),
    ("thought_bg", "#18191c", "#f3f4f5", &["thought_background"]),
    ("attn_bg", "#201a10", "#fff5e3", &["attention_background"]),
    ("sel_bg", "#24272c", "#e9ebee", &["selection_background"]),
    ("green", "#7fd896", "#1d6b35", &["success"]),
    ("red", "#f58a84", "#a8302b", &["error"]),
    (
        "info",
        "#8fc0ef",
        "#235f96",
        &["info", "link", "syntax_function"],
    ),
    ("match_bg", "#4f4318", "#f5e3a3", &["match_background"]),
    (
        "match_cur_bg",
        "#15573f",
        "#a8e8cf",
        &["match_current_background"],
    ),
    ("add", "#9ae0ad", "#1f6436", &["diff_added"]),
    ("del", "#f5a3a3", "#9b2a2e", &["diff_removed"]),
    ("add_bg", "#15281d", "#e7f4ea", &["diff_added_background"]),
    ("del_bg", "#2f1a1c", "#fbeaea", &["diff_removed_background"]),
    (
        "add_word",
        "#234a32",
        "#c9e9d1",
        &["diff_added_word_background"],
    ),
    (
        "del_word",
        "#552a2d",
        "#f3cfd0",
        &["diff_removed_word_background"],
    ),
    ("code_bg", "#18191c", "#f3f4f5", &["code_background"]),
    ("kw", "#c9b2f5", "#5e3fa3", &["syntax_keyword", "shell"]),
    ("str", "#a9d6a0", "#2d6a1b", &["syntax_string"]),
    (
        "num",
        "#e9c48a",
        "#6e5220",
        &["syntax_number", "syntax_constant"],
    ),
    ("type", "#8fd9c4", "#0d6650", &["syntax_type"]),
];

/// The Duet 16-colour table: the swatch and its dark and light values.
const DUET_16_TABLE: [(&str, &str, &str); 27] = [
    ("canvas", "default", "default"),
    ("fg", "default", "default"),
    ("strong", "default bold", "default bold"),
    ("thought", "default", "default"),
    ("dim", "default dim", "default dim"),
    ("jade", "bright_green", "green"),
    ("amber", "yellow", "yellow"),
    ("user_bg", "bright_black", "white"),
    ("thought_bg", "default", "default"),
    ("attn_bg", "default", "default"),
    ("sel_bg", "bright_black", "white"),
    ("green", "green", "green"),
    ("red", "red", "red"),
    ("info", "blue", "blue"),
    ("match_bg", "yellow", "yellow"),
    ("match_cur_bg", "green", "green"),
    ("add", "green", "green"),
    ("del", "red", "red"),
    ("add_bg", "default", "default"),
    ("del_bg", "default", "default"),
    ("add_word", "default reverse", "default reverse"),
    ("del_word", "default reverse", "default reverse"),
    ("code_bg", "default", "default"),
    ("kw", "magenta", "magenta"),
    ("str", "green", "green"),
    ("num", "yellow", "yellow"),
    ("type", "cyan", "cyan"),
];

/// The Duet style table.
const DUET_STYLES: [(&str, &str); 6] = [
    ("accent", "bold"),
    ("border_focus", "bold"),
    ("avatar", "bold"),
    ("attention", "bold"),
    ("thought", "italic"),
    ("link", "underline"),
];

fn duet(tone: Tone, depth: Depth) -> Theme {
    Theme::builtin_at("duet", tone, depth).expect("the theme duet")
}

/// The roles of the swatch `name` of the Duet table.
fn swatch_roles(name: &str) -> Vec<Role> {
    let row = DUET_TABLE
        .iter()
        .find(|row| row.0 == name)
        .expect("a swatch");
    row.3
        .iter()
        .map(|role| Role::from_name(role).expect("a role"))
        .collect()
}

// Scenario: themes > Duet theme > Duet table
#[test]
fn each_role_of_duet_has_the_rgb_value_of_its_swatch() {
    let mut covered = 0;
    for (tone, light) in [(Tone::Dark, false), (Tone::Light, true)] {
        let theme = duet(tone, Depth::TrueColor);
        for (swatch, dark_value, light_value, _) in DUET_TABLE {
            let text = if light { light_value } else { dark_value };
            let expected = Value::parse(text).expect("a colour").colour;
            for role in swatch_roles(swatch) {
                assert_eq!(
                    theme.given(role).colour,
                    expected,
                    "{swatch} {}",
                    role.name()
                );
                covered += 1;
            }
        }
    }
    assert_eq!(covered, 2 * Role::COUNT, "the table names each role once");
}

// Scenario: themes > Duet theme > Duet style table
#[test]
fn the_roles_of_the_duet_style_table_have_their_styles() {
    let theme = duet(Tone::Dark, Depth::TrueColor);
    for role in Role::ALL {
        let styles = theme.given(*role).styles;
        let expected = DUET_STYLES
            .iter()
            .find(|(name, _)| *name == role.name())
            .map(|(_, style)| *style);
        let shown = [
            (styles.bold, "bold"),
            (styles.italic, "italic"),
            (styles.underline, "underline"),
            (styles.dim, "dim"),
            (styles.reverse, "reverse"),
        ]
        .into_iter()
        .filter(|(on, _)| *on)
        .map(|(_, name)| name)
        .collect::<Vec<_>>();
        assert_eq!(
            shown,
            expected.into_iter().collect::<Vec<_>>(),
            "{}",
            role.name()
        );
    }
}

// Scenario: themes > Variant of the Duet theme > Duet on a light terminal
#[test]
fn duet_on_a_light_terminal_has_the_light_values() {
    let mut state = truecolor_state(|settings| settings.ui.theme = Some("duet".into()));
    state.set_colour_environment(ColourEnvironment {
        reported_background: Some((255, 255, 255)),
        colorterm: Some("truecolor".into()),
        ..ColourEnvironment::default()
    });
    let theme = state.theme();
    assert_eq!(
        theme.given(Role::CanvasBackground).colour,
        Colour::Rgb(0xfc, 0xfc, 0xfb)
    );
    assert_eq!(
        theme.value(Role::Avatar).colour,
        Colour::Rgb(0x0a, 0x73, 0x50)
    );
}

// Scenario: themes > Variant of the Duet theme > Duet on a dark terminal
#[test]
fn duet_on_a_dark_terminal_has_the_dark_values() {
    let mut state = truecolor_state(|settings| settings.ui.theme = Some("duet".into()));
    state.set_colour_environment(ColourEnvironment {
        reported_background: Some((0, 0, 0)),
        colorterm: Some("truecolor".into()),
        ..ColourEnvironment::default()
    });
    let theme = state.theme();
    assert_eq!(
        theme.given(Role::CanvasBackground).colour,
        Colour::Rgb(0x11, 0x12, 0x14)
    );
    assert_eq!(
        theme.value(Role::Avatar).colour,
        Colour::Rgb(0x3f, 0xd6, 0xa0)
    );
}

// Scenario: themes > Duet at 16 colours > Duet 16-colour table
#[test]
fn each_swatch_of_duet_at_16_colours_has_the_value_of_its_row() {
    for (tone, light) in [(Tone::Dark, false), (Tone::Light, true)] {
        let theme = duet(tone, Depth::Ansi16);
        for (swatch, dark_value, light_value) in DUET_16_TABLE {
            let text = if light { light_value } else { dark_value };
            let expected = Value::parse(text).expect("a value");
            for role in swatch_roles(swatch) {
                let given = theme.given(role);
                assert_eq!(given.colour, expected.colour, "{swatch} {}", role.name());
                // The styles of the row stay, under the Duet style table.
                let styles = given.styles;
                assert!(
                    !expected.styles.bold || styles.bold,
                    "{swatch} {} is bold",
                    role.name()
                );
                assert!(!expected.styles.dim || styles.dim, "{swatch} dim");
                assert!(
                    !expected.styles.reverse || styles.reverse,
                    "{swatch} reverse"
                );
            }
        }
    }
}

// Scenario: themes > Contrast > Duet needs no correction
#[test]
fn each_pair_of_duet_has_a_ratio_of_4_5_or_more_on_its_canvas() {
    let mut pairs: Vec<(Role, Role)> = vec![
        (Role::User, Role::UserBackground),
        (Role::SelectionText, Role::SelectionBackground),
        (Role::TextDim, Role::SelectionBackground),
        (Role::Text, Role::MatchBackground),
        (Role::Text, Role::MatchCurrentBackground),
        (Role::DiffAdded, Role::DiffAddedBackground),
        (Role::DiffAdded, Role::DiffAddedWordBackground),
        (Role::DiffRemoved, Role::DiffRemovedBackground),
        (Role::DiffRemoved, Role::DiffRemovedWordBackground),
        (Role::Text, Role::CodeBackground),
        (Role::Thought, Role::ThoughtBackground),
        (Role::Text, Role::AttentionBackground),
        (Role::TextDim, Role::AttentionBackground),
        (Role::User, Role::AttentionBackground),
        (Role::Attention, Role::AttentionBackground),
    ];
    pairs.extend(
        Role::ALL
            .iter()
            .copied()
            .filter(|role| role.name().starts_with("syntax_"))
            .map(|role| (role, Role::CodeBackground)),
    );
    for (tone, canvas) in [
        (Tone::Dark, (0x11, 0x12, 0x14)),
        (Tone::Light, (0xfc, 0xfc, 0xfb)),
    ] {
        let theme = duet(tone, Depth::TrueColor);
        assert_eq!(theme.reference(), canvas);
        for role in Role::ALL.iter().filter(|role| !role.is_background()) {
            let given = theme.given(*role).colour.rgb().expect("RGB");
            let ratio = contrast(given, canvas);
            assert!(ratio >= 4.5, "{tone:?} {} has {ratio}", role.name());
            assert_eq!(theme.value(*role), theme.given(*role), "no correction");
        }
        for (text, background) in &pairs {
            let fg = theme.given(*text).colour.rgb().expect("RGB");
            let bg = theme.given(*background).colour.rgb().expect("RGB");
            let ratio = contrast(fg, bg);
            assert!(
                ratio >= 4.5,
                "{tone:?}: {} on {} has {ratio}",
                text.name(),
                background.name()
            );
        }
    }
}

// Scenario: themes > New roles in the fixed themes > New role table
#[test]
fn the_new_roles_of_the_fixed_themes_have_the_values_of_their_rows() {
    for name in ["dark", "light", "dark-colorblind", "light-colorblind"] {
        let theme = Theme::builtin(name, Tone::Dark).expect("a fixed theme");
        for role in [
            Role::CanvasBackground,
            Role::ThoughtBackground,
            Role::AttentionBackground,
        ] {
            assert_eq!(theme.given(role), Value::DEFAULT, "{name} {}", role.name());
        }
        for (role, source) in [
            (Role::Attention, Role::Warning),
            (Role::Avatar, Role::Accent),
            (Role::Gutter, Role::TextDim),
            (Role::ToolText, Role::TextDim),
        ] {
            assert_eq!(
                theme.given(role),
                theme.given(source),
                "{name} {}",
                role.name()
            );
        }
    }
}

/// The values of each role of the theme in effect.
fn all_values(state: &State) -> Vec<Value> {
    Role::ALL
        .iter()
        .map(|role| state.theme().value(*role))
        .collect()
}

fn canvas(state: &State) -> Colour {
    state.theme().value(Role::CanvasBackground).colour
}

/// A state on a truecolor terminal that reported `background` at the start.
fn reported_state(edit: impl FnOnce(&mut Settings), background: (u8, u8, u8)) -> State {
    let mut state = state_of(edit);
    state.set_colour_environment(ColourEnvironment {
        reported_background: Some(background),
        colorterm: Some("truecolor".into()),
        ..ColourEnvironment::default()
    });
    state
}

// Scenario: themes > Live background change > Terminal turns light
#[test]
fn a_light_report_gives_the_terminal_theme_its_light_column() {
    let mut state = reported_state(
        |settings| settings.ui.theme = Some("terminal".into()),
        (0x1e, 0x1e, 0x1e),
    );
    assert_eq!(
        state.theme().value(Role::UserBackground).colour,
        Colour::Ansi(8)
    );
    let before = state.redraws();

    state.update(Event::PaletteReport(Tone::Light));

    assert_eq!(
        state.theme().value(Role::UserBackground).colour,
        Colour::Ansi(7)
    );
    assert!(state.redraws() > before, "the next frame draws every cell");
}

// Scenario: themes > Live background change > Duet turns dark
#[test]
fn a_dark_report_gives_duet_its_dark_canvas() {
    let mut state = reported_state(
        |settings| {
            settings.ui.theme = Some("duet".into());
            settings.ui.colors = Colors::TrueColor;
        },
        (255, 255, 255),
    );
    assert_eq!(canvas(&state), Colour::Rgb(0xfc, 0xfc, 0xfb));

    state.update(Event::PaletteReport(Tone::Dark));

    assert_eq!(canvas(&state), Colour::Rgb(0x11, 0x12, 0x14));
}

// Scenario: themes > Live background change > Custom theme with a base
#[test]
fn a_report_gives_a_custom_theme_with_a_base_the_values_of_the_new_background() {
    let mut state = reported_state(
        |settings| {
            settings.ui.theme = Some("sea".into());
            settings.ui.colors = Colors::TrueColor;
        },
        (0x1e, 0x1e, 0x1e),
    );
    state.set_theme_files(vec![file(
        "sea",
        "base = \"duet\"\n[colors]\naccent = \"#00aaff\"",
    )]);
    assert_eq!(canvas(&state), Colour::Rgb(0x11, 0x12, 0x14));

    state.update(Event::PaletteReport(Tone::Light));

    assert_eq!(state.theme().name(), "sea");
    assert_eq!(canvas(&state), Colour::Rgb(0xfc, 0xfc, 0xfb));
    let duet = Theme::builtin("duet", Tone::Light).expect("duet");
    assert_eq!(state.theme().value(Role::Text), duet.value(Role::Text));
    assert_ne!(state.theme().value(Role::Accent), duet.value(Role::Accent));
}

// Scenario: themes > Live background change > Same report again
#[test]
fn a_report_that_equals_the_background_changes_nothing() {
    let mut state = reported_state(
        |settings| settings.ui.theme = Some("terminal".into()),
        (0x1e, 0x1e, 0x1e),
    );
    let values = all_values(&state);
    let before = state.redraws();

    state.update(Event::PaletteReport(Tone::Dark));

    assert_eq!(all_values(&state), values);
    assert_eq!(state.redraws(), before, "the screen does not change");
}

// Scenario: themes > Live background change > Report after a reload
#[test]
fn a_report_after_a_reload_to_auto_changes_the_background() {
    let mut state = state_of(|settings| {
        settings.ui.background = Background::Dark;
        settings.ui.theme = Some("terminal".into());
    });
    let mut changed = Settings::default();
    changed.ui.animations = false;
    changed.ui.theme = Some("terminal".into());
    changed.ui.background = Background::Auto;
    state.apply_reload(changed, Vec::new(), None);
    assert_eq!(
        state.theme().value(Role::UserBackground).colour,
        Colour::Ansi(8)
    );

    state.update(Event::PaletteReport(Tone::Light));

    assert_eq!(
        state.theme().value(Role::UserBackground).colour,
        Colour::Ansi(7)
    );
}

// Scenario: themes > Reports that change nothing > Fixed theme
#[test]
fn a_report_does_not_change_a_fixed_theme() {
    for theme in ["dark", "light", "dark-colorblind", "light-colorblind"] {
        let mut state = state_of(|settings| settings.ui.theme = Some(theme.into()));
        let values = all_values(&state);
        let before = state.redraws();

        state.update(Event::PaletteReport(Tone::Light));
        state.update(Event::PaletteReport(Tone::Dark));

        assert_eq!(all_values(&state), values, "{theme}");
        assert_eq!(state.redraws(), before, "{theme}");
    }
}

// Scenario: themes > Reports that change nothing > Setting wins over the report
#[test]
fn the_dark_setting_wins_over_a_light_report() {
    let mut state = state_of(|settings| {
        settings.ui.background = Background::Dark;
        settings.ui.theme = Some("terminal".into());
    });
    let before = state.redraws();

    state.update(Event::PaletteReport(Tone::Light));

    assert_eq!(
        state.theme().value(Role::UserBackground).colour,
        Colour::Ansi(8)
    );
    assert_eq!(state.redraws(), before, "the screen does not change");
}

// Scenario: themes > Reports that change nothing > Light setting wins over the report
#[test]
fn the_light_setting_wins_over_a_dark_report() {
    let mut state = state_of(|settings| {
        settings.ui.background = Background::Light;
        settings.ui.theme = Some("duet".into());
        settings.ui.colors = Colors::TrueColor;
    });
    state.set_colour_environment(ColourEnvironment {
        colorterm: Some("truecolor".into()),
        ..ColourEnvironment::default()
    });
    assert_eq!(canvas(&state), Colour::Rgb(0xfc, 0xfc, 0xfb));
    let before = state.redraws();

    state.update(Event::PaletteReport(Tone::Dark));

    assert_eq!(canvas(&state), Colour::Rgb(0xfc, 0xfc, 0xfb));
    assert_eq!(state.redraws(), before, "the screen does not change");
}

// Scenario: themes > Live background change > Terminal turns light
#[test]
fn the_latest_report_wins_over_the_start_probe_and_the_variable() {
    assert_eq!(
        find_background(
            Background::Auto,
            Some(Tone::Light),
            Some((0, 0, 0)),
            Some("15;0")
        ),
        Tone::Light
    );
    assert_eq!(
        find_background(
            Background::Auto,
            Some(Tone::Dark),
            Some((255, 255, 255)),
            Some("0;15")
        ),
        Tone::Dark
    );
    assert_eq!(
        find_background(Background::Dark, Some(Tone::Light), None, None),
        Tone::Dark
    );
}
