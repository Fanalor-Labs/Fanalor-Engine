//! The project's render settings, `default.render.ron`: read with the
//! first 3D frame, and again when the file changes.

use std::path::Path;

use fanalor_render::render3d::{DEFAULT_ANISOTROPY, LAMP_TILES, MAX_ANISOTROPY};

mod ambient_occlusion;

pub use ambient_occlusion::AmbientOcclusionSettings;

/// The file a project's render settings come from, relative to the asset
/// root:
///
/// ```ron
/// (version: 1, msaa: 4, anisotropy: 4, shadow_resolution: 2048,
///  lamp_shadow_tiles: 16, decal_limit: 256, radiance_size: Some(256),
///  ambient_occlusion: (enabled: true, radius: 0.5, intensity: 1.0),
///  light_units: Physical, physics_interpolation: true,
///  ui_scaling: (shorter_side: 540, grow: false))
/// ```
///
/// A convention beside `default.input.ron` and `default.layers.ron`, edited
/// in the editor's Project Settings. Missing means the defaults. Read at
/// startup for `physics_interpolation` and `ui_scaling`, which 2D games
/// have too, and for `decal_limit`, and by the first frame that draws a 3D camera for the rest.
pub const DEFAULT_RENDER_SETTINGS: &str = "default.render.ron";

/// The format version this build reads. `shadow_resolution` (stage 140),
/// `radiance_size` (stage 141), `light_units` (stage 142),
/// `physics_interpolation` (stage 150), `ui_scaling` (d155), `anisotropy`
/// (stage 188), `lamp_shadow_tiles` (stage 190), `decal_limit` (stage 191) and
/// `ambient_occlusion` (stage 193) came with defaults, so a file written
/// before them reads: no new version.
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
///
/// Non-exhaustive: a 0.6.x patch may add a field, so outside this crate it is
/// made from `Default` (or its constructor) and changed field by field or
/// through its `with_…` setters where it has them; a struct literal does not
/// compile (stage 173b, docs/decisions/173b-from-0-6-a-patch-keeps-the-api.md):
///
/// ```compile_fail
/// use fanalor_core::RenderSettings as S;
///
/// fn rebuilt(s: S) -> S {
///     S {
///         msaa: s.msaa,
///         anisotropy: s.anisotropy,
///         shadow_resolution: s.shadow_resolution,
///         lamp_shadow_tiles: s.lamp_shadow_tiles,
///         decal_limit: s.decal_limit,
///         radiance_size: s.radiance_size,
///         ambient_occlusion: s.ambient_occlusion,
///         light_units: s.light_units,
///         physics_interpolation: s.physics_interpolation,
///         ui_scaling: s.ui_scaling,
///     }
/// }
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct RenderSettings {
    /// Samples a pixel of a 3D shot: 1 (off) or 4, the default.
    pub msaa: u32,
    /// How many places along the way a 3D surface leans from the camera its
    /// textures are read at, so a floor keeps its detail into the distance:
    /// 1 (none) to 16, 4 by default. A device without the filter draws as
    /// with 1.
    pub anisotropy: u32,
    /// The side, in texels, of each layer of the shadow map: 2048, the
    /// default (Unity URP's).
    pub shadow_resolution: u32,
    /// How many tiles of the shadow map's lamp layer a view's point and
    /// spot lights may cast through, each a quarter of `shadow_resolution`
    /// wide: a spot light takes one, a point light six. 16, the default,
    /// is all there are; 0 turns their shadows off.
    pub lamp_shadow_tiles: u32,
    /// How many of the decals [`Tick::decal`](crate::Tick::decal) left stand
    /// at once, the oldest making room for the next: 256 by default; 0
    /// leaves none. A view lays the 64 most in its eye whatever this says.
    pub decal_limit: u32,
    /// The side, in texels, of the cube a panorama sky is prefiltered into
    /// for its reflections; `None`, the default, is the renderer's — 256
    /// natively, 128 on WebGL2.
    pub radiance_size: Option<u32>,
    /// Corners and contacts darker where the sky's and the ambient's light
    /// does not reach: on by default, but on phones and the web.
    pub ambient_occlusion: AmbientOcclusionSettings,
    /// How 3D lights are shown and typed, and whether a camera's exposure
    /// is read: `Simple`, the default, or `Physical`. Never what a light
    /// stores.
    pub light_units: fanalor_scene::LightUnits,
    /// Whether bodies, characters and `InterpolatedPose` entities, 2D and
    /// 3D, are drawn between their last two fixed ticks
    /// (`fanalor_scene::physics_interpolation`): off, the default, draws
    /// each at its last tick's pose, as 0.4 did.
    pub physics_interpolation: bool,
    /// How the UI shrinks on a small screen
    /// ([`UiScaling`](fanalor_scene::UiScaling)): under a shorter side of
    /// 540 points by default, to half the scale factor at least, never
    /// growing.
    pub ui_scaling: fanalor_scene::UiScaling,
}

