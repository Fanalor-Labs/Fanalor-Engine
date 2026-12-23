//! Starting, moving and ending voices, the music's among them.

use std::time::Duration;

use super::Audio;
use crate::clip::Clip;
use crate::command::Command;
use crate::params::PlayParams;
use crate::ramp::Curve;
use crate::stream;
use crate::voice::{VoiceId, SMOOTHING};

impl Audio {
    /// Starts `clip` and returns the voice it is playing on.
    ///
    /// The clip is shared, not copied: see [`Clip`]. The id is issued whether
    /// or not there is a device, so a caller that keeps one — a looping
    /// source, a sound that follows an entity — behaves the same either way.
    pub fn play(&mut self, clip: &Clip, params: PlayParams) -> VoiceId {
        self.play_fading_in(clip, params, Duration::ZERO)
    }

    /// As [`play`](Self::play), rising from silence over `fade_in`: the
    /// incoming half of a cross-fade.
    pub fn play_fading_in(
        &mut self,
        clip: &Clip,
        params: PlayParams,
        fade_in: Duration,
    ) -> VoiceId {
        self.start(clip, params, fade_in, Curve::Linear)
    }

    /// Starts `clip` as the music, cross-fading from the track already
    /// playing over `fade` with equal-power curves, and returns its voice.
    ///
    /// The outgoing track fades along a cosine and the incoming one along a
    /// sine, so their powers sum to one at every frame and the mix does not
    /// dip in the middle the way two linear fades do. The same clip asked for
    /// again is left playing and its voice returned: a game that names its
    /// area's music every time the player enters the area should not restart
    /// it. `params` is used as given — `TickAudio::play_music` in
    /// `fanalor-core` fills in looping and the `music` bus — except a
    /// priority left at the default, which is raised to
    /// [`PlayParams::MUSIC_PRIORITY`]: a full mixer takes the music last.
    pub fn play_music(&mut self, clip: &Clip, mut params: PlayParams, fade: Duration) -> VoiceId {
        if let Some((voice, playing)) = &self.music {
            if playing.same(clip) {
                return *voice;
            }
        }
        self.stop_music(fade);
        if params.priority == PlayParams::DEFAULT_PRIORITY {
            params.priority = PlayParams::MUSIC_PRIORITY;
        }
        let voice = self.start(clip, params, fade, Curve::EqualPower);
        self.music = Some((voice, clip.clone()));
        voice
    }

    /// Fades the music out over `fade` along the equal-power curve, and
    /// forgets it.
    pub fn stop_music(&mut self, fade: Duration) {
        if let Some((voice, _)) = self.music.take() {
            self.send(Command::Stop {
                id: voice,
                over: fade,
                curve: Curve::EqualPower,
            });
        }
    }

    /// The voice the music is playing on, if any.
    pub fn music(&self) -> Option<VoiceId> {
        self.music.as_ref().map(|(voice, _)| *voice)
    }

    /// Issues an id and starts `clip` under it.
    ///
    /// A streamed clip gets its decoder here, on the calling thread, primed
    /// with a tenth of a second of audio, and handed to the
    /// [`Streamer`](crate::stream::Streamer); its voice gets the feed.
    /// Without a device nothing is opened at all — the id is still issued,
    /// as for every other sound.
    fn start(
        &mut self,
        clip: &Clip,
        params: PlayParams,
        fade_in: Duration,
        curve: Curve,
    ) -> VoiceId {
        let id = VoiceId::new(self.next);
        self.next += 1;
        if self.is_silent() {
            return id;
        }

        let feed = if clip.is_streamed() {
            match stream::start_at(clip, params.looping, params.offset) {
                Ok((decoder, feed)) => {
                    self.streamer.add(decoder);
                    Some(feed)
                }
                Err(e) => {
                    log::warn!("{e}; it will play nothing");
                    return id;
                }
            }
        } else {
            None
        };

        self.send(Command::Play {
            id,
            clip: clip.clone(),
            feed,
            params,
            fade_in,
            curve,
        });
        id
    }

    /// Moves a voice that is already playing.
    ///
    /// Volume and pan only, and silently ignored for a voice that has already
    /// finished — see [`Command::SetGain`].
    pub fn set_gain(&mut self, id: VoiceId, volume: f32, pan: f32) {
        self.send(Command::SetGain { id, volume, pan });
    }

    /// Slides a voice's fader to `volume` over `over`, on top of its own
    /// volume. `0.0` silences it without ending it.
    pub fn fade(&mut self, id: VoiceId, volume: f32, over: Duration) {
        self.send(Command::Fade {
            id,
            volume,
            over,
            curve: Curve::Linear,
        });
    }

    /// Fades a voice to silence over `over` and ends it there: the outgoing
    /// half of a cross-fade.
    pub fn fade_out(&mut self, id: VoiceId, over: Duration) {
        self.send(Command::Stop {
            id,
            over,
            curve: Curve::Linear,
        });
    }

    /// Ends one voice now — over [`SMOOTHING`] rather than in one sample,
    /// because a waveform cut off mid-cycle clicks.
    pub fn stop(&mut self, id: VoiceId) {
        self.fade_out(id, SMOOTHING);
    }

    /// Ends every voice, de-clicked the same way: a scene change, or an
    /// editor's Stop.
    pub fn stop_all(&mut self) {
        self.music = None;
        self.send(Command::StopAll { over: SMOOTHING });
    }
}
