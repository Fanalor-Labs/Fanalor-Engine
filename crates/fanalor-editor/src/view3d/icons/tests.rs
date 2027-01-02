use fanalor_render::glam::Affine3A;
use fanalor_render::render3d::View3D;
use fanalor_scene::SceneId;

use super::*;

fn rect() -> Rect {
    Rect::from_min_size(Pos2::new(100.0, 50.0), egui::vec2(400.0, 400.0))
}

/// From 10 m back on +Z, looking at the origin, 90° high.
fn view() -> View3D {
    let eye = Affine3A::from_translation(Vec3::new(0.0, 0.0, 10.0));
    View3D::perspective(eye, std::f32::consts::FRAC_PI_2, 1.0, 0.1, None)
}

fn spawn(world: &mut World, at: Vec3) -> Entity {
    let e = world.spawn();
    world.insert(e, SceneId::new());
    world.insert(e, Transform3D::from_translation(at));
    e
}

#[test]
fn lights_cameras_and_sounds_get_icons_where_they_project() {
    let mut world = World::new();
    let sun = spawn(&mut world, Vec3::ZERO);
    world.insert(sun, DirectionalLight3D::default());
    let lamp = spawn(&mut world, Vec3::new(5.0, 0.0, 0.0));
    world.insert(lamp, PointLight3D::default());
    let camera = spawn(&mut world, Vec3::new(0.0, 0.0, -10.0));
    world.insert(camera, Camera3D::default());
    let behind = spawn(&mut world, Vec3::new(0.0, 0.0, 20.0));
    world.insert(behind, SpotLight3D::default());
    spawn(&mut world, Vec3::ONE); // an empty: no icon
    let helper = world.spawn(); // not the scene's: no icon
    world.insert(helper, Transform3D::default());
    world.insert(helper, PointLight3D::default());
    let icons = icons(&world, &view(), rect());
    assert_eq!(icons.len(), 3, "the light behind the eye is not drawn");
    // Furthest first: the camera 20 m out, then the two at 10 m.
    assert_eq!(icons[0].entity, camera);
    let at = |e| icons.iter().find(|i| i.entity == e).expect("an icon").at;
    // The origin at the centre; x = 5 m at 10 m, half of 90°: a quarter
    // of the width right.
    assert!((at(sun) - Pos2::new(300.0, 250.0)).length() < 1.0e-3);
    assert!((at(lamp) - Pos2::new(400.0, 250.0)).length() < 1.0e-3);
    assert!(!icons.iter().any(|i| i.entity == helper));
}

#[test]
fn a_decal_gets_an_icon() {
    let mut world = World::new();
    let decal = spawn(&mut world, Vec3::ZERO);
    world.insert(decal, fanalor_scene::Decal3D::default());
    let kinds: Vec<IconKind> = icons(&world, &view(), rect())
        .iter()
        .map(|i| i.kind)
        .collect();
    assert_eq!(kinds, [IconKind::Decal]);
}

#[test]
fn a_3d_listener_gets_an_icon_unless_it_rides_a_camera() {
    let mut world = World::new();
    let ears = spawn(&mut world, Vec3::new(-5.0, 0.0, 0.0));
    world.insert(ears, AudioListener::default());
    let camera = spawn(&mut world, Vec3::ZERO);
    world.insert(camera, Camera3D::default());
    world.insert(camera, AudioListener::default());
    let flat = world.spawn(); // a 2D listener: not the 3D view's
    world.insert(flat, SceneId::new());
    world.insert(flat, AudioListener::default());
    let icons = icons(&world, &view(), rect());
    assert_eq!(icons.len(), 2);
    let kind = |e| icons.iter().find(|i| i.entity == e).map(|i| i.kind);
    assert_eq!(kind(ears), Some(IconKind::Listener));
    assert_eq!(kind(camera), Some(IconKind::Camera), "the camera's icon");
    let at = icons[0..2]
        .iter()
        .find(|i| i.entity == ears)
        .expect("an icon")
        .at;
    // x = −5 m at 10 m, half of 90°: a quarter of the width left.
    assert!((at - Pos2::new(200.0, 250.0)).length() < 1.0e-3);
}

