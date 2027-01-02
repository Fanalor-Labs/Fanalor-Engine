//! What the lower levels of the player's graphics quality draw: each a most
//! over the project's own settings, which are the highest level's.

use super::{check, RenderSettings};
use crate::graphics::GraphicsQuality;

/// `default.render.ron`'s `quality`: what
/// [`GraphicsQuality::Medium`] and [`GraphicsQuality::Low`] draw at most.
/// [`GraphicsQuality::High`] has no entry: it is the file's own settings.
///
/// Non-exhaustive, as [`RenderSettings`] is: made from `Default` and changed
/// field by field.
///
/// ```compile_fail
/// use fanalor_core::QualityLevels as S;
///
/// fn rebuilt(s: S) -> S {
///     S { medium: s.medium, low: s.low }
/// }
/// ```
#[derive(Debug, Clone, Copy, Default, PartialEq, serde::Deserialize)]
#[serde(default, deny_unknown_fields)]
#[non_exhaustive]
pub struct QualityLevels {
    /// What [`GraphicsQuality::Medium`] draws at most.
    pub medium: QualityLevel,
    /// What [`GraphicsQuality::Low`] draws at most.
    pub low: QualityLevel,
}

/// The most one level draws of each setting. `None`, a field the file
/// leaves out, is the engine's for that level:
///
/// | | `medium` | `low` |
/// |---|---|---|
/// | `msaa` | 4 | 1 |
/// | `anisotropy` | 4 | 2 |
/// | `shadow_resolution` | 2048 | 1024 |
/// | `lamp_shadow_tiles` | 8 | 0 |
/// | `decal_limit` | 256 | 64 |
/// | `ambient_occlusion` | no | no |
///
/// Never more than the level above it draws, the project's own settings at
/// the top: [`RenderSettings::at`].
///
/// Non-exhaustive, as [`RenderSettings`] is: made from `Default` and changed
/// field by field.
///
/// ```compile_fail
/// use fanalor_core::QualityLevel as S;
///
/// fn rebuilt(s: S) -> S {
///     S {
///         msaa: s.msaa,
///         anisotropy: s.anisotropy,
///         shadow_resolution: s.shadow_resolution,
///         lamp_shadow_tiles: s.lamp_shadow_tiles,
///         decal_limit: s.decal_limit,
///         ambient_occlusion: s.ambient_occlusion,
///     }
/// }
/// ```
#[derive(Debug, Clone, Copy, Default, PartialEq, serde::Deserialize)]
#[serde(default, deny_unknown_fields)]
#[non_exhaustive]
pub struct QualityLevel {
    /// [`RenderSettings::msaa`] at most.
    #[serde(deserialize_with = "super::named")]
    pub msaa: Option<u32>,
    /// [`RenderSettings::anisotropy`] at most.
    #[serde(deserialize_with = "super::named")]
    pub anisotropy: Option<u32>,
    /// [`RenderSettings::shadow_resolution`] at most.
    #[serde(deserialize_with = "super::named")]
    pub shadow_resolution: Option<u32>,
    /// [`RenderSettings::lamp_shadow_tiles`] at most.
    #[serde(deserialize_with = "super::named")]
    pub lamp_shadow_tiles: Option<u32>,
    /// [`RenderSettings::decal_limit`] at most.
    #[serde(deserialize_with = "super::named")]
    pub decal_limit: Option<u32>,
    /// Whether there is any [`RenderSettings::ambient_occlusion`], where the
    /// project has it.
    #[serde(deserialize_with = "super::named")]
    pub ambient_occlusion: Option<bool>,
}

/// What a 3D game of 0.6 drew in a browser, and nothing it did not.
const MEDIUM: QualityLevel = QualityLevel {
    msaa: Some(4),
    anisotropy: Some(4),
    shadow_resolution: Some(2048),
    lamp_shadow_tiles: Some(8),
    decal_limit: Some(256),
    ambient_occlusion: Some(false),
};

const LOW: QualityLevel = QualityLevel {
    msaa: Some(1),
    anisotropy: Some(2),
    shadow_resolution: Some(1024),
    lamp_shadow_tiles: Some(0),
    decal_limit: Some(64),
    ambient_occlusion: Some(false),
};

impl QualityLevel {
    /// What it names, and `engine`'s for what it leaves out.
    fn or(self, engine: Self) -> Self {
        Self {
            msaa: self.msaa.or(engine.msaa),
            anisotropy: self.anisotropy.or(engine.anisotropy),
            shadow_resolution: self.shadow_resolution.or(engine.shadow_resolution),
            lamp_shadow_tiles: self.lamp_shadow_tiles.or(engine.lamp_shadow_tiles),
            decal_limit: self.decal_limit.or(engine.decal_limit),
            ambient_occlusion: self.ambient_occlusion.or(engine.ambient_occlusion),
        }
    }

