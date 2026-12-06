use fanalor_scene::SceneId;

use super::*;

fn spawn(world: &mut World, transform: Transform3D) -> Entity {
    let e = world.spawn();
    world.insert(e, SceneId::new());
    world.insert(e, transform);
    e
}

fn reach(segments: &[Segment3D], from: Vec3) -> f32 {
    segments
        .iter()
        .flat_map(|(a, b, _)| [a.distance(from), b.distance(from)])
        .fold(0.0, f32::max)
}

#[test]
fn a_point_light_and_a_sound_draw_their_range() {
    let mut world = World::new();
    let at = Vec3::new(1.0, 2.0, 3.0);
    let lamp = spawn(&mut world, Transform3D::from_translation(at));
    world.insert(
        lamp,
        PointLight3D {
            range: 4.0,
            ..PointLight3D::default()
        },
    );
    let lines = segments(&world, lamp, 1.0);
    assert_eq!(lines.len(), 3 * CIRCLE_SEGMENTS);
    for (a, b, color) in &lines {
        assert!((a.distance(at) - 4.0).abs() < 1e-4 && (b.distance(at) - 4.0).abs() < 1e-4);
        assert_eq!(*color, LIGHT);
    }
    let speaker = spawn(&mut world, Transform3D::from_translation(at));
    world.insert(
        speaker,
        AudioSource {
            range: 0.0,
            ..AudioSource::default()
        },
    );
    assert!(segments(&world, speaker, 1.0).is_empty(), "not positional");
    world.insert(
        speaker,
        AudioSource {
            range: 9.0,
            ..AudioSource::default()
        },
    );
    assert!((reach(&segments(&world, speaker, 1.0), at) - 9.0).abs() < 1e-3);
}

#[test]
fn a_spot_s_cone_reaches_its_range_down_its_minus_z() {
    let mut world = World::new();
    let spot = spawn(
        &mut world,
        Transform3D::default().with_rotation(Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2)),
    );
    world.insert(
        spot,
        SpotLight3D {
            range: 5.0,
            outer_angle: 30.0,
            inner_angle: 20.0,
            ..SpotLight3D::default()
        },
    );
    let lines = segments(&world, spot, 1.0);
    assert!(
        (reach(&lines, Vec3::ZERO) - 5.0).abs() < 1e-3,
        "slant = range"
    );
    // Turned to face down: the outer rim is 5·sin 30° out, the inner
    // one, narrower, reaches lower, 5·cos 20° below.
    let lowest = lines
        .iter()
        .flat_map(|(a, b, _)| [a.y, b.y])
        .fold(0.0, f32::min);
    assert!(
        (lowest + 5.0 * 20f32.to_radians().cos()).abs() < 1e-3,
        "{lowest}"
    );
    let widest = lines
        .iter()
        .flat_map(|(a, b, _)| [a.x.abs(), b.x.abs()])
        .fold(0.0, f32::max);
    assert!((widest - 2.5).abs() < 1e-3, "{widest}");
}

#[test]
fn a_camera_s_frustum_has_its_picture_s_shape_and_a_reach() {
    let mut world = World::new();
    let camera = spawn(&mut world, Transform3D::default());
    world.insert(
        camera,
        Camera3D {
            projection: Projection3D::Perspective {
                fov_y_degrees: 90.0,
                near: 0.5,
                far: None,
            },
            ..Camera3D::default()
        },
    );
    let lines = segments(&world, camera, 2.0);
    assert_eq!(lines.len(), 12 + 2);
    // 90° high: at the reach the far face is ±25 high and ±50 wide.
    for corner in [(-50.0, -25.0), (50.0, -25.0), (50.0, 25.0), (-50.0, 25.0)] {
        let corner = Vec3::new(corner.0, corner.1, -FRUSTUM_REACH);
        assert!(
            lines
                .iter()
                .any(|(a, b, _)| a.distance(corner) < 1e-3 || b.distance(corner) < 1e-3),
            "a corner at {corner}"
        );
    }
    let nearest = lines
        .iter()
        .flat_map(|(a, b, _)| [a.z, b.z])
        .fold(f32::MIN, f32::max);
    assert!(
        (nearest + 0.5).abs() < 1e-5,
        "from the near plane: {nearest}"
    );
}

