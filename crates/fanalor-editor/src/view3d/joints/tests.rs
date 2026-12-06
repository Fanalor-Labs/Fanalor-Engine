use fanalor_scene::{AngleLimit, SceneId, TranslationLimit};

use super::*;

fn body(world: &mut World, at: Vec3) -> (Entity, SceneId) {
    let e = world.spawn();
    let id = SceneId::new();
    world.insert(e, id);
    world.insert(e, Transform3D::from_translation(at));
    (e, id)
}

fn touches(segments: &[Segment3D], point: Vec3) -> bool {
    segments
        .iter()
        .any(|(a, b, _)| a.distance(point) < 1e-4 || b.distance(point) < 1e-4)
}

#[test]
fn nothing_is_drawn_without_a_joint_or_with_its_body_gone() {
    let mut world = World::new();
    let (door, _) = body(&mut world, Vec3::ZERO);
    assert!(segments(&world, door).is_empty());
    world.insert(
        door,
        Joint3D {
            b: Some(SceneId::new()),
            ..Joint3D::default()
        },
    );
    assert!(segments(&world, door).is_empty(), "b names nothing");
}

#[test]
fn the_anchors_and_the_link_between_them_are_drawn_where_the_bodies_stand() {
    let mut world = World::new();
    let (bob, _) = body(&mut world, Vec3::new(0.0, -2.0, 0.0));
    let (frame, id) = body(&mut world, Vec3::new(1.0, 0.0, 0.0));
    world.insert(
        bob,
        Joint3D {
            b: Some(id),
            anchor_a: Vec3::new(0.0, 1.0, 0.0),
            anchor_b: Vec3::new(-1.0, 0.0, 0.0),
            ..Joint3D::default()
        },
    );
    let lines = segments(&world, bob);
    let (pa, pb) = (Vec3::new(0.0, -1.0, 0.0), Vec3::ZERO);
    assert!(lines.contains(&(pa, pb, JOINT)), "the link");
    assert!(touches(&lines, pa + Vec3::X * MARK) && touches(&lines, pb + Vec3::Z * MARK));
    // Moved in play, the gizmo follows.
    world
        .get_mut::<Transform3D>(frame)
        .expect("b")
        .translation
        .x = 3.0;
    assert!(segments(&world, bob).contains(&(pa, Vec3::new(2.0, 0.0, 0.0), JOINT)));
}

#[test]
fn a_hinge_draws_its_axis_its_limits_and_the_angle_it_stands_at() {
    let mut world = World::new();
    let (door, _) = body(&mut world, Vec3::ZERO);
    let quarter = std::f32::consts::FRAC_PI_2;
    world.insert(
        door,
        Joint3D {
            kind: JointKind3D::Hinge {
                axis: Vec3::Y,
                limit: Some(AngleLimit {
                    lower: 0.0,
                    upper: quarter,
                }),
                motor: None,
                spring: None,
            },
            ..Joint3D::default()
        },
    );
    let zero = perpendicular(Vec3::Y);
    let lines = segments(&world, door);
    assert!(
        lines.contains(&(-Vec3::Y * REACH, Vec3::Y * REACH, JOINT)),
        "the axis"
    );
    assert!(
        lines.contains(&(Vec3::ZERO, zero * REACH, JOINT)),
        "stands at zero"
    );
    let upper = Quat::from_axis_angle(Vec3::Y, quarter) * zero * REACH;
    assert!(
        lines
            .iter()
            .any(|&(a, b, c)| a == Vec3::ZERO && b.distance(upper) < 1e-5 && c == LIMIT),
        "the upper limit's ray"
    );
    // Opened by a third of the way, the ray turns with it.
    world.get_mut::<Transform3D>(door).expect("door").rotation =
        Quat::from_rotation_y(quarter / 3.0);
    let now = Quat::from_axis_angle(Vec3::Y, quarter / 3.0) * zero * REACH;
    assert!(segments(&world, door)
        .iter()
        .any(|&(a, b, c)| a == Vec3::ZERO && b.distance(now) < 1e-5 && c == JOINT));
}

#[test]
fn a_slider_marks_its_travel_and_a_ball_its_cone() {
    let mut world = World::new();
    let (lift, _) = body(&mut world, Vec3::ZERO);
    world.insert(
        lift,
        Joint3D {
            kind: JointKind3D::Prismatic {
                axis: Vec3::Y,
                limit: Some(TranslationLimit {
                    lower: -1.0,
                    upper: 2.0,
                }),
                motor: None,
                spring: None,
            },
            ..Joint3D::default()
        },
    );
    let lines = segments(&world, lift);
    assert!(
        lines.contains(&(Vec3::NEG_Y, Vec3::Y * 2.0, LIMIT)),
        "the travel"
    );

    let (bob, _) = body(&mut world, Vec3::ZERO);
    world.insert(
        bob,
        Joint3D {
            kind: JointKind3D::Ball {
                axis: Vec3::NEG_Y,
                cone_limit: Some(std::f32::consts::FRAC_PI_4),
                twist_limit: None,
            },
            ..Joint3D::default()
        },
    );
    let lines = segments(&world, bob);
    // Every line of the cone reaches no further than REACH from the pivot,
    // and the rim is 45° off the axis.
    let rim: Vec<_> = lines.iter().filter(|(_, _, c)| *c == LIMIT).collect();
    assert!(!rim.is_empty());
    for (a, b, _) in rim {
        for p in [a, b] {
            assert!(p.length() <= REACH + 1e-4);
            if p.length() > REACH * 0.99 {
                let off = p.normalize().angle_between(Vec3::NEG_Y);
                assert!((off - std::f32::consts::FRAC_PI_4).abs() < 1e-3, "{off}");
            }
        }
    }
}

#[test]
fn a_distance_marks_its_shortest_and_longest() {
    let mut world = World::new();
    let (bob, _) = body(&mut world, Vec3::new(0.0, -1.5, 0.0));
    world.insert(
        bob,
        Joint3D {
            kind: JointKind3D::Distance {
                min: 1.0,
                max: 2.0,
                spring: None,
            },
            ..Joint3D::default()
        },
    );
    let lines = segments(&world, bob);
    for length in [1.0, 2.0] {
        let at = Vec3::NEG_Y * length;
        assert!(
            lines
                .iter()
                .any(|&(a, b, c)| c == LIMIT && ((a + b) * 0.5).distance(at) < 1e-5),
            "a mark {length} m down"
        );
    }
}
