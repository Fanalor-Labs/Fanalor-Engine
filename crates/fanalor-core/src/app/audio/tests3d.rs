//! 3D sources, the 3D listener, and the two dimensions not hearing each
//! other (stage 158).

use std::sync::mpsc::{channel, Receiver};

use fanalor_assets::AssetPath;
use fanalor_audio::{Command, Mixer, PlayParams};
use fanalor_render::glam::{EulerRot, Quat, Vec2, Vec3};
use fanalor_scene::{AudioListener, Transform2D, Transform3D};
use fanalor_testkit::scratch_root;

use super::*;

fn spawn_listener_3d(world: &mut World, transform: Transform3D) -> Entity {
    let entity = world.spawn();
    world.insert(entity, transform);
    world.insert(entity, AudioListener::default());
    entity
}

fn spawn_source_3d(world: &mut World, source: AudioSource, at: Vec3) -> Entity {
    let entity = world.spawn();
    world.insert(entity, Transform3D::from_translation(at));
    world.insert(entity, source);
    entity
}

fn ranged(range: f32) -> AudioSource {
    AudioSource {
        range,
        ..AudioSource::default()
    }
}

/// What `entity`'s source is heard at in `world`, as the frame mixes it.
fn heard_in_world(world: &World, entity: Entity) -> (f32, f32) {
    let source = world.get::<AudioSource>(entity).expect("a source");
    mix_for(source, place_of(world, entity), &Ears::of(world))
}

/// The two channel gains a volume and pan come to, by the mixer's law.
fn gains((volume, pan): (f32, f32)) -> (f32, f32) {
    PlayParams {
        volume,
        pan,
        ..PlayParams::default()
    }
    .gains()
}

/// Turns enough to cover yaw, pitch, roll and a mix of the three.
fn turns() -> Vec<Quat> {
    let d = f32::to_radians;
    vec![
        Quat::IDENTITY,
        Quat::from_rotation_y(d(90.0)),
        Quat::from_rotation_y(d(180.0)),
        Quat::from_rotation_y(d(-135.0)),
        Quat::from_rotation_x(d(45.0)),
        Quat::from_rotation_x(d(-80.0)),
        Quat::from_rotation_z(d(90.0)),
        Quat::from_euler(EulerRot::YXZ, d(37.0), d(-61.0), d(140.0)),
        Quat::from_euler(EulerRot::YXZ, d(-170.0), d(20.0), d(-33.0)),
    ]
}

#[test]
fn a_3d_source_on_the_listener_is_at_full_volume_and_silent_at_range() {
    let mut world = World::new();
    let at = Vec3::new(2.0, 1.0, -3.0);
    spawn_listener_3d(
        &mut world,
        Transform3D::from_translation(at).with_rotation(Quat::from_rotation_y(0.7)),
    );
    let on = spawn_source_3d(
        &mut world,
        AudioSource {
            volume: 0.5,
            range: 10.0,
            ..AudioSource::default()
        },
        at,
    );
    let (volume, pan) = heard_in_world(&world, on);
    assert!((volume - 0.5).abs() < 1e-6, "full volume: {volume}");
    assert_eq!(pan, 0.0, "centred");

    // Exactly silent at its range — 6, 0, 8 is 10 m — and past it.
    let edge = spawn_source_3d(&mut world, ranged(10.0), at + Vec3::new(6.0, 0.0, 8.0));
    let past = spawn_source_3d(&mut world, ranged(10.0), at + Vec3::new(0.0, 40.0, 0.0));
    assert_eq!(heard_in_world(&world, edge).0, 0.0);
    assert_eq!(heard_in_world(&world, past).0, 0.0, "height counts too");
    // Half way out, a quarter: the 2D curve.
    let half = spawn_source_3d(&mut world, ranged(10.0), at + Vec3::new(0.0, -5.0, 0.0));
    assert!((heard_in_world(&world, half).0 - 0.25).abs() < 1e-5);
}

