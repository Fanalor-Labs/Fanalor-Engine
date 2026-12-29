//! The mesh colliders' geometry that the queries built, no step having.
//!
//! A step builds the geometry of every collider, and a world with nothing
//! to move takes none: its mesh floor would hold nobody. So the query that
//! finds a mesh collider new, or its mesh or its scale changed, builds it,
//! from the triangles the physics was last handed
//! ([`ShapeCache::read`](super::ShapeCache::read)), and keeps it here until
//! a step takes it over (decision d172). Only a mesh's: any other
//! shape is built from the collider alone, and costs less than looking for
//! it.
//!
//! A query says nothing: it may ask before the frame has loaded the model.
//! What could not be built waits in [`Unstepped::take_refused`] for the
//! next read of the meshes, which knows.

use fanalor_assets::MeshSnapshot;
use fanalor_ecs::hash::FastMap;
use fanalor_ecs::Entity;
use fanalor_render::glam::Vec3;
use fanalor_scene::Collider3D;
use parry3d::shape::SharedShape;

use crate::shape::ShapeError;

use super::built::Built;

/// Every mesh collider's geometry where no step has built it.
#[derive(Default)]
pub(super) struct Unstepped {
    built: FastMap<Entity, Built>,
    /// What could not be built, not said yet.
    refused: Vec<(Entity, Collider3D, ShapeError)>,
    /// Entities whose collider went or became another: what was said of
    /// the one they had is said again should it come back.
    changed: Vec<Entity>,
}

impl Unstepped {
    /// The geometry of `entity`'s `collider` under `scale`, built from
    /// `meshes` if it was not, or was built from something else.
    pub(super) fn shape_of(
        &mut self,
        entity: Entity,
        collider: &Collider3D,
        scale: Vec3,
        meshes: &MeshSnapshot,
    ) -> Option<SharedShape> {
        let kept = self.built.get(&entity);
        if !kept.is_some_and(|built| built.is_of(collider, scale)) {
            if kept.is_some_and(|built| !built.is_for(collider)) {
                self.changed.push(entity);
            }
            let built = Built::new(collider, scale, meshes);
            if let Err(why) = &built.shape {
                self.refused.push((entity, collider.clone(), why.clone()));
            }
            self.built.insert(entity, built);
        }
        self.lookup(entity, collider, scale)
    }

    /// The geometry kept for `entity`'s `collider` under `scale`.
    pub(super) fn lookup(
        &self,
        entity: Entity,
        collider: &Collider3D,
        scale: Vec3,
    ) -> Option<SharedShape> {
        let built = self.built.get(&entity)?;
        let shape = built.is_of(collider, scale).then_some(&built.shape)?;
        shape.as_ref().ok().cloned()
    }

    /// Notes that `entity` is a collider no more.
    pub(super) fn forget(&mut self, entity: Entity) {
        if self.take(entity).is_some() {
            self.changed.push(entity);
        }
    }

    /// Lets go of what is kept for `entity`, answering it: for a step to
    /// keep, or because `entity` is a mesh collider no more.
    pub(super) fn take(&mut self, entity: Entity) -> Option<Built> {
        self.built.remove(&entity)
    }

    /// Everything kept, for a new reading of the meshes.
    pub(super) fn each(&mut self) -> impl Iterator<Item = (&Entity, &mut Built)> {
        self.built.iter_mut()
    }

    /// What could not be built since this was last asked, and why.
    pub(super) fn take_refused(&mut self) -> Vec<(Entity, Collider3D, ShapeError)> {
        std::mem::take(&mut self.refused)
    }

    /// The entities whose collider went, or became another, since this was
    /// last asked.
    pub(super) fn take_changed(&mut self) -> Vec<Entity> {
        std::mem::take(&mut self.changed)
    }
}
