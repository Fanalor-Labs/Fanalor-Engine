//! Every collider of a step, placed: its geometry, its pose, its bounds,
//! and the body it moves with.
//!
//! Building parry geometry is not free — a hull is a quickhull, a mesh a
//! BVH — and a collider changes far less often than it moves, so the
//! geometry is kept per entity and rebuilt only when the component, the
//! scale it was built under or the mesh it was read from changes. What is
//! placed each step is the pose. Beside the shapes is what the queries
//! between steps keep (`asked.rs`): their bounds in a tree, and the
//! geometry of the meshes no step has built.
//!
//! **Compounds** (docs/decisions/3d-overview.md, "Bodies, children and
//! compounds"): a collider joins the body on its entity or, failing that,
//! the nearest body above it — its [`owner`] — its pose relative to the
//! body composed from the hierarchy here, every step. A collider with no
//! body above it is static, where the hierarchy puts it.

mod asked;
mod built;
mod nearby;
pub mod owner;
mod tree;
mod unstepped;

use std::sync::{Mutex, MutexGuard, PoisonError};

use fanalor_assets::{AssetPath, MeshPath, MeshSnapshot, Meshes};
use fanalor_ecs::hash::{FastMap, FastSet};
use fanalor_ecs::{Entity, World};
use fanalor_render::glam::Vec3;
use fanalor_scene::{
    BodyType, Collider3D, ColliderShape3D, CollisionLayers, PhysicsMaterial, RigidBody3D, Sensor,
    Transform3D,
};
use parry3d::bounding_volume::{Aabb, BoundingVolume};
use parry3d::math::Pose;
use parry3d::shape::SharedShape;

use crate::shape::{self, ShapeError};
use crate::usable;

use asked::Asked;
use built::Built;

/// One collider as a step sees it.
#[derive(Clone)]
pub struct Placed {
    /// Whose collider.
    pub entity: Entity,
    /// The entity it moves with: its compound's body, or itself when no
    /// body is on it or above it (static).
    pub owner: Entity,
    /// The geometry, scaled.
    pub shape: SharedShape,
    /// Where the geometry sits in the world, offset applied.
    pub pose: Pose,
    /// The owner's frame in the world: its body's translation and
    /// rotation, or the collider entity's own for a static collider.
    pub frame: Pose,
    /// Where the geometry sits in that frame: what the body's mass is
    /// summed from.
    pub local: Pose,
    /// The world bounds, grown by the contact margin.
    pub aabb: Aabb,
    /// Whether its owner is a dynamic body: only a pair with one, or with
    /// a sensor, is worth colliding.
    pub dynamic: bool,
    /// Whether it is a [`Sensor`]: detected, never solved, and weighing
    /// nothing in its body.
    pub sensor: bool,
    /// What it is on and looks at: its own [`CollisionLayers`], else its
    /// body's — set once on a compound, every collider of it follows —
    /// else every layer.
    pub layers: CollisionLayers,
    /// Its surface: its own [`PhysicsMaterial`], else its body's.
    pub material: Option<PhysicsMaterial>,
    /// How much further than the contact margin its pairs look, in metres:
    /// a fast body's move this step ([`crate::continuous`]), zero for the
    /// rest.
    pub reach: f32,
}

/// The geometry of every collider, kept between steps.
#[derive(Default)]
pub struct ShapeCache {
    /// What the steps built.
    built: FastMap<Entity, Built>,
    /// The meshes as they were last read ([`ShapeCache::read`]).
    meshes: Option<MeshSnapshot>,
    /// Entities whose collider was refused, so each is said once until
    /// it changes.
    warned: FastSet<Entity>,
    /// Model meshes found not loaded, said once per mesh rather than per
    /// collider: a level is hundreds of colliders over a few meshes.
    unloaded: FastSet<AssetPath>,
    /// What the queries keep up to date themselves: they hold the world,
    /// and only a `&self` of this.
    asked: Mutex<Asked>,
}

impl std::fmt::Debug for ShapeCache {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ShapeCache")
            .field("built", &self.built.len())
            .field("warned", &self.warned.len())
            .finish()
    }
}

impl ShapeCache {
    /// Forgets every shape: a new scene builds its own.
    pub fn clear(&mut self) {
        self.built.clear();
        self.warned.clear();
        self.unloaded.clear();
        self.meshes = None;
        self.asked = Mutex::default();
    }

