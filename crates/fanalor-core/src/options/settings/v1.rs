//! Version 1 of the options, 0.5's: the display and the volumes in
//! `options.settings.ron`, the HUD's size in a `ui.settings.ron` of its own
//! beside it (d159) — read as one [`Settings`](super::Settings), and the
//! second file removed once a version 2 file holds it.

use crate::saves::Saves;

/// The version 0.5 wrote, both files alike.
pub(super) const VERSION: u32 = 1;

/// The file 0.5 kept the HUD's size in — on the web, the key
/// `/<game>/saves/ui.settings.ron`.
pub(super) const UI_FILE: &str = "ui.settings.ron";

/// What `ui.settings.ron` held.
#[derive(serde::Deserialize)]
struct UiFile {
    version: u32,
    #[serde(default = "super::one")]
    scale: f32,
}

/// The HUD size the version 1 pair kept: the scale in `ui.settings.ron`,
/// `1` when there is none. One that will not read is said, and is `1`: the
/// display and the volumes beside it still are the player's.
pub(super) fn ui_scale(saves: &Saves) -> f32 {
    match saves.load_file::<UiFile>(UI_FILE) {
        Ok(Some(file)) if file.version == VERSION => file.scale,
        Ok(Some(file)) => {
            log::warn!(
                "{UI_FILE} is version {}, beside a version {VERSION} {}; drawing the UI as authored",
                file.version,
                super::OPTIONS_FILE
            );
            1.0
        }
        Ok(None) => 1.0,
        Err(e) => {
            log::warn!("{e}; drawing the UI as authored");
            1.0
        }
    }
}

/// Says that a `ui.settings.ron` with no options file beside it is not
/// read. 0.5's screen wrote the options first, so one alone is one whose
/// options failed to write; its scale alone is not a `Settings`, whose
/// display would then override the game's own.
pub(super) fn warn_if_alone(saves: &Saves) {
    if let Ok(Some(_)) = saves.read_text(UI_FILE) {
        log::warn!(
            "{UI_FILE} has no {} beside it; the HUD size it keeps is not read",
            super::OPTIONS_FILE
        );
    }
}

/// Removes `ui.settings.ron`, now that a version 2 file holds its scale. A
/// removal that fails is said: a version 2 file never reads it, and the
/// next save tries again.
pub(super) fn forget(saves: &Saves) {
    if let Err(e) = saves.remove_file(UI_FILE) {
        log::warn!("could not remove 0.5's {UI_FILE}: {e}");
    }
}
