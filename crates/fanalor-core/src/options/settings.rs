//! What an options screen keeps besides the controls: the display, the
//! volumes and the HUD's size, one file in the player's folder, applied
//! when the game starts.

mod v1;

use std::collections::BTreeMap;
use std::time::Duration;

use crate::app::Tick;
use crate::saves::{SaveError, Saves};
use crate::window::Fullscreen;

/// The file the settings are kept in, beside the save slots — on the web,
/// the key `/<game>/saves/options.settings.ron`.
pub const OPTIONS_FILE: &str = "options.settings.ron";

/// The format version this build writes. It reads this one and version 1,
/// 0.5's, whose HUD size was a file of its own beside it.
pub const VERSION: u32 = 2;

/// The display, the volumes and the HUD's size as the player chose them.
///
/// Every field but the version has a default, so a file written before a
/// field existed still reads.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Settings {
    /// The format version; [`VERSION`] once read.
    pub version: u32,
    /// How the window fills the screen.
    #[serde(default)]
    pub fullscreen: Fullscreen,
    /// The windowed size chosen, in physical pixels; `None` keeps the size
    /// the window opens at.
    #[serde(default)]
    pub windowed_size: Option<(u32, u32)>,
    /// Whether frames wait for the display's refresh.
    #[serde(default = "on")]
    pub vsync: bool,
    /// Each bus's volume, by name, `0` to `1`.
    #[serde(default)]
    pub volumes: BTreeMap<String, f32>,
    /// The player's HUD size: the multiplier on every UI point
    /// ([`UiControls::set_scale`](fanalor_scene::UiControls::set_scale)).
    /// `1` draws the HUD as authored.
    #[serde(default = "one")]
    pub ui_scale: f32,
}

fn on() -> bool {
    true
}

fn one() -> f32 {
    1.0
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            version: VERSION,
            fullscreen: Fullscreen::Windowed,
            windowed_size: None,
            vsync: true,
            volumes: BTreeMap::new(),
            ui_scale: 1.0,
        }
    }
}

/// Why the settings could not be read.
#[derive(Debug)]
pub enum SettingsError {
    /// The file could not be reached or did not parse.
    Storage(SaveError),
    /// The file is a version this build does not read.
    UnsupportedVersion(u32),
}

impl std::fmt::Display for SettingsError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Storage(e) => write!(f, "the options: {e}"),
            Self::UnsupportedVersion(found) => write!(
                f,
                "the options file is version {found}; this build reads {} and {VERSION}",
                v1::VERSION
            ),
        }
    }
}

impl std::error::Error for SettingsError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Storage(e) => Some(e),
            Self::UnsupportedVersion(_) => None,
        }
    }
}

impl Settings {
    /// The settings `saves`' folder holds, or `None` before any were kept.
    ///
    /// A version 1 file is read with the `ui.settings.ron` 0.5 kept the
    /// HUD's size in beside it (on the web, both keys), as one version
    /// [`VERSION`] value; the next [`save`](Self::save) writes it so.
    pub fn load(saves: &Saves) -> Result<Option<Self>, SettingsError> {
        let Some(mut settings) = saves
            .load_file::<Self>(OPTIONS_FILE)
            .map_err(SettingsError::Storage)?
        else {
            v1::warn_if_alone(saves);
            return Ok(None);
        };
        match settings.version {
            VERSION => {}
            v1::VERSION => {
                settings.ui_scale = v1::ui_scale(saves);
                settings.version = VERSION;
            }
            other => return Err(SettingsError::UnsupportedVersion(other)),
        }
        Ok(Some(settings))
    }

    /// Keeps these settings in `saves`' folder; once they are written,
    /// removes 0.5's `ui.settings.ron`, which they hold now. A write that
    /// fails leaves both files as they were.
    pub fn save(&self, saves: &Saves) -> Result<(), SaveError> {
        saves.save_file(OPTIONS_FILE, self)?;
        v1::forget(saves);
        Ok(())
    }

    /// The settings the game runs with now: the window as it is, every
    /// bus's volume and the UI's scale. What a screen starts from when
    /// nothing was kept.
    pub fn current(tick: &Tick<'_>) -> Self {
        let buses = tick.audio.buses();
        let volumes = buses
            .names()
            .filter_map(|name| {
                let bus = buses.find(name)?;
                Some((name.to_owned(), tick.audio.bus_volume(bus)))
            })
            .collect();
        Self {
            version: VERSION,
            fullscreen: tick.window.fullscreen(),
            windowed_size: None,
            vsync: tick.window.vsync(),
            volumes,
            ui_scale: tick.ui.scale(),
        }
    }

    /// The volume kept for `bus`, `1` when none was.
    pub fn volume(&self, bus: &str) -> f32 {
        self.volumes.get(bus).copied().unwrap_or(1.0)
    }

    /// Asks the window for the display, sets every bus kept and the UI's
    /// scale — from the next frame on, as `tick.window` and `tick.ui` do. A
    /// volume out of `0..=1`, or not a number, is kept in range; a scale
    /// [`UiControls::check_scale`](fanalor_scene::UiControls::check_scale)
    /// refuses — a file edited by hand — is said once, and the scale stays.
    pub fn apply(&self, tick: &mut Tick<'_>) {
        if let Some((width, height)) = self.windowed_size {
            tick.window.set_size(width, height);
        }
        tick.window.set_fullscreen(self.fullscreen);
        tick.window.set_vsync(self.vsync);
        for (name, volume) in &self.volumes {
            let volume = if volume.is_finite() {
                volume.clamp(0.0, 1.0)
            } else {
                1.0
            };
            let bus = tick.audio.bus(name);
            tick.audio.set_bus_volume(bus, volume, Duration::ZERO);
        }
        tick.ui.set_scale(self.ui_scale);
    }

    /// Reads the kept settings and applies them: what a game calls when it
    /// starts. Nothing kept is nothing to do; a file that will not read is
    /// a warning, and the game runs as it opens.
    ///
    /// Answers what was applied — `None` when nothing was kept or it would
    /// not read — its `ui_scale` the scale the UI now has: the one kept,
    /// or, when `check_scale` refused it, the one the UI already had.
    pub fn apply_saved(tick: &mut Tick<'_>) -> Option<Self> {
        // No folder (a test's `App::default`): nothing kept, nothing said.
        tick.saves.dir()?;
        match Self::load(tick.saves) {
            Ok(Some(mut settings)) => {
                settings.apply(tick);
                settings.ui_scale = tick.ui.scale();
                log::info!(
                    "applied the player's options, the HUD size {}",
                    settings.ui_scale
                );
                Some(settings)
            }
            Ok(None) => None,
            Err(e) => {
                log::warn!("{e}; running with the defaults");
                None
            }
        }
    }
}

#[cfg(test)]
mod tests;
