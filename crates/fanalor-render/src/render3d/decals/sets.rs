//! The sets of decals a frame's instances take: each distinct one once.

use std::collections::HashMap;

/// How many sets of decals a frame holds beside the empty one.
pub const MAX_DECAL_SETS: usize = 1023;

/// Which decals fall on what, each combination once: an instance carries a
/// set's number in a word it has anyway rather than 64 bits of its own, so
/// a mesh is no heavier for the decals there might be.
#[derive(Debug, Clone, Default)]
pub struct DecalSets3D {
    masks: Vec<u64>,
    numbers: HashMap<u64, u16>,
}

impl DecalSets3D {
    /// Forgets every set, keeping the storage.
    pub fn clear(&mut self) {
        self.masks.clear();
        self.numbers.clear();
    }

    /// The number of the set of the decals whose bits `mask` has, for
    /// [`Instance3D::set_decals`](crate::render3d::Instance3D::set_decals):
    /// 0 for none, `None` when there is room for no more sets.
    pub fn number_of(&mut self, mask: u64) -> Option<u16> {
        if mask == 0 {
            return Some(0);
        }
        if let Some(&number) = self.numbers.get(&mask) {
            return Some(number);
        }
        if self.masks.len() >= MAX_DECAL_SETS {
            return None;
        }
        self.masks.push(mask);
        let number = self.masks.len() as u16;
        self.numbers.insert(mask, number);
        Some(number)
    }

    /// The decals of each set, the number 1 first: what
    /// [`Decals3D::sets`](super::Decals3D::sets) takes.
    pub fn masks(&self) -> &[u64] {
        &self.masks
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_combination_has_one_number_and_none_is_zero() {
        let mut sets = DecalSets3D::default();
        assert_eq!(sets.number_of(0), Some(0));
        assert_eq!(sets.number_of(0b101), Some(1));
        assert_eq!(sets.number_of(1 << 63), Some(2));
        assert_eq!(sets.number_of(0b101), Some(1));
        assert_eq!(sets.masks(), [0b101, 1 << 63]);
        for mask in 1000..1000 + MAX_DECAL_SETS as u64 - 2 {
            assert!(sets.number_of(mask).is_some());
        }
        assert_eq!(sets.number_of(7), None, "no room");
        assert_eq!(sets.number_of(0b101), Some(1), "what is there still is");
        sets.clear();
        assert_eq!(sets.number_of(7), Some(1));
    }
}
