//! Playing the scene's own sources, and moving them as they move.
//!
//! The counterpart to [`framing`](super::framing): that one asks which camera
//! the scene is seen through, this one asks where it is heard from and keeps
//! every sounding source in the right ear. Both are the platform layer doing
//! for a shipped game what the editor would otherwise have to do for it.

use std::collections::HashMap;

use fanalor_assets::{Clips, Handle};
use fanalor_audio::{Audio, Clip, VoiceId};
use fanalor_ecs::{Entity, World};
use fanalor_scene::hierarchy::Dimension;
use fanalor_scene::AudioSource;

use crate::app::App;

mod mix;
mod not_finite;
mod shots;

use mix::{mix_for, place_of, unheard, Ears, Loudness, Place};
use not_finite::NotFinite;
pub(super) use shots::Shots;

/// Which of the scene's sources are sounding, and where they are heard from.
#[derive(Debug, Default)]
pub(super) struct SceneAudio {
    /// The voice each started source is playing on.
    ///
    /// Also the record of what has already been started: a `play_on_spawn`
    /// source in here is not started again, which is what makes "on spawn"
    /// mean once rather than every frame. Cleared when the world stops, so an
    /// editor's Play starts the scene's sounds afresh.
    playing: HashMap<Entity, VoiceId>,
    /// Whether the missing-listener line has already been logged, per
    /// dimension (2D, then 3D).
    ///
    /// Latched exactly as [`SceneFraming`](super::framing::SceneFraming)
    /// latches its own: this runs sixty times a second and the sentence does
    /// not change. Cleared as soon as a listener of that dimension answers.
    warned: [bool; 2],
    /// The listeners and sources already said to be at no finite place.
    not_finite: NotFinite,
    /// The one-shots a tick placed at entities (`TickAudio::play_at`),
    /// followed while they sound.
    pub(super) shots: Shots,
}

/// Which dimensions had a positional source heard flat this frame for
/// want of a listener, by [`slot`].
type Unheard = [bool; 2];

/// `dimension`'s index in [`SceneAudio::warned`] and [`Unheard`].
fn slot(dimension: Dimension) -> usize {
    match dimension {
        Dimension::D2 => 0,
        Dimension::D3 => 1,
    }
}

impl SceneAudio {
    /// Starts what should be sounding and moves what already is.
    pub(super) fn update(&mut self, world: &World, clips: Option<&Clips>, audio: &mut Audio) {
        let ears = Ears::of(world);
        self.not_finite.listeners(&ears);
        let mut unheard = Unheard::default();
        self.start(world, clips, audio, &ears, &mut unheard);
        self.follow(world, audio, &ears, &mut unheard);
        self.shots.follow(world, audio, &ears, &mut unheard);
        self.warn(&ears, unheard);
    }

    /// Says once per dimension that its positional sources are heard flat
    /// for want of a listener, and forgets it once one answers.
    ///
    /// Only when such a source sounds: a 2D game is not told it has no 3D
    /// ears, nor a scene with no sources that it has none at all. A
    /// finished one-shot still counts — [`Audio`] does not say when a voice
    /// ends, so it stays in `playing` (docs/decisions/158-*.md).
    fn warn(&mut self, ears: &Ears, unheard: Unheard) {
        for dimension in [Dimension::D2, Dimension::D3] {
            let warned = &mut self.warned[slot(dimension)];
            if ears.has(dimension) {
                *warned = false;
            } else if unheard[slot(dimension)] && !*warned {
                let name = not_finite::name(dimension);
                log::warn!(
                    "no active {name} audio listener in the scene: its {name} sources play \
                     unpositioned"
                );
                *warned = true;
            }
        }
    }

    /// Ends everything the scene started and forgets it.
    ///
    /// What an editor's Stop wants, and what a world that is no longer the
    /// same world wants. Sounds a game's tick started go too: they belong to
    /// the run that is ending, and nothing else knows their ids.
    pub(super) fn silence(&mut self, audio: &mut Audio) {
        if self.playing.is_empty() && self.shots.is_empty() {
            return;
        }
        audio.stop_all();
        self.playing.clear();
        self.not_finite.clear_sources();
        self.shots.clear();
    }