#[test]
fn an_orthographic_view_orders_icons_by_their_distance_too() {
    let mut world = World::new();
    let eye = Affine3A::from_translation(Vec3::new(0.0, 0.0, 10.0));
    let view = View3D::orthographic(eye, 10.0, 1.0, 0.1, 100.0);
    let near = spawn(&mut world, Vec3::new(5.0, 0.0, 0.0));
    world.insert(near, PointLight3D::default());
    let far = spawn(&mut world, Vec3::new(5.0, 0.0, -40.0));
    world.insert(far, Camera3D::default());
    let beyond = spawn(&mut world, Vec3::new(0.0, 0.0, -95.0));
    world.insert(beyond, Camera3D::default());
    let icons = icons(&world, &view, rect());
    assert_eq!(icons.len(), 2, "past the far plane: none");
    assert_eq!((icons[0].entity, icons[1].entity), (far, near));
    assert!((icons[0].depth - 50.0).abs() < 1.0e-4);
    assert!((icons[1].depth - 10.0).abs() < 1.0e-4);
    // Both at x = 5 m: a quarter of the width right, whatever the depth.
    for icon in &icons {
        assert!((icon.at - Pos2::new(400.0, 250.0)).length() < 1.0e-3);
    }
    assert_eq!(
        icon_at(&icons, Pos2::new(400.0, 250.0)),
        Some(near),
        "on top"
    );
}

#[test]
fn a_click_lands_on_the_nearest_icon_within_its_radius() {
    let mut world = World::new();
    let near = world.spawn();
    let far = world.spawn();
    let icon = |entity, x: f32, depth| Icon {
        entity,
        at: Pos2::new(x, 100.0),
        depth,
        kind: IconKind::Lamp,
    };
    let icons = [icon(far, 100.0, 20.0), icon(near, 104.0, 5.0)];
    assert_eq!(
        icon_at(&icons, Pos2::new(101.0, 100.0)),
        Some(near),
        "on top"
    );
    assert_eq!(
        icon_at(&icons, Pos2::new(100.0 - RADIUS + 0.5, 100.0)),
        Some(far)
    );
    assert_eq!(icon_at(&icons, Pos2::new(140.0, 100.0)), None);
    assert_eq!(share(rect(), Pos2::new(300.0, 450.0)), Vec2::new(0.5, 1.0));
}

#[test]
fn ears_and_a_sound_on_a_transformless_child_get_icons_where_it_is_heard() {
    // Placed in 3D through the parent, as the runtime hears them.
    let mut world = World::new();
    let camera = spawn(&mut world, Vec3::new(5.0, 0.0, 0.0));
    world.insert(camera, Camera3D::default());
    let child = |world: &mut World, parent| {
        let e = world.spawn();
        world.insert(e, SceneId::new());
        hierarchy::set_parent(world, e, parent).expect("a plain reparent");
        e
    };
    let ears = child(&mut world, camera);
    world.insert(ears, AudioListener::default());
    let rig = spawn(&mut world, Vec3::new(-5.0, 0.0, 0.0));
    let speaker = child(&mut world, rig);
    world.insert(speaker, AudioSource::default());
    world.insert(speaker, AudioListener::default()); // a source's icon wins
    let lens = child(&mut world, rig); // a camera needs its own transform
    world.insert(lens, Camera3D::default());
    let icons = icons(&world, &view(), rect());
    let find = |e| icons.iter().find(|i| i.entity == e).map(|i| (i.kind, i.at));
    let (kind, at) = find(ears).expect("the ears are marked");
    assert_eq!(kind, IconKind::Listener);
    assert!(
        (at - Pos2::new(400.0, 250.0)).length() < 1.0e-3,
        "at the camera"
    );
    let (kind, at) = find(speaker).expect("the source is marked");
    assert_eq!(kind, IconKind::Sound);
    assert!(
        (at - Pos2::new(200.0, 250.0)).length() < 1.0e-3,
        "at its parent"
    );
    assert_eq!(find(lens), None);
    assert_eq!(
        icons.iter().filter(|i| i.entity == speaker).count(),
        1,
        "once"
    );
}
