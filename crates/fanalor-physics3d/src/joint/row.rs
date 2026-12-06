//! One scalar constraint row: a direction a joint holds, pushes or limits
//! along, and the turn it gives each body — what a hinge's angle, a
//! slider's travel, a rope's length, a limit, a motor and a spring are all
//! made of.

use fanalor_render::glam::Vec3;

use super::Side;

/// A row: the speed it measures is `a`'s against `b`'s.
#[derive(Debug, Clone, Copy)]
pub(super) struct Row {
    /// Along which the bodies' centres are pushed; zero for a turn alone.
    pub(super) linear: Vec3,
    /// The spin a unit of the row's impulse is about on `a`, and on `b`.
    pub(super) turn_a: Vec3,
    pub(super) turn_b: Vec3,
}

impl Row {
    /// A turn about `axis`: `a` turned one way and `b` the other.
    pub(super) fn angular(axis: Vec3) -> Self {
        Self {
            linear: Vec3::ZERO,
            turn_a: axis,
            turn_b: axis,
        }
    }

    /// A push along `direction` at the arms `ra` on `a` and `rb` on `b`.
    pub(super) fn linear(direction: Vec3, ra: Vec3, rb: Vec3) -> Self {
        Self {
            linear: direction,
            turn_a: ra.cross(direction),
            turn_b: rb.cross(direction),
        }
    }

    /// The row the other way round: what a lower limit's row is to an
    /// upper one's.
    pub(super) fn reversed(self) -> Self {
        Self {
            linear: -self.linear,
            turn_a: -self.turn_a,
            turn_b: -self.turn_b,
        }
    }

    /// `a`'s speed along the row against `b`'s.
    pub(super) fn speed(&self, a: &Side, b: &Side) -> f32 {
        self.linear.dot(a.v - b.v) + self.turn_a.dot(a.w) - self.turn_b.dot(b.w)
    }

    /// How much one unit of `other`'s impulse changes this row's speed.
    pub(super) fn coupling(&self, other: &Self, a: &Side, b: &Side) -> f32 {
        self.linear.dot((a.m + b.m) * other.linear)
            + self.turn_a.dot(a.i * other.turn_a)
            + self.turn_b.dot(b.i * other.turn_b)
    }

    /// One over the row's effective mass: zero when nothing can move along
    /// it, so a row between two immovable sides pushes nothing.
    pub(super) fn mass(&self, a: &Side, b: &Side) -> f32 {
        let k = self.coupling(self, a, b);
        if k > 0.0 && k.is_finite() {
            1.0 / k
        } else {
            0.0
        }
    }

    /// Gives `a` the impulse `impulse` along the row and `b` its opposite.
    pub(super) fn push(&self, a: &mut Side, b: &mut Side, impulse: f32) {
        a.v += a.m * self.linear * impulse;
        a.w += a.i * self.turn_a * impulse;
        b.v -= b.m * self.linear * impulse;
        b.w -= b.i * self.turn_b * impulse;
    }
}

/// A row as a limit, a motor or a spring solves it: with, when the joint
/// also holds its anchors together, the push at the anchors that keeps them
/// together while the row acts.
///
/// Solved one after the other, a limit and the anchors' constraint fight:
/// a door stopped by its limit still has its centre moving, the anchors'
/// constraint turns that back into a turn into the limit, and what the
/// next sub-step pushes back out comes back as a bounce (a door hitting its
/// stop at 3 rad/s left it at 0.4 rad/s). Solving the row with the anchors
/// held — the Schur complement of the two, Box2D v2.4's 3×3 revolute block
/// generalised — stops it dead, at the cost of one 3×3 solve per row.
#[derive(Debug, Clone, Copy)]
pub(super) struct Along {
    row: Row,
    /// The impulse at the anchors per unit of the row's, `b`'s side: zero
    /// when the joint does not hold its anchors.
    carry: Vec3,
    ra: Vec3,
    rb: Vec3,
    /// One over the effective mass, anchors held.
    mass: f32,
}

impl Along {
    /// `row` alone.
    pub(super) fn plain(row: Row, a: &Side, b: &Side) -> Self {
        Self {
            row,
            carry: Vec3::ZERO,
            ra: Vec3::ZERO,
            rb: Vec3::ZERO,
            mass: row.mass(a, b),
        }
    }

    /// `row` with the anchors at `ra` and `rb` held together while it
    /// acts: `k` is the anchors' 3×3 effective mass.
    pub(super) fn anchored(
        row: Row,
        a: &Side,
        b: &Side,
        (ra, rb): (Vec3, Vec3),
        k: fanalor_render::glam::Mat3,
    ) -> Self {
        // How a unit of the row's impulse moves `b`'s anchor against `a`'s.
        let moved = -b.m * row.linear
            - (b.i * row.turn_b).cross(rb)
            - a.m * row.linear
            - (a.i * row.turn_a).cross(ra);
        let carry = super::block::solve3(k, -moved).unwrap_or(Vec3::ZERO);
        // The anchors' push changes the row's speed by `moved · carry`.
        let effective = row.coupling(&row, a, b) + moved.dot(carry);
        Self {
            row,
            carry,
            ra,
            rb,
            mass: if effective > 0.0 && effective.is_finite() {
                1.0 / effective
            } else {
                0.0
            },
        }
    }

    /// The same, the other way round: a lower limit's to an upper one's.
    pub(super) fn reversed(self) -> Self {
        Self {
            row: self.row.reversed(),
            carry: -self.carry,
            ..self
        }
    }

    /// `a`'s speed along the row against `b`'s.
    pub(super) fn speed(&self, a: &Side, b: &Side) -> f32 {
        self.row.speed(a, b)
    }

    /// One over the effective mass.
    pub(super) fn mass(&self) -> f32 {
        self.mass
    }

    /// The row's impulse, and the anchors' that goes with it, which it
    /// answers: part of what the joint holds its anchors with, so the
    /// caller adds it to the joint's `linear`. Zero for a plain row.
    pub(super) fn push(&self, a: &mut Side, b: &mut Side, impulse: f32) -> Vec3 {
        self.row.push(a, b, impulse);
        let anchors = self.carry * impulse;
        if anchors != Vec3::ZERO {
            super::point::push(a, b, self.ra, self.rb, anchors);
        }
        anchors
    }

    /// The row's impulse alone: a warm start's, whose anchors' part is
    /// already in the joint's `linear`, warm started with the anchors.
    pub(super) fn push_alone(&self, a: &mut Side, b: &mut Side, impulse: f32) {
        self.row.push(a, b, impulse);
    }
}
