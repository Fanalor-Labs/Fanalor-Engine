//! A footstep each time a foot comes down: twice a cycle of the walk or
//! run the player is drawn playing, counted per player over the ground
//! velocity its animation shows.

use fanalor_core::{PlayParams, Tick};
use fanalor_ecs::{Entity, World};
use fanalor_scene::hierarchy::children_of;
use fanalor_scene::{AudioSource, CharacterBody3D, Name};
use serde::{Deserialize, Serialize};

use crate::animate::{RUN_SECONDS, RUN_SPEED, WALK_SECONDS, WALK_SPEED};
use crate::Player;

/// The player's child holding the footstep sound: an `AudioSource` that
/// never plays on its own (`play_on_spawn: false`), naming the clip
/// (`sounds/footstep.wav`), its volume and its range, so they are in the
/// scene where an author can change them.
pub const FEET: &str = "Feet";

/// Metres between two footfalls at `speed` metres a second: half the
/// ground one cycle of the blend tree's walk-to-run mix covers, as the
/// tree plays it.
///
/// The clips put a footfall at each half of their cycle. At the walk's
/// speed that is half of `Walk`'s second at 2 m/s, 1.0 m; at the run's,
/// half of `Run`'s 0.6 s at 5 m/s, 1.5 m. Between the two, the tree's
/// synced clips loop at their lengths averaged by the weights it gives
/// them — linear in the speed between the two thresholds — and the
/// stride is half of what that cycle covers. Below the walk's speed a
/// step is a walk's (a shuffle is a slow walk, not a quick idle); above
/// the run's, a run's.
pub fn stride(speed: f32) -> f32 {
    let speed = speed.clamp(WALK_SPEED, RUN_SPEED);
    let run = (speed - WALK_SPEED) / (RUN_SPEED - WALK_SPEED);
    let cycle = WALK_SECONDS + (RUN_SECONDS - WALK_SECONDS) * run;
    speed * cycle / 2.0
}

/// How far a player has walked since its last footstep: on the player,
/// put there by [`due`] the first time it walks, so each player keeps its
/// own count and a hot swap (d109) carries it over.
#[derive(Debug, Default, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Footsteps {
    /// Metres since the last footfall.
    walked: f32,
}

impl Footsteps {
    /// The registered name a scene file stores it under.
    pub const NAME: &'static str = "Footsteps";

    /// Adds a tick of `delta` seconds at `speed` metres a second, and
    /// answers whether a [`stride`] was finished — a footstep due. Off the
    /// ground nothing is walked, and a landing does not owe the steps of a
    /// fall.
    pub fn advance(&mut self, speed: f32, on_floor: bool, delta: f32) -> bool {
        if !on_floor || !speed.is_finite() || !delta.is_finite() {
            return false;
        }
        let speed = speed.max(0.0);
        self.walked += speed * delta.max(0.0);
        let stride = stride(speed);
        if self.walked < stride {
            return false;
        }
        // One step a tick: a tick long enough for two (a hitch) keeps
        // what is left of the second, not a debt of steps.
        self.walked = (self.walked - stride) % stride;
        true
    }
}

/// Advances every player's [`Footsteps`] by a tick of `delta` seconds and
/// answers the players whose footstep fell due.
///
/// What counts is the ground velocity the player keeps
/// ([`Player::ground_velocity`]), the one its animation shows: leaning on
/// a wall or a door it is drawn walking, and its steps go on sounding, as
/// they do for what it was asked rather than what the slide left.
pub fn due(world: &mut World, delta: f32) -> Vec<Entity> {
    let players: Vec<(Entity, f32)> = world
        .query::<Player>()
        .map(|(entity, player)| (entity, player.ground_velocity().length()))
        .collect();
    let mut stepped = Vec::new();
    for (player, speed) in players {
        let on_floor = world
            .get::<CharacterBody3D>(player)
            .is_some_and(CharacterBody3D::is_on_floor);
        if world.get::<Footsteps>(player).is_none() {
            world.insert(player, Footsteps::default());
        }
        let Some(feet) = world.get_mut::<Footsteps>(player) else {
            continue;
        };
        if feet.advance(speed, on_floor, delta) {
            stepped.push(player);
        }
    }
    stepped
}

/// Plays the footstep of every player whose step fell due this tick, at
/// its [`FEET`].
pub fn step(tick: &mut Tick<'_>) {
    for player in due(tick.world, tick.delta) {
        if let Some(feet) = feet_of(tick.world, player) {
            play_footstep(tick, feet);
        }
    }
}

/// The player's [`FEET`] child, if it has one.
pub fn feet_of(world: &World, player: Entity) -> Option<Entity> {
    children_of(world, player)
        .into_iter()
        .find(|&child| world.get::<Name>(child).is_some_and(|n| n.as_str() == FEET))
}

