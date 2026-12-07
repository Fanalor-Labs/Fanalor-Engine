//! A 3D scene's source mixed end to end: started and moved by the frame's
//! audio, rendered by a real mixer fed through `Audio::feeding`.

use std::sync::mpsc::{channel, Receiver};

use fanalor_assets::AssetPath;
use fanalor_audio::{Command, Mixer};
use fanalor_render::glam::{Quat, Vec3};
use fanalor_scene::Transform3D;
use fanalor_testkit::scratch_root;

use super::tests3d::{spawn_listener_3d, spawn_source_3d};
use super::*;

/// A mono 16-bit WAV of `frames` frames, every sample `value`, at 48 kHz.
pub(super) fn dc_wav(value: i16, frames: u32) -> Vec<u8> {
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
pub(super) fn render(mixer: &mut Mixer, commands: &Receiver<Command>, frames: usize) -> (f32, f32) {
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
    app.update_audio(1.0 / 60.0);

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
    app.update_audio(1.0 / 60.0);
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
