//! Which voice a full mixer takes for a new one: the one heard least, a
//! placed sound before one heard everywhere, the music last, the oldest of
//! equals (#258, docs/decisions/d163-*.md).

use std::sync::mpsc::channel;

use super::*;
use crate::audio::Audio;

const RATE: u32 = 8;

/// A long hard-left voice at `volume` and `priority`, started under `raw`.
fn play(mixer: &mut Mixer, raw: u64, volume: f32, priority: u8) -> VoiceId {
    let id = VoiceId::forge(raw);
    mixer.apply(Command::Play {
        id,
        clip: Clip::new(vec![0.5; 64], 1, RATE),
        feed: None,
        params: PlayParams::new()
            .with_pan(-1.0)
            .with_volume(volume)
            .with_priority(priority),
        fade_in: Duration::ZERO,
        curve: Curve::Linear,
    });
    id
}

/// Whether `id` was still in `mixer`: stopping it takes one voice out.
fn was_there(mixer: &mut Mixer, id: VoiceId) -> bool {
    let before = mixer.voices();
    mixer.apply(Command::Stop {
        id,
        over: Duration::ZERO,
        curve: Curve::Linear,
    });
    mixer.voices() < before
}

const DEFAULT: u8 = PlayParams::DEFAULT_PRIORITY;

#[test]
fn a_full_mixer_takes_the_voice_heard_least() {
    let mut mixer = Mixer::with_capacity(RATE, 2, 3);
    let oldest = play(&mut mixer, 1, 1.0, DEFAULT);
    let quiet = play(&mut mixer, 2, 0.1, DEFAULT);
    let loud = play(&mut mixer, 3, 1.0, DEFAULT);

    play(&mut mixer, 4, 1.0, DEFAULT);

    assert!(!was_there(&mut mixer, quiet), "the quiet one went");
    assert!(was_there(&mut mixer, oldest), "not the oldest");
    assert!(was_there(&mut mixer, loud));
}

#[test]
fn heard_least_counts_a_gain_change() {
    let mut mixer = Mixer::with_capacity(RATE, 2, 3);
    let oldest = play(&mut mixer, 1, 0.5, DEFAULT);
    let faded = play(&mut mixer, 2, 1.0, DEFAULT);
    mixer.apply(Command::SetGain {
        id: faded,
        volume: 0.0,
        pan: 0.0,
    });
    play(&mut mixer, 3, 0.5, DEFAULT);

    play(&mut mixer, 4, 0.5, DEFAULT);

    assert!(
        !was_there(&mut mixer, faded),
        "moved out of earshot, it went"
    );
    assert!(was_there(&mut mixer, oldest));
}

#[test]
fn heard_least_counts_the_bus_a_voice_plays_on() {
    let mut mixer = Mixer::with_capacity(RATE, 2, 2);
    let quiet_bus = BusId::from_index(3);
    mixer.apply(Command::SetBusVolume {
        bus: quiet_bus,
        volume: 0.1,
        over: Duration::ZERO,
    });
    let on_master = play(&mut mixer, 1, 1.0, DEFAULT);
    let on_quiet = VoiceId::forge(2);
    mixer.apply(Command::Play {
        id: on_quiet,
        clip: Clip::new(vec![0.5; 64], 1, RATE),
        feed: None,
        params: PlayParams::new().with_bus(quiet_bus),
        fade_in: Duration::ZERO,
        curve: Curve::Linear,
    });

    play(&mut mixer, 3, 1.0, DEFAULT);

    assert!(
        !was_there(&mut mixer, on_quiet),
        "its bus turned down, it went"
    );
    assert!(was_there(&mut mixer, on_master));
}

#[test]
fn equals_give_up_the_oldest() {
    let mut mixer = Mixer::with_capacity(RATE, 2, 2);
    let oldest = play(&mut mixer, 1, 0.5, DEFAULT);
    let newer = play(&mut mixer, 2, 0.5, DEFAULT);

    play(&mut mixer, 3, 0.5, DEFAULT);

    assert!(!was_there(&mut mixer, oldest));
    assert!(was_there(&mut mixer, newer));
}

