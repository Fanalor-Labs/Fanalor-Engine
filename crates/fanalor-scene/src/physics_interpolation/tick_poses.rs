//! An entity's poses at both ends of its last tick, and the one drawn.

/// An interpolated entity's local transform (`T`, a `Transform2D` or a
/// `Transform3D`) at the start of its last fixed tick and after its step,
/// and the pose a frame draws between them.
///
/// Runtime state, kept by the loop on each interpolated entity: never
/// registered, never in a file, a copy or a snapshot — a duplicate starts
/// unblended, as a spawn does — and gone with its entity.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TickPoses<T> {
    previous: T,
    current: T,
    drawn: T,
}

impl<T: Copy + PartialEq> TickPoses<T> {
    /// Still at `pose`: both ends and the drawn pose the same.
    pub(crate) fn at(pose: T) -> Self {
        Self {
            previous: pose,
            current: pose,
            drawn: pose,
        }
    }

    /// The pose at the start of the last tick, before its fixed tick ran.
    pub fn previous(&self) -> T {
        self.previous
    }

    /// The pose the last step left.
    pub fn current(&self) -> T {
        self.current
    }

    /// The pose the frame draws, between the two.
    pub fn drawn(&self) -> T {
        self.drawn
    }

    /// The drawn pose, if the entity's transform is still `pose` — the one
    /// the last step left. Anything that wrote it since is drawn where it
    /// wrote: `None`. Compared exactly, as the step's own write is what is
    /// remembered.
    pub fn drawn_over(&self, pose: &T) -> Option<T> {
        (*pose == self.current).then_some(self.drawn)
    }

    pub(crate) fn set_previous(&mut self, pose: T) {
        self.previous = pose;
    }

    pub(crate) fn set_current(&mut self, pose: T) {
        self.current = pose;
    }

    pub(crate) fn set_drawn(&mut self, pose: T) {
        self.drawn = pose;
    }
}