#[test]
fn right_of_the_listener_pans_right_whatever_its_world_rotation() {
    // The reference: an unturned listener, a source 4 m to its right and
    // 3 m ahead. Every turn of the listener, with the source moved to the
    // same place in its frame, must give the same two gains within 1 %.
    let local = Vec3::new(4.0, 0.0, -3.0);
    let listener_at = Vec3::new(3.0, -2.0, 7.0);
    let reference = {
        let mut world = World::new();
        spawn_listener_3d(&mut world, Transform3D::from_translation(listener_at));
        let source = spawn_source_3d(&mut world, ranged(10.0), listener_at + local);
        gains(heard_in_world(&world, source))
    };
    assert!(
        reference.1 > reference.0,
        "it is on the right: {reference:?}"
    );
    for turn in turns() {
        let mut world = World::new();
        spawn_listener_3d(
            &mut world,
            Transform3D::from_translation(listener_at).with_rotation(turn),
        );
        let source = spawn_source_3d(&mut world, ranged(10.0), listener_at + turn * local);
        let (left, right) = gains(heard_in_world(&world, source));
        assert!(right > left, "{turn}: right {right} left {left}");
        assert!(
            (left - reference.0).abs() <= 0.01 * reference.0
                && (right - reference.1).abs() <= 0.01 * reference.1,
            "{turn}: ({left}, {right}) against {reference:?}"
        );
    }
}

#[test]
fn behind_the_listener_is_panned_by_its_side() {
    // Turned to face world +X: its back is −X, its right +Z.
    let mut world = World::new();
    let turn = Quat::from_rotation_y(-std::f32::consts::FRAC_PI_2);
    spawn_listener_3d(&mut world, Transform3D::default().with_rotation(turn));
    let behind_right = spawn_source_3d(&mut world, ranged(10.0), Vec3::new(-4.0, 0.0, 3.0));
    let behind_left = spawn_source_3d(&mut world, ranged(10.0), Vec3::new(-4.0, 0.0, -3.0));
    let ahead_right = spawn_source_3d(&mut world, ranged(10.0), Vec3::new(4.0, 0.0, 3.0));

    let (_, pan) = heard_in_world(&world, behind_right);
    assert!((pan - 0.6).abs() < 1e-4, "right, not flipped: {pan}");
    let (_, pan) = heard_in_world(&world, behind_left);
    assert!((pan + 0.6).abs() < 1e-4, "left: {pan}");
    let mirror = heard_in_world(&world, ahead_right);
    let back = heard_in_world(&world, behind_right);
    assert!(
        (mirror.1 - back.1).abs() < 1e-5,
        "as far as its mirror in front"
    );
    assert!((mirror.0 - back.0).abs() < 1e-5, "and as loud");
}

#[test]
fn a_nan_source_or_listener_is_silent_and_centred() {
    let mut world = World::new();
    let listener = spawn_listener_3d(&mut world, Transform3D::default());
    let lost = spawn_source_3d(&mut world, ranged(10.0), Vec3::new(f32::NAN, 0.0, 1.0));
    assert_eq!(heard_in_world(&world, lost), (0.0, 0.0));

    let fine = spawn_source_3d(&mut world, ranged(10.0), Vec3::new(1.0, 0.0, 0.0));
    world.insert(
        listener,
        Transform3D::from_translation(Vec3::new(0.0, f32::NAN, 0.0)),
    );
    assert_eq!(heard_in_world(&world, fine), (0.0, 0.0), "a NaN position");
    world.insert(
        listener,
        Transform3D::default().with_rotation(Quat::from_xyzw(f32::NAN, 0.0, 0.0, 1.0)),
    );
    assert_eq!(heard_in_world(&world, fine), (0.0, 0.0), "a NaN rotation");
}

