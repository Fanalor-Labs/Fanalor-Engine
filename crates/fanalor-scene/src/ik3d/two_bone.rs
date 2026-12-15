//! Two-bone IK in 3D: a limb — a root joint, the middle joint hung from
//! it and the tip hung from that — bent so the tip reaches a target, the
//! middle joint pointing towards a pole.
//!
//! The component sits on the **tip** (Godot's `TwoBoneIK3D` names the
//! three; Unity's `TwoBoneIKConstraint` too; 2D's
//! [`TwoBoneIk2D`](crate::TwoBoneIk2D) sits on its lower bone, the same
//! place): its parent is the middle joint, its grandparent the root joint.
//! The law of cosines gives where the middle joint goes in the plane the
//! root, the target and the pole make — or, with no pole, the plane the
//! limb bends in now. Each joint is turned by the shortest arc onto its new
//! line, keeping its twist. A target out of reach gets the limb straight
//! at it.

use fanalor_ecs::{Entity, World};
use fanalor_render::glam::{Quat, Vec3};
use serde::{Deserialize, Serialize};

use super::turn::{drawn_position, path_root, share, turn_towards};
use super::IkProblem3D;
use crate::hierarchy::{drawn_matrix_3d, is_ancestor, parent_of};
use crate::keyframes::target::resolve;
use crate::transform3d::Transform3D;

/// Bends the limb ending in this joint so it reaches a target.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TwoBoneIk3D {
    /// The entity the tip reaches for, by path of names from the entity
    /// [`root`](Self::root) parents up (`"FootTargetL"`, `"rig/hand"`).
    pub target: String,
    /// The entity the middle joint points towards — a knee's front, an
    /// elbow's back — by path from the same root. `None` keeps the plane
    /// the limb bends in now.
    pub pole: Option<String>,
    /// How many parents up from this joint the paths start: 0 is the tip
    /// itself, 3 the root joint's parent — where a limb's targets usually
    /// hang, beside it.
    pub root: u32,
    /// How much of the solve is used, 0 to 1: each joint's rotation is
    /// this far from the clip's to the solved one. Zero leaves the clip's
    /// pose exactly.
    pub weight: f32,
    /// Whether the tip takes the target's rotation as well as its place: a
    /// foot flat on the ground its target lies on, a hand on a handle.
    pub align_tip: bool,
    /// Whether it bends anything; off, the clip's pose stands.
    pub enabled: bool,
}

impl TwoBoneIk3D {
    /// The registered name a scene file stores it under.
    pub const NAME: &'static str = "TwoBoneIk3D";
}

impl Default for TwoBoneIk3D {
    fn default() -> Self {
        Self {
            target: "target".to_owned(),
            pole: None,
            root: 3,
            weight: 1.0,
            align_tip: false,
            enabled: true,
        }
    }
}

/// The entities a limb's solve reads and turns.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limb {
    /// The root joint: the tip's grandparent.
    pub base: Entity,
    /// The middle joint: the tip's parent.
    pub mid: Entity,
    /// The tip, which has the component.
    pub tip: Entity,
    /// What the tip reaches for.
    pub target: Entity,
    /// What the middle joint points towards, if one is named.
    pub pole: Option<Entity>,
}

/// `entity`'s parent, when it is a 3D joint.
fn joint_parent(world: &World, entity: Entity) -> Option<Entity> {
    parent_of(world, entity).filter(|&p| world.get::<Transform3D>(p).is_some())
}

/// Whether `entity` is `joint` or under it: turned when it turns.
fn moves_with(world: &World, joint: Entity, entity: Entity) -> bool {
    entity == joint || is_ancestor(world, joint, entity)
}

/// The limb `tip`'s IK bends, or why there is none. `None` when `tip` has
/// no [`TwoBoneIk3D`].
pub fn limb(world: &World, tip: Entity) -> Option<Result<Limb, IkProblem3D>> {
    let ik = world.get::<TwoBoneIk3D>(tip)?;
    Some(limb_of(world, tip, ik))
}

fn limb_of(world: &World, tip: Entity, ik: &TwoBoneIk3D) -> Result<Limb, IkProblem3D> {
    world
        .get::<Transform3D>(tip)
        .ok_or(IkProblem3D::NotAJoint)?;
    let mid = joint_parent(world, tip).ok_or(IkProblem3D::NoParent)?;
    let base = joint_parent(world, mid).ok_or(IkProblem3D::NoGrandparent)?;
    let root = path_root(world, tip, ik.root).ok_or(IkProblem3D::NoRoot)?;
    let target = resolve(world, root, &ik.target).ok_or(IkProblem3D::NoTarget)?;
    let pole = match &ik.pole {
        Some(path) => Some(resolve(world, root, path).ok_or(IkProblem3D::NoPole)?),
        None => None,
    };
    if std::iter::once(target)
        .chain(pole)
        .any(|e| moves_with(world, base, e))
    {
        return Err(IkProblem3D::MovesWithJoints);
    }
    Ok(Limb {
        base,
        mid,
        tip,
        target,
        pole,
    })
}

