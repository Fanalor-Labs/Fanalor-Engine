//! A revolute joint resting on its limit: the load it reports and breaking
//! past it — the 3D hinge's case (stage 153 review), where a limit that
//! also pushes the anchors read short. In 2D the limit only turns, so the
//! anchors carry the whole force.

mod common;

use common::*;
use fanalor_ecs::{Entity, World};
use fanalor_physics2d::solver::joint::breaking::load;
use fanalor_physics2d::{JointBroken2D, PhysicsWorld2D};
use fanalor_render::glam::Vec2;
use fanalor_scene::{AngleLimit, Joint2D, JointKind2D, RigidBody2D, SceneId};

/// The rod's mass, its length, and the force gravity puts on its pivot.
const MASS: f32 = 10.0;
const LENGTH: f32 = 2.0;
const WEIGHT: f32 = MASS * 10.0;

/// A 10 kg, 2 m rod pivoted at one end on a revolute to the world at the
/// origin, turned `lower` from lying along +X and resting there on its
/// lower limit.
fn rod(world: &mut World, lower: f32) -> Entity {
    let centre = Vec2::from_angle(lower) * (LENGTH / 2.0);
    let half = Vec2::new(LENGTH / 2.0, 0.05);
    let rod = spawn_turned_box(world, centre, half, Some(MASS), lower);
    world.insert(rod, SceneId::new());
    world.insert(
        rod,
        Joint2D {
            anchor_a: Vec2::new(-LENGTH / 2.0, 0.0),
            anchor_b: Vec2::ZERO,
            kind: JointKind2D::Revolute {
                reference_angle: 0.0,
                limit: Some(AngleLimit {
                    lower,
                    upper: lower + 1.0,
                }),
                motor: None,
                spring: None,
            },
            ..Joint2D::default()
        },
    );
    rod
}

/// `measured` within 5 % of `expected`.
fn within(measured: f32, expected: f32) -> bool {
    (measured - expected).abs() < 0.05 * expected
}

#[test]
fn a_revolute_resting_on_its_limit_reports_the_whole_load() {
    for lower in [0.0_f32, -1.0] {
        let mut physics = PhysicsWorld2D::new();
        let mut world = World::new();
        let rod = rod(&mut world, lower);
        for _ in 0..60 {
            physics.step_once(&mut world, G);
        }
        let joint = world.get::<Joint2D>(rod).expect("the joint");
        let h = physics.params().sub_step(physics.step());
        let (force, torque) = load(&joint.kind, &joint.impulses, h);
        let lever = WEIGHT * lower.cos() * LENGTH / 2.0;
        assert!(
            within(force, WEIGHT),
            "at {lower} rad the joint holds {force} N of {WEIGHT}"
        );
        // Counter-clockwise on the rod: the limit holds it up.
        assert!(
            within(torque, lever),
            "at {lower} rad the limit holds {torque} N·m of {lever}"
        );
    }
}

/// The breaks of a rod settled on its limit at `lower` and then given a
/// `break_force` of `threshold`, over a second.
fn breaks(lower: f32, threshold: f32) -> (Entity, World, Vec<JointBroken2D>) {
    let mut physics = PhysicsWorld2D::new();
    let mut world = World::new();
    let rod = rod(&mut world, lower);
    for _ in 0..60 {
        physics.step_once(&mut world, G);
    }
    world
        .get_mut::<Joint2D>(rod)
        .expect("the joint")
        .break_force = Some(threshold);
    let mut broken = Vec::new();
    for _ in 0..60 {
        physics.step_once(&mut world, G);
        broken.extend_from_slice(physics.broken_joints());
    }
    (rod, world, broken)
}

#[test]
fn a_revolute_on_its_limit_breaks_past_its_force_once() {
    for lower in [0.0_f32, -1.0] {
        // 100 N against 92 N: a reading short by a tenth holds.
        let (heavy, world, broken) = breaks(lower, 0.92 * WEIGHT);
        assert_eq!(broken.len(), 1, "at {lower}: {broken:?}");
        assert_eq!(broken[0].entity, heavy);
        assert!(
            within(broken[0].force, WEIGHT),
            "at {lower} it broke under {} N",
            broken[0].force
        );
        assert!(world.get::<Joint2D>(heavy).is_none(), "removed");

        let (light, world, broken) = breaks(lower, 1.1 * WEIGHT);
        assert!(broken.is_empty(), "at {lower} it broke: {broken:?}");
        assert!(world.get::<Joint2D>(light).is_some());
    }
}

#[test]
fn with_warm_starting_off_a_revolute_on_its_limit_holds_and_pushes() {
    // How far a rod given `spin` up off its limit rises in a step: with
    // the limit, and with the joint free.
    let rise = |warm: bool, limit: bool| {
        let mut physics = PhysicsWorld2D::new();
        physics.params_mut().warm_starting = warm;
        // Awake: asleep, nothing is solved, and with warm starting off
        // nothing is carried either.
        physics.params_mut().sleep.enabled = false;
        let mut world = World::new();
        let rod = rod(&mut world, 0.0);
        if limit {
            for _ in 0..60 {
                physics.step_once(&mut world, G);
            }
            let angle = rotation(&world, rod);
            assert!(
                angle.abs() < 1f32.to_radians(),
                "warm {warm}: it sank to {angle} rad"
            );
            let joint = world.get::<Joint2D>(rod).expect("the joint");
            let h = physics.params().sub_step(physics.step());
            let (force, torque) = load(&joint.kind, &joint.impulses, h);
            let lever = WEIGHT * LENGTH / 2.0;
            // Without warm starting each step starts from nothing, and its
            // last sub-step still carries some of the catch.
            let tolerance = if warm { 0.05 } else { 0.2 };
            assert!(
                (force - WEIGHT).abs() < tolerance * WEIGHT,
                "warm {warm}: it holds {force} N of {WEIGHT}"
            );
            assert!(
                (torque - lever).abs() < tolerance * lever,
                "warm {warm}: it holds {torque} N·m of {lever}"
            );
        } else {
            world.get_mut::<Joint2D>(rod).expect("the joint").kind = JointKind2D::default();
        }
        let start = rotation(&world, rod);
        let spin = 3.0;
        let body = world.get_mut::<RigidBody2D>(rod).expect("the body");
        body.angular_velocity = spin;
        body.velocity = Vec2::Y * spin * LENGTH / 2.0;
        physics.step_once(&mut world, G);
        rotation(&world, rod) - start
    };
    let free = rise(true, false);
    for warm in [true, false] {
        let lifted = rise(warm, true);
        assert!(
            (lifted - free).abs() < 0.05 * free,
            "warm starting {warm}: the limit held it back, {lifted} rad of {free}"
        );
    }
}
