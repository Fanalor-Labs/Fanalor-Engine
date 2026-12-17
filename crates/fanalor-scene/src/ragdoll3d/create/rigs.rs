//! Create ragdoll on the shapes other rigs come in: Mixamo's (an end bone
//! over the head, in centimetres under a 0.01 scale), VRM's (eyes and an
//! end bone under the head, an upper chest), Unreal's (a root at the feet
//! holding IK helpers beside the pelvis); a joint of no length in a chain;
//! a model with two skins; a mirrored one.

use fanalor_ecs::{Entity, World};
use fanalor_render::glam::Vec3;

use super::*;
use crate::collider3d::ColliderShape3D;
use crate::hierarchy::set_parent;
use crate::{Name, SceneId};

/// A joint: its name, its parent's place in the table, its translation
/// from it in the armature's units.
type Row = (&'static str, Option<usize>, [f32; 3]);

/// A node no skin names, under a joint.
type Tip = (&'static str, usize, [f32; 3]);

struct Rig {
    world: World,
    /// `Model`, the model's root.
    root: Entity,
}

fn node(world: &mut World, name: &str, parent: Option<Entity>, at: Vec3) -> Entity {
    let entity = world.spawn();
    world.insert(entity, SceneId::new());
    world.insert(entity, Name::new(name));
    world.insert(entity, Transform3D::from_translation(at));
    if let Some(parent) = parent {
        set_parent(world, entity, parent).expect("a plain reparent");
    }
    entity
}

/// `Model`, `Armature` under it scaled by `scale` holding the joints and
/// tips, and one skin under `Model` naming the joints `skins` lists —
/// every joint when it is empty — for each list.
fn rig(scale: Vec3, joints: &[Row], tips: &[Tip], skins: &[&[usize]]) -> Rig {
    let mut world = World::new();
    let root = node(&mut world, "Model", None, Vec3::ZERO);
    let armature = node(&mut world, "Armature", Some(root), Vec3::ZERO);
    if let Some(t) = world.get_mut::<Transform3D>(armature) {
        t.scale = scale;
    }
    let mut made: Vec<Entity> = Vec::new();
    let mut paths: Vec<String> = Vec::new();
    for (name, parent, at) in joints {
        let above = parent.map_or(armature, |p| made[p]);
        made.push(node(&mut world, name, Some(above), Vec3::from(*at)));
        paths.push(match parent {
            Some(p) => format!("{}/{name}", paths[*p]),
            None => format!("Armature/{name}"),
        });
    }
    for (name, joint, at) in tips {
        node(&mut world, name, Some(made[*joint]), Vec3::from(*at));
    }
    for (n, named) in skins.iter().enumerate() {
        let skin = node(&mut world, &format!("Mesh{n}"), Some(root), Vec3::ZERO);
        let joints = if named.is_empty() {
            paths.clone()
        } else {
            named.iter().map(|&i| paths[i].clone()).collect()
        };
        world.insert(
            skin,
            Skin3D {
                root: 1,
                joints,
                inverse_binds: Vec::new(),
            },
        );
    }
    Rig { world, root }
}

fn shape_of<'a>(ragdoll: &'a Ragdoll3D, name: &str) -> Option<&'a ColliderShape3D> {
    ragdoll
        .bones
        .iter()
        .find(|b| b.joint.rsplit('/').next() == Some(name))
        .map(|b| &b.shape)
}

fn kind(ragdoll: &Ragdoll3D, name: &str) -> Option<&'static str> {
    shape_of(ragdoll, name).map(ColliderShape3D::kind)
}

/// The courtyard character's joints, then its tips.
const COURTYARD: [Row; 11] = [
    ("Hips", None, [0.0, 0.95, 0.0]),
    ("Spine", Some(0), [0.0, 0.07, 0.0]),
    ("Head", Some(1), [0.0, 0.44, 0.0]),
    ("UpperArmL", Some(1), [0.24, 0.40, 0.0]),
    ("ForearmL", Some(3), [0.0, -0.28, 0.0]),
    ("UpperArmR", Some(1), [-0.24, 0.40, 0.0]),
    ("ForearmR", Some(5), [0.0, -0.28, 0.0]),
    ("ThighL", Some(0), [0.09, -0.05, 0.0]),
    ("ShinL", Some(7), [0.0, -0.42, 0.0]),
    ("ThighR", Some(0), [-0.09, -0.05, 0.0]),
    ("ShinR", Some(9), [0.0, -0.42, 0.0]),
];
const COURTYARD_TIPS: [Tip; 4] = [
    ("FootL", 8, [0.0, -0.48, 0.0]),
    ("FootR", 10, [0.0, -0.48, 0.0]),
    ("HandL", 4, [0.0, -0.28, 0.0]),
    ("HandR", 6, [0.0, -0.28, 0.0]),
];

fn courtyard() -> Ragdoll3D {
    let r = rig(Vec3::ONE, &COURTYARD, &COURTYARD_TIPS, &[&[]]);
    create(&r.world, r.root).expect("made")
}

