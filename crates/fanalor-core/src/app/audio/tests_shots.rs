//! What the frame keeps of the one-shots placed at entities (stage 160):
//! how long it follows them, what stops following them, and the places it
//! cannot hear them from.

use std::time::Duration;

use fanalor_audio::{Command, PlayParams};
use fanalor_render::glam::{Vec2, Vec3};
use fanalor_scene::{Transform2D, Transform3D};

use super::tests3d::spawn_listener_3d;
use super::tests_shots_mixed::{live_app, play_at};
use super::*;
use crate::app::TickAudio;

const FRAME: f32 = 1.0 / 60.0;

fn spawn_at(world: &mut World, at: Vec3) -> Entity {
    let entity = world.spawn();
    world.insert(entity, Transform3D::from_translation(at));
    entity
}

#[test]
fn a_shot_is_followed_for_its_clip_s_length_at_its_pitch() {
    let (mut app, _commands, hum) = live_app();
    spawn_listener_3d(&mut app.world, Transform3D::default());
    let entity = spawn_at(&mut app.world, Vec3::X);
    let fast = PlayParams {
        pitch: 2.0,
        ..PlayParams::default()
    };
    play_at(&mut app, entity, hum, 10.0, fast);
    play_at(&mut app, entity, hum, 10.0, PlayParams::default());
    assert_eq!(app.scene_audio.shots.len(), 2);

    // Half a second and a frame: the doubled one has played out.
    for _ in 0..32 {
        app.update_audio(FRAME);
    }
    assert_eq!(app.scene_audio.shots.len(), 1, "the 0.5 s one is gone");
    for _ in 0..30 {
        app.update_audio(FRAME);
    }
    assert_eq!(app.scene_audio.shots.len(), 0, "and the 1 s one");
}

#[test]
fn a_clip_that_resolves_to_nothing_still_issues_an_id_and_is_not_followed() {
    let mut world = World::new();
    let entity = spawn_at(&mut world, Vec3::ZERO);
    let mut audio = Audio::silent();
    let mut shots = Shots::default();
    let mut tick = TickAudio::new(&mut audio, None, &mut shots);
    let first = tick.play_at(
        &world,
        entity,
        Handle::forge(0, 0),
        10.0,
        PlayParams::default(),
    );
    let second = tick.play_at(
        &world,
        entity,
        Handle::forge(0, 0),
        10.0,
        PlayParams::default(),
    );
    assert_ne!(first, second);
    assert!(shots.is_empty(), "silence has no length to follow");
}

#[test]
fn stopping_a_shot_or_everything_stops_following_it() {
    let (mut app, _commands, hum) = live_app();
    let entity = spawn_at(&mut app.world, Vec3::ZERO);
    let one = play_at(&mut app, entity, hum, 10.0, PlayParams::default());
    play_at(&mut app, entity, hum, 10.0, PlayParams::default());
    let mut tick = TickAudio::new(
        &mut app.audio,
        app.clips.as_ref(),
        &mut app.scene_audio.shots,
    );
    tick.stop(one);
    assert_eq!(app.scene_audio.shots.len(), 1);

    let mut tick = TickAudio::new(
        &mut app.audio,
        app.clips.as_ref(),
        &mut app.scene_audio.shots,
    );
    tick.stop_all();
    assert_eq!(app.scene_audio.shots.len(), 0);
}

#[test]
fn stopping_the_simulation_forgets_every_shot() {
    let (mut app, _commands, hum) = live_app();
    let entity = spawn_at(&mut app.world, Vec3::ZERO);
    play_at(&mut app, entity, hum, 10.0, PlayParams::default());
    app.update_audio(FRAME);
    assert_eq!(app.scene_audio.shots.len(), 1);

    app.set_simulating(false);
    app.update_audio(FRAME);
    assert_eq!(app.scene_audio.shots.len(), 0);
}

#[test]
fn a_looping_request_plays_once() {
    let (mut app, _commands, hum) = live_app();
    let entity = spawn_at(&mut app.world, Vec3::ZERO);
    let looping = PlayParams {
        looping: true,
        ..PlayParams::default()
    };
    play_at(&mut app, entity, hum, 10.0, looping);
    for _ in 0..62 {
        app.update_audio(FRAME);
    }
    assert_eq!(app.scene_audio.shots.len(), 0, "a second, then done");
}

