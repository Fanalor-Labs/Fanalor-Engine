//! Where a ragdoll's parts are spawned, how each is linked to its parent
//! bone's, what stops one spawning, and how fast it starts.

use super::*;
use crate::body3d::RigidBody3D;
use crate::joint3d::{Joint3D, JointKind3D};

fn id(world: &World, entity: Entity) -> SceneId {
    *world.get::<SceneId>(entity).expect("an id")
}

#[test]
fn each_part_is_placed_where_its_joint_is_drawn_by_its_bone() {
    let mut f = figure();
    f.world.insert(f.owner, ragdoll());
    let spawned = spawn(&mut f.world, f.owner).expect("spawns");

    assert_eq!(spawned.len(), 4);
    assert_eq!(
        f.world.get::<RagdollPart3D>(spawned[0]).map(|p| p.joint),
        Some(f.hips),
        "the root bone first"
    );
    // The chest's box 0.2 m above its joint, turned 0.3 rad about y.
    let chest = drawn(&f.world, part_of(&f.world, f.chest));
    let joint = drawn(&f.world, f.chest);
    assert!((chest.translation - (joint.translation + Vec3::new(0.0, 0.2, 0.0))).length() < 1e-6);
    assert!(chest.rotation.angle_between(Quat::from_rotation_y(0.3)) < 1e-6);
    // The shin's capsule half way down the shin.
    let shin = drawn(&f.world, part_of(&f.world, f.shin));
    let foot = drawn(&f.world, f.foot).translation;
    let knee = drawn(&f.world, f.shin).translation;
    assert!((shin.translation - (knee + foot) / 2.0).length() < 1e-6);
    for (entity, part) in parts(&f.world) {
        assert_eq!(part.owner, f.owner);
        assert!(f.world.get::<SceneId>(entity).is_some(), "a fresh id");
        let body = f.world.get::<RigidBody3D>(entity).expect("a body");
        assert_eq!(body.velocity, Vec3::ZERO, "at rest");
        assert!(f.world.get::<crate::Collider3D>(entity).is_some());
        assert_eq!(
            f.world.get::<crate::CollisionLayers>(entity),
            Some(&crate::CollisionLayers::default())
        );
        assert_eq!(f.world.get::<crate::Parent>(entity), None, "at the root");
    }
}

#[test]
fn each_part_is_linked_to_the_nearest_bone_above_it_at_zero() {
    let mut f = figure();
    f.world.insert(f.owner, ragdoll());
    spawn(&mut f.world, f.owner).expect("spawns");
    let (hips, thigh, shin, chest) = (
        part_of(&f.world, f.hips),
        part_of(&f.world, f.thigh),
        part_of(&f.world, f.shin),
        part_of(&f.world, f.chest),
    );

    assert!(f.world.get::<Joint3D>(hips).is_none(), "hangs from nothing");
    // The chest skips `Spine`, which has no bone.
    for (part, parent, joint) in [
        (thigh, hips, f.thigh),
        (shin, thigh, f.shin),
        (chest, hips, f.chest),
    ] {
        let link = f.world.get::<Joint3D>(part).expect("linked");
        assert_eq!(link.a, None, "on the part itself");
        assert_eq!(link.b, Some(id(&f.world, parent)));
        assert!(!link.collide_connected);
        // Both anchors on the joint's origin, the turn at its reference.
        let (a, b) = (drawn(&f.world, part), drawn(&f.world, parent));
        let origin = drawn(&f.world, joint).translation;
        let ends = [
            Joint3D::anchor_in_world(&a, link.anchor_a),
            Joint3D::anchor_in_world(&b, link.anchor_b),
        ];
        assert!(ends.iter().all(|end| (*end - origin).length() < 1e-6));
        let turn = b.rotation.inverse() * a.rotation * link.reference.inverse();
        assert!(turn.angle_between(Quat::IDENTITY) < 1e-5, "at zero");
    }
    let kind = |part| f.world.get::<Joint3D>(part).expect("linked").kind;
    assert!(matches!(kind(thigh), JointKind3D::Ball { axis, .. } if axis == Vec3::NEG_Y));
    assert!(matches!(kind(shin), JointKind3D::Hinge { axis, .. } if axis == Vec3::X));
    assert_eq!(kind(chest), JointKind3D::Fixed);
}

