//! The HUD over the box.

use super::*;
use fanalor_scene::{Sprite2D, UiButton, UiRect};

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