impl Default for RenderSettings {
    fn default() -> Self {
        Self {
            msaa: fanalor_render::render3d::Hdr3D::DEFAULT_SAMPLES,
            anisotropy: DEFAULT_ANISOTROPY,
            shadow_resolution: 2048,
            lamp_shadow_tiles: LAMP_TILES as u32,
            decal_limit: 256,
            radiance_size: None,
            ambient_occlusion: AmbientOcclusionSettings::default(),
            light_units: fanalor_scene::LightUnits::Simple,
            physics_interpolation: false,
            ui_scaling: fanalor_scene::UiScaling::default(),
        }
    }
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct RenderFile {
    version: u32,
    #[serde(default = "default_msaa")]
    msaa: u32,
    #[serde(default = "default_anisotropy")]
    anisotropy: u32,
    #[serde(default = "default_shadow_resolution")]
    shadow_resolution: u32,
    #[serde(default = "default_lamp_shadow_tiles")]
    lamp_shadow_tiles: u32,
    #[serde(default = "default_decal_limit")]
    decal_limit: u32,
    #[serde(default)]
    radiance_size: Option<u32>,
    #[serde(default)]
    ambient_occlusion: AmbientOcclusionSettings,
    #[serde(default)]
    light_units: fanalor_scene::LightUnits,
    /// `None` when the file does not name it: a choice made in code then
    /// stands (`App::set_physics_interpolation`). Written as a plain
    /// `true`/`false`, not `Some(..)`.
    #[serde(default, deserialize_with = "named")]
    physics_interpolation: Option<bool>,
    /// `None` when the file does not name it, as `physics_interpolation`:
    /// a choice made in code then stands (`App::set_ui_scaling`).
    #[serde(default, deserialize_with = "named")]
    ui_scaling: Option<fanalor_scene::UiScaling>,
}

/// What the file names of the settings a game may also choose in code:
/// `None` for a field it leaves out.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(in crate::app) struct Named {
    /// `physics_interpolation`, if named.
    pub physics_interpolation: Option<bool>,
    /// `ui_scaling`, if named.
    pub ui_scaling: Option<fanalor_scene::UiScaling>,
}

/// A field the file names, read as its plain value.
fn named<'de, D, T>(d: D) -> Result<Option<T>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: serde::Deserialize<'de>,
{
    T::deserialize(d).map(Some)
}

fn default_msaa() -> u32 {
    RenderSettings::default().msaa
}

fn default_anisotropy() -> u32 {
    RenderSettings::default().anisotropy
}

fn default_shadow_resolution() -> u32 {
    RenderSettings::default().shadow_resolution
}

fn default_lamp_shadow_tiles() -> u32 {
    RenderSettings::default().lamp_shadow_tiles
}

fn default_decal_limit() -> u32 {
    RenderSettings::default().decal_limit
}

/// The settings a render file's `text` holds, or why it holds none: it
/// does not parse, is of another version, asks for an MSAA other than 1
/// or 4, a shadow resolution that is no power of two from 256 to 8192,
/// more lamp shadow tiles than the 16 there are, a radiance size that is no
/// power of two from 32 to 2048, an ambient occlusion whose radius or
/// intensity is past what is drawn, or a UI scaling
/// [`UiScaling::check`](fanalor_scene::UiScaling::check) refuses.
/// An `anisotropy` past 1 or 16 is taken as that end and said, not refused:
/// it names how much of a quality is wanted, and there is no more.
/// What Project Settings checks an edit with before saving it.
pub fn parse_render_settings(text: &str) -> Result<RenderSettings, String> {
    parse_file(text).map(|(settings, _)| settings)
}

/// [`parse_render_settings`], and which of the settings code may also
/// choose the file names.
fn parse_file(text: &str) -> Result<(RenderSettings, Named), String> {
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
    if file.lamp_shadow_tiles as usize > LAMP_TILES {
        return Err(format!(
            "lamp_shadow_tiles {}: 0 (off) to {LAMP_TILES}, all there are",
            file.lamp_shadow_tiles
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
    file.ambient_occlusion.check()?;
    if let Some(scaling) = file.ui_scaling {
        scaling.check()?;
    }
    let settings = RenderSettings {
        msaa: file.msaa,
        anisotropy: usable_anisotropy(file.anisotropy),
        shadow_resolution: shadows,
        lamp_shadow_tiles: file.lamp_shadow_tiles,
        decal_limit: file.decal_limit,
        radiance_size: file.radiance_size,
        ambient_occlusion: file.ambient_occlusion,
        light_units: file.light_units,
        physics_interpolation: file.physics_interpolation.unwrap_or_default(),
        ui_scaling: file.ui_scaling.unwrap_or_default(),
    };
    let named = Named {
        physics_interpolation: file.physics_interpolation,
        ui_scaling: file.ui_scaling,
    };
    Ok((settings, named))
}

fn usable_anisotropy(asked: u32) -> u32 {
    let usable = asked.clamp(1, MAX_ANISOTROPY);
    if usable != asked {
        log::warn!("anisotropy {asked}: 1 (none) to {MAX_ANISOTROPY}; taken as {usable}");
    }
    usable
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
    read_file(root).1.physics_interpolation
}

/// `ui_scaling` as the file under `root` names it; `None` as
/// [`read_physics_interpolation`].
pub(in crate::app) fn read_ui_scaling(root: &Path) -> Option<fanalor_scene::UiScaling> {
    read_file(root).1.ui_scaling
}

/// [`read_render_settings`], and which of the settings code may also
/// choose the file names.
fn read_file(root: &Path) -> (RenderSettings, Named) {
    let path = root.join(DEFAULT_RENDER_SETTINGS);
    if !fanalor_assets::fs::exists(&path) {
        return (RenderSettings::default(), Named::default());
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
            (RenderSettings::default(), Named::default())
        }
    }
}

#[cfg(test)]
mod tests;
