//! Clicks on 3D surfaces (stage 178): the mouse and fingers pointed into
//! the world through the camera under them, a `Pickable`'s events from the
//! collider its ray meets — headless, on an 800 × 600 screen, a
//! perspective camera at (0, 0, 5) facing −Z and a 1 m box at the origin.

use fanalor_core::{App, Headless, MouseButton, PointerEvent3D, PointerEventKind};
use fanalor_ecs::{Entity, World};
use fanalor_render::glam::{Vec2, Vec3};
use fanalor_scene::camera::Viewport;
use fanalor_scene::{Camera3D, Collider3D, Pickable, Transform3D};

const FRAME: f32 = 1.0 / 60.0;
const SCREEN: Vec2 = Vec2::new(800.0, 600.0);
const MIDDLE: Vec2 = Vec2::new(400.0, 300.0);

fn session_with(app: App) -> Headless {
    let mut session = Headless::new(app).with_screen(SCREEN);
    camera(
        session.world_mut(),
        Vec3::new(0.0, 0.0, 5.0),
        Viewport::FULL,
    );
    session
}

fn session() -> Headless {
    session_with(App::default())
}

fn camera(world: &mut World, at: Vec3, viewport: Viewport) -> Entity {
    let camera = world.spawn();
    world.insert(camera, Transform3D::from_translation(at));
    world.insert(
        camera,
        Camera3D {
            viewport,
            ..Camera3D::default()
        },
    );
    camera
}

/// A 1 m box at `at`, marked when `pickable`.
fn cube(world: &mut World, at: Vec3, pickable: bool) -> Entity {
    let cube = world.spawn();
    world.insert(cube, Transform3D::from_translation(at));
    world.insert(cube, Collider3D::cuboid(Vec3::splat(0.5)));
    if pickable {
        world.insert(cube, Pickable);
    }
    cube
}

fn kinds(events: &[PointerEvent3D]) -> Vec<PointerEventKind> {
    events.iter().map(|e| e.kind).collect()
}

/// Moves the cursor to `at` and runs a frame; the frame's events.
fn hover(session: &mut Headless, at: Vec2) -> Vec<PointerEvent3D> {
    session.input_mut().on_cursor_moved(at);
    session.step(1, FRAME);
    session.pointer_events_3d().to_vec()
}

/// A left click where the cursor is: the press's frame's and the
/// release's frame's events.
fn click(session: &mut Headless) -> Vec<PointerEvent3D> {
    session.input_mut().on_mouse_button(MouseButton::Left, true);
    session.step(1, FRAME);
    let mut events = session.pointer_events_3d().to_vec();
    session
        .input_mut()
        .on_mouse_button(MouseButton::Left, false);
    session.step(1, FRAME);
    events.extend_from_slice(session.pointer_events_3d());
    events
}

const CLICK: [PointerEventKind; 3] = [
    PointerEventKind::Press(MouseButton::Left),
    PointerEventKind::Release(MouseButton::Left),
    PointerEventKind::Click(MouseButton::Left),
];

#[path = "pick3d/cancel.rs"]
mod cancel;
#[path = "pick3d/gone.rs"]
mod gone;
#[path = "pick3d/hud.rs"]
mod hud;
#[path = "pick3d/mouse.rs"]
mod mouse;
#[path = "pick3d/rays.rs"]
mod rays;
#[path = "pick3d/rules.rs"]
mod rules;
#[path = "pick3d/touch.rs"]
mod touch;
#[path = "pick3d/warn.rs"]
mod warn;
