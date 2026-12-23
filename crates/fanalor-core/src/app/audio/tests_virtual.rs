//! Sources beyond their range hold no voice and keep their place in the
//! clip; the music is the last voice the mixer takes (#258,
//! docs/decisions/d163-*.md). Mixed end to end: the frame's audio feeds a
//! real mixer rendered in step with it, a frame's samples per frame.

use std::sync::mpsc::{channel, Receiver};
use std::time::Duration;

use fanalor_assets::AssetPath;
use fanalor_audio::{Command, Mixer, PlayParams};
use fanalor_render::glam::{Vec2, Vec3};
use fanalor_scene::{AudioListener, Transform2D, Transform3D};
use fanalor_testkit::{scratch_root, Scratch};

use super::tests::{clips_with_a_coin, spawn_source};
use super::tests3d::{spawn_listener_3d, spawn_source_3d};
use super::tests_mixed::{dc_wav, render};
use super::*;

/// The device's rate and a frame's worth of it at 60 frames a second.
const RATE: u32 = 48_000;
const FRAME: usize = 800;
const DELTA: f32 = 1.0 / 60.0;

/// The largest sample [`ramp_wav`] writes, of 32 768.
const RAMP_TOP: f32 = 30_000.0;

/// A mono 16-bit WAV of `frames` frames at 48 kHz whose sample is its own
/// place in the clip: frame `i` reads `i / frames` of [`RAMP_TOP`].
fn ramp_wav(frames: u32) -> Vec<u8> {
    let mut file = dc_wav(0, frames);
    let data = file.len() - frames as usize * 2;
    for i in 0..frames {
        let value = (i as f32 / frames as f32 * RAMP_TOP).round() as i16;
        let at = data + i as usize * 2;
        file[at..at + 2].copy_from_slice(&value.to_le_bytes());
    }
    file
}

/// The frame of a [`ramp_wav`] of `frames` frames a centred, unattenuated
/// voice reading it puts `left` in the left ear at.
fn place_in_ramp(left: f32, frames: u32) -> f32 {
    let sample = left / std::f32::consts::FRAC_1_SQRT_2;
    sample * 32_768.0 / RAMP_TOP * frames as f32
}

/// A live app whose audio feeds a mixer, with `wav` as `sound.wav`.
struct Rig {
    app: App,
    mixer: Mixer,
    commands: Receiver<Command>,
    clip: fanalor_assets::Handle<Clip>,
    _root: Scratch,
}

impl Rig {
    fn new(wav: Vec<u8>) -> Self {
        let root = scratch_root();
        std::fs::write(root.join("sound.wav"), wav).expect("writes the clip");
        let mut clips = Clips::new(&*root);
        let clip = clips.load(&AssetPath::new("sound.wav").expect("a valid path"));
        let (sender, commands) = channel();
        let mut app = App::default().with_simulation();
        app.audio = Audio::feeding(sender);
        app.clips = Some(clips);
        Self {
            app,
            mixer: Mixer::new(RATE, 2),
            commands,
            clip,
            _root: root,
        }
    }

    /// A live app whose audio feeds a mixer, with `wav` as `sound.wav` and
    /// the clip it plays `sound.clip.ron`, streaming it.
    fn streamed(wav: Vec<u8>) -> Self {
        let mut rig = Self::new(wav);
        std::fs::write(
            rig._root.join("sound.clip.ron"),
            r#"(version: 1, file: "sound.wav", stream: true)"#,
        )
        .expect("writes the settings");
        let clips = rig.app.clips.as_mut().expect("a store");
        rig.clip = clips.load(&AssetPath::new("sound.clip.ron").expect("a valid path"));
        rig
    }

    /// One frame: the scene's audio, then a frame of samples. The last
    /// frame's left and right.
    fn frame(&mut self) -> (f32, f32) {
        self.app.update_audio(DELTA);
        render(&mut self.mixer, &self.commands, FRAME)
    }

    fn source(&self, looping: bool, range: f32) -> AudioSource {
        AudioSource {
            clip_handle: Some(self.clip),
            play_on_spawn: true,
            looping,
            range,
            ..AudioSource::default()
        }
    }

    fn listener_2d(&mut self) {
        let entity = self.app.world.spawn();
        self.app.world.insert(entity, Transform2D::default());
        self.app.world.insert(entity, AudioListener::default());
    }

