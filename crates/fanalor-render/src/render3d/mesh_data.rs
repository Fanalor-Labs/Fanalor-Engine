//! A 3D mesh on the CPU: vertices and the triangles that index them.

use std::fmt;

use glam::Vec3;

use super::bounds::Aabb3;
use super::skin::{SkinBounds3D, SkinVertex3D};
use super::vertex::Vertex3D;

/// Vertices and triangle indices, three per triangle, counter-clockwise
/// seen from outside — what [`Mesh3D`](super::Mesh3D) uploads — and, for
/// a skinned mesh, each vertex's joints and weights beside it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MeshData3D {
    /// The vertices.
    pub vertices: Vec<Vertex3D>,
    /// Indices into `vertices`, three per triangle.
    pub indices: Vec<u32>,
    /// One per vertex for a skinned mesh (stage 155), empty for a rigid
    /// one.
    pub skin: Vec<SkinVertex3D>,
}

/// Why a [`MeshData3D`] cannot be drawn.
///
/// Non-exhaustive: a 0.6.x patch may add a variant, so a `match` on it outside
/// this crate keeps a `_` arm. One naming every variant does not compile (stage
/// 173b, docs/decisions/173b-from-0-6-a-patch-keeps-the-api.md):
///
/// ```compile_fail
/// use fanalor_render::render3d::MeshDataError as E;
///
/// fn every(error: &E) -> u8 {
///     match error {
///         E::Empty
///         | E::PartialTriangle(..)
///         | E::IndexOutOfRange { .. }
///         | E::NonFinite(..)
///         | E::SkinLength { .. } => 0,
///     }
/// }
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum MeshDataError {
    /// No triangle at all.
    Empty,
    /// The index count is not a multiple of three.
    PartialTriangle(usize),
    /// An index names a vertex past the last.
    IndexOutOfRange {
        /// The index.
        index: u32,
        /// How many vertices there are.
        vertices: usize,
    },
    /// A position is not a finite number.
    NonFinite(usize),
    /// The skin stream is not one entry per vertex.
    SkinLength {
        /// Its entries.
        skin: usize,
        /// The vertices.
        vertices: usize,
    },
}

impl fmt::Display for MeshDataError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => write!(f, "the mesh has no triangles"),
            Self::PartialTriangle(n) => write!(f, "{n} indices is not whole triangles"),
            Self::IndexOutOfRange { index, vertices } => {
                write!(f, "index {index} is past the last of {vertices} vertices")
            }
            Self::NonFinite(at) => write!(f, "vertex {at} is not a finite position"),
            Self::SkinLength { skin, vertices } => {
                write!(f, "its skin has {skin} entries for {vertices} vertices")
            }
        }
    }
}

impl std::error::Error for MeshDataError {}

impl MeshData3D {
    /// Whether it can be drawn: whole triangles, every index naming a
    /// vertex, every position finite, a skin stream (if any) one an entry
    /// per vertex.
    pub fn check(&self) -> Result<(), MeshDataError> {
        if !self.skin.is_empty() && self.skin.len() != self.vertices.len() {
            return Err(MeshDataError::SkinLength {
                skin: self.skin.len(),
                vertices: self.vertices.len(),
            });
        }
        if self.indices.is_empty() {
            return Err(MeshDataError::Empty);
        }
        if !self.indices.len().is_multiple_of(3) {
            return Err(MeshDataError::PartialTriangle(self.indices.len()));
        }
        if let Some(&index) = self
            .indices
            .iter()
            .find(|&&i| i as usize >= self.vertices.len())
        {
            return Err(MeshDataError::IndexOutOfRange {
                index,
                vertices: self.vertices.len(),
            });
        }
        if let Some(at) = self
            .vertices
            .iter()
            .position(|v| !Vec3::from(v.position).is_finite())
        {
            return Err(MeshDataError::NonFinite(at));
        }
        Ok(())
    }

    /// The box around every vertex, or `None` with no vertices.
    pub fn bounds(&self) -> Option<Aabb3> {
        Aabb3::from_points(self.vertices.iter().map(|v| Vec3::from(v.position)))
    }

    /// Whether it has a skin stream: drawn posed by a skin's joints.
    pub fn is_skinned(&self) -> bool {
        !self.skin.is_empty()
    }

    /// Each joint's box at bind, for culling it posed; `None` for a rigid
    /// mesh (or a stream that does not match, which `check` refuses).
    pub fn skin_bounds(&self) -> Option<SkinBounds3D> {
        SkinBounds3D::of(&self.vertices, &self.skin)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(x: f32) -> Vertex3D {
        Vertex3D {
            position: [x, 0.0, 0.0],
            normal: [0.0, 1.0, 0.0],
            uv: [0.0; 2],
            tangent: [1.0, 0.0, 0.0, 1.0],
        }
    }

    #[test]
    fn a_mesh_is_checked_before_it_is_drawn() {
        let mut mesh = MeshData3D {
            vertices: vec![at(0.0), at(1.0), at(2.0)],
            indices: vec![0, 1, 2],
            skin: Vec::new(),
        };
        assert_eq!(mesh.check(), Ok(()));
        mesh.indices.push(0);
        assert_eq!(mesh.check(), Err(MeshDataError::PartialTriangle(4)));
        mesh.indices = vec![0, 1, 3];
        assert!(matches!(
            mesh.check(),
            Err(MeshDataError::IndexOutOfRange { index: 3, .. })
        ));
        mesh.indices.clear();
        assert_eq!(mesh.check(), Err(MeshDataError::Empty));
        mesh.indices = vec![0, 1, 2];
        mesh.vertices[1].position[2] = f32::INFINITY;
        assert_eq!(mesh.check(), Err(MeshDataError::NonFinite(1)));
        mesh.vertices[1].position[2] = 0.0;
        mesh.skin = vec![SkinVertex3D::RIGID; 2];
        assert_eq!(
            mesh.check(),
            Err(MeshDataError::SkinLength {
                skin: 2,
                vertices: 3
            })
        );
    }
}
