//! The drive — each joint drawn where its part is — and the release: the
//! parts gone, the joints given back what they had.

use super::*;

/// Moves `part` to `to`, as a step would.
fn put(world: &mut World, part: Entity, to: Transform3D) {
    *world.get_mut::<Transform3D>(part).expect("a transform") = to;
}

#[test]
fn each_driven_joint_is_drawn_where_its_part_is_and_the_rest_follow() {
    let mut f = figure();
    f.world.insert(f.owner, ragdoll());
    spawn(&mut f.world, f.owner).expect("spawns");
    let spine_local = *f.world.get::<Transform3D>(f.spine).expect("a transform");
    // The body fallen: every part thrown somewhere else, turned.
    for (n, (part, _)) in parts(&f.world).into_iter().enumerate() {
        let k = n as f32;
        let to = Transform3D::from_translation(Vec3::new(k, 0.3 * k, -k)).with_rotation(
            Quat::from_euler(fanalor_render::glam::EulerRot::XYZ, 0.4 * k, -0.2, 0.1 * k),
        );
        put(&mut f.world, part, to);
    }
    drive(&mut f.world);

    for (entity, part) in parts(&f.world) {
        let want = part.joint_pose(&drawn(&f.world, entity));
        let got = drawn(&f.world, part.joint);
        assert!((got.translation - want.translation).length() < 1e-5);
        assert!(got.rotation.angle_between(want.rotation) < 1e-4);
    }
    // `Spine`, between the hips and the chest, keeps its pose under the
    // hips; the foot follows the shin.
    assert_eq!(
        f.world.get::<Transform3D>(f.spine),
        Some(&spine_local),
        "not driven"
    );
    let shin = drawn(&f.world, f.shin);
    let foot = drawn(&f.world, f.foot).translation;
    assert!((foot - shin.matrix().transform_point3(Vec3::new(0.0, -0.42, 0.0))).length() < 1e-5);
}

#[test]
fn a_released_ragdoll_leaves_no_part_and_its_joints_as_they_were() {
    let mut f = figure();
    f.world.insert(f.owner, ragdoll());
    let before = f.world.entity_count();
    let shin_local = *f.world.get::<Transform3D>(f.shin).expect("a transform");
    spawn(&mut f.world, f.owner).expect("spawns");
    let shin_part = part_of(&f.world, f.shin);
    put(
        &mut f.world,
        shin_part,
        Transform3D::from_translation(Vec3::new(0.3, 0.1, 0.0)),
    );
    drive(&mut f.world);
    assert_ne!(f.world.get::<Transform3D>(f.shin), Some(&shin_local));

    let gone = release(&mut f.world, |_, owner| owner == f.owner);
    assert_eq!(gone, 4);
    assert_eq!(f.world.entity_count(), before);
    assert_eq!(f.world.get::<Transform3D>(f.shin), Some(&shin_local));
}

#[test]
fn the_frames_turn_spawns_releases_and_forgets_a_despawned_owner() {
    let mut f = figure();
    f.world.insert(f.owner, ragdoll());
    let start = f.world.entity_count();
    let mut ragdolls = Ragdolls3D::new();
    let set = |world: &mut World, on: bool| {
        world.get_mut::<Ragdoll3D>(f.owner).expect("it").active = on;
    };
    for cycle in 0..100 {
        set(&mut f.world, true);
        ragdolls.update(&mut f.world, 0.01, &crate::ik3d::Ik3D::new());
        assert_eq!(parts(&f.world).len(), 4, "cycle {cycle}: on");
        // Asked again while on: the same parts, none more.
        ragdolls.update(&mut f.world, 0.01, &crate::ik3d::Ik3D::new());
        assert_eq!(parts(&f.world).len(), 4, "cycle {cycle}: kept");
        set(&mut f.world, false);
        ragdolls.update(&mut f.world, 0.01, &crate::ik3d::Ik3D::new());
        assert_eq!(parts(&f.world).len(), 0, "cycle {cycle}: off");
    }
    assert_eq!(f.world.entity_count(), start);

    // The owner despawned while falling: its parts go at the next turn.
    set(&mut f.world, true);
    ragdolls.update(&mut f.world, 0.01, &crate::ik3d::Ik3D::new());
    crate::hierarchy::despawn_recursive(&mut f.world, f.owner);
    ragdolls.update(&mut f.world, 0.01, &crate::ik3d::Ik3D::new());
    assert_eq!(parts(&f.world).len(), 0);
    assert_eq!(f.world.entity_count(), 0);
    drive(&mut f.world);
}

