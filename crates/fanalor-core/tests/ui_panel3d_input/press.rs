//! Presses a panel keeps or lets go of: a click off its open list is the
//! UI's, not the world's; a panel gone mid-press holds nothing after.

use super::*;
use fanalor_core::PointerEventKind;
use fanalor_scene::UiDropdown;

/// A pickable box to the panel's right, where the cursor clicks it.
fn box_beside(session: &mut Headless) -> (Entity, Vec2) {
    let world = session.world_mut();
    let beside = spawn(world);
    world.insert(
        beside,
        Transform3D::from_translation(Vec3::new(1.2, 0.0, -2.0)),
    );
    world.insert(beside, Collider3D::cuboid(Vec3::splat(0.2)));
    world.insert(beside, Pickable);
    let at = Camera3D::default()
        .world_to_viewport(Affine3A::IDENTITY, SCREEN, Vec3::new(1.2, 0.0, -1.8))
        .expect("in front");
    (beside, at)
}

#[test]
fn a_click_off_a_panels_open_list_closes_it_and_is_no_worlds() {
    let mut session = session();
    let world = session.world_mut();
    let on = ahead(world, 0.0);
    let choice = button(world, on);
    world.insert(
        choice,
        UiDropdown {
            options: vec!["a".into(), "b".into()],
            ..UiDropdown::default()
        },
    );
    let (beside, at) = box_beside(&mut session);
    session.step(1, FRAME);
    let middle = seen(&session, on, BUTTON + Vec2::new(50.0, 20.0));
    hover(&mut session, middle);
    click(&mut session, choice);
    assert_eq!(session.controls().open_list(), Some(choice), "opened");
    hover(&mut session, at);
    let mut events = Vec::new();
    let mut took = false;
    for down in [true, false] {
        session.input_mut().on_mouse_button(MouseButton::Left, down);
        session.step(1, FRAME);
        events.extend_from_slice(session.pointer_events_3d());
        took |= session.controls().took_press();
    }
    let pressed: Vec<_> = events
        .iter()
        .filter(|e| e.kind != PointerEventKind::Enter && e.kind != PointerEventKind::Exit)
        .collect();
    assert!(pressed.is_empty(), "no world press or click: {pressed:?}");
    assert!(took, "the press was the controls'");
    assert_eq!(session.controls().open_list(), None);
    let open = session.world().get::<UiDropdown>(choice).map(|d| d.open);
    assert_eq!(open, Some(false), "closed, not drawn open");
    // The list closed, the next click is the box's.
    let (_, events) = click(&mut session, choice);
    assert!(
        events
            .iter()
            .any(|e| e.entity == beside && e.kind == PointerEventKind::Click(MouseButton::Left)),
        "{events:?}"
    );
}

#[test]
fn a_list_on_a_panel_made_a_sign_is_closed() {
    let mut session = session();
    let world = session.world_mut();
    let on = ahead(world, 0.0);
    let choice = button(world, on);
    world.insert(
        choice,
        UiDropdown {
            options: vec!["a".into(), "b".into()],
            ..UiDropdown::default()
        },
    );
    session.step(1, FRAME);
    hover(&mut session, MIDDLE);
    click(&mut session, choice);
    assert_eq!(session.controls().open_list(), Some(choice));
    session
        .world_mut()
        .get_mut::<UiPanel3D>(on)
        .expect("the panel")
        .interactive = false;
    session.step(1, FRAME);
    assert_eq!(session.controls().open_list(), None);
    let open = session.world().get::<UiDropdown>(choice).map(|d| d.open);
    assert_eq!(open, Some(false), "not left drawn open");
}

#[test]
fn a_panel_gone_or_made_a_sign_mid_press_holds_nothing_after() {
    for despawned in [true, false] {
        let mut session = session();
        let world = session.world_mut();
        let on = ahead(world, 0.0);
        let ok = button(world, on);
        let behind = spawn(world);
        world.insert(
            behind,
            Transform3D::from_translation(Vec3::new(0.0, 0.0, -4.0)),
        );
        world.insert(behind, Collider3D::cuboid(Vec3::new(3.0, 3.0, 0.5)));
        world.insert(behind, Pickable);
        session.step(1, FRAME);
        hover(&mut session, MIDDLE);
        session.input_mut().on_mouse_button(MouseButton::Left, true);
        session.step(1, FRAME);
        assert!(session.controls().held(ok), "pressed on the panel");
        if despawned {
            session.world_mut().despawn(on);
        } else {
            session
                .world_mut()
                .get_mut::<UiPanel3D>(on)
                .expect("the panel")
                .interactive = false;
        }
        session
            .input_mut()
            .on_mouse_button(MouseButton::Left, false);
        session.step(1, FRAME);
        // The press was the UI's: its release is too (stage 178's rule).
        let clicks = session
            .pointer_events_3d()
            .iter()
            .filter(|e| matches!(e.kind, PointerEventKind::Click(_)))
            .count();
        assert_eq!(clicks, 0, "despawned {despawned}");
        // The next press is the world's: nothing holds the pointer.
        let (_, events) = click(&mut session, ok);
        let kinds: Vec<_> = events
            .iter()
            .filter(|e| e.entity == behind)
            .map(|e| e.kind)
            .filter(|k| *k != PointerEventKind::Enter)
            .collect();
        assert_eq!(
            kinds,
            [
                PointerEventKind::Press(MouseButton::Left),
                PointerEventKind::Release(MouseButton::Left),
                PointerEventKind::Click(MouseButton::Left),
            ],
            "despawned {despawned}"
        );
    }
}
