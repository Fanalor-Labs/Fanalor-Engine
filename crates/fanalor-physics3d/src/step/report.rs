//! What a step reports: the contacts it began with, and the sides
//! touching.

use fanalor_ecs::Entity;

use crate::colliders::Placed;
use crate::narrow::Contact3D;

/// `contacts` less the ones at `far` (indices, ascending): what a step
/// reports.
pub(super) fn reported<'c>(
    contacts: &'c [Contact3D],
    far: &'c [usize],
) -> impl Iterator<Item = &'c Contact3D> + 'c {
    let mut skip = far.iter().copied().peekable();
    contacts
        .iter()
        .enumerate()
        .filter_map(move |(index, contact)| skip.next_if_eq(&index).is_none().then_some(contact))
}

/// The pairs of sides touching: a solid contact's two bodies, and a
/// sensor overlap's — the sensor itself, the other's body unless it is a
/// sensor too.
pub(super) fn sides<'c>(
    contacts: impl Iterator<Item = &'c Contact3D>,
    sensors: &[(usize, usize)],
    placed: &[Placed],
) -> Vec<(Entity, Entity, bool)> {
    let side = |collider: &Placed| {
        if collider.sensor {
            collider.entity
        } else {
            collider.owner
        }
    };
    contacts
        .map(|contact| (contact.body_a, contact.body_b, false))
        .chain(
            sensors
                .iter()
                .map(|&(a, b)| (side(&placed[a]), side(&placed[b]), true)),
        )
        .collect()
}
