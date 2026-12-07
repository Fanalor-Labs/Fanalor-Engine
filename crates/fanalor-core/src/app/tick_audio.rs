//! What a game's tick may do to the sound.

use std::time::Duration;

use fanalor_assets::{Clips, Handle};
use fanalor_audio::{Audio, BusId, Clip, EffectDesc, Param, PlayParams, VoiceId};
use fanalor_ecs::{Entity, World};

use super::audio::Shots;

/// The sound half of a [`Tick`](super::Tick).
///
/// A one-shot with no entity behind it is the common case — a coin taken, a
/// jump, a hit — and it is what this exists for: the tick reads a collision
/// event and plays a sound, without spawning anything to carry it. A sound
/// that has to *follow* something is an
/// [`AudioSource`](fanalor_scene::AudioSource) on that something instead, and
/// the loop moves it every frame — or a one-shot placed at it with
/// [`play_at`](Self::play_at), which follows it while it sounds.
///
/// Handles, not paths: loading decodes a file, and a tick is not the place to
/// read a disk. A game gets its handles from the components already in the
/// world — an `AudioSource`'s `clip_handle` is the coin's own sound — which is
/// also what keeps the paths in the scene file where an author can see them.
pub struct TickAudio<'a> {
    audio: &'a mut Audio,
    /// `None` before the window exists, which is every headless test and the
    /// first frames of a real run. Everything below still issues ids.
    clips: Option<&'a Clips>,
    /// The one-shots placed at entities, which the frame's audio follows.
    shots: &'a mut Shots,
}

impl<'a> TickAudio<'a> {
    pub(super) fn new(
        audio: &'a mut Audio,
        clips: Option<&'a Clips>,
        shots: &'a mut Shots,
    ) -> Self {
        Self {
            audio,
            clips,
            shots,
        }
    }

    /// Plays `clip` once, centred, as recorded.
    pub fn play(&mut self, clip: Handle<Clip>) -> VoiceId {
        self.play_with(clip, PlayParams::default())
    }

    /// Plays `clip` with the volume, pitch, pan and loop the caller chose.
    ///
    /// A handle that resolves to nothing — a file that would not decode, a
    /// handle from another store — plays silence and still returns an id, for
    /// the same reason [`Audio`] with no device does: a caller that keeps the
    /// id must behave the same either way.
    pub fn play_with(&mut self, clip: Handle<Clip>, params: PlayParams) -> VoiceId {
        self.play_fading_in(clip, params, Duration::ZERO)
    }

    /// Plays `clip` once at `entity`'s place, heard by the listener of the
    /// entity's dimension as an [`AudioSource`](fanalor_scene::AudioSource)
    /// of `params.volume` and `range` would be there — 2D's falloff and pan
    /// from the 2D listener, 3D's from the 3D one — and following the
    /// entity while it sounds: a footstep at a walking character, a crash
    /// at a crate. `world` is where the entity and the listener are read,
    /// at the call, so the sound starts at its gains rather than sliding
    /// there; pass the tick's own (`tick.audio.play_at(tick.world, …)`).
    ///
    /// - **Each call is a voice of its own**: playing again at the same
    ///   entity overlaps the sound still playing, as Unity's
    ///   `PlayOneShot` does; to restart instead, [`stop`](Self::stop) the
    ///   id the last call returned first.
    /// - **An entity despawned mid-sound leaves it where it last was**,
    ///   still heard against a listener that moves, until the clip ends.
    ///   An entity already gone at the call plays unpositioned, said once.
    /// - `range` is in the entity's dimension's units (2D world units,
    ///   metres in 3D); zero or less is not positional — full volume,
    ///   centred. With no listener of its dimension the sound plays
    ///   unpositioned; at a place that is not finite it is silent, said
    ///   once per entity — both as for an `AudioSource`.
    /// - `params.pan` is decided by the place and ignored; `looping` is
    ///   turned off, said once: a sound looping at an entity is an
    ///   `AudioSource` on it, which the scene stops when the entity goes.
    /// - A `pitch` of zero or less plays nothing, said once, and still
    ///   issues an id: the voice would hold its first frame for ever, and
    ///   be followed for ever.
    ///
    /// The voice is followed for its clip's length at its pitch; the id can
    /// [`stop`](Self::stop) or [`fade_out`](Self::fade_out) it as any other.
    pub fn play_at(
        &mut self,
        world: &World,
        entity: Entity,
        clip: Handle<Clip>,
        range: f32,
        params: PlayParams,
    ) -> VoiceId {
        let clip = self.clips.and_then(|clips| clips.try_get(clip));
        self.shots
            .play(self.audio, world, entity, clip, range, params)
    }

    /// As [`play_with`](Self::play_with), rising from silence over `fade_in`
    /// — the incoming half of a music cross-fade.
    pub fn play_fading_in(
        &mut self,
        clip: Handle<Clip>,
        params: PlayParams,
        fade_in: Duration,
    ) -> VoiceId {
        match self.clips.and_then(|clips| clips.try_get(clip)) {
            Some(clip) => self.audio.play_fading_in(clip, params, fade_in),
            None => self.audio.play_fading_in(&Clip::silent(), params, fade_in),
        }
    }

