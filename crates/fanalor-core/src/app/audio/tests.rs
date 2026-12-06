use super::*;
use fanalor_assets::AssetPath;
use fanalor_render::glam::Vec2;
use fanalor_scene::{AudioListener, Transform2D};
use fanalor_testkit::scratch_root;

/// A store holding one clip under `coin.wav`.
///
/// The file is not there, so the clip is silent — which is all these tests
/// need. What is being tested is which voices exist and where they are,
/// and that is decided before a sample is read.
fn clips_with_a_coin() -> (Clips, fanalor_assets::Handle<fanalor_audio::Clip>) {
    let mut clips = Clips::new(scratch_root().keep());
    let handle = clips.load(&AssetPath::new("coin.wav").expect("a valid path"));
    (clips, handle)
}

fn spawn_source(world: &mut World, source: AudioSource, at: Vec2) -> Entity {
    let entity = world.spawn();
    world.insert(entity, Transform2D::from_translation(at));
    world.insert(entity, source);
    entity
}

fn spawn_listener(world: &mut World, at: Vec2) -> Entity {
    let entity = world.spawn();
    world.insert(entity, Transform2D::from_translation(at));
    world.insert(entity, AudioListener::default());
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

    app.update_audio();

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

    app.update_audio();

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
    app.update_audio();
    assert_eq!(app.scene_audio.len(), 1);

    app.set_simulating(false);
    app.update_audio();

    assert_eq!(app.scene_audio.len(), 0);
}
