//! What an options screen keeps besides the controls: the display, the
//! graphics' quality, the volumes, the HUD's size and the language, one file
//! in the player's folder, applied when the game starts.

mod known;
mod v1;

use std::collections::BTreeMap;
use std::time::Duration;

use crate::app::Tick;
use crate::graphics::GraphicsQuality;
use crate::saves::{SaveError, Saves};
use crate::window::Fullscreen;

/// The file the settings are kept in, beside the save slots — on the web,
/// the key `/<game>/saves/options.settings.ron`.
pub const OPTIONS_FILE: &str = "options.settings.ron";

/// The format version this build writes. It reads this one and version 1,
/// 0.5's, whose HUD size was a file of its own beside it.
pub const VERSION: u32 = 2;

/// The display, the graphics' quality, the volumes, the HUD's size and the
/// language as the player chose them.
///
/// Every field but the version has a default, so a file written before a
/// field existed still reads.
///
/// Non-exhaustive: a 0.6.x patch may add a field, so outside this crate it is
/// made from `Default` (or its constructor) and changed field by field or
/// through its `with_…` setters where it has them; a struct literal does not
/// compile (stage 173b, docs/decisions/173b-from-0-6-a-patch-keeps-the-api.md):
///
/// ```compile_fail
/// use fanalor_core::options::Settings as S;
///
/// fn rebuilt(s: S) -> S {
///     S {
///         version: s.version,
///         fullscreen: s.fullscreen,
///         windowed_size: s.windowed_size,
///         vsync: s.vsync,
///         volumes: s.volumes,
///         ui_scale: s.ui_scale,
///         language: s.language,
///         quality: s.quality,
///     }
/// }
/// ```
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[non_exhaustive]
pub struct Settings {
    /// The format version; [`VERSION`] once read.
    pub version: u32,
    /// How the window fills the screen: a window if the file names a way this
    /// build does not know, which is said, and the rest of it is read.
    #[serde(default, deserialize_with = "known::or_default")]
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
    /// The HUD size the player chose: the multiplier on every UI point
    /// ([`UiControls::set_scale`](fanalor_scene::UiControls::set_scale)),
    /// `1` the HUD as authored. `None` — the player never chose one — keeps
    /// whatever scale the game set: a scale the game set is not the
    /// player's to keep (d159), so it is never written here.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ui_scale: Option<f32>,
    /// The language the player chose, as its table is named (`es`,
    /// `pt-BR`): [`apply`](Self::apply) switches
    /// [`tick.locale`](crate::Tick::locale) to it. `None` — the player
    /// never chose one — leaves the language the game starts in, or sets,
    /// and is never written here: a file from before 0.6.2 reads as one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
    /// The quality of the 3D picture the player chose: [`apply`](Self::apply)
    /// sets [`tick.graphics`](crate::Tick::graphics) to it. `None` — the
    /// player never chose one — leaves the platform's, or the one the game
    /// set, and is never written here: a file from before 0.7 reads as one,
    /// and 0.6 reads a file that has one and passes over it. A level this
    /// build does not know — a later version's, a typing mistake — is `None`
    /// too, which is said, and the rest of the file is read.
    #[serde(
        default,
        deserialize_with = "known::or_default",
        skip_serializing_if = "Option::is_none"
    )]
    pub quality: Option<GraphicsQuality>,
}

fn on() -> bool {
    true
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            version: VERSION,
            fullscreen: Fullscreen::Windowed,
            windowed_size: None,
            vsync: true,
            volumes: BTreeMap::new(),
            ui_scale: None,
            language: None,
            quality: None,
        }
    }
}

