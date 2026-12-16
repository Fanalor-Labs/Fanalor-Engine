//! What a frame of players fired: each event as a game is handed it, and
//! the sounds due to play where their events say.

use fanalor_assets::{AssetPath, ClipSound};
use fanalor_ecs::Entity;

/// One [`ClipEvent`](fanalor_assets::ClipEvent) a playing clip fired: its
/// clock passed the event's time at a weight above its threshold.
///
/// Non-exhaustive: a 0.6.x patch may add a field, so outside this crate it is
/// read, not built — the engine fills it; a struct literal does not compile
/// (stage 173b, docs/decisions/173b-from-0-6-a-patch-keeps-the-api.md):
///
/// ```compile_fail
/// use fanalor_scene::ClipEventFired as S;
///
/// fn rebuilt(s: S) -> S {
///     S {
///         player: s.player,
///         clip: s.clip,
///         name: s.name,
///         arg: s.arg,
///         weight: s.weight,
///     }
/// }
/// ```
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct ClipEventFired {
    /// The entity whose [`AnimationPlayer`](super::AnimationPlayer) plays
    /// the clip — the event of a layer's clip is its player's too.
    pub player: Entity,
    /// The clip it is on, as the player names it.
    pub clip: AssetPath,
    /// The event's name.
    pub name: String,
    /// The event's argument.
    pub arg: String,
    /// Its clip's weight at the event's moment: its fade's weight, its share
    /// of a synced blend and its layer's weight, multiplied. 1 for a clip
    /// played alone.
    pub weight: f32,
}

/// A fired event's sound, due to be played at its target.
///
/// Plumbing between the clips and the core that plays the sounds, public
/// only because the two are separate crates: a game hears the sound, and
/// reads the event ([`ClipEventFired`]).
///
/// Non-exhaustive: a 0.6.x patch may add a field, so outside this crate it is
/// read, not built — the engine fills it; a struct literal does not compile
/// (stage 173b, docs/decisions/173b-from-0-6-a-patch-keeps-the-api.md):
///
/// ```compile_fail
/// use fanalor_scene::keyframes::ClipSoundDue as S;
///
/// fn rebuilt(s: S) -> S {
///     S {
///         player: s.player,
///         at: s.at,
///         target: s.target,
///         clip: s.clip,
///         sound: s.sound,
///     }
/// }
/// ```
#[doc(hidden)]
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct ClipSoundDue {
    /// The player whose clip fired it.
    pub player: Entity,
    /// The entity it plays at: the event's target under the player, or
    /// `None` when no entity has that path.
    pub at: Option<Entity>,
    /// The target as the event names it, for a warning.
    pub target: String,
    /// The clip whose event it is, for a warning.
    pub clip: AssetPath,
    /// What to play, and how.
    pub sound: ClipSound,
}

/// What [`advance_firing`](super::advance_firing) adds to: every event a
/// frame fired, in the order the players' clocks passed them, and their
/// sounds.
///
/// Non-exhaustive: a 0.6.x patch may add a field, so outside this crate it is
/// made from `Default` and filled by the engine; a struct literal does not
/// compile (stage 173b, docs/decisions/173b-from-0-6-a-patch-keeps-the-api.md):
///
/// ```compile_fail
/// use fanalor_scene::keyframes::FiredEvents as S;
///
/// fn rebuilt(s: S) -> S {
///     S {
///         events: s.events,
///         sounds: s.sounds,
///     }
/// }
/// ```
#[derive(Debug, Clone, Default, PartialEq)]
#[non_exhaustive]
pub struct FiredEvents {
    /// The events, player by player, each player's in the order its clocks
    /// passed them.
    pub events: Vec<ClipEventFired>,
    /// The sounds of the events that have one, in the same order: the
    /// core's to play.
    #[doc(hidden)]
    pub sounds: Vec<ClipSoundDue>,
}

impl FiredEvents {
    /// Empties both lists, keeping their room.
    pub fn clear(&mut self) {
        self.events.clear();
        self.sounds.clear();
    }

    /// Whether nothing fired.
    pub fn is_empty(&self) -> bool {
        self.events.is_empty() && self.sounds.is_empty()
    }
}
