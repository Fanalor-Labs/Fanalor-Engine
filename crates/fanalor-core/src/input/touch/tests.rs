use super::*;

#[test]
fn a_finger_goes_down_moves_and_lifts_over_frames() {
    let mut touches = Touches::default();
    touches.on_touch(7, TouchPhase::Started, Vec2::new(10.0, 20.0));
    assert!(touches.list()[0].began);
    touches.end_frame();
    touches.on_touch(7, TouchPhase::Moved, Vec2::new(30.0, 20.0));
    let t = touches.list()[0];
    assert!(!t.began && t.start == Vec2::new(10.0, 20.0) && t.position.x == 30.0);
    touches.on_touch(7, TouchPhase::Ended, Vec2::new(31.0, 20.0));
    assert!(touches.list()[0].ended, "seen lifting this frame");
    touches.end_frame();
    assert!(touches.list().is_empty());
}

#[test]
fn a_tap_inside_one_frame_is_seen_down_and_up() {
    let mut touches = Touches::default();
    touches.on_touch(1, TouchPhase::Started, Vec2::ZERO);
    touches.on_touch(1, TouchPhase::Ended, Vec2::ZERO);
    let t = touches.list()[0];
    assert!(t.began && t.ended);
}

#[test]
fn a_move_for_an_unknown_finger_is_ignored() {
    let mut touches = Touches::default();
    touches.on_touch(3, TouchPhase::Moved, Vec2::ONE);
    assert!(touches.list().is_empty());
}
