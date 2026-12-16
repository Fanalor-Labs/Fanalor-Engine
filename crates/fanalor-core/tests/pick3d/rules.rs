//! The press and its click: what went down where, what came up where, and
//! what happened to it between.

use super::*;

/// Two pickable boxes side by side, and where each lands on the screen.
fn two_boxes(session: &mut Headless) -> ((Entity, Vec2), (Entity, Vec2)) {
    let at = |x: f32| {
        Camera3D::default()
            .world_to_viewport(
                Transform3D::from_translation(Vec3::new(0.0, 0.0, 5.0)).matrix(),
                SCREEN,
                Vec3::new(x, 0.0, 0.5),
            )
            .expect("in front")
    };
    let left = cube(session.world_mut(), Vec3::new(-1.0, 0.0, 0.0), true);
    let right = cube(session.world_mut(), Vec3::new(1.0, 0.0, 0.0), true);
    ((left, at(-1.0)), (right, at(1.0)))
}

fn press(session: &mut Headless) -> Vec<PointerEvent3D> {
    session.input_mut().on_mouse_button(MouseButton::Left, true);
    session.step(1, FRAME);
    session.pointer_events_3d().to_vec()
}

fn release(session: &mut Headless) -> Vec<PointerEvent3D> {
    session
        .input_mut()
        .on_mouse_button(MouseButton::Left, false);
    session.step(1, FRAME);
    session.pointer_events_3d().to_vec()
}

fn clicks(events: &[PointerEvent3D]) -> Vec<Entity> {
    events
        .iter()
        .filter(|e| matches!(e.kind, PointerEventKind::Click(_)))
        .map(|e| e.entity)
        .collect()
}

#[test]
fn pressed_on_one_box_and_released_on_the_other_releases_it_and_clicks_none() {
    let mut session = session();
    let ((left, a), (right, b)) = two_boxes(&mut session);
    hover(&mut session, a);
    assert!(press(&mut session).iter().all(|e| e.entity == left));
    hover(&mut session, b);
    let up = release(&mut session);
    assert_eq!(kinds(&up), [PointerEventKind::Release(MouseButton::Left)]);
    assert_eq!(up[0].entity, right, "the release goes to what it is over");
    assert!(clicks(&up).is_empty());
}

#[test]
fn a_second_press_with_no_release_between_is_the_one_its_release_answers() {
    let mut session = session();
    let ((_, a), (right, b)) = two_boxes(&mut session);
    hover(&mut session, a);
    press(&mut session);
    // The release of the first press was never seen: the second one, on
    // the other box, is the press its release answers.
    hover(&mut session, b);
    press(&mut session);
    assert_eq!(clicks(&release(&mut session)), [right]);
}

#[test]
fn a_box_unmarked_and_marked_again_while_held_is_not_clicked() {
    let mut session = session();
    let cube = cube(session.world_mut(), Vec3::ZERO, true);
    hover(&mut session, MIDDLE);
    press(&mut session);
    session.world_mut().remove::<Pickable>(cube);
    session.step(1, FRAME);
    assert_eq!(kinds(session.pointer_events_3d()), [PointerEventKind::Exit]);
    session.world_mut().insert(cube, Pickable);
    session.step(1, FRAME);
    assert_eq!(
        kinds(session.pointer_events_3d()),
        [PointerEventKind::Enter]
    );
    let up = release(&mut session);
    assert_eq!(
        kinds(&up),
        [PointerEventKind::Release(MouseButton::Left)],
        "the press went with the mark"
    );
}

#[test]
fn a_box_despawned_while_held_is_never_named_again() {
    let mut session = session();
    let ((left, a), (right, b)) = two_boxes(&mut session);
    hover(&mut session, a);
    press(&mut session);
    session.world_mut().despawn(left);
    session.step(1, FRAME);
    assert_eq!(kinds(session.pointer_events_3d()), [PointerEventKind::Exit]);
    let mut after = hover(&mut session, b);
    after.extend(release(&mut session));
    assert_eq!(
        kinds(&after),
        [
            PointerEventKind::Enter,
            PointerEventKind::Release(MouseButton::Left)
        ]
    );
    assert!(after.iter().all(|e| e.entity == right), "{after:?}");
}
