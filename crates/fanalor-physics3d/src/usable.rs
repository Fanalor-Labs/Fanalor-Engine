//! Whether an entity's transform can be simulated, and saying once when it
//! cannot.
//!
//! The body pass reads a body's `Transform3D` as its world pose — a body
//! is a root — and the collider pass composes a collider's from the
//! hierarchy (a collider may hang under its body, or under a level's
//! root). Both refuse the same numbers: no transform, a parented body, a
//! number that is not finite, a rotation of zero length. A refused entity
//! is left out of the step and its transform is never written: a NaN read
//! is a NaN written back otherwise, and from then on every body it
//! touches.
//!
//! A joint the step cannot solve as it is — an end it cannot find, an
//! axis or a number that is not one — is refused the same way, and said
//! through the same [`Warnings`].

use fanalor_ecs::hash::FastMap;
use fanalor_ecs::{Entity, World};
use fanalor_render::glam::Quat;
use fanalor_scene::{hierarchy, Parent, Transform3D};

/// Shortest rotation quaternion still turned into a unit one; below it the
/// direction is noise.
const MIN_ROTATION_LENGTH: f32 = 1e-6;

/// Why an entity is left out of the step.
///
/// Non-exhaustive: a 0.6.x patch may add a variant, so a `match` on it
/// outside this crate keeps a `_` arm. One naming every variant does not
/// compile (stage 173b, docs/decisions/173b-from-0-6-a-patch-keeps-the-api.md):
///
/// ```compile_fail
/// use fanalor_physics3d::usable::Unusable as E;
///
/// fn every(error: &E) -> u8 {
///     match error {
///         E::NoTransform
///         | E::Parented
///         | E::NotFinite
///         | E::NoRotation
///         | E::Velocity
///         | E::MissingBody
///         | E::SameBody
///         | E::NotABody
///         | E::NoAxis
///         | E::Anchors
///         | E::KindNotFinite => 0,
///     }
/// }
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Unusable {
    /// It has no `Transform3D`.
    NoTransform,
    /// A body with a `Parent`: its transform is not its world pose.
    Parented,
    /// Its translation or scale is not finite.
    NotFinite,
    /// Its rotation is not finite or has no length.
    NoRotation,
    /// Its velocity or spin is not finite; the body is simulated from rest.
    Velocity,
    /// A joint naming a body the world does not hold.
    MissingBody,
    /// A joint whose two ends are one body.
    SameBody,
    /// A joint with an end the step does not simulate: no `RigidBody3D`
    /// or collider on it, or one refused.
    NotABody,
    /// A joint whose kind's axis is zero or not finite.
    NoAxis,
    /// A joint whose anchor or reference is not finite.
    Anchors,
    /// A joint whose kind holds a limit, spring or distance that is not a
    /// finite number.
    KindNotFinite,
}

impl std::fmt::Display for Unusable {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::NoTransform => "it has no Transform3D",
            Self::Parented => "it is a body with a parent, and a body is a root of the hierarchy",
            Self::NotFinite => "its translation or scale is not a finite number",
            Self::NoRotation => "its rotation is not a finite, non-zero quaternion",
            Self::Velocity => "its velocity or spin is not a finite number; it starts from rest",
            Self::MissingBody => "it names a body the world does not hold, and joins nothing",
            Self::SameBody => "it names the same body as both its ends, and joins nothing",
            Self::NotABody => {
                "an end is not a body the step simulates (no RigidBody3D or collider, or one \
                 refused), and it joins nothing"
            }
            Self::NoAxis => "its axis is zero or not a finite number, and it joins nothing",
            Self::Anchors => "an anchor or its reference is not a finite number",
            Self::KindNotFinite => "a limit, spring or distance in its kind is not a finite number",
        })
    }
}

/// A body's transform as a world pose, its rotation made unit length.
pub fn world_pose(world: &World, entity: Entity) -> Result<Transform3D, Unusable> {
    let transform = world
        .get::<Transform3D>(entity)
        .ok_or(Unusable::NoTransform)?;
    if world.get::<Parent>(entity).is_some() {
        return Err(Unusable::Parented);
    }
    checked(transform)
}

