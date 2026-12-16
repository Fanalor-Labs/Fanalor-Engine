//! Why a ragdoll is not spawned: said by the inspector, and logged once
//! while it lasts rather than every frame.

use fanalor_ecs::{Entity, World};

use super::Ragdoll3D;

/// What stops a [`Ragdoll3D`] from spawning its parts. One that has a
/// problem stays animated, whatever its `active` says.
///
/// Non-exhaustive: a 0.6.x patch may add a variant, so a `match` on it
/// outside this crate keeps a `_` arm. One naming every variant does not
/// compile (docs/CONVENTIONS.md, stage 173b):
///
/// ```compile_fail
/// use fanalor_scene::ragdoll3d::RagdollProblem3D as P;
///
/// fn every(problem: P) -> u8 {
///     match problem {
///         P::NoBones | P::NoRoot | P::NoJoint { .. } | P::SameJoint { .. } => 0,
///     }
/// }
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum RagdollProblem3D {
    /// It has no bones: nothing to fall as.
    NoBones,
    /// The hierarchy is not `root` parents deep above it: nothing to name
    /// the joints from.
    NoRoot,
    /// No entity with a `Transform3D` has this bone's path under the root.
    NoJoint {
        /// The bone, by its place in `bones`.
        bone: usize,
    },
    /// This bone names the same joint as an earlier one: two bodies cannot
    /// both drive it.
    SameJoint {
        /// The second bone naming it, by its place in `bones`.
        bone: usize,
    },
}

impl RagdollProblem3D {
    /// The reason in a few words, for an inspector line and a log.
    pub fn describe(self) -> String {
        match self {
            Self::NoBones => "it has no bones".to_owned(),
            Self::NoRoot => "the hierarchy is not `root` parents deep".to_owned(),
            Self::NoJoint { bone } => {
                format!("bone {bone}: no 3D joint has its path under the root")
            }
            Self::SameJoint { bone } => {
                format!("bone {bone}: names a joint an earlier bone drives")
            }
        }
    }
}

/// What stops the [`Ragdoll3D`] on `owner` from spawning, if anything.
/// `None` when it has none, or what it has can spawn.
pub fn problem(world: &World, owner: Entity) -> Option<RagdollProblem3D> {
    let ragdoll = world.get::<Ragdoll3D>(owner)?;
    super::spawn::joints(world, owner, ragdoll).err()
}
