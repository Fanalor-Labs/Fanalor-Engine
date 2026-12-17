//! Create ragdoll (stage 177b): the bones a skin's joints fall as, sized
//! from where the joints stand as the model was authored — Unity's Ragdoll
//! Wizard's shapes, found from the skeleton rather than from 13 named
//! humanoid bones.
//!
//! - **The pelvis** — where the legs leave the spine — and **the chest** —
//!   the joint the neck and the arms hang from — get a box, bounding the
//!   joint and its child bones' joints, each grown by that child's own
//!   radius: the hips are 7 cm from the spine on the courtyard's
//!   character, too short for a capsule. Which joints they are is found
//!   from the skeleton's branches and heights ([`roles`]); a root above
//!   the pelvis, and anything not under it, gets no bone.
//! - **The head** gets a sphere: spanning its joint to the end bone above
//!   it (Mixamo's `HeadTop_End`), or a quarter of its neck across, sitting
//!   on it.
//! - **Every other joint with a child** gets a capsule from the joint to
//!   its first child — a joint, else any node (a hand under a forearm) —
//!   a quarter of the length across, 2–15 cm ([`size`]).
//! - **The other leaves** (hands, feet, end bones, eyes) get none.
//! - **A mirrored joint** (a negative scale) is refused: a part has no
//!   mirror.
//!
//! Then the bones that are not linked are kept from overlapping where
//! they stand ([`clear`]): two legs side by side would push each other
//! apart the frame the ragdoll falls. Every link is a ball of 45° of cone and 30° of
//! twist about the bone as it hangs, its `rest` the joint's authored turn
//! in its parent bone's frame; each mass is its shape's volume of water.

mod clear;
mod roles;
mod size;

#[cfg(test)]
mod rigs;
#[cfg(test)]
mod tests;

use std::collections::{HashMap, HashSet};

use fanalor_ecs::{Entity, World};
use fanalor_render::glam::{Quat, Vec3};

use super::{Ragdoll3D, RagdollBone3D, RagdollLink3D};
use crate::hierarchy::{children_of, descendants, parent_of, world_matrix_3d, MAX_DEPTH};
use crate::keyframes::target::{canonical, paths, resolve};
use crate::skin3d::skin_root;
use crate::skin3d::Skin3D;
use crate::transform3d::Transform3D;
use size::Body;

/// Why Create ragdoll made nothing.
///
/// Non-exhaustive: a 0.6.x patch may add a variant, so a `match` on it
/// outside this crate keeps a `_` arm. One naming every variant does not
/// compile (docs/CONVENTIONS.md, stage 173b):
///
/// ```compile_fail
/// use fanalor_scene::ragdoll3d::CreateRefused3D as R;
///
/// fn every(refused: R) -> u8 {
///     match refused {
///         R::NoSkin | R::NoRoot | R::NoJoints | R::Mirrored => 0,
///     }
/// }
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum CreateRefused3D {
    /// Neither the entity nor anything under it has a `Skin3D`.
    NoSkin,
    /// The skin's `root` is deeper than the hierarchy above it.
    NoRoot,
    /// None of the skin's joint paths names an entity with a `Transform3D`
    /// (or, from a model's root, one its paths can name).
    NoJoints,
    /// A joint is mirrored — a negative scale turns its space inside out —
    /// and a part, which has no mirror, could not stand where it is drawn.
    Mirrored,
}

impl CreateRefused3D {
    /// The reason in a few words, for a log and the inspector.
    pub fn describe(self) -> String {
        match self {
            Self::NoSkin => "no Skin3D on it or under it".to_owned(),
            Self::NoRoot => "the skin's root is deeper than the hierarchy".to_owned(),
            Self::NoJoints => "none of the skin's joints is found".to_owned(),
            Self::Mirrored => "a joint is mirrored (a negative scale)".to_owned(),
        }
    }
}

/// A joint of the skeleton, as authored.
struct Joint {
    entity: Entity,
    /// Its path from the ragdoll's root.
    path: String,
    /// Where it is in the world, metres.
    at: Vec3,
    /// How it is turned in the world.
    turn: Quat,
    /// Metres a unit of its own space is: the largest of its world scale.
    scale: f32,
    /// Its world scale turns its space inside out: an odd number of axes
    /// negative.
    mirrored: bool,
    /// How high it stands in the ragdoll root's frame (its up is +Y).
    height: f32,
    /// The nearest joint above it, by its place in the skeleton.
    parent: Option<usize>,
    /// The joints whose nearest joint above is this one, in skin order.
    children: Vec<usize>,
    /// Where its first child node that is no joint is, in the world: what
    /// a forearm is sized by when the hand is no joint.
    tip: Option<Vec3>,
}

