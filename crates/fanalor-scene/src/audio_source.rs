//! The audio source component: an entity that makes a sound.
//!
//! Unity's `AudioSource`, Godot's `AudioStreamPlayer2D`, Unreal's
//! `AudioComponent`. All three settled on the same shape — a clip, a gain, a
//! pitch, a loop flag, an autoplay flag and a falloff — and on the same
//! division of labour: the component says *what* and *how loud*, and the
//! engine decides where in the mix that lands each frame. This is that
//! component; the arithmetic behind "where in the mix" is
//! [`fanalor_audio::spatial`] in 2D and [`fanalor_audio::spatial3d`] in 3D.

use fanalor_assets::{AssetPath, Clips, Handle};
use fanalor_audio::{Buses, Clip, PlayParams};

/// A sound an entity can play, positioned by that entity's [`Transform2D`]
/// or [`Transform3D`] — or by its chain's, for a grouping node
/// ([`placed_in`]) — and heard by the listener of that dimension
/// ([`audio_listener::active_in`]). One with no transform at or above it
/// is 2D, at the origin, as a listener with none is
/// ([`audio_listener::heard_in`]). One with no listener of its dimension
/// plays unpositioned: its own volume, centred.
///
/// [`Transform2D`]: crate::transform::Transform2D
/// [`Transform3D`]: crate::transform3d::Transform3D
/// [`placed_in`]: crate::hierarchy::placed_in
/// [`audio_listener::active_in`]: crate::audio_listener::active_in
/// [`audio_listener::heard_in`]: crate::audio_listener::heard_in
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct AudioSource {
    /// The sound this source plays, by path relative to the asset root.
    ///
    /// `None` is a source with nothing to play, which is what an entity looks
    /// like between being given the component and being given a file.
    #[serde(default)]
    pub clip: Option<AssetPath>,
    /// The handle `clip` currently resolves to, if any.
    ///
    /// Never serialised, for the same reason [`Sprite2D::texture_handle`] is
    /// not: it addresses a slot in whichever store loaded this session, which
    /// means nothing across a save, a load, or two runs of the same binary.
    ///
    /// [`Sprite2D::texture_handle`]: crate::sprite::Sprite2D::texture_handle
    #[serde(skip)]
    pub clip_handle: Option<Handle<Clip>>,
    /// Linear gain before the distance falloff. `1.0` plays it as recorded.
    #[serde(default = "one")]
    pub volume: f32,
    /// Playback speed, which also shifts the pitch. `1.0` is as recorded.
    #[serde(default = "one")]
    pub pitch: f32,
    /// Whether the clip starts again at its end instead of finishing.
    ///
    /// Ambience and music; a coin is not this. A looping source is stopped by
    /// the engine when its entity loses the component or the world stops, and
    /// by nothing else.
    #[serde(default)]
    pub looping: bool,
    /// Whether the engine starts it as soon as the world is live.
    ///
    /// Unity's `playOnAwake`, Godot's `autoplay`. Off by default: most sources
    /// are triggered by something happening, and one that started itself the
    /// moment it was authored would be a surprise in the editor's play mode.
    #[serde(default)]
    pub play_on_spawn: bool,
    /// How far away the source can still be heard, in world units.
    ///
    /// The distance at which it reaches silence, in either dimension. In 2D
    /// it is also the distance that maps to a fully panned ear; in 3D the
    /// pan comes from the direction alone — see [`fanalor_audio::spatial`]
    /// and [`fanalor_audio::spatial3d`] for the curve and the pans. `0.0`
    /// means the sound is not positional at all: full volume, centred,
    /// wherever the listener is. That is the right answer for music and for
    /// UI, and it is why this is a number rather than a `spatial: bool`
    /// beside it.
    #[serde(default = "default_range")]
    pub range: f32,
    /// The bus this source is heard on, by name.
    ///
    /// A name and not an id, so the file still means the same bus after the
    /// game's table changes order. Empty is the master, which is also what a
    /// file written before buses existed gets: every source it has keeps
    /// playing at the level it was authored at.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub bus: String,
}

/// `1.0`, for the fields a scene file may leave out.
///
/// A missing `volume` has to mean "as recorded" rather than `f32::default()`,
/// which is silence — a file written before a field existed must not go quiet
/// when the field arrives.
fn one() -> f32 {
    1.0
}

/// Ten world units: far enough that a source across a small room is audible
/// and one across a level is not.
///
/// A number the author is expected to change, not a constant the engine
/// depends on. It exists because a source dropped into a scene with `0.0`
/// would not be positional at all, and "it plays but it does not move" is a
/// worse first impression than "it fades sooner than I wanted".
const DEFAULT_RANGE: f32 = 10.0;

fn default_range() -> f32 {
    DEFAULT_RANGE
}

impl Default for AudioSource {
    fn default() -> Self {
        Self {
            clip: None,
            clip_handle: None,
            volume: 1.0,
            pitch: 1.0,
            looping: false,
            play_on_spawn: false,
            range: DEFAULT_RANGE,
            bus: String::new(),
        }
    }
}

impl AudioSource {
    /// The registered name a scene file stores it under.
    pub const NAME: &'static str = "AudioSource";

    /// A source naming `path`, not yet resolved against any store.
    pub fn new(path: AssetPath) -> Self {
        Self {
            clip: Some(path),
            ..Default::default()
        }
    }

    /// Sets or clears the clip path and refreshes the runtime handle.
    ///
    /// No device, the way [`Sprite2D::set_atlas`] needs no GPU: decoding is
    /// arithmetic over a file, and whether anything can be heard is settled
    /// much later, by [`Audio`](fanalor_audio::Audio).
    ///
    /// [`Sprite2D::set_atlas`]: crate::sprite::Sprite2D::set_atlas
    pub fn set_clip(&mut self, path: Option<AssetPath>, clips: &mut Clips) {
        match path {
            None => {
                self.clip = None;
                self.clip_handle = None;
            }
            Some(path) => {
                let handle = clips.load(&path);
                self.clip = Some(path);
                self.clip_handle = Some(handle);
            }
        }
    }

    /// How this source wants to be played, before anything positional.
    ///
    /// The pan and the final volume are decided per frame from where the
    /// entity is; this carries what the author set. Keeping the conversion
    /// here rather than in the loop is what stops a second caller — a prefab
    /// spawning a sound, a tick playing one directly — inventing a slightly
    /// different one.
    ///
    /// `buses` resolves the bus name, registering it if this is the first
    /// source to use it.
    pub fn params(&self, buses: &mut Buses) -> PlayParams {
        PlayParams::new()
            .with_volume(self.volume)
            .with_pitch(self.pitch)
            .with_pan(0.0)
            .with_looping(self.looping)
            .with_bus(buses.id(&self.bus))
    }
}

#[cfg(test)]
mod tests;
