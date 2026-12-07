//! Which sources the frame starts, keeps and stops, and the simulation
//! switch that gates them all.

use super::*;
use fanalor_assets::AssetPath;
use fanalor_render::glam::Vec2;
use fanalor_scene::Transform2D;
use fanalor_testkit::scratch_root;

/// A store holding one clip under `coin.wav`.
///
/// The file is not there, so the clip is silent — which is all these tests
/// need. What is being tested is which voices exist and where they are,
/// and that is decided before a sample is read.
pub(super) fn clips_with_a_coin() -> (Clips, fanalor_assets::Handle<fanalor_audio::Clip>) {
    let mut clips = Clips::new(scratch_root().keep());
    let handle = clips.load(&AssetPath::new("coin.wav").expect("a valid path"));
    (clips, handle)
}

pub(super) fn spawn_source(world: &mut World, source: AudioSource, at: Vec2) -> Entity {
    let entity = world.spawn();
    world.insert(entity, Transform2D::from_translation(at));
    world.insert(entity, source);
    entity
}

#[test]
fn a_play_on_spawn_source_starts_once() {
    let (clips, handle) = clips_with_a_coin();
    let mut world = World::new();
    spawn_source(
        &mut world,
        AudioSource {
            clip_handle: Some(handle),
            play_on_spawn: true,
            ..Default::default()
        },
        Vec2::ZERO,
    );
    let mut scene_audio = SceneAudio::default();
    let mut audio = Audio::silent();

    scene_audio.update(&world, Some(&clips), &mut audio);
    scene_audio.update(&world, Some(&clips), &mut audio);

    assert_eq!(
        scene_audio.len(),
        1,
        "the second frame must not start it again"
    );
}

#[test]
fn a_source_that_does_not_play_on_spawn_is_left_to_the_game() {
    let (clips, handle) = clips_with_a_coin();
    let mut world = World::new();
    spawn_source(
        &mut world,
        AudioSource {
            clip_handle: Some(handle),
            ..Default::default()
        },
        Vec2::ZERO,
    );
    let mut scene_audio = SceneAudio::default();

    scene_audio.update(&world, Some(&clips), &mut Audio::silent());

    assert_eq!(scene_audio.len(), 0);
}

#[test]
fn a_source_with_no_clip_yet_is_started_when_one_arrives() {
    // Naming a file in the inspector has to start it on the next frame,
    // not never — which is what marking it started would have meant.
    let (clips, handle) = clips_with_a_coin();
    let mut world = World::new();
    let entity = spawn_source(
        &mut world,
        AudioSource {
            play_on_spawn: true,
            ..Default::default()
        },
        Vec2::ZERO,
    );
    let mut scene_audio = SceneAudio::default();
    let mut audio = Audio::silent();

    scene_audio.update(&world, Some(&clips), &mut audio);
    assert_eq!(scene_audio.len(), 0);

    world
        .get_mut::<AudioSource>(entity)
        .expect("it is there")
        .clip_handle = Some(handle);
    scene_audio.update(&world, Some(&clips), &mut audio);

    assert_eq!(scene_audio.len(), 1);
}

#[test]
fn a_source_whose_entity_is_gone_is_stopped() {
    // The bug this prevents: a looping ambience outliving the entity that
    // carried it, with nothing left holding its id.
    let (clips, handle) = clips_with_a_coin();
    let mut world = World::new();
    let entity = spawn_source(
        &mut world,
        AudioSource {
            clip_handle: Some(handle),
            play_on_spawn: true,
            looping: true,
            ..Default::default()
        },
        Vec2::ZERO,
    );
    let mut scene_audio = SceneAudio::default();
    let mut audio = Audio::silent();
    scene_audio.update(&world, Some(&clips), &mut audio);
    assert_eq!(scene_audio.len(), 1);

    world.despawn(entity);
    scene_audio.update(&world, Some(&clips), &mut audio);

    assert_eq!(scene_audio.len(), 0);
}

