//! Where round a 3D emitter its particles are born.
//!
//! The direction and the spread say which way they leave, whatever the
//! shape, as in 2D; the shape says only where from. A direction of none
//! joins the two: outward through where each is born.

use fanalor_render::glam::Vec3;
use serde::{Deserialize, Serialize};

/// The volume or area an emitter's newborns are spread over, in its space:
/// its entity's rotation turns it and its scale grows it.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub enum EmitShape3D {
    /// Every one at the emitter's origin.
    #[default]
    Point,
    /// Evenly through a ball.
    Sphere {
        /// The ball's radius.
        radius: f32,
    },
    /// Evenly through a box.
    Box {
        /// Half its width, height and depth.
        half_extents: Vec3,
    },
    /// Evenly through a cone standing on its point at the origin, opening
    /// up +Y.
    Cone {
        /// The radius of its open end.
        radius: f32,
        /// How far up the open end is.
        height: f32,
    },
    /// Evenly over the flat band between two circles, level round +Y; an
    /// inner radius of none is a disc, equal radii a circle's edge.
    Ring {
        /// The inner radius.
        inner: f32,
        /// The outer radius.
        outer: f32,
    },
}

impl EmitShape3D {
    /// Every kind, as an editor lists them, with their default sizes.
    pub const ALL: [Self; 5] = [
        Self::Point,
        Self::Sphere { radius: 0.5 },
        Self::Box {
            half_extents: Vec3::splat(0.5),
        },
        Self::Cone {
            radius: 0.5,
            height: 1.0,
        },
        Self::Ring {
            inner: 0.4,
            outer: 0.5,
        },
    ];

    /// Whether it is a point: what a scene file leaves unwritten.
    pub fn is_point(&self) -> bool {
        *self == Self::Point
    }

    /// What an editor calls it.
    pub fn label(&self) -> &'static str {
        match self {
            Self::Point => "point",
            Self::Sphere { .. } => "sphere",
            Self::Box { .. } => "box",
            Self::Cone { .. } => "cone",
            Self::Ring { .. } => "ring",
        }
    }

    /// The box round it, half extents and middle, in the emitter's space:
    /// what an editor frames an emitter by. Nothing of a size that is not
    /// finite.
    pub fn bounds(&self) -> (Vec3, Vec3) {
        let (half, middle) = match *self {
            Self::Point => (Vec3::ZERO, Vec3::ZERO),
            Self::Sphere { radius } => (Vec3::splat(radius.abs()), Vec3::ZERO),
            Self::Box { half_extents } => (half_extents.abs(), Vec3::ZERO),
            Self::Cone { radius, height } => (
                Vec3::new(radius.abs(), height.abs() * 0.5, radius.abs()),
                Vec3::Y * height * 0.5,
            ),
            Self::Ring { inner, outer } => {
                let radius = inner.abs().max(outer.abs());
                (Vec3::new(radius, 0.0, radius), Vec3::ZERO)
            }
        };
        if half.is_finite() && middle.is_finite() {
            (half, middle)
        } else {
            (Vec3::ZERO, Vec3::ZERO)
        }
    }

    /// A newborn's offset from the origin, from three values in `0..1`.
    /// The origin for anything not finite.
    pub(super) fn offset(&self, [a, b, c]: [f32; 3]) -> Vec3 {
        let offset = match *self {
            Self::Point => Vec3::ZERO,
            Self::Sphere { radius } => on_sphere(a, b) * (radius * c.cbrt()),
            Self::Box { half_extents } => {
                Vec3::new(a * 2.0 - 1.0, b * 2.0 - 1.0, c * 2.0 - 1.0) * half_extents
            }
            Self::Cone { radius, height } => {
                // The share of the height, by the volume under it.
                let up = c.cbrt();
                level(a, radius * up * b.sqrt()) + Vec3::Y * (height * up)
            }
            Self::Ring { inner, outer } => {
                let (inner, outer) = (inner * inner, outer * outer);
                level(a, (inner + (outer - inner) * b).sqrt())
            }
        };
        if offset.is_finite() {
            offset
        } else {
            Vec3::ZERO
        }
    }
}

