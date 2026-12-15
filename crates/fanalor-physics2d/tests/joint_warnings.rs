//! A joint the step cannot solve as it is joins nothing, and says why
//! once, however many steps it lasts — and a number in its kind that is
//! not one never reaches the body. 3D's case (stage 153 review), in 2D.

mod common;

use common::*;
use fanalor_ecs::{Entity, World};
use fanalor_physics2d::solver::joint::Refused;
use fanalor_physics2d::PhysicsWorld2D;
use fanalor_render::glam::Vec2;
use fanalor_scene::{
    AngleLimit, Collider2D, Joint2D, JointKind2D, RestSpring, RigidBody2D, SceneId, Spring,
    Transform2D, TranslationLimit,
};

/// A ball at (0, 2) on `joint`, stepped a second.
fn stepped(joint: impl FnOnce(&World, Entity) -> Joint2D) -> (PhysicsWorld2D, World, Entity) {
    let mut physics = PhysicsWorld2D::new();
    physics.params_mut().sleep.enabled = false;
    let mut world = World::new();
    let ball = world.spawn();
    world.insert(ball, SceneId::new());
    world.insert(ball, Transform2D::from_translation(Vec2::new(0.0, 2.0)));
    world.insert(ball, Collider2D::Circle { radius: 0.2 });
    world.insert(ball, RigidBody2D::new_dynamic(1.0));
    let joint = joint(&world, ball);
    world.insert(ball, joint);
    for _ in 0..60 {
        physics.step_once(&mut world, G);
    }
    (physics, world, ball)
}

/// Asserts `owner`'s joint was refused for `why`, said once in all.
fn said_once(physics: &PhysicsWorld2D, owner: Entity, why: Refused, case: &str) {
    let warnings = physics.joint_warnings();
    assert_eq!(warnings.about(owner), Some(why), "{case}");
    assert_eq!(warnings.told(), 1, "{case}: said once in sixty steps");
}

/// Asserts `ball` is still numbers, and fell: its joint held nothing.
fn fell_whole(world: &World, ball: Entity, case: &str) {
    let body = world.get::<RigidBody2D>(ball).expect("a body");
    let at = translation(world, ball);
    let turned = rotation(world, ball);
    assert!(
        body.velocity.is_finite()
            && body.angular_velocity.is_finite()
            && at.is_finite()
            && turned.is_finite(),
        "{case}: the ball is NaN: {body:?} at {at}, turned {turned}"
    );
    assert!(at.y < 0.0, "{case}: it was held at {at}");
}

fn held(kind: JointKind2D) -> impl FnOnce(&World, Entity) -> Joint2D {
    move |_, _| Joint2D {
        anchor_b: Vec2::new(0.0, 2.0),
        kind,
        ..Joint2D::default()
    }
}

#[test]
fn a_joint_with_an_end_it_cannot_find_says_so_once() {
    let (physics, world, ball) = stepped(|_, _| Joint2D {
        b: Some(SceneId::new()),
        ..Joint2D::default()
    });
    said_once(&physics, ball, Refused::MissingBody, "a missing body");
    fell_whole(&world, ball, "a missing body");

    let (physics, _, ball) = stepped(|world, ball| Joint2D {
        b: world.get::<SceneId>(ball).copied(),
        ..Joint2D::default()
    });
    said_once(&physics, ball, Refused::SameBody, "one body twice");

    // On an entity that is no body, joining itself to the world.
    let mut physics = PhysicsWorld2D::new();
    let mut world = World::new();
    let marker = world.spawn();
    world.insert(marker, SceneId::new());
    world.insert(marker, Transform2D::default());
    world.insert(marker, Joint2D::default());
    for _ in 0..60 {
        physics.step_once(&mut world, G);
    }
    said_once(&physics, marker, Refused::NotABody, "not a body");
}

#[test]
fn a_joint_with_a_broken_axis_or_anchor_says_so_once() {
    for (case, axis) in [("a zero axis", Vec2::ZERO), ("a NaN axis", Vec2::NAN)] {
        let (physics, world, ball) = stepped(held(JointKind2D::prismatic(axis)));
        said_once(&physics, ball, Refused::NoAxis, case);
        fell_whole(&world, ball, case);
    }
    let (physics, world, ball) = stepped(|_, _| Joint2D {
        anchor_a: Vec2::new(f32::NAN, 0.0),
        anchor_b: Vec2::new(0.0, 2.0),
        ..Joint2D::default()
    });
    said_once(&physics, ball, Refused::Anchors, "a NaN anchor");
    fell_whole(&world, ball, "a NaN anchor");
}

#[test]
fn a_kind_with_a_number_that_is_not_one_says_so_and_never_nans_the_body() {
    let sprung = |rest: f32| RestSpring {
        rest,
        ..RestSpring::default()
    };
    let cases = [
        (
            "a NaN revolute rest",
            JointKind2D::Revolute {
                reference_angle: 0.0,
                limit: None,
                motor: None,
                spring: Some(sprung(f32::NAN)),
            },
        ),
        (
            "an infinite revolute limit",
            JointKind2D::Revolute {
                reference_angle: 0.0,
                limit: Some(AngleLimit {
                    lower: f32::NEG_INFINITY,
                    upper: 0.0,
                }),
                motor: None,
                spring: None,
            },
        ),
        (
            "a NaN weld reference",
            JointKind2D::Weld {
                reference_angle: f32::NAN,
            },
        ),
        (
            "a NaN slider rest",
            JointKind2D::Prismatic {
                axis: Vec2::Y,
                reference_angle: 0.0,
                limit: None,
                motor: None,
                spring: Some(sprung(f32::NAN)),
            },
        ),
        (
            "a NaN wheel limit",
            JointKind2D::Wheel {
                axis: Vec2::Y,
                spring: None,
                limit: Some(TranslationLimit {
                    lower: f32::NAN,
                    upper: 1.0,
                }),
                motor: None,
            },
        ),
        (
            "a NaN rod",
            JointKind2D::Distance {
                length: f32::NAN,
                min: 0.0,
                max: 1.0,
                spring: None,
            },
        ),
        (
            "an infinite spring",
            JointKind2D::Distance {
                length: 1.0,
                min: 0.0,
                max: 1.0,
                spring: Some(Spring {
                    hertz: f32::INFINITY,
                    damping_ratio: 1.0,
                }),
            },
        ),
        (
            "a NaN mouse pull",
            JointKind2D::Mouse {
                max_force: 100.0,
                hertz: f32::NAN,
                damping_ratio: 0.7,
            },
        ),
    ];
    for (case, kind) in cases {
        let (physics, world, ball) = stepped(held(kind));
        said_once(&physics, ball, Refused::KindNotFinite, case);
        fell_whole(&world, ball, case);
    }
}