/// Plays the footstep the `feet` entity's `AudioSource` names at the feet:
/// its clip, volume, pitch and bus, heard over its range from where the
/// feet are and following them while it sounds (`TickAudio::play_at`).
/// Each step is a voice of its own, so a step's tail overlaps the next.
///
/// Feet with no source, or a clip not loaded (before the window), play
/// nothing; a missing file was already said by the clip store.
pub fn play_footstep(tick: &mut Tick<'_>, feet: Entity) {
    let Some(source) = tick.world.get::<AudioSource>(feet) else {
        return;
    };
    let Some(clip) = source.clip_handle else {
        return;
    };
    let range = source.range;
    let params = PlayParams {
        volume: source.volume,
        pitch: source.pitch,
        bus: tick.audio.bus(&source.bus),
        ..PlayParams::default()
    };
    tick.audio.play_at(tick.world, feet, clip, range, params);
}

#[cfg(test)]
mod tests {
    use fanalor_render::glam::Vec3;

    use super::*;

    const TICK: f32 = 1.0 / 60.0;

    fn steps_in(seconds: u32, speed: f32) -> usize {
        let mut feet = Footsteps::default();
        (0..seconds * 60)
            .filter(|_| feet.advance(speed, true, TICK))
            .count()
    }

    #[test]
    fn the_stride_is_the_clips_footfalls_at_the_blend_tree_s_speeds() {
        let near = |a: f32, b: f32| (a - b).abs() < 1e-5;
        // Walk: 1 s at 2 m/s, two footfalls — 1 m apart, two a second.
        assert!(near(stride(WALK_SPEED), 1.0), "{}", stride(WALK_SPEED));
        // Run: 0.6 s at 5 m/s — 1.5 m apart, 3⅓ a second.
        assert!(near(stride(RUN_SPEED), 1.5), "{}", stride(RUN_SPEED));
        // Half way, half each: a 0.8 s cycle at 3.5 m/s, 1.4 m a step.
        assert!(near(stride(3.5), 1.4), "{}", stride(3.5));
        // A shuffle steps as a walk does; a sprint past the run as a run.
        assert!(near(stride(0.5), 1.0) && near(stride(9.0), 1.5));
    }

    #[test]
    fn walking_steps_twice_a_second_and_running_three_and_a_third_times() {
        // 10 s of each at 60 Hz: 20 m walked in 1 m steps, 50 m run in
        // 1.5 m steps.
        assert_eq!(steps_in(10, WALK_SPEED), 20);
        assert_eq!(steps_in(10, RUN_SPEED), 33);
        assert_eq!(steps_in(10, 3.5), 25, "35 m in 1.4 m steps");
    }

    #[test]
    fn nothing_is_walked_in_the_air_or_standing() {
        let mut feet = Footsteps::default();
        assert!(!(0..600).any(|_| feet.advance(5.0, false, TICK)));
        assert!(!(0..600).any(|_| feet.advance(0.0, true, TICK)));
        assert!(!feet.advance(f32::NAN, true, 1.0));
        // A hitch of a second at a run is one step, not three.
        assert!(feet.advance(RUN_SPEED, true, 1.0));
        assert!(!feet.advance(RUN_SPEED, true, 0.0));
    }

    fn player(world: &mut World, velocity: Vec3) -> Entity {
        let entity = world.spawn();
        world.insert(
            entity,
            Player {
                velocity,
                ..Player::default()
            },
        );
        let mut body = CharacterBody3D::default();
        body.contact.on_floor = true;
        world.insert(entity, body);
        entity
    }

    #[test]
    fn each_player_keeps_its_own_count() {
        let mut world = World::new();
        let walker = player(&mut world, Vec3::new(WALK_SPEED, 0.0, 0.0));
        let runner = player(&mut world, Vec3::new(0.0, 0.0, -RUN_SPEED));
        let mut counts = (0, 0);
        for _ in 0..600 {
            for stepped in due(&mut world, TICK) {
                if stepped == walker {
                    counts.0 += 1;
                } else if stepped == runner {
                    counts.1 += 1;
                }
            }
        }
        assert_eq!(counts, (20, 33));
    }

    #[test]
    fn a_player_drawn_walking_into_a_wall_keeps_stepping() {
        // Against a wall the slide moves it nowhere, but the velocity it
        // keeps — what its animation shows — is a walk.
        let mut world = World::new();
        let leaning = player(&mut world, Vec3::new(0.0, -0.2, -WALK_SPEED));
        let steps = (0..120)
            .filter(|_| due(&mut world, TICK).contains(&leaning))
            .count();
        assert_eq!(steps, 4);
    }
}