/// The [`Ragdoll3D`] Create ragdoll makes for `entity` — a `Skin3D`, read
/// from its joints with its `root`, or a model's root, read from every
/// skin under it with paths from the model's root (`root` 0).
///
/// A `Ragdoll3D` already on it keeps its switch, layers and start-speed
/// cap; its bones and root are made again. Pure: the caller inserts it,
/// as one undo entry in the editor.
pub fn create(world: &World, entity: Entity) -> Result<Ragdoll3D, CreateRefused3D> {
    let Skeleton {
        root,
        from: path_root,
        joints: found,
    } = skeleton(world, entity)?;
    let joints = read(world, path_root, found);
    if let Some(mirrored) = joints.iter().find(|j| j.mirrored) {
        log::debug!("Create ragdoll: {} is mirrored", mirrored.path);
        return Err(CreateRefused3D::Mirrored);
    }
    // Never empty: the pelvis always gets a box.
    let (bodies, above) = shapes(&joints);
    let bones = (0..joints.len())
        .filter_map(|i| Some(bone(&joints, &above, i, bodies[i].as_ref()?)))
        .collect();
    let mut ragdoll = world.get::<Ragdoll3D>(entity).cloned().unwrap_or_default();
    ragdoll.bones = bones;
    ragdoll.root = root;
    Ok(ragdoll)
}

/// The joints a ragdoll is made for, as found.
struct Skeleton {
    /// The ragdoll's `root`.
    root: u32,
    /// The entity the paths start from.
    from: Entity,
    /// Each joint with its path, once each, in the skins' order.
    joints: Vec<(String, Entity)>,
}

/// The skeleton under `entity`: a skin's, or every skin's under a model's
/// root.
fn skeleton(world: &World, entity: Entity) -> Result<Skeleton, CreateRefused3D> {
    let placed = |e: &Entity| world.get::<Transform3D>(*e).is_some();
    let mut seen = HashSet::new();
    let mut found = Vec::new();
    let (root, path_root) = if let Some(skin) = world.get::<Skin3D>(entity) {
        let path_root = skin_root(world, entity, skin).ok_or(CreateRefused3D::NoRoot)?;
        for path in &skin.joints {
            if let Some(joint) = resolve(world, path_root, path).filter(placed) {
                if seen.insert(joint) {
                    found.push((canonical(path).into_owned(), joint));
                }
            }
        }
        (skin.root, path_root)
    } else {
        let named: HashMap<Entity, String> = paths(world, entity)
            .into_iter()
            .map(|(path, e)| (e, path))
            .collect();
        let mut skins = 0;
        for holder in descendants(world, entity) {
            let Some(skin) = world.get::<Skin3D>(holder) else {
                continue;
            };
            skins += 1;
            let Some(from) = skin_root(world, holder, skin) else {
                continue;
            };
            for path in &skin.joints {
                let Some(joint) = resolve(world, from, path).filter(placed) else {
                    continue;
                };
                if let Some(path) = named.get(&joint) {
                    if seen.insert(joint) {
                        found.push((path.clone(), joint));
                    }
                }
            }
        }
        if skins == 0 {
            return Err(CreateRefused3D::NoSkin);
        }
        (0, entity)
    };
    if found.is_empty() {
        return Err(CreateRefused3D::NoJoints);
    }
    Ok(Skeleton {
        root,
        from: path_root,
        joints: found,
    })
}

/// Every joint where it was authored, with its place in the skeleton.
fn read(world: &World, path_root: Entity, found: Vec<(String, Entity)>) -> Vec<Joint> {
    let base = world_matrix_3d(world, path_root).inverse();
    let place: HashMap<Entity, usize> = found
        .iter()
        .enumerate()
        .map(|(i, (_, e))| (*e, i))
        .collect();
    let mut joints: Vec<Joint> = found
        .into_iter()
        .map(|(path, entity)| {
            let matrix = world_matrix_3d(world, entity);
            let (scale, turn, at) = matrix.to_scale_rotation_translation();
            let height = (base * matrix).translation.y;
            let tip = children_of(world, entity)
                .into_iter()
                .find(|c| world.get::<Transform3D>(*c).is_some() && !place.contains_key(c))
                .map(|c| Vec3::from(world_matrix_3d(world, c).translation));
            Joint {
                entity,
                path,
                at,
                turn: turn.normalize(),
                scale: scale.abs().max_element().max(f32::EPSILON),
                mirrored: matrix.matrix3.determinant() < 0.0,
                height,
                parent: None,
                children: Vec::new(),
                tip,
            }
        })
        .collect();
    for i in 0..joints.len() {
        let parent = above(world, joints[i].entity, path_root, &place);
        joints[i].parent = parent;
        if let Some(parent) = parent {
            joints[parent].children.push(i);
        }
    }
    joints
}

