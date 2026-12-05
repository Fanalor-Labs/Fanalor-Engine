//! Following a target in 3D: a third-person camera on a spring arm, or a
//! first-person one at the target's eyes, turned by look actions.
//!
//! Cinemachine's Third Person Follow and Godot's `SpringArm3D` in one
//! component, [`CameraFollow3D`], the twin of
//! [`CameraFollow2D`](super::CameraFollow2D) — the 2D one frames a target
//! in a plane, this one orbits it. The camera turns about the target by a
//! yaw (about the world's +y) and a pitch (about its own +x), read from
//! look actions **per frame**: a mouse look is the frame's motion as a
//! rate (docs/decisions/151-mouse-look-is-a-rate-beside-the-stick-and-a.md),
//! so a fixed tick would turn by it unevenly. Third person, it sits
//! `distance` behind the pivot along the arm, and a ball of `arm_radius`
//! cast from the pivot shortens the arm where a wall is in the way — at
//! once, so the camera never passes through it — and lets it out again at
//! the `smoothing` rate.
//!
//! The cast is the 3D world's, which this crate cannot see: the caller
//! passes an [`ArmCast`] (`fanalor_physics3d::query3d::SpringArm`).

mod step;

pub(super) use step::update;

use fanalor_ecs::{Entity, World};
use fanalor_render::glam::{Quat, Vec2, Vec3};
use serde::{Deserialize, Serialize};

use crate::format::SceneRefs;
use crate::scene_id::SceneId;

/// Keeps the entity — a [`Camera3D`](crate::Camera3D), usually — orbiting
/// `target` on a spring arm, or at its eyes, turned by look actions.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CameraFollow3D {
    /// What it follows, by identity; `None` follows nothing.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target: Option<SceneId>,
    /// Behind the target on an arm, or at its eyes.
    pub mode: FollowMode3D,
    /// The pivot it turns about, from the target's origin in world axes, in
    /// metres: a character's shoulders, or its eyes.
    pub offset: Vec3,
    /// The lowest and highest pitch, in radians: below zero looks down.
    /// Kept inside ±89°, where the yaw still means something; written
    /// high to low, the same range.
    pub pitch_limits: Vec2,
    /// The least and most yaw, in radians from looking down −z, either
    /// way round; `None` — the default, and not written — turns all the
    /// way round.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub yaw_limits: Option<Vec2>,
    /// How fast the pivot closes on the target, and the arm lets out after
    /// a wall: the share of the distance left closed per second, as an
    /// exponential rate, so the frame rate does not change where it ends
    /// up. Zero snaps.
    pub smoothing: f32,
    /// The actions that turn it; `None` — the default, and not written — is
    /// turned only by the game, through [`Self::turn`].
    #[serde(skip_serializing_if = "Option::is_none")]
    pub look: Option<LookActions>,
    /// Radians turned per second at an action strength of one: a stick
    /// held over, or a mouse moving at the rate its binding's scale names.
    pub look_speed: f32,
    /// What it remembers from frame to frame. Never saved.
    #[serde(skip)]
    pub state: Follow3DState,
}

/// Where a [`CameraFollow3D`] sits.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum FollowMode3D {
    /// Behind the pivot on an arm that shortens at walls.
    ThirdPerson {
        /// How far behind the pivot, in metres, with nothing in the way.
        distance: f32,
        /// The radius of the ball the arm casts, in metres: how far the
        /// camera keeps from a wall, so its near plane does not cut it.
        arm_radius: f32,
    },
    /// At the pivot: the target's eyes. No arm.
    FirstPerson,
}

/// The four actions that turn a follower — names in the game's input map.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LookActions {
    /// Turns it left.
    pub left: String,
    /// Turns it right.
    pub right: String,
    /// Tilts it down.
    pub down: String,
    /// Tilts it up.
    pub up: String,
}

/// A 3D follower's memory between frames.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Follow3DState {
    /// Its yaw and pitch, in radians; `None` until the first frame takes
    /// them from where the camera was put.
    angles: Option<(f32, f32)>,
    /// Where the pivot was last frame; `None` snaps onto the target.
    pivot: Option<Vec3>,
    /// How long the arm is now, in metres.
    arm: f32,
    /// Whether a missing target has been said, so it is said once.
    missing: bool,
}

/// The cast a third-person arm makes: the caller's 3D world, which this
/// crate cannot see.
pub trait ArmCast {
    /// How far a ball of `radius` moves from `from` towards `to` before it
    /// meets anything but the colliders of `ignore` (and what they own), in
    /// metres: the whole way when nothing is in the way. A ball already
    /// touching a wall at `from` moves nowhere.
    fn cast(&self, world: &World, from: Vec3, to: Vec3, radius: f32, ignore: &[Entity]) -> f32;
}

