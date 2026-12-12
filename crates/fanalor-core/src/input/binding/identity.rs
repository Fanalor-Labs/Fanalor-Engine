//! What two bindings are compared and hashed by: a mouse motion's scale
//! is an `f32`, which has neither, so it is compared by its bits — and the
//! control alone, scale aside, which rebinding compares by.

use winit::event::MouseButton;
use winit::keyboard::KeyCode;

use super::{Binding, Direction, MouseAxis, PadAxis, PadButton, TouchDir, TouchZone};

/// What two bindings are compared and hashed by: the binding with its
/// scale as bits, which `f32` cannot be compared by itself.
#[derive(PartialEq, Eq, Hash)]
enum Identity {
    Key(KeyCode),
    Mouse(MouseButton),
    Pad(PadButton),
    PadAxis(PadAxis, Direction),
    Touch(TouchZone, TouchDir),
    MouseMotion(MouseAxis, Direction, u32),
    TouchDrag(TouchZone, MouseAxis, Direction, u32),
}

impl Binding {
    /// The binding with its scale as bits.
    fn identity(self) -> Identity {
        match self {
            Self::Key(code) => Identity::Key(code),
            Self::Mouse(button) => Identity::Mouse(button),
            Self::Pad(button) => Identity::Pad(button),
            Self::PadAxis(axis, direction) => Identity::PadAxis(axis, direction),
            Self::Touch(zone, dir) => Identity::Touch(zone, dir),
            Self::MouseMotion {
                axis,
                direction,
                scale,
            } => Identity::MouseMotion(axis, direction, scale.to_bits()),
            Self::TouchDrag {
                zone,
                axis,
                direction,
                scale,
            } => Identity::TouchDrag(zone, axis, direction, scale.to_bits()),
        }
    }
}

impl Binding {
    /// Whether `other` is the same control — a key, a stick's direction, a
    /// mouse axis's direction — whatever its scale: what rebinding takes off
    /// another action and calls a clash. Equality also compares the scale,
    /// so a changed sensitivity is a changed binding to save.
    pub(crate) fn same_control(&self, other: &Binding) -> bool {
        self.control() == other.control()
    }

    /// The identity with a mouse axis's scale left out.
    fn control(self) -> Identity {
        match self.identity() {
            Identity::MouseMotion(axis, direction, _) => Identity::MouseMotion(axis, direction, 0),
            Identity::TouchDrag(zone, axis, direction, _) => {
                Identity::TouchDrag(zone, axis, direction, 0)
            }
            other => other,
        }
    }
}

impl PartialEq for Binding {
    fn eq(&self, other: &Self) -> bool {
        self.identity() == other.identity()
    }
}

impl Eq for Binding {}

impl std::hash::Hash for Binding {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.identity().hash(state);
    }
}
