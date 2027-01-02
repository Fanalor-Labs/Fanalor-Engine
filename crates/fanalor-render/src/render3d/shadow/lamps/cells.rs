//! The layer's sixteen cells and what each holds.

use super::tile::LAMP_TILES;

/// What each cell of the lamps' layer holds, by what was drawn into it: a
/// tile wanted whose content a cell already has is read there, whoever
/// drew it — the last frame, another camera's shot, another world's — and
/// one no cell has is drawn into the cell unused for the longest.
///
/// A cell is named by its content alone, so nothing can hold a stale
/// shadow: what would be drawn differently has another key. More tiles in
/// turn than there are cells — two cameras with ten still ones each — only
/// costs drawing them again.
#[derive(Debug, Default)]
pub(super) struct LampCells {
    cells: [Cell; LAMP_TILES],
    /// Counts the shots placed.
    shot: u64,
}

#[derive(Debug, Clone, Copy, Default)]
struct Cell {
    /// What it holds; `None` for nothing that may be read again.
    key: Option<u64>,
    /// The last shot that read it.
    used: u64,
}

/// Where a wanted tile is, and whether it must be drawn there first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Placed {
    pub cell: usize,
    pub draw: bool,
}

impl LampCells {
    /// Forgets every cell: the layer is new.
    pub fn clear(&mut self) {
        self.cells = Default::default();
    }

    /// A cell for each of a shot's tiles, by the key of what it would hold
    /// — `None` for one drawn whatever a cell has. The first
    /// [`LAMP_TILES`] of `keys`; no two of a shot share a cell unless they
    /// hold the same.
    pub fn place(&mut self, keys: &[Option<u64>]) -> Vec<Placed> {
        self.shot += 1;
        let keys = &keys[..keys.len().min(LAMP_TILES)];
        // Every one found first, so none of them is drawn over below.
        for key in keys {
            if let Some(cell) = self.holding(*key) {
                self.cells[cell].used = self.shot;
            }
        }
        keys.iter()
            .map(|&key| {
                if let Some(cell) = self.holding(key) {
                    return Placed { cell, draw: false };
                }
                let cell = self.oldest();
                self.cells[cell] = Cell {
                    key,
                    used: self.shot,
                };
                Placed { cell, draw: true }
            })
            .collect()
    }

    /// The cell holding `key`; none for what is drawn every time.
    fn holding(&self, key: Option<u64>) -> Option<usize> {
        key.and_then(|key| self.cells.iter().position(|cell| cell.key == Some(key)))
    }

    /// The cell read longest ago. Never one of this shot's: a shot has no
    /// more tiles than there are cells, and each takes one at most.
    fn oldest(&self) -> usize {
        let used = |(_, cell): &(usize, &Cell)| cell.used;
        self.cells
            .iter()
            .enumerate()
            .min_by_key(used)
            .map_or(0, |(at, _)| at)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn drawn(placed: &[Placed]) -> usize {
        placed.iter().filter(|p| p.draw).count()
    }

    #[test]
    fn what_a_cell_holds_is_found_and_only_what_changed_is_drawn() {
        let mut cells = LampCells::default();
        let keys: Vec<Option<u64>> = (1..=10).map(Some).collect();
        let first = cells.place(&keys);
        assert_eq!(drawn(&first), 10);
        let second = cells.place(&keys);
        assert_eq!(drawn(&second), 0);
        let same = |a: &[Placed], b: &[Placed]| a.iter().zip(b).all(|(a, b)| a.cell == b.cell);
        assert!(same(&first, &second), "read where they were drawn");
        // One changed: it alone, in a cell none of the others is in.
        let mut moved = keys.clone();
        moved[3] = Some(99);
        let third = cells.place(&moved);
        assert_eq!(drawn(&third), 1);
        assert!(third[3].draw && !second.iter().any(|p| p.cell == third[3].cell));
        // Cleared, every one is drawn again.
        cells.clear();
        assert_eq!(drawn(&cells.place(&keys)), 10);
    }

    #[test]
    fn sixteen_fit_and_no_two_share_a_cell_unless_they_hold_the_same() {
        let mut cells = LampCells::default();
        for shot in 0..50u64 {
            // Eight still ones, seven that change each shot and two drawn
            // every time, one past what fits.
            let mut keys: Vec<Option<u64>> = (1..=8).map(Some).collect();
            keys.extend((0..6).map(|i| Some(1000 + shot * 10 + i)));
            keys.extend([None, None, None]);
            let placed = cells.place(&keys);
            assert_eq!(placed.len(), LAMP_TILES);
            let mut at: Vec<usize> = placed.iter().map(|p| p.cell).collect();
            at.sort_unstable();
            at.dedup();
            assert_eq!(at.len(), LAMP_TILES, "shot {shot}: {placed:?}");
            let expected = if shot == 0 { 16 } else { 8 };
            assert_eq!(drawn(&placed), expected, "shot {shot}");
        }
        let twins = LampCells::default().place(&[Some(7), Some(7)]);
        assert_eq!(twins[0].cell, twins[1].cell);
        assert!(twins[0].draw && !twins[1].draw, "{twins:?}");
    }

    #[test]
    fn two_cameras_in_turn_keep_their_tiles_while_both_fit() {
        let mut cells = LampCells::default();
        let (left, right): (Vec<_>, Vec<_>) =
            ((1..=7).map(Some).collect(), (4..=12).map(Some).collect());
        assert_eq!(drawn(&cells.place(&left)), 7);
        assert_eq!(
            drawn(&cells.place(&right)),
            5,
            "the four they share are found"
        );
        for _ in 0..3 {
            assert_eq!(drawn(&cells.place(&left)), 0);
            assert_eq!(drawn(&cells.place(&right)), 0);
        }
    }
}
