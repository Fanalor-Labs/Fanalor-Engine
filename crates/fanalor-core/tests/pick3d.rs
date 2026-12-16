//! Clicks on 3D surfaces (stage 178): the mouse and fingers pointed into
//! the world through the camera under them, a `Pickable`'s events from the
//! collider its ray meets — headless, on an 800 × 600 screen, a
//! perspective camera at (0, 0, 5) facing −Z and a 1 m box at the origin.

use fanalor_core::input::{ActionMap, Binding, TouchDir, TouchPhase, TouchZone};
use fanalor_core::{App, Headless, MouseButton, PointerEvent3D, PointerEventKind, PointerId};
use fanalor_ecs::{Entity, World};
use fanalor_render::glam::{Vec2, Vec3};
use fanalor_scene::camera::Viewport;
use fanalor_scene::{
    Camera3D, Collider3D, Name, Parent, Pickable, RigidBody3D, SceneId, Sprite2D, Transform2D,
    Transform3D, UiButton, UiRect,
};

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

#[test]
fn a_click_on_the_box_enters_presses_releases_and_clicks_it_where_it_was_met() {
    let mut session = session();
    let cube = cube(session.world_mut(), Vec3::ZERO, true);
    let entered = hover(&mut session, MIDDLE);
    assert_eq!(kinds(&entered), [PointerEventKind::Enter]);
    let enter = entered[0];
    assert_eq!(
        (enter.entity, enter.body, enter.pointer),
        (cube, cube, PointerId::Mouse)
    );
    assert!(
        enter.point.distance(Vec3::new(0.0, 0.0, 0.5)) < 1e-3,
        "{}",
        enter.point
    );
    assert!(enter.normal.distance(Vec3::Z) < 1e-4, "{}", enter.normal);
    assert!((enter.distance - 4.5).abs() < 1e-3);
    let clicked = click(&mut session);
    assert_eq!(kinds(&clicked), CLICK, "exactly one of each");
    assert!(clicked.iter().all(|e| e.names(cube)));
    assert_eq!(
        session.pointer_3d().hovered_by(PointerId::Mouse),
        Some(cube)
    );
}

#[test]
fn a_wall_in_front_hides_the_box_and_moved_behind_it_does_not() {
    let mut session = session();
    let cube = cube(session.world_mut(), Vec3::ZERO, true);
    let wall = self::cube(session.world_mut(), Vec3::new(0.0, 0.0, 2.0), false);
    let mut events = hover(&mut session, MIDDLE);
    events.extend(click(&mut session));
    assert!(events.is_empty(), "{events:?}");
    session.world_mut().insert(
        wall,
        Transform3D::from_translation(Vec3::new(0.0, 0.0, -2.0)),
    );
    session.step(1, FRAME);
    assert_eq!(
        kinds(session.pointer_events_3d()),
        [PointerEventKind::Enter]
    );
    let clicked = click(&mut session);
    assert_eq!(kinds(&clicked), CLICK);
    assert!(clicked.iter().all(|e| e.entity == cube));
}

#[test]
fn a_hud_button_over_the_box_takes_the_click() {
    let mut session = session();
    cube(session.world_mut(), Vec3::ZERO, true);
    let world = session.world_mut();
    let button = world.spawn();
    world.insert(
        button,
        UiRect::pinned(Vec2::ZERO, MIDDLE - 50.0, Vec2::splat(100.0)),
    );
    world.insert(button, Sprite2D::new([1.0; 4]));
    world.insert(button, UiButton::default());
    session.step(1, FRAME);
    let mut events = hover(&mut session, MIDDLE);
    session.input_mut().on_mouse_button(MouseButton::Left, true);
    session.step(1, FRAME);
    events.extend_from_slice(session.pointer_events_3d());
    session
        .input_mut()
        .on_mouse_button(MouseButton::Left, false);
    session.step(1, FRAME);
    events.extend_from_slice(session.pointer_events_3d());
    assert!(session.controls().clicked(button), "1 button click");
    assert!(events.is_empty(), "0 world events: {events:?}");
}

