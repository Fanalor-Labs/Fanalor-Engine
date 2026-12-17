//! Create ragdoll on bare skeletons: the courtyard character's (unturned),
//! a turned one as glTF and Mixamo rigs are, and what it refuses.

use fanalor_ecs::{Entity, World};
use fanalor_render::glam::{Quat, Vec3};

use super::clear::segment_distance;
use super::*;
use crate::collider3d::ColliderShape3D;
use crate::filter::CollisionLayers;
use crate::hierarchy::{drawn_matrix_3d, set_parent};
use crate::joint3d::{Joint3D, JointKind3D};
use crate::ragdoll3d::{spawn, RagdollPart3D};
use crate::{Name, SceneId};

fn node(world: &mut World, name: &str, parent: Option<Entity>, local: Transform3D) -> Entity {
    let entity = world.spawn();
    world.insert(entity, SceneId::new());
    world.insert(entity, Name::new(name));
    world.insert(entity, local);
    if let Some(parent) = parent {
        set_parent(world, entity, parent).expect("a plain reparent");
    }
    entity
}

/// The courtyard character's joints (tests/assets/character.rs): name,
/// parent, translation from it.
const JOINTS: [(&str, Option<usize>, [f32; 3]); 11] = [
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

/// Its tips, nodes no skin names: under a shin or a forearm.
const TIPS: [(&str, usize, [f32; 3]); 4] = [
    ("FootL", 8, [0.0, -0.48, 0.0]),
    ("FootR", 10, [0.0, -0.48, 0.0]),
    ("HandL", 4, [0.0, -0.28, 0.0]),
    ("HandR", 6, [0.0, -0.28, 0.0]),
];

struct Model {
    world: World,
    /// `Character`, the model's root.
    root: Entity,
    /// The mesh holding the `Skin3D`, `Character/Body`.
    skin: Entity,
    joints: Vec<Entity>,
}

/// The courtyard character as a model is spawned: `Character`, `Import`
/// under it holding the joints, and `Body` under `Character` with the
/// skin, its paths from `Character`. Each joint turned by `turn(i)` in
/// its parent's frame, its translation kept where it was in the world.
fn model(turn: impl Fn(usize) -> Quat) -> Model {
    let mut world = World::new();
    let root = node(
        &mut world,
        "Character",
        None,
        Transform3D::from_translation(Vec3::new(3.0, 0.0, -1.0)),
    );
    let import = node(&mut world, "Import", Some(root), Transform3D::default());
    let mut joints: Vec<Entity> = Vec::new();
    // Each joint's world turn, so a child's translation is put in its
    // turned parent's frame.
    let mut turns: Vec<Quat> = Vec::new();
    let mut paths: Vec<String> = Vec::new();
    for (i, (name, parent, at)) in JOINTS.iter().enumerate() {
        let above = parent.map_or(Quat::IDENTITY, |p| turns[p]);
        let world_turn = (above * turn(i)).normalize();
        let local =
            Transform3D::from_translation(above.inverse() * Vec3::from(*at)).with_rotation(turn(i));
        let parent_entity = parent.map_or(import, |p| joints[p]);
        joints.push(node(&mut world, name, Some(parent_entity), local));
        turns.push(world_turn);
        let path = match parent {
            Some(p) => format!("{}/{name}", paths[*p]),
            None => format!("Import/{name}"),
        };
        paths.push(path);
    }
    for (name, joint, at) in TIPS {
        let local = Transform3D::from_translation(turns[joint].inverse() * Vec3::from(at));
        node(&mut world, name, Some(joints[joint]), local);
    }
    let skin = node(&mut world, "Body", Some(root), Transform3D::default());
    world.insert(
        skin,
        Skin3D {
            root: 1,
            joints: paths,
            inverse_binds: Vec::new(),
        },
    );
    Model {
        world,
        root,
        skin,
        joints,
    }
}

fn kinds(ragdoll: &Ragdoll3D) -> Vec<(String, &'static str)> {
    ragdoll
        .bones
        .iter()
        .map(|b| {
            let name = b.joint.rsplit('/').next().unwrap_or_default().to_owned();
            (name, b.shape.kind())
        })
        .collect()
}

fn bone<'a>(ragdoll: &'a Ragdoll3D, name: &str) -> &'a RagdollBone3D {
    ragdoll
        .bones
        .iter()
        .find(|b| b.joint.ends_with(&format!("/{name}")))
        .unwrap_or_else(|| panic!("a bone for {name}"))
}

