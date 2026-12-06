//! A hinge and a ball joint resting on their limits: the load each
//! reports — the anchors' push included — and breaking past it.

use super::*;
use fanalor_physics3d::joint::breaking::load;
use fanalor_physics3d::JointBroken3D;

/// The rod's mass, its length, and the force gravity puts on its pivot.
const MASS: f32 = 10.0;
const LENGTH: f32 = 2.0;
const WEIGHT: f32 = MASS * 9.81;

/// A 10 kg, 2 m rod pivoted at one end on `kind`, to the world at
/// (0, 2, 0), turned `angle` about Z from lying along +X.
fn rod(scene: &mut Scene, kind: JointKind3D, angle: f32) -> Entity {
    let pivot = Vec3::new(0.0, 2.0, 0.0);
    let turn = Quat::from_rotation_z(angle);
    let rod = scene.body(
        pivot + turn * Vec3::X * (LENGTH / 2.0),
        Collider3D::cuboid(Vec3::new(LENGTH / 2.0, 0.05, 0.05)),
        MASS,
    );
    let mut placed = scene.transform(rod);
    placed.rotation = turn;
    scene.world.insert(rod, placed);
    scene.world.insert(
        rod,
        Joint3D {
            anchor_a: Vec3::new(-LENGTH / 2.0, 0.0, 0.0),
            anchor_b: pivot,
            kind,
            ..Joint3D::default()
        },
    );
    rod
}

/// A hinge about Z whose lower limit is `lower`: gravity holds the rod on
/// it.
fn hinge_on(lower: f32) -> JointKind3D {
    JointKind3D::Hinge {
        axis: Vec3::Z,
        limit: Some(AngleLimit {
            lower,
            upper: lower + 1.0,
        }),
        motor: None,
        spring: None,
    }
}

/// A ball joint whose cone about +X is `cone` wide: gravity swings the rod
/// down on to its edge.
fn ball_on(cone: f32) -> JointKind3D {
    JointKind3D::Ball {
        axis: Vec3::X,
        cone_limit: Some(cone),
        twist_limit: None,
    }
}

/// The force and the torque `rod`'s joint holds now.
fn load_of(scene: &Scene, rod: Entity) -> (f32, f32) {
    let joint = scene.world.get::<Joint3D>(rod).expect("the joint");
    let h = scene.physics.params().sub_step(DT);
    load(&joint.kind, &joint.impulses, h)
}

/// `measured` within 5 % of `expected`.
fn within(measured: f32, expected: f32) -> bool {
    (measured - expected).abs() < 0.05 * expected
}

#[test]
fn a_hinge_resting_on_its_limit_reports_the_whole_load() {
    for lower in [0.0_f32, -1.0] {
        let mut scene = Scene::sleepless();
        let rod = rod(&mut scene, hinge_on(lower), lower);
        scene.run(1.0);
        let (force, torque) = load_of(&scene, rod);
        let lever = WEIGHT * lower.cos() * LENGTH / 2.0;
        assert!(
            within(force, WEIGHT),
            "at {lower} rad the hinge holds {force} N of {WEIGHT}"
        );
        assert!(
            within(torque, lever),
            "at {lower} rad the limit holds {torque} N·m of {lever}"
        );
    }
}

#[test]
fn a_ball_resting_on_its_cone_reports_the_whole_load() {
    let cone = 0.5_f32;
    let mut scene = Scene::sleepless();
    let rod = rod(&mut scene, ball_on(cone), -cone);
    scene.run(1.0);
    let (force, torque) = load_of(&scene, rod);
    let lever = WEIGHT * cone.cos() * LENGTH / 2.0;
    assert!(
        within(force, WEIGHT),
        "the ball holds {force} N of {WEIGHT}"
    );
    assert!(
        within(torque, lever),
        "the cone holds {torque} N·m of {lever}"
    );
}

/// The breaks of a rod settled on `kind`'s limit at `angle` and then
/// given a `break_force` of `threshold`, over a second.
fn breaks(kind: JointKind3D, angle: f32, threshold: f32) -> (Entity, Scene, Vec<JointBroken3D>) {
    let mut scene = Scene::sleepless();
    let rod = rod(&mut scene, kind, angle);
    scene.run(1.0);
    scene
        .world
        .get_mut::<Joint3D>(rod)
        .expect("the joint")
        .break_force = Some(threshold);
    let mut broken = Vec::new();
    for _ in 0..60 {
        scene.step();
        broken.extend_from_slice(scene.physics.broken_joints());
    }
    (rod, scene, broken)
}

#[test]
fn a_hinge_or_a_ball_on_its_limit_breaks_past_its_force_once() {
    for (name, kind, angle) in [
        ("hinge", hinge_on(0.0), 0.0),
        ("hinge", hinge_on(-1.0), -1.0),
        ("ball", ball_on(0.5), -0.5),
    ] {
        // 98.1 N against 90 N: a reading short by a tenth holds.
        let (heavy, scene, broken) = breaks(kind, angle, 0.92 * WEIGHT);
        assert_eq!(broken.len(), 1, "the {name} at {angle}: {broken:?}");
        assert_eq!(broken[0].entity, heavy);
        assert!(
            within(broken[0].force, WEIGHT),
            "the {name} at {angle} broke under {} N",
            broken[0].force
        );
        assert!(scene.world.get::<Joint3D>(heavy).is_none(), "removed");

        let (light, scene, broken) = breaks(kind, angle, 1.1 * WEIGHT);
        assert!(broken.is_empty(), "the {name} at {angle} broke: {broken:?}");
        assert!(scene.world.get::<Joint3D>(light).is_some());
    }
}