#[test]
fn silencing_forgets_everything_so_play_starts_it_again() {
    // An editor's Stop, then Play.
    let (clips, handle) = clips_with_a_coin();
    let mut world = World::new();
    spawn_source(
        &mut world,
        AudioSource {
            clip_handle: Some(handle),
            play_on_spawn: true,
            ..Default::default()
        },
        Vec2::ZERO,
    );
    let mut scene_audio = SceneAudio::default();
    let mut audio = Audio::silent();
    scene_audio.update(&world, Some(&clips), &mut audio);

    scene_audio.silence(&mut audio);
    assert_eq!(scene_audio.len(), 0);

    scene_audio.update(&world, Some(&clips), &mut audio);
    assert_eq!(scene_audio.len(), 1);
}

#[test]
fn a_reloaded_clip_restarts_the_sources_playing_it_and_no_others() {
    let root = scratch_root();
    let mut clips = Clips::new(&root);
    let coin = clips.load(&AssetPath::new("coin.wav").expect("valid"));
    let wind = clips.load(&AssetPath::new("wind.wav").expect("valid"));
    let mut world = World::new();
    for clip in [coin, wind] {
        spawn_source(
            &mut world,
            AudioSource {
                clip_handle: Some(clip),
                play_on_spawn: true,
                looping: true,
                ..Default::default()
            },
            Vec2::ZERO,
        );
    }
    let mut scene_audio = SceneAudio::default();
    let mut audio = Audio::silent();
    scene_audio.update(&world, Some(&clips), &mut audio);

    scene_audio.restart(&world, coin, &mut audio);
    assert_eq!(scene_audio.len(), 1, "only the coin was forgotten");

    scene_audio.update(&world, Some(&clips), &mut audio);
    assert_eq!(scene_audio.len(), 2, "and it starts again");
}

#[test]
fn a_frame_with_no_store_starts_nothing_and_does_not_panic() {
    // Every frame before the window exists.
    let mut world = World::new();
    spawn_source(
        &mut world,
        AudioSource {
            play_on_spawn: true,
            ..Default::default()
        },
        Vec2::ZERO,
    );
    let mut scene_audio = SceneAudio::default();

    scene_audio.update(&world, None, &mut Audio::silent());

    assert_eq!(scene_audio.len(), 0);
}

#[test]
fn an_app_that_is_not_simulating_starts_nothing() {
    let mut app = App::default();
    let entity = app.world.spawn();
    app.world.insert(entity, Transform2D::default());
    app.world.insert(
        entity,
        AudioSource {
            play_on_spawn: true,
            ..Default::default()
        },
    );
    let (clips, handle) = clips_with_a_coin();
    app.clips = Some(clips);
    app.world
        .get_mut::<AudioSource>(entity)
        .expect("it is there")
        .clip_handle = Some(handle);

    app.update_audio(1.0 / 60.0);

    assert_eq!(app.scene_audio.len(), 0, "the scene is being authored");
}

#[test]
fn a_live_app_starts_the_scene_s_sources() {
    let mut app = App::default().with_simulation();
    let entity = app.world.spawn();
    app.world.insert(entity, Transform2D::default());
    let (clips, handle) = clips_with_a_coin();
    app.clips = Some(clips);
    app.world.insert(
        entity,
        AudioSource {
            clip_handle: Some(handle),
            play_on_spawn: true,
            ..Default::default()
        },
    );

    app.update_audio(1.0 / 60.0);

    assert_eq!(app.scene_audio.len(), 1);
}

#[test]
fn stopping_the_simulation_silences_the_scene() {
    let mut app = App::default().with_simulation();
    let entity = app.world.spawn();
    app.world.insert(entity, Transform2D::default());
    let (clips, handle) = clips_with_a_coin();
    app.clips = Some(clips);
    app.world.insert(
        entity,
        AudioSource {
            clip_handle: Some(handle),
            play_on_spawn: true,
            looping: true,
            ..Default::default()
        },
    );
    app.update_audio(1.0 / 60.0);
    assert_eq!(app.scene_audio.len(), 1);

    app.set_simulating(false);
    app.update_audio(1.0 / 60.0);

    assert_eq!(app.scene_audio.len(), 0);
}
