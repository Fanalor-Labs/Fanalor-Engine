//! A point or spot light's shadow: how it is biased.

use fanalor_render::render3d::LampShadowSettings3D;
use serde::{Deserialize, Serialize};

/// The shadow a [`PointLight3D`](crate::PointLight3D) or a
/// [`SpotLight3D`](crate::SpotLight3D) casts, when it has one: Godot's
/// `shadow_enabled` and its biases, Unity's point and spot shadows.
///
/// A spot light's shadow takes one tile of the shadow map, a point light's
/// six; sixteen fit a view (`default.render.ron`'s `lamp_shadow_tiles`
/// allows fewer). The lights largest on screen get theirs, the rest light
/// without a shadow, said once. Every field at its default is not written.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct LightShadows3D {
    /// How far a lit point is moved toward the light before it is
    /// compared, in shadow texels at its distance: raise it when a lit
    /// surface is speckled with its own shadow ("acne"), lower it when
    /// shadows float off what casts them ("peter-panning"). 0.5, the
    /// default.
    #[serde(default = "default_bias", skip_serializing_if = "is_default_bias")]
    pub bias: f32,
    /// How far a lit point is moved along its surface's normal, in shadow
    /// texels at its distance, more the more the surface is turned from the
    /// way the light's tile looks — a spot light's axis, a point light's
    /// nearest of six — the cure for acne on slanted surfaces. 2, the
    /// default.
    #[serde(
        default = "default_normal_bias",
        skip_serializing_if = "is_default_normal_bias"
    )]
    pub normal_bias: f32,
}

fn default_bias() -> f32 {
    LampShadowSettings3D::default().bias
}

fn is_default_bias(v: &f32) -> bool {
    *v == default_bias()
}

fn default_normal_bias() -> f32 {
    LampShadowSettings3D::default().normal_bias
}

fn is_default_normal_bias(v: &f32) -> bool {
    *v == default_normal_bias()
}

impl Default for LightShadows3D {
    fn default() -> Self {
        Self {
            bias: default_bias(),
            normal_bias: default_normal_bias(),
        }
    }
}

impl LightShadows3D {
    /// What the renderer is handed: the numbers as they are, which it
    /// draws kept in range ([`LampShadowSettings3D::sanitized`]).
    pub fn settings(&self) -> LampShadowSettings3D {
        LampShadowSettings3D {
            bias: self.bias,
            normal_bias: self.normal_bias,
        }
    }

    /// What a value the shadow cannot be drawn with makes of it, if
    /// anything: shown by the inspector, warned about once by the frame.
    pub fn problem(&self) -> Option<&'static str> {
        let broken = |v: f32| !(v.is_finite() && v >= 0.0);
        (broken(self.bias) || broken(self.normal_bias))
            .then_some("its shadow's bias is negative or not a number; drawn with 0 or the default")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{PointLight3D, SpotLight3D};

    #[test]
    fn defaults_write_nothing_and_a_change_reads_back() {
        let shadows = LightShadows3D::default();
        assert_eq!(ron::to_string(&shadows).expect("written"), "()");
        assert_eq!(shadows.settings(), LampShadowSettings3D::default());
        let tuned = LightShadows3D {
            bias: 1.0,
            normal_bias: 3.0,
        };
        let text = ron::to_string(&tuned).expect("written");
        assert_eq!(ron::from_str::<LightShadows3D>(&text).expect("read"), tuned);
        assert!(tuned.problem().is_none());
        for broken in [
            LightShadows3D {
                bias: f32::NAN,
                ..tuned
            },
            LightShadows3D {
                normal_bias: -1.0,
                ..tuned
            },
        ] {
            assert!(broken.problem().is_some(), "{broken:?}");
        }
    }

    #[test]
    fn both_lights_read_a_shadow_and_a_file_without_one_has_none() {
        let point: PointLight3D = ron::from_str("(shadows: Some(()))").expect("read");
        assert_eq!(point.shadows, Some(LightShadows3D::default()));
        let spot: SpotLight3D = ron::from_str("(shadows: Some((bias: 1.5)))").expect("read");
        assert_eq!(spot.shadows.map(|s| s.bias), Some(1.5));
        let text = ron::to_string(&spot).expect("written");
        assert_eq!(text, "(shadows:Some((bias:1.5)))");
        let plain: PointLight3D = ron::from_str("(range: 3.0)").expect("read");
        assert_eq!(plain.shadows, None);
    }
}
