//! How far and how strongly corners darken.

/// What a renderer's ambient occlusion looks like
/// ([`Renderer::set_ambient_occlusion`](crate::Renderer::set_ambient_occlusion)).
///
/// Non-exhaustive: made with [`new`](Self::new) or from `Default`.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct AmbientOcclusion3D {
    /// How far round a point what stands there shades it, in metres.
    pub radius: f32,
    /// What the share of light a point sees is raised to: 1 is what the
    /// geometry says, 2 a corner twice as deep, 0 none — and then only the
    /// depth is drawn, for soft particles.
    pub intensity: f32,
}

impl AmbientOcclusion3D {
    /// The least and the most [`radius`](Self::radius) drawn.
    pub const RADII: std::ops::RangeInclusive<f32> = 0.01..=10.0;

    /// The least and the most [`intensity`](Self::intensity) drawn.
    pub const INTENSITIES: std::ops::RangeInclusive<f32> = 0.0..=4.0;

    /// Looking `radius` metres round each point, at `intensity`, each taken
    /// as the nearest there is to draw; the default's for what is no number.
    pub fn new(radius: f32, intensity: f32) -> Self {
        Self { radius, intensity }.sanitized()
    }

    pub(super) fn sanitized(self) -> Self {
        let within = |value: f32, range: std::ops::RangeInclusive<f32>, otherwise: f32| {
            if value.is_nan() {
                otherwise
            } else {
                value.clamp(*range.start(), *range.end())
            }
        };
        let default = Self::default();
        Self {
            radius: within(self.radius, Self::RADII, default.radius),
            intensity: within(self.intensity, Self::INTENSITIES, default.intensity),
        }
    }

    /// Whether anything darkens, or the depth is all there is to draw.
    pub(super) fn darkens(self) -> bool {
        self.sanitized().intensity > 0.0
    }
}

impl Default for AmbientOcclusion3D {
    /// Half a metre, as the geometry says.
    fn default() -> Self {
        Self {
            radius: 0.5,
            intensity: 1.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_cannot_be_drawn_is_the_nearest_that_can() {
        let new = AmbientOcclusion3D::new;
        assert_eq!(new(0.7, 1.5).radius, 0.7);
        assert_eq!(
            (new(0.0, -1.0).radius, new(0.0, -1.0).intensity),
            (0.01, 0.0)
        );
        assert_eq!(
            new(f32::INFINITY, 9.0),
            AmbientOcclusion3D {
                radius: 10.0,
                intensity: 4.0
            }
        );
        assert_eq!(new(f32::NAN, f32::NAN), AmbientOcclusion3D::default());
        assert!(!new(1.0, 0.0).darkens() && new(1.0, 0.1).darkens());
    }
}
