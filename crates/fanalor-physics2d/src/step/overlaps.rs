//! What a collide found.

use fanalor_ecs::Entity;
use fanalor_render::glam::Vec2;

use crate::narrow::Contact2D;

/// What a collide found: the contacts to solve, the sensor pairs to report
/// and nothing else, and the solid pairs a hair apart that touch without a
/// contact.
///
/// Split here rather than filtered later so a sensor never reaches the solver,
/// never enters the impulse cache and never appears in
/// [`PhysicsWorld2D::contacts`] — which stays "what the solver resolved", so a
/// character cannot stand on a trigger and a ground check needs no idea that
/// sensors exist.
///
/// [`PhysicsWorld2D::contacts`]: crate::PhysicsWorld2D::contacts
///
/// Non-exhaustive: a 0.6.x patch may add a field, so outside this crate it is
/// made from `Default` and filled by the step; a struct literal does not compile
/// (stage 173b, docs/decisions/173b-from-0-6-a-patch-keeps-the-api.md):
///
/// ```compile_fail
/// use fanalor_physics2d::Overlaps as S;
///
/// fn rebuilt(s: S) -> S {
///     S {
///         contacts: s.contacts,
///         sensors: s.sensors,
///         near: s.near,
///     }
/// }
/// ```
#[derive(Debug, Default, Clone)]
#[non_exhaustive]
pub struct Overlaps {
    /// Solid overlaps, in the order the broad phase found them.
    pub contacts: Vec<Contact2D>,
    /// Overlaps where at least one side is a [`Sensor`].
    ///
    /// [`Sensor`]: fanalor_scene::Sensor
    pub sensors: Vec<(Entity, Entity)>,
    /// Solid pairs apart by no more than
    /// [`SolverParams::touching_distance`]: touching, as Box2D v3 has a pair
    /// with a speculative point touching, but nothing to solve — a body
    /// resting a hair above the floor, or one a speculative contact stopped
    /// at a face last step. Never sensors, which touch only while they
    /// overlap. Each with the unit normal its contact would have, pushing
    /// the first entity away from the second.
    ///
    /// [`SolverParams::touching_distance`]: crate::SolverParams::touching_distance
    pub near: Vec<(Entity, Entity, Vec2)>,
}

impl Overlaps {
    /// Every touching pair — overlapping, or solid and [`near`](Self::near)
    /// — and whether it is a sensor pair, which is what [`Touching2D::update`]
    /// diffs into events.
    ///
    /// [`Touching2D::update`]: crate::events::Touching2D::update
    pub fn pairs(&self) -> impl Iterator<Item = (Entity, Entity, bool)> + '_ {
        self.contacts
            .iter()
            .map(|contact| (contact.a, contact.b, false))
            .chain(self.near.iter().map(|&(a, b, _)| (a, b, false)))
            .chain(self.sensors.iter().map(|&(a, b)| (a, b, true)))
    }
}
