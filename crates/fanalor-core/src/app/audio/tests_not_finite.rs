//! A listener or a source at no finite place: silent, centred, and said
//! once until it is finite again — in both dimensions.

use fanalor_render::glam::{Vec2, Vec3};
use fanalor_scene::{AudioListener, Transform2D, Transform3D};

use super::tests::clips_with_a_coin;
use super::*;

/// A positional source playing on spawn, as the frame starts it.
fn sounding(clip: Handle<Clip>) -> AudioSource {
    AudioSource {
        clip_handle: Some(clip),
        play_on_spawn: true,
        looping: true,
        range: 10.0,
        ..AudioSource::default()
    }
}

/// What `entity`'s source is heard at in `world`.
fn heard_in_world(world: &World, entity: Entity) -> (f32, f32) {
    let source = world.get::<AudioSource>(entity).expect("a source");
    mix_for(source, place_of(world, entity), &Ears::of(world))
}

#[test]
fn a_non_finite_listener_is_silent_centred_and_said_once() {
    let (clips, coin) = clips_with_a_coin();
    let nan2 = Transform2D::from_translation(Vec2::new(f32::NAN, 0.0));
    let nan3 = Transform3D::from_translation(Vec3::new(0.0, f32::INFINITY, 0.0));
    let mut world = World::new();
    let flat_ears = world.spawn();
    world.insert(flat_ears, nan2);
    world.insert(flat_ears, AudioListener::default());
    let deep_ears = world.spawn();
    world.insert(deep_ears, nan3);
    world.insert(deep_ears, AudioListener::default());
    let flat = world.spawn();
    world.insert(flat, Transform2D::from_translation(Vec2::new(1.0, 0.0)));
    world.insert(flat, sounding(coin));
    let deep = world.spawn();
    world.insert(
        deep,
        Transform3D::from_translation(Vec3::new(1.0, 0.0, 0.0)),
    );
    world.insert(deep, sounding(coin));
    let mut scene_audio = SceneAudio::default();
    let mut audio = Audio::silent();

    scene_audio.update(&world, Some(&clips), &mut audio);
    assert_eq!(
        heard_in_world(&world, flat),
        (0.0, 0.0),
        "2D: silent, centred"
    );
    assert_eq!(
        heard_in_world(&world, deep),
        (0.0, 0.0),
        "3D: silent, centred"
    );
    assert_eq!(scene_audio.not_finite.listeners, [true, true], "both said");
    assert_eq!(scene_audio.warned, [false, false], "not missing: there");

    // A second frame: still latched, so not said again.
    scene_audio.update(&world, Some(&clips), &mut audio);
    assert_eq!(scene_audio.not_finite.listeners, [true, true]);

    // Finite again: forgotten, so a later fault is said too.
    world.insert(flat_ears, Transform2D::default());
    scene_audio.update(&world, Some(&clips), &mut audio);
    assert_eq!(scene_audio.not_finite.listeners, [false, true]);
    world.insert(deep_ears, Transform3D::default());
    scene_audio.update(&world, Some(&clips), &mut audio);
    assert_eq!(scene_audio.not_finite.listeners, [false, false]);
    assert!(heard_in_world(&world, deep).0 > 0.0, "heard again");
}

#[test]
fn a_non_finite_source_is_said_once_per_entity() {
    let (clips, coin) = clips_with_a_coin();
    let mut world = World::new();
    let ears = world.spawn();
    world.insert(ears, Transform2D::default());
    world.insert(ears, AudioListener::default());
    let ears3 = world.spawn();
    world.insert(ears3, Transform3D::default());
    world.insert(ears3, AudioListener::default());
    let flat = world.spawn();
    world.insert(
        flat,
        Transform2D::from_translation(Vec2::new(f32::NAN, 0.0)),
    );
    world.insert(flat, sounding(coin));
    let deep = world.spawn();
    world.insert(
        deep,
        Transform3D::from_translation(Vec3::new(f32::NAN, 0.0, 0.0)),
    );
    world.insert(deep, sounding(coin));
    // Range zero is heard wherever it is: nothing to say.
    let music = world.spawn();
    world.insert(
        music,
        Transform2D::from_translation(Vec2::new(f32::NAN, 0.0)),
    );
    world.insert(
        music,
        AudioSource {
            range: 0.0,
            ..sounding(coin)
        },
    );
    let mut scene_audio = SceneAudio::default();
    let mut audio = Audio::silent();

    scene_audio.update(&world, Some(&clips), &mut audio);
    assert_eq!(heard_in_world(&world, flat), (0.0, 0.0));
    assert_eq!(heard_in_world(&world, deep), (0.0, 0.0));
    assert_eq!(heard_in_world(&world, music), (1.0, 0.0));
    let said = |scene_audio: &SceneAudio| {
        let mut said: Vec<Entity> = scene_audio.not_finite.sources.iter().copied().collect();
        said.sort_unstable_by_key(Entity::index);
        said
    };
    assert_eq!(said(&scene_audio), vec![flat, deep]);

    scene_audio.update(&world, Some(&clips), &mut audio);
    assert_eq!(said(&scene_audio), vec![flat, deep], "still latched");

    world.insert(flat, Transform2D::default());
    scene_audio.update(&world, Some(&clips), &mut audio);
    assert_eq!(said(&scene_audio), vec![deep], "finite again: forgotten");

    world.despawn(deep);
    scene_audio.update(&world, Some(&clips), &mut audio);
    assert!(said(&scene_audio).is_empty(), "gone: forgotten");
}
