//! Dynamic bodies joined by contacts, which sleep and wake as one.

use fanalor_ecs::{Entity, World};

use super::{is_dynamic, is_moving_kinematic};
use crate::hash::{FastMap, FastSet};

/// Dynamic bodies joined by contacts, as a union-find. Static and kinematic
/// bodies join nothing — a floor under two separate stacks does not make them
/// one island — but a kinematic one that is moving *drives* whatever it
/// touches.
pub(super) struct Islands {
    parent: FastMap<Entity, Entity>,
    pub(super) driven: FastSet<Entity>,
}

impl Islands {
    pub(super) fn from_contacts(world: &World, contacts: &[(Entity, Entity)]) -> Self {
        let mut islands = Self {
            parent: FastMap::default(),
            driven: FastSet::default(),
        };
        for &(a, b) in contacts {
            let (a_dynamic, b_dynamic) = (is_dynamic(world, a), is_dynamic(world, b));
            if a_dynamic && b_dynamic {
                islands.union(a, b);
            }
            if a_dynamic && is_moving_kinematic(world, b) {
                islands.driven.insert(a);
            }
            if b_dynamic && is_moving_kinematic(world, a) {
                islands.driven.insert(b);
            }
        }
        // Every entry pointed straight at its root, once, so each later
        // `root` is one lookup rather than a walk down a chain as long as
        // the island — a settled pyramid is a single island of hundreds.
        let roots: Vec<(Entity, Entity)> = islands
            .parent
            .keys()
            .map(|&entity| (entity, islands.root(entity)))
            .collect();
        islands.parent.extend(roots);
        // Driven is a property of the island, not of the one body touching.
        let driven: Vec<Entity> = islands.driven.iter().copied().collect();
        islands.driven = driven.into_iter().map(|e| islands.root(e)).collect();
        islands
    }

    pub(super) fn root(&self, entity: Entity) -> Entity {
        let mut cursor = entity;
        // Bounded by the number of entries: every step moves towards a root.
        for _ in 0..=self.parent.len() {
            match self.parent.get(&cursor) {
                Some(&next) if next != cursor => cursor = next,
                _ => break,
            }
        }
        cursor
    }

    fn union(&mut self, a: Entity, b: Entity) {
        let (ra, rb) = (self.root(a), self.root(b));
        // Path halving on the way: the two walks just made are shortened, so
        // building the islands stays near-linear in the contacts.
        self.parent.insert(a, ra);
        self.parent.insert(b, rb);
        self.parent.entry(a).or_insert(a);
        self.parent.entry(b).or_insert(b);
        if ra != rb {
            // The lower index becomes the root, so the result does not
            // depend on contact order.
            let (keep, merge) = if ra.index() <= rb.index() {
                (ra, rb)
            } else {
                (rb, ra)
            };
            self.parent.insert(merge, keep);
            self.parent.entry(keep).or_insert(keep);
        }
    }

    pub(super) fn is_driven(&self, entity: Entity) -> bool {
        self.driven.contains(&self.root(entity))
    }
}
