//! 2D sources heard from the 2D listener: the gain and pan the frame
//! mixes a source in the plane at.

use fanalor_render::glam::Vec2;
use fanalor_scene::{AudioListener, Transform2D};

use super::tests::spawn_source;
use super::*;

fn spawn_listener(world: &mut World, at: Vec2) -> Entity {
    let entity = world.spawn();
    world.insert(entity, Transform2D::from_translation(at));
    world.insert(entity, AudioListener::default());
    entity
}

#[test]
fn a_source_on_the_listener_is_at_full_volume_and_centred() {
    let mut world = World::new();
    spawn_listener(&mut world, Vec2::new(4.0, 4.0));
    let source = AudioSource {
        volume: 0.5,
        range: 10.0,
        ..Default::default()
    };

    let (volume, pan) = mix_for(
        &source,
        Place::Plane(Vec2::new(4.0, 4.0)),
        &Ears::of(&world),
    );

    assert!((volume - 0.5).abs() < 1e-6);
    assert_eq!(pan, 0.0);
}

#[test]
fn a_source_to_the_right_of_the_listener_pans_right_and_fades() {
    let mut world = World::new();
    spawn_listener(&mut world, Vec2::ZERO);
    let source = AudioSource {
        range: 10.0,
        ..Default::default()
    };

    let (volume, pan) = mix_for(
        &source,
        Place::Plane(Vec2::new(5.0, 0.0)),
        &Ears::of(&world),
    );

    assert!((pan - 0.5).abs() < 1e-6);
    assert!((volume - 0.25).abs() < 1e-6, "got {volume}");
}

#[test]
fn a_source_beyond_its_range_is_silent() {
    let mut world = World::new();
    spawn_listener(&mut world, Vec2::ZERO);
    let source = AudioSource {
        range: 3.0,
        ..Default::default()
    };

    let (volume, _) = mix_for(
        &source,
        Place::Plane(Vec2::new(0.0, 40.0)),
        &Ears::of(&world),
    );

    assert_eq!(volume, 0.0, "and height counts towards the distance");
}

#[test]
fn a_scene_with_no_listener_plays_every_source_flat() {
    // Not silence: a scene nobody added a listener to must still be
    // audible, with the reason in the log.
    let world = World::new();
    let source = AudioSource {
        volume: 0.75,
        range: 1.0,
        ..Default::default()
    };

    let (volume, pan) = mix_for(
        &source,
        Place::Plane(Vec2::new(500.0, 0.0)),
        &Ears::of(&world),
    );

    assert!((volume - 0.75).abs() < 1e-6);
    assert_eq!(pan, 0.0);
}

#[test]
fn a_source_with_no_range_is_heard_wherever_the_listener_is() {
    // Music and UI. The reason `range` is a number rather than a flag
    // beside one.
    let mut world = World::new();
    spawn_listener(&mut world, Vec2::new(-300.0, 90.0));
    let source = AudioSource {
        range: 0.0,
        ..Default::default()
    };

    let (volume, pan) = mix_for(&source, Place::Plane(Vec2::ZERO), &Ears::of(&world));

    assert_eq!(volume, 1.0);
    assert_eq!(pan, 0.0);
}

#[test]
fn a_parented_source_is_heard_where_its_parent_put_it() {
    let mut world = World::new();
    let rig = world.spawn();
    world.insert(rig, fanalor_scene::SceneId::new());
    world.insert(rig, Transform2D::from_translation(Vec2::new(6.0, 0.0)));

    let entity = spawn_source(&mut world, AudioSource::default(), Vec2::new(1.0, 0.0));
    world.insert(entity, fanalor_scene::SceneId::new());
    fanalor_scene::hierarchy::set_parent(&mut world, entity, rig).expect("a plain reparent");

    let Place::Plane(at) = place_of(&world, entity) else {
        panic!("a 2D source is placed in the plane");
    };
    assert!((at - Vec2::new(7.0, 0.0)).length() < 1e-5);
}

#[test]
fn a_source_with_no_transform_is_heard_from_the_origin() {
    // As before stage 158, and as a listener with no transform is: a root
    // source with no transform at or above it is 2D, at the origin.
    let mut world = World::new();
    spawn_listener(&mut world, Vec2::new(-0.5, 0.0));
    let nowhere = world.spawn();
    world.insert(
        nowhere,
        AudioSource {
            volume: 0.6,
            range: 1.0,
            ..Default::default()
        },
    );

    let at = place_of(&world, nowhere);
    assert_eq!(at, Place::Plane(Vec2::ZERO));
    let source = world.get::<AudioSource>(nowhere).expect("a source");
    let (volume, pan) = mix_for(source, at, &Ears::of(&world));
    assert!(
        (volume - 0.6 * 0.25).abs() < 1e-6,
        "half its range out: {volume}"
    );
    assert!((pan - 0.5).abs() < 1e-6, "right of the listener: {pan}");
    assert_eq!(unheard(source, at, &Ears::of(&world)), None);
}
