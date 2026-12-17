//! A ragdoll switched on: one body entity per bone, at the root of the
//! hierarchy, placed where its joint is drawn and moving as it moved, held
//! to its parent bone's by a `Joint3D`.

use std::collections::HashMap;

use fanalor_ecs::{Entity, World};
use fanalor_render::glam::{Quat, Vec3};

use super::{Ragdoll3D, RagdollBone3D, RagdollPart3D, RagdollProblem3D};
use crate::body3d::RigidBody3D;
use crate::collider3d::Collider3D;
use crate::hierarchy::{depth, drawn_matrix_3d, parent_of, MAX_DEPTH};
use crate::ik3d::turn::path_root;
use crate::ik3d::Ik3D;
use crate::joint3d::Joint3D;
use crate::keyframes::target::resolve;
use crate::name::Name;
use crate::scene_id::SceneId;
use crate::transform3d::Transform3D;

/// Where the joints were drawn a moment before now, for the parts'
/// starting velocities: the joints in the ragdoll's order, their drawn
/// world poses then, and the seconds since.
pub(crate) struct Earlier<'a> {
    pub(crate) joints: &'a [Entity],
    pub(crate) poses: &'a [Transform3D],
    pub(crate) seconds: f32,
}

/// The joint each of `ragdoll`'s bones names on `owner`, in the bones'
/// order — or why one cannot be found.
pub fn joints(
    world: &World,
    owner: Entity,
    ragdoll: &Ragdoll3D,
) -> Result<Vec<Entity>, RagdollProblem3D> {
    if ragdoll.bones.is_empty() {
        return Err(RagdollProblem3D::NoBones);
    }
    let root = path_root(world, owner, ragdoll.root).ok_or(RagdollProblem3D::NoRoot)?;
    let mut joints = Vec::with_capacity(ragdoll.bones.len());
    for (bone, spec) in ragdoll.bones.iter().enumerate() {
        let joint = resolve(world, root, &spec.joint)
            .filter(|&joint| world.get::<Transform3D>(joint).is_some())
            .ok_or(RagdollProblem3D::NoJoint { bone })?;
        if joints.contains(&joint) {
            return Err(RagdollProblem3D::SameJoint { bone });
        }
        joints.push(joint);
    }
    Ok(joints)
}

/// Where `joint` is drawn this frame, in the world.
pub(crate) fn drawn_pose(world: &World, joint: Entity) -> Transform3D {
    Transform3D::from_matrix(drawn_matrix_3d(world, joint))
}

/// Spawns `owner`'s ragdoll at rest: a part per bone where its joint is
/// drawn, not moving. Answers the parts, parents before children, or why
/// none was spawned. It does not look at `active`; the frame's turn
/// ([`Ragdolls3D`](super::Ragdolls3D)) spawns a ragdoll moving as its
/// joints were.
pub fn spawn(world: &mut World, owner: Entity) -> Result<Vec<Entity>, RagdollProblem3D> {
    spawn_moving(world, owner, None, None)
}

/// [`spawn`], each part moving as its joint moved since `earlier` — at
/// rest without it, when `earlier` names other joints, or when a joint
/// moved faster than the ragdoll's `max_start_speed` (a teleport). Each
/// joint's own local transform, put back on release, is kept as it was
/// before `ik` last turned it.
pub(crate) fn spawn_moving(
    world: &mut World,
    owner: Entity,
    earlier: Option<Earlier<'_>>,
    ik: Option<&Ik3D>,
) -> Result<Vec<Entity>, RagdollProblem3D> {
    let Some(ragdoll) = world.get::<Ragdoll3D>(owner).cloned() else {
        return Ok(Vec::new());
    };
    let joints = joints(world, owner, &ragdoll)?;
    let earlier = earlier.filter(|e| {
        e.joints == joints.as_slice()
            && e.poses.len() == joints.len()
            && e.seconds > 0.0
            && e.seconds.is_finite()
    });
    let earlier = earlier.filter(|e| !teleported(world, &ragdoll, &joints, e));
    let laid = lay(world, &ragdoll, &joints);
    let mut ids: Vec<SceneId> = Vec::with_capacity(laid.len());
    let mut spawned = Vec::with_capacity(laid.len());
    for each in laid {
        let spec = &ragdoll.bones[each.bone];
        let joint = each.joint;
        let at = each.at;
        let mut body = RigidBody3D::new_dynamic(spec.mass);
        if let Some(earlier) = &earlier {
            let then = placed(&earlier.poses[each.bone], spec);
            body.velocity = (at.translation - then.translation) / earlier.seconds;
            body.angular_velocity = turn_rate(then.rotation, at.rotation, earlier.seconds);
        }
        let id = SceneId::new();
        let part = world.spawn();
        world.insert(part, id);
        let name = world
            .get::<Name>(joint)
            .map_or_else(|| "joint".to_owned(), |n| n.as_str().to_owned());
        world.insert(part, Name::new(format!("{name} (ragdoll)")));
        world.insert(part, at);
        world.insert(part, body);
        world.insert(part, Collider3D::new(spec.shape.clone()));
        world.insert(part, ragdoll.layers);
        let mut local = world
            .get::<Transform3D>(joint)
            .copied()
            .expect("joints() found a Transform3D on it");
        if let Some(before) = ik.and_then(|ik| ik.unturned(joint, local.rotation)) {
            local.rotation = before;
        }
        world.insert(
            part,
            RagdollPart3D {
                owner,
                joint,
                offset: spec.offset,
                rotation: spec.rotation,
                local,
            },
        );
        if let (Some(parent), Some(mut link)) = (each.parent, each.link) {
            link.b = Some(ids[parent]);
            world.insert(part, link);
        }
        ids.push(id);
        spawned.push(part);
    }
    Ok(spawned)
}

