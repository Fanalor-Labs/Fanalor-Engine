//! One collider's geometry, and what it was built from.

use fanalor_assets::MeshSnapshot;
use fanalor_render::glam::Vec3;
use fanalor_scene::{Collider3D, ColliderShape3D};
use parry3d::shape::SharedShape;

use crate::shape::{self, ShapeError};

/// How far a scale may be from the one a shape was built at and still be
/// that size, as a part of it. A collider under a parent has its scale taken
/// out of its composed matrix, and it comes back some bits off each time
/// anything above it turns: 1e-5 is a hundred times that, and a hundredth
/// of a millimetre on a metre.
const SAME_SCALE: f32 = 1e-5;

/// A collider's geometry, and what it was built from.
pub(super) struct Built {
    collider: Collider3D,
    /// The scale it was built at, not the last one it was asked for with:
    /// what it is compared to, so that many small steps still add up to a
    /// change.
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
        !self.outdated && same_scale(self.scale, scale) && self.is_for(collider)
    }

    /// Whether it is `collider`'s, at whatever scale and from whatever mesh.
    pub(super) fn is_for(&self, collider: &Collider3D) -> bool {
        self.collider == *collider
    }

    /// Notes that `meshes` are the ones there are now; whether that is what
    /// made it outdated: the mesh it was read from is not there as it was.
    pub(super) fn read(&mut self, meshes: &MeshSnapshot) -> bool {
        let was = self.outdated;
        self.outdated |= self.revision != revision(&self.collider, meshes);
        self.outdated && !was
    }
}

/// Whether `scale` is `built` but for rounding, each axis against its own
/// size: a thin one beside a long one is told apart as finely, a mirrored
/// one is another, and an axis scaled to nothing is the same as nothing
/// else.
fn same_scale(built: Vec3, scale: Vec3) -> bool {
    #[cfg(test)]
    if tests::EXACT.get() {
        return built == scale;
    }
    let apart = (scale - built).abs();
    apart.cmple(built.abs() * SAME_SCALE).all()
}

/// Which triangles `collider`'s mesh has in `meshes`; `None` for one that
/// is not there, and for any other shape.
fn revision(collider: &Collider3D, meshes: &MeshSnapshot) -> Option<u64> {
    match &collider.shape {
        ColliderShape3D::Mesh { mesh, .. } => meshes.revision_of(mesh),
        _ => None,
    }
}

#[cfg(test)]
pub(super) mod tests {
    use std::cell::Cell;

    use super::*;

    thread_local! {
        /// Whether only the very scale a shape was built at is the same.
        pub(super) static EXACT: Cell<bool> = const { Cell::new(false) };
    }

    /// Runs `work` with every shape built at the scale it is asked for
    /// with, to the last bit: what is compared with shapes built afresh.
    pub(crate) fn at_exact_scales<R>(work: impl FnOnce() -> R) -> R {
        EXACT.set(true);
        let result = work();
        EXACT.set(false);
        result
    }

    #[test]
    fn a_scale_is_the_same_but_for_rounding_axis_by_axis() {
        let same = |built: [f32; 3], scale: [f32; 3]| same_scale(built.into(), scale.into());
        assert!(same([1.3, 0.2, 40.0], [1.300_001, 0.2, 39.9999]));
        assert!(!same([1.3, 0.2, 40.0], [1.3002, 0.2, 40.0]));
        assert!(same([-2.0, 1.0, 1.0], [-2.000_002, 1.0, 1.0]), "mirrored");
        assert!(!same([-2.0, 1.0, 1.0], [2.0, 1.0, 1.0]), "mirrored back");
        assert!(same([0.0, 1.0, 1.0], [0.0, 1.0, 1.0]), "flat");
        assert!(same([0.0, 1.0, 1.0], [-0.0, 1.0, 1.0]), "flat");
        assert!(!same([0.0, 1.0, 1.0], [1e-6, 1.0, 1.0]), "flat no more");
        assert!(!same([1e-6, 1.0, 1.0], [0.0, 1.0, 1.0]), "flat now");
        assert!(!same([1e-6, 1.0, 1.0], [2e-6, 1.0, 1.0]), "tiny, twice");
        assert!(!same([1.0; 3], [f32::NAN, 1.0, 1.0]));
    }

    #[test]
    fn a_scale_that_creeps_is_built_again() {
        let collider = Collider3D::cuboid(Vec3::ONE);
        let meshes = MeshSnapshot::default();
        let mut built = Built::new(&collider, Vec3::ONE, &meshes);
        let mut builds = 0;
        let mut scale = 1.0;
        for _ in 0..1000 {
            scale *= 1.0 + 2e-6;
            let now = Vec3::splat(scale);
            if !built.is_of(&collider, now) {
                built = Built::new(&collider, now, &meshes);
                builds += 1;
            }
            assert!((built.scale.x - scale).abs() < 2e-5 * scale);
        }
        assert!((100..400).contains(&builds), "{builds}");
    }
}
