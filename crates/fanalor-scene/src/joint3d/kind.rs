//! What a 3D joint holds: its kind, and the parameters each kind has.

use fanalor_render::glam::Vec3;
use serde::{Deserialize, Serialize};

use crate::joint::{AngleLimit, LinearMotor, Motor, RestSpring, Spring, TranslationLimit};

/// What a 3D joint holds.
///
/// The five Jolt, Rapier, Unity and Godot all have, under the names Jolt
/// and Rapier give them, and 2D's mouse joint for dragging. An axis is in
/// `b`'s space — the world's when `b` is the world — and seen from `a` at
/// the joint's `reference`; its length does not matter, and a zero axis
/// joins nothing.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum JointKind3D {
    /// The two bodies held as one: the anchors together and the turn kept —
    /// 2D's weld.
    Fixed,
    /// The anchors held together and `a` free to turn only about `axis` — a
    /// door, a wheel's axle, a lever (2D's revolute).
    Hinge {
        /// The line it turns about. Up by default: a door.
        #[serde(default = "up")]
        axis: Vec3,
        /// How far it may turn, in radians either way of the reference,
        /// counter-clockwise about the axis seen from its tip. Within half
        /// a turn: the angle is read from the bodies' rotations, which do
        /// not count turns.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        limit: Option<AngleLimit>,
        /// A motor turning `a` against `b` about the axis.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        motor: Option<Motor>,
        /// Pulls the angle towards the spring's rest — radians from the
        /// reference — a door closing itself.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        spring: Option<RestSpring>,
    },
    /// The anchors held together and `a` free to turn every way — a
    /// shoulder, a chain's link, a pendulum's pivot — within an optional
    /// cone about `axis` and an optional twist about it (Jolt's swing-twist,
    /// Godot's `ConeTwistJoint3D`).
    Ball {
        /// The cone's centre line, and what the twist turns about. Down by
        /// default: a pendulum hangs along it.
        #[serde(default = "down")]
        axis: Vec3,
        /// How far `a`'s axis may swing from `b`'s, in radians.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        cone_limit: Option<f32>,
        /// How far `a` may twist about the axis, in radians either way of
        /// the reference.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        twist_limit: Option<AngleLimit>,
    },
    /// A slider: `a`'s anchor kept on the line through `b`'s along `axis`
    /// and its turn kept, free only to slide — a piston, a lift, a drawer.
    Prismatic {
        /// The line it slides along. Right by default.
        #[serde(default = "right")]
        axis: Vec3,
        /// How far it may slide, in metres along the axis from where the
        /// anchors meet.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        limit: Option<TranslationLimit>,
        /// A motor sliding `a` along the axis against `b`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        motor: Option<LinearMotor>,
        /// Pulls the slide towards the spring's rest along the axis.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        spring: Option<RestSpring>,
    },
    /// The anchors kept between `min` and `max` metres apart, free to turn —
    /// a rod at `min == max`, a rope at `min` zero (Jolt's
    /// `DistanceConstraint`).
    Distance {
        /// The shortest distance held.
        #[serde(default)]
        min: f32,
        /// The longest distance held. A metre by default.
        #[serde(default = "one")]
        max: f32,
        /// The limits as a spring instead of rigid — a bungee rope; `None`
        /// holds them rigidly.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        spring: Option<Spring>,
    },
    /// `a`'s anchor pulled towards `b`'s — the target, a point in the world
    /// when `b` is the world — by a spring no stronger than `max_force`:
    /// 2D's mouse joint, what dragging a body with the pointer is. Move the
    /// target by moving `anchor_b`.
    Mouse {
        /// The most force it pulls with, in newtons. A thousand by default,
        /// as each field defaults to 2D's testbed tuning on its own.
        #[serde(default = "mouse_force")]
        max_force: f32,
        /// How stiff the pull is, in hertz; `0` pulls as hard as a joint
        /// holds its anchors.
        #[serde(default = "mouse_hertz")]
        hertz: f32,
        /// `0` overshoots and swings about the target, `1` settles on it.
        #[serde(default = "mouse_damping")]
        damping_ratio: f32,
    },
}