#[test]
fn a_2d_source_ignores_a_3d_listener_and_the_reverse() {
    let mut world = World::new();
    // A 3D listener only, right on top of where the 2D source would be.
    spawn_listener_3d(&mut world, Transform3D::default());
    let flat = world.spawn();
    world.insert(flat, Transform2D::from_translation(Vec2::new(5.0, 0.0)));
    world.insert(
        flat,
        AudioSource {
            volume: 0.75,
            range: 10.0,
            ..AudioSource::default()
        },
    );
    let (volume, pan) = heard_in_world(&world, flat);
    assert!((volume - 0.75).abs() < 1e-6, "unpositioned, not attenuated");
    assert_eq!(pan, 0.0, "and not panned");

    // A 2D listener arrives: the 2D source is heard through it, the 3D
    // listener still ignored.
    let ears = world.spawn();
    world.insert(ears, Transform2D::default());
    world.insert(ears, AudioListener::default());
    let (volume, pan) = heard_in_world(&world, flat);
    assert!((volume - 0.75 * 0.25).abs() < 1e-6, "{volume}");
    assert!((pan - 0.5).abs() < 1e-6);

    // A 3D source with only that 2D listener left plays unpositioned.
    let mut world = World::new();
    let ears = world.spawn();
    world.insert(ears, Transform2D::default());
    world.insert(ears, AudioListener::default());
    let deep = spawn_source_3d(&mut world, ranged(10.0), Vec3::new(5.0, 0.0, 0.0));
    assert_eq!(heard_in_world(&world, deep), (1.0, 0.0));
}

#[test]
fn a_source_with_no_transform_plays_unpositioned() {
    let mut world = World::new();
    spawn_listener_3d(&mut world, Transform3D::default());
    let nowhere = world.spawn();
    world.insert(
        nowhere,
        AudioSource {
            volume: 0.6,
            range: 1.0,
            ..AudioSource::default()
        },
    );
    assert_eq!(place_of(&world, nowhere), Place::Nowhere);
    assert_eq!(heard_in_world(&world, nowhere), (0.6, 0.0));
    // Under a 3D parent it is placed where its parent is.
    let rig = world.spawn();
    world.insert(rig, fanalor_scene::SceneId::new());
    world.insert(rig, Transform3D::from_translation(Vec3::new(0.0, 0.0, 0.5)));
    world.insert(nowhere, fanalor_scene::SceneId::new());
    fanalor_scene::hierarchy::set_parent(&mut world, nowhere, rig).expect("a plain reparent");
    assert_eq!(
        place_of(&world, nowhere),
        Place::Space(Vec3::new(0.0, 0.0, 0.5))
    );
    let (volume, _) = heard_in_world(&world, nowhere);
    assert!((volume - 0.6 * 0.25).abs() < 1e-6, "{volume}");
}

#[test]
fn a_despawned_listener_leaves_its_sources_unpositioned() {
    let mut world = World::new();
    let listener = spawn_listener_3d(&mut world, Transform3D::default());
    let source = spawn_source_3d(&mut world, ranged(10.0), Vec3::new(5.0, 0.0, 0.0));
    let (volume, pan) = heard_in_world(&world, source);
    assert!((volume - 0.25).abs() < 1e-6 && pan == 1.0);

    world.despawn(listener);
    assert_eq!(heard_in_world(&world, source), (1.0, 0.0));

    let mut scene_audio = SceneAudio::default();
    scene_audio.warn(&Ears::of(&world), [false, true]);
    assert_eq!(scene_audio.warned, [false, true], "the 3D one said, once");
    spawn_listener_3d(&mut world, Transform3D::default());
    scene_audio.warn(&Ears::of(&world), [false, false]);
    assert_eq!(
        scene_audio.warned,
        [false, false],
        "forgotten on its return"
    );
}

