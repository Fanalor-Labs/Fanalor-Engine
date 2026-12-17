//! A character that falls as a ragdoll: its joints follow bodies the
//! physics simulates, and come back to the clips when it is switched off
//! (stage 177a).
//!
//! **Unreal's description, Godot's switch.** A [`Ragdoll3D`] on a model's
//! root (or a skin's) describes its bodies as data every copy shares —
//! Unreal's Physics Asset: one [`RagdollBone3D`] per joint that gets a
//! body, its shape, where the shape sits in the joint's space, its mass
//! and its link to its parent bone. `active` is Godot's
//! `physical_bones_start_simulation`: the frame it turns on, one body
//! entity per bone is spawned at the joint's drawn pose, moving as the
//! joint was ([`spawn`]); every frame after the steps each joint is
//! written where its body is ([`drive`]); the frame it turns off the
//! bodies go and the clips pose the joints again ([`release`]).
//!
//! **The bodies are not the bones.** A body is a root of the hierarchy
//! (`hierarchy::must_be_root`), so the joints, which hang under the model,
//! cannot be bodies: each part is a runtime entity at the root with a
//! [`RagdollPart3D`] naming its owner and the joint it drives, a
//! `RigidBody3D`, a `Collider3D` on the ragdoll's layers and a `Joint3D`
//! to its parent bone's part. The mark keeps it out of what a scene is: a
//! save, the editor's play snapshot, its hierarchy and undo, replication
//! ([`held`]). The owner's character and colliders never touch its parts
//! (`fanalor-physics3d`), and a character's move never meets a part — a
//! ragdoll is cosmetic, so a predicting client and its server agree.
//!
//! **Held while active** ([`held`]): IK leaves a driven joint alone, and
//! the owner's players fire no clip events. All or nothing, and a snap
//! back: a ragdoll blended with its animation is Not yet.
//!
//! **Made from its skin** ([`create`], stage 177b): the editor's Create
//! ragdoll sizes a body for each joint from where the skeleton was
//! authored — boxes for the pelvis and the chest, a sphere for the head,
//! a capsule down every other bone — with each link's `rest` the joint's
//! authored turn.

pub mod bone;
pub mod create;
pub mod drive;
pub mod held;
pub mod motion;
pub mod problem;
pub mod release;
pub mod spawn;

#[cfg(test)]
mod tests;

use fanalor_ecs::Entity;
use fanalor_render::glam::{Quat, Vec3};
use serde::{Deserialize, Serialize};

use crate::filter::CollisionLayers;
use crate::transform3d::Transform3D;

pub use bone::{RagdollBone3D, RagdollLink3D};
pub use create::{create, CreateRefused3D};
pub use drive::drive;
pub use motion::Ragdolls3D;
pub use problem::{problem, RagdollProblem3D};
pub use release::release;
pub use spawn::{layout, spawn, Laid3D};

/// The bodies a model falls as: one per bone, each driving its joint while
/// `active`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Ragdoll3D {
    /// One per joint that gets a body, parents before or after children —
    /// each links to the nearest joint above it that is also a bone.
    pub bones: Vec<RagdollBone3D>,
    /// Whether it falls: the bodies are spawned the frame this turns on,
    /// after the game's tick, and go the frame it turns off. Only while the
    /// world simulates.
    pub active: bool,
    /// How many parents up from this entity the joints' paths start: 0 is
    /// this entity — a model's root, whose paths read as its clips' do
    /// (`Import/Hips/Spine`) — 1 its parent.
    pub root: u32,
    /// The layers every part is on and looks at.
    pub layers: CollisionLayers,
    /// The fastest, in metres a second, a part may start: a joint that
    /// moved faster than this between the last two frames was moved by a
    /// teleport, not a run, and the whole ragdoll starts at rest instead.
    pub max_start_speed: f32,
}

impl Default for Ragdoll3D {
    /// No bones, off, its paths from this entity, on every layer; a
    /// joint moving 50 m/s or faster at the switch read as a teleport —
    /// past any run or fall a game keeps a character in.
    fn default() -> Self {
        Self {
            bones: Vec::new(),
            active: false,
            root: 0,
            layers: CollisionLayers::default(),
            max_start_speed: 50.0,
        }
    }
}

impl Ragdoll3D {
    /// The registered name a scene file stores it under.
    pub const NAME: &'static str = "Ragdoll3D";
}

/// A body of an active ragdoll: what drives `joint`, spawned and
/// despawned by the ragdoll it belongs to.
///
/// Runtime only, never registered: an entity carrying it is left out of a
/// save and the play snapshot (`format::to_scene_file`), the hierarchy's
/// roots, the editor's undo, and replication.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RagdollPart3D {
    /// The entity whose [`Ragdoll3D`] spawned it.
    pub owner: Entity,
    /// The joint it drives.
    pub joint: Entity,
    /// Where the part's centre is in the joint's space, before its scale:
    /// its bone's `offset`, as spawned.
    pub offset: Vec3,
    /// How the part is turned in the joint's space: its bone's `rotation`.
    pub rotation: Quat,
    /// The joint's local transform before the part first drove it, put
    /// back when the part goes: what a clip that keys only the rotation
    /// does not write again.
    pub local: Transform3D,
}

impl RagdollPart3D {
    /// Where the joint is, in the world, for the part placed at `part` —
    /// [`spawn`]'s placement undone: the joint's rotation and scale are the
    /// part's less its bone's turn, its origin the part's centre less the
    /// offset.
    pub fn joint_pose(&self, part: &Transform3D) -> Transform3D {
        let rotation = (part.rotation * self.rotation.inverse()).normalize();
        Transform3D {
            translation: part.translation - rotation * (part.scale * self.offset),
            rotation,
            scale: part.scale,
        }
    }
}
