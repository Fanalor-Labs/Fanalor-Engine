//! The mouse on the box: its events, what hides it, its body, split screen,
//! a 2D mark and a pause.

use super::*;
use fanalor_core::{CursorGrab, PointerId};
use fanalor_scene::{ColliderShape3D, Name, Parent, RigidBody3D, SceneId, Transform2D};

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
fn a_locked_cursor_points_from_the_screens_middle() {
    // The courtyard's way: a click locks the cursor to turn the camera.
    let app = App::default().with_update(|tick| {
        if tick.input.was_mouse_button_pressed(MouseButton::Left) {
            tick.window.set_cursor_grab(CursorGrab::Locked);
        }
    });
    let mut session = session_with(app);
    let cube = cube(session.world_mut(), Vec3::ZERO, true);
    // The press that locks it lands where the cursor is, on nothing; the
    // frame after, locked and hidden in the corner still, the middle is
    // pointed at: the release comes up over the box, and clicks nothing.
    assert!(hover(&mut session, Vec2::new(20.0, 20.0)).is_empty());
    let first = click(&mut session);
    assert_eq!(session.window().cursor_grab(), CursorGrab::Locked);
    assert_eq!(
        kinds(&first),
        [
            PointerEventKind::Enter,
            PointerEventKind::Release(MouseButton::Left)
        ]
    );
    let clicked = click(&mut session);
    assert_eq!(kinds(&clicked), CLICK);
    assert!(clicked.iter().all(|e| e.entity == cube));
}

#[test]
fn a_pause_keeps_the_hover_and_the_frame_after_it_tells_what_changed() {
    let mut session = session();
    let cube = cube(session.world_mut(), Vec3::ZERO, true);
    hover(&mut session, MIDDLE);
    session.set_simulating(false);
    assert!(hover(&mut session, MIDDLE + 1.0).is_empty());
    session.set_simulating(true);
    assert!(
        hover(&mut session, MIDDLE).is_empty(),
        "still over it: nothing to tell"
    );
    assert_eq!(
        session.pointer_3d().hovered_by(PointerId::Mouse),
        Some(cube)
    );
    // Moved off while paused: the exit comes on the first running frame.
    session.set_simulating(false);
    assert!(hover(&mut session, Vec2::new(20.0, 20.0)).is_empty());
    session.set_simulating(true);
    session.step(1, FRAME);
    let left = session.pointer_events_3d().to_vec();
    assert_eq!(kinds(&left), [PointerEventKind::Exit]);
    assert_eq!(left[0].entity, cube);
    // A press held over a pause clicks nothing when it comes up after.
    hover(&mut session, MIDDLE);
    session.input_mut().on_mouse_button(MouseButton::Left, true);
    session.step(1, FRAME);
    session.set_simulating(false);
    session.step(1, FRAME);
    session.set_simulating(true);
    session
        .input_mut()
        .on_mouse_button(MouseButton::Left, false);
    session.step(1, FRAME);
    assert_eq!(
        kinds(session.pointer_events_3d()),
        [PointerEventKind::Release(MouseButton::Left)]
    );
}

#[test]
fn an_eye_inside_its_own_capsule_still_picks_the_box() {
    let mut session = session();
    let cube = cube(session.world_mut(), Vec3::ZERO, true);
    // A first-person body around the camera at (0, 0, 5), not excluded.
    let world = session.world_mut();
    let body = world.spawn();
    world.insert(
        body,
        Transform3D::from_translation(Vec3::new(0.0, -0.6, 5.0)),
    );
    world.insert(
        body,
        Collider3D::new(ColliderShape3D::Capsule {
            half_height: 0.9,
            radius: 0.4,
        }),
    );
    world.insert(body, Pickable);
    let entered = hover(&mut session, MIDDLE);
    assert_eq!(kinds(&entered), [PointerEventKind::Enter]);
    assert_eq!(entered[0].entity, cube, "not the capsule it starts in");
}

#[test]
fn every_button_is_told_a_side_one_and_one_by_number_too() {
    let mut session = session();
    cube(session.world_mut(), Vec3::ZERO, true);
    hover(&mut session, MIDDLE);
    let buttons = [MouseButton::Right, MouseButton::Back, MouseButton::Other(7)];
    for button in buttons {
        session.input_mut().on_mouse_button(button, true);
    }
    session.step(1, FRAME);
    let mut events = session.pointer_events_3d().to_vec();
    for button in buttons {
        session.input_mut().on_mouse_button(button, false);
    }
    session.step(1, FRAME);
    events.extend_from_slice(session.pointer_events_3d());
    let mut expected: Vec<_> = buttons.map(PointerEventKind::Press).to_vec();
    for button in buttons {
        expected.extend([
            PointerEventKind::Release(button),
            PointerEventKind::Click(button),
        ]);
    }
    assert_eq!(kinds(&events), expected);
}
