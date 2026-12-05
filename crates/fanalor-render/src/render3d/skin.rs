//! Skeletal skinning (stage 155): a mesh whose vertices are carried by the
//! joints of a skin — each vertex by up to four, weighted — posed on the
//! GPU from one palette of joint matrices per skin.
//!
//! The 3D twin of [`skinning`](crate::skinning), beside it rather than
//! inside it: a skinned [`Mesh3D`](super::Mesh3D) has a second vertex
//! stream ([`SkinVertex3D`]) beside its [`Vertex3D`](super::Vertex3D)s; a
//! [`MeshDraw3D`](super::MeshDraw3D) naming a palette of the scene's
//! ([`JointPalette3D`]) is drawn through the `_skinned` vertex entries in
//! every pass — main, shadow and ID — with that palette bound as group 2
//! at its offset of one uniform buffer ([`JointPalettes3D`]). Linear blend
//! skinning, as glTF defines it; [`deform`] is the same blend on the CPU,
//! what the tests and the editor measure against, and
//! [`SkinBounds3D::posed`] the box a posed mesh is culled by.

mod bounds;
mod draw;
mod palette;
mod palettes;
mod reference;
mod vertex;

pub use bounds::SkinBounds3D;
pub(crate) use draw::{bind_skin, vertex_of};
pub use palette::{JointPalette3D, SkinRefused, MAX_JOINTS, PALETTE_BYTES};
pub use palettes::JointPalettes3D;
pub use reference::{deform, skin_matrix};
pub use vertex::SkinVertex3D;
