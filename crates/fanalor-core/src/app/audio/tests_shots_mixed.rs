//! One-shots placed at an entity (`TickAudio::play_at`, stage 160) mixed
//! end to end: heard at an equivalent `AudioSource`'s gains in 2D and in
//! 3D, overlapping when retriggered, following the entity, and keeping its
//! last place once it despawns.

use std::sync::mpsc::{channel, Receiver};

use fanalor_assets::AssetPath;
use fanalor_audio::{Command, Mixer, PlayParams, VoiceId};
use fanalor_render::glam::{Quat, Vec2, Vec3};
use fanalor_scene::{AudioListener, Transform2D, Transform3D};
use fanalor_testkit::scratch_root;

use super::tests3d::spawn_listener_3d;
use super::tests_mixed::{dc_wav, render};
use super::*;
use crate::app::TickAudio;

const FRAME: f32 = 1.0 / 60.0;

/// A live app whose audio feeds a mixer, with `hum.wav` loaded: a second
/// of constant 0.5 at 48 kHz.
pub(super) fn live_app() -> (App, Receiver<Command>, Handle<Clip>) {
    let root = scratch_root().keep();
    std::fs::write(root.join("hum.wav"), dc_wav(16_384, 48_000)).expect("writes the clip");
    let mut clips = Clips::new(&root);
    let hum = clips.load(&AssetPath::new("hum.wav").expect("a valid path"));
    let (sender, commands) = channel();
    let mut app = App::default().with_simulation();
    app.audio = Audio::feeding(sender);
    app.clips = Some(clips);
    (app, commands, hum)
}

/// `play_at` as a tick calls it, then the frame's audio.
pub(super) fn play_at(
    app: &mut App,
    entity: Entity,
    clip: Handle<Clip>,
    range: f32,
    params: PlayParams,
) -> VoiceId {
    let mut tick = TickAudio::new(
        &mut app.audio,
        app.clips.as_ref(),
        &mut app.scene_audio.shots,
    );
    tick.play_at(&app.world, entity, clip, range, params)
}

fn loud(volume: f32) -> PlayParams {
    PlayParams {
        volume,
        ..PlayParams::default()
    }
}

/// Whether `got` is within 1 % of `want`, channel by channel (and within
/// 10⁻⁶ of a channel that should be silent: a hard pan's far ear is
/// `cos(π/2)`, not quite zero in `f32`).
fn within_1_percent(got: (f32, f32), want: (f32, f32)) -> bool {
    let near = |got: f32, want: f32| (got - want).abs() <= 0.01 * want.abs() + 1e-6;
    near(got.0, want.0) && near(got.1, want.1)
}

fn spawn_listener_2d(world: &mut World) {
    let ears = world.spawn();
    world.insert(ears, Transform2D::default());
    world.insert(ears, AudioListener::default());
}

/// What a looping `AudioSource` of `volume` and `range` at `entity`'s
/// place renders at, in an app laid out by `scene`.
fn as_a_source(scene: impl Fn(&mut World) -> Entity, volume: f32, range: f32) -> (f32, f32) {
    let (mut app, commands, hum) = live_app();
    let entity = scene(&mut app.world);
    app.world.insert(
        entity,
        AudioSource {
            clip_handle: Some(hum),
            play_on_spawn: true,
            looping: true,
            volume,
            range,
            ..AudioSource::default()
        },
    );
    app.update_audio(FRAME);
    render(&mut Mixer::new(48_000, 2), &commands, 256)
}

/// What a `play_at` of `volume` and `range` at `entity` renders at.
fn as_a_shot(scene: impl Fn(&mut World) -> Entity, volume: f32, range: f32) -> (f32, f32) {
    let (mut app, commands, hum) = live_app();
    let entity = scene(&mut app.world);
    play_at(&mut app, entity, hum, range, loud(volume));
    app.update_audio(FRAME);
    render(&mut Mixer::new(48_000, 2), &commands, 256)
}

#[test]
fn a_2d_one_shot_is_heard_as_a_source_at_its_place_would_be() {
    let scene = |world: &mut World| {
        spawn_listener_2d(world);
        let entity = world.spawn();
        world.insert(entity, Transform2D::from_translation(Vec2::new(4.0, 3.0)));
        entity
    };
    let source = as_a_source(scene, 0.8, 10.0);
    let shot = as_a_shot(scene, 0.8, 10.0);
    // 5 units out of 10: a quarter; panned by 4 of 10 to the right.
    let angle = (0.4 + 1.0) * std::f32::consts::FRAC_PI_4;
    let want = (
        0.5 * 0.8 * 0.25 * angle.cos(),
        0.5 * 0.8 * 0.25 * angle.sin(),
    );
    assert!(
        within_1_percent(source, want),
        "source {source:?}, want {want:?}"
    );
    assert!(
        within_1_percent(shot, source),
        "shot {shot:?}, source {source:?}"
    );
}

#[test]
fn a_3d_one_shot_is_heard_as_a_source_at_its_place_would_be() {
    // A turned listener, the sound 5 m out and 30° right of ahead.
    let turn = Quat::from_rotation_y(-std::f32::consts::FRAC_PI_2);
    let (s, c) = 30.0_f32.to_radians().sin_cos();
    let scene = |world: &mut World| {
        spawn_listener_3d(world, Transform3D::default().with_rotation(turn));
        let entity = world.spawn();
        world.insert(
            entity,
            Transform3D::from_translation(turn * Vec3::new(5.0 * s, 0.0, -5.0 * c)),
        );
        entity
    };
    let source = as_a_source(scene, 1.0, 10.0);
    let shot = as_a_shot(scene, 1.0, 10.0);
    let angle = 1.5 * std::f32::consts::FRAC_PI_4;
    let want = (0.5 * 0.25 * angle.cos(), 0.5 * 0.25 * angle.sin());
    assert!(
        within_1_percent(source, want),
        "source {source:?}, want {want:?}"
    );
    assert!(
        within_1_percent(shot, source),
        "shot {shot:?}, source {source:?}"
    );
}