/// No arm cast: every arm is its full length. For a world with no 3D
/// physics, and tests.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoArmCast;

impl ArmCast for NoArmCast {
    fn cast(&self, _: &World, from: Vec3, to: Vec3, _: f32, _: &[Entity]) -> f32 {
        from.distance(to)
    }
}

impl Default for CameraFollow3D {
    fn default() -> Self {
        Self {
            target: None,
            mode: FollowMode3D::ThirdPerson {
                distance: 4.0,
                arm_radius: 0.2,
            },
            offset: Vec3::new(0.0, 1.5, 0.0),
            pitch_limits: Vec2::new(-1.2, 1.2),
            yaw_limits: None,
            smoothing: 10.0,
            look: None,
            look_speed: 3.0,
            state: Follow3DState::default(),
        }
    }
}

/// The steepest pitch, in radians: ±89°.
const STEEPEST: f32 = 89.0 * std::f32::consts::PI / 180.0;

impl CameraFollow3D {
    /// The registered name a scene file stores it under.
    pub const NAME: &'static str = "CameraFollow3D";

    /// Following `target` third person, with the defaults.
    pub fn new(target: SceneId) -> Self {
        Self {
            target: Some(target),
            ..Self::default()
        }
    }

    /// Following `target` first person, its eyes `eyes` above its origin.
    pub fn first_person(target: SceneId, eyes: f32) -> Self {
        Self {
            target: Some(target),
            mode: FollowMode3D::FirstPerson,
            offset: Vec3::Y * eyes,
            ..Self::default()
        }
    }

    /// Its yaw, in radians from looking down −z, turning left — what a
    /// character's model faces to look where the camera does. Zero before
    /// its first frame.
    pub fn yaw(&self) -> f32 {
        self.state.angles.map_or(0.0, |(yaw, _)| yaw)
    }

    /// Its pitch, in radians: below zero looks down. Zero before its first
    /// frame.
    pub fn pitch(&self) -> f32 {
        self.state.angles.map_or(0.0, |(_, pitch)| pitch)
    }

    /// Which way is forward and which is right, level, for its yaw: what a
    /// walk relative to the camera is made of —
    /// `forward * stick.y + right * stick.x`.
    pub fn flat_basis(&self) -> (Vec3, Vec3) {
        let turn = Quat::from_rotation_y(self.yaw());
        (turn * Vec3::NEG_Z, turn * Vec3::X)
    }

    /// Turns it by `yaw` and `pitch` radians, within its limits — the
    /// game's own look, or a cutscene's. Before its first frame, from
    /// looking down −z.
    pub fn turn(&mut self, yaw: f32, pitch: f32) {
        let (was_yaw, was_pitch) = self.state.angles.unwrap_or((0.0, 0.0));
        self.state.angles = Some(self.limited(was_yaw + yaw, was_pitch + pitch));
    }

    /// Lands on the target next frame instead of travelling to it — after
    /// a teleport, a scene change, a new target.
    pub fn snap(&mut self) {
        self.state.pivot = None;
    }

    /// `yaw` and `pitch` inside the limits; a value that is not a number
    /// is zero. A pair of limits written high to low holds as written low
    /// to high — the same arc, not none — and yaw limits that are not
    /// numbers turn all the way round, as `None` does.
    fn limited(&self, yaw: f32, pitch: f32) -> (f32, f32) {
        let yaw = if yaw.is_finite() { yaw } else { 0.0 };
        let pitch = if pitch.is_finite() { pitch } else { 0.0 };
        let yaw = match self.yaw_limits {
            Some(limits) if limits.is_finite() => {
                yaw.clamp(limits.min_element(), limits.max_element())
            }
            // Unbounded, kept in one turn either way of zero.
            _ => {
                (yaw + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU)
                    - std::f32::consts::PI
            }
        };
        // Each inside ±89°; one that is not a number is that end of it.
        let (x, y) = (self.pitch_limits.x, self.pitch_limits.y);
        let held = |limit: f32, otherwise: f32| {
            if limit.is_nan() {
                otherwise
            } else {
                limit.clamp(-STEEPEST, STEEPEST)
            }
        };
        let low = held(x.min(y), -STEEPEST);
        let high = held(x.max(y), STEEPEST);
        (yaw, pitch.clamp(low, high))
    }
}

impl SceneRefs for CameraFollow3D {
    fn remap(&mut self, map: &dyn Fn(SceneId) -> Option<SceneId>) {
        if let Some(id) = self.target {
            self.target = Some(map(id).unwrap_or(id));
        }
    }
}

#[cfg(test)]
mod tests;