#[test]
fn the_courtyard_character_gets_eleven_bones_boxes_a_sphere_and_capsules() {
    let m = model(|_| Quat::IDENTITY);
    let ragdoll = create(&m.world, m.skin).expect("made");

    assert_eq!(ragdoll.root, 1, "the skin's root");
    assert_eq!(
        kinds(&ragdoll),
        [
            ("Hips", "Box"),
            ("Spine", "Box"),
            ("Head", "Sphere"),
            ("UpperArmL", "Capsule"),
            ("ForearmL", "Capsule"),
            ("UpperArmR", "Capsule"),
            ("ForearmR", "Capsule"),
            ("ThighL", "Capsule"),
            ("ShinL", "Capsule"),
            ("ThighR", "Capsule"),
            ("ShinR", "Capsule"),
        ]
        .map(|(n, k)| (n.to_owned(), k))
    );
    assert_eq!(bone(&ragdoll, "Hips").joint, "Import/Hips");
    // The head: a quarter of the 44 cm neck across, sitting on it.
    let head = bone(&ragdoll, "Head");
    let ColliderShape3D::Sphere { radius } = head.shape else {
        panic!("a sphere");
    };
    assert!((radius - 0.11).abs() < 1e-6, "{radius}");
    assert!(head.offset.distance(Vec3::new(0.0, 0.11, 0.0)) < 1e-6);
    // An upper arm: 28 cm down to its forearm, 7 cm across, laid along it.
    let arm = bone(&ragdoll, "UpperArmL");
    let ColliderShape3D::Capsule {
        half_height,
        radius,
    } = arm.shape
    else {
        panic!("a capsule");
    };
    assert!((half_height - 0.14).abs() < 1e-6, "{half_height}");
    assert!((radius - 0.07).abs() < 1e-6, "{radius}");
    assert!(arm.offset.distance(Vec3::new(0.0, -0.14, 0.0)) < 1e-6);
    assert!((arm.rotation * Vec3::Y).distance(Vec3::NEG_Y) < 1e-6);
    // A forearm, sized by the hand under it, which gets no bone of its own.
    let ColliderShape3D::Capsule { half_height, .. } = bone(&ragdoll, "ForearmL").shape else {
        panic!("a capsule");
    };
    assert!((half_height - 0.14).abs() < 1e-6);
    // Every link a ball of 45° and 30° about the bone as it hangs, at rest
    // where the skeleton is unturned.
    for b in &ragdoll.bones {
        assert_eq!(b.rest, Quat::IDENTITY, "{}", b.joint);
        let RagdollLink3D::Ball {
            axis,
            cone_limit,
            twist_limit,
        } = b.link
        else {
            panic!("{}: a ball", b.joint);
        };
        assert!((cone_limit.expect("a cone") - 45f32.to_radians()).abs() < 1e-6);
        assert!((twist_limit.expect("a twist").upper - 30f32.to_radians()).abs() < 1e-6);
        // Up the spine and the neck; down every limb (and the pelvis's
        // unused link).
        let expected = match b.joint.rsplit('/').next() {
            Some("Spine") | Some("Head") => Vec3::Y,
            _ => Vec3::NEG_Y,
        };
        assert!(axis.distance(expected) < 1e-5, "{}: {axis}", b.joint);
        assert!(b.mass > 1.0 && b.mass < 60.0, "{}: {} kg", b.joint, b.mass);
    }
}

/// A bone's body in the world as its joint stands, as a core and radius
/// (a box answered as its centre, turn and half sides).
enum Placed {
    Round(Vec3, Vec3, f32),
    Box(Vec3, Quat, Vec3),
}

