//! The courtyard's collision layers: the level on every layer, as an
//! entity with no `CollisionLayers` is; what moves — the players' capsules,
//! the crates, the door — on [`MOVERS`]; and the players' ragdolls on
//! [`RAGDOLLS`], looking at the level and at ragdolls alone (stage 177b).
//!
//! A ragdoll is cosmetic: never on the server, so nothing the match
//! decides may meet one. Its parts lie on the level and nothing else — a
//! crate a fallen player lies against would be pushed on one screen and
//! not on the server's — and a tag's ray passes through them, so a tag
//! meets on a shooter's screen what the server's ray meets.
//!
//! And the two light layers its meshes are on, which say what takes a decal:
//! [`SCENERY`] and [`FIGURES`].

use fanalor_scene::CollisionLayers;

/// The layer every level collider is on, among all the others: what a
/// ragdoll looks at.
pub const LEVEL: u32 = 0;

/// The layer of what moves: the players' capsules, the crates, the door.
pub const MOVERS: u32 = 1;

/// The layer of the players' ragdolls' parts.
pub const RAGDOLLS: u32 = 2;

/// The light layer of everything a footprint and the tag's ring lie on:
/// the first, where a mesh is unless told otherwise. A light lights every
/// layer unless told otherwise, so this changes no light.
pub const SCENERY: u32 = 1;

/// The light layer of the players' own meshes, which a decal on
/// [`SCENERY`] leaves out.
pub const FIGURES: u32 = 1 << 1;

/// What moves is on [`MOVERS`] and looks at everything.
pub fn movers() -> CollisionLayers {
    CollisionLayers::on(MOVERS)
}

/// A ragdoll is on [`RAGDOLLS`] and looks at the level and at ragdolls —
/// its own other limbs among them — and at nothing that moves.
pub fn ragdolls() -> CollisionLayers {
    CollisionLayers::new(
        CollisionLayers::bit(RAGDOLLS),
        CollisionLayers::bit(LEVEL) | CollisionLayers::bit(RAGDOLLS),
    )
}

/// What a ray that must not meet a fallen player looks at — a tag's, and
/// a foot's for the ground: everything but the ragdolls.
pub fn tag_mask() -> u32 {
    !CollisionLayers::bit(RAGDOLLS)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ragdoll_meets_the_level_and_nothing_that_moves() {
        let level = CollisionLayers::default();
        assert!(CollisionLayers::interact(Some(&ragdolls()), Some(&level)));
        assert!(CollisionLayers::interact(
            Some(&ragdolls()),
            Some(&ragdolls())
        ));
        assert!(!CollisionLayers::interact(
            Some(&ragdolls()),
            Some(&movers())
        ));
        assert!(CollisionLayers::interact(Some(&movers()), Some(&level)));
        assert!(CollisionLayers::interact(Some(&movers()), Some(&movers())));
        assert_eq!(tag_mask() & ragdolls().layers, 0);
        assert_ne!(tag_mask() & movers().layers, 0);
        assert_ne!(tag_mask() & level.layers, 0);
    }
}
