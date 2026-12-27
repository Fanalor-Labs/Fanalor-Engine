//! Boxes found by what they meet: parry's bounding volume tree, holding
//! each box a little larger than it is.
//!
//! The slack is what a mover costs: a leaf is taken out and put back only
//! once its box leaves the larger one, not every tick (Box2D's fat boxes,
//! Jolt's, Rapier's change detection margin). It makes the tree's answer a
//! superset, never short of one, and the caller tests the exact box.

use parry3d::bounding_volume::{Aabb, BoundingVolume};
use parry3d::partitioning::Bvh;

/// How far past its box a leaf reaches on every side, in metres: some
/// three ticks of a run, and little beside what a query looks at anyway.
const SLACK: f32 = 0.25;

/// The furthest from the origin a box in the tree may reach, in metres;
/// one past it, or not finite, is answered to every query instead. The
/// tree weighs its branches by volume, and past this a volume has no
/// room left in an `f32`.
const FARTHEST: f32 = 1.0e6;

/// Boxes by a dense id, an entity's index.
#[derive(Default)]
pub(super) struct BoxTree {
    tree: Bvh,
    /// The ids too large for the tree: found by every query.
    everywhere: Vec<u32>,
}

impl BoxTree {
    /// Puts `id` at `at`, wherever it was, or takes it out for `None`.
    pub(super) fn set(&mut self, id: u32, at: Option<Aabb>) {
        let fits = |at: &Aabb| {
            let reach = at.mins.abs().max(at.maxs.abs());
            // `all` over the comparison, so a NaN does not fit.
            reach.cmple(parry3d::math::Vector::splat(FARTHEST)).all()
        };
        let leaf = at.filter(fits);
        match (leaf, self.tree.leaf_node(id)) {
            (Some(at), Some(held)) => {
                let loose = held.maxs() - held.mins() - (at.maxs - at.mins);
                // Still in it, and not a box since shrunk to a corner.
                if held.contains_aabb(&at) && loose.max_element() <= 4.0 * SLACK {
                    return;
                }
                self.tree.remove(id);
            }
            (None, Some(_)) => self.tree.remove(id),
            _ => {}
        }
        self.everywhere.retain(|other| *other != id);
        if let Some(at) = leaf {
            self.tree.insert(at.loosened(SLACK), id);
        } else if at.is_some() {
            self.everywhere.push(id);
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
