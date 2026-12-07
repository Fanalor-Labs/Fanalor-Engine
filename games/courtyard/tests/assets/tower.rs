//! The tower in the garden: its landings, its top floor, its walls and
//! parapets as boxes, and its four flights as tilted slabs — ramps a
//! third as steep as a character can walk, drawn and collided alike.
//!
//! Tall enough that its top floor is out of a network client's interest
//! from the yard below by height alone (`courtyard::INTEREST_RADIUS`,
//! stage 161): the test in `main.rs` holds it to that.

use crate::layout::*;
use crate::level::Solid;

/// A flight: a slab whose top runs from `from` to `to` (x and y) across
/// the lane `lane` (z from, z to).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Flight {
    pub from: [f32; 2],
    pub to: [f32; 2],
    pub lane: [f32; 2],
}

impl Flight {
    /// Its slope about z, radians: positive rises towards +x.
    pub fn angle(&self) -> f32 {
        let [x0, y0] = self.from;
        let [x1, y1] = self.to;
        ((y1 - y0) / (x1 - x0)).atan()
    }

    /// Its half extents along the slab, through it and across the lane.
    pub fn half_extents(&self) -> [f32; 3] {
        let [x0, y0] = self.from;
        let [x1, y1] = self.to;
        let length = (x1 - x0).hypot(y1 - y0);
        [
            length / 2.0,
            SLAB / 2.0,
            (self.lane[1] - self.lane[0]) / 2.0,
        ]
    }

    /// Its centre: its top's middle, half a slab down through it.
    pub fn centre(&self) -> [f32; 3] {
        let [x0, y0] = self.from;
        let [x1, y1] = self.to;
        let a = self.angle();
        // The slab's own up, turned with it.
        let (ux, uy) = (-a.sin(), a.cos());
        [
            (x0 + x1) / 2.0 - ux * SLAB / 2.0,
            (y0 + y1) / 2.0 - uy * SLAB / 2.0,
            (self.lane[0] + self.lane[1]) / 2.0,
        ]
    }
}

/// The x where the flights start and end: the west landings' edge and
/// the east landings'.
fn flight_ends() -> [f32; 2] {
    [TOWER_X[0] + LANDING, TOWER_X[1] - LANDING]
}

/// The four flights, from the ground up: the near lane west, the far lane
/// east, and again.
pub fn flights() -> Vec<Flight> {
    let [west, east] = flight_ends();
    (0..FLIGHTS)
        .map(|i| {
            let low = FLIGHT_RISE * i as f32;
            let high = low + FLIGHT_RISE;
            let (lane, from, to) = if i % 2 == 0 {
                (TOWER_LANES[1], [east, low], [west, high])
            } else {
                (TOWER_LANES[0], [west, low], [east, high])
            };
            Flight { from, to, lane }
        })
        .collect()
}

/// The landings between the flights, the top floor, and the walls round
/// it all: each a box, drawn and a collider.
pub fn solids() -> Vec<Solid> {
    let [x0, x1] = TOWER_X;
    let [west, east] = flight_ends();
    let (far, near) = (TOWER_LANES[0], TOWER_LANES[1]);
    let (z0, z1) = (far[0], near[1]);
    let top = tower_top();
    let high = top + PARAPET;
    let (w, t) = (TOWER_WALL, WALL_THICKNESS);
    let mut solids = Vec::new();
    // A landing across both lanes at each flight's top but the last, west
    // and east by turns.
    for i in 1..FLIGHTS {
        let y = FLIGHT_RISE * i as f32;
        let (a, b) = if i % 2 == 1 { (x0, west) } else { (east, x1) };
        solids.push(([a, y - SLAB, z0], [b, y, z1]));
    }
    // The top floor: the near lane its whole length, and the far lane's
    // east landing, where the last flight arrives.
    solids.push(([x0, top - SLAB, near[0]], [x1, top, near[1]]));
    solids.push(([east, top - SLAB, far[0]], [x1, top, far[1]]));
    // The spine between the lanes along the flights, and its parapet over
    // the stairwell west of them.
    let spine = (far[1] - 0.05, far[1] + 0.05);
    solids.push(([west, 0.0, spine.0], [east, high, spine.1]));
    solids.push(([x0, top, spine.0], [west, high, spine.1]));
    // The walls: the garden's west and far walls carried up, the north
    // wall from the ground, the east wall over its doorway.
    solids.push(([x0 - t, WALL_HEIGHT, z0 - t], [x0, high, z1 + w]));
    solids.push(([x0 - t, WALL_HEIGHT, z0 - t], [x1 + w, high, z0]));
    solids.push(([x0 - t, 0.0, z1], [x1 + w, high, z1 + w]));
    solids.push(([x1, TOWER_DOOR, z0], [x1 + w, high, z1]));
    solids
}
