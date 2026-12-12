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

#[test]
fn a_finger_s_move_this_frame_is_from_where_the_frame_began() {
    let mut touches = Touches::default();
    touches.on_touch(1, TouchPhase::Started, Vec2::new(100.0, 100.0));
    touches.on_touch(1, TouchPhase::Moved, Vec2::new(130.0, 100.0));
    assert_eq!(
        touches.list()[0].moved(),
        Vec2::new(30.0, 0.0),
        "from start"
    );
    touches.end_frame();
    assert_eq!(touches.list()[0].moved(), Vec2::ZERO, "a new frame");
    touches.on_touch(1, TouchPhase::Moved, Vec2::new(140.0, 90.0));
    touches.on_touch(1, TouchPhase::Moved, Vec2::new(150.0, 95.0));
    assert_eq!(touches.list()[0].moved(), Vec2::new(20.0, -5.0), "summed");
}

#[test]
fn a_cancelled_finger_lifts_where_it_last_was() {
    let mut touches = Touches::default();
    touches.on_touch(1, TouchPhase::Started, Vec2::new(100.0, 100.0));
    touches.on_touch(1, TouchPhase::Moved, Vec2::new(110.0, 100.0));
    // A browser's `pointercancel` may carry no position at all.
    touches.on_touch(1, TouchPhase::Cancelled, Vec2::ZERO);
    let t = touches.list()[0];
    assert!(t.ended && t.position == Vec2::new(110.0, 100.0));
}

#[test]
fn down_again_without_a_lift_ends_the_old_finger() {
    let mut touches = Touches::default();
    touches.on_touch(4, TouchPhase::Started, Vec2::ZERO);
    touches.end_frame();
    // The lift was lost; the platform reuses the id.
    touches.on_touch(4, TouchPhase::Started, Vec2::ONE);
    assert!(touches.list()[0].ended, "the stale one lifts");
    touches.on_touch(4, TouchPhase::Moved, Vec2::new(2.0, 1.0));
    assert_eq!(
        touches.list()[1].position,
        Vec2::new(2.0, 1.0),
        "the new one moves"
    );
    touches.end_frame();
    assert_eq!(touches.list().len(), 1, "never held for ever");
}

#[test]
fn a_resize_under_a_finger_is_not_a_move_of_it() {
    let mut touches = Touches::default();
    touches.on_touch(1, TouchPhase::Started, Vec2::new(200.0, 500.0));
    touches.on_touch(1, TouchPhase::Moved, Vec2::new(230.0, 500.0));
    touches.end_frame();
    // The screen turns; the same finger, still, is at new pixels.
    touches.on_resize();
    touches.on_touch(1, TouchPhase::Moved, Vec2::new(500.0, 230.0));
    let t = touches.list()[0];
    assert_eq!(t.moved(), Vec2::ZERO, "placed, not dragged");
    assert_eq!(
        t.position - t.start,
        Vec2::new(30.0, 0.0),
        "a stick keeps its push"
    );
    // Its next report is a move again.
    touches.on_touch(1, TouchPhase::Moved, Vec2::new(510.0, 230.0));
    assert_eq!(touches.list()[0].moved(), Vec2::new(10.0, 0.0));
}