#[test]
fn with_no_listener_a_one_shot_plays_unpositioned() {
    let (mut app, commands, hum) = live_app();
    let entity = app.world.spawn();
    app.world
        .insert(entity, Transform3D::from_translation(Vec3::X * 5.0));
    play_at(&mut app, entity, hum, 10.0, loud(0.6));
    app.update_audio(FRAME);
    let centred = 0.5 * 0.6 * std::f32::consts::FRAC_1_SQRT_2;
    let got = render(&mut Mixer::new(48_000, 2), &commands, 256);
    assert!(within_1_percent(got, (centred, centred)), "{got:?}");
    assert_eq!(app.scene_audio.warned, [false, true], "the 3D one said");
}

#[test]
fn a_one_shot_played_from_a_game_s_tick_is_placed() {
    // Through the loop's own `Tick`, as a game calls it.
    let (app, commands, hum) = live_app();
    let mut app = app;
    spawn_listener_2d(&mut app.world);
    let entity = app.world.spawn();
    app.world
        .insert(entity, Transform2D::from_translation(Vec2::new(-5.0, 0.0)));
    let mut app = app.with_update(move |tick| {
        tick.audio
            .play_at(tick.world, entity, hum, 10.0, PlayParams::default());
    });
    app.run_update(FRAME);
    app.update_audio(FRAME);
    // Half way left: a quarter, panned half left.
    let angle = 0.5 * std::f32::consts::FRAC_PI_4;
    let want = (0.5 * 0.25 * angle.cos(), 0.5 * 0.25 * angle.sin());
    let got = render(&mut Mixer::new(48_000, 2), &commands, 256);
    assert!(within_1_percent(got, want), "{got:?}, want {want:?}");
    assert_eq!(app.scene_audio.shots.len(), 1);
}

#[test]
fn retriggering_overlaps_the_sound_still_playing() {
    let (mut app, commands, hum) = live_app();
    spawn_listener_2d(&mut app.world);
    let entity = app.world.spawn();
    app.world
        .insert(entity, Transform2D::from_translation(Vec2::new(5.0, 0.0)));
    let mut mixer = Mixer::new(48_000, 2);
    let first = play_at(&mut app, entity, hum, 10.0, loud(0.5));
    app.update_audio(FRAME);
    let once = render(&mut mixer, &commands, 256);

    let second = play_at(&mut app, entity, hum, 10.0, loud(0.5));
    app.update_audio(FRAME);
    let twice = render(&mut mixer, &commands, 256);
    assert_ne!(first, second, "a voice each");
    assert_eq!(app.scene_audio.shots.len(), 2);
    assert!(
        within_1_percent(twice, (2.0 * once.0, 2.0 * once.1)),
        "two voices summed: {twice:?} against {once:?}"
    );

    // Restarting is stopping the last one first: back to one voice.
    {
        let mut tick = TickAudio::new(
            &mut app.audio,
            app.clips.as_ref(),
            &mut app.scene_audio.shots,
        );
        tick.stop(first);
        tick.stop(second);
    }
    play_at(&mut app, entity, hum, 10.0, loud(0.5));
    app.update_audio(FRAME);
    let restarted = render(&mut mixer, &commands, 4_800);
    assert!(within_1_percent(restarted, once), "{restarted:?}");
    assert_eq!(app.scene_audio.shots.len(), 1);
}

#[test]
fn a_one_shot_follows_its_entity_and_keeps_its_last_place_once_it_despawns() {
    let (mut app, commands, hum) = live_app();
    let listener = spawn_listener_3d(&mut app.world, Transform3D::default());
    let entity = app.world.spawn();
    app.world.insert(
        entity,
        Transform3D::from_translation(Vec3::new(5.0, 0.0, 0.0)),
    );
    let mut mixer = Mixer::new(48_000, 2);
    play_at(&mut app, entity, hum, 10.0, loud(1.0));
    app.update_audio(FRAME);
    // Due right, half way out: a quarter, hard right.
    let right = render(&mut mixer, &commands, 256);
    assert!(within_1_percent(right, (0.0, 0.125)), "{right:?}");

    // It walks to the listener's left: the voice follows.
    app.world.insert(
        entity,
        Transform3D::from_translation(Vec3::new(-5.0, 0.0, 0.0)),
    );
    app.update_audio(FRAME);
    let left = render(&mut mixer, &commands, 4_800);
    assert!(within_1_percent(left, (0.125, 0.0)), "{left:?}");

    // It despawns: the sound plays on from its last place, and turning
    // the listener round still moves it between the ears.
    app.world.despawn(entity);
    app.world.insert(
        listener,
        Transform3D::default().with_rotation(Quat::from_rotation_y(std::f32::consts::PI)),
    );
    app.update_audio(FRAME);
    let turned = render(&mut mixer, &commands, 4_800);
    assert!(within_1_percent(turned, (0.0, 0.125)), "{turned:?}");
    assert_eq!(app.scene_audio.shots.len(), 1, "still sounding");

    // Once its second has played out, it is forgotten.
    for _ in 0..60 {
        app.update_audio(FRAME);
    }
    assert_eq!(app.scene_audio.shots.len(), 0, "played out");
}