/// A collider's world pose, its rotation made unit length: its transform
/// when it is a root, else composed from the hierarchy — its body's
/// compound, or a level's root — as the 3D view draws it (a shear a chain
/// can express is lost, as [`Transform3D::from_matrix`] says).
pub fn composed_pose(world: &World, entity: Entity) -> Result<Transform3D, Unusable> {
    let transform = world
        .get::<Transform3D>(entity)
        .ok_or(Unusable::NoTransform)?;
    if world.get::<Parent>(entity).is_none() {
        return checked(transform);
    }
    checked(&Transform3D::from_matrix(hierarchy::world_matrix_3d(
        world, entity,
    )))
}

/// `transform` if every number in it can be simulated, its rotation made
/// unit length.
fn checked(transform: &Transform3D) -> Result<Transform3D, Unusable> {
    if !(transform.translation.is_finite() && transform.scale.is_finite()) {
        return Err(Unusable::NotFinite);
    }
    let length = transform.rotation.length();
    if !(length.is_finite() && length > MIN_ROTATION_LENGTH) {
        return Err(Unusable::NoRotation);
    }
    Ok(Transform3D {
        rotation: Quat::from_vec4(transform.rotation.into()) / length,
        ..*transform
    })
}

/// What has been said about which entity's which component, so each
/// problem is said once — and again only if it changes, or goes away and
/// comes back. An entity that is a body and carries a joint has the two
/// said apart.
#[derive(Debug, Default)]
pub struct Warnings {
    said: FastMap<(Entity, &'static str), Unusable>,
    told: usize,
}

impl Warnings {
    /// Says `why` about `entity`'s `what` (a component's `NAME`), unless
    /// that was the last thing said about it.
    pub fn say(&mut self, entity: Entity, what: &'static str, why: Unusable) {
        if self.said.insert((entity, what), why) != Some(why) {
            self.told += 1;
            log::warn!("{entity:?}'s {what} is not simulated as it is: {why}");
        }
    }

    /// `entity`'s `what` had nothing wrong this step: a later problem is
    /// news. Called for every body every step, so a world with nothing
    /// said does not hash the key.
    pub fn clear(&mut self, entity: Entity, what: &'static str) {
        if self.said.is_empty() {
            return;
        }
        self.said.remove(&(entity, what));
    }

    /// Forgets everything.
    pub fn reset(&mut self) {
        self.said.clear();
    }

    /// Forgets what was said about each entity's `what` that `keep` says
    /// is gone.
    pub fn retain(&mut self, what: &'static str, mut keep: impl FnMut(Entity) -> bool) {
        if self.said.is_empty() {
            return;
        }
        self.said
            .retain(|&(entity, about), _| about != what || keep(entity));
    }

    /// What was last said about `entity`'s `what`, while it still holds.
    pub fn about(&self, entity: Entity, what: &'static str) -> Option<Unusable> {
        self.said.get(&(entity, what)).copied()
    }

    /// How many warnings have been logged since the world began: one per
    /// problem, however many steps it lasts. For a test or a debug panel.
    pub fn told(&self) -> usize {
        self.told
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fanalor_render::glam::{Vec3, Vec4};

    #[test]
    fn a_rotation_that_is_not_unit_is_made_unit_and_a_zero_one_refused() {
        let mut world = World::new();
        let long = world.spawn();
        world.insert(
            long,
            Transform3D {
                rotation: Quat::from_vec4(Vec4::new(0.0, 0.0, 0.0, 3.0)),
                ..Default::default()
            },
        );
        let zero = world.spawn();
        world.insert(
            zero,
            Transform3D {
                rotation: Quat::from_vec4(Vec4::ZERO),
                ..Default::default()
            },
        );
        let bare = world.spawn();
        let lost = world.spawn();
        world.insert(lost, Transform3D::from_translation(Vec3::NAN));

        assert_eq!(
            world_pose(&world, long).map(|t| t.rotation),
            Ok(Quat::IDENTITY)
        );
        assert_eq!(world_pose(&world, zero), Err(Unusable::NoRotation));
        assert_eq!(world_pose(&world, lost), Err(Unusable::NotFinite));
        assert_eq!(world_pose(&world, bare), Err(Unusable::NoTransform));
    }
}
