//! A 3D character moved by the game rather than by forces.

use fanalor_ecs::Entity;
use fanalor_render::glam::{Quat, Vec3};
use serde::{Deserialize, Serialize};

/// Marks an entity with a convex `Collider3D` — a capsule, usually — as a
/// character a game moves with `fanalor_physics3d::character::move_and_slide`,
/// and holds how it slides and what it touched.
///
/// Godot's `CharacterBody3D`, the 3D twin of
/// [`CharacterBody2D`](crate::CharacterBody2D) with the same fields: a velocity in, a move
/// that stops at walls and slides along them, floors told from walls by
/// their slope. Like a `RigidBody3D` it is a root of the hierarchy, its
/// `Transform3D` read as world space; its non-physics children (a model)
/// follow it, and a `Collider3D` under it joins it as a body's would — an
/// obstacle to the bodies the step moves, never to its own cast. Only the
/// collider on its own entity is cast. It should carry no `RigidBody3D`.
///
/// Its capsule does not turn: face the model under it (a non-physics
/// child) in the per-frame tick, as a mouse look is read
/// (docs/decisions/151-mouse-look-is-a-rate-beside-the-stick-and-a.md).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CharacterBody3D {
    /// Which way is up: what a floor faces, and a ceiling faces away from.
    /// Normalised on use; one of no length is `+y`.
    pub up: Vec3,
    /// The steepest a floor may be, in radians from `up`. Steeper is a wall;
    /// a slope at the limit is a floor, given
    /// [`FLOOR_ANGLE_SLACK`](crate::floor_angle::FLOOR_ANGLE_SLACK) for
    /// rounding.
    pub floor_max_angle: f32,
    /// The gap kept from what it touches, in metres, so the next move
    /// starts clear of it rather than a rounding inside.
    pub skin: f32,
    /// How far down it reaches for a floor to stay on — walking off a small
    /// step, or down a slope faster than it falls. Zero never snaps. Not
    /// while moving up: a jump leaves the floor.
    pub snap: f32,
    /// The highest ledge it walks up onto rather than stopping at, in
    /// metres (Unity's `stepOffset`).
    pub step_height: f32,
    /// Whether standing on a slope holds still rather than sliding down it
    /// under gravity.
    pub stop_on_slope: bool,
    /// The most surfaces one move slides along.
    pub max_slides: u32,
    /// The most force, in newtons, it pushes a dynamic body it walks into
    /// with: an impulse of at most `push_force × delta` a move, along the
    /// contact's normal at the contact point, so a heavier crate moves less
    /// and one pushed high may tip. Never faster than the character moves
    /// into it. Zero pushes nothing — the body is a wall, as any other.
    pub push_force: f32,
    /// Whether walking up or down a floor's slope covers the same ground
    /// across `up` per second as walking on the flat — Godot's
    /// `floor_constant_speed`, measured across rather than along the slope.
    pub constant_speed_on_slopes: bool,
    /// Whether a floor turning about `up` turns the character's own
    /// `Transform3D` with it, as well as carrying it round. Off keeps it
    /// facing as it was.
    pub carry_rotation: bool,
    /// What the last move touched. Never saved.
    #[serde(skip)]
    pub contact: CharacterContact3D,
}

/// What a 3D character's last move touched:
/// [`CharacterContact2D`](crate::CharacterContact2D) in three dimensions.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct CharacterContact3D {
    /// Whether the last move ended on a floor.
    pub on_floor: bool,
    /// Whether the last move touched a wall.
    pub on_wall: bool,
    /// Whether the last move touched a ceiling.
    pub on_ceiling: bool,
    /// The floor's normal while on one; zero otherwise.
    pub floor_normal: Vec3,
    /// The last wall's normal while on one; zero otherwise.
    pub wall_normal: Vec3,
    /// The collider it stands on.
    pub floor: Option<Entity>,
    /// Where the floor was, and how it was turned, when it was last stood
    /// on: the next move carries the character by however far it has moved
    /// and turned since — a moving platform, kinematic, animated or moved
    /// by the game.
    pub floor_pose: Option<(Vec3, Quat)>,
    /// How fast the floor carried it on the last move, in metres per
    /// second: what a game adds to a jump off a moving platform, if it
    /// wants the platform's speed kept.
    pub platform_velocity: Vec3,
}

impl Default for CharacterBody3D {
    fn default() -> Self {
        Self {
            up: Vec3::Y,
            floor_max_angle: std::f32::consts::FRAC_PI_4,
            skin: 0.01,
            snap: 0.1,
            step_height: 0.35,
            stop_on_slope: true,
            max_slides: 6,
            push_force: 0.0,
            constant_speed_on_slopes: false,
            carry_rotation: false,
            contact: CharacterContact3D::default(),
        }
    }
}

impl CharacterBody3D {
    /// The registered name a scene file stores it under.
    pub const NAME: &'static str = "CharacterBody3D";

    /// Whether the last move ended on a floor.
    pub fn is_on_floor(&self) -> bool {
        self.contact.on_floor
    }

    /// Whether the last move touched a wall.
    pub fn is_on_wall(&self) -> bool {
        self.contact.on_wall
    }

    /// Whether the last move touched a ceiling.
    pub fn is_on_ceiling(&self) -> bool {
        self.contact.on_ceiling
    }

    /// `up`, normalised, or `+y` for one of no length or not finite.
    pub fn up_direction(&self) -> Vec3 {
        self.up
            .try_normalize()
            .filter(|up| up.is_finite())
            .unwrap_or(Vec3::Y)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_default_character_writes_its_tuning_and_not_its_contact() {
        let text = ron::to_string(&CharacterBody3D::default()).expect("writes");
        assert!(!text.contains("contact"), "{text}");
        let back: CharacterBody3D = ron::from_str("(snap: 0.0)").expect("reads");
        assert_eq!(back.snap, 0.0);
        assert_eq!(back.max_slides, 6);
        assert_eq!(back.step_height, 0.35);
        assert_eq!(back.push_force, 0.0, "pushes nothing unless told to");
        assert!(!back.constant_speed_on_slopes && !back.carry_rotation);
        let flat = CharacterBody3D {
            up: Vec3::ZERO,
            ..back.clone()
        };
        assert_eq!(flat.up_direction(), Vec3::Y);
        let nan = CharacterBody3D {
            up: Vec3::new(f32::NAN, 1.0, 0.0),
            ..back
        };
        assert_eq!(nan.up_direction(), Vec3::Y);
    }
}
