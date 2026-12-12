//! One physical control an action can be bound to.

use winit::event::MouseButton;
use winit::keyboard::KeyCode;

use super::motion::MouseAxis;

mod identity;
mod touch_dir;
mod zone;

pub(crate) use touch_dir::stick_radius;
pub use touch_dir::TouchDir;
pub(crate) use zone::has_size;
pub use zone::TouchZone;

/// A key, a mouse button, a gamepad button, one direction of a stick, of
/// the mouse's motion or of a finger's drag, as an input map file names it:
/// `Key(Space)`, `Mouse(Left)`, `Pad(South)`, `PadAxis(LeftStickX,
/// Negative)`, `MouseMotion(axis: X, direction: Positive, scale: 0.002)`,
/// `TouchDrag(zone: RightHalf, axis: X, direction: Positive, scale: 1.0)`.
///
/// Keys are *physical* — `KeyW` is the key where W is on a US layout, which
/// is A on an AZERTY one. That is what Unity, Godot and Unreal bind by
/// default too: WASD stays a cross under the left hand on any layout.
///
/// Gamepad controls are named by position, not by label: `South` is A on an
/// Xbox pad and Cross on a PlayStation one. Any connected pad drives them —
/// one player.
///
/// Two bindings are equal when they name the same control the same way —
/// a mouse motion's scale compared bit for bit, so a binding is a key in a
/// set and a changed sensitivity is a changed binding.
#[derive(Debug, Clone, Copy, serde::Serialize, serde::Deserialize)]
pub enum Binding {
    /// A physical key.
    Key(KeyCode),
    /// A mouse button.
    Mouse(MouseButton),
    /// A gamepad button.
    Pad(PadButton),
    /// One direction of a gamepad stick axis.
    PadAxis(PadAxis, Direction),
    /// A finger that went down in a part of the screen: held, or dragged
    /// one way — a virtual stick. `Touch(BottomLeft, Right)` walks right
    /// while a thumb pressed in the bottom-left corner is slid right;
    /// `Touch(BottomRight, Hold)` is an on-screen jump button.
    Touch(TouchZone, TouchDir),
    /// One direction of the mouse's raw motion — not the cursor's, so it
    /// does not stop at the screen's edge and keeps going while the cursor
    /// is locked: what a look action binds beside the right stick.
    ///
    /// Its value is a rate in a stick's unit: the frame's motion that way,
    /// in the device's counts, per second, times `scale`. With `scale:
    /// 0.002` a sweep of 500 counts a second is a stick pushed fully, so a
    /// turn written once — `yaw += input.action_axis("look_left",
    /// "look_right") * speed * tick.delta` — runs at the same speed from the
    /// mouse and the stick at any frame rate. Unlike a stick it is not
    /// capped at `1` (a flick turns as far as it went) and it has no dead
    /// zone (a slow aim is not swallowed). Y is positive **up**, as a stick's
    /// is: `MouseMotion(axis: Y, direction: Positive, ..)` is the mouse
    /// pushed away, and the other direction is an inverted look.
    MouseMotion {
        /// Across or along.
        axis: MouseAxis,
        /// Which way along it.
        direction: Direction,
        /// The sensitivity: stick travel per count per second. Finite and
        /// above zero; a map file with another is refused.
        scale: f32,
    },
    /// One direction of the drag of a finger that went down in `zone`: the
    /// touch screen's twin of [`MouseMotion`](Self::MouseMotion), what a
    /// look action binds on a phone — `TouchDrag(zone: RightHalf, axis: X,
    /// direction: Positive, scale: 1.0)` turns right while a finger that
    /// went down in the right half slides right.
    ///
    /// Its value is a rate in a stick's unit, as the mouse's is: how far
    /// the finger moved that way this frame, as a share of the screen's
    /// shorter side, per second, times `scale`. With `scale: 1.0` a drag
    /// of the screen's height in a second, on a phone held sideways, is a
    /// stick pushed fully, so one turn line serves the stick, the mouse and
    /// a finger at any frame rate; on a 1200 × 600 screen a 100-pixel drag
    /// in a 1/60 s frame is 100 / 600 × 60 = 10. A share, so a drag reads
    /// alike on any screen's pixels; of the shorter side, so a drag reads
    /// alike across and along. Uncapped and past no dead zone; Y is
    /// positive **up**. Several fingers in the zone: the fastest.
    TouchDrag {
        /// Where the finger went down: it belongs to the smallest zone
        /// bound there.
        zone: TouchZone,
        /// Across or along.
        axis: MouseAxis,
        /// Which way along it.
        direction: Direction,
        /// The sensitivity: stick travel per screen-side per second.
        /// Finite and above zero; a map file with another is refused.
        scale: f32,
    },
}

