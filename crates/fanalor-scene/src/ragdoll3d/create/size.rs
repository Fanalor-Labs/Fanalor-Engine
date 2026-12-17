//! How big Create ragdoll makes each body, in the world's metres: a
//! capsule a quarter of its bone's length across, a head's sphere a
//! quarter of its neck, a box round the joints it holds — and each written
//! in its joint's space at the end.

use fanalor_render::glam::{Quat, Vec3};

use crate::collider3d::ColliderShape3D;

/// The thinnest a capsule's or a sphere's radius is made, metres.
pub(super) const MIN_RADIUS: f32 = 0.02;

/// The thickest, metres.
pub(super) const MAX_RADIUS: f32 = 0.15;

/// The least half a box's side is made, metres.
const MIN_HALF: f32 = 0.02;

/// What a kilogram of body fills, cubic metres: water's — a body floats
/// near the line.
const DENSITY: f32 = 1000.0;

/// A body being made, in the world.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Body {
    /// Round a line from the joint to its first child.
    Capsule {
        /// The joint's origin.
        from: Vec3,
        /// Its first child's.
        to: Vec3,
        /// Across, metres.
        radius: f32,
    },
    /// A head on its neck.
    Sphere {
        /// Its centre: a radius out from the joint, away from its parent.
        centre: Vec3,
        /// Metres.
        radius: f32,
    },
    /// A pelvis or a chest, turned as its joint is.
    Box {
        /// Its centre.
        centre: Vec3,
        /// Its joint's turn.
        turn: Quat,
        /// Half its sides along the joint's axes, metres.
        half: Vec3,
    },
}

/// The radius for a bone `length` metres long: a quarter, 2–15 cm.
pub(super) fn radius_for(length: f32) -> f32 {
    (length / 4.0).clamp(MIN_RADIUS, MAX_RADIUS)
}

/// A capsule from the joint at `from` to its first child at `to`; `None`
/// when they are one point.
pub(super) fn capsule(from: Vec3, to: Vec3) -> Option<Body> {
    let length = from.distance(to);
    (length > 1e-4 && length.is_finite()).then(|| Body::Capsule {
        from,
        to,
        radius: radius_for(length),
    })
}

/// A head's sphere at `at`, its parent at `parent`: a quarter of the
/// distance between them across, its centre a radius out along the neck,
/// so the sphere sits on it. `None` when they are one point.
pub(super) fn sphere(parent: Vec3, at: Vec3) -> Option<Body> {
    let neck = at - parent;
    let length = neck.length();
    let up = neck.try_normalize().filter(|_| length > 1e-4)?;
    let radius = radius_for(length);
    Some(Body::Sphere {
        centre: at + up * radius,
        radius,
    })
}

/// A head's sphere spanning its joint at `from` to the end of the head at
/// `to` — an end bone, a top node: centred between them, half the
/// distance across, 2–15 cm. `None` when they are one point.
pub(super) fn span(from: Vec3, to: Vec3) -> Option<Body> {
    let length = from.distance(to);
    (length > 1e-4 && length.is_finite()).then(|| Body::Sphere {
        centre: (from + to) / 2.0,
        radius: (length / 2.0).clamp(MIN_RADIUS, MAX_RADIUS),
    })
}

/// A box at the joint `at`, turned as `turn`, bounding the joint and each
/// child bone's joint grown by that child's own radius (0 for a box):
/// the hips and the thighs' tops, the chest and the shoulders. Every half
/// side is at least a quarter of the longest, and 2 cm.
pub(super) fn bounds(at: Vec3, turn: Quat, children: &[(Vec3, f32)]) -> Body {
    let into = turn.inverse();
    let mut low = Vec3::ZERO;
    let mut high = Vec3::ZERO;
    for &(child, radius) in children {
        let local = into * (child - at);
        low = low.min(local - Vec3::splat(radius));
        high = high.max(local + Vec3::splat(radius));
    }
    let mut half = (high - low) / 2.0;
    let least = (half.max_element() / 4.0).max(MIN_HALF);
    half = half.max(Vec3::splat(least));
    Body::Box {
        centre: at + turn * ((low + high) / 2.0),
        turn,
        half,
    }
}

impl Body {
    /// How far it reaches across: a capsule's or a sphere's radius, 0 for
    /// a box — what a box round it grows by.
    pub(super) fn radius(&self) -> f32 {
        match self {
            Self::Capsule { radius, .. } | Self::Sphere { radius, .. } => *radius,
            Self::Box { .. } => 0.0,
        }
    }

    /// Its volume of water, kilograms.
    pub(super) fn mass(&self) -> f32 {
        use std::f32::consts::PI;
        let volume = match *self {
            Self::Capsule { from, to, radius } => {
                let core = (from.distance(to) - 2.0 * radius).max(0.0);
                PI * radius * radius * core + 4.0 / 3.0 * PI * radius.powi(3)
            }
            Self::Sphere { radius, .. } => 4.0 / 3.0 * PI * radius.powi(3),
            Self::Box { half, .. } => 8.0 * half.x * half.y * half.z,
        };
        volume * DENSITY
    }

    /// The shape, its centre and its turn in the space of a joint at `at`
    /// turned as `turn`, `scale` metres to a unit of it: what a
    /// `RagdollBone3D` holds. A capsule stands up its own y, so it is
    /// turned onto the bone and half its length is its `half_height`.
    pub(super) fn in_joint(
        &self,
        at: Vec3,
        turn: Quat,
        scale: f32,
    ) -> (ColliderShape3D, Vec3, Quat) {
        let into = turn.inverse();
        let local = |point: Vec3| into * (point - at) / scale;
        match *self {
            Self::Capsule { from, to, radius } => {
                let along = (into * (to - from)).normalize();
                (
                    ColliderShape3D::Capsule {
                        half_height: from.distance(to) / 2.0 / scale,
                        radius: radius / scale,
                    },
                    local((from + to) / 2.0),
                    Quat::from_rotation_arc(Vec3::Y, along),
                )
            }
            Self::Sphere { centre, radius } => (
                ColliderShape3D::Sphere {
                    radius: radius / scale,
                },
                local(centre),
                Quat::IDENTITY,
            ),
            Self::Box { centre, half, .. } => (
                ColliderShape3D::Box {
                    half_extents: half / scale,
                },
                local(centre),
                Quat::IDENTITY,
            ),
        }
    }
}