#[test]
fn a_sun_points_its_arrows_down_its_minus_z_and_nothing_else_draws() {
    let mut world = World::new();
    let sun = spawn(&mut world, Transform3D::default());
    world.insert(sun, DirectionalLight3D::default());
    let lines = segments(&world, sun, 1.0);
    assert_eq!(lines.len(), 15);
    assert!(lines.iter().all(|(a, b, _)| a.z <= 1e-6 && b.z <= 1e-6));
    let plain = spawn(&mut world, Transform3D::default());
    assert!(segments(&world, plain, 1.0).is_empty());
    let flat = world.spawn();
    world.insert(flat, PointLight3D::default());
    assert!(segments(&world, flat, 1.0).is_empty(), "no Transform3D");
}

#[test]
fn a_listener_shows_its_ears_and_where_it_faces() {
    // Turned a quarter left: it faces world −X, its right ear is −Z.
    let mut world = World::new();
    let at = Vec3::new(1.0, 2.0, 3.0);
    let ears = spawn(
        &mut world,
        Transform3D::from_translation(at)
            .with_rotation(Quat::from_rotation_y(std::f32::consts::FRAC_PI_2)),
    );
    world.insert(ears, AudioListener::default());
    let lines = segments(&world, ears, 1.0);
    assert_eq!(lines.len(), 4, "a bar, a shaft and a head of two");
    assert!(lines.iter().all(|(_, _, color)| *color == SOUND));
    let (left, right, _) = lines[0];
    assert!((left - (at + Vec3::new(0.0, 0.0, EARS_ARROW / 6.0))).length() < 1e-5);
    assert!((right - (at + Vec3::new(0.0, 0.0, -EARS_ARROW / 6.0))).length() < 1e-5);
    let (from, tip, _) = lines[1];
    assert!((from - at).length() < 1e-5);
    assert!((tip - (at + Vec3::new(-EARS_ARROW, 0.0, 0.0))).length() < 1e-5);
}

#[test]
fn ears_and_a_sound_on_a_transformless_child_of_a_camera_are_drawn_at_it() {
    // Guide 06's advice: the listener on a child of the camera. The
    // runtime hears it at the camera's frame, so it is drawn there.
    let mut world = World::new();
    let at = Vec3::new(1.0, 2.0, 3.0);
    let camera = spawn(
        &mut world,
        Transform3D::from_translation(at)
            .with_rotation(Quat::from_rotation_y(std::f32::consts::FRAC_PI_2)),
    );
    world.insert(camera, Camera3D::default());
    let child = |world: &mut World| {
        let e = world.spawn();
        world.insert(e, SceneId::new());
        fanalor_scene::hierarchy::set_parent(world, e, camera).expect("a plain reparent");
        e
    };
    let ears = child(&mut world);
    world.insert(ears, AudioListener::default());
    let lines = segments(&world, ears, 1.0);
    assert_eq!(lines.len(), 4, "a bar, a shaft and a head of two");
    let (from, tip, _) = lines[1];
    assert!((from - at).length() < 1e-5);
    assert!((tip - (at + Vec3::new(-EARS_ARROW, 0.0, 0.0))).length() < 1e-5);

    let speaker = child(&mut world);
    world.insert(
        speaker,
        AudioSource {
            range: 2.0,
            ..AudioSource::default()
        },
    );
    let lines = segments(&world, speaker, 1.0);
    assert_eq!(lines.len(), 3 * CIRCLE_SEGMENTS);
    assert!((reach(&lines, at) - 2.0).abs() < 1e-4, "round the camera");

    // A transformless camera under it is not drawn: a camera needs its own.
    let lens = child(&mut world);
    world.insert(lens, Camera3D::default());
    assert!(segments(&world, lens, 1.0).is_empty());
}
