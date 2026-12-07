//! The game's footsteps as the mixer is told them: the courtyard played
//! headless into an `Audio` whose commands come back here, the player
//! walked forward, and each footstep a `play_at` of the feet's clip —
//! `sounds/footstep.wav`, once, at the feet's volume or less over their
//! range — at the cadence the walk is drawn at. Standing, none.

use std::path::Path;
use std::sync::mpsc::{channel, Receiver};

use fanalor_audio::{Audio, Command};
use fanalor_scene::AudioSource;

#[path = "support/session.rs"]
mod session;

/// The footsteps among `commands`: plays of a clip `frames` long, as
/// `(volume, looping)`.
fn steps(commands: &Receiver<Command>, frames: usize) -> Vec<(f32, bool)> {
    commands
        .try_iter()
        .filter_map(|command| match command {
            Command::Play { clip, params, .. } if clip.frames() == frames => {
                Some((params.volume, params.looping))
            }
            _ => None,
        })
        .collect()
}

#[test]
fn walking_plays_a_footstep_at_the_feet_each_step_and_standing_none() {
    let footstep = fanalor_audio::decode(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/sounds/footstep.wav"),
    )
    .expect("the footstep decodes");
    let (sender, commands) = channel();
    let app = session::app().with_audio(Audio::feeding(sender));
    let mut session = session::open(app, 640, 360);
    // The game spawns its player on its first turn.
    session.step(1, session::FRAME);
    let player = session::named(session.world(), "Player");
    let feet = session::named(session.world(), courtyard::footsteps::FEET);
    let loudest = session
        .world()
        .get::<AudioSource>(feet)
        .expect("the feet's source")
        .volume;

    // Standing a second: no footsteps.
    session.step(60, session::FRAME);
    assert_eq!(steps(&commands, footstep.frames()), vec![]);

    // Two seconds walking forward: about 3.6 m from a standing start, a
    // footstep each metre.
    assert!(session.press("move_forward"));
    session.step(120, session::FRAME);
    session.release("move_forward");
    let walked = steps(&commands, footstep.frames());
    let speed = session
        .world()
        .get::<courtyard::Player>(player)
        .expect("the player")
        .ground_velocity()
        .length();
    eprintln!(
        "{} footsteps at {walked:?}; walking at {speed} m/s",
        walked.len()
    );
    assert_eq!(walked.len(), 3, "{walked:?}");
    for (volume, looping) in walked {
        assert!(!looping, "a footstep plays once");
        assert!(
            volume > 0.0 && volume <= loudest + 1e-6,
            "heard from the feet, no louder than their source: {volume}"
        );
    }
}