/// The point `radius` from the Y axis, level, `turn` of the way round.
fn level(turn: f32, radius: f32) -> Vec3 {
    let (sin, cos) = (turn * std::f32::consts::TAU).sin_cos();
    Vec3::new(cos * radius, 0.0, sin * radius)
}

/// A direction picked evenly over the sphere from two values in `0..1`.
pub(super) fn on_sphere(a: f32, b: f32) -> Vec3 {
    within(Vec3::Y, std::f32::consts::PI, a, b)
}

/// A direction picked evenly over the cap `half_angle` wide round `axis`
/// (unit length) from two values in `0..1`.
pub(super) fn within(axis: Vec3, half_angle: f32, a: f32, b: f32) -> Vec3 {
    let cos = 1.0 - a * (1.0 - half_angle.cos());
    let sin = (1.0 - cos * cos).max(0.0).sqrt();
    let (u, v) = axis.any_orthonormal_pair();
    let (sin_turn, cos_turn) = (b * std::f32::consts::TAU).sin_cos();
    (u * cos_turn + v * sin_turn) * sin + axis * cos
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::particles::rng::Rng;

    fn born(shape: EmitShape3D) -> Vec<Vec3> {
        let mut rng = Rng::new(5);
        (0..4000)
            .map(|_| shape.offset([rng.unit(), rng.unit(), rng.unit()]))
            .collect()
    }

    /// The share of `born` that `test` holds for.
    fn share(born: &[Vec3], test: impl Fn(&Vec3) -> bool) -> f32 {
        born.iter().filter(|p| test(p)).count() as f32 / born.len() as f32
    }

    #[test]
    fn each_shape_is_filled_evenly_and_never_left() {
        for shape in EmitShape3D::ALL {
            let (half, middle) = shape.bounds();
            for p in born(shape) {
                assert!(
                    ((p - middle).abs() - half).max_element() <= 1.0e-5,
                    "{shape:?}: {p}"
                );
            }
        }
        // Half a volume is inside: a ball's within 2^(-1/3) of its radius.
        let ball = born(EmitShape3D::Sphere { radius: 2.0 });
        assert!((share(&ball, |p| p.length() < 2.0 * 0.7937) - 0.5).abs() < 0.03);
        assert!((share(&ball, |p| p.y > 0.0) - 0.5).abs() < 0.03);
        // A cone's lower half of height holds an eighth of it.
        let cone = born(EmitShape3D::Cone {
            radius: 1.0,
            height: 4.0,
        });
        assert!((share(&cone, |p| p.y < 2.0) - 0.125).abs() < 0.03);
        assert!(cone
            .iter()
            .all(|p| Vec3::new(p.x, 0.0, p.z).length() <= p.y / 4.0 + 1.0e-5));
        // A ring from 1 to 3: half its area is inside √5.
        let ring = born(EmitShape3D::Ring {
            inner: 1.0,
            outer: 3.0,
        });
        assert!(ring.iter().all(|p| p.length() >= 1.0 - 1.0e-5));
        assert!((share(&ring, |p| p.length() < 5f32.sqrt()) - 0.5).abs() < 0.03);
    }

    #[test]
    fn a_cap_is_as_wide_as_asked_and_a_broken_size_is_the_origin() {
        let axis = Vec3::new(1.0, 2.0, -0.5).normalize();
        let mut rng = Rng::new(9);
        let mut widest = 0.0f32;
        for _ in 0..2000 {
            let d = within(axis, 0.4, rng.unit(), rng.unit());
            assert!((d.length() - 1.0).abs() < 1.0e-5);
            widest = widest.max(d.angle_between(axis));
        }
        assert!((0.38..0.4001).contains(&widest), "{widest}");
        let broken = EmitShape3D::Sphere { radius: f32::NAN };
        assert_eq!(broken.offset([0.5; 3]), Vec3::ZERO);
        assert_eq!(broken.bounds().0, Vec3::ZERO);
    }
}
