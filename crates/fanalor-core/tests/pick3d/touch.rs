//! Fingers: one per pointer, a zone's none, and the mouse silenced.

use super::*;
use fanalor_core::input::{ActionMap, Binding, TouchDir, TouchPhase, TouchZone};
use fanalor_core::PointerId;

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