#[test]
fn a_mixamo_rig_s_head_spans_to_its_end_bone_and_its_chest_is_where_the_arms_leave() {
    // Centimetres under a 0.01 armature, as Mixamo exports.
    const MIXAMO: [Row; 25] = [
        ("Hips", None, [0.0, 100.0, 0.0]),
        ("Spine", Some(0), [0.0, 10.0, 0.0]),
        ("Spine1", Some(1), [0.0, 12.0, 0.0]),
        ("Spine2", Some(2), [0.0, 14.0, 0.0]),
        ("Neck", Some(3), [0.0, 16.0, 0.0]),
        ("Head", Some(4), [0.0, 10.0, 0.0]),
        ("HeadTop_End", Some(5), [0.0, 18.0, 0.0]),
        ("LeftShoulder", Some(3), [6.0, 12.0, 0.0]),
        ("LeftArm", Some(7), [12.0, 0.0, 0.0]),
        ("LeftForeArm", Some(8), [26.0, 0.0, 0.0]),
        ("LeftHand", Some(9), [24.0, 0.0, 0.0]),
        ("RightShoulder", Some(3), [-6.0, 12.0, 0.0]),
        ("RightArm", Some(11), [-12.0, 0.0, 0.0]),
        ("RightForeArm", Some(12), [-26.0, 0.0, 0.0]),
        ("RightHand", Some(13), [-24.0, 0.0, 0.0]),
        ("LeftUpLeg", Some(0), [9.0, -5.0, 0.0]),
        ("LeftLeg", Some(15), [0.0, -42.0, 0.0]),
        ("LeftFoot", Some(16), [0.0, -42.0, 0.0]),
        ("LeftToeBase", Some(17), [0.0, -6.0, 10.0]),
        ("LeftToe_End", Some(18), [0.0, 0.0, 8.0]),
        ("RightUpLeg", Some(0), [-9.0, -5.0, 0.0]),
        ("RightLeg", Some(20), [0.0, -42.0, 0.0]),
        ("RightFoot", Some(21), [0.0, -42.0, 0.0]),
        ("RightToeBase", Some(22), [0.0, -6.0, 10.0]),
        ("RightToe_End", Some(23), [0.0, 0.0, 8.0]),
    ];
    let r = rig(Vec3::splat(0.01), &MIXAMO, &[], &[&[]]);
    let ragdoll = create(&r.world, r.root).expect("made");

    assert_eq!(kind(&ragdoll, "Hips"), Some("Box"));
    assert_eq!(kind(&ragdoll, "Spine2"), Some("Box"), "the arms leave it");
    for capsule in [
        "Spine",
        "Spine1",
        "Neck",
        "LeftArm",
        "LeftForeArm",
        "LeftFoot",
    ] {
        assert_eq!(kind(&ragdoll, capsule), Some("Capsule"), "{capsule}");
    }
    for none in ["HeadTop_End", "LeftHand", "RightHand", "LeftToe_End"] {
        assert_eq!(kind(&ragdoll, none), None, "{none}");
    }
    // The head from its joint to the top of the skull: 18 cm across in
    // the world, 9 cm of radius — 9 units of the head's own 0.01 space —
    // centred half way, so it ends where the skull does.
    let head = ragdoll
        .bones
        .iter()
        .find(|b| b.joint.ends_with("/Head"))
        .expect("a head");
    let ColliderShape3D::Sphere { radius } = head.shape else {
        panic!("a sphere: {:?}", head.shape);
    };
    assert!((radius - 9.0).abs() < 1e-3, "{radius}");
    assert!(
        head.offset.distance(Vec3::new(0.0, 9.0, 0.0)) < 1e-3,
        "{}",
        head.offset
    );
    assert_eq!(ragdoll.bones.len(), 20);
}

