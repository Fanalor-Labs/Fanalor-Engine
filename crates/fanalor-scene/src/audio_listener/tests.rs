use super::*;
use crate::transform::Transform2D;

fn spawn(world: &mut World, listener: AudioListener) -> Entity {
    let entity = world.spawn();
    world.insert(entity, Transform2D::from_translation(Vec2::ZERO));
    world.insert(entity, listener);
    entity
}

#[test]
fn a_scene_without_a_listener_has_no_active_one() {
    let mut world = World::new();
    world.spawn();
    assert_eq!(active(&world), None);
}

#[test]
fn the_only_listener_is_the_active_one() {
    let mut world = World::new();
    let ears = spawn(&mut world, AudioListener::default());
    assert_eq!(active(&world), Some(ears));
}

#[test]
fn an_inactive_listener_is_never_chosen() {
    let mut world = World::new();
    spawn(&mut world, AudioListener { active: false });
    let ears = spawn(&mut world, AudioListener::default());

    assert_eq!(active(&world), Some(ears));
}

#[test]
fn two_listeners_resolve_to_the_lower_entity_index() {
    // A mistake, made deterministic: the same scene must be heard the same
    // way twice, whatever order the query happens to walk.
    let mut world = World::new();
    let first = spawn(&mut world, AudioListener::default());
    let second = spawn(&mut world, AudioListener::default());

    assert!(first.index() < second.index());
    assert_eq!(active(&world), Some(first));
}

#[test]
fn a_scene_without_a_listener_is_heard_from_nowhere() {
    let world = World::new();
    assert_eq!(position(&world), None);
}

#[test]
fn the_listener_is_heard_from_where_its_transform_says() {
    let mut world = World::new();
    let ears = spawn(&mut world, AudioListener::default());
    world.insert(ears, Transform2D::from_translation(Vec2::new(3.0, -4.0)));

    assert_eq!(position(&world), Some(Vec2::new(3.0, -4.0)));
}

#[test]
fn a_parented_listener_is_where_its_parent_put_it() {
    // The whole reason it is a component: hung off the character, it
    // follows without a follow system.
    let mut world = World::new();
    let rig = world.spawn();
    world.insert(rig, crate::scene_id::SceneId::new());
    world.insert(rig, Transform2D::from_translation(Vec2::new(10.0, 0.0)));

    let ears = spawn(&mut world, AudioListener::default());
    world.insert(ears, crate::scene_id::SceneId::new());
    world.insert(ears, Transform2D::from_translation(Vec2::new(1.0, 2.0)));
    crate::hierarchy::set_parent(&mut world, ears, rig).expect("a plain reparent");

    let heard = position(&world).expect("it is active");
    assert!((heard - Vec2::new(11.0, 2.0)).length() < 1e-5);
}

#[test]
fn a_listener_needs_no_transform_to_be_chosen() {
    // It is then at the origin, which is what the identity matrix already
    // means everywhere else in the scene.
    let mut world = World::new();
    let entity = world.spawn();
    world.insert(entity, AudioListener::default());

    assert_eq!(active(&world), Some(entity));
}
