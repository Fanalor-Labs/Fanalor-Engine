//! What a player asks of its character this tick, in the world's own
//! terms and as it travels: the input a client sends the server.

use fanalor_core::Input;
use fanalor_ecs::World;
use fanalor_render::glam::{Quat, Vec2, Vec3};
use fanalor_scene::{Camera3D, CameraFollow3D, Transform3D};
use serde::{Deserialize, Serialize};

/// One tick's wish: which way over the ground, whether to run, and the
/// tag, if held.
///
/// Already turned into the world's axes — the camera's yaw applied — so the
/// tick that moves the player, wherever it runs, needs nothing but this:
/// the server steps a client's player from what the client sent.
///
/// Whole numbers rather than floats, as arena's `Steer` is: a handful of
/// bytes on the wire, and the client predicts with the very value the
/// server decodes, so both move the player alike to the bit.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Steer {
    /// Over the ground along world `x`, `-127..=127` for `-1..=1`.
    pub x: i8,
    /// Over the ground along world `z`, the same.
    pub z: i8,
    /// Whether to run rather than walk.
    pub run: bool,
    /// The tag, if held this tick.
    pub tag: Option<Tag>,
}

/// The tag held this tick: which way it is aimed, and its number.
///
/// Held, not fired: whether a tag goes off is the simulation's to say —
/// the shooter's player ready ([`Player::can_tag`](crate::Player::can_tag))
/// in the very step that reads this input — so the client predicting and
/// the server deciding fire on the same input, and a client never fires a
/// tag the server's state would refuse. Aimed where the shooter saw its
/// target, which the server rewinds to (`tag.rs`). The number counts the
/// ticks the shooter has held the tag, so the server's word on a shot and
/// the shooter's own record of it name the same one.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tag {
    /// The direction, each axis `-32767..=32767` for `-1..=1`: under a
    /// hundredth of a degree from the aim, a millimetre in 10 m.
    pub aim: [i16; 3],
    /// This shooter's count of ticks holding the tag, wrapping.
    pub shot: u16,
}

/// `value` in `-1..=1` as a whole number in `-max..=max`; nothing for a
/// value that is not finite.
fn whole(value: f32, max: f32) -> f32 {
    if value.is_finite() {
        (value.clamp(-1.0, 1.0) * max).round()
    } else {
        0.0
    }
}

impl Tag {
    /// A tag aimed along `direction` (any length); `None` for one of no
    /// direction.
    pub fn along(direction: Vec3, shot: u16) -> Option<Self> {
        let unit = direction.try_normalize()?;
        let axis = |v: f32| whole(v, f32::from(i16::MAX)) as i16;
        Some(Self {
            aim: [axis(unit.x), axis(unit.y), axis(unit.z)],
            shot,
        })
    }

    /// The way it was aimed, unit length; `None` for one of no direction
    /// (a malformed input).
    pub fn direction(&self) -> Option<Vec3> {
        Vec3::from(self.aim.map(f32::from)).try_normalize()
    }
}

impl Steer {
    /// The keys (or the stick) read against the camera following the
    /// player: forward is away from the camera, over the ground.
    pub fn read(input: &Input, world: &World) -> Self {
        let forward = input.action_axis("move_back", "move_forward");
        let right = input.action_axis("move_left", "move_right");
        Self::towards(
            Vec2::new(right, forward),
            camera_turn(world),
            input.action("run").is_held(),
        )
    }

    /// `stick` (right, forward) turned by `yaw` about the world's up — the
    /// camera's turn — and kept no longer than one.
    pub fn towards(stick: Vec2, yaw: Quat, run: bool) -> Self {
        let forward = flat(yaw * Vec3::NEG_Z).unwrap_or(Vec2::new(0.0, -1.0));
        // Right of forward over the ground: forward × up.
        let right = Vec2::new(-forward.y, forward.x);
        Self::over_ground(right * stick.x + forward * stick.y, run)
    }

    /// Walking (or running) along `direction`, world `x` and `z`, clamped
    /// to one.
    pub fn over_ground(direction: Vec2, run: bool) -> Self {
        let direction = direction.clamp_length_max(1.0);
        Self {
            x: whole(direction.x, 127.0) as i8,
            z: whole(direction.y, 127.0) as i8,
            run,
            tag: None,
        }
    }

    /// The same, holding `tag`.
    pub fn tagging(self, tag: Option<Tag>) -> Self {
        Self { tag, ..self }
    }