impl Binding {
    /// Whether this is a motion — the mouse's, or a finger's drag: a rate,
    /// read past no dead zone.
    pub fn is_motion(&self) -> bool {
        matches!(self, Self::MouseMotion { .. } | Self::TouchDrag { .. })
    }

    /// A motion's sensitivity; `None` for any other binding.
    pub(crate) fn motion_scale(&self) -> Option<f32> {
        match *self {
            Self::MouseMotion { scale, .. } | Self::TouchDrag { scale, .. } => Some(scale),
            _ => None,
        }
    }

    /// The part of the screen a touch binding listens to; `None` for any
    /// other.
    pub fn touch_zone(&self) -> Option<TouchZone> {
        match *self {
            Self::Touch(zone, _) | Self::TouchDrag { zone, .. } => Some(zone),
            _ => None,
        }
    }
}

/// A gamepad button, by where it sits on a standard pad.
///
/// Ours rather than `gilrs::Button`, so the file format does not change with
/// the backend — and because `gilrs` calls the bumpers `LeftTrigger` and the
/// triggers `LeftTrigger2`, which no input map should have to say.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
pub enum PadButton {
    /// The bottom face button: A on an Xbox pad, Cross on a PlayStation one.
    South,
    /// The right face button: B on an Xbox pad, Circle on a PlayStation one.
    East,
    /// The left face button: X on an Xbox pad, Square on a PlayStation one.
    West,
    /// The top face button: Y on an Xbox pad, Triangle on a PlayStation one.
    North,
    /// The left shoulder button.
    LeftBumper,
    /// The right shoulder button.
    RightBumper,
    /// Analog on most pads: its value is the action's strength.
    LeftTrigger,
    /// The right trigger; analog on most pads.
    RightTrigger,
    /// The back or select button.
    Select,
    /// The start or menu button.
    Start,
    /// The centre logo button: Guide, Home.
    Mode,
    /// Clicking the stick in.
    LeftStick,
    /// Clicking the right stick in.
    RightStick,
    /// D-pad up.
    DPadUp,
    /// D-pad down.
    DPadDown,
    /// D-pad left.
    DPadLeft,
    /// D-pad right.
    DPadRight,
}

/// A stick axis, `-1` to `+1`. X is positive right, Y positive **up**, as
/// `gilrs` reports them and as the world's y runs.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
pub enum PadAxis {
    /// The left stick, left to right.
    LeftStickX,
    /// The left stick, down to up.
    LeftStickY,
    /// The right stick, left to right.
    RightStickX,
    /// The right stick, down to up.
    RightStickY,
}

/// Which half of an axis a binding reads: a stick pushed left drives
/// `PadAxis(LeftStickX, Negative)` and nothing bound to `Positive`.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
pub enum Direction {
    /// The axis pushed towards +1.
    Positive,
    /// The axis pushed towards -1.
    Negative,
}

impl Direction {
    /// How much of `value` lies in this direction, uncapped: `0` and up. Not
    /// finite is nothing.
    pub fn part(self, value: f32) -> f32 {
        let signed = match self {
            Self::Positive => value,
            Self::Negative => -value,
        };
        if signed.is_finite() {
            signed.max(0.0)
        } else {
            0.0
        }
    }

    /// How much of `value` lies in this direction: `0` to `1`.
    pub fn amount(self, value: f32) -> f32 {
        let signed = match self {
            Self::Positive => value,
            Self::Negative => -value,
        };
        if signed.is_finite() {
            signed.clamp(0.0, 1.0)
        } else {
            0.0
        }
    }
}
