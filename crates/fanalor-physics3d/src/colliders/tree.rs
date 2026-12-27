//! Boxes found by what they meet: parry's bounding volume tree, holding
//! each box a little larger than it is.
//!
//! The slack is what a mover costs: a leaf is taken out and put back only
//! once its box leaves the larger one, not every tick (Box2D's fat boxes,
//! Jolt's, Rapier's change detection margin). It makes the tree's answer a
//! superset, never short of one, and the caller tests the exact box.

use fanalor_ecs::hash::FastSet;
use parry3d::bounding_volume::{Aabb, BoundingVolume};
use parry3d::partitioning::{Bvh, BvhWorkspace};

/// How far past its box a leaf reaches on every side, in metres: some
/// three ticks of a run, and little beside what a query looks at anyway.
const SLACK: f32 = 0.25;

/// The furthest from the origin a box in the tree may reach, in metres;
/// one past it, or not finite, is answered to every query instead. The
/// tree weighs its branches by volume, and past this a volume has no
/// room left in an `f32`.
const FARTHEST: f32 = 1.0e6;

/// The fewest boxes a refit is worth its while for.
const MANY: usize = 32;

/// How many leaves a refit goes through in the time one box takes to be
/// taken out and put back, on the cautious side.
const LEAVES_PER_BOX: usize = 8;

/// Boxes by a dense id, an entity's index.
#[derive(Default)]
pub(super) struct BoxTree {
    tree: Bvh,
    /// The ids too large for the tree: found by every query.
    everywhere: FastSet<u32>,
    /// What a refit works in, and which part of the tree it improves next.
    workspace: BvhWorkspace,
}

impl BoxTree {
    /// Puts `id` at `at`, wherever it was, or takes it out for `None`.
    pub(super) fn set(&mut self, id: u32, at: Option<Aabb>) {
        if let Some(leaf) = self.leaf_to_be(id, at) {
            self.put(id, leaf);
        }
    }

    /// [`set`](Self::set) of each of `boxes`, no id twice.
    ///
    /// When much of the tree moved, the leaves that still touch where they
    /// were are moved in place and the branches fitted to them in one
    /// pass, a part of the tree made better each time: Rapier's update of
    /// its broad phase, a tenth of taking each out and putting it back.
    /// One that jumped is put back all the same: its branch was chosen for
    /// where it was, and would reach across the level.
    pub(super) fn set_all(&mut self, mut boxes: Vec<(u32, Option<Aabb>)>) {
        boxes.retain_mut(|(id, at)| match self.leaf_to_be(*id, *at) {
            Some(leaf) => {
                *at = leaf;
                true
            }
            None => false,
        });
        let leaves = self.tree.leaf_count() as usize;
        if boxes.len() >= MANY && boxes.len() * LEAVES_PER_BOX >= leaves {
            let before = boxes.len();
            boxes.retain(|(id, leaf)| !self.move_in_place(*id, *leaf));
            if boxes.len() < before {
                self.tree.refit(&mut self.workspace);
                self.tree.optimize_incremental(&mut self.workspace);
            }
        }
        for (id, leaf) in boxes {
            self.put(id, leaf);
        }
    }

    /// Moves the leaf of `id` to `leaf` if the two touch, the branches
    /// above it left as they were, and answers whether it did.
    fn move_in_place(&mut self, id: u32, leaf: Option<Aabb>) -> bool {
        let (Some(leaf), Some(held)) = (leaf, self.tree.leaf_node(id)) else {
            return false;
        };
        let near = held.aabb().intersects(&leaf);
        if near {
            self.tree.insert_or_update_partially(leaf, id, 0.0);
        }
        near
    }

    /// The leaf `id` is to have once its box is `at`, `None` in it for no
    /// leaf, or `None` when what it has will do. Settles whether it is
    /// found everywhere.
    fn leaf_to_be(&mut self, id: u32, at: Option<Aabb>) -> Option<Option<Aabb>> {
        let fits = |at: &Aabb| {
            let reach = at.mins.abs().max(at.maxs.abs());
            // `all` over the comparison, so a NaN does not fit.
            reach.cmple(parry3d::math::Vector::splat(FARTHEST)).all()
        };
        let leaf = at.filter(fits);
        if at.is_some() && leaf.is_none() {
            self.everywhere.insert(id);
        } else {
            self.everywhere.remove(&id);
        }
        match (leaf, self.tree.leaf_node(id)) {
            (Some(at), Some(held)) => {
                let loose = held.maxs() - held.mins() - (at.maxs - at.mins);
                // Still in it, and not a box since shrunk to a corner.
                let will_do = held.contains_aabb(&at) && loose.max_element() <= 4.0 * SLACK;
                (!will_do).then(|| Some(at.loosened(SLACK)))
            }
            (Some(at), None) => Some(Some(at.loosened(SLACK))),
            (None, Some(_)) => Some(None),
            (None, None) => None,
        }
    }