    /// The direction over the ground, world `x` and `z`, at most one long.
    pub fn direction(&self) -> Vec2 {
        (Vec2::new(f32::from(self.x), f32::from(self.z)) / 127.0).clamp_length_max(1.0)
    }
}

/// The turn of the camera that follows something, or else of the first
/// active `Camera3D`; unturned with none.
pub(crate) fn camera_turn(world: &World) -> Quat {
    let follower = world
        .query::<CameraFollow3D>()
        .map(|(entity, _)| entity)
        .find(|&entity| world.get::<Camera3D>(entity).is_some_and(|c| c.active));
    let camera = follower.or_else(|| {
        world
            .query::<Camera3D>()
            .find(|(_, camera)| camera.active)
            .map(|(entity, _)| entity)
    });
    camera
        .and_then(|entity| world.get::<Transform3D>(entity))
        .map_or(Quat::IDENTITY, |transform| transform.rotation)
}

/// `v` over the ground (`x`, `z`), unit length; `None` when it points
/// straight up or down.
fn flat(v: Vec3) -> Option<Vec2> {
    Vec2::new(v.x, v.z).try_normalize()
}

#[cfg(test)]
mod tests {
    use fanalor_core::net::{decode, encode};

    use super::*;

    #[test]
    fn forward_is_away_from_the_camera_over_the_ground() {
        // Unturned, the camera looks down −Z.
        let ahead = Steer::towards(Vec2::new(0.0, 1.0), Quat::IDENTITY, false);
        assert_eq!(ahead.direction(), Vec2::new(0.0, -1.0));
        // Turned a quarter left, forward is −X; and looking down at the
        // player does not shorten the step.
        let turn = Quat::from_rotation_y(std::f32::consts::FRAC_PI_2) * Quat::from_rotation_x(-0.6);
        let left = Steer::towards(Vec2::new(0.0, 1.0), turn, true);
        assert!(
            left.direction().distance(Vec2::new(-1.0, 0.0)) < 1e-5,
            "{left:?}"
        );
        assert!(left.run);
    }

    #[test]
    fn right_is_right_of_forward_and_a_diagonal_is_no_faster() {
        let right = Steer::towards(Vec2::new(1.0, 0.0), Quat::IDENTITY, false);
        assert_eq!(right.direction(), Vec2::new(1.0, 0.0));
        let diagonal = Steer::towards(Vec2::new(1.0, 1.0), Quat::IDENTITY, false);
        assert!((diagonal.direction().length() - 1.0).abs() < 1e-6);
        // Whole numbers: within half a step of the exact diagonal.
        let exact = Vec2::new(1.0, -1.0).normalize();
        assert!(diagonal.direction().distance(exact) < 1.0 / 127.0);
    }

    #[test]
    fn a_camera_looking_straight_down_still_steers() {
        let down = Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2);
        let steer = Steer::towards(Vec2::new(0.0, 1.0), down, false);
        assert!(steer.direction().is_finite());
        assert!((steer.direction().length() - 1.0).abs() < 1e-5);
    }

    #[test]
    fn nonsense_steers_nowhere() {
        let steer = Steer::over_ground(Vec2::new(f32::NAN, f32::INFINITY), false);
        assert_eq!(steer.direction(), Vec2::ZERO);
        assert_eq!(Tag::along(Vec3::ZERO, 1), None);
        assert_eq!(Tag::along(Vec3::NAN, 1), None);
        assert_eq!(
            Tag::default().direction(),
            None,
            "a malformed tag aims nowhere"
        );
    }

    #[test]
    fn a_tag_keeps_its_aim_to_a_hundredth_of_a_degree() {
        let aim = Vec3::new(0.3, -0.12, -0.9).normalize();
        let tag = Tag::along(aim * 7.0, 900).expect("a direction");
        assert_eq!(tag.shot, 900);
        let back = tag.direction().expect("a direction");
        assert!(back.angle_between(aim).to_degrees() < 0.01, "{back} {aim}");
    }

    #[test]
    fn a_steer_travels_in_a_handful_of_bytes() {
        let walk = Steer::over_ground(Vec2::new(0.6, -0.8), true);
        let tagging = walk.tagging(Tag::along(Vec3::NEG_Z, 3000));
        let size = |steer: &Steer| encode(steer).expect("encodes").len();
        assert!(size(&walk) <= 4, "{}", size(&walk));
        assert!(size(&tagging) <= 12, "{}", size(&tagging));
        let back: Steer = decode(&encode(&tagging).expect("encodes")).expect("decodes");
        assert_eq!(back, tagging);
    }
}
