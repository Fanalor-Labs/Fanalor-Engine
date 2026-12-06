//! Which bodies each joint joins, found in the world.

use fanalor_ecs::hash::{FastMap, FastSet};
use fanalor_ecs::{Entity, World};
use fanalor_scene::{Joint3D, SceneId};

use crate::colliders::Placed;
use crate::usable::Unusable;

/// The two bodies a joint joins, found in the world.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct JointEnds {
    /// The entity carrying the joint.
    pub owner: Entity,
    /// The first body the joint joins.
    pub a: Entity,
    /// `None` for the world.
    pub b: Option<Entity>,
    /// Whether the two still collide with each other.
    pub collide_connected: bool,
    /// Whether a motor drives it or a hand pulls it: its island never
    /// sleeps.
    pub driven: bool,
}

impl JointEnds {
    /// The two bodies, when both are bodies: what links their islands.
    pub fn pair(&self) -> Option<(Entity, Entity)> {
        self.b.map(|b| (self.a, b))
    }
}

/// Every joint in `world` whose bodies are there. A joint naming a body the
/// world does not hold, or the same body twice, joins nothing — rather than
/// holding to the world, which nobody asked for — and is handed to
/// `refused` with why. A world with no joint pays one empty query.
pub fn joint_ends(world: &World, mut refused: impl FnMut(Entity, Unusable)) -> Vec<JointEnds> {
    let mut joints = world.query::<Joint3D>().peekable();
    if joints.peek().is_none() {
        return Vec::new();
    }
    let ids: FastMap<SceneId, Entity> = world.query::<SceneId>().map(|(e, id)| (*id, e)).collect();
    joints
        .filter_map(|(owner, joint)| {
            let found = |id: Option<SceneId>| match id {
                None => Some(None),
                Some(id) => ids.get(&id).map(|&entity| Some(entity)),
            };
            let (Some(a), Some(b)) = (found(joint.a), found(joint.b)) else {
                refused(owner, Unusable::MissingBody);
                return None;
            };
            let a = a.unwrap_or(owner);
            if b == Some(a) {
                refused(owner, Unusable::SameBody);
                return None;
            }
            Some(JointEnds {
                owner,
                a,
                b,
                collide_connected: joint.collide_connected,
                driven: joint.kind.is_driven(),
            })
        })
        .collect()
}

/// Drops from `pairs` (indices into `placed`) every solid pair between two
/// bodies a joint joins and does not let collide — Box2D's default, so a
/// hinge's halves can overlap where they meet. Left out before the narrow
/// phase, as 2D's are; a sensor still reports what it overlaps. Nothing
/// is looked at when no joint keeps a pair apart.
pub fn leave_out_joined(pairs: &mut Vec<(usize, usize)>, placed: &[Placed], joints: &[JointEnds]) {
    let apart: FastSet<(Entity, Entity)> = joints
        .iter()
        .filter(|joint| !joint.collide_connected)
        .filter_map(|joint| joint.pair())
        .map(|(a, b)| ordered(a, b))
        .collect();
    if apart.is_empty() {
        return;
    }
    pairs.retain(|&(i, j)| {
        let (a, b) = (&placed[i], &placed[j]);
        a.sensor || b.sensor || !apart.contains(&ordered(a.owner, b.owner))
    });
}

/// The pair, lower entity first.
fn ordered(a: Entity, b: Entity) -> (Entity, Entity) {
    if a.index() <= b.index() {
        (a, b)
    } else {
        (b, a)
    }
}
