//! What is taken away rather than let go of — the focus lost with a button
//! held, a finger the platform cancels, a finger's id down again with no
//! lift seen — is released and exited, and clicks nothing.

use super::*;
use fanalor_core::input::TouchPhase;

const RELEASE_AND_EXIT: [PointerEventKind; 2] = [
    PointerEventKind::Release(MouseButton::Left),
    PointerEventKind::Exit,
];

/// A finger `id` down on the box (above the default map's jump zone): the
/// frame's events.
fn finger_down(session: &mut Headless, id: u64) -> Vec<PointerEvent3D> {
    let at = MIDDLE - Vec2::new(0.0, 20.0);
    session.input_mut().on_touch(id, TouchPhase::Started, at);
    session.step(1, FRAME);
    session.pointer_events_3d().to_vec()
}

#[test]
fn the_focus_lost_with_the_button_held_releases_and_exits_and_clicks_nothing() {
    let mut session = session();
    cube(session.world_mut(), Vec3::ZERO, true);
    hover(&mut session, MIDDLE);
    session.input_mut().on_mouse_button(MouseButton::Left, true);
    session.step(1, FRAME);
    session.input_mut().on_focus_lost();
    session.step(1, FRAME);
    assert_eq!(kinds(session.pointer_events_3d()), RELEASE_AND_EXIT);
    // Away, the cursor still over the box hovers it again, as a window
    // in the background shows what is under the cursor; a click there is
    // a click (an X server with no window manager may never give the
    // focus back).
    assert_eq!(
        kinds(&hover(&mut session, MIDDLE + 1.0)),
        [PointerEventKind::Enter]
    );
    assert_eq!(kinds(&click(&mut session)), CLICK);
    session.input_mut().on_focus_gained();
    assert!(hover(&mut session, MIDDLE).is_empty());
}

#[test]
fn a_cancelled_finger_releases_and_exits_and_clicks_nothing() {
    let mut session = session();
    cube(session.world_mut(), Vec3::ZERO, true);
    finger_down(&mut session, 3);
    let at = MIDDLE - Vec2::new(0.0, 20.0);
    session.input_mut().on_touch(3, TouchPhase::Cancelled, at);
    session.step(1, FRAME);
    assert_eq!(kinds(session.pointer_events_3d()), RELEASE_AND_EXIT);
}

#[test]
fn a_finger_lost_to_the_focus_clicks_nothing() {
    let mut session = session();
    cube(session.world_mut(), Vec3::ZERO, true);
    finger_down(&mut session, 3);
    session.input_mut().on_focus_lost();
    session.step(1, FRAME);
    assert_eq!(kinds(session.pointer_events_3d()), RELEASE_AND_EXIT);
}

#[test]
fn an_id_down_again_with_no_lift_ends_the_lost_finger_with_no_click() {
    let mut session = session();
    cube(session.world_mut(), Vec3::ZERO, true);
    finger_down(&mut session, 3);
    let events = finger_down(&mut session, 3);
    assert_eq!(
        kinds(&events),
        [
            PointerEventKind::Release(MouseButton::Left),
            PointerEventKind::Exit,
            PointerEventKind::Enter,
            PointerEventKind::Press(MouseButton::Left),
        ],
        "the lost touch ended, the new one down"
    );
}