    /// Makes `leaf` the leaf of `id`, in the place of any it had.
    fn put(&mut self, id: u32, leaf: Option<Aabb>) {
        if self.tree.leaf_node(id).is_some() {
            self.tree.remove(id);
        }
        if let Some(leaf) = leaf {
            self.tree.insert(leaf, id);
        }
    }

    /// Every id whose box meets `within`, each once, in no order, and some
    /// whose box only nearly does.
    pub(super) fn meeting<'a>(&'a self, within: &'a Aabb) -> impl Iterator<Item = u32> + 'a {
        self.tree
            .intersect_aabb(within)
            .chain(self.everywhere.iter().copied())
    }
}

#[cfg(test)]
mod tests {
    use fanalor_render::glam::Vec3;

    use super::*;

    fn cube(at: Vec3, half: f32) -> Aabb {
        Aabb::new(at - Vec3::splat(half), at + Vec3::splat(half))
    }

    fn found(tree: &BoxTree, at: Vec3) -> Vec<u32> {
        let mut found: Vec<u32> = tree.meeting(&cube(at, 0.1)).collect();
        found.sort_unstable();
        found
    }

    #[test]
    fn a_box_is_found_where_it_is_now_and_nowhere_once_taken_out() {
        let mut tree = BoxTree::default();
        for id in 0..40 {
            tree.set(id, Some(cube(Vec3::X * (id as f32 * 10.0), 1.0)));
        }
        assert_eq!(found(&tree, Vec3::X * 70.0), [7]);
        tree.set(7, Some(cube(Vec3::Y * 50.0, 1.0)));
        assert_eq!(found(&tree, Vec3::X * 70.0), [0u32; 0]);
        assert_eq!(found(&tree, Vec3::Y * 50.0), [7]);
        tree.set(7, None);
        assert_eq!(found(&tree, Vec3::Y * 50.0), [0u32; 0]);
        tree.set(7, None);
        assert_eq!(found(&tree, Vec3::X * 80.0), [8], "the rest stay");
    }

    /// The same boxes set all at once, enough of them that the tree is
    /// refitted, and one by one.
    #[test]
    fn boxes_set_at_once_are_found_as_ones_set_one_by_one() {
        // Some jump, most creep, each its own way.
        let at = |id: u32, turn: u32| {
            let far = if id.is_multiple_of(5) { 9.0 } else { 0.4 };
            let way = Vec3::new((id % 3) as f32 - 1.0, 1.0, (id % 7) as f32 - 3.0);
            Vec3::new((id * 7 % 31) as f32, 0.0, id as f32) + way * far * turn as f32
        };
        let (mut at_once, mut in_turn) = (BoxTree::default(), BoxTree::default());
        // Every one, a third, too few to refit for, then again and again.
        for (turn, every) in [1, 3, 50, 1, 1, 2, 1].into_iter().enumerate() {
            let turn = turn as u32;
            let boxes: Vec<(u32, Option<Aabb>)> = (0..600)
                .filter(|id| id % every == 0)
                .map(|id| {
                    let size = if id % 97 == 5 { 1.0e9 } else { 0.5 };
                    let there = (id + turn) % 11 > 0;
                    (id, there.then(|| cube(at(id, turn), size)))
                })
                .collect();
            for (id, at) in &boxes {
                in_turn.set(*id, *at);
            }
            at_once.set_all(boxes);
            at_once.tree.assert_well_formed_topology_only();
            assert_eq!(at_once.tree.leaf_count(), in_turn.tree.leaf_count());
            for id in 0..600 {
                for turn in 0..7 {
                    let at = at(id, turn);
                    assert_eq!(found(&at_once, at), found(&in_turn, at), "{id} {turn}");
                }
            }
        }
        // And down to none.
        at_once.set_all((0..600).map(|id| (id, None)).collect());
        assert_eq!(found(&at_once, at(5, 3)), [0u32; 0]);
    }

    #[test]
    fn a_box_that_shrank_is_not_found_where_it_no_longer_reaches() {
        let mut tree = BoxTree::default();
        tree.set(0, Some(cube(Vec3::ZERO, 100.0)));
        tree.set(1, Some(cube(Vec3::X * 90.0, 1.0)));
        tree.set(0, Some(cube(Vec3::ZERO, 1.0)));
        assert_eq!(found(&tree, Vec3::X * 90.0), [1]);
    }

    #[test]
    fn a_box_with_no_end_is_found_everywhere_until_it_has_one() {
        let mut tree = BoxTree::default();
        tree.set(0, Some(cube(Vec3::ZERO, 1.0)));
        for endless in [f32::INFINITY, f32::NAN, 1.0e30] {
            tree.set(1, Some(cube(Vec3::ZERO, endless)));
            assert_eq!(found(&tree, Vec3::X * 500.0), [1], "{endless}");
            assert_eq!(found(&tree, Vec3::ZERO), [0, 1], "once each");
        }
        tree.set(1, Some(cube(Vec3::Y * 9.0, 1.0)));
        assert_eq!(found(&tree, Vec3::X * 500.0), [0u32; 0]);
        assert_eq!(found(&tree, Vec3::Y * 9.0), [1]);
    }
}