fn placed(world: &World, root: Entity, bone: &RagdollBone3D) -> Placed {
    let joint = resolve(world, root, &bone.joint).expect("its joint");
    let pose = Transform3D::from_matrix(drawn_matrix_3d(world, joint));
    let centre = pose.matrix().transform_point3(bone.offset);
    let turn = pose.rotation * bone.rotation;
    match bone.shape {
        ColliderShape3D::Capsule {
            half_height,
            radius,
        } => {
            let along = turn * Vec3::Y * half_height;
            Placed::Round(centre - along, centre + along, radius)
        }
        ColliderShape3D::Sphere { radius } => Placed::Round(centre, centre, radius),
        ColliderShape3D::Box { half_extents } => Placed::Box(centre, turn, half_extents),
        ref other => panic!("no {} made", other.kind()),
    }
}

#[test]
fn no_two_bones_that_are_not_linked_overlap_where_they_stand() {
    let m = model(|_| Quat::IDENTITY);
    let ragdoll = create(&m.world, m.skin).expect("made");
    let root = m.root;
    let parent_of_bone = |b: &RagdollBone3D| b.joint.rsplit_once('/').map(|(p, _)| p.to_owned());
    let linked = |a: &RagdollBone3D, b: &RagdollBone3D| {
        parent_of_bone(a).as_deref() == Some(b.joint.as_str())
            || parent_of_bone(b).as_deref() == Some(a.joint.as_str())
    };
    let mut pairs = 0;
    for (i, a) in ragdoll.bones.iter().enumerate() {
        for b in &ragdoll.bones[i + 1..] {
            if linked(a, b) {
                continue;
            }
            pairs += 1;
            match (placed(&m.world, root, a), placed(&m.world, root, b)) {
                (Placed::Round(p0, p1, ra), Placed::Round(q0, q1, rb)) => {
                    let apart = segment_distance(p0, p1, q0, q1);
                    assert!(apart >= ra + rb - 1e-5, "{} and {}", a.joint, b.joint);
                }
                (Placed::Box(c, q, h), Placed::Round(p0, p1, r))
                | (Placed::Round(p0, p1, r), Placed::Box(c, q, h)) => {
                    for step in 0..=32 {
                        let local = q.inverse() * (p0.lerp(p1, step as f32 / 32.0) - c);
                        let outside = (local.abs() - h).max(Vec3::ZERO).length();
                        assert!(outside >= r - 1e-4, "{} and {}", a.joint, b.joint);
                    }
                }
                (Placed::Box(..), Placed::Box(..)) => {}
            }
        }
    }
    assert!(pairs > 30, "{pairs} pairs looked at");
    // What gave way: the thighs to the hands by them, the shins to each
    // other; the chest to the hands hanging by it.
    let ColliderShape3D::Capsule { radius, .. } = bone(&ragdoll, "ShinL").shape else {
        panic!("a capsule");
    };
    assert!((radius - 0.09).abs() < 1e-5, "{radius}");
    let ColliderShape3D::Box { half_extents } = bone(&ragdoll, "Spine").shape else {
        panic!("a box");
    };
    assert!((half_extents.x - 0.17).abs() < 1e-5, "{half_extents}");
}