    /// Reads `meshes` as they are now, for the queries to build the mesh
    /// colliders from that no step has; says once what they could not. A
    /// look when no mesh was stored or let go since the last time.
    pub(crate) fn read(&mut self, meshes: &Meshes) {
        let meshes = meshes.snapshot();
        let asked = self.asked.get_mut().unwrap_or_else(PoisonError::into_inner);
        if !self.meshes.as_ref().is_some_and(|read| read.is(meshes)) {
            if self.meshes.is_none() {
                // Every mesh was nowhere while there was none to read.
                *asked = Asked::default();
            }
            // What a step built stays where it is until it is built again:
            // a sleeping body and a kept pair know a shape by its address,
            // and the next must not be given the one of the last.
            for (entity, built) in self.built.iter_mut().chain(asked.unstepped.each()) {
                if built.read(meshes) {
                    asked.nearby.rebuilt(*entity);
                }
            }
            self.meshes = Some(meshes.clone());
        }
        for (entity, why) in asked.unstepped.take_refused() {
            // Asked for before the frame had loaded it.
            let come = matches!(&why, ShapeError::NotLoaded(path)
                if meshes.revision_of(&MeshPath::File(path.clone())).is_some());
            if !come {
                self.warned.remove(&entity);
                self.refused(entity, &why);
            }
        }
    }

    /// How many colliders have geometry kept.
    pub fn len(&self) -> usize {
        self.built.len()
    }

    /// Whether no collider has geometry kept.
    pub fn is_empty(&self) -> bool {
        self.built.is_empty()
    }

    /// The geometry kept for `entity`'s `collider` under `scale`, if it is
    /// kept and was built from the same component and scale — what a query
    /// reads between steps. A mesh's is as the meshes were last handed over
    /// ([`PhysicsWorld3D::read_meshes`](crate::PhysicsWorld3D::read_meshes)).
    pub fn lookup(
        &self,
        entity: Entity,
        collider: &Collider3D,
        scale: Vec3,
    ) -> Option<SharedShape> {
        if let Some(built) = self.built.get(&entity) {
            if built.is_of(collider, scale) {
                return built.shape.as_ref().ok().cloned();
            }
        }
        if !matches!(collider.shape, ColliderShape3D::Mesh { .. }) {
            return None;
        }
        let asked = self.asked.lock().unwrap_or_else(PoisonError::into_inner);
        asked.unstepped.lookup(entity, collider, scale)
    }

    /// The geometry of `entity`'s mesh `collider` where it is in `world`
    /// now, built if no query or step has.
    pub(crate) fn mesh_now(
        &self,
        world: &World,
        entity: Entity,
        collider: &Collider3D,
        scale: Vec3,
    ) -> Option<SharedShape> {
        drop(self.up_to_date(world));
        self.lookup(entity, collider, scale)
    }

    /// `collider`'s geometry from the meshes as last read, kept nowhere:
    /// what the queries' own is held to.
    #[cfg(test)]
    pub(crate) fn afresh(&self, collider: &Collider3D, scale: Vec3) -> Option<SharedShape> {
        Built::new(collider, scale, self.meshes.as_ref()?)
            .shape
            .ok()
    }

    /// The geometry a query meets `entity`'s `collider` with under `scale`:
    /// what is [kept](Self::lookup), else built here — a mesh aside, which
    /// was when the query looked for what is near it, if it can be.
    pub(crate) fn geometry(
        &self,
        entity: Entity,
        collider: &Collider3D,
        scale: Vec3,
    ) -> Option<SharedShape> {
        self.lookup(entity, collider, scale)
            .or_else(|| shape::build_unstored(&collider.shape, scale)?.ok())
    }

    /// Every collider of `world` whose bounds, where it is now, meet
    /// `within`, in no order — and some whose bounds only nearly do.
    pub(crate) fn meeting(&self, world: &World, within: &Aabb) -> Vec<Entity> {
        self.up_to_date(world).nearby.meeting(within)
    }

    /// Every collider of `world` on `entity` or under it at any depth, in
    /// no order: a body's whole compound, and what a body between them has.
    pub(crate) fn at_or_under(&self, world: &World, entity: Entity) -> Vec<Entity> {
        self.up_to_date(world).nearby.at_or_under(entity)
    }