/// What stops `tip`'s [`TwoBoneIk3D`] from solving, if anything.
pub fn problem(world: &World, tip: Entity) -> Option<IkProblem3D> {
    limb(world, tip)?.err()
}

/// Where a limb's middle joint and tip go to reach `target`: a limb
/// rooted at `root` whose middle joint is at `mid` and tip at `tip` now,
/// so its two lengths are what they are drawn at.
///
/// The middle joint goes into the plane of the root, the target and
/// `pole` — on the pole's side — or, with no pole (or one on the line to
/// the target), the plane the limb bends in now; a straight limb with
/// neither bends in any plane through the line. A target out of reach, or
/// too near, leaves the tip as close as it gets, the limb straight (or
/// folded) towards it; a target on the root keeps the limb's own line.
/// `None` for a limb with a joint of no length, or a position not finite.
pub fn bend_two_bone(
    root: Vec3,
    mid: Vec3,
    tip: Vec3,
    target: Vec3,
    pole: Option<Vec3>,
) -> Option<(Vec3, Vec3)> {
    let (upper, lower) = (root.distance(mid), mid.distance(tip));
    let finite = [root, mid, tip, target].iter().all(|p| p.is_finite());
    if !(finite && upper > 1e-6 && lower > 1e-6) {
        return None;
    }
    let to = target - root;
    let direction = to
        .try_normalize()
        .filter(|_| to.length() > 1e-6)
        .or_else(|| (tip - root).try_normalize())
        .or_else(|| (mid - root).try_normalize())?;
    let reach = to.length().clamp((upper - lower).abs(), upper + lower);
    // The side of the line the middle joint goes to: towards the pole, or
    // where it is.
    let across = |hint: Vec3| {
        let off = hint - direction * hint.dot(direction);
        (off.length() > 1e-5 * upper).then(|| off.normalize())
    };
    let side = pole
        .filter(|p| p.is_finite())
        .and_then(|p| across(p - root))
        .or_else(|| across(mid - root))
        .unwrap_or_else(|| direction.any_orthonormal_vector());
    let cos =
        ((upper * upper + reach * reach - lower * lower) / (2.0 * upper * reach)).clamp(-1.0, 1.0);
    let sin = (1.0 - cos * cos).max(0.0).sqrt();
    let mid = root + (direction * cos + side * sin) * upper;
    Some((mid, root + direction * reach))
}

/// Bends `limb` towards its target by `ik`, the rotation of every joint it
/// turns handed to `turned` first, before it is touched. A weight of zero
/// or less (or not a number) turns nothing.
pub(super) fn solve(
    world: &mut World,
    limb: &Limb,
    ik: &TwoBoneIk3D,
    turned: &mut Vec<(Entity, Quat)>,
) {
    let Some(weight) = share(ik.weight) else {
        return;
    };
    let joints = [limb.base, limb.mid, limb.tip];
    let before: Vec<(Entity, Quat)> = joints
        .iter()
        .filter_map(|&joint| Some((joint, world.get::<Transform3D>(joint)?.rotation)))
        .collect();
    turned.extend(&before);
    let (root, mid, tip) = (
        drawn_position(world, limb.base),
        drawn_position(world, limb.mid),
        drawn_position(world, limb.tip),
    );
    let target = drawn_position(world, limb.target);
    let pole = limb.pole.map(|pole| drawn_position(world, pole));
    let Some((mid_goal, tip_goal)) = bend_two_bone(root, mid, tip, target, pole) else {
        return;
    };
    turn_towards(world, limb.base, mid - root, mid_goal - root);
    let (mid, tip) = (
        drawn_position(world, limb.mid),
        drawn_position(world, limb.tip),
    );
    turn_towards(world, limb.mid, tip - mid, tip_goal - mid);
    if ik.align_tip {
        align(world, limb);
    }
    if weight < 1.0 {
        for (joint, clip) in before {
            if let Some(transform) = world.get_mut::<Transform3D>(joint) {
                transform.rotation = clip.slerp(transform.rotation, weight).normalize();
            }
        }
    }
}

/// Gives the tip its target's rotation in the world, under its parent's
/// drawn rotation. Under a mirrored parent the tip takes the mirror image.
fn align(world: &mut World, limb: &Limb) {
    let rotation_of = |entity| {
        let matrix = drawn_matrix_3d(world, entity);
        Transform3D::from_matrix(matrix).rotation
    };
    let (parent, goal) = (rotation_of(limb.mid), rotation_of(limb.target));
    let local = (parent.inverse() * goal).normalize();
    if let (true, Some(transform)) = (local.is_finite(), world.get_mut::<Transform3D>(limb.tip)) {
        transform.rotation = local;
    }
}