/// Why the settings could not be read.
///
/// Non-exhaustive: a 0.6.x patch may add a variant, so a `match` on it outside
/// this crate keeps a `_` arm. One naming every variant does not compile (stage
/// 173b, docs/decisions/173b-from-0-6-a-patch-keeps-the-api.md):
///
/// ```compile_fail
/// use fanalor_core::options::SettingsError as E;
///
/// fn every(error: &E) -> u8 {
///     match error {
///         E::Storage(..) | E::UnsupportedVersion(..) => 0,
///     }
/// }
/// ```
#[derive(Debug)]
#[non_exhaustive]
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
    /// [`VERSION`] value; the next [`save`](Self::save) writes it so. A
    /// version 2 file is read alone, whatever is beside it.
    pub fn load(saves: &Saves) -> Result<Option<Self>, SettingsError> {
        let Some(mut settings) = saves
            .load_file::<Self>(OPTIONS_FILE)
            .map_err(SettingsError::Storage)?
        else {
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

    /// The settings the game runs with now: the window as it is and every
    /// bus's volume. What a screen starts from when nothing was kept.
    ///
    /// Its `ui_scale` is `None` whatever the UI's scale is: the scale a
    /// game set is the game's, and a screen that saved it would put it
    /// back over the game's own at the next start. A screen sets
    /// `ui_scale` when the player chooses a HUD size, and carries over
    /// the one [`load`](Self::load) or [`kept_ui_scale`](Self::kept_ui_scale)
    /// found. Its `quality` is `None` the same way, whatever 3D is drawn at.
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
            ui_scale: None,
            language: None,
            quality: None,
        }
    }

    /// The HUD size kept in `saves`' folder with nothing to hold it in
    /// version 2: the scale a `ui.settings.ron` holds when there is no
    /// options file beside it, or one that will not read — 0.5 kept and
    /// applied the HUD size alone so. `None` when there is none, or it
    /// will not read either (said). What [`apply_saved`](Self::apply_saved)
    /// applies and a screen carries into its next save, which removes the
    /// file; said once a run.
    pub fn kept_ui_scale(saves: &Saves) -> Option<f32> {
        v1::lone_ui_scale(saves)
    }

    /// The volume kept for `bus`, `1` when none was.
    pub fn volume(&self, bus: &str) -> f32 {
        self.volumes.get(bus).copied().unwrap_or(1.0)
    }

    /// Asks the window for the display, sets every bus kept, the UI's
    /// scale if one is — from the next frame on, as `tick.window` and
    /// `tick.ui` do — and the graphics' quality if one is, and switches
    /// `tick.locale` to the language kept, if one is and its table is still
    /// there (one that is gone is said, and the game's language stays). A volume out of `0..=1`, or not a
    /// number, is kept in range. A `ui_scale` of `None` leaves the UI's
    /// scale as the game set it; one [`UiControls::check_scale`](fanalor_scene::UiControls::check_scale)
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
        if let Some(scale) = self.ui_scale {
            tick.ui.set_scale(scale);
        }
        if let Some(quality) = self.quality {
            tick.graphics.set_quality(quality);
        }
        if let Some(language) = &self.language {
            apply_language(tick, language);
        }
    }

    /// Reads the kept settings and applies them: what a game calls when it
    /// starts, before or after setting a scale of its own — a HUD size the
    /// player never chose leaves the game's. Nothing kept is nothing to
    /// do; a file that will not read is a warning, and the game runs as it
    /// opens. With no options file, or one that will not read, a HUD size
    /// kept alone ([`kept_ui_scale`](Self::kept_ui_scale)) is still
    /// applied, as 0.5 did.
    ///
    /// Answers the settings applied — `None` when no options file was
    /// kept or it would not read, even if a HUD size kept alone was; read
    /// that with `tick.ui.scale()`. Its `ui_scale`, when one was kept, is
    /// the scale the UI has now: the kept one, or, when `check_scale`
    /// refused it, the one the UI already had.
    pub fn apply_saved(tick: &mut Tick<'_>) -> Option<Self> {
        // No folder (a test's `App::default`): nothing kept, nothing said.
        tick.saves.dir()?;
        let failed = match Self::load(tick.saves) {
            Ok(Some(mut settings)) => {
                settings.apply(tick);
                match settings.ui_scale {
                    Some(_) => {
                        let scale = tick.ui.scale();
                        settings.ui_scale = Some(scale);
                        log::info!("applied the player's options, the HUD size {scale}");
                    }
                    None => log::info!("applied the player's options; the HUD size is the game's"),
                }
                return Some(settings);
            }
            Ok(None) => None,
            Err(e) => Some(e),
        };
        if let Some(e) = failed {
            log::warn!("{e}; running with the defaults");
        }
        if let Some(scale) = Self::kept_ui_scale(tick.saves) {
            tick.ui.set_scale(scale);
        }
        None
    }
}

/// Switches `tick.locale` to `language`, the player's, if a table is there
/// for it.
fn apply_language(tick: &mut Tick<'_>, language: &str) {
    if tick.locale.language() == language {
        return;
    }
    if tick.locale.languages().iter().any(|l| l == language) {
        tick.locale.set_language(language);
    } else {
        log::warn!(
            "the language kept, {language:?}, has no table; the game stays in {:?}",
            tick.locale.language()
        );
    }
}

#[cfg(test)]
mod tests;