#[test]
fn leaving_the_box_or_its_despawning_exits_it_once() {
    let mut session = session();
    let cube = cube(session.world_mut(), Vec3::ZERO, true);
    hover(&mut session, MIDDLE);
    let left = hover(&mut session, Vec2::new(20.0, 20.0));
    assert_eq!(kinds(&left), [PointerEventKind::Exit]);
    assert_eq!(left[0].entity, cube);
    hover(&mut session, MIDDLE);
    session.world_mut().despawn(cube);
    session.step(1, FRAME);
    let gone = session.pointer_events_3d().to_vec();
    assert_eq!(kinds(&gone), [PointerEventKind::Exit]);
    assert_eq!(gone[0].entity, cube);
    let mut after = click(&mut session);
    after.extend(hover(&mut session, MIDDLE + 1.0));
    assert!(!after.iter().any(|e| e.names(cube)), "{after:?}");
    assert_eq!(session.pointer_3d().hovered().count(), 0);
}

#[test]
fn a_child_collider_of_a_pickable_body_names_both() {
    let mut session = session();
    let world = session.world_mut();
    let body = world.spawn();
    let id = SceneId::new();
    world.insert(body, id);
    world.insert(body, Transform3D::default());
    world.insert(body, RigidBody3D::new_kinematic());
    world.insert(body, Pickable);
    let part = world.spawn();
    world.insert(part, SceneId::new());
    world.insert(part, Parent::new(id));
    world.insert(part, Transform3D::default());
    world.insert(part, Collider3D::cuboid(Vec3::splat(0.5)));
    fanalor_scene::hierarchy::resolve_parents(world);
    hover(&mut session, MIDDLE);
    let clicked = click(&mut session);
    assert_eq!(kinds(&clicked), CLICK);
    assert!(
        clicked.iter().all(|e| e.entity == part && e.body == body),
        "{clicked:?}"
    );
    assert!(session.pointer_3d().is_hovered(body));
}

/// A finger `id` down at `at` and up: its frames' events.
fn tap(session: &mut Headless, id: u64, at: Vec2) -> Vec<PointerEvent3D> {
    session.input_mut().on_touch(id, TouchPhase::Started, at);
    session.step(1, FRAME);
    let mut events = session.pointer_events_3d().to_vec();
    session.input_mut().on_touch(id, TouchPhase::Ended, at);
    session.step(1, FRAME);
    events.extend_from_slice(session.pointer_events_3d());
    events
}

#[test]
fn two_fingers_on_two_boxes_click_each_and_a_zones_finger_none() {
    let mut map = ActionMap::new();
    map.bind(
        "steer",
        Binding::Touch(
            TouchZone::Area {
                left: 0,
                top: 80,
                width: 20,
                height: 20,
            },
            TouchDir::Left,
        ),
    );
    let mut session = session_with(App::default().with_actions(map));
    let left = cube(session.world_mut(), Vec3::new(-1.0, 0.0, 0.0), true);
    let right = cube(session.world_mut(), Vec3::new(1.0, 0.0, 0.0), true);
    // Where each box's middle lands on the screen.
    let at = |x: f32| {
        Camera3D::default()
            .world_to_viewport(
                Transform3D::from_translation(Vec3::new(0.0, 0.0, 5.0)).matrix(),
                SCREEN,
                Vec3::new(x, 0.0, 0.5),
            )
            .expect("in front")
    };
    let (a, b) = (at(-1.0), at(1.0));
    let input = session.input_mut();
    input.on_touch(1, TouchPhase::Started, a);
    input.on_touch(2, TouchPhase::Started, b);
    session.step(1, FRAME);
    let input = session.input_mut();
    input.on_touch(1, TouchPhase::Ended, a);
    input.on_touch(2, TouchPhase::Ended, b);
    session.step(1, FRAME);
    let clicks: Vec<_> = session
        .pointer_events_3d()
        .iter()
        .filter(|e| matches!(e.kind, PointerEventKind::Click(_)))
        .map(|e| (e.pointer, e.entity))
        .collect();
    assert_eq!(
        clicks,
        [(PointerId::Finger(1), left), (PointerId::Finger(2), right)]
    );
    // A box under the zone, and a thumb on it.
    let low = Vec2::new(80.0, 560.0);
    let ray_at = Camera3D::default()
        .viewport_to_ray(
            Transform3D::from_translation(Vec3::new(0.0, 0.0, 5.0)).matrix(),
            SCREEN,
            low,
        )
        .expect("a ray");
    cube(session.world_mut(), ray_at.at(3.0), true);
    session.step(1, FRAME);
    assert!(
        tap(&mut session, 3, low).is_empty(),
        "a zone's finger picks nothing"
    );
    assert_eq!(
        kinds(&tap(&mut session, 4, a)).len(),
        5,
        "a free finger still does"
    );
}

