//! Whether a double-click in the browser is one gesture on one tile.
//!
//! A folder opens on a single click, so the second click of a person's
//! double-click on it lands on whatever tile the new listing put under the
//! pointer — and egui counts it as a double-click there: a model was
//! instantiated, a scene opened, a prefab entered, by a double-click on a
//! folder. A double-click acts only when both its presses landed on the
//! listing shown now.

/// The listing's changes, and the one each of the pointer's last two
/// presses landed on.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(super) struct Presses {
    /// How many times the listing has changed.
    moves: u64,
    /// `moves` at the next-to-last press and at the last.
    at: [u64; 2],
}

impl Presses {
    /// The listing changed: another folder.
    pub(super) fn moved(&mut self) {
        self.moves = self.moves.wrapping_add(1);
    }

    /// The pointer went down, before any tile sees it this frame.
    pub(super) fn pressed(&mut self) {
        self.at = [self.at[1], self.moves];
    }

    /// Whether a double-click now is one gesture: both of its presses
    /// landed on the listing shown now.
    pub(super) fn one_gesture(&self) -> bool {
        self.at == [self.moves, self.moves]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_double_click_on_a_folder_does_not_act_on_the_tile_that_replaces_it() {
        let mut presses = Presses::default();
        presses.pressed();
        presses.pressed();
        assert!(presses.one_gesture(), "a double-click on one listing");

        // The first click opens a folder; the second lands in it.
        presses.pressed();
        presses.moved();
        presses.pressed();
        assert!(!presses.one_gesture(), "split across two listings");

        // The next double-click in the folder is one gesture again.
        presses.pressed();
        presses.pressed();
        assert!(presses.one_gesture());
    }
}
