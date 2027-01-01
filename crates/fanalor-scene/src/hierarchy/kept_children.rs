//! Every parent's children, kept from one look to the next.
//!
//! [`ChildIndex`](super::ChildIndex) reads every [`Parent`] of the world each
//! time it is made, which is right for a walk now and then. Something that
//! walks every fixed step — lag compensation's record, which wants the pieces
//! under some thirty characters — would pay for the houses and the trees sixty
//! times a second. This one is made once and then told apart only by the links
//! written since ([`fanalor_ecs::changes`]).

use fanalor_ecs::hash::FastMap;
use fanalor_ecs::{ChangeCursor, Entity, World};

use super::parent::Parent;

/// The children of every entity some link names, in step with a world as of
/// the last [`refresh`](Self::refresh).
#[derive(Debug, Clone, Default)]
pub struct KeptChildren {
    /// No list is empty.
    children: FastMap<Entity, Vec<Entity>>,
    /// Where each child is: its parent, and its place in that one's list.
    /// By it a child is taken off without a look at the others, however
    /// many a level's root has.
    places: FastMap<Entity, (Entity, usize)>,
    links: ChangeCursor,
}

impl KeptChildren {
    /// Brings the lists up to `world` as it is. Costs the links inserted,
    /// removed or lent mutably since the last time; or every link, where
    /// [`SparseSet::changes`](fanalor_ecs::SparseSet::changes) cannot say
    /// which: the first time, for another world, after a pass over them all
    /// mutably, and after more writes than it keeps.
    pub fn refresh(&mut self, world: &World) {
        let Some(links) = world.components::<Parent>() else {
            // No entity has had a parent since the world was made or cleared.
            *self = Self::default();
            return;
        };
        let Some(written) = links.changes(&mut self.links) else {
            self.read_all(world);
            return;
        };
        for &child in written {
            let parent = links.get(child).and_then(|link| link.entity);
            self.put(child, parent);
        }
    }

    /// `parent`'s children, in no order; empty for an entity with none.
    pub fn children(&self, parent: Entity) -> &[Entity] {
        self.children.get(&parent).map_or(&[], Vec::as_slice)
    }

    /// Forgets the lists and reads every link.
    fn read_all(&mut self, world: &World) {
        self.children.clear();
        self.places.clear();
        for (child, link) in world.query::<Parent>() {
            self.put(child, link.entity);
        }
    }

    /// Lists `child` under `parent`, or under none, and no longer where it
    /// was.
    fn put(&mut self, child: Entity, parent: Option<Entity>) {
        let before = self.places.get(&child).map(|&(parent, _)| parent);
        if before == parent {
            return;
        }
        self.take(child);
        if let Some(parent) = parent {
            let list = self.children.entry(parent).or_default();
            self.places.insert(child, (parent, list.len()));
            list.push(child);
        }
    }

    /// Takes `child` off the list it is on, and the list away with the
    /// last; the last of the list takes its place.
    fn take(&mut self, child: Entity) {
        let Some((parent, place)) = self.places.remove(&child) else {
            return;
        };
        let Some(list) = self.children.get_mut(&parent) else {
            return;
        };
        list.swap_remove(place);
        if let Some(moved) = list.get(place) {
            self.places.insert(*moved, (parent, place));
        }
        if list.is_empty() {
            self.children.remove(&parent);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hierarchy::{clear_parent, set_parent, ChildIndex};
    use crate::{SceneId, Transform3D};

    fn spawn(world: &mut World) -> Entity {
        let entity = world.spawn();
        world.insert(entity, SceneId::new());
        world.insert(entity, Transform3D::default());
        entity
    }

    /// `kept`, refreshed, says of every one of `entities` what an index made
    /// now says.
    fn assert_in_step(kept: &mut KeptChildren, world: &World, entities: &[Entity]) {
        kept.refresh(world);
        let made = ChildIndex::new(world);
        for &entity in entities {
            let mut children = kept.children(entity).to_vec();
            children.sort_unstable();
            assert_eq!(children, made.children(entity), "{entity:?}");
        }
        for (&child, &(parent, place)) in &kept.places {
            assert_eq!(kept.children[&parent][place], child);
        }
        assert!(kept.children.values().all(|list| !list.is_empty()));
        assert_eq!(
            kept.places.len(),
            kept.children.values().map(Vec::len).sum::<usize>()
        );
    }

    #[test]
    fn every_way_a_link_changes_is_followed() {
        let mut world = World::new();
        let mut kept = KeptChildren::default();
        let mut all: Vec<Entity> = (0..8).map(|_| spawn(&mut world)).collect();
        assert_in_step(&mut kept, &world, &all);

        for child in [5, 3, 4] {
            set_parent(&mut world, all[child], all[0]).expect("linked");
        }
        assert_in_step(&mut kept, &world, &all);
        assert_eq!(kept.children(all[0]).len(), 3);

        // Moved to another, taken off, added, and despawned, between looks.
        set_parent(&mut world, all[3], all[1]).expect("moved");
        clear_parent(&mut world, all[4]);
        set_parent(&mut world, all[6], all[0]).expect("added");
        world.despawn(all[5]);
        assert_in_step(&mut kept, &world, &all);

        // The freed slot taken by another, under the same parent.
        let reused = spawn(&mut world);
        assert_eq!(reused.index(), all[5].index());
        set_parent(&mut world, reused, all[0]).expect("linked");
        all.push(reused);
        assert_in_step(&mut kept, &world, &all);
        assert_eq!(kept.children(all[0]).len(), 2);

        // A link whose parent is gone stays under it; one that no longer
        // resolves is under none.
        world.despawn(all[1]);
        world.get_mut::<Parent>(all[6]).expect("linked").entity = None;
        assert_in_step(&mut kept, &world, &all);

        // Any may have changed.
        for (_, link) in world.query_mut::<Parent>() {
            link.entity = Some(all[7]);
        }
        assert_in_step(&mut kept, &world, &all);
    }

    /// A level's root with thousands right under it, moved to another and
    /// half of them gone, in one look: a list kept in order would shift the
    /// rest for each.
    #[test]
    fn a_wide_parent_is_followed_without_a_look_at_its_other_children() {
        let mut world = World::new();
        let roots = [spawn(&mut world), spawn(&mut world)];
        let children: Vec<Entity> = (0..20_000).map(|_| spawn(&mut world)).collect();
        for &child in &children {
            set_parent(&mut world, child, roots[0]).expect("linked");
        }
        let mut kept = KeptChildren::default();
        assert_in_step(&mut kept, &world, &roots);
        for &child in &children {
            set_parent(&mut world, child, roots[1]).expect("moved");
        }
        assert_in_step(&mut kept, &world, &roots);
        for &child in children.iter().step_by(3) {
            world.despawn(child);
        }
        assert_in_step(&mut kept, &world, &roots);
        assert_eq!(kept.children(roots[0]), []);
    }

    #[test]
    fn another_world_is_read_anew() {
        let mut kept = KeptChildren::default();
        let mut world = World::new();
        let (parent, child) = (spawn(&mut world), spawn(&mut world));
        set_parent(&mut world, child, parent).expect("linked");
        assert_in_step(&mut kept, &world, &[parent, child]);

        // The same entities, the other way round.
        let mut other = World::new();
        let (a, b) = (spawn(&mut other), spawn(&mut other));
        set_parent(&mut other, a, b).expect("linked");
        assert_in_step(&mut kept, &other, &[a, b]);

        other.clear();
        assert_in_step(&mut kept, &other, &[a, b]);
        assert!(kept.places.is_empty());
        assert_in_step(&mut kept, &world, &[parent, child]);
    }
}
