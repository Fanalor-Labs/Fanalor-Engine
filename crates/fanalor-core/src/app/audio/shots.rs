//! One-shots a tick placed at an entity (`TickAudio::play_at`): started
//! where the entity is, heard as an [`AudioSource`](fanalor_scene::AudioSource)
//! there would be, and followed while they sound.
//!
//! Unity's `AudioSource.PlayClipAtPoint` makes a throwaway source at a
//! point and forgets it; Godot's `AudioStreamPlayer3D.play()` plays on a
//! node and follows it, and a second `play()` restarts it. This is the
//! first one's lifetime with the second one's placement: a voice per call,
//! overlapping the last (a footstep's tail under the next step), placed by
//! its entity while that entity lives and left where it was last when the
//! entity goes — a crate's crash still heard where the crate broke, not cut
//! off, not jumping to the origin.
//!
//! [`Audio`] does not say when a voice ends, so a shot is followed for as
//! long as its clip lasts at its pitch, counted in the frames' deltas, and
//! then forgotten; the mixer ends the voice on its own. A clip whose length
//! is not known (a streamed one whose header declared none) is placed once,
//! at its start, and not followed.

use std::collections::HashSet;
use std::time::Duration;

use fanalor_audio::{Audio, Clip, PlayParams, VoiceId};
use fanalor_ecs::{Entity, World};

use super::mix::{mix_for, place_of, positional, unheard, Ears, Loudness, Place};
use super::not_finite::say_source;
use super::{slot, Unheard};

/// The one-shots placed at entities that are still sounding.
#[derive(Debug, Default)]
pub(in crate::app) struct Shots {
    /// Every shot still sounding, in the order they started.
    playing: Vec<Shot>,
    /// The entities whose shots have been said to be at no finite place.
    not_finite: HashSet<Entity>,
    /// Whether a looping `play_at` has been said to play once.
    said_looping: bool,
    /// Whether a `play_at` naming an entity that is not alive has been
    /// said to play unpositioned.
    said_gone: bool,
    /// Whether a `play_at` at a pitch of zero or less has been said to
    /// play nothing.
    said_pitch: bool,
}

/// One one-shot, where it is heard from and how long it has left.
#[derive(Debug, Clone, Copy)]
struct Shot {
    voice: VoiceId,
    entity: Entity,
    loudness: Loudness,
    /// Where it is heard from: its entity's place while it lives, then the
    /// last one.
    at: Place,
    /// Whether `at` still follows the entity: `false` once it despawned.
    following: bool,
    /// Seconds of the clip still to play: finite, since a pitch of zero
    /// or less — which would hold the voice for ever — is refused.
    left: f32,
}

impl Shots {
    /// Starts `clip` once at `entity`'s place in `world`, at the gains a
    /// sound of `params.volume` and `range` is heard at there, and follows
    /// it while it plays. `None` plays silence, still issuing an id.
    ///
    /// A positional shot left at the default priority plays at
    /// [`PlayParams::PLACED_PRIORITY`]: a full mixer takes it before a
    /// sound heard everywhere (docs/decisions/d163-*.md). It keeps its
    /// voice however far it is — the game holds its id, which a voice
    /// taken again would not answer to — and is the first a full mixer
    /// takes while it is silent.
    ///
    /// `params.pan` is ignored, decided by the place; `params.looping` is
    /// turned off and said once — a sound that loops at an entity is an
    /// `AudioSource` on it, which the scene stops when the entity goes. A
    /// pitch of zero or less plays nothing, said once, still issuing an
    /// id: such a voice would never end, and neither would following it.
    pub(in crate::app) fn play(
        &mut self,
        audio: &mut Audio,
        world: &World,
        entity: Entity,
        clip: Option<&Clip>,
        range: f32,
        mut params: PlayParams,
    ) -> VoiceId {
        if params.pitch.is_finite() && params.pitch <= 0.0 {
            if !self.said_pitch {
                log::warn!(
                    "play_at at a pitch of {} plays nothing: it would hold for ever",
                    params.pitch
                );
                self.said_pitch = true;
            }
            return audio.play(&Clip::silent(), params);
        }
        if params.looping {
            if !self.said_looping {
                log::warn!(
                    "play_at plays once: a sound looping at an entity is an AudioSource on it"
                );
                self.said_looping = true;
            }
            params.looping = false;
        }
        let loudness = Loudness {
            volume: params.volume,
            range,
        };
        if positional(loudness) && params.priority == PlayParams::DEFAULT_PRIORITY {
            params.priority = PlayParams::PLACED_PRIORITY;
        }
        let following = world.is_alive(entity);
        let (volume, pan, at) = if following {
            let at = place_of(world, entity);
            say_source(&mut self.not_finite, entity, loudness, at);
            let (volume, pan) = mix_for(loudness, at, &Ears::of(world));
            (volume, pan, Some(at))
        } else {
            if !self.said_gone {
                log::warn!("play_at named {entity:?}, which is not alive: it plays unpositioned");
                self.said_gone = true;
            }
            (params.volume, 0.0, None)
        };
        params.volume = volume;
        params.pan = pan;

        let silent = Clip::silent();
        let clip = clip.unwrap_or(&silent);
        let voice = audio.play(clip, params);
        let left = clip.duration() / params.speed();
        if let Some(at) = at.filter(|_| left > 0.0) {
            self.playing.push(Shot {
                voice,
                entity,
                loudness,
                at,
                following,
                left,
            });
        }
        voice
    }

