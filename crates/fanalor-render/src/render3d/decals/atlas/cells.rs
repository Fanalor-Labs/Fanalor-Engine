//! Where each picture is in the atlas: pure numbers, so the packing is
//! tested without a device.

/// The atlas' sides: the first until what is wanted does not fit it, then
/// the second — what WebGL2 guarantees a texture.
const SIDES: [u32; 2] = [1024, ROOM];
const ROOM: u32 = 2048;

/// A cell's side at least and at most.
const SMALLEST: u32 = 32;
const LARGEST: u32 = 1024;

/// How many shots a picture is kept through unused: ten seconds of one
/// camera, as a sprite's surface is.
pub(in super::super) const KEPT_FOR: u64 = 600;

/// The same when room is wanted: no fewer than the shots of a frame or two,
/// so two cameras a frame do not push out each other's pictures.
const KEPT_WHEN_FULL: u64 = 8;

/// A square of the atlas, in texels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in super::super) struct Cell {
    pub x: u32,
    pub y: u32,
    pub side: u32,
}

/// One picture kept.
#[derive(Debug)]
struct Kept<K> {
    key: K,
    /// The side it would have with room enough.
    wanted: u32,
    cell: Cell,
    used: u64,
    /// Whether the cell has to be drawn.
    stale: bool,
}

/// The pictures in the atlas, by what tells them apart.
#[derive(Debug)]
pub(in super::super) struct Cells<K> {
    /// In the order they came.
    kept: Vec<Kept<K>>,
    side: u32,
    shot: u64,
}

impl<K> Default for Cells<K> {
    fn default() -> Self {
        Self {
            kept: Vec::new(),
            side: 0,
            shot: 0,
        }
    }
}

impl<K: PartialEq + Clone> Cells<K> {
    /// Starts a shot showing `pictures`, each with its size: finds every
    /// one a cell, letting go of those long unused. With more wanted than
    /// there is room for, those not shown of late go first; then the
    /// largest are halved until the rest fit, and grow back when they can.
    /// The cells of a shot always fit: the atlas holds 64 of 256 texels.
    pub fn show(&mut self, pictures: impl IntoIterator<Item = (K, (u32, u32))>) {
        self.shot += 1;
        let shot = self.shot;
        let mut changed = false;
        for (key, size) in pictures {
            if let Some(kept) = self.kept.iter_mut().find(|kept| kept.key == key) {
                kept.used = shot;
                continue;
            }
            changed = true;
            let wanted = size.0.max(size.1).clamp(SMALLEST, LARGEST);
            self.kept.push(Kept {
                key,
                wanted: wanted.next_power_of_two(),
                cell: Cell {
                    x: 0,
                    y: 0,
                    side: 0,
                },
                used: shot,
                stale: true,
            });
        }
        let crowded = self.kept.iter().any(|kept| kept.cell.side < kept.wanted);
        let before = self.kept.len();
        self.kept.retain(|kept| shot - kept.used < KEPT_FOR);
        changed |= crowded && self.kept.len() < before;
        // Asked every shot while some are smaller than they would be, so
        // one that is shown no more makes them room at once.
        if crowded {
            while area(self.kept.iter().map(|kept| kept.wanted)) > area([ROOM]) {
                let oldest = (0..self.kept.len()).min_by_key(|&at| self.kept[at].used);
                match oldest.filter(|&at| shot - self.kept[at].used >= KEPT_WHEN_FULL) {
                    Some(at) => drop(self.kept.remove(at)),
                    None => break,
                }
                changed = true;
            }
        }
        if changed {
            self.lay_out();
        }
    }

    /// Gives every picture its cell: the largest first, each after the
    /// last along a Z-shaped curve, which leaves no gap between squares of
    /// powers of two that only get smaller. One whose cell moves is stale.
    fn lay_out(&mut self) {
        let mut sides: Vec<u32> = self.kept.iter().map(|kept| kept.wanted).collect();
        while area(sides.iter().copied()) > area([ROOM]) {
            // The last of the largest: who was there first keeps its size.
            let largest = (0..sides.len()).max_by_key(|&at| (sides[at], at));
            let Some(at) = largest.filter(|&at| sides[at] > SMALLEST) else {
                break;
            };
            sides[at] /= 2;
        }
        let needed = area(sides.iter().copied());
        let side = SIDES.into_iter().find(|&side| needed <= area([side]));
        // Never smaller again: what is in it would be drawn anew for room
        // nobody asked back.
        let side = side.unwrap_or(ROOM).max(self.side);
        let remade = side != self.side;
        self.side = side;
        let mut order: Vec<usize> = (0..sides.len()).collect();
        order.sort_by_key(|&at| std::cmp::Reverse(sides[at]));
        let mut next = 0;
        for at in order {
            let side = sides[at];
            let cells = next / (SMALLEST * SMALLEST);
            let cell = Cell {
                x: every_other_bit(cells) * SMALLEST,
                y: every_other_bit(cells >> 1) * SMALLEST,
                side,
            };
            next += side * side;
            let kept = &mut self.kept[at];
            kept.stale |= remade || kept.cell != cell;
            kept.cell = cell;
        }
    }

    /// The atlas' side; 0 before the first picture.
    pub fn side(&self) -> u32 {
        self.side
    }

    /// Where `key` is.
    pub fn cell(&self, key: &K) -> Option<Cell> {
        let kept = self.kept.iter().find(|kept| kept.key == *key)?;
        Some(kept.cell)
    }