    /// What the queries keep, with every collider where `world` has it now
    /// and every mesh there built.
    fn up_to_date(&self, world: &World) -> MutexGuard<'_, Asked> {
        let mut asked = self.asked.lock().unwrap_or_else(|poisoned| {
            // A query panicked half way through bringing it up to date:
            // start again rather than trust what it left.
            self.asked.clear_poison();
            let mut asked = poisoned.into_inner();
            *asked = Asked::default();
            asked
        });
        let Asked { nearby, unstepped } = &mut *asked;
        nearby.refresh(world, &mut |entity, collider| {
            let transform = collider.and_then(|_| usable::composed_pose(world, entity).ok());
            let (Some(collider), Some(transform)) = (collider, transform) else {
                unstepped.take(entity);
                return None;
            };
            let scale = transform.scale;
            let stepped = self
                .built
                .get(&entity)
                .filter(|built| built.is_of(collider, scale));
            let shape = match (&collider.shape, stepped, &self.meshes) {
                (ColliderShape3D::Mesh { .. }, None, Some(meshes)) => {
                    unstepped.shape_of(entity, collider, scale, meshes)?
                }
                (shape, stepped, _) => {
                    unstepped.take(entity);
                    match stepped {
                        Some(built) => built.shape.as_ref().ok()?.clone(),
                        None => shape::build_unstored(shape, scale)?.ok()?,
                    }
                }
            };
            Some(shape.compute_aabb(&shape::pose(&transform, collider.offset)))
        });
        asked
    }

    /// Every collider in `world` that can collide, placed, bounds grown by
    /// `margin`. A collider is left out — and said why, once — when its
    /// shape cannot be built, its transform or its body's cannot be
    /// simulated ([`usable`]), or its shape is refused in its body
    /// ([`Collider3D::problem`]: a triangle mesh in a dynamic compound).
    pub fn place(&mut self, world: &World, meshes: &Meshes, margin: f32) -> Vec<Placed> {
        self.read(meshes);
        let meshes = meshes.snapshot();
        let mut seen = FastSet::default();
        let mut placed = Vec::new();
        for (entity, collider) in world.query::<Collider3D>() {
            seen.insert(entity);
            let owner = owner::of(world, entity);
            let body = owner.and_then(|owner| world.get::<RigidBody3D>(owner));
            let (transform, frame) = match poses(world, entity, owner) {
                Ok(poses) => poses,
                Err(why) => {
                    self.warn(entity, &why);
                    continue;
                }
            };
            if let Some(problem) = collider.problem(body) {
                self.warn(entity, problem);
                continue;
            }
            let shape = match self.shape_of(entity, collider, transform.scale, meshes) {
                Ok(shape) => shape,
                Err(error) => {
                    self.refused(entity, &error);
                    continue;
                }
            };
            let pose = shape::pose(&transform, collider.offset);
            let aabb = shape.compute_aabb(&pose).loosened(margin);
            let owner = owner.unwrap_or(entity);
            let layers = world
                .get::<CollisionLayers>(entity)
                .or_else(|| world.get::<CollisionLayers>(owner))
                .copied()
                .unwrap_or_default();
            let material = world
                .get::<PhysicsMaterial>(entity)
                .or_else(|| world.get::<PhysicsMaterial>(owner))
                .copied();
            placed.push(Placed {
                entity,
                owner,
                shape,
                local: frame.inv_mul(&pose),
                pose,
                frame,
                aabb,
                dynamic: body.is_some_and(|body| body.body_type == BodyType::Dynamic),
                sensor: world.get::<Sensor>(entity).is_some(),
                layers,
                material,
                reach: 0.0,
            });
        }
        // A despawned collider, or one whose component was removed, takes
        // its geometry with it.
        self.built.retain(|entity, _| seen.contains(entity));
        self.warned.retain(|entity| seen.contains(entity));
        placed
    }

    /// The geometry of `collider` under `scale`, built if it was not, or
    /// was built from something else.
    fn shape_of(
        &mut self,
        entity: Entity,
        collider: &Collider3D,
        scale: Vec3,
        meshes: &MeshSnapshot,
    ) -> Result<SharedShape, ShapeError> {
        let current = self
            .built
            .get(&entity)
            .is_some_and(|built| built.is_of(collider, scale));
        if !current {
            let asked = self.asked.get_mut().unwrap_or_else(PoisonError::into_inner);
            asked.nearby.rebuilt(entity);
            let built = match asked.unstepped.take(entity) {
                Some(built) if built.is_of(collider, scale) => built,
                _ => {
                    // A changed collider gets a fresh chance to be said wrong.
                    self.warned.remove(&entity);
                    Built::new(collider, scale, meshes)
                }
            };
            self.built.insert(entity, built);
        }
        self.built
            .get(&entity)
            .expect("inserted above when missing")
            .shape
            .clone()
    }

    /// Says once why `entity`'s shape could not be built — once per mesh
    /// for a model that is not loaded.
    fn refused(&mut self, entity: Entity, error: &ShapeError) {
        if let ShapeError::NotLoaded(path) = error {
            if self.unloaded.insert(path.clone()) {
                log::warn!("a Collider3D does not collide yet: {error}");
            }
            return;
        }
        self.warn(entity, &error.to_string());
    }

    /// Says once why `entity`'s collider is left out.
    fn warn(&mut self, entity: Entity, why: &str) {
        if self.warned.insert(entity) {
            log::warn!("{entity:?}'s Collider3D does not collide: {why}");
        }
    }
}

/// The collider's world transform, and its owner's frame: the body's
/// pose when it has one (a body is a root, its transform read as world
/// space), else the collider's own.
pub(crate) fn poses(
    world: &World,
    entity: Entity,
    owner: Option<Entity>,
) -> Result<(Transform3D, Pose), String> {
    let transform = usable::composed_pose(world, entity).map_err(|why| why.to_string())?;
    // The body's own collider too: a body the step refuses (a parented
    // one, from a broken file) takes every collider it has with it,
    // never leaving the one on its entity behind as a static obstacle.
    let frame = match owner {
        Some(owner) => {
            let body = usable::world_pose(world, owner)
                .map_err(|why| format!("the body it belongs to is not simulated: {why}"))?;
            Pose::from_parts(body.translation, body.rotation)
        }
        None => Pose::from_parts(transform.translation, transform.rotation),
    };
    Ok((transform, frame))
}