#[test]
fn a_turned_skeleton_rests_at_its_authored_turns_and_spawns_within_its_limits() {
    // Every joint turned at rest, as a glTF or Mixamo rig's are: about
    // a different axis each, by more than a link's limits.
    let turn = |i: usize| {
        let axis = Vec3::new(1.0 + i as f32, 2.0 - i as f32 * 0.5, 0.5 * i as f32).normalize();
        Quat::from_axis_angle(axis, 0.4 + 0.15 * i as f32)
    };
    let mut m = model(turn);
    let ragdoll = create(&m.world, m.root).expect("made");

    assert_eq!(ragdoll.root, 0, "from the model's root");
    assert_eq!(ragdoll.bones.len(), 11);
    for (i, (name, parent, _)) in JOINTS.iter().enumerate() {
        let b = bone(&ragdoll, name);
        match parent {
            Some(_) => assert!(
                turn_between(b.rest, turn(i)) < 1e-5,
                "{name}: rests at its authored turn"
            ),
            None => assert_eq!(b.rest, Quat::IDENTITY),
        }
    }
    // Spawned where it stands, every link stands at zero: the parts' turn
    // between them is the joint's reference, and a ball's axis lies along
    // its bone.
    m.world.insert(m.root, ragdoll.clone());
    let spawned = spawn(&mut m.world, m.root).expect("spawns");
    assert_eq!(spawned.len(), 11);
    let part_of = |world: &World, id: SceneId| {
        world
            .query::<SceneId>()
            .find(|(_, s)| **s == id)
            .map(|(e, _)| e)
            .expect("the parent part")
    };
    let mut linked = 0;
    for &part in &spawned {
        let Some(joint) = m.world.get::<Joint3D>(part).cloned() else {
            continue;
        };
        linked += 1;
        let parent = part_of(&m.world, joint.b.expect("a parent part"));
        let q_a = m.world.get::<Transform3D>(part).expect("placed").rotation;
        let q_b = m.world.get::<Transform3D>(parent).expect("placed").rotation;
        assert!(turn_between(q_b.inverse() * q_a, joint.reference) < 1e-5);
        let JointKind3D::Ball { axis, .. } = joint.kind else {
            panic!("a ball");
        };
        let mark = m.world.get::<RagdollPart3D>(part).expect("a part");
        let at = drawn_matrix_3d(&m.world, mark.joint).translation;
        let name = m
            .world
            .get::<Name>(mark.joint)
            .expect("named")
            .as_str()
            .to_owned();
        if name.starts_with("Upper") || name.starts_with("Thigh") || name.starts_with("Shin") {
            let child = crate::hierarchy::children_of(&m.world, mark.joint)[0];
            let down = (Vec3::from(drawn_matrix_3d(&m.world, child).translation) - Vec3::from(at))
                .normalize();
            assert!((q_b * axis).distance(down) < 1e-4, "{name}: along its bone");
        }
    }
    assert_eq!(linked, 10, "every bone but the pelvis");
    let _ = m.joints;
}

/// The angle between two rotations, either sign.
fn turn_between(a: Quat, b: Quat) -> f32 {
    let d = a.inverse() * b;
    2.0 * Vec3::new(d.x, d.y, d.z).length().atan2(d.w.abs())
}

#[test]
fn a_ragdoll_already_there_keeps_its_switch_layers_and_cap() {
    let mut m = model(|_| Quat::IDENTITY);
    let before = Ragdoll3D {
        active: true,
        layers: CollisionLayers::new(4, 1),
        max_start_speed: 12.0,
        root: 7,
        ..Ragdoll3D::default()
    };
    m.world.insert(m.skin, before);
    let made = create(&m.world, m.skin).expect("made");
    assert!(made.active);
    assert_eq!(made.layers, CollisionLayers::new(4, 1));
    assert_eq!(made.max_start_speed, 12.0);
    assert_eq!(made.root, 1);
    assert_eq!(made.bones.len(), 11);
}

#[test]
fn what_has_no_skin_or_no_joints_is_refused_and_says_why() {
    let mut m = model(|_| Quat::IDENTITY);
    let bare = node(&mut m.world, "Bare", None, Transform3D::default());
    assert_eq!(create(&m.world, bare), Err(CreateRefused3D::NoSkin));
    // A joint is the skin's root itself: no hierarchy that deep.
    m.world.get_mut::<Skin3D>(m.skin).expect("a skin").root = 9;
    assert_eq!(create(&m.world, m.skin), Err(CreateRefused3D::NoRoot));
    let skin = m.world.get_mut::<Skin3D>(m.skin).expect("a skin");
    skin.root = 1;
    skin.joints = vec!["Import/Nobody".to_owned()];
    assert_eq!(create(&m.world, m.skin), Err(CreateRefused3D::NoJoints));
    // One joint alone: a pelvis with nothing under it is a box of 2 cm.
    m.world.get_mut::<Skin3D>(m.skin).expect("a skin").joints = vec!["Import/Hips".to_owned()];
    let one = create(&m.world, m.skin).expect("a pelvis");
    assert_eq!(
        one.bones[0].shape,
        ColliderShape3D::Box {
            half_extents: Vec3::splat(0.02)
        }
    );
    for refused in [
        CreateRefused3D::NoSkin,
        CreateRefused3D::NoRoot,
        CreateRefused3D::NoJoints,
    ] {
        assert!(!refused.describe().is_empty());
    }
}
