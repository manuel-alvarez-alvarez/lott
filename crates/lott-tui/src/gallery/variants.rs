//! The scenes of the group `variants`: four scenes of the other groups, each
//! drawn once for each variant of the table, and the screen that is too small.

use lott_core::State;

use super::{Depth, Icons, Look, Scene, Setup, chrome, dialogs, sheets, transcript};

/// Build the state of a scene.
type Build = fn(&Setup) -> State;

pub(super) fn scenes() -> Vec<Scene> {
    let bases: [(&str, &str, Build); 4] = [
        ("tool-rows", "cargo test", transcript::tool_rows),
        ("permission-edit", "Permission", dialogs::permission_edit),
        ("busy-turn", "12s", chrome::busy_turn),
        ("palette", "Commands", sheets::palette),
    ];
    let mut all = Vec::new();
    for (scene, text, build) in bases {
        for (variant, look) in variants() {
            let id = format!("variants-{scene}-{variant}");
            all.push(Scene::with_look(&id, text, look, build));
        }
    }
    all.push(Scene::with_look(
        "variants-too-small",
        "Terminal too small",
        Look::sized(39, 9),
        |setup| setup.session(),
    ));
    all
}

/// The variant table: the name of each variant, and the look that it keeps.
/// Each look changes one base setting.
fn variants() -> Vec<(&'static str, Look)> {
    vec![
        ("terminal", Look::themed("terminal")),
        ("light", Look::themed("light")),
        ("dark-colorblind", Look::themed("dark-colorblind")),
        ("light-colorblind", Look::themed("light-colorblind")),
        ("256", Look::depth(Depth::Ansi256)),
        ("16", Look::depth(Depth::Ansi16)),
        ("none", Look::depth(Depth::None)),
        ("nerd", Look::icons(Icons::Nerd)),
        ("ascii", Look::icons(Icons::Ascii)),
        ("40x10", Look::sized(40, 10)),
        ("120x36", Look::sized(120, 36)),
    ]
}
