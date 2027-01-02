//! Whether a project's 3D has ambient occlusion, and what it looks like.

use fanalor_render::render3d::AmbientOcclusion3D;

/// `default.render.ron`'s `ambient_occlusion`: corners and contacts darker
/// where the sky's and the ambient's light does not reach. Each field a file
/// leaves out is its default.
///
/// Non-exhaustive, as [`RenderSettings`](super::RenderSettings) is: made from
/// `Default` and changed field by field.
///
/// ```compile_fail
/// use fanalor_core::AmbientOcclusionSettings as S;
///
/// fn rebuilt(s: S) -> S {
///     S { enabled: s.enabled, radius: s.radius, intensity: s.intensity }
/// }
/// ```
#[derive(Debug, Clone, Copy, PartialEq, serde::Deserialize)]
#[serde(default, deny_unknown_fields)]
#[non_exhaustive]
pub struct AmbientOcclusionSettings {
    /// Whether there is any: on by default. Drawing the scene's depth once
    /// more is dear, so the lower levels of the player's graphics quality,
    /// which phones and browsers start at, have none unless the file says so
    /// ([`QualityLevel::ambient_occlusion`](super::QualityLevel::ambient_occlusion)).
    /// Off, no particle is soft either
    /// ([`ParticleEmitter3D::soft`](fanalor_scene::ParticleEmitter3D::soft)).
    pub enabled: bool,
    /// How far round a point what stands there shades it, in metres: 0.01 to
    /// 10, half a metre by default.
    pub radius: f32,
    /// How deep the dark is: 1, the default, is what the geometry says, 2 the
    /// same twice over, up to 4; 0 is none, for soft particles alone.
    pub intensity: f32,
}

impl Default for AmbientOcclusionSettings {
    fn default() -> Self {
        let look = AmbientOcclusion3D::default();
        Self {
            enabled: true,
            radius: look.radius,
            intensity: look.intensity,
        }
    }
}

impl AmbientOcclusionSettings {
    /// What the renderer is asked for: `None` when off.
    pub fn look(&self) -> Option<AmbientOcclusion3D> {
        self.enabled
            .then(|| AmbientOcclusion3D::new(self.radius, self.intensity))
    }

    /// Why a file asking for these is refused, if it is.
    pub(super) fn check(&self) -> Result<(), String> {
        for (name, value, range) in [
            ("radius", self.radius, AmbientOcclusion3D::RADII),
            ("intensity", self.intensity, AmbientOcclusion3D::INTENSITIES),
        ] {
            if !range.contains(&value) {
                return Err(format!(
                    "ambient_occlusion {name} {value}: from {} to {}",
                    range.start(),
                    range.end()
                ));
            }
        }
        Ok(())
    }
}
