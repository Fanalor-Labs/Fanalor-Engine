//! A footstep each stride the player covers on the ground.

use fanalor_core::{PlayParams, Tick};
use fanalor_ecs::{Entity, World};
use fanalor_scene::hierarchy::children_of;
use fanalor_scene::{AudioSource, Name};

/// The player's child holding the footstep sound: an `AudioSource` that
/// never plays on its own (`play_on_spawn: false`), naming the clip
/// (`sounds/footstep.wav`), its volume and its range, so they are in the
/// scene where an author can change them.
pub const FEET: &str = "Feet";

/// Metres covered between two footsteps.
pub const STRIDE: f32 = 0.8;

/// How far the player has walked since its last footstep.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct Footsteps {
    walked: f32,
}

impl Footsteps {
    /// Adds a tick of `delta` seconds at `speed` metres a second, and
    /// answers whether a stride was finished — a footstep due. Off the
    /// ground nothing is walked, and a landing does not owe the steps of a
    /// fall.
    pub fn advance(&mut self, speed: f32, on_floor: bool, delta: f32) -> bool {
        if !on_floor || !speed.is_finite() || !delta.is_finite() {
            return false;
        }
        self.walked += speed.max(0.0) * delta.max(0.0);
        if self.walked < STRIDE {
            return false;
        }
        self.walked %= STRIDE;
        true
    }
}

/// The player's [`FEET`] child, if it has one.
pub fn feet_of(world: &World, player: Entity) -> Option<Entity> {
    children_of(world, player)
        .into_iter()
        .find(|&child| world.get::<Name>(child).is_some_and(|n| n.as_str() == FEET))
}

/// Plays the footstep the `feet` entity's `AudioSource` names, at its
/// volume and on its bus.
///
/// Unpositioned for now — centred, at the source's volume — until the
/// engine's positional one-shot ("play at an entity's place", built on
/// another branch of stage 160) lands; this is the one call to switch.
/// Feet with no source, or a clip not loaded (headless, or before the
/// window), play nothing; a missing file was already said by the clip
/// store.
pub fn play_footstep(tick: &mut Tick<'_>, feet: Entity) {
    let Some(source) = tick.world.get::<AudioSource>(feet) else {
        return;
    };
    let Some(clip) = source.clip_handle else {
        return;
    };
    let volume = source.volume;
    let pitch = source.pitch;
    let bus = tick.audio.bus(&source.bus);
    tick.audio.play_with(
        clip,
        PlayParams {
            volume,
            pitch,
            bus,
            ..PlayParams::default()
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_footstep_falls_due_each_stride_on_the_ground() {
        let mut feet = Footsteps::default();
        // 2 m/s for a second at 60 Hz: 2 m, so two strides of 0.8 m.
        let due = (0..60)
            .filter(|_| feet.advance(2.0, true, 1.0 / 60.0))
            .count();
        assert_eq!(due, 2);
    }

    #[test]
    fn nothing_is_walked_in_the_air_or_standing() {
        let mut feet = Footsteps::default();
        assert!(!(0..600).any(|_| feet.advance(5.0, false, 1.0 / 60.0)));
        assert!(!(0..600).any(|_| feet.advance(0.0, true, 1.0 / 60.0)));
        assert!(!feet.advance(f32::NAN, true, 1.0));
    }
}
