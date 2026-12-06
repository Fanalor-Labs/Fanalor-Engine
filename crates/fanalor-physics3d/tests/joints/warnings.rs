//! A joint the step cannot solve as it is joins nothing, and says why
//! once, however many steps it lasts — and a number in its kind that is
//! not one never reaches the body.

use super::*;
use fanalor_physics3d::usable::Unusable;
use fanalor_scene::{RestSpring, Transform3D};

/// A ball at (0, 2, 0) on `joint`, stepped a second: the joint's warnings,
/// and whether the ball is still all numbers.
fn stepped(joint: impl FnOnce(&Scene, Entity) -> Joint3D) -> (Scene, Entity) {
    let mut scene = Scene::sleepless();
    let ball = scene.body(Vec3::new(0.0, 2.0, 0.0), Collider3D::sphere(0.2), 1.0);
    let joint = joint(&scene, ball);
    scene.world.insert(ball, joint);
    scene.run(1.0);
    (scene, ball)
}

/// Asserts `owner`'s joint was refused for `why`, said once in all.
fn said_once(scene: &Scene, owner: Entity, why: Unusable, case: &str) {
    let warnings = scene.physics.warnings();
    assert_eq!(warnings.about(owner, Joint3D::NAME), Some(why), "{case}");
    assert_eq!(warnings.told(), 1, "{case}: said once in sixty steps");
}

/// Asserts `ball` is still numbers, and fell: its joint held nothing.
fn fell_whole(scene: &Scene, ball: Entity, case: &str) {
    let body = scene
        .world
        .get::<fanalor_scene::RigidBody3D>(ball)
        .expect("a body");
    let pose = scene.transform(ball);
    assert!(
        body.velocity.is_finite()
            && body.angular_velocity.is_finite()
            && pose.translation.is_finite()
            && pose.rotation.is_finite(),
        "{case}: the ball is NaN: {body:?} {pose:?}"
    );
    assert!(pose.translation.y < 0.0, "{case}: it was held at {pose:?}");
}

/// A hinge about Z with `spring` and `limit`, to the world at the ball.
fn hinge(spring: Option<RestSpring>, limit: Option<AngleLimit>) -> JointKind3D {
    JointKind3D::Hinge {
        axis: Vec3::Z,
        limit,
        motor: None,
        spring,
    }
}

#[test]
fn a_joint_with_an_end_it_cannot_find_says_so_once() {
    let (scene, ball) = stepped(|_, _| Joint3D {
        b: Some(SceneId::new()),
        ..Joint3D::default()
    });
    said_once(&scene, ball, Unusable::MissingBody, "a missing body");
    fell_whole(&scene, ball, "a missing body");

    let (scene, ball) = stepped(|scene, ball| Joint3D {
        b: Some(id(scene, ball)),
        ..Joint3D::default()
    });
    said_once(&scene, ball, Unusable::SameBody, "one body twice");

    // On an entity that is no body, joining itself to the world.
    let mut scene = Scene::sleepless();
    let marker = scene.spawn(Transform3D::default());
    scene.world.insert(marker, Joint3D::default());
    scene.run(1.0);
    said_once(&scene, marker, Unusable::NotABody, "not a body");
}

#[test]
fn a_joint_with_a_broken_axis_or_anchor_says_so_once() {
    for (case, axis) in [("a zero axis", Vec3::ZERO), ("a NaN axis", Vec3::NAN)] {
        let (scene, ball) = stepped(|_, _| Joint3D {
            anchor_b: Vec3::new(0.0, 2.0, 0.0),
            kind: JointKind3D::hinge(axis),
            ..Joint3D::default()
        });
        said_once(&scene, ball, Unusable::NoAxis, case);
        fell_whole(&scene, ball, case);
    }
    let (scene, ball) = stepped(|_, _| Joint3D {
        anchor_a: Vec3::new(f32::NAN, 0.0, 0.0),
        anchor_b: Vec3::new(0.0, 2.0, 0.0),
        ..Joint3D::default()
    });
    said_once(&scene, ball, Unusable::Anchors, "a NaN anchor");
    let (scene, ball) = stepped(|_, _| Joint3D {
        anchor_b: Vec3::new(0.0, 2.0, 0.0),
        reference: Quat::from_xyzw(f32::INFINITY, 0.0, 0.0, 1.0),
        ..Joint3D::default()
    });
    said_once(&scene, ball, Unusable::Anchors, "an infinite reference");
}

#[test]
fn a_kind_with_a_number_that_is_not_one_says_so_and_never_nans_the_body() {
    let sprung = |rest: f32| RestSpring {
        rest,
        ..RestSpring::default()
    };
    let cases = [
        ("a NaN hinge rest", hinge(Some(sprung(f32::NAN)), None)),
        (
            "an infinite hinge limit",
            hinge(
                None,
                Some(AngleLimit {
                    lower: f32::NEG_INFINITY,
                    upper: 0.0,
                }),
            ),
        ),
        (
            "a NaN slider rest",
            JointKind3D::Prismatic {
                axis: Vec3::Y,
                limit: None,
                motor: None,
                spring: Some(sprung(f32::NAN)),
            },
        ),
        (
            "a NaN slider limit",
            JointKind3D::Prismatic {
                axis: Vec3::Y,
                limit: Some(TranslationLimit {
                    lower: f32::NAN,
                    upper: 1.0,
                }),
                motor: None,
                spring: None,
            },
        ),
        (
            "a NaN cone",
            JointKind3D::Ball {
                axis: Vec3::NEG_Y,
                cone_limit: Some(f32::NAN),
                twist_limit: None,
            },
        ),
        (
            "a NaN rope",
            JointKind3D::Distance {
                min: 0.0,
                max: f32::NAN,
                spring: None,
            },
        ),
        (
            "a NaN mouse pull",
            JointKind3D::Mouse {
                max_force: 100.0,
                hertz: f32::NAN,
                damping_ratio: 0.7,
            },
        ),
    ];
    for (case, kind) in cases {
        let (scene, ball) = stepped(|_, _| Joint3D {
            anchor_b: Vec3::new(0.0, 2.0, 0.0),
            kind,
            ..Joint3D::default()
        });
        said_once(&scene, ball, Unusable::KindNotFinite, case);
        fell_whole(&scene, ball, case);
    }
}
