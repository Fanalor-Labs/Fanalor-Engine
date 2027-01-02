//! How a point or spot light's shadow is biased.

/// A point or spot light's shadow, as numbers: the scene side's
/// `LightShadows3D`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LampShadowSettings3D {
    /// How far a receiver is moved toward the light before it is compared,
    /// in shadow texels at its distance: what keeps a lit surface from
    /// shadowing itself ("acne").
    pub bias: f32,
    /// How far a receiver is moved along its normal, in shadow texels at
    /// its distance, times the sine of its angle to the way the light's
    /// tile looks.
    pub normal_bias: f32,
}

impl Default for LampShadowSettings3D {
    /// The sun's: half a texel toward the light and two along the normal.
    fn default() -> Self {
        Self {
            bias: 0.5,
            normal_bias: 2.0,
        }
    }
}

impl LampShadowSettings3D {
    /// The settings drawn with: a bias that is not a number its default,
    /// a negative one 0.
    pub fn sanitized(&self) -> Self {
        let defaults = Self::default();
        let or = |value: f32, default: f32| if value.is_finite() { value } else { default };
        Self {
            bias: or(self.bias, defaults.bias).max(0.0),
            normal_bias: or(self.normal_bias, defaults.normal_bias).max(0.0),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn broken_numbers_are_drawn_with_the_default_or_0() {
        let drawn = LampShadowSettings3D {
            bias: f32::NAN,
            normal_bias: -1.0,
        }
        .sanitized();
        assert_eq!(drawn.bias, LampShadowSettings3D::default().bias);
        assert_eq!(drawn.normal_bias, 0.0);
    }
}