fn up() -> Vec3 {
    Vec3::Y
}

fn down() -> Vec3 {
    Vec3::NEG_Y
}

fn right() -> Vec3 {
    Vec3::X
}

fn one() -> f32 {
    1.0
}

/// A mouse joint's tuning: 2D's, Box2D's testbed's.
const MOUSE: (f32, f32, f32) = (1000.0, 5.0, 0.7);

fn mouse_force() -> f32 {
    MOUSE.0
}

fn mouse_hertz() -> f32 {
    MOUSE.1
}

fn mouse_damping() -> f32 {
    MOUSE.2
}

impl Default for JointKind3D {
    /// A free ball joint: 2D's default pin, in three dimensions.
    fn default() -> Self {
        Self::Ball {
            axis: Vec3::NEG_Y,
            cone_limit: None,
            twist_limit: None,
        }
    }
}

impl JointKind3D {
    /// What the kind is called, for an editor and a log.
    pub fn name(&self) -> &'static str {
        match self {
            Self::Fixed => "fixed",
            Self::Hinge { .. } => "hinge",
            Self::Ball { .. } => "ball",
            Self::Prismatic { .. } => "prismatic",
            Self::Distance { .. } => "distance",
            Self::Mouse { .. } => "mouse",
        }
    }

    /// Every kind's [`name`](Self::name), in the order an editor lists them.
    pub const NAMES: [&'static str; 6] =
        ["fixed", "hinge", "ball", "prismatic", "distance", "mouse"];

    /// The kind called `name`, with the parameters a new one starts from; a
    /// ball joint for a name that is none of [`NAMES`](Self::NAMES).
    pub fn named(name: &str) -> Self {
        match name {
            "fixed" => Self::Fixed,
            "hinge" => Self::hinge(Vec3::Y),
            "prismatic" => Self::prismatic(Vec3::X),
            "distance" => Self::rod(1.0),
            "mouse" => Self::mouse(),
            _ => Self::default(),
        }
    }

    /// A hinge about `axis`, free to turn all the way round.
    pub fn hinge(axis: Vec3) -> Self {
        Self::Hinge {
            axis,
            limit: None,
            motor: None,
            spring: None,
        }
    }

    /// A slider along `axis`, free to slide as far as it is pushed.
    pub fn prismatic(axis: Vec3) -> Self {
        Self::Prismatic {
            axis,
            limit: None,
            motor: None,
            spring: None,
        }
    }

    /// A rigid rod `length` long.
    pub fn rod(length: f32) -> Self {
        Self::Distance {
            min: length,
            max: length,
            spring: None,
        }
    }

    /// A rope: slack up to `length`, taut at it.
    pub fn rope(length: f32) -> Self {
        Self::Distance {
            min: 0.0,
            max: length,
            spring: None,
        }
    }

    /// A pull towards the target with 2D's tuning: five hertz, damped to
    /// settle, a thousand newtons at most.
    pub fn mouse() -> Self {
        Self::Mouse {
            max_force: MOUSE.0,
            hertz: MOUSE.1,
            damping_ratio: MOUSE.2,
        }
    }

    /// The kind's axis, if it has one: a hinge's, a ball's, a slider's.
    pub fn axis(&self) -> Option<Vec3> {
        match *self {
            Self::Hinge { axis, .. } | Self::Ball { axis, .. } | Self::Prismatic { axis, .. } => {
                Some(axis)
            }
            _ => None,
        }
    }

    /// Whether a motor drives it, or a hand pulls it: its bodies' island
    /// then never sleeps.
    pub fn is_driven(&self) -> bool {
        match self {
            Self::Hinge { motor: Some(m), .. } => m.speed != 0.0 && m.max_torque > 0.0,
            Self::Prismatic { motor: Some(m), .. } => m.speed != 0.0 && m.max_force > 0.0,
            Self::Mouse { max_force, .. } => *max_force > 0.0,
            _ => false,
        }
    }
}