#[test]
fn a_ragdoll_that_loses_its_component_lets_its_parts_go() {
    let mut f = figure();
    let mut on = ragdoll();
    on.active = true;
    f.world.insert(f.owner, on);
    let mut ragdolls = Ragdolls3D::new();
    ragdolls.update(&mut f.world, 0.01, &crate::ik3d::Ik3D::new());
    assert_eq!(parts(&f.world).len(), 4);
    f.world.remove::<Ragdoll3D>(f.owner);
    ragdolls.update(&mut f.world, 0.01, &crate::ik3d::Ik3D::new());
    assert_eq!(parts(&f.world).len(), 0);
}

#[test]
fn a_ragdoll_one_of_whose_joints_goes_lets_every_part_go_and_stays_down() {
    let mut f = figure();
    let mut on = ragdoll();
    on.active = true;
    f.world.insert(f.owner, on);
    let thigh_local = *f.world.get::<Transform3D>(f.thigh).expect("a transform");
    let start = f.world.entity_count();
    let mut ragdolls = Ragdolls3D::new();
    ragdolls.update(&mut f.world, 0.01, &crate::ik3d::Ik3D::new());
    assert_eq!(parts(&f.world).len(), 4);
    let thigh_part = part_of(&f.world, f.thigh);
    put(
        &mut f.world,
        thigh_part,
        Transform3D::from_translation(Vec3::new(1.0, 0.2, 0.0)),
    );
    drive(&mut f.world);

    // The game cuts off the shin (and the foot under it) mid-fall: no part
    // is left driving a joint that is not there, the hips' and the chest's
    // neither, and the thigh is given back its pose.
    crate::hierarchy::despawn_recursive(&mut f.world, f.shin);
    let why = RagdollProblem3D::NoJoint { bone: 0 };
    for _ in 0..3 {
        ragdolls.update(&mut f.world, 0.01, &crate::ik3d::Ik3D::new());
        assert_eq!(parts(&f.world).len(), 0, "the shin's bone has no joint");
        // Logged the first time, and kept as said while it lasts.
        assert_eq!(ragdolls.said(), vec![(f.owner, why)]);
        drive(&mut f.world);
    }
    assert_eq!(f.world.entity_count(), start - 2);
    assert_eq!(f.world.get::<Transform3D>(f.thigh), Some(&thigh_local));
    assert_eq!(problem(&f.world, f.owner), Some(why));

    // A bone list without it falls again, whole.
    f.world
        .get_mut::<Ragdoll3D>(f.owner)
        .expect("it")
        .bones
        .remove(0);
    ragdolls.update(&mut f.world, 0.01, &crate::ik3d::Ik3D::new());
    assert_eq!(parts(&f.world).len(), 3);
    assert_eq!(ragdolls.said(), Vec::new(), "forgotten once gone");
}

#[test]
fn a_ragdoll_that_cannot_fall_says_why_only_once_it_is_switched_on() {
    let mut f = figure();
    let mut broken = ragdoll();
    broken.bones[0].joint = "Hips/NoSuchJoint".to_owned();
    f.world.insert(f.owner, broken);
    let mut ragdolls = Ragdolls3D::new();
    for _ in 0..3 {
        ragdolls.update(&mut f.world, 0.01, &crate::ik3d::Ik3D::new());
    }
    assert_eq!(ragdolls.said(), Vec::new(), "off: not asked to fall");
    f.world.get_mut::<Ragdoll3D>(f.owner).expect("it").active = true;
    for _ in 0..3 {
        ragdolls.update(&mut f.world, 0.01, &crate::ik3d::Ik3D::new());
        let why = RagdollProblem3D::NoJoint { bone: 0 };
        assert_eq!(ragdolls.said(), vec![(f.owner, why)], "on: said");
    }
    assert_eq!(parts(&f.world).len(), 0);
}