    /// Ends every source playing `clip` so it starts again with the new
    /// samples — a hot reload of a looping ambience, heard straight away.
    ///
    /// Forgetting is what restarts it: a `play_on_spawn` source that is not
    /// in `playing` is started on the next frame, exactly as after a Stop.
    pub(super) fn restart(&mut self, world: &World, clip: Handle<Clip>, audio: &mut Audio) {
        self.playing.retain(|&entity, &mut voice| {
            let uses = world
                .get::<AudioSource>(entity)
                .is_some_and(|source| source.clip_handle == Some(clip));
            if uses {
                audio.stop(voice);
            }
            !uses
        });
    }

    /// How many of the scene's sources have been started.
    #[cfg(test)]
    pub(super) fn len(&self) -> usize {
        self.playing.len()
    }

    /// Starts every `play_on_spawn` source that is not already sounding.
    ///
    /// A source whose clip has not resolved is left alone rather than marked
    /// started, so naming a file in the inspector starts it on the next frame
    /// instead of never.
    fn start(
        &mut self,
        world: &World,
        clips: Option<&Clips>,
        audio: &mut Audio,
        ears: &Ears,
        unheard: &mut Unheard,
    ) {
        let Some(clips) = clips else {
            return;
        };

        // Collected first: the loop below needs the world again to ask where
        // each source is, and a query holds it borrowed.
        let pending: Vec<Entity> = world
            .query::<AudioSource>()
            .filter(|(entity, source)| source.play_on_spawn && !self.playing.contains_key(entity))
            .map(|(entity, _)| entity)
            .collect();

        for entity in pending {
            let Some(source) = world.get::<AudioSource>(entity) else {
                continue;
            };
            let Some(clip) = source.clip_handle.and_then(|handle| clips.try_get(handle)) else {
                continue;
            };

            let at = place_of(world, entity);
            self.not_finite.source(entity, source, at);
            let (volume, pan) = heard(source.into(), at, ears, unheard);
            let mut params = source.params(audio.buses_mut());
            params.volume = volume;
            params.pan = pan;

            let voice = audio.play(clip, params);
            self.playing.insert(entity, voice);
        }
    }

    /// Moves every sounding source to where its entity now is.
    ///
    /// A voice whose source is gone — the entity despawned, or the component
    /// taken off — is stopped here. Nothing else would ever stop a looping
    /// one, and a despawned entity's ambience playing on is the bug this
    /// exists to prevent.
    fn follow(&mut self, world: &World, audio: &mut Audio, ears: &Ears, unheard: &mut Unheard) {
        let mut gone = Vec::new();

        for (&entity, &voice) in &self.playing {
            let Some(source) = world.get::<AudioSource>(entity) else {
                gone.push((entity, voice));
                continue;
            };

            let at = place_of(world, entity);
            self.not_finite.source(entity, source, at);
            let (volume, pan) = heard(source.into(), at, ears, unheard);
            audio.set_gain(voice, volume, pan);
        }

        for (entity, voice) in gone {
            audio.stop(voice);
            self.playing.remove(&entity);
            self.not_finite.forget(entity);
        }
    }
}

/// [`mix_for`], noting in `unheard` a dimension whose missing listener
/// left the source flat.
fn heard(loudness: Loudness, at: Place, ears: &Ears, missing: &mut Unheard) -> (f32, f32) {
    if let Some(dimension) = unheard(loudness, at, ears) {
        missing[slot(dimension)] = true;
    }
    mix_for(loudness, at, ears)
}

impl App {
    /// Runs the scene's audio for one frame.
    ///
    /// Gated on the simulation switch, like the game's tick and the sprite
    /// clocks, and for a sharper version of the same reason: an editor that
    /// played every ambience in the scene while it was being authored would be
    /// unusable in a way a moving sprite is not. Unity is stricter still — an
    /// `AudioSource` previewed in edit mode is a deliberate button — and Stop
    /// silencing everything is exactly this gate's other half.
    ///
    /// `delta` is the frame's seconds, what the one-shots placed at entities
    /// count their clips down by.
    pub(super) fn update_audio(&mut self, delta: f32) {
        if self.simulation.is_running() {
            let clips = self.clips.as_ref();
            self.scene_audio.update(&self.world, clips, &mut self.audio);
            self.scene_audio.shots.elapse(delta);
        } else {
            self.scene_audio.silence(&mut self.audio);
        }

        // Whether or not anything is playing: the clips finished voices handed
        // back are freed here, on the thread that can afford to.
        self.audio.end_frame();
    }
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests2d;
#[cfg(test)]
mod tests3d;
#[cfg(test)]
mod tests_mixed;
#[cfg(test)]
mod tests_not_finite;
#[cfg(test)]
mod tests_shots;
#[cfg(test)]
mod tests_shots_mixed;
