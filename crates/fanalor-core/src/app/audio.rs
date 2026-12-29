//! Playing the scene's own sources, and moving them as they move.
//!
//! The counterpart to [`framing`](super::framing): that one asks which camera
//! the scene is seen through, this one asks where it is heard from and keeps
//! every sounding source in the right ear. Both are the platform layer doing
//! for a shipped game what the editor would otherwise have to do for it.

use std::collections::HashMap;
use std::time::Duration;

use fanalor_assets::{Clips, Handle};
use fanalor_audio::{Audio, Clip, VoiceId, SMOOTHING};
use fanalor_ecs::{Entity, World};
use fanalor_scene::hierarchy::Dimension;
use fanalor_scene::AudioSource;

use crate::app::App;

mod mix;
mod not_finite;
mod played;
mod reach;
mod shots;
mod timeline;

use mix::{mix_for, place_of, unheard, Ears, Loudness, Place};
use not_finite::NotFinite;
use played::Played;
use reach::in_reach;
pub(super) use shots::Shots;
use timeline::Timeline;

/// Which of the scene's sources are sounding, and where they are heard from.
#[derive(Debug, Default)]
pub(super) struct SceneAudio {
    /// Each started source: the voice it plays on, if it holds one, and
    /// where it is in its clip.
    ///
    /// Also the record of what has already been started: a `play_on_spawn`
    /// source in here is not started again, which is what makes "on spawn"
    /// mean once rather than every frame — out of earshot and holding no
    /// voice included. Cleared when the world stops, so an editor's Play
    /// starts the scene's sounds afresh.
    playing: HashMap<Entity, Sounding>,
    /// Seconds the scene's audio has run: what a source's [`Timeline`] is
    /// read against. By the wall clock between frames when the loop gives
    /// one ([`note_wall`](Self::note_wall)) — the mixer kept playing
    /// through a hitch the frame's clamped delta leaves out — else by the
    /// frames' deltas.
    clock: f64,
    /// The wall clock at the last frame, and the time since the one
    /// before, not yet run onto `clock`.
    wall: Option<Duration>,
    wall_delta: Option<f64>,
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

/// How many sources with a streamed clip may take a voice back in one
/// frame. Each opens its file, seeks and decodes a tenth of a second on
/// the main thread (`stream::start_at`) — a millisecond or a few, a
/// Vorbis bisection included — so a teleport into a zone of streamed
/// loops spreads them over frames; the rest stay out of earshot a frame
/// longer, their time running. A resident clip's take-back is a pointer
/// and a message, and is not counted.
const STREAMED_TAKE_BACKS: usize = 2;

/// One started scene source.
#[derive(Debug, Clone, Copy)]
struct Sounding {
    /// The voice it is playing on; `None` while it is out of earshot
    /// (`reach.rs`), and for good once a one-shot has played out there.
    voice: Option<VoiceId>,
    /// Where it is in its clip, carried on while it holds no voice.
    timeline: Timeline,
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
        self.follow(world, clips, audio, &ears, &mut unheard);
        self.shots.follow(world, audio, &ears, &mut unheard);
        self.warn(&ears, unheard);
    }

