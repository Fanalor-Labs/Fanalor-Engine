//! An `Audio` whose commands go to a mixer the caller runs.

use std::sync::mpsc::Sender;

use super::Audio;
use crate::command::Command;

impl Audio {
    /// An `Audio` with no device that posts every command to `commands`
    /// instead: the caller applies them to a [`Mixer`](crate::Mixer) of
    /// its own and renders it — what a test above this crate reads the
    /// mix back through, gains and all, with no sound card.
    ///
    /// Ids, buses and effects behave as with a device; built effects use
    /// the rate a device-less channel assumes (48 kHz). Once the receiver
    /// is dropped it goes silent, as a device that went away does.
    pub fn feeding(commands: Sender<Command>) -> Self {
        Self {
            commands: Some(commands),
            ..Self::silent()
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::channel;

    use super::*;
    use crate::{Clip, Mixer, PlayParams};

    #[test]
    fn a_fed_mixer_plays_what_the_audio_was_asked_for_at_its_gains() {
        let (sender, receiver) = channel();
        let mut audio = Audio::feeding(sender);
        assert!(!audio.is_silent());
        let clip = Clip::new(vec![0.5_f32; 4_096], 1, 48_000);
        audio.play(
            &clip,
            PlayParams {
                pan: 1.0,
                ..PlayParams::default()
            },
        );
        let mut mixer = Mixer::new(48_000, 2);
        for command in receiver.try_iter() {
            mixer.apply(command);
        }
        let mut out = vec![0.0; 2 * 256];
        mixer.render(&mut out);
        let (left, right) = (out[2 * 200], out[2 * 200 + 1]);
        assert!(left.abs() < 1e-6, "hard right: left {left}");
        assert!((right - 0.5).abs() < 0.005, "right {right}");

        drop(receiver);
        audio.play(&clip, PlayParams::default());
        assert!(audio.is_silent(), "the receiver gone, it is silent");
    }
}
