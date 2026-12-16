//! The pointers against the App's own switches: a world no longer the
//! same forgets them.

use fanalor_render::glam::{Vec2, Vec3};
use fanalor_scene::{Camera3D, Collider3D, Pickable, Transform3D};

use super::super::App;
use crate::PointerEventKind;

const FRAME: f32 = 1.0 / 60.0;

#[test]
fn a_physics_reset_forgets_the_pointers_with_no_exit() {
    let mut app = App::default().with_simulation();
    app.headless_screen = Some(Vec2::new(800.0, 600.0));
    let camera = app.world.spawn();
    app.world.insert(
        camera,
        Transform3D::from_translation(Vec3::new(0.0, 0.0, 5.0)),
    );
    app.world.insert(camera, Camera3D::default());
    let cube = app.world.spawn();
    app.world.insert(cube, Transform3D::default());
    app.world.insert(cube, Collider3D::cuboid(Vec3::splat(0.5)));
    app.world.insert(cube, Pickable);
    app.input.on_cursor_moved(Vec2::new(400.0, 300.0));
    let frame = |app: &mut App| {
        app.advance(FRAME);
        app.input.end_frame();
        app.pointer_events_3d()
            .iter()
            .map(|e| e.kind)
            .collect::<Vec<_>>()
    };
    assert_eq!(frame(&mut app), [PointerEventKind::Enter]);
    assert!(frame(&mut app).is_empty());
    // The editor's Stop puts the scene back and asks for a reset: what the
    // pointer was over is not this world's, and is not exited.
    app.simulation.request_reset();
    assert_eq!(frame(&mut app), [PointerEventKind::Enter], "afresh");
}
