//! Fixed-step pose interpolation, both dimensions: bodies, characters and
//! [`InterpolatedPose`]-marked entities drawn at the pose blended between
//! their last two fixed ticks, by how far the frame is into the next one.
//!
//! The fixed tick moves a body 60 times a second; a display at 144 Hz
//! draws it at its last tick's pose, the same pose two or three frames
//! running and then a jump — a judder a following camera makes plain.
//! Godot 4.3's physics interpolation and Unity's `Rigidbody.interpolation`
//! answer it by drawing between the last two ticks, a tick behind and
//! smooth. So does this, in four calls the loop (`fanalor-core`) makes:
//!
//! - [`begin_tick`] before each fixed tick, and [`end_tick`] after its
//!   step, remember each interpolated entity's local transform at both
//!   ends of the tick ([`TickPoses`]) — Bevy's
//!   `bevy_transform_interpolation` takes the same two ends;
//! - [`blend`] once a frame, after its steps, works out each one's drawn
//!   pose by the frame's leftover fraction (lerp, slerp, a 2D angle the
//!   short way: [`Interpolate`](crate::Interpolate));
//! - [`clear`] forgets them all, while the world is not simulating.
//!
//! **A draw-time override, never a write.** The transform keeps the tick's
//! pose, so game code, physics, picking and the network read the true one.
//! What draws reads the override through
//! [`WorldTransforms2D::drawn`](crate::WorldTransforms2D::drawn),
//! [`WorldTransforms3D::drawn`](crate::WorldTransforms3D::drawn) and the
//! `drawn_matrix_*` lookups; a child composes from its drawn parent, so it
//! follows the blend. The override holds only while the transform is
//! still the one the last step left: anything that writes it since — the
//! per-frame tick, an editor drag, the network — is drawn where it wrote,
//! never pulled back.
//!
//! A teleport made in the fixed tick would slide from the old pose to the
//! new one over a tick: [`reset_interpolation`] (Godot's
//! `reset_physics_interpolation`) makes it start where it lands. A spawn
//! starts unblended: an entity is drawn where it is until it has a tick
//! behind it.

mod record;
mod reset;
mod tick_poses;
mod ticked;

pub use crate::interpolated_pose::InterpolatedPose;
pub use record::{begin_tick, blend, clear, end_tick};
pub use reset::reset_interpolation;
pub use tick_poses::TickPoses;
pub(crate) use ticked::Ticked;

#[cfg(test)]
mod tests;
