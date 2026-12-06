//! Sleep and joints: a joint links its bodies' islands as a contact does
//! (2D's rule, decision d087), a driven joint keeps them awake, and a
//! sleeper wakes when a joint holding it changes, goes, or is added.

use fanalor_ecs::{Entity, World};
use fanalor_scene::{Joint3D, JointImpulses3D};

use super::Sleep;
use crate::joint::JointEnds;

/// The joint as a sleeper was left holding it: everything but the
/// impulses, which the step writes and nobody else changes.
pub(super) fn as_left(joint: &Joint3D) -> Joint3D {
    Joint3D {
        impulses: JointImpulses3D::default(),
        ..joint.clone()
    }
}

/// Every joint of `joints` holding `entity`, as it stands.
pub(super) fn holding(
    world: &World,
    joints: &[JointEnds],
    entity: Entity,
) -> Vec<(Entity, Joint3D)> {
    joints
        .iter()
        .filter(|end| end.a == entity || end.b == Some(entity))
        .filter_map(|end| {
            let joint = world.get::<Joint3D>(end.owner)?;
            Some((end.owner, as_left(joint)))
        })
        .collect()
}

impl Sleep {
    /// Wakes every sleeping body a joint now disagrees with: one it was
    /// left held by changed or gone, one added that names it, and both
    /// bodies of a joint a motor drives or a hand pulls — nothing else
    /// about a body a motor is put on changes for sleep to notice. Run
    /// before the collide. A world with no joint and no sleeper held by one
    /// pays nothing.
    pub fn wake_joined(&mut self, world: &World, joints: &[JointEnds]) {
        let mut woken = Vec::new();
        for &entity in &self.held {
            let Some(rest) = self.bodies.get(&entity).and_then(|b| b.asleep.as_ref()) else {
                continue;
            };
            let changed = rest.joints.iter().any(|(owner, left)| {
                world
                    .get::<Joint3D>(*owner)
                    .is_none_or(|now| as_left(now) != *left)
            });
            if changed {
                woken.push(entity);
            }
        }
        for end in joints {
            for body in std::iter::once(end.a).chain(end.b) {
                let new = self
                    .bodies
                    .get(&body)
                    .and_then(|b| b.asleep.as_ref())
                    .is_some_and(|rest| !rest.joints.iter().any(|(owner, _)| *owner == end.owner));
                if end.driven || new {
                    woken.push(body);
                }
            }
        }
        for entity in woken {
            self.wake(entity);
        }
    }
}
