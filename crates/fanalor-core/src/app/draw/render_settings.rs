//! The project's render settings, `default.render.ron`: read with the
//! first 3D frame, and again when the file changes.

use std::path::Path;

/// The file a project's render settings come from, relative to the asset
/// root:
///
/// ```ron
/// (version: 1, msaa: 4, shadow_resolution: 2048, radiance_size: Some(256),
///  light_units: Physical, physics_interpolation: true)
/// ```
///
/// A convention beside `default.input.ron` and `default.layers.ron`, edited
/// in the editor's Project Settings. Missing means the defaults. Read at
/// startup for `physics_interpolation`, which 2D games have too, and by
/// the first frame that draws a 3D camera for the rest.
pub const DEFAULT_RENDER_SETTINGS: &str = "default.render.ron";

/// The format version this build reads. `shadow_resolution` (stage 140),
/// `radiance_size` (stage 141), `light_units` (stage 142) and
/// `physics_interpolation` (stage 150) came with defaults, so a file
/// written before them reads as it did: no new version.
const VERSION: u32 = 1;

/// The shadow map sides a project may ask for: powers of two from 256 to
/// 8192. The device may still cut it to its own limit (2048 is all WebGL2
/// guarantees), said once (`Renderer::shadow_resolution`).
const SHADOW_RESOLUTIONS: std::ops::RangeInclusive<u32> = 256..=8192;

/// The sky cube sides a project may ask for: powers of two from 32 to 2048
/// (Godot's `radiance_size` choices). The device may still cut it to its
/// own limit, said once (`Renderer::radiance_size`).
const RADIANCE_SIZES: std::ops::RangeInclusive<u32> = 32..=2048;

/// What `default.render.ron` sets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RenderSettings {
    /// Samples a pixel of a 3D shot: 1 (off) or 4, the default.
    pub msaa: u32,
    /// The side, in texels, of each layer of the shadowed sun's map: 2048,
    /// the default (Unity URP's).
    pub shadow_resolution: u32,
    /// The side, in texels, of the cube a panorama sky is prefiltered into
    /// for its reflections; `None`, the default, is the renderer's — 256
    /// natively, 128 on WebGL2.
    pub radiance_size: Option<u32>,
    /// How 3D lights are shown and typed, and whether a camera's exposure
    /// is read: `Simple`, the default, or `Physical`. Never what a light
    /// stores.
    pub light_units: fanalor_scene::LightUnits,
    /// Whether bodies, characters and `InterpolatedPose` entities, 2D and
    /// 3D, are drawn between their last two fixed ticks
    /// (`fanalor_scene::physics_interpolation`): off, the default, draws
    /// each at its last tick's pose, as 0.4 did.
    pub physics_interpolation: bool,
}

impl Default for RenderSettings {
    fn default() -> Self {
        Self {
            msaa: fanalor_render::render3d::Hdr3D::DEFAULT_SAMPLES,
            shadow_resolution: 2048,
            radiance_size: None,
            light_units: fanalor_scene::LightUnits::Simple,
            physics_interpolation: false,
        }
    }
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct RenderFile {
    version: u32,
    #[serde(default = "default_msaa")]
    msaa: u32,
    #[serde(default = "default_shadow_resolution")]
    shadow_resolution: u32,
    #[serde(default)]
    radiance_size: Option<u32>,
    #[serde(default)]
    light_units: fanalor_scene::LightUnits,
    /// `None` when the file does not name it: a choice made in code then
    /// stands (`App::set_physics_interpolation`). Written as a plain
    /// `true`/`false`, not `Some(..)`.
    #[serde(default, deserialize_with = "named")]
    physics_interpolation: Option<bool>,
}

/// A field the file names, read as its plain value.
fn named<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<bool>, D::Error> {
    <bool as serde::Deserialize>::deserialize(d).map(Some)
}

fn default_msaa() -> u32 {
    RenderSettings::default().msaa
}

fn default_shadow_resolution() -> u32 {
    RenderSettings::default().shadow_resolution
}

/// The settings a render file's `text` holds, or why it holds none: it
/// does not parse, is of another version, asks for an MSAA other than 1
/// or 4, a shadow resolution that is no power of two from 256 to 8192, or
/// a radiance size that is no power of two from 32 to 2048.
/// What Project Settings checks an edit with before saving it.
pub fn parse_render_settings(text: &str) -> Result<RenderSettings, String> {
    parse_file(text).map(|(settings, _)| settings)
}

/// [`parse_render_settings`], and whether the file names
/// `physics_interpolation` at all.
fn parse_file(text: &str) -> Result<(RenderSettings, Option<bool>), String> {
    let file: RenderFile =
        ron::from_str(text).map_err(|e| format!("not a render settings file: {e}"))?;
    if file.version != VERSION {
        return Err(format!(
            "render settings version {}; this build reads {VERSION}",
            file.version
        ));
    }
    if !matches!(file.msaa, 1 | 4) {
        return Err(format!(
            "msaa {}: 1 (off) or 4 — what every device draws",
            file.msaa
        ));
    }
    let shadows = file.shadow_resolution;
    if !(shadows.is_power_of_two() && SHADOW_RESOLUTIONS.contains(&shadows)) {
        return Err(format!(
            "shadow_resolution {shadows}: a power of two from {} to {}",
            SHADOW_RESOLUTIONS.start(),
            SHADOW_RESOLUTIONS.end()
        ));
    }
    if let Some(size) = file.radiance_size {
        if !(size.is_power_of_two() && RADIANCE_SIZES.contains(&size)) {
            return Err(format!(
                "radiance_size {size}: a power of two from {} to {}",
                RADIANCE_SIZES.start(),
                RADIANCE_SIZES.end()
            ));
        }
    }
    let settings = RenderSettings {
        msaa: file.msaa,
        shadow_resolution: shadows,
        radiance_size: file.radiance_size,
        light_units: file.light_units,
        physics_interpolation: file.physics_interpolation.unwrap_or_default(),
    };
    Ok((settings, file.physics_interpolation))
}

/// The settings under the asset root `root`: the defaults when there is no
/// file, and when it will not read or parse — with the reason logged. What
/// the engine draws by, and what the editor and the MCP tools read a
/// project's light units from.
pub fn read_render_settings(root: &Path) -> RenderSettings {
    read_file(root).0
}

/// `physics_interpolation` as the file under `root` names it; `None` when
/// there is no file, it will not read or parse (logged), or it does not
/// name the field.
pub(in crate::app) fn read_physics_interpolation(root: &Path) -> Option<bool> {
    read_file(root).1
}

/// [`read_render_settings`], and whether the file names
/// `physics_interpolation`.
fn read_file(root: &Path) -> (RenderSettings, Option<bool>) {
    let path = root.join(DEFAULT_RENDER_SETTINGS);
    if !fanalor_assets::fs::exists(&path) {
        return (RenderSettings::default(), None);
    }
    let parsed = fanalor_assets::fs::read_to_string(&path)
        .map_err(|e| format!("could not read it: {e}"))
        .and_then(|text| parse_file(&text));
    match parsed {
        Ok((settings, named)) => {
            log::info!("render settings from {DEFAULT_RENDER_SETTINGS}: {settings:?}");
            (settings, named)
        }
        Err(e) => {
            log::warn!("{}: {e}; the defaults stand", path.display());
            (RenderSettings::default(), None)
        }
    }
}

#[cfg(test)]
mod tests;