    /// Makes `clip` the music, cross-fading from the track already playing
    /// over `fade` — equal-power curves, so the mix does not dip at the
    /// middle — and returns its voice.
    ///
    /// Looping, on the `music` bus. Asking for the track already playing
    /// leaves it playing, so a tick may name its area's music every frame.
    /// A long track wants a `*.clip.ron` with `stream: true`, so its samples
    /// are decoded while it plays rather than held resident; the settings
    /// file is also where its loop points go.
    pub fn play_music(&mut self, clip: Handle<Clip>, fade: Duration) -> VoiceId {
        let params = PlayParams {
            looping: true,
            bus: self.audio.bus("music"),
            ..Default::default()
        };
        self.play_music_with(clip, params, fade)
    }

    /// [`play_music`](Self::play_music) with the volume, pitch, loop and bus
    /// the caller chose.
    pub fn play_music_with(
        &mut self,
        clip: Handle<Clip>,
        params: PlayParams,
        fade: Duration,
    ) -> VoiceId {
        match self.clips.and_then(|clips| clips.try_get(clip)) {
            Some(clip) => self.audio.play_music(clip, params, fade),
            None => self.audio.play_music(&Clip::silent(), params, fade),
        }
    }

    /// Fades the music out over `fade` and forgets it.
    pub fn stop_music(&mut self, fade: Duration) {
        self.audio.stop_music(fade);
    }

    /// The voice the music is playing on, if any.
    pub fn music(&self) -> Option<VoiceId> {
        self.audio.music()
    }

    /// Ends one voice now — how a looping sound a tick started is stopped.
    pub fn stop(&mut self, voice: VoiceId) {
        self.audio.stop(voice);
        self.shots.forget(voice);
    }

    /// Fades a voice to silence over `over` and ends it: the outgoing half of
    /// a cross-fade. A [`play_at`](Self::play_at) voice is followed while it
    /// fades and forgotten when the fade ends.
    pub fn fade_out(&mut self, voice: VoiceId, over: Duration) {
        self.audio.fade_out(voice, over);
        self.shots.fade_out(voice, over);
    }

    /// Slides a voice's fader to `volume` over `over` without ending it.
    pub fn fade(&mut self, voice: VoiceId, volume: f32, over: Duration) {
        self.audio.fade(voice, volume, over);
    }

    /// The bus called `name`, for a [`PlayParams::bus`] or a volume change.
    pub fn bus(&mut self, name: &str) -> BusId {
        self.audio.bus(name)
    }

    /// Slides a whole bus to `volume` over `over` — the music down under a
    /// dialogue line, everything down under a pause menu.
    pub fn set_bus_volume(&mut self, bus: BusId, volume: f32, over: Duration) {
        self.audio.set_bus_volume(bus, volume, over);
    }

    /// Every bus by name, in id order, master first: what an options screen
    /// lists a volume slider for.
    pub fn buses(&self) -> &fanalor_audio::Buses {
        self.audio.buses()
    }

    /// The volume `bus` was last set to.
    pub fn bus_volume(&self, bus: BusId) -> f32 {
        self.audio.bus_volume(bus)
    }

    /// Slides `param` of the effect at `effect` on `bus` to `value` over
    /// `over` — a low-pass opening as the player surfaces, a reverb growing
    /// as they walk into a cave. The bus's effects come from the project's
    /// `default.buses.ron` or from [`set_bus_effects`](Self::set_bus_effects);
    /// `effect` counts from zero along that chain.
    ///
    /// `false`, changing nothing, for an effect that is not there or a
    /// parameter it does not have.
    pub fn set_bus_param(
        &mut self,
        bus: BusId,
        effect: usize,
        param: Param,
        value: f32,
        over: Duration,
    ) -> bool {
        self.audio.set_bus_param(bus, effect, param, value, over)
    }

    /// Replaces `bus`'s effects, first to last — a level that sounds under
    /// water, a radio that crackles in. Built now, so not every frame.
    pub fn set_bus_effects(&mut self, bus: BusId, effects: Vec<EffectDesc>) {
        self.audio.set_bus_effects(bus, effects);
    }

    /// The effects on `bus`, with every number a tick moved since.
    pub fn bus_effects(&self, bus: BusId) -> &[EffectDesc] {
        self.audio.bus_effects(bus)
    }

    /// Ends every voice, including the ones the scene's own sources started.
    pub fn stop_all(&mut self) {
        self.audio.stop_all();
        self.shots.clear();
    }

    /// Whether anything can actually be heard this run.
    ///
    /// For a game that wants to skip work rather than for one that wants to
    /// branch: playing into a silent `Audio` is already free.
    pub fn is_silent(&self) -> bool {
        self.audio.is_silent()
    }
}

#[cfg(test)]
mod tests;
