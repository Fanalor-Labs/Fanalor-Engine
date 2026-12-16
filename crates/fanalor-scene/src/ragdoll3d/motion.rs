//! The ragdolls of a running world, once a frame after the game's tick:
//! parts released where a ragdoll turned off or went, spawned where one
//! turned on — moving as its joints were drawn moving over the last two
//! frames — and a problem said once while it lasts.

use std::collections::{HashMap, HashSet};

use fanalor_ecs::{Entity, World};

use super::release::release;
use super::spawn::{drawn_pose, joints, spawn_moving, Earlier};
use super::{Ragdoll3D, RagdollPart3D, RagdollProblem3D};
use crate::ik3d::turn::path_root;
use crate::ik3d::Ik3D;
use crate::name::Name;
use crate::transform3d::Transform3D;

/// Where an animated ragdoll's joints were drawn at the last frame's turn.
#[derive(Debug)]
struct Seen {
    /// The ragdoll's root and its bones' paths when the joints were found:
    /// found again when either changes.
    root: Entity,
    paths: Vec<String>,
    joints: Vec<Entity>,
    poses: Vec<Transform3D>,
    /// The frame's delta when they were seen: how long the clips and the
    /// steps ran after it, before the next frame's look.
    seconds: f32,
}

/// The ragdolls of one running world: where each animated one's joints
/// were last frame, and the problems already said.
///
/// Kept by whatever runs the frame (`fanalor-core`'s loop), one per world,
/// as [`Ik3D`](crate::ik3d::Ik3D) is.
#[derive(Debug, Default)]
pub struct Ragdolls3D {
    seen: HashMap<Entity, Seen>,
    said: HashSet<(Entity, RagdollProblem3D)>,
}

impl Ragdolls3D {
    /// Nothing seen, nothing said.
    pub fn new() -> Self {
        Self::default()
    }

    /// The frame's turn, after the game's tick and before the clips and the
    /// steps; `delta` is the frame's, `ik` what last turned the joints.
    ///
    /// Every part whose owner is despawned, lost its [`Ragdoll3D`] or is
    /// not `active` goes ([`release`]) — and every part of a ragdoll one of
    /// whose joints was despawned (a game cutting off a limb, a reload
    /// dropping a node): a chain with a link gone is no body, and the
    /// ragdoll spawns whole again from the joints its paths still find,
    /// saying once why it cannot while one is missing. Every active ragdoll
    /// with no parts spawns them where its joints are drawn, each moving as
    /// its joint moved between the last frame's turn and this one's — at
    /// rest when the ragdoll was not seen animated last frame, or moved
    /// faster than its `max_start_speed`. Every other one has its joints'
    /// drawn poses kept for that. An active one that cannot spawn says why
    /// once, until it can; an inactive one is not asked to fall, and says
    /// nothing.
    pub fn update(&mut self, world: &mut World, delta: f32, ik: &Ik3D) {
        let has_parts = world.component_count::<RagdollPart3D>() > 0;
        if has_parts {
            let broken: HashSet<Entity> = world
                .query::<RagdollPart3D>()
                .filter(|(_, part)| !world.is_alive(part.joint))
                .map(|(_, part)| part.owner)
                .collect();
            release(world, |world, owner| {
                broken.contains(&owner)
                    || !world
                        .get::<Ragdoll3D>(owner)
                        .is_some_and(|ragdoll| ragdoll.active)
            });
        }
        let ragdolls: Vec<(Entity, bool)> = world
            .query::<Ragdoll3D>()
            .map(|(owner, ragdoll)| (owner, ragdoll.active))
            .collect();
        self.seen
            .retain(|owner, _| world.get::<Ragdoll3D>(*owner).is_some());
        if ragdolls.is_empty() {
            self.said.clear();
            return;
        }
        let falling = if has_parts {
            super::held::active_owners(world)
        } else {
            HashSet::new()
        };
        let mut problems = Vec::new();
        for (owner, active) in ragdolls {
            if active && falling.contains(&owner) {
                self.seen.remove(&owner);
            } else if active {
                let seen = self.seen.remove(&owner);
                let earlier = seen.as_ref().map(|seen| Earlier {
                    joints: &seen.joints,
                    poses: &seen.poses,
                    seconds: seen.seconds,
                });
                if let Err(problem) = spawn_moving(world, owner, earlier, Some(ik)) {
                    problems.push((owner, problem));
                }
            } else {
                // Not asked to fall: a problem is the inspector's to show.
                let _ = self.see(world, owner, delta);
            }
        }
        self.say(world, problems);
    }

    /// Keeps where `owner`'s joints are drawn now, finding them again only
    /// when its root or its bones' paths changed or one was despawned.
    fn see(&mut self, world: &World, owner: Entity, delta: f32) -> Result<(), RagdollProblem3D> {
        let ragdoll = world.get::<Ragdoll3D>(owner).expect("listed above");
        let root = path_root(world, owner, ragdoll.root);
        let current = self.seen.get(&owner).is_some_and(|seen| {
            Some(seen.root) == root
                && seen.paths.len() == ragdoll.bones.len()
                && seen
                    .paths
                    .iter()
                    .zip(&ragdoll.bones)
                    .all(|(path, bone)| *path == bone.joint)
                && seen.joints.iter().all(|&joint| world.is_alive(joint))
        });
        if !current {
            self.seen.remove(&owner);
            let found = joints(world, owner, ragdoll)?;
            self.seen.insert(
                owner,
                Seen {
                    root: root.expect("joints() found the root"),
                    paths: ragdoll.bones.iter().map(|b| b.joint.clone()).collect(),
                    joints: found,
                    poses: Vec::new(),
                    seconds: 0.0,
                },
            );
        }
        let seen = self.seen.get_mut(&owner).expect("kept above");
        seen.poses.clear();
        seen.poses
            .extend(seen.joints.iter().map(|&joint| drawn_pose(world, joint)));
        seen.seconds = delta;
        Ok(())
    }

    /// The problems logged and lasting, for the tests to count.
    #[cfg(test)]
    pub(super) fn said(&self) -> Vec<(Entity, RagdollProblem3D)> {
        self.said.iter().copied().collect()
    }

    /// Logs each problem the first frame it is found, and forgets those
    /// that have gone.
    fn say(&mut self, world: &World, problems: Vec<(Entity, RagdollProblem3D)>) {
        self.said.retain(|said| problems.contains(said));
        for (owner, problem) in problems {
            if self.said.insert((owner, problem)) {
                let name = world.get::<Name>(owner).map_or_else(
                    || format!("entity {}", owner.index()),
                    |n| n.as_str().to_owned(),
                );
                log::warn!(
                    "the Ragdoll3D on {name} does not fall: {}",
                    problem.describe()
                );
            }
        }
    }
}