#[test]
fn split_screen_picks_through_the_camera_under_the_pointer() {
    let mut session = Headless::new(App::default()).with_screen(SCREEN);
    let world = session.world_mut();
    camera(world, Vec3::new(0.0, 0.0, 5.0), Viewport::LEFT);
    camera(world, Vec3::new(10.0, 0.0, 5.0), Viewport::RIGHT);
    let here = cube(world, Vec3::ZERO, true);
    let there = cube(world, Vec3::new(10.0, 0.0, 0.0), true);
    hover(&mut session, Vec2::new(600.0, 300.0));
    let clicked = click(&mut session);
    assert_eq!(kinds(&clicked), CLICK);
    assert!(clicked.iter().all(|e| e.entity == there), "{clicked:?}");
    hover(&mut session, Vec2::new(200.0, 300.0));
    assert_eq!(
        session.pointer_3d().hovered_by(PointerId::Mouse),
        Some(here)
    );
}

#[test]
fn a_pickable_on_a_2d_entity_is_said_once_and_picks_nothing() {
    fanalor_core::logging::init(false);
    let mut session = session();
    let world = session.world_mut();
    let flat = world.spawn();
    world.insert(flat, Name::new("Flat Pickable"));
    world.insert(flat, Transform2D::default());
    world.insert(flat, Pickable);
    session.take_logs();
    let mut events = hover(&mut session, MIDDLE);
    events.extend(click(&mut session));
    let said = session
        .take_logs()
        .into_iter()
        .filter(|l| {
            l.level == log::Level::Warn
                && l.message.contains("Flat Pickable")
                && l.message.contains("2D picking is not built")
        })
        .count();
    assert_eq!(said, 1);
    assert!(events.is_empty());
}

#[test]
fn paused_none() {
    let mut session = session();
    cube(session.world_mut(), Vec3::ZERO, true);
    session.set_simulating(false);
    let mut events = hover(&mut session, MIDDLE);
    events.extend(click(&mut session));
    assert!(events.is_empty());
    session.set_simulating(true);
    assert_eq!(
        kinds(&hover(&mut session, MIDDLE)),
        [PointerEventKind::Enter]
    );
}

#[test]
fn while_a_finger_is_down_the_mouse_points_at_nothing() {
    let mut session = session();
    let cube = cube(session.world_mut(), Vec3::ZERO, true);
    // Above the default map's bottom-right jump zone, on the box still.
    let at = MIDDLE - Vec2::new(0.0, 20.0);
    hover(&mut session, at);
    // A tap the platform also reports as the mouse: one click, the finger's.
    session.input_mut().on_touch(7, TouchPhase::Started, at);
    session.input_mut().on_mouse_button(MouseButton::Left, true);
    session.step(1, FRAME);
    let mut events = session.pointer_events_3d().to_vec();
    session.input_mut().on_touch(7, TouchPhase::Ended, at);
    session
        .input_mut()
        .on_mouse_button(MouseButton::Left, false);
    session.step(1, FRAME);
    events.extend_from_slice(session.pointer_events_3d());
    let clicks: Vec<_> = events
        .iter()
        .filter(|e| matches!(e.kind, PointerEventKind::Click(_)))
        .map(|e| (e.pointer, e.entity))
        .collect();
    assert_eq!(clicks, [(PointerId::Finger(7), cube)]);
    assert!(events
        .iter()
        .any(|e| e.pointer == PointerId::Mouse && e.kind == PointerEventKind::Exit));
}
