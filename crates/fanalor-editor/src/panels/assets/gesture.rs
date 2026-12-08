//! Whether a double-click in the browser is one gesture on one tile.
//!
//! A folder opens on a single click, so the second click of a person's
//! double-click on it lands on whatever tile the new listing put under the
//! pointer — and egui counts it as a double-click there: a model was
//! instantiated, a scene opened, a prefab entered, by a double-click on a
//! folder. A double-click acts only when both its presses landed on the
//! listing shown now — and a click that is the second of a double-click
//! split so does not open the folder it landed on either.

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

    /// Whether a click now acts — opens a folder. egui reports the second
    /// press of a double-click as a click too: one on the listing the first
    /// press opened lands on whatever folder took its place, and opening
    /// that would take a double-click on a folder two folders deep.
    pub(super) fn click_holds(&self, double_clicked: bool) -> bool {
        !double_clicked || self.one_gesture()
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

    #[test]
    fn the_second_click_of_a_double_click_on_a_folder_opens_nothing() {
        let mut presses = Presses::default();
        presses.pressed();
        assert!(presses.click_holds(false), "a single click opens");
        // It opened a folder; the second press lands in it.
        presses.moved();
        presses.pressed();
        assert!(!presses.click_holds(true), "not the folder under it");
        // A plain click in the new listing opens again.
        presses.pressed();
        assert!(presses.click_holds(false));
    }
}