#[test]
fn a_voice_already_fading_to_its_end_goes_first() {
    let mut mixer = Mixer::with_capacity(RATE, 2, 2);
    let kept = play(&mut mixer, 1, 0.1, PlayParams::PLACED_PRIORITY);
    let ending = play(&mut mixer, 2, 1.0, PlayParams::MUSIC_PRIORITY);
    mixer.apply(Command::Stop {
        id: ending,
        over: Duration::from_secs(10),
        curve: Curve::Linear,
    });

    play(&mut mixer, 3, 1.0, DEFAULT);

    assert!(!was_there(&mut mixer, ending), "it was ending anyway");
    assert!(was_there(&mut mixer, kept));
}

#[test]
fn a_lower_priority_goes_before_a_quieter_higher_one() {
    let mut mixer = Mixer::with_capacity(RATE, 2, 2);
    let flat = play(&mut mixer, 1, 0.05, DEFAULT);
    let placed = play(&mut mixer, 2, 1.0, PlayParams::PLACED_PRIORITY);

    play(&mut mixer, 3, 1.0, PlayParams::PLACED_PRIORITY);

    assert!(!was_there(&mut mixer, placed), "the placed sound went");
    assert!(
        was_there(&mut mixer, flat),
        "the one heard everywhere stayed"
    );
}

#[test]
fn among_sounds_heard_everywhere_the_music_goes_last() {
    // The music through `Audio::play_music`, then a mixer's worth of
    // sounds just as loud, all on the default priority.
    let (sender, commands) = channel();
    let mut audio = Audio::feeding(sender);
    let clip = Clip::new(vec![0.5; 64], 1, RATE);
    let music = audio.play_music(&clip, PlayParams::new(), Duration::ZERO);
    for _ in 0..DEFAULT_CAPACITY {
        audio.play(&clip, PlayParams::new());
    }
    let mut mixer = Mixer::new(RATE, 2);
    for command in commands.try_iter() {
        mixer.apply(command);
    }

    assert_eq!(mixer.voices(), DEFAULT_CAPACITY);
    assert!(was_there(&mut mixer, music));
}

#[test]
fn a_priority_a_game_chose_for_its_music_is_kept() {
    let (sender, commands) = channel();
    let mut audio = Audio::feeding(sender);
    let clip = Clip::new(vec![0.5; 64], 1, RATE);
    let quiet = audio.play(&clip, PlayParams::new().with_volume(0.01));
    let music = audio.play_music(
        &clip,
        PlayParams::new().with_priority(PlayParams::PLACED_PRIORITY - 1),
        Duration::ZERO,
    );
    let mut mixer = Mixer::with_capacity(RATE, 2, 2);
    for command in commands.try_iter() {
        mixer.apply(command);
    }
    let incoming = play(&mut mixer, 99, 1.0, PlayParams::PLACED_PRIORITY);

    assert!(
        !was_there(&mut mixer, music),
        "below the placed sounds, it went"
    );
    assert!(
        was_there(&mut mixer, quiet),
        "not the oldest, nor the quietest"
    );
    assert!(was_there(&mut mixer, incoming));
}

#[test]
fn a_newcomer_every_voice_outranks_is_refused() {
    let mut mixer = Mixer::with_capacity(RATE, 2, 2);
    let quiet = play(&mut mixer, 1, 0.01, DEFAULT);
    let loud = play(&mut mixer, 2, 1.0, DEFAULT);

    let placed = play(&mut mixer, 3, 1.0, PlayParams::PLACED_PRIORITY);

    assert_eq!(mixer.voices(), 2);
    assert!(!was_there(&mut mixer, placed), "it was not played");
    assert!(was_there(&mut mixer, quiet), "not even the quietest went");
    assert!(was_there(&mut mixer, loud));
}

#[test]
fn a_refused_newcomer_hands_its_clip_back() {
    let (sender, receiver) = channel();
    let mut mixer = Mixer::with_capacity(RATE, 2, 1).retiring_to(sender);
    play(&mut mixer, 1, 1.0, PlayParams::MUSIC_PRIORITY);
    play(&mut mixer, 2, 1.0, DEFAULT);
    assert!(receiver.try_recv().is_ok(), "freed off the audio thread");
    assert_eq!(mixer.voices(), 1);
}
