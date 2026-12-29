//! One collider's geometry, and what it was built from.

use fanalor_assets::MeshSnapshot;
use fanalor_render::glam::Vec3;
use fanalor_scene::{Collider3D, ColliderShape3D};
use parry3d::shape::SharedShape;

use crate::shape::{self, ShapeError};

/// A collider's geometry, and what it was built from.
pub(super) struct Built {
    collider: Collider3D,
    scale: Vec3,
    /// The revision of the mesh it was read from, if it is a mesh's: a
    /// model re-imported, or loaded since, is built again.
    revision: Option<u64>,
    /// Whether that mesh has since been replaced, removed, or loaded.
    outdated: bool,
    pub(super) shape: Result<SharedShape, ShapeError>,
}

impl Built {
    /// `collider` under `scale`, built, a mesh's triangles from `meshes`.
    pub(super) fn new(collider: &Collider3D, scale: Vec3, meshes: &MeshSnapshot) -> Self {
        Self {
            collider: collider.clone(),
            scale,
            revision: revision(collider, meshes),
            outdated: false,
            shape: shape::build_from(&collider.shape, scale, meshes),
        }
    }

    /// Whether it is `collider`'s under `scale`, from the mesh there is.
    pub(super) fn is_of(&self, collider: &Collider3D, scale: Vec3) -> bool {
        !self.outdated && self.scale == scale && self.collider == *collider
    }

    /// Notes that `meshes` are the ones there are now; whether that is what
    /// made it outdated: the mesh it was read from is not there as it was.
    pub(super) fn read(&mut self, meshes: &MeshSnapshot) -> bool {
        let was = self.outdated;
        self.outdated |= self.revision != revision(&self.collider, meshes);
        self.outdated && !was
    }
}

/// Which triangles `collider`'s mesh has in `meshes`; `None` for one that
/// is not there, and for any other shape.
fn revision(collider: &Collider3D, meshes: &MeshSnapshot) -> Option<u64> {
    match &collider.shape {
        ColliderShape3D::Mesh { mesh, .. } => meshes.revision_of(mesh),
        _ => None,
    }
}
