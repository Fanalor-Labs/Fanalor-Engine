//! A `Pickable` no ray can meet: said once, after it has had time to get
//! its collider.

use super::*;
use fanalor_core::logging::LogLine;
use fanalor_scene::{Name, Transform2D};

/// Frames past the engine's patience with a mark that has no collider.
const PAST_PATIENCE: u32 = 40;

/// The warnings among `lines` naming `name`.
fn said(lines: Vec<LogLine>, name: &str) -> usize {
    lines
        .into_iter()
        .filter(|l| l.level == log::Level::Warn && l.message.contains(name))
        .count()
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
    session.step(PAST_PATIENCE, FRAME);
    let lines: Vec<_> = session
        .take_logs()
        .into_iter()
        .filter(|l| l.message.contains("2D picking is not built"))
        .collect();
    assert_eq!(said(lines, "Flat Pickable"), 1);
    assert!(events.is_empty());
}

#[test]
fn a_collider_that_comes_a_few_frames_late_is_not_warned_about() {
    fanalor_core::logging::init(false);
    let mut session = session();
    let world = session.world_mut();
    let late = world.spawn();
    world.insert(late, Name::new("Late Pickable"));
    world.insert(late, Transform3D::default());
    world.insert(late, Pickable);
    session.take_logs();
    session.step(5, FRAME);
    session
        .world_mut()
        .insert(late, Collider3D::cuboid(Vec3::splat(0.5)));
    session.step(PAST_PATIENCE, FRAME);
    assert_eq!(said(session.take_logs(), "Late Pickable"), 0);
    assert_eq!(
        kinds(&hover(&mut session, MIDDLE)),
        [PointerEventKind::Enter]
    );
    // One that never gets one is said once, however long it waits.
    let world = session.world_mut();
    let never = world.spawn();
    world.insert(never, Name::new("Never Pickable"));
    world.insert(never, Transform3D::default());
    world.insert(never, Pickable);
    session.step(3 * PAST_PATIENCE, FRAME);
    assert_eq!(said(session.take_logs(), "Never Pickable"), 1);
}
