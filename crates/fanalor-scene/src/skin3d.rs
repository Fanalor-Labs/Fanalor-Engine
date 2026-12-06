//! A mesh bent by joints: the 3D twin of nothing yet — 2D's skinned sprite
//! ([`SkinnedSprite`](crate::SkinnedSprite)) stores its own mesh and
//! weights, where a 3D mesh brings its weights in its file.
//!
//! **Joints are entities.** A joint is any entity in the hierarchy — in a
//! model, a glTF node's record — and the animator moves it as it moves any
//! entity (stage 154's clips, bound by name). [`Skin3D`] sits on the
//! entity drawing the skinned [`MeshInstance3D`](crate::MeshInstance3D)
//! and names its joints by path from an ancestor `root` parents up, so
//! each copy of a prefab binds its own joints. Each frame [`pose`] turns
//! the joints' world matrices into the mesh's joint palette; the GPU blends
//! each vertex's four ([`fanalor_render::render3d::skin`]).

pub mod pose;
#[cfg(test)]
pub(crate) mod tests;

use serde::{Deserialize, Serialize};

pub use pose::{joint_palette, joint_palette_into, skin_root};

/// The joints that bend the entity's skinned mesh: Godot's `Skin` with its
/// `Skeleton3D` path, Unity's `SkinnedMeshRenderer.bones`.
///
/// A joint whose path names nothing holds its vertices where the mesh is,
/// warned about once. More than
/// [`MAX_JOINTS`](fanalor_render::render3d::MAX_JOINTS) is refused with
/// the reason and the mesh drawn unbent. On a mesh with no joint weights it
/// does nothing.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Skin3D {
    /// How many parents up from this entity the joint paths start: 0 is
    /// this entity, 1 its parent. A model's prefab counts up to the model's
    /// root, so a path reads as a clip's does (`Import/Hip/Knee`).
    #[serde(default)]
    pub root: u32,
    /// The joints by path of names from the root, in the order the mesh's
    /// joint indices name them.
    #[serde(default)]
    pub joints: Vec<String>,
    /// One per joint: the inverse of the joint's world matrix when the
    /// mesh was bound to it, relative to the root, column-major 4×4. A
    /// joint past the list binds at the identity.
    #[serde(default)]
    pub inverse_binds: Vec<[f32; 16]>,
}

impl Skin3D {
    /// The registered name a scene file stores it under.
    pub const NAME: &'static str = "Skin3D";
}