#[test]
fn an_entity_already_gone_plays_unpositioned_and_is_not_followed() {
    let (mut app, _commands, hum) = live_app();
    let entity = spawn_at(&mut app.world, Vec3::ZERO);
    app.world.despawn(entity);
    play_at(&mut app, entity, hum, 10.0, PlayParams::default());
    assert_eq!(app.scene_audio.shots.len(), 0);
}

#[test]
fn a_shot_at_no_finite_place_is_silent_and_said_once_in_either_dimension() {
    let (mut app, _commands, hum) = live_app();
    spawn_listener_3d(&mut app.world, Transform3D::default());
    let deep = spawn_at(&mut app.world, Vec3::new(f32::NAN, 0.0, 0.0));
    let flat = app.world.spawn();
    app.world.insert(
        flat,
        Transform2D::from_translation(Vec2::new(0.0, f32::INFINITY)),
    );
    let ears = app.world.spawn();
    app.world.insert(ears, Transform2D::default());
    app.world
        .insert(ears, fanalor_scene::AudioListener::default());
    let ears = Ears::of(&app.world);
    let loudness = Loudness {
        volume: 1.0,
        range: 10.0,
    };
    assert_eq!(
        mix_for(loudness, place_of(&app.world, deep), &ears),
        (0.0, 0.0)
    );
    assert_eq!(
        mix_for(loudness, place_of(&app.world, flat), &ears),
        (0.0, 0.0)
    );

    play_at(&mut app, deep, hum, 10.0, PlayParams::default());
    play_at(&mut app, deep, hum, 10.0, PlayParams::default());
    play_at(&mut app, flat, hum, 10.0, PlayParams::default());
    app.update_audio(FRAME);
    let said = app.scene_audio.shots.said_not_finite();
    assert_eq!(said.len(), 2, "each entity once: {said:?}");
    assert!(said.contains(&deep) && said.contains(&flat));

    // Finite again: forgotten, so a second fault is said too.
    app.world
        .insert(deep, Transform3D::from_translation(Vec3::ONE));
    app.update_audio(FRAME);
    let said = app.scene_audio.shots.said_not_finite();
    assert!(!said.contains(&deep) && said.contains(&flat), "{said:?}");

    // A range of zero is heard wherever it is: nothing to say.
    let (mut app, _commands, hum) = live_app();
    let lost = spawn_at(&mut app.world, Vec3::NAN);
    play_at(&mut app, lost, hum, 0.0, PlayParams::default());
    assert!(app.scene_audio.shots.said_not_finite().is_empty());
}

#[test]
fn a_pitch_of_zero_or_less_plays_nothing_and_is_said_once() {
    let (mut app, commands, hum) = live_app();
    spawn_listener_3d(&mut app.world, Transform3D::default());
    let entity = spawn_at(&mut app.world, Vec3::X);
    let held = |pitch: f32| PlayParams {
        pitch,
        ..PlayParams::default()
    };
    let zero = play_at(&mut app, entity, hum, 10.0, held(0.0));
    let below = play_at(&mut app, entity, hum, 10.0, held(-1.0));
    assert_ne!(zero, below, "each still issues an id");
    assert_eq!(app.scene_audio.shots.len(), 0, "nothing to follow");
    assert!(app.scene_audio.shots.said_pitch());
    let played: Vec<usize> = commands
        .try_iter()
        .filter_map(|command| match command {
            Command::Play { clip, .. } => Some(clip.frames()),
            _ => None,
        })
        .collect();
    assert_eq!(played, vec![0, 0], "silence, ended at once");

    // A pitch that is not a number plays at the clip's own speed, as
    // `PlayParams::speed` reads it.
    play_at(&mut app, entity, hum, 10.0, held(f32::NAN));
    assert_eq!(app.scene_audio.shots.len(), 1);
}

#[test]
fn a_shot_faded_out_is_followed_only_while_it_fades() {
    let (mut app, _commands, hum) = live_app();
    let entity = spawn_at(&mut app.world, Vec3::ZERO);
    let fading = play_at(&mut app, entity, hum, 10.0, PlayParams::default());
    play_at(&mut app, entity, hum, 10.0, PlayParams::default());
    let mut tick = TickAudio::new(
        &mut app.audio,
        app.clips.as_ref(),
        &mut app.scene_audio.shots,
    );
    tick.fade_out(fading, Duration::from_millis(250));
    for _ in 0..10 {
        app.update_audio(FRAME);
    }
    assert_eq!(app.scene_audio.shots.len(), 2, "still fading");
    for _ in 0..7 {
        app.update_audio(FRAME);
    }
    assert_eq!(app.scene_audio.shots.len(), 1, "the faded one is forgotten");
}
