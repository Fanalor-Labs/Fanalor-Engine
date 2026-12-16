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
    ragdolls.update(&mut f.world, delta, &crate::ik3d::Ik3D::new());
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
    ragdolls.update(&mut f.world, delta, &crate::ik3d::Ik3D::new());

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
    Ragdolls3D::new().update(&mut f.world, 1.0 / 60.0, &crate::ik3d::Ik3D::new());

    assert_eq!(parts(&f.world).len(), 4);
    for (entity, _) in parts(&f.world) {
        let body = f.world.get::<RigidBody3D>(entity).expect("a body");
        assert_eq!(
            (body.velocity, body.angular_velocity),
            (Vec3::ZERO, Vec3::ZERO)
        );
    }
}

#[test]
fn a_ragdoll_whose_joints_jumped_faster_than_its_cap_starts_at_rest() {
    let delta = 1.0 / 60.0;
    // The figure moved 2 m in a frame (120 m/s): a teleport under the
    // default cap of 50 m/s, a run under one of 200.
    let start_after_a_jump = |cap: f32| {
        let mut f = figure();
        let mut on = ragdoll();
        on.max_start_speed = cap;
        f.world.insert(f.owner, on);
        let mut ragdolls = Ragdolls3D::new();
        ragdolls.update(&mut f.world, delta, &crate::ik3d::Ik3D::new());
        f.world
            .get_mut::<Transform3D>(f.owner)
            .expect("a transform")
            .translation
            .x += 2.0;
        f.world.get_mut::<Ragdoll3D>(f.owner).expect("it").active = true;
        ragdolls.update(&mut f.world, delta, &crate::ik3d::Ik3D::new());
        let hips = part_of(&f.world, f.hips);
        f.world.get::<RigidBody3D>(hips).expect("a body").velocity
    };
    assert_eq!(Ragdoll3D::default().max_start_speed, 50.0);
    assert_eq!(start_after_a_jump(50.0), Vec3::ZERO, "a teleport");
    let run = start_after_a_jump(200.0);
    assert!((run - Vec3::new(120.0, 0.0, 0.0)).length() < 1e-2, "{run}");
}

#[test]
fn a_joint_ik_turned_last_frame_is_given_back_its_clip_pose_on_release() {
    let mut f = figure();
    f.world.insert(f.owner, ragdoll());
    spawn_joint(
        &mut f.world,
        "Target",
        Some(f.owner),
        Vec3::new(1.0, 1.4, 1.0),
    );
    f.world.insert(
        f.chest,
        crate::LookAt3D {
            target: "Target".to_owned(),
            root: 3,
            ..crate::LookAt3D::default()
        },
    );
    let clip = *f.world.get::<Transform3D>(f.chest).expect("a transform");
    let mut ik = crate::ik3d::Ik3D::new();
    ik.apply(&mut f.world);
    let turned = *f.world.get::<Transform3D>(f.chest).expect("a transform");
    assert!(
        turned.rotation.angle_between(clip.rotation) > 0.1,
        "IK turned it"
    );
    let aimed = drawn(&f.world, f.chest);

    f.world.get_mut::<Ragdoll3D>(f.owner).expect("it").active = true;
    Ragdolls3D::new().update(&mut f.world, 1.0 / 60.0, &ik);
    // The part starts where the joint was drawn, turned...
    let chest = drawn(&f.world, part_of(&f.world, f.chest));
    assert!(
        chest
            .rotation
            .angle_between(aimed.rotation * Quat::from_rotation_y(0.3))
            < 1e-3
    );
    // ...and keeps the clip's pose, not the bend, to give back.
    let part = f
        .world
        .get::<RagdollPart3D>(part_of(&f.world, f.chest))
        .copied();
    assert_eq!(part.map(|p| p.local), Some(clip));
    release(&mut f.world, |_, _| true);
    assert_eq!(f.world.get::<Transform3D>(f.chest), Some(&clip));
}
