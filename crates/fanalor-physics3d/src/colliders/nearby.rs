//! Which colliders a query has to look at: those whose bounds it meets,
//! found without looking at the rest.
//!
//! A tree of every collider's bounds ([`tree`](super::tree)), brought up to
//! date by the query that asks — Unity's and Jolt's scene queries read the
//! same kind of tree; theirs is refreshed by the step or by a call the game
//! has to make (`Physics.SyncTransforms`), where a query here is promised
//! the colliders *where they are now*. So each query first reads what was
//! written since the last one ([`fanalor_ecs::changes`]) and re-measures
//! the colliders that depend on it:
//!
//! - its [`Collider3D`]: put on, taken off, resized, despawned;
//! - its [`Transform3D`] and every one above it: a platform moved carries
//!   the bounds of what hangs under it ([`Slot::under`]);
//! - its [`Parent`] and every one above it;
//! - its geometry in the shape cache, which says so when it changes for
//!   another reason: a step built it, or its mesh is not what it was
//!   ([`Nearby::rebuilt`]).
//!
//! That is all a collider's bounds are made of. Everything else a query
//! asks about one — its layers, its body, whether it is a sensor — is read
//! from the world for the few found, and so is their pose: the tree only
//! chooses who is looked at, and a leaf that errs, errs on the large side.

use fanalor_ecs::hash::FastSet;
use fanalor_ecs::{ChangeCursor, Entity, World};
use fanalor_scene::{hierarchy, Collider3D, Parent, Transform3D};
use parry3d::bounding_volume::Aabb;

use super::tree::BoxTree;

/// Every collider of a world by its bounds, as of the last query.
#[derive(Default)]
pub(super) struct Nearby {
    colliders: ChangeCursor,
    transforms: ChangeCursor,
    parents: ChangeCursor,
    /// By [`Entity::index`], which the world hands out densely: most
    /// transforms written are of bones, lamps and particles, and those are
    /// passed over with a look at an empty slot.
    slots: Vec<Slot>,
    /// Every collider's box, by its entity's index.
    tree: BoxTree,
    /// Colliders whose geometry changed since, nothing of theirs written.
    rebuilt: FastSet<Entity>,
    /// How many times it was brought up to date.
    turn: u64,
    /// How many times a collider was come to from an entity above it.
    #[cfg(test)]
    visits: usize,
}

/// What is kept for the entities of one index, one after another.
#[derive(Default)]
struct Slot {
    /// The collider on it.
    known: Option<Box<Known>>,
    /// The colliders that hang under it at any depth, to measure again
    /// when it moves; some, too, of an entity whose index it took.
    under: Option<Box<FastSet<Entity>>>,
    /// The [`Nearby::turn`] `under` was last gone through in: an entity
    /// written many times since a query moves what is under it once.
    spread: u64,
}

/// What a collider's box was made from.
struct Known {
    entity: Entity,
    /// Its own transform.
    transform: Option<Transform3D>,
    /// Every entity above it.
    above: Vec<Entity>,
    /// The [`Nearby::turn`] it was last found stale in, and measured in.
    stale: u64,
    measured: u64,
}

impl Known {
    /// Whether what is above it is what was: [`hierarchy::ancestors`] with
    /// nothing to build. Never in a loop, whose last link leads on.
    fn hangs_still(&self, world: &World) -> bool {
        let mut link = self.entity;
        for above in &self.above {
            if hierarchy::parent_of(world, link) != Some(*above) {
                return false;
            }
            link = *above;
        }
        hierarchy::parent_of(world, link).is_none()
    }
}