    fn move_2d(&mut self, entity: Entity, at: Vec2) {
        self.app
            .world
            .insert(entity, Transform2D::from_translation(at));
    }

    /// Starts the clip as the music, looping, as a tick would.
    fn music(&mut self) {
        let clip = self
            .app
            .clips
            .as_ref()
            .and_then(|clips| clips.try_get(self.clip))
            .cloned()
            .expect("the clip decoded");
        let params = PlayParams::new().with_looping(true);
        self.app.audio.play_music(&clip, params, Duration::ZERO);
    }
}

/// The music's level in each ear: the DC clip's 0.5, centred.
fn music_level() -> f32 {
    0.5 * std::f32::consts::FRAC_1_SQRT_2
}

#[test]
fn sixty_four_far_loops_leave_the_music_playing() {
    // The issue's smallest example: music, then a mixer's worth of loops
    // a kilometre beyond their range.
    let mut rig = Rig::new(dc_wav(16_384, 48_000));
    rig.listener_2d();
    rig.music();
    for _ in 0..64 {
        let source = rig.source(true, 10.0);
        spawn_source(&mut rig.app.world, source, Vec2::new(1_000.0, 0.0));
    }

    let (left, right) = rig.frame();

    assert_eq!(rig.mixer.voices(), 1, "only the music holds a voice");
    assert!((left - music_level()).abs() < 0.005, "left {left}");
    assert!((right - music_level()).abs() < 0.005, "right {right}");
    assert_eq!(rig.app.scene_audio.len(), 64, "every loop is started");
    assert_eq!(rig.app.scene_audio.voiced(), 0, "and none holds a voice");
}

#[test]
fn sixty_four_far_3d_loops_leave_the_music_playing() {
    let mut rig = Rig::new(dc_wav(16_384, 48_000));
    spawn_listener_3d(&mut rig.app.world, Transform3D::default());
    rig.music();
    for _ in 0..64 {
        let source = rig.source(true, 10.0);
        spawn_source_3d(&mut rig.app.world, source, Vec3::new(0.0, 0.0, -1_000.0));
    }

    let (left, _) = rig.frame();

    assert_eq!(rig.mixer.voices(), 1, "only the music holds a voice");
    assert!((left - music_level()).abs() < 0.005, "left {left}");
}

#[test]
fn a_full_mixer_of_near_loops_takes_none_of_the_music() {
    // Stealing, end to end: sixty-four loops all in range fill the mixer,
    // and the one taken for each is a loop, never the music.
    let mut rig = Rig::new(dc_wav(16_384, 48_000));
    rig.listener_2d();
    rig.music();
    for _ in 0..64 {
        let source = rig.source(true, 10.0);
        spawn_source(&mut rig.app.world, source, Vec2::new(9.9, 0.0));
    }

    rig.frame();
    assert_eq!(rig.mixer.voices(), 64);
    let music = rig.app.audio.music().expect("the music is playing");
    rig.mixer.apply(Command::Stop {
        id: music,
        over: Duration::ZERO,
        curve: fanalor_audio::Curve::Linear,
    });
    assert_eq!(rig.mixer.voices(), 63, "the music was still there to stop");
}

#[test]
fn a_loop_out_of_range_frees_its_voice_and_comes_back_where_it_would_be() {
    let frames = 48_000;
    let mut rig = Rig::new(ramp_wav(frames));
    rig.listener_2d();
    let source = rig.source(true, 10.0);
    let entity = spawn_source(&mut rig.app.world, source, Vec2::ZERO);
    rig.frame();
    assert_eq!(rig.mixer.voices(), 1);

    rig.move_2d(entity, Vec2::new(500.0, 0.0));
    for _ in 0..89 {
        rig.frame();
        assert_eq!(rig.mixer.voices(), 0, "far, it holds no voice");
    }

    // Ninety frames in: a second and a half, so the one-second loop has
    // wrapped once. Back on the listener it reads where it would be.
    rig.move_2d(entity, Vec2::ZERO);
    let (left, _) = rig.frame();
    assert_eq!(rig.mixer.voices(), 1, "near again, it has a voice");
    let want = ((90 * FRAME + FRAME - 1) % frames as usize) as f32;
    let got = place_in_ramp(left, frames);
    assert!((got - want).abs() < 8.0, "at frame {got}, want {want}");
}

