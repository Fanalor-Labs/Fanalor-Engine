//! What leaves: the pointer, or the box.

use super::*;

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
