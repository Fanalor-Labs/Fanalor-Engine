//! Version 1 of the options, 0.5's: the display and the volumes in
//! `options.settings.ron`, the HUD's size in a `ui.settings.ron` of its own
//! beside it (d159) — read as one [`Settings`](super::Settings), and the
//! second file removed once a version 2 file holds it.

use std::sync::atomic::{AtomicBool, Ordering};

use crate::saves::Saves;

/// The version 0.5 wrote, both files alike.
pub(super) const VERSION: u32 = 1;

/// The file 0.5 kept the HUD's size in — on the web, the key
/// `/<game>/saves/ui.settings.ron`.
pub(super) const UI_FILE: &str = "ui.settings.ron";

/// What `ui.settings.ron` held. 0.5 wrote it only once the player moved
/// the HUD size, so a file there is the player's choice.
#[derive(serde::Deserialize)]
struct UiFile {
    version: u32,
    #[serde(default = "one")]
    scale: f32,
}

fn one() -> f32 {
    1.0
}

/// Whether a run has said it applied a `ui.settings.ron` alone: a game may
/// call [`Settings::apply_saved`](super::Settings::apply_saved) and open
/// its screen many times, and once is enough to know.
static ALONE_SAID: AtomicBool = AtomicBool::new(false);

/// Where `ui.settings.ron` is, for a message.
fn where_is(saves: &Saves) -> String {
    saves
        .path_of_file(UI_FILE)
        .map_or_else(|_| UI_FILE.to_owned(), |path| path.display().to_string())
}

/// The scale `ui.settings.ron` holds, `None` with no such file. One that
/// will not read, or of another version, is said and is `None`: the
/// display and the volumes it may be beside are still the player's.
fn read(saves: &Saves) -> Option<f32> {
    match saves.load_file::<UiFile>(UI_FILE) {
        Ok(Some(file)) if file.version == VERSION => Some(file.scale),
        Ok(Some(file)) => {
            log::warn!(
                "{} is version {}, not {VERSION}; its HUD size is not read",
                where_is(saves),
                file.version
            );
            None
        }
        Ok(None) => None,
        Err(e) => {
            log::warn!("{e}; its HUD size is not read");
            None
        }
    }
}

/// The HUD size the version 1 pair kept: the scale in the
/// `ui.settings.ron` beside the options file, `None` without one.
pub(super) fn ui_scale(saves: &Saves) -> Option<f32> {
    read(saves)
}

/// The HUD size a `ui.settings.ron` keeps with no readable options file
/// beside it: 0.5 applied it alone, and so does 0.6 until a save holds
/// it. Said once a run.
pub(super) fn lone_ui_scale(saves: &Saves) -> Option<f32> {
    let scale = read(saves)?;
    if !ALONE_SAID.swap(true, Ordering::Relaxed) {
        log::warn!(
            "the HUD size {scale} kept alone in {}: applied; the next save keeps it in {}",
            where_is(saves),
            super::OPTIONS_FILE
        );
    }
    Some(scale)
}

/// Removes `ui.settings.ron`, now that a version 2 file holds what it
/// held. A removal that fails is said, and harmless: a version 2 file
/// never reads it, and the next save tries again.
pub(super) fn forget(saves: &Saves) {
    if let Err(e) = saves.remove_file(UI_FILE) {
        log::warn!("could not remove 0.5's {UI_FILE}: {e}");
    }
}