/// A mono 16-bit WAV of `frames` frames, every sample `value`, at 48 kHz.
fn dc_wav(value: i16, frames: u32) -> Vec<u8> {
    let data = frames * 2;
    let mut file = Vec::new();
    file.extend_from_slice(b"RIFF");
    file.extend_from_slice(&(36 + data).to_le_bytes());
    file.extend_from_slice(b"WAVEfmt ");
    file.extend_from_slice(&16u32.to_le_bytes());
    file.extend_from_slice(&1u16.to_le_bytes()); // PCM
    file.extend_from_slice(&1u16.to_le_bytes()); // mono
    file.extend_from_slice(&48_000u32.to_le_bytes());
    file.extend_from_slice(&(48_000u32 * 2).to_le_bytes());
    file.extend_from_slice(&2u16.to_le_bytes());
    file.extend_from_slice(&16u16.to_le_bytes());
    file.extend_from_slice(b"data");
    file.extend_from_slice(&data.to_le_bytes());
    for _ in 0..frames {
        file.extend_from_slice(&value.to_le_bytes());
    }
    file
}

/// Applies what `commands` holds to `mixer`, renders `frames` frames and
/// answers the last one's left and right.
fn render(mixer: &mut Mixer, commands: &Receiver<Command>, frames: usize) -> (f32, f32) {
    for command in commands.try_iter() {
        mixer.apply(command);
    }
    let mut out = vec![0.0; frames * 2];
    mixer.render(&mut out);
    (out[out.len() - 2], out[out.len() - 1])
}

#[test]
fn a_3d_scene_s_source_is_mixed_at_its_gains() {
    // The whole path: a 3D scene in a live app, its source started and
    // moved by the frame's audio, rendered by a real mixer.
    let root = scratch_root();
    std::fs::write(root.join("hum.wav"), dc_wav(16_384, 48_000)).expect("writes the clip");
    let mut clips = Clips::new(&*root);
    let hum = clips.load(&AssetPath::new("hum.wav").expect("a valid path"));
    let (sender, commands) = channel();
    let mut app = App::default().with_simulation();
    app.audio = Audio::feeding(sender);
    app.clips = Some(clips);

    // The listener faces world +X (a quarter turn right), so its right is
    // +Z; the source is 5 m out, 30° right of straight ahead.
    let turn = Quat::from_rotation_y(-std::f32::consts::FRAC_PI_2);
    let listener = spawn_listener_3d(&mut app.world, Transform3D::default().with_rotation(turn));
    let (s, c) = 30.0_f32.to_radians().sin_cos();
    spawn_source_3d(
        &mut app.world,
        AudioSource {
            clip_handle: Some(hum),
            play_on_spawn: true,
            looping: true,
            range: 10.0,
            ..AudioSource::default()
        },
        turn * Vec3::new(5.0 * s, 0.0, -5.0 * c),
    );
    app.update_audio();

    // A quarter of the volume (half the range), panned half right: the
    // gains of an angle of 3/8 of a quarter turn... times the clip's 0.5.
    let angle = 1.5 * std::f32::consts::FRAC_PI_4;
    let (want_left, want_right) = (0.5 * 0.25 * angle.cos(), 0.5 * 0.25 * angle.sin());
    let mut mixer = Mixer::new(48_000, 2);
    let (left, right) = render(&mut mixer, &commands, 256);
    assert!(
        (left - want_left).abs() <= 0.01 * want_left,
        "left {left}, want {want_left}"
    );
    assert!(
        (right - want_right).abs() <= 0.01 * want_right,
        "right {right}, want {want_right}"
    );

    // The listener turns round: the same source is now on its left, and
    // the voice follows within its smoothing.
    app.world.insert(
        listener,
        Transform3D::default().with_rotation(Quat::from_rotation_y(std::f32::consts::FRAC_PI_2)),
    );
    app.update_audio();
    let (left, right) = render(&mut mixer, &commands, 4_800);
    assert!(
        (left - want_right).abs() <= 0.01 * want_right,
        "left {left}"
    );
    assert!(
        (right - want_left).abs() <= 0.01 * want_left,
        "right {right}"
    );
}
