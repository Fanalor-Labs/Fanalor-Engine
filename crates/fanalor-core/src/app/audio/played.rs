//! A scene source about to be given a voice, and the settings it is
//! started with.

use std::time::Duration;

use fanalor_audio::{Audio, Clip, PlayParams, VoiceId};
use fanalor_scene::AudioSource;

use super::mix::{positional, Ears, Place};
use super::{heard, Unheard};

/// A scene source about to be given a voice: what it is, the clip it
/// plays, and where it is.
pub(super) struct Played<'a> {
    pub(super) source: &'a AudioSource,
    pub(super) clip: &'a Clip,
    pub(super) at: Place,
}

impl Played<'_> {
    /// The source's own settings, `from` seconds into its clip, at the
    /// priority of a sound placed in the world when it is positional.
    pub(super) fn params(&self, audio: &mut Audio, from: f64) -> PlayParams {
        let mut params = self.source.params(audio.buses_mut());
        if positional(self.source) {
            params.priority = PlayParams::PLACED_PRIORITY;
        }
        params.offset = Duration::try_from_secs_f64(from).unwrap_or(Duration::ZERO);
        params
    }

    /// Starts it with `params` ([`params`](Self::params)), at the gains it
    /// is heard at through `ears`, rising from silence over `fade_in`.
    pub(super) fn play(
        &self,
        audio: &mut Audio,
        ears: &Ears,
        unheard: &mut Unheard,
        mut params: PlayParams,
        fade_in: Duration,
    ) -> VoiceId {
        let (volume, pan) = heard(self.source.into(), self.at, ears, unheard);
        params.volume = volume;
        params.pan = pan;
        audio.play_fading_in(self.clip, params, fade_in)
    }
}