    /// The pictures to draw, in their cells, which are then no longer
    /// stale: those new or moved, and those `live` says change by
    /// themselves, where the shot shows them.
    pub fn take_stale(&mut self, live: impl Fn(&K) -> bool) -> Vec<(K, Cell)> {
        let shot = self.shot;
        self.kept
            .iter_mut()
            .filter(|kept| kept.stale || kept.used == shot && live(&kept.key))
            .map(|kept| {
                kept.stale = false;
                (kept.key.clone(), kept.cell)
            })
            .collect()
    }

    /// How many pictures are kept.
    #[cfg(test)]
    fn len(&self) -> usize {
        self.kept.len()
    }
}

/// The texels of squares of these `sides`.
fn area(sides: impl IntoIterator<Item = u32>) -> u64 {
    let squares = sides.into_iter().map(|side| u64::from(side).pow(2));
    squares.sum()
}

/// The even bits of `n`, side by side: one axis of a place along the
/// Z-shaped curve.
fn every_other_bit(n: u32) -> u32 {
    (0..16).fold(0, |out, bit| out | (n >> bit & (1 << bit)))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every cell inside the atlas, on a multiple of its side, and no two
    /// over each other.
    fn check(cells: &Cells<u32>) {
        for (at, kept) in cells.kept.iter().enumerate() {
            let Cell { x, y, side } = kept.cell;
            assert!(side.is_power_of_two() && side >= SMALLEST, "{kept:?}");
            assert!(x % side == 0 && y % side == 0, "{kept:?}");
            assert!(x + side <= cells.side && y + side <= cells.side, "{kept:?}");
            for other in &cells.kept[..at] {
                let o = other.cell;
                let apart =
                    x + side <= o.x || o.x + o.side <= x || y + side <= o.y || o.y + o.side <= y;
                assert!(apart, "{kept:?} over {other:?}");
            }
        }
    }

    fn side_of(cells: &Cells<u32>, key: u32) -> u32 {
        cells.cell(&key).expect("kept").side
    }

    #[test]
    fn pictures_of_any_size_get_squares_that_do_not_touch() {
        let mut cells = Cells::default();
        let sizes = [
            (300, 200),
            (8, 8),
            (512, 512),
            (64, 1),
            (4000, 20),
            (33, 64),
        ];
        for shown in 1..=sizes.len() {
            cells.show((0..).zip(sizes[..shown].iter().copied()));
            check(&cells);
        }
        let sides: Vec<u32> = (0..6).map(|key| side_of(&cells, key)).collect();
        assert_eq!(sides, [512, 32, 512, 64, 1024, 64]);
        assert_eq!(cells.side(), 2048, "grown for the long one");
    }

    #[test]
    fn only_what_is_new_or_moved_is_drawn() {
        let mut cells = Cells::default();
        cells.show([(1, (256, 256)), (2, (64, 64))]);
        assert_eq!(cells.side(), 1024);
        assert_eq!(cells.take_stale(|_| false).len(), 2);
        cells.show([(1, (256, 256)), (2, (64, 64))]);
        assert!(cells.take_stale(|_| false).is_empty(), "nothing changed");
        assert_eq!(cells.take_stale(|&key| key == 2).len(), 1, "a live one");
        // Another as large goes between: the small one moves over.
        cells.show([(3, (256, 256))]);
        check(&cells);
        let drawn: Vec<u32> = cells.take_stale(|_| false).iter().map(|d| d.0).collect();
        assert_eq!(drawn, [2, 3]);
    }

    #[test]
    fn too_many_are_made_smaller_and_grow_back() {
        let mut cells = Cells::default();
        // Sixty-four of 1024 in a shot: all there, a sixteenth each.
        let all = |n: u32| (0..n).map(|key| (key, (1024, 1024)));
        cells.show(all(64));
        check(&cells);
        assert_eq!(cells.len(), 64);
        assert!((0..64).all(|key| side_of(&cells, key) == 256));
        // Four alone: whole again once the rest are not shown of late.
        for _ in 0..KEPT_WHEN_FULL {
            cells.show(all(4));
        }
        check(&cells);
        assert_eq!(cells.len(), 4);
        assert!((0..4).all(|key| side_of(&cells, key) == 1024));
        // One more than fits: the last to come pays first.
        cells.show(all(5));
        check(&cells);
        assert_eq!(side_of(&cells, 0), 1024);
        assert!(side_of(&cells, 4) < 1024);
    }

    #[test]
    fn two_shots_a_frame_keep_each_other_s() {
        let mut cells = Cells::default();
        for _ in 0..20 {
            cells.show((0..3).map(|key| (key, (1024, 1024))));
            cells.show((3..6).map(|key| (key, (1024, 1024))));
            check(&cells);
        }
        assert_eq!(cells.len(), 6);
        cells.take_stale(|_| false);
        cells.show((0..3).map(|key| (key, (1024, 1024))));
        assert!(cells.take_stale(|_| false).is_empty(), "settled");
    }

    #[test]
    fn a_picture_long_unused_goes() {
        let mut cells = Cells::default();
        cells.show([(1, (64, 64))]);
        for _ in 0..KEPT_FOR {
            cells.show([(2, (64, 64))]);
        }
        assert!(cells.cell(&1).is_none());
        assert!(cells.cell(&2).is_some());
    }
}
