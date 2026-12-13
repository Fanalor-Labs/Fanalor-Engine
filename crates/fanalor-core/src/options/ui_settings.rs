//! What an options screen keeps of the UI: its scale, the player's "HUD
//! size", in a file of its own beside the display and the volumes.

use crate::app::Tick;
use crate::saves::{SaveError, Saves};

use super::settings::{SettingsError, VERSION};

/// The file the UI's settings are kept in, beside
/// [`OPTIONS_FILE`](super::OPTIONS_FILE) — on the web, the key
/// `/<game>/saves/ui.settings.ron`.
pub const UI_OPTIONS_FILE: &str = "ui.settings.ron";

/// The UI as the player chose it: how big the HUD is drawn.
///
/// Its own file, not a field of [`Settings`](super::Settings): that struct
/// is built field by field, so a field more would break the games that
/// build it. `#[non_exhaustive]` so this one can grow — start from
/// [`UiSettings::default`] or [`UiSettings::current`] and set the fields.
/// Every field but the version has a default, so a file written before a
/// field existed still reads.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[non_exhaustive]
pub struct UiSettings {
    /// The format version; must equal [`VERSION`], the options' format.
    pub version: u32,
    /// The multiplier on every UI point
    /// ([`UiControls::set_scale`](fanalor_scene::UiControls::set_scale)):
    /// `1` draws the HUD as authored.
    #[serde(default = "one")]
    pub scale: f32,
}

fn one() -> f32 {
    1.0
}

impl Default for UiSettings {
    fn default() -> Self {
        Self {
            version: VERSION,
            scale: 1.0,
        }
    }
}

impl UiSettings {
    /// The settings `saves`' folder holds, or `None` before any were kept.
    pub fn load(saves: &Saves) -> Result<Option<Self>, SettingsError> {
        let Some(settings) = saves
            .load_file::<Self>(UI_OPTIONS_FILE)
            .map_err(SettingsError::Storage)?
        else {
            return Ok(None);
        };
        if settings.version != VERSION {
            return Err(SettingsError::UnsupportedVersion(settings.version));
        }
        Ok(Some(settings))
    }

    /// Keeps these settings in `saves`' folder.
    pub fn save(&self, saves: &Saves) -> Result<(), SaveError> {
        saves.save_file(UI_OPTIONS_FILE, self)
    }

    /// The settings the game runs with now: the scale a tick last set.
    pub fn current(tick: &Tick<'_>) -> Self {
        Self {
            version: VERSION,
            scale: tick.ui.scale(),
        }
    }

    /// Sets the UI's scale, from the next frame on. One
    /// [`UiControls::check_scale`](fanalor_scene::UiControls::check_scale)
    /// refuses — a file edited by hand — is said, and the scale stays.
    pub fn apply(&self, tick: &mut Tick<'_>) {
        tick.ui.set_scale(self.scale);
    }

    /// Reads the kept settings and applies them, as
    /// [`Settings::apply_saved`](super::Settings::apply_saved) does — which
    /// calls this. Nothing kept is nothing to do; a file that will not read
    /// is a warning, and the UI is drawn as authored. Answers what was
    /// applied: `None` with nothing kept, a file that will not read, or a
    /// scale `UiControls::set_scale` refused (a file edited by hand, said
    /// there), the scale left as it was.
    pub fn apply_saved(tick: &mut Tick<'_>) -> Option<Self> {
        tick.saves.dir()?;
        match Self::load(tick.saves) {
            Ok(Some(settings)) => {
                settings.apply(tick);
                (tick.ui.scale() == settings.scale).then_some(settings)
            }
            Ok(None) => None,
            Err(e) => {
                log::warn!("{UI_OPTIONS_FILE}: {e}; drawing the UI as authored");
                None
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_scale_round_trips_and_another_version_is_refused() {
        let scratch = fanalor_testkit::scratch_root();
        let saves = Saves::in_dir(&scratch);
        assert!(UiSettings::load(&saves).expect("reads").is_none());
        let mut settings = UiSettings {
            scale: 1.25,
            ..UiSettings::default()
        };
        settings.save(&saves).expect("saves");
        assert_eq!(
            UiSettings::load(&saves).expect("reads"),
            Some(settings.clone())
        );
        settings.version = 7;
        settings.save(&saves).expect("saves");
        assert!(matches!(
            UiSettings::load(&saves),
            Err(SettingsError::UnsupportedVersion(7))
        ));
    }

    #[test]
    fn a_file_without_the_scale_reads_as_one() {
        let scratch = fanalor_testkit::scratch_root();
        let saves = Saves::in_dir(&scratch);
        saves
            .write_text(UI_OPTIONS_FILE, "(version: 1)")
            .expect("writes");
        let settings = UiSettings::load(&saves).expect("reads").expect("one");
        assert_eq!(settings.scale, 1.0);
    }
}