#[test]
fn a_parent_bone_turned_in_its_joint_carries_the_axis_into_its_part() {
    let mut f = figure();
    let mut ragdoll = ragdoll();
    // The thigh's capsule turned a quarter about z in the thigh's space:
    // the shin's hinge axis, x in the thigh joint's space, is y in its part's.
    ragdoll.bones[1].rotation = Quat::from_rotation_z(std::f32::consts::FRAC_PI_2);
    f.world.insert(f.owner, ragdoll);
    spawn(&mut f.world, f.owner).expect("spawns");
    let shin = part_of(&f.world, f.shin);
    let JointKind3D::Hinge { axis, .. } = f.world.get::<Joint3D>(shin).expect("linked").kind else {
        panic!("a hinge");
    };
    assert!((axis - Vec3::NEG_Y).length() < 1e-6, "{axis}");
}

/// A way to break a ragdoll.
type Break = fn(&mut Ragdoll3D);

#[test]
fn a_ragdoll_that_cannot_find_its_joints_spawns_nothing_and_says_why() {
    let cases: [(Break, RagdollProblem3D); 4] = [
        (|r| r.bones.clear(), RagdollProblem3D::NoBones),
        (|r| r.root = 5, RagdollProblem3D::NoRoot),
        (
            |r| r.bones[1].joint = "Hips/Tail".to_owned(),
            RagdollProblem3D::NoJoint { bone: 1 },
        ),
        (
            |r| r.bones[3].joint = "Hips".to_owned(),
            RagdollProblem3D::SameJoint { bone: 3 },
        ),
    ];
    for (break_it, expected) in cases {
        let mut f = figure();
        let mut ragdoll = ragdoll();
        break_it(&mut ragdoll);
        f.world.insert(f.owner, ragdoll);
        let entities = f.world.entity_count();

        assert_eq!(problem(&f.world, f.owner), Some(expected));
        assert_eq!(spawn(&mut f.world, f.owner), Err(expected));
        assert_eq!(
            f.world.entity_count(),
            entities,
            "{expected:?}: nothing spawned"
        );
        assert!(!expected.describe().is_empty());
    }
    let mut f = figure();
    f.world.insert(f.owner, ragdoll());
    assert_eq!(problem(&f.world, f.owner), None);
}

#[test]
fn a_part_starts_moving_as_its_joint_moved_over_the_last_frame() {
    let mut f = figure();
    f.world.insert(f.owner, ragdoll());
    let mut ragdolls = Ragdolls3D::new();
    let delta = 1.0 / 60.0;
    ragdolls.update(&mut f.world, delta);
    // A frame on: the figure 5 cm along x, the shin 0.6 rad round x.
    f.world
        .get_mut::<Transform3D>(f.owner)
        .expect("a transform")
        .translation
        .x += 5.0 * delta;
    f.world
        .get_mut::<Transform3D>(f.shin)
        .expect("a transform")
        .rotation = Quat::from_rotation_x(0.6 * delta);
    f.world.get_mut::<Ragdoll3D>(f.owner).expect("it").active = true;
    ragdolls.update(&mut f.world, delta);

    let velocity = |joint| {
        let part = part_of(&f.world, joint);
        *f.world.get::<RigidBody3D>(part).expect("a body")
    };
    let hips = velocity(f.hips);
    assert!(
        (hips.velocity - Vec3::new(5.0, 0.0, 0.0)).length() < 1e-3,
        "{hips:?}"
    );
    assert!(hips.angular_velocity.length() < 1e-4);
    let shin = velocity(f.shin);
    assert!(
        (shin.angular_velocity - Vec3::new(0.6, 0.0, 0.0)).length() < 1e-3,
        "{shin:?}"
    );
    // Its centre, 0.21 m down the shin, swings forward as well as along.
    let swing = Vec3::new(0.6, 0.0, 0.0).cross(Vec3::new(0.0, -0.21, 0.0));
    assert!(
        (shin.velocity - Vec3::new(5.0, 0.0, 0.0) - swing).length() < 1e-2,
        "{shin:?}"
    );
}

#[test]
fn a_ragdoll_switched_on_with_no_frame_before_starts_at_rest() {
    let mut f = figure();
    let mut on = ragdoll();
    on.active = true;
    f.world.insert(f.owner, on);
    Ragdolls3D::new().update(&mut f.world, 1.0 / 60.0);

    assert_eq!(parts(&f.world).len(), 4);
    for (entity, _) in parts(&f.world) {
        let body = f.world.get::<RigidBody3D>(entity).expect("a body");
        assert_eq!(
            (body.velocity, body.angular_velocity),
            (Vec3::ZERO, Vec3::ZERO)
        );
    }
}