#[test]
fn a_one_shot_that_ends_while_far_is_not_heard_again() {
    // Half a second long; it leaves at once and is gone for a second.
    let mut rig = Rig::new(dc_wav(16_384, 24_000));
    rig.listener_2d();
    let source = rig.source(false, 10.0);
    let entity = spawn_source(&mut rig.app.world, source, Vec2::ZERO);
    rig.frame();
    assert_eq!(rig.mixer.voices(), 1);

    rig.move_2d(entity, Vec2::new(500.0, 0.0));
    rig.frame();
    assert_eq!(rig.mixer.voices(), 0, "far, it holds no voice");
    for _ in 0..60 {
        rig.frame();
    }

    rig.move_2d(entity, Vec2::ZERO);
    let (left, _) = rig.frame();
    assert_eq!(rig.mixer.voices(), 0, "it ended while far");
    assert_eq!(left, 0.0);
    assert_eq!(
        rig.app.scene_audio.len(),
        1,
        "and is still started: on spawn means once"
    );
}

#[test]
fn a_one_shot_begun_far_is_heard_from_where_it_has_got_to() {
    // A one-second ramp, spawned out of range: no voice until it comes
    // near, then the rest of it, then nothing.
    let frames = 48_000;
    let mut rig = Rig::new(ramp_wav(frames));
    rig.listener_2d();
    let source = rig.source(false, 10.0);
    let entity = spawn_source(&mut rig.app.world, source, Vec2::new(0.0, -300.0));
    for _ in 0..30 {
        rig.frame();
        assert_eq!(rig.mixer.voices(), 0);
    }

    rig.move_2d(entity, Vec2::ZERO);
    let (left, _) = rig.frame();
    let want = (30 * FRAME + FRAME - 1) as f32;
    let got = place_in_ramp(left, frames);
    assert!((got - want).abs() < 8.0, "at frame {got}, want {want}");

    for _ in 0..30 {
        rig.frame();
    }
    assert_eq!(rig.mixer.voices(), 0, "it played its second out");
}

#[test]
fn the_edge_of_range_does_not_take_and_give_back_a_voice_every_frame() {
    let mut rig = Rig::new(dc_wav(16_384, 48_000));
    rig.listener_2d();
    let source = rig.source(true, 10.0);
    let entity = spawn_source(&mut rig.app.world, source, Vec2::ZERO);
    rig.frame();

    rig.move_2d(entity, Vec2::new(10.5, 0.0));
    rig.frame();
    assert_eq!(
        rig.mixer.voices(),
        1,
        "just past its range it keeps its voice"
    );

    rig.move_2d(entity, Vec2::new(11.5, 0.0));
    rig.frame();
    assert_eq!(rig.mixer.voices(), 0, "well past it, it lets it go");

    rig.move_2d(entity, Vec2::new(10.5, 0.0));
    rig.frame();
    assert_eq!(
        rig.mixer.voices(),
        0,
        "and coming back to the edge does not take one"
    );

    rig.move_2d(entity, Vec2::new(9.5, 0.0));
    rig.frame();
    assert_eq!(rig.mixer.voices(), 1, "inside its range it takes one again");
}

#[test]
fn a_source_heard_everywhere_or_flat_keeps_its_voice_however_far() {
    let mut rig = Rig::new(dc_wav(16_384, 48_000));
    // No listener: a ranged source is heard flat, so it is never far.
    let source = rig.source(true, 10.0);
    spawn_source(&mut rig.app.world, source, Vec2::new(1_000.0, 0.0));
    rig.frame();
    assert_eq!(rig.mixer.voices(), 1, "flat, for want of a listener");

    // A listener, and a second source of range zero just as far.
    rig.listener_2d();
    let source = rig.source(true, 0.0);
    spawn_source(&mut rig.app.world, source, Vec2::new(1_000.0, 0.0));
    rig.frame();
    assert_eq!(
        rig.mixer.voices(),
        1,
        "the ranged one lets go; the one of range zero is heard everywhere"
    );
}

#[test]
fn a_3d_loop_out_of_range_frees_its_voice_and_takes_one_when_near() {
    let mut rig = Rig::new(dc_wav(16_384, 48_000));
    spawn_listener_3d(&mut rig.app.world, Transform3D::default());
    let source = rig.source(true, 10.0);
    let entity = spawn_source_3d(&mut rig.app.world, source, Vec3::new(0.0, 0.0, -50.0));
    rig.frame();
    assert_eq!(rig.mixer.voices(), 0);

    rig.app.world.insert(
        entity,
        Transform3D::from_translation(Vec3::new(0.0, 3.0, -4.0)),
    );
    rig.frame();
    assert_eq!(rig.mixer.voices(), 1);
}