    /// Moves every shot to where its entity now is — or keeps its last
    /// place, once the entity is gone — and forgets those whose clip has
    /// played out. Notes in `missing` a dimension whose listener a
    /// positional shot needed and did not have.
    pub(super) fn follow(
        &mut self,
        world: &World,
        audio: &mut Audio,
        ears: &Ears,
        missing: &mut Unheard,
    ) {
        self.playing.retain(|shot| shot.left > 0.0);
        for shot in &mut self.playing {
            if shot.following && !world.is_alive(shot.entity) {
                shot.following = false;
            }
            if shot.following {
                shot.at = place_of(world, shot.entity);
                say_source(&mut self.not_finite, shot.entity, shot.loudness, shot.at);
            }
            if let Some(dimension) = unheard(shot.loudness, shot.at, ears) {
                missing[slot(dimension)] = true;
            }
            let (volume, pan) = mix_for(shot.loudness, shot.at, ears);
            audio.set_gain(shot.voice, volume, pan);
        }
        self.forget_the_silent();
    }

    /// Counts `delta` seconds off every shot: the frame they sounded for.
    pub(super) fn elapse(&mut self, delta: f32) {
        if !(delta.is_finite() && delta > 0.0) {
            return;
        }
        for shot in &mut self.playing {
            shot.left -= delta;
        }
    }

    /// Follows `voice` no longer than `over`: a tick is fading it out, and
    /// it ends there — placed by its entity while it fades.
    pub(in crate::app) fn fade_out(&mut self, voice: VoiceId, over: Duration) {
        let over = over.as_secs_f32();
        for shot in self.playing.iter_mut().filter(|shot| shot.voice == voice) {
            shot.left = shot.left.min(over);
        }
    }

    /// Stops following `voice`: a tick stopped it.
    pub(in crate::app) fn forget(&mut self, voice: VoiceId) {
        self.playing.retain(|shot| shot.voice != voice);
        self.forget_the_silent();
    }

    /// Forgets every shot: the world stopped, or a tick stopped everything.
    pub(in crate::app) fn clear(&mut self) {
        self.playing.clear();
        self.not_finite.clear();
    }

    /// Whether no shot is being followed.
    pub(super) fn is_empty(&self) -> bool {
        self.playing.is_empty()
    }

    /// How many shots are being followed.
    #[cfg(test)]
    pub(super) fn len(&self) -> usize {
        self.playing.len()
    }

    /// Whether a pitch of zero or less has been said, for a test.
    #[cfg(test)]
    pub(super) fn said_pitch(&self) -> bool {
        self.said_pitch
    }

    /// The entities said to be at no finite place, for a test.
    #[cfg(test)]
    pub(super) fn said_not_finite(&self) -> &HashSet<Entity> {
        &self.not_finite
    }

    /// Lets go of the not-finite latch of an entity with no shot left, so
    /// its next fault is said too.
    fn forget_the_silent(&mut self) {
        let playing = &self.playing;
        self.not_finite
            .retain(|entity| playing.iter().any(|shot| shot.entity == *entity));
    }
}
