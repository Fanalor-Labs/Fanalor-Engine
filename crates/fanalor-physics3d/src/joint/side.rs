//! One body as a joint reads it, copied out of the solver's array and back.

use fanalor_render::glam::{Mat3, Quat, Vec3};

use crate::body::SolverBodies;

/// One body as a joint reads it: its velocities, what pushes it, and how
/// far it has moved and turned since the step began. The world — a joint's
/// missing `b` — is a side nothing moves, and so is a body asleep: a joint
/// between a sleeper and something awake leans on the sleeper as on the
/// ground, never writing a velocity the sleeper would not integrate.
#[derive(Debug, Clone, Copy)]
pub(super) struct Side {
    pub(super) v: Vec3,
    pub(super) w: Vec3,
    /// Per world axis, zero along a locked one.
    pub(super) m: Vec3,
    pub(super) i: Mat3,
    pub(super) dp: Vec3,
    pub(super) dq: Quat,
}

impl Default for Side {
    fn default() -> Self {
        Self {
            v: Vec3::ZERO,
            w: Vec3::ZERO,
            m: Vec3::ZERO,
            i: Mat3::ZERO,
            dp: Vec3::ZERO,
            dq: Quat::IDENTITY,
        }
    }
}

impl Side {
    /// The body in slot `index`, or the world for `None`.
    pub(super) fn load(bodies: &SolverBodies, index: Option<usize>) -> Self {
        let Some(index) = index else {
            return Self::default();
        };
        let body = bodies.get(index);
        let (m, i) = if body.asleep {
            (Vec3::ZERO, Mat3::ZERO)
        } else {
            (body.inverse_mass, body.inverse_inertia)
        };
        Self {
            v: body.velocity,
            w: body.angular_velocity,
            m,
            i,
            dp: body.delta_position,
            dq: body.delta_rotation,
        }
    }

    /// Writes the velocities back, unless nothing could have changed them.
    pub(super) fn store(self, bodies: &mut SolverBodies, index: Option<usize>) {
        let Some(index) = index else {
            return;
        };
        if self.m == Vec3::ZERO && self.i == Mat3::ZERO {
            return;
        }
        let body = bodies.get_mut(index);
        body.velocity = self.v;
        body.angular_velocity = self.w;
    }

    /// The velocity of the point `arm` from its centre of mass.
    pub(super) fn velocity_at(&self, arm: Vec3) -> Vec3 {
        self.v + self.w.cross(arm)
    }

    /// Takes the impulse `p` at `arm`.
    pub(super) fn take(&mut self, arm: Vec3, p: Vec3) {
        self.v += self.m * p;
        self.w += self.i * arm.cross(p);
    }

    /// Takes the angular impulse `l`.
    pub(super) fn turn(&mut self, l: Vec3) {
        self.w += self.i * l;
    }
}
