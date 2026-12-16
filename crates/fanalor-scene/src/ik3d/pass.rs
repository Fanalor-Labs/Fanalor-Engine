//! A frame's 3D IK: every enabled limb and look-at solved, parents before
//! children, what it wrote put back before the next frame's clips, and a
//! problem logged once while it lasts.

use std::collections::HashSet;

use fanalor_ecs::{Entity, World};
use fanalor_render::glam::Quat;

use super::look_at::{self, LookAt3D};
use super::two_bone::{self, limb, Limb, TwoBoneIk3D};
use super::IkProblem3D;
use crate::hierarchy::depth;
use crate::name::Name;
use crate::ragdoll3d::held::driven_joints;
use crate::transform3d::Transform3D;

/// One solve of the frame.
enum Solve {
    Limb(Limb, TwoBoneIk3D),
    Look(Entity, Entity, LookAt3D),
}

/// A joint's rotation before the frame's IK turned it, and after.
#[derive(Debug, Clone, Copy)]
struct Written {
    joint: Entity,
    before: Quat,
    after: Quat,
}

/// The 3D IK of a running world: what the last solve wrote, so it can be
/// put back, and the problems already said.
///
/// Kept by whatever runs the frame (`fanalor-core`'s loop), one per world.
#[derive(Debug, Default)]
pub struct Ik3D {
    written: Vec<Written>,
    said: HashSet<(Entity, IkProblem3D)>,
}

impl Ik3D {
    /// Nothing written, nothing said.
    pub fn new() -> Self {
        Self::default()
    }

    /// Puts back every rotation the last [`apply`](Self::apply) wrote that
    /// is still as it wrote it: before the clips pose the joints again, so
    /// a joint no clip keys starts this frame's solve where it started the
    /// last, not from the last one's result. A rotation something else has
    /// set since — a clip, a game, an editor — is left as that set it, and
    /// a joint despawned since is passed over.
    pub fn put_back(&mut self, world: &mut World) {
        for written in self.written.drain(..) {
            if let Some(transform) = world.get_mut::<Transform3D>(written.joint) {
                if transform.rotation == written.after {
                    transform.rotation = written.before;
                }
            }
        }
    }

    /// `joint`'s rotation before the last [`apply`](Self::apply) turned it,
    /// if it did and the rotation is still as it wrote it (`now`): what
    /// [`put_back`](Self::put_back) would give it back. A ragdoll keeps it
    /// as the joint's own, so switching off does not put back a bend.
    pub fn unturned(&self, joint: Entity, now: Quat) -> Option<Quat> {
        self.written
            .iter()
            .find(|written| written.joint == joint && written.after == now)
            .map(|written| written.before)
    }

    /// Solves every enabled [`TwoBoneIk3D`] and [`LookAt3D`] in `world`,
    /// shallowest first so a joint is turned after the joints above it, and
    /// remembers what it wrote. One that cannot solve is left as it is,
    /// its reason logged once until it can.
    pub fn apply(&mut self, world: &mut World) {
        self.put_back(world);
        let solves = self.gather(world);
        let mut turned = Vec::new();
        for (_, solve) in &solves {
            match solve {
                Solve::Limb(limb, ik) => two_bone::solve(world, limb, ik, &mut turned),
                Solve::Look(joint, target, look) => {
                    look_at::solve(world, *joint, *target, look, &mut turned);
                }
            }
        }
        let mut seen = HashSet::new();
        for (joint, before) in turned {
            if !seen.insert(joint) {
                continue;
            }
            if let Some(transform) = world.get::<Transform3D>(joint) {
                self.written.push(Written {
                    joint,
                    before,
                    after: transform.rotation,
                });
            }
        }
    }

    /// Every enabled solve, in the order they run, and each problem said
    /// the first frame it is found.
    fn gather(&mut self, world: &World) -> Vec<((usize, u32), Solve)> {
        let mut solves = Vec::new();
        let mut problems = Vec::new();
        // A joint an active ragdoll drives is the body's, not IK's (stage
        // 177a): a limb or a look that would turn one is left out.
        let held = driven_joints(world);
        for (tip, ik) in world.query::<TwoBoneIk3D>().filter(|(_, ik)| ik.enabled) {
            match limb(world, tip) {
                Some(Ok(limb))
                    if [limb.base, limb.mid, limb.tip]
                        .iter()
                        .any(|joint| held.contains(joint)) => {}
                Some(Ok(limb)) => solves.push((
                    (depth(world, limb.base), limb.base.index()),
                    Solve::Limb(limb, ik.clone()),
                )),
                Some(Err(problem)) => problems.push((tip, problem)),
                None => {}
            }
        }
        for (joint, look) in world.query::<LookAt3D>().filter(|(_, look)| look.enabled) {
            match look_at::aim(world, joint) {
                Some(Ok(_)) if held.contains(&joint) => {}
                Some(Ok(target)) => solves.push((
                    (depth(world, joint), joint.index()),
                    Solve::Look(joint, target, look.clone()),
                )),
                Some(Err(problem)) => problems.push((joint, problem)),
                None => {}
            }
        }
        solves.sort_by_key(|(order, _)| *order);
        self.said.retain(|said| problems.contains(said));
        for (entity, problem) in problems {
            if self.said.insert((entity, problem)) {
                let name = world.get::<Name>(entity).map_or_else(
                    || format!("entity {}", entity.index()),
                    |n| n.as_str().to_owned(),
                );
                log::warn!("IK on {name} is not solved: {}", problem.describe());
            }
        }
        solves
    }
}
