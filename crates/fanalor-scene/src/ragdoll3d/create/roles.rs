//! Which joint is the pelvis, the chest and the head, found from the
//! skeleton's shape and its joints' heights rather than from their names.
//!
//! - A **limb** joint is one with something under it — a joint, or a node
//!   that is no joint (a hand under a forearm). A **leaf** has nothing: an
//!   end bone (Mixamo's `HeadTop_End`, `LeftToe_End`), an eye.
//! - **The chest** is the nearest joint above the skeleton's highest joint
//!   with two limb joints or more under it: the one the neck and the arms
//!   hang from. Eyes and end bones are leaves, so a head holding them
//!   never passes for it.
//! - **The pelvis** is the nearest joint below the chest that branches the
//!   same way — where the legs leave the spine — else the chest's topmost
//!   joint. A root above it (Unreal's at the feet, holding the `ik_*`
//!   helpers beside the pelvis) gets no bone, nor does anything not under
//!   the pelvis: a ragdoll is what hangs from it.
//! - **The head** is the highest joint, when nothing but leaves hang from
//!   it — then its sphere sits on the neck — or, when the highest joint is
//!   a leaf under a joint holding only leaves (a head holding its end bone
//!   and eyes), that joint, its sphere spanning it to the leaf.

use super::Joint;

/// The roles Create ragdoll gives joints, by their place in the joint
/// list.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Roles {
    /// The joint a box is made round, the root bone.
    pub(super) pelvis: usize,
    /// The joint a second box is made round, if one branches above it.
    pub(super) chest: Option<usize>,
    /// The joint the head's sphere is, and how.
    pub(super) head: Option<Head>,
    /// Whether each joint hangs from the pelvis (the pelvis included):
    /// what may get a bone at all.
    pub(super) body: Vec<bool>,
}

/// The head's joint and how its sphere is made.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Head {
    /// The joint.
    pub(super) joint: usize,
    /// The leaf its sphere spans to, or `None` for one sitting on its neck.
    pub(super) to: Option<usize>,
}

/// Whether joint `i` has nothing under it.
pub(super) fn leaf(joints: &[Joint], i: usize) -> bool {
    joints[i].children.is_empty() && joints[i].tip.is_none()
}

/// How many limb joints hang from joint `i`.
fn branches(joints: &[Joint], i: usize) -> usize {
    joints[i]
        .children
        .iter()
        .filter(|&&c| !leaf(joints, c))
        .count()
}

/// The nearest joint above `from` (exclusive) that branches into two
/// limbs or more.
fn branching_above(joints: &[Joint], from: usize) -> Option<usize> {
    let mut at = joints[from].parent;
    while let Some(i) = at {
        if branches(joints, i) >= 2 {
            return Some(i);
        }
        at = joints[i].parent;
    }
    None
}

/// The topmost joint of `i`'s chain.
fn topmost(joints: &[Joint], mut i: usize) -> usize {
    while let Some(p) = joints[i].parent {
        i = p;
    }
    i
}

/// The roles of a skeleton holding at least one joint.
pub(super) fn find(joints: &[Joint]) -> Roles {
    let top = (0..joints.len())
        .max_by(|&a, &b| joints[a].height.total_cmp(&joints[b].height))
        .expect("a skeleton holds a joint");
    let chest = branching_above(joints, top);
    let pelvis = match chest {
        Some(chest) => branching_above(joints, chest).unwrap_or_else(|| topmost(joints, chest)),
        None => topmost(joints, top),
    };
    let chest = chest.filter(|&c| c != pelvis);
    let mut body = vec![false; joints.len()];
    let mut stack = vec![pelvis];
    while let Some(i) = stack.pop() {
        body[i] = true;
        stack.extend(&joints[i].children);
    }
    let taken = |i: usize| i == pelvis || Some(i) == chest;
    let only_leaves = |i: usize| joints[i].children.iter().all(|&c| leaf(joints, c));
    let head = if leaf(joints, top) {
        match joints[top].parent {
            Some(p) if !taken(p) && only_leaves(p) => Some(Head {
                joint: p,
                to: Some(top),
            }),
            _ => (!taken(top)).then_some(Head {
                joint: top,
                to: None,
            }),
        }
    } else {
        (!taken(top) && only_leaves(top)).then_some(Head {
            joint: top,
            to: None,
        })
    };
    Roles {
        pelvis,
        chest,
        head,
        body,
    }
}