/// What of `world`'s `T`s was written since `cursor` last asked; `None`
/// when any may have been.
fn written<'w, T: 'static>(world: &'w World, cursor: &mut ChangeCursor) -> Option<&'w [Entity]> {
    match world.components::<T>() {
        Some(components) => components.changes(cursor),
        // No entity here ever had one, and the first that does is news. A
        // set there was goes only with every other (`World::clear`), so
        // the colliders' own says it is another world.
        None => {
            *cursor = ChangeCursor::default();
            Some(&[])
        }
    }
}

impl Nearby {
    /// Notes that `entity`'s geometry was built anew by a step, or is to
    /// be by the next query. A collider no query has met yet is measured
    /// when one does.
    pub(super) fn rebuilt(&mut self, entity: Entity) {
        if self.known(entity).is_some() {
            self.rebuilt.insert(entity);
        }
    }

    /// Every collider whose bounds meet `within`, in no order, and some
    /// whose bounds only nearly do. Up to date as of the last
    /// [`refresh`](Self::refresh).
    pub(super) fn meeting(&self, within: &Aabb) -> Vec<Entity> {
        let mut found = Vec::new();
        for index in self.tree.meeting(within) {
            if let Some(known) = &self.slots[index as usize].known {
                found.push(known.entity);
            }
        }
        found
    }

    /// Every collider on `entity` or under it, in no order, and perhaps
    /// some that were once.
    pub(super) fn at_or_under(&self, entity: Entity) -> Vec<Entity> {
        let mut found = Vec::new();
        if self.known(entity).is_some() {
            found.push(entity);
        }
        let slot = self.slots.get(entity.index() as usize);
        if let Some(under) = slot.and_then(|slot| slot.under.as_ref()) {
            found.extend(under.iter());
        }
        found
    }

    /// Brings every box up to date with `world`, `measure` answering a
    /// collider's bounds now, or `None` for one that is nowhere. It is told
    /// of each entity that is a collider no more too, with no collider.
    pub(super) fn refresh(
        &mut self,
        world: &World,
        measure: &mut dyn FnMut(Entity, Option<&Collider3D>) -> Option<Aabb>,
    ) {
        self.turn += 1;
        let stale = self.stale(world);
        let colliders = world.components::<Collider3D>();
        let mut boxes = Vec::new();
        for entity in stale {
            match colliders.and_then(|colliders| colliders.get(entity)) {
                Some(collider) => {
                    if self.know(world, entity) {
                        boxes.push((entity.index(), measure(entity, Some(collider))));
                    }
                }
                None => {
                    self.forget(entity);
                    measure(entity, None);
                }
            }
        }
        if !boxes.is_empty() {
            self.tree.set_all(boxes);
        }
    }

    /// Every collider something was written of since the last time, those
    /// that are gone included: one that is gone comes before one that took
    /// its index.
    fn stale(&mut self, world: &World) -> Vec<Entity> {
        let colliders = written::<Collider3D>(world, &mut self.colliders);
        let parents = written::<Parent>(world, &mut self.parents);
        let transforms = written::<Transform3D>(world, &mut self.transforms);
        let mut stale = Vec::new();
        let (Some(colliders), Some(parents)) = (colliders, parents) else {
            // A pass over every one, or another world: whatever is known
            // is looked at again, and whatever there is. What did not move
            // keeps its place in the tree.
            self.rebuilt.clear();
            for known in self.slots.iter().filter_map(|slot| slot.known.as_ref()) {
                stale.push(known.entity);
            }
            for (entity, _) in world.query::<Collider3D>() {
                if self.known(entity).is_none() {
                    stale.push(entity);
                }
            }
            return stale;
        };
        stale.extend_from_slice(colliders);
        for entity in std::mem::take(&mut self.rebuilt) {
            self.add_known(entity, &mut stale);
        }
        for written in [parents, transforms.unwrap_or_default()] {
            for entity in written {
                self.add_depending(*entity, &mut stale);
            }
        }
        if transforms.is_none() {
            // A pass over every transform, as a game's own system may make
            // each tick: those with nothing above them are compared, which
            // is a fraction of measuring them.
            for known in self.slots.iter().filter_map(|slot| slot.known.as_ref()) {
                if !known.above.is_empty()
                    || known.transform.as_ref() != world.get::<Transform3D>(known.entity)
                {
                    stale.push(known.entity);
                }
            }
        }
        stale
    }

    /// Adds to `stale` every collider whose place depends on `entity`'s,
    /// but for those added this turn. A collider is come to once from each
    /// entity above it that was written, however often that was: no more
    /// than the links that composing its pose follows.
    fn add_depending(&mut self, entity: Entity, stale: &mut Vec<Entity>) {
        self.add_known(entity, stale);
        let turn = self.turn;
        let Some(slot) = self.slots.get_mut(entity.index() as usize) else {
            return;
        };
        if std::mem::replace(&mut slot.spread, turn) == turn {
            return;
        }
        let Some(under) = slot.under.take() else {
            return;
        };
        for entity in under.iter() {
            #[cfg(test)]
            {
                self.visits += 1;
            }
            self.add_known(*entity, stale);
        }
        self.slot(entity).under = Some(under);
    }

    /// Adds `entity` to `stale`, a collider that is known, once a turn.
    fn add_known(&mut self, entity: Entity, stale: &mut Vec<Entity>) {
        let turn = self.turn;
        if let Some(known) = self.known_mut(entity) {
            if std::mem::replace(&mut known.stale, turn) != turn {
                stale.push(entity);
            }
        }
    }

    /// What is known of `entity`, a collider.
    fn known(&self, entity: Entity) -> Option<&Known> {
        let known = self.slots.get(entity.index() as usize)?.known.as_deref()?;
        (known.entity == entity).then_some(known)
    }

    /// [`known`](Self::known), to be written.
    fn known_mut(&mut self, entity: Entity) -> Option<&mut Known> {
        let slot = self.slots.get_mut(entity.index() as usize)?;
        let known = slot.known.as_deref_mut()?;
        (known.entity == entity).then_some(known)
    }

    /// Records what `entity`'s box is made from now, and answers whether
    /// it is still to be measured this turn.
    fn know(&mut self, world: &World, entity: Entity) -> bool {
        let turn = self.turn;
        let transform = world.get::<Transform3D>(entity).copied();
        if let Some(known) = self.known_mut(entity) {
            if known.measured == turn {
                return false;
            }
            if known.hangs_still(world) {
                known.transform = transform;
                known.measured = turn;
                return true;
            }
        }
        let above = hierarchy::ancestors(world, entity);
        if let Some(before) = self.slot(entity).known.take() {
            self.unlink(&before);
        }
        for above in &above {
            let under = &mut self.slot(*above).under;
            under.get_or_insert_default().insert(entity);
        }
        self.slot(entity).known = Some(Box::new(Known {
            entity,
            transform,
            above,
            stale: turn,
            measured: turn,
        }));
        true
    }

    /// Forgets `entity`, a collider no more.
    fn forget(&mut self, entity: Entity) {
        if self.known(entity).is_none() {
            return;
        }
        self.tree.set(entity.index(), None);
        if let Some(known) = self.slot(entity).known.take() {
            self.unlink(&known);
        }
    }

    /// Takes the collider `known` from under each it hung under.
    fn unlink(&mut self, known: &Known) {
        for above in &known.above {
            let slot = &mut self.slot(*above).under;
            if let Some(under) = slot {
                under.remove(&known.entity);
                if under.is_empty() {
                    *slot = None;
                }
            }
        }
    }

    /// What is kept for `entity`'s index.
    fn slot(&mut self, entity: Entity) -> &mut Slot {
        let index = entity.index() as usize;
        if index >= self.slots.len() {
            self.slots.resize_with(index + 1, Slot::default);
        }
        &mut self.slots[index]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fanalor_render::glam::Vec3;

    /// A world of `count` colliders, each under one node.
    fn world(count: usize) -> (World, Vec<Entity>) {
        let mut world = World::new();
        let node = world.spawn();
        let mut entities = vec![node];
        for _ in 0..count {
            let entity = world.spawn();
            world.insert(entity, Transform3D::default());
            world.insert(entity, Collider3D::default());
            let link = Parent::resolved(fanalor_scene::SceneId::new(), node);
            world.insert(entity, link);
            entities.push(entity);
        }
        (world, entities)
    }

    fn ask(nearby: &mut Nearby, world: &World) {
        nearby.refresh(world, &mut |_, _| Some(Aabb::new(Vec3::ZERO, Vec3::ONE)));
    }

    /// How many colliders are known, and how many links to what is above.
    fn kept(nearby: &Nearby) -> (usize, usize) {
        let known = nearby.slots.iter().filter(|slot| slot.known.is_some());
        let under = nearby.slots.iter().filter_map(|slot| slot.under.as_ref());
        (known.count(), under.map(|under| under.len()).sum())
    }

    #[test]
    fn a_physics_world_can_still_be_shared_between_threads() {
        fn shared<T: Send + Sync>() {}
        shared::<crate::PhysicsWorld3D>();
        shared::<fanalor_ecs::SparseSet<Transform3D>>();
    }

    /// The work a query does for what was written follows what there is to
    /// look at again, not how often it was written.
    #[test]
    fn an_entity_written_many_times_moves_what_is_under_it_once() {
        const COLLIDERS: usize = 40;
        let mut nearby = Nearby::default();
        let (mut world, entities) = world(COLLIDERS);
        let node = entities[0];
        world.insert(node, Transform3D::default());
        // Another above it, so each collider hangs under two.
        let top = world.spawn();
        world.insert(top, Transform3D::default());
        let link = Parent::resolved(fanalor_scene::SceneId::new(), top);
        world.insert(node, link);
        ask(&mut nearby, &world);
        nearby.visits = 0;
        for _ in 0..30 {
            for entity in [node, top, entities[1]] {
                world.get_mut::<Transform3D>(entity).expect("one");
                world.get_mut::<Parent>(entity);
            }
        }
        nearby.turn += 1;
        let mut stale = nearby.stale(&world);
        assert_eq!(nearby.visits, 2 * COLLIDERS, "once from each above them");
        stale.sort_unstable();
        assert_eq!(stale, entities[1..], "each once");
    }

    /// Everything kept is of a collider there is: a session of spawning
    /// and despawning, or of one level after another, does not grow it.
    #[test]
    fn what_is_gone_is_forgotten() {
        let mut nearby = Nearby::default();
        let (mut world_a, entities) = world(6);
        ask(&mut nearby, &world_a);
        assert_eq!(nearby.at_or_under(entities[0]).len(), 6);
        for _ in 0..50 {
            world_a.despawn(entities[1]);
            let again = world_a.spawn();
            world_a.insert(again, Collider3D::default());
            ask(&mut nearby, &world_a);
            world_a.despawn(again);
            ask(&mut nearby, &world_a);
        }
        assert_eq!(kept(&nearby), (5, 5));
        assert!(nearby.slots.len() <= 7, "{}", nearby.slots.len());
        assert_eq!(nearby.at_or_under(entities[0]).len(), 5);

        let (world_b, _) = world(2);
        ask(&mut nearby, &world_b);
        assert_eq!(kept(&nearby), (2, 2), "another world's");
        // A step's word on one no query knows is not kept either.
        nearby.rebuilt(entities[6]);
        assert!(nearby.rebuilt.is_empty());
    }
}
