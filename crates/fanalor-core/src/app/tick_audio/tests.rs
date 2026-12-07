//! What a tick may do to the sound: the calls, run against a silent `Audio`.

use super::*;
use fanalor_assets::AssetPath;
use fanalor_testkit::scratch_root;

#[test]
fn a_tick_with_no_store_behind_it_still_issues_ids() {
    // Every headless test, and the frames before the window exists.
    let mut audio = Audio::silent();
    let mut shots = Shots::default();
    let mut tick = TickAudio::new(&mut audio, None, &mut shots);

    let first = tick.play(Handle::forge(0, 0));
    let second = tick.play(Handle::forge(0, 0));

    assert_ne!(first, second);
    tick.stop(first);
    tick.stop_all();
    assert!(tick.is_silent());
}

#[test]
fn a_handle_that_resolves_to_nothing_plays_silence_rather_than_panicking() {
    // A forged handle names a slot the store never allocated. `Clips::get`
    // would panic on it; the tick path must not.
    let root = scratch_root();
    let clips = Clips::new(&root);
    let mut audio = Audio::silent();
    let mut shots = Shots::default();
    let mut tick = TickAudio::new(&mut audio, Some(&clips), &mut shots);

    let voice = tick.play(Handle::forge(9, 3));

    tick.stop(voice);
}

#[test]
fn a_loaded_clip_is_what_gets_played() {
    let root = scratch_root();
    let mut clips = Clips::new(&root);
    let handle = clips.load(&AssetPath::new("missing.wav").expect("valid"));
    let mut audio = Audio::silent();
    let mut shots = Shots::default();
    let mut tick = TickAudio::new(&mut audio, Some(&clips), &mut shots);

    let voice = tick.play_with(
        handle,
        PlayParams {
            looping: true,
            ..Default::default()
        },
    );

    tick.stop(voice);
}

#[test]
fn a_tick_can_duck_a_bus_and_read_it_back() {
    let mut audio = Audio::silent();
    let mut shots = Shots::default();
    let mut tick = TickAudio::new(&mut audio, None, &mut shots);
    let music = tick.bus("music");

    tick.set_bus_volume(music, 0.3, Duration::from_millis(250));

    assert_eq!(tick.bus_volume(music), 0.3, "the target, not the ramp");
}

#[test]
fn a_cross_fade_is_two_calls() {
    let mut audio = Audio::silent();
    let mut shots = Shots::default();
    let mut tick = TickAudio::new(&mut audio, None, &mut shots);
    let over = Duration::from_secs(1);

    let old = tick.play(Handle::forge(0, 0));
    tick.fade_out(old, over);
    let new = tick.play_fading_in(Handle::forge(0, 0), PlayParams::default(), over);

    assert_ne!(old, new);
}

#[test]
fn music_named_every_frame_starts_once_and_another_track_replaces_it() {
    let root = scratch_root();
    let mut clips = Clips::new(&root);
    let calm = clips.load(&AssetPath::new("calm.wav").expect("valid"));
    let storm = clips.load(&AssetPath::new("storm.wav").expect("valid"));
    let mut audio = Audio::silent();
    let mut shots = Shots::default();
    let mut tick = TickAudio::new(&mut audio, Some(&clips), &mut shots);
    let fade = Duration::from_secs(2);

    let first = tick.play_music(calm, fade);
    let again = tick.play_music(calm, fade);
    let next = tick.play_music(storm, fade);

    assert_eq!(first, again, "the same track keeps playing");
    assert_ne!(next, first, "a new one cross-fades in");
    assert_eq!(tick.music(), Some(next));
    tick.stop_music(fade);
    assert_eq!(tick.music(), None);
}
