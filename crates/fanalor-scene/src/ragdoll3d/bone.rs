//! One bone of a ragdoll: the joint it drives, the body that drives it, and
//! how that body is held to its parent bone's.

use fanalor_render::glam::{Quat, Vec3};
use serde::{Deserialize, Serialize};

use crate::collider3d::ColliderShape3D;
use crate::joint::AngleLimit;
use crate::joint3d::JointKind3D;

/// A joint of the model that gets a body while its ragdoll is active.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct RagdollBone3D {
    /// The joint it drives, by path of names from the ragdoll's root —
    /// `Import/Hips/Spine` — as a clip's tracks name it.
    pub joint: String,
    /// The body's shape, sized as the joint's world scale scales it.
    pub shape: ColliderShape3D,
    /// Where the shape's centre is in the joint's space, before its scale:
    /// half way down a forearm, the middle of a pelvis.
    pub offset: Vec3,
    /// How the shape is turned in the joint's space: a capsule, upright
    /// along its own y, laid along the bone.
    #[serde(skip_serializing_if = "is_identity")]
    pub rotation: Quat,
    /// The body's mass, in kilograms.
    pub mass: f32,
    /// How it is held to its parent bone's body. Read for every bone but
    /// the root one, which hangs from nothing.
    pub link: RagdollLink3D,
    /// The joint's rotation in its parent bone's joint's frame where its
    /// link stands at zero: where a cone is centred and a twist and a
    /// hinge's angle are measured from. The pose the model was authored
    /// in — identity, the default and not written, for a skeleton whose
    /// joints are not turned at rest.
    #[serde(skip_serializing_if = "is_identity")]
    pub rest: Quat,
}

fn is_identity(rotation: &Quat) -> bool {
    *rotation == Quat::IDENTITY
}

impl Default for RagdollBone3D {
    /// A 10 cm ball of 1 kg on the ragdoll's root, held by the default
    /// link.
    fn default() -> Self {
        Self {
            joint: String::new(),
            shape: ColliderShape3D::Sphere { radius: 0.1 },
            offset: Vec3::ZERO,
            rotation: Quat::IDENTITY,
            mass: 1.0,
            link: RagdollLink3D::default(),
            rest: Quat::IDENTITY,
        }
    }
}

/// How a bone's body is held to its parent bone's: at the joint's origin,
/// free to turn as the kind lets it. An axis is in the parent bone's
/// joint's space; the angles are measured from the bone's `rest`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum RagdollLink3D {
    /// Turning every way within a cone about `axis` and a twist about it:
    /// a shoulder, a hip, a neck.
    Ball {
        /// The cone's centre line, and what the twist turns about: along
        /// the bone, as it hangs at rest. Down by default: an arm, a leg.
        #[serde(default = "down")]
        axis: Vec3,
        /// How far the bone may swing from the axis, in radians; `None` is
        /// free.
        #[serde(default)]
        cone_limit: Option<f32>,
        /// How far it may twist about the axis, in radians either way of
        /// the rest; `None` is free.
        #[serde(default)]
        twist_limit: Option<AngleLimit>,
    },
    /// Turning only about `axis`, within `limit`: a knee, an elbow.
    Hinge {
        /// The line it turns about. Across by default (+X): a knee, an
        /// elbow.
        #[serde(default = "across")]
        axis: Vec3,
        /// How far it may turn, in radians either way of the rest
        /// (counter-clockwise about the axis seen from its tip); `None` is
        /// free.
        #[serde(default)]
        limit: Option<AngleLimit>,
    },
    /// Held at the rest turn: a spine that bends with the pelvis.
    Fixed,
}

fn down() -> Vec3 {
    Vec3::NEG_Y
}

fn across() -> Vec3 {
    Vec3::X
}

impl Default for RagdollLink3D {
    /// A ball hanging down: [`RagdollLink3D::ball`] about −Y.
    fn default() -> Self {
        Self::ball(Vec3::NEG_Y)
    }
}

impl RagdollLink3D {
    /// A ball about `axis` with 45° of cone and 30° of twist either way:
    /// Unity's wizard's shoulders, Godot's pin with limits — what Create
    /// ragdoll links every bone with (stage 177b).
    pub fn ball(axis: Vec3) -> Self {
        Self::Ball {
            axis,
            cone_limit: Some(45f32.to_radians()),
            twist_limit: Some(AngleLimit {
                lower: -30f32.to_radians(),
                upper: 30f32.to_radians(),
            }),
        }
    }

    /// The [`Joint3D`](crate::Joint3D) kind holding it, its axis carried
    /// from the parent bone's joint's space into the parent part's by
    /// `into_parent` — the parent bone's `rotation`, undone.
    pub fn kind(&self, into_parent: Quat) -> JointKind3D {
        match *self {
            Self::Ball {
                axis,
                cone_limit,
                twist_limit,
            } => JointKind3D::Ball {
                axis: into_parent * axis,
                cone_limit,
                twist_limit,
            },
            Self::Hinge { axis, limit } => JointKind3D::Hinge {
                axis: into_parent * axis,
                limit,
                motor: None,
                spring: None,
            },
            Self::Fixed => JointKind3D::Fixed,
        }
    }
}