    /// Each number it names that no device draws refused with why, `level`
    /// the name it goes by in the file.
    fn check(&mut self, level: &str) -> Result<(), String> {
        let of = |e: String| format!("quality {level}: {e}");
        self.msaa.map_or(Ok(()), check::msaa).map_err(of)?;
        self.shadow_resolution
            .map_or(Ok(()), check::shadow_resolution)
            .map_err(of)?;
        self.lamp_shadow_tiles
            .map_or(Ok(()), check::lamp_shadow_tiles)
            .map_err(of)?;
        self.anisotropy = self.anisotropy.map(check::usable_anisotropy);
        Ok(())
    }

    /// The settings it names more of than `above` has, each as the file
    /// would say it.
    fn past(&self, above: &RenderSettings) -> Vec<String> {
        let numbers = [
            ("msaa", self.msaa, above.msaa),
            ("anisotropy", self.anisotropy, above.anisotropy),
            (
                "shadow_resolution",
                self.shadow_resolution,
                above.shadow_resolution,
            ),
            (
                "lamp_shadow_tiles",
                self.lamp_shadow_tiles,
                above.lamp_shadow_tiles,
            ),
            ("decal_limit", self.decal_limit, above.decal_limit),
        ];
        let mut past: Vec<String> = numbers
            .into_iter()
            .filter_map(|(name, asked, most)| {
                let asked = asked.filter(|asked| *asked > most)?;
                Some(format!("{name}: {asked} (it is {most})"))
            })
            .collect();
        if self.ambient_occlusion == Some(true) && !above.ambient_occlusion.enabled {
            past.push("ambient_occlusion: true (it is off)".to_owned());
        }
        past
    }
}

impl QualityLevels {
    /// Why a file asking for these is refused, if it is.
    pub(super) fn check(&mut self) -> Result<(), String> {
        self.medium.check("medium")?;
        self.low.check("low")
    }
}

impl RenderSettings {
    /// These settings as `quality` draws them: as they are at
    /// [`High`](GraphicsQuality::High), and below it no more of each than
    /// the level says ([`quality`](Self::quality)) and than the level above
    /// draws. So a lower level never looks better, nor costs more, than a
    /// higher one, whatever the project asks of either.
    ///
    /// The others — how big a sky's reflections are, the units, the UI's
    /// scaling — are the same at every level.
    pub fn at(&self, quality: GraphicsQuality) -> Self {
        if quality == GraphicsQuality::High {
            return *self;
        }
        let medium = self.at_most(&self.quality.medium.or(MEDIUM));
        if quality == GraphicsQuality::Medium {
            return medium;
        }
        medium.at_most(&self.quality.low.or(LOW))
    }

    fn at_most(&self, level: &QualityLevel) -> Self {
        let least = |own: u32, most: Option<u32>| most.map_or(own, |most| own.min(most));
        let mut out = *self;
        out.msaa = least(self.msaa, level.msaa);
        out.anisotropy = least(self.anisotropy, level.anisotropy);
        out.shadow_resolution = least(self.shadow_resolution, level.shadow_resolution);
        out.lamp_shadow_tiles = least(self.lamp_shadow_tiles, level.lamp_shadow_tiles);
        out.decal_limit = least(self.decal_limit, level.decal_limit);
        out.ambient_occlusion.enabled &= level.ambient_occlusion.unwrap_or(true);
        out
    }

    /// What a lower level asks for past the level above it, a line each: it
    /// is drawn as that one is.
    pub(in crate::app) fn past_the_level_above(&self) -> Vec<String> {
        let medium = self.at(GraphicsQuality::Medium);
        let say = |level: &str, above: &str, past: Vec<String>| -> Vec<String> {
            past.into_iter()
                .map(|what| format!("quality {level} asks for more than {above}'s {what}"))
                .collect()
        };
        let mut lines = say("medium", "the project", self.quality.medium.past(self));
        lines.extend(say("low", "medium", self.quality.low.past(&medium)));
        lines
    }

    /// What of these a quality changes, on a line for the log.
    pub(in crate::app) fn summary(&self) -> String {
        format!(
            "msaa {}, anisotropy {}, shadow_resolution {}, lamp_shadow_tiles {}, decal_limit {}, \
             ambient_occlusion {}",
            self.msaa,
            self.anisotropy,
            self.shadow_resolution,
            self.lamp_shadow_tiles,
            self.decal_limit,
            if self.ambient_occlusion.enabled {
                "on"
            } else {
                "off"
            }
        )
    }
}

#[cfg(test)]
mod tests;