#[test]
fn a_vrm_rig_s_eyes_neither_make_its_head_a_chest_nor_get_bones() {
    const VRM: [Row; 21] = [
        ("Hips", None, [0.0, 0.95, 0.0]),
        ("Spine", Some(0), [0.0, 0.1, 0.0]),
        ("Chest", Some(1), [0.0, 0.12, 0.0]),
        ("UpperChest", Some(2), [0.0, 0.12, 0.0]),
        ("Neck", Some(3), [0.0, 0.12, 0.0]),
        ("Head", Some(4), [0.0, 0.08, 0.0]),
        ("LeftEye", Some(5), [0.03, 0.07, 0.08]),
        ("RightEye", Some(5), [-0.03, 0.07, 0.08]),
        ("HeadTop_End", Some(5), [0.0, 0.18, 0.0]),
        ("LeftShoulder", Some(3), [0.05, 0.1, 0.0]),
        ("LeftUpperArm", Some(9), [0.1, 0.0, 0.0]),
        ("LeftLowerArm", Some(10), [0.25, 0.0, 0.0]),
        ("LeftHand", Some(11), [0.24, 0.0, 0.0]),
        ("RightShoulder", Some(3), [-0.05, 0.1, 0.0]),
        ("RightUpperArm", Some(13), [-0.1, 0.0, 0.0]),
        ("RightLowerArm", Some(14), [-0.25, 0.0, 0.0]),
        ("RightHand", Some(15), [-0.24, 0.0, 0.0]),
        ("LeftUpperLeg", Some(0), [0.09, -0.05, 0.0]),
        ("LeftLowerLeg", Some(17), [0.0, -0.42, 0.0]),
        ("RightUpperLeg", Some(0), [-0.09, -0.05, 0.0]),
        ("RightLowerLeg", Some(19), [0.0, -0.42, 0.0]),
    ];
    let r = rig(Vec3::ONE, &VRM, &[], &[&[]]);
    let ragdoll = create(&r.world, r.root).expect("made");

    assert_eq!(kind(&ragdoll, "UpperChest"), Some("Box"));
    assert_eq!(kind(&ragdoll, "Head"), Some("Sphere"));
    assert_eq!(kind(&ragdoll, "Hips"), Some("Box"));
    for capsule in ["Spine", "Chest", "Neck", "LeftUpperArm", "LeftUpperLeg"] {
        assert_eq!(kind(&ragdoll, capsule), Some("Capsule"), "{capsule}");
    }
    for none in ["LeftEye", "RightEye", "HeadTop_End", "LeftHand"] {
        assert_eq!(kind(&ragdoll, none), None, "{none}");
    }
}

#[test]
fn a_root_at_the_feet_and_its_ik_helpers_get_no_bone() {
    // Unreal's shape: `root` at the origin holding the pelvis and an IK
    // root with a foot helper on each side.
    let mut joints: Vec<Row> = vec![
        ("root", None, [0.0, 0.0, 0.0]),
        ("ik_foot_root", Some(0), [0.0, 0.0, 0.0]),
        ("ik_foot_l", Some(1), [0.09, 0.05, 0.0]),
        ("ik_foot_r", Some(1), [-0.09, 0.05, 0.0]),
    ];
    joints.extend(
        COURTYARD
            .iter()
            .map(|&(name, parent, at)| (name, Some(parent.map_or(0, |p| p + 4)), at)),
    );
    let tips: Vec<Tip> = COURTYARD_TIPS
        .iter()
        .map(|&(name, joint, at)| (name, joint + 4, at))
        .collect();
    let r = rig(Vec3::ONE, &joints, &tips, &[&[]]);
    let ragdoll = create(&r.world, r.root).expect("made");

    for none in ["root", "ik_foot_root", "ik_foot_l", "ik_foot_r"] {
        assert_eq!(kind(&ragdoll, none), None, "{none}");
    }
    let plain = courtyard();
    assert_eq!(ragdoll.bones.len(), 11);
    for (made, was) in ragdoll.bones.iter().zip(&plain.bones) {
        assert!(made.joint.ends_with(&was.joint["Armature".len()..]));
        assert_eq!(made.shape, was.shape, "{}", made.joint);
    }
}

#[test]
fn a_joint_of_no_length_neither_gets_a_bone_nor_unlinks_the_bones_round_it() {
    // An elbow at the forearm's own place: no capsule, so the forearm
    // hangs from the upper arm, and the two are linked — neither is
    // thinned for the other, though their cores meet.
    let mut joints: Vec<Row> = COURTYARD.to_vec();
    joints[4] = ("ElbowL", Some(3), [0.0, -0.28, 0.0]);
    joints.push(("ForearmL", Some(4), [0.0, 0.0, 0.0]));
    let mut tips = COURTYARD_TIPS.to_vec();
    tips[2] = ("HandL", 11, [0.0, -0.28, 0.0]);
    let r = rig(Vec3::ONE, &joints, &tips, &[&[]]);
    let ragdoll = create(&r.world, r.root).expect("made");
    let plain = courtyard();

    assert_eq!(kind(&ragdoll, "ElbowL"), None);
    assert_eq!(ragdoll.bones.len(), 11);
    for name in ["Spine", "UpperArmL", "ForearmL", "Hips", "ThighL"] {
        assert_eq!(shape_of(&ragdoll, name), shape_of(&plain, name), "{name}");
    }
}

#[test]
fn a_model_with_two_skins_on_one_skeleton_makes_each_bone_once() {
    let r = rig(Vec3::ONE, &COURTYARD, &COURTYARD_TIPS, &[&[], &[0, 1, 2]]);
    let ragdoll = create(&r.world, r.root).expect("made");
    assert_eq!(ragdoll.bones, courtyard().bones);
}

#[test]
fn a_mirrored_skeleton_is_refused_and_says_why() {
    let r = rig(
        Vec3::new(-1.0, 1.0, 1.0),
        &COURTYARD,
        &COURTYARD_TIPS,
        &[&[]],
    );
    assert_eq!(create(&r.world, r.root), Err(CreateRefused3D::Mirrored));
    assert!(CreateRefused3D::Mirrored.describe().contains("mirrored"));
}