/// The nearest joint above `entity`, up to the ragdoll's root.
fn above(
    world: &World,
    entity: Entity,
    path_root: Entity,
    place: &HashMap<Entity, usize>,
) -> Option<usize> {
    let mut at = entity;
    for _ in 0..MAX_DEPTH {
        if at == path_root {
            return None;
        }
        at = parent_of(world, at)?;
        if let Some(&joint) = place.get(&at) {
            return Some(joint);
        }
    }
    None
}

/// Each joint's body in the world, `None` for one that gets no bone:
/// sized, then kept clear of the bodies it is not linked to — and the
/// nearest joint with a body above each, what its link holds it to.
fn shapes(joints: &[Joint]) -> (Vec<Option<Body>>, Vec<Option<usize>>) {
    let roles = roles::find(joints);
    let boxed = |i: usize| i == roles.pelvis || Some(i) == roles.chest;
    let mut bodies: Vec<Option<Body>> = joints
        .iter()
        .enumerate()
        .map(|(i, joint)| {
            if !roles.body[i] || boxed(i) {
                return None;
            }
            if let Some(head) = roles.head.filter(|h| h.joint == i) {
                let end = head.to.map(|leaf| joints[leaf].at).or(joint.tip);
                let parent = joint.parent.map(|p| joints[p].at);
                return end
                    .and_then(|end| size::span(joint.at, end))
                    .or_else(|| parent.and_then(|p| size::sphere(p, joint.at)));
            }
            if roles::leaf(joints, i) {
                return None;
            }
            // Along the bone to its first limb joint, else its first joint
            // (an end bone), else the node under it.
            let children = &joint.children;
            let next = children
                .iter()
                .find(|&&c| !roles::leaf(joints, c))
                .or(children.first());
            let to = next.map(|&c| joints[c].at).or(joint.tip);
            to.and_then(|to| size::capsule(joint.at, to))
        })
        .collect();
    let has_body: Vec<bool> = (0..joints.len())
        .map(|i| boxed(i) || bodies[i].is_some())
        .collect();
    let above: Vec<Option<usize>> = (0..joints.len())
        .map(|i| bone_above(joints, &has_body, i))
        .collect();
    clear::rounds(&above, &mut bodies);
    // The boxes last, round what their child bones were made.
    for i in (0..joints.len()).filter(|&i| boxed(i)) {
        // The bones held to it: its children's, or deeper past a joint
        // with no bone (a shoulder of no length).
        let children: Vec<(Vec3, f32)> = (0..joints.len())
            .filter(|&c| above[c] == Some(i))
            .map(|c| (joints[c].at, bodies[c].as_ref().map_or(0.0, Body::radius)))
            .collect();
        bodies[i] = Some(size::bounds(joints[i].at, joints[i].turn, &children));
    }
    clear::boxes(&above, &mut bodies);
    (bodies, above)
}

/// Whether bones `a` and `b` are linked: one's link holds it to the other.
fn linked(above: &[Option<usize>], a: usize, b: usize) -> bool {
    above[a] == Some(b) || above[b] == Some(a)
}

/// The bone for joint `i`: its body written in the joint's space, its
/// mass, and its link to the nearest bone above it.
fn bone(joints: &[Joint], above: &[Option<usize>], i: usize, body: &Body) -> RagdollBone3D {
    let joint = &joints[i];
    let (shape, offset, rotation) = body.in_joint(joint.at, joint.turn, joint.scale);
    // The bone as it hangs: along a capsule, from the parent bone's joint
    // to a sphere or a box.
    let parent_bone = above[i];
    let along = match body {
        Body::Capsule { from, to, .. } => *to - *from,
        _ => parent_bone.map_or(Vec3::ZERO, |p| joint.at - joints[p].at),
    };
    let (axis, rest) = match parent_bone {
        Some(p) => {
            let into = joints[p].turn.inverse();
            (
                (into * along).try_normalize().unwrap_or(Vec3::NEG_Y),
                (into * joint.turn).normalize(),
            )
        }
        None => (Vec3::NEG_Y, Quat::IDENTITY),
    };
    RagdollBone3D {
        joint: joint.path.clone(),
        shape,
        offset,
        rotation,
        mass: body.mass(),
        link: RagdollLink3D::ball(axis),
        rest,
    }
}

/// The nearest joint above joint `i` that gets a bone: what its link holds
/// it to, as the spawn finds it.
fn bone_above(joints: &[Joint], has_body: &[bool], i: usize) -> Option<usize> {
    let mut at = joints[i].parent;
    while let Some(p) = at {
        if has_body[p] {
            return Some(p);
        }
        at = joints[p].parent;
    }
    None
}