    /// Says once per dimension that its positional sources are heard flat
    /// for want of a listener, and forgets it once one answers.
    ///
    /// Only when such a source sounds: a 2D game is not told it has no 3D
    /// ears, nor a scene with no sources that it has none at all. A
    /// finished one-shot still counts — [`Audio`] does not say when a voice
    /// ends, so it stays in `playing` (docs/decisions/158-*.md) — unless it
    /// played out while it held no voice.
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
        self.playing.retain(|&entity, sounding| {
            let uses = world
                .get::<AudioSource>(entity)
                .is_some_and(|source| source.clip_handle == Some(clip));
            if let Some(voice) = sounding.voice.filter(|_| uses) {
                audio.stop(voice);
            }
            !uses
        });
    }

    /// Runs the scene's clock on by `delta` seconds, and the one-shots'
    /// with it: the frame they sounded for. A delta that is not a positive
    /// number is no time.
    pub(super) fn elapse(&mut self, delta: f32) {
        match self.wall_delta.take() {
            Some(wall) => self.clock += wall,
            None if delta.is_finite() && delta > 0.0 => self.clock += f64::from(delta),
            None => {}
        }
        self.shots.elapse(delta);
    }

    /// Tells the scene's clock the wall clock at this frame (`Clock::elapsed`),
    /// so the next [`elapse`](Self::elapse) runs on by the time that really
    /// passed: the frame's delta is clamped at a quarter second and leaves a
    /// stall out, and a virtual source would fall behind the mixer by it.
    pub(super) fn note_wall(&mut self, now: Duration) {
        self.wall_delta = self
            .wall
            .replace(now)
            .map(|before| now.saturating_sub(before).as_secs_f64());
    }

    /// How many of the scene's sources have been started.
    #[cfg(test)]
    pub(super) fn len(&self) -> usize {
        self.playing.len()
    }

    /// How many of the scene's sources hold a voice.
    #[cfg(test)]
    pub(super) fn voiced(&self) -> usize {
        self.playing
            .values()
            .filter(|sounding| sounding.voice.is_some())
            .count()
    }

    /// Starts every `play_on_spawn` source that is not already sounding:
    /// on a voice if it is in earshot, keeping time without one if not.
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
            let played = Played { source, clip, at };
            let params = played.params(audio, 0.0);
            let timeline = Timeline::begin(self.clock, 0.0, clip, &params);
            let voice = (in_reach(source, at, ears, false) || !timeline.knows_length())
                .then(|| played.play(audio, ears, unheard, params, Duration::ZERO));
            self.playing.insert(entity, Sounding { voice, timeline });
        }
    }

    /// Moves every sounding source to where its entity now is; lets a voice
    /// go out of earshot and takes one again back in it, where the source
    /// would have got to (`reach.rs`, `timeline.rs`).
    ///
    /// A voice whose source is gone — the entity despawned, or the component
    /// taken off — is stopped here. Nothing else would ever stop a looping
    /// one, and a despawned entity's ambience playing on is the bug this
    /// exists to prevent.
    ///
    /// A source holding no voice costs its place and a distance a frame, not
    /// a message to the mixer; one that played out there costs nothing.
    fn follow(
        &mut self,
        world: &World,
        clips: Option<&Clips>,
        audio: &mut Audio,
        ears: &Ears,
        unheard: &mut Unheard,
    ) {
        let mut gone = Vec::new();
        let clock = self.clock;
        let mut streams_left = STREAMED_TAKE_BACKS;

        for (&entity, sounding) in &mut self.playing {
            let Some(source) = world.get::<AudioSource>(entity) else {
                gone.push((entity, sounding.voice));
                continue;
            };
            let Some(voice) = sounding.voice else {
                // Out of earshot. Played out there: nothing left to hear.
                let Some(from) = sounding.timeline.at(clock) else {
                    continue;
                };
                let at = place_of(world, entity);
                self.not_finite.source(entity, source, at);
                let clip = clips
                    .zip(source.clip_handle)
                    .and_then(|(clips, handle)| clips.try_get(handle));
                let Some(clip) = clip.filter(|_| in_reach(source, at, ears, false)) else {
                    continue;
                };
                if clip.is_streamed() {
                    if streams_left == 0 {
                        continue;
                    }
                    streams_left -= 1;
                }
                // Faded in over the smoothing a moved voice ramps by: a
                // listener put inside its range in one frame (a respawn, a
                // door, a cut, ears gone) would otherwise hear it start
                // mid-waveform at full gain.
                let played = Played { source, clip, at };
                let params = played.params(audio, from);
                sounding.timeline = Timeline::begin(clock, from, clip, &params);
                sounding.voice = Some(played.play(audio, ears, unheard, params, SMOOTHING));
                continue;
            };

            let at = place_of(world, entity);
            self.not_finite.source(entity, source, at);
            if in_reach(source, at, ears, true) || !sounding.timeline.knows_length() {
                let (volume, pan) = heard(source.into(), at, ears, unheard);
                audio.set_gain(voice, volume, pan);
            } else {
                audio.stop(voice);
                sounding.voice = None;
            }
        }

        for (entity, voice) in gone {
            if let Some(voice) = voice {
                audio.stop(voice);
            }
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
    /// count their clips down by and the scene's sources out of earshot
    /// keep time by.
    pub(super) fn update_audio(&mut self, delta: f32) {
        if self.simulation.is_running() {
            let clips = self.clips.as_ref();
            self.scene_audio.update(&self.world, clips, &mut self.audio);
            self.scene_audio.elapse(delta);
        } else {
            self.scene_audio.silence(&mut self.audio);
        }

        // Whether or not anything is playing: the clips finished voices handed
        // back are freed here, on the thread that can afford to.
        self.audio.end_frame();
        // Once a second at most: a device on its way in is not there at once.
        #[cfg(target_os = "android")]
        if self.clock.frame_count().is_multiple_of(60) {
            self.audio.follow_device();
        }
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
#[cfg(test)]
mod tests_virtual;
