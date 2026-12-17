//! Pointers through panels: two fingers on two panels at once, and a ray
//! through a panel's bare part onto the panel behind it.

use super::*;

#[test]
fn two_fingers_on_two_panels_click_both_in_the_same_frames() {
    // No touch zones: the shipped map's would have these fingers.
    let mut session = session_with(App::default().with_actions(ActionMap::new()));
    let world = session.world_mut();
    let left = panel(
        world,
        Transform3D::from_translation(Vec3::new(-0.6, 0.0, -2.0)),
    );
    let right = panel(
        world,
        Transform3D::from_translation(Vec3::new(0.6, 0.0, -2.0)),
    );
    let a = button(world, left);
    let b = button(world, right);
    session.step(1, FRAME);
    let middle = BUTTON + Vec2::new(50.0, 20.0);
    let (at_a, at_b) = (seen(&session, left, middle), seen(&session, right, middle));
    let mut clicked = (0, 0);
    for phase in [TouchPhase::Started, TouchPhase::Ended] {
        let input = session.input_mut();
        input.on_touch(1, phase, at_a);
        input.on_touch(2, phase, at_b);
        session.step(1, FRAME);
        if phase == TouchPhase::Started {
            let held = (session.controls().held(a), session.controls().held(b));
            assert_eq!(held, (true, true), "both held at once");
        }
        clicked.0 += usize::from(session.controls().clicked(a));
        clicked.1 += usize::from(session.controls().clicked(b));
    }
    assert_eq!(clicked, (1, 1));
}

#[test]
fn a_panels_bare_part_lets_the_ray_on_to_the_panel_behind() {
    let mut session = session();
    let world = session.world_mut();
    // Nearer, with only a caption in its corner: nothing drawn mid-panel.
    let glass = panel(
        world,
        Transform3D::from_translation(Vec3::new(0.0, 0.0, -1.5)),
    );
    let caption = spawn(world);
    world.insert(
        caption,
        UiRect::pinned(Vec2::ZERO, Vec2::splat(4.0), Vec2::new(80.0, 20.0)),
    );
    world.insert(caption, Text::new("note"));
    hierarchy::set_parent(world, caption, glass).expect("parented");
    let behind = ahead(world, 0.0);
    let ok = button(world, behind);
    session.step(1, FRAME);
    assert_eq!(click_at(&mut session, MIDDLE, ok), 1, "through the glass");
}