/// Applies what `commands` holds to `mixer` and renders `frames` frames:
/// every left sample.
fn render_left(mixer: &mut Mixer, commands: &Receiver<Command>, frames: usize) -> Vec<f32> {
    for command in commands.try_iter() {
        mixer.apply(command);
    }
    let mut out = vec![0.0; frames * 2];
    mixer.render(&mut out);
    out.into_iter().step_by(2).collect()
}

#[test]
fn a_voice_taken_back_rises_from_silence_rather_than_starting_loud() {
    // A listener put on a loud loop in one frame (a respawn, a door):
    // the voice it takes back ramps in rather than starting mid-waveform
    // at full gain.
    let mut rig = Rig::new(dc_wav(16_384, 48_000));
    rig.listener_2d();
    let source = rig.source(true, 10.0);
    let entity = spawn_source(&mut rig.app.world, source, Vec2::new(500.0, 0.0));
    rig.frame();
    assert_eq!(rig.mixer.voices(), 0);

    rig.move_2d(entity, Vec2::ZERO);
    rig.app.update_audio(DELTA);
    let left = render_left(&mut rig.mixer, &rig.commands, FRAME);

    let level = music_level();
    assert!(
        left[0] < 0.05 * level,
        "it starts near silence: {}",
        left[0]
    );
    let steepest = left
        .windows(2)
        .map(|pair| (pair[1] - pair[0]).abs())
        .fold(0.0, f32::max);
    assert!(steepest < 0.01 * level, "no step: {steepest}");
    assert!(
        (left[FRAME - 1] - level).abs() < 0.005,
        "then it is heard whole"
    );
}

#[test]
fn a_frame_takes_back_only_a_few_streamed_voices() {
    let mut rig = Rig::streamed(dc_wav(16_384, 48_000));
    rig.listener_2d();
    let mut sources = Vec::new();
    for _ in 0..5 {
        let source = rig.source(true, 10.0);
        sources.push(spawn_source(
            &mut rig.app.world,
            source,
            Vec2::new(500.0, 0.0),
        ));
    }
    rig.frame();
    assert_eq!(rig.mixer.voices(), 0);

    for &entity in &sources {
        rig.move_2d(entity, Vec2::ZERO);
    }
    let mut taken = Vec::new();
    for _ in 0..3 {
        rig.frame();
        taken.push(rig.app.scene_audio.voiced());
    }
    assert_eq!(taken, vec![2, 4, 5], "two streams opened a frame");
}

#[test]
fn a_clip_of_no_known_length_keeps_its_voice_however_far() {
    // The coin is not on disk: a clip of no frames, whose place cannot be
    // worked out — the case of a stream that declared no length.
    let (clips, handle) = clips_with_a_coin();
    let mut world = World::new();
    let listener = world.spawn();
    world.insert(listener, Transform2D::default());
    world.insert(listener, AudioListener::default());
    spawn_source(
        &mut world,
        AudioSource {
            clip_handle: Some(handle),
            play_on_spawn: true,
            looping: true,
            range: 10.0,
            ..AudioSource::default()
        },
        Vec2::new(1_000.0, 0.0),
    );
    let mut scene_audio = SceneAudio::default();
    let mut audio = Audio::silent();

    scene_audio.update(&world, Some(&clips), &mut audio);
    scene_audio.update(&world, Some(&clips), &mut audio);

    assert_eq!(scene_audio.voiced(), 1);
}

#[test]
fn the_scene_s_clock_keeps_the_time_a_clamped_frame_left_out() {
    let mut scene_audio = SceneAudio::default();
    scene_audio.elapse(0.5);
    assert_eq!(scene_audio.clock, 0.5, "with no wall clock, the delta");

    scene_audio.note_wall(Duration::from_secs(10));
    scene_audio.elapse(0.25);
    assert_eq!(scene_audio.clock, 0.75, "the first wall reading has no gap");

    // A two-second hitch the frame's delta clamped to a quarter second.
    scene_audio.note_wall(Duration::from_secs(12));
    scene_audio.elapse(0.25);
    assert_eq!(scene_audio.clock, 2.75);
}
