//! The theme files of the `themes` capability, read from temporary
//! directories.

use std::fs;

use lott_core::settings::Overrides;
use lott_core::theme::{Catalog, Colour, Role, ThemeEntry, Tone};
use lott_host::{Config, Environment, read_theme_files};

fn write(dir: &std::path::Path, relative: &str, text: &str) {
    let path = dir.join(relative);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

// Scenario: themes > Custom theme files > Theme beside the configuration file
#[test]
fn a_theme_file_beside_the_configuration_file_gives_its_theme() {
    let home = tempfile::tempdir().unwrap();
    let directory = home.path().join(".config/lott");
    write(&directory, "config.toml", "[ui]\ntheme = \"sea\"\n");
    write(
        &directory,
        "themes/sea.toml",
        "base = \"dark\"\n\n[colors]\naccent = \"#00aaff\"\n",
    );
    let environment: Environment = [("HOME", home.path().as_os_str())].into_iter().collect();
    let loaded = Config::load(None, Overrides::default(), &environment).unwrap();
    assert_eq!(loaded.config.settings().ui.theme.as_deref(), Some("sea"));
    let path = loaded.config.file().unwrap().path.clone();

    let files = read_theme_files(path.parent().unwrap());
    let (catalog, notes) = Catalog::from_files(files);

    assert!(notes.is_empty());
    let theme = catalog.theme("sea", Tone::Dark).expect("the theme sea");
    assert_eq!(theme.value(Role::Accent).colour, Colour::Rgb(0, 0xaa, 0xff));
}

// Scenario: themes > Faults of a custom theme > Broken theme file
#[test]
fn a_file_that_is_not_toml_gives_the_line_of_its_fault() {
    let home = tempfile::tempdir().unwrap();
    write(home.path(), "themes/sea.toml", "base = \"dark\"\n[colors\n");

    let files = read_theme_files(home.path());
    let (catalog, notes) = Catalog::from_files(files);

    assert_eq!(notes.len(), 1);
    assert!(
        notes[0].starts_with("themes/sea.toml: line 2"),
        "{}",
        notes[0]
    );
    assert!(catalog.theme("sea", Tone::Dark).is_none());
}

// Scenario: themes > Colour values > Colour value table
#[test]
fn a_toml_integer_is_an_index_of_the_palette() {
    let home = tempfile::tempdir().unwrap();
    write(
        home.path(),
        "themes/idx.toml",
        "[colors]\naccent = 214\ninfo = \"214 underline\"\n",
    );

    let files = read_theme_files(home.path());
    let source = files[0].source.as_ref().unwrap();
    assert!(
        source
            .colours
            .contains(&("accent".to_owned(), ThemeEntry::Integer(214)))
    );
    let (catalog, _) = Catalog::from_files(files);
    let theme = catalog.theme("idx", Tone::Dark).unwrap();
    assert_eq!(theme.value(Role::Accent).colour, Colour::Indexed(214));
    assert!(theme.value(Role::Info).styles.underline);
}

// Scenario: themes > Custom theme files > New file while lott runs
#[test]
fn a_file_that_appears_later_shows_in_the_next_read() {
    let home = tempfile::tempdir().unwrap();
    assert!(read_theme_files(home.path()).is_empty());
    write(
        home.path(),
        "themes/sea.toml",
        "[colors]\naccent = \"magenta\"\n",
    );
    write(home.path(), "themes/notes.txt", "not a theme");
    let names: Vec<String> = read_theme_files(home.path())
        .into_iter()
        .map(|f| f.name)
        .collect();
    assert_eq!(names, ["sea"]);
}

// Scenario: themes > Life of a theme choice > Next run
#[test]
fn reading_the_theme_files_leaves_the_configuration_file_as_it_was() {
    let home = tempfile::tempdir().unwrap();
    let directory = home.path().join(".config/lott");
    write(&directory, "config.toml", "[ui]\ntheme = \"dark\"\n");
    let before = fs::read(directory.join("config.toml")).unwrap();
    let environment: Environment = [("HOME", home.path().as_os_str())].into_iter().collect();
    let mut loaded = Config::load(None, Overrides::default(), &environment).unwrap();
    let _ = read_theme_files(&directory);
    let _ = loaded.config.reload();
    assert_eq!(fs::read(directory.join("config.toml")).unwrap(), before);
}