/// Where one bone's part goes and how it is held: what [`spawn`] makes,
/// and what the editor draws of a ragdoll before it falls.
///
/// Read, not built: non-exhaustive, so a 0.6.x patch may add a field. A
/// literal of it outside this crate does not compile (docs/CONVENTIONS.md,
/// stage 173b):
///
/// ```compile_fail
/// use fanalor_ecs::World;
/// use fanalor_scene::ragdoll3d::Laid3D;
/// use fanalor_scene::Transform3D;
///
/// let mut world = World::new();
/// let joint = world.spawn();
/// let _ = Laid3D { bone: 0, joint, at: Transform3D::default(), parent: None, link: None };
/// ```
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct Laid3D {
    /// The bone, by its place in the ragdoll's `bones`.
    pub bone: usize,
    /// The joint it drives.
    pub joint: Entity,
    /// Where its part is, in the world: the joint's drawn pose, placed by
    /// the bone's offset and turn.
    pub at: Transform3D,
    /// The bone it is held to, by its place in the laid list — always
    /// earlier: parents come first. `None` for the root bone.
    pub parent: Option<usize>,
    /// The `Joint3D` holding it to its parent's part, naming no body yet:
    /// the spawn names the parent's fresh id. `None` for the root bone.
    pub link: Option<Joint3D>,
}

/// Where `owner`'s ragdoll's parts would go for its joints drawn now, and
/// how each is held, parents first — or why it cannot fall. Empty with no
/// [`Ragdoll3D`].
pub fn layout(world: &World, owner: Entity) -> Result<Vec<Laid3D>, RagdollProblem3D> {
    let Some(ragdoll) = world.get::<Ragdoll3D>(owner) else {
        return Ok(Vec::new());
    };
    let joints = joints(world, owner, ragdoll)?;
    Ok(lay(world, ragdoll, &joints))
}

/// Each bone laid where its joint is drawn, parents first — ties in the
/// bones' order.
fn lay(world: &World, ragdoll: &Ragdoll3D, joints: &[Entity]) -> Vec<Laid3D> {
    let mut order: Vec<usize> = (0..joints.len()).collect();
    order.sort_by_key(|&bone| depth(world, joints[bone]));
    let bone_of: HashMap<Entity, usize> = joints.iter().enumerate().map(|(i, &j)| (j, i)).collect();
    // Each bone's place in the laid list and its part's pose, once laid.
    let mut laid_at: Vec<Option<(usize, Transform3D)>> = vec![None; joints.len()];
    let mut laid = Vec::with_capacity(joints.len());
    for bone in order {
        let spec = &ragdoll.bones[bone];
        let joint = joints[bone];
        let now = drawn_pose(world, joint);
        let at = placed(&now, spec);
        let (parent, link) = match parent_bone(world, joint, &bone_of) {
            Some(parent) => {
                let (place, parent_at) = laid_at[parent].expect("parents are laid first");
                let into_parent = ragdoll.bones[parent].rotation.inverse();
                let origin = now.translation;
                let link = Joint3D {
                    b: None,
                    anchor_a: Joint3D::anchor_on(&at, origin),
                    anchor_b: Joint3D::anchor_on(&parent_at, origin),
                    reference: (into_parent * spec.rest * spec.rotation).normalize(),
                    collide_connected: false,
                    kind: spec.link.kind(into_parent),
                    ..Joint3D::default()
                };
                (Some(place), Some(link))
            }
            None => (None, None),
        };
        laid_at[bone] = Some((laid.len(), at));
        laid.push(Laid3D {
            bone,
            joint,
            at,
            parent,
            link,
        });
    }
    laid
}

/// Where a bone's part is for its joint drawn at `pose`.
fn placed(pose: &Transform3D, spec: &RagdollBone3D) -> Transform3D {
    Transform3D {
        translation: pose.matrix().transform_point3(spec.offset),
        rotation: (pose.rotation * spec.rotation).normalize(),
        scale: pose.scale,
    }
}

/// Whether a part would start faster than `ragdoll.max_start_speed`: its
/// joint moved by a teleport, not a run.
fn teleported(
    world: &World,
    ragdoll: &Ragdoll3D,
    joints: &[Entity],
    earlier: &Earlier<'_>,
) -> bool {
    joints.iter().enumerate().any(|(bone, &joint)| {
        let spec = &ragdoll.bones[bone];
        let now = placed(&drawn_pose(world, joint), spec).translation;
        let then = placed(&earlier.poses[bone], spec).translation;
        let speed = now.distance(then) / earlier.seconds;
        speed.is_nan() || speed > ragdoll.max_start_speed
    })
}

/// The bone whose joint is the nearest above `joint`, by its place in the
/// bones; `None` for the root bone.
fn parent_bone(world: &World, joint: Entity, bone_of: &HashMap<Entity, usize>) -> Option<usize> {
    let mut at = joint;
    for _ in 0..MAX_DEPTH {
        at = parent_of(world, at)?;
        if let Some(&bone) = bone_of.get(&at) {
            return Some(bone);
        }
    }
    None
}

/// The angular velocity that turns `from` into `to` in `seconds`: the
/// shorter way round.
fn turn_rate(from: Quat, to: Quat, seconds: f32) -> Vec3 {
    let mut turn = (to * from.inverse()).normalize();
    if turn.w < 0.0 {
        turn = -turn;
    }
    let (axis, angle) = turn.to_axis_angle();
    let rate = axis * (angle / seconds);
    if rate.is_finite() {
        rate
    } else {
        Vec3::ZERO
    }
}
