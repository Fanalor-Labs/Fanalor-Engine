//! Where everything in the courtyard is, in metres: one place the level's
//! geometry, its colliders and the scene are all placed from.

/// The yard's floor, x and z: a 24 m square about the origin.
pub const YARD: [f32; 2] = [12.0, 12.0];
/// The garden behind the north wall runs from it to this z.
pub const GARDEN_END: f32 = -18.0;
/// The ground is drawn in squares of this side, from this corner (its least
/// x and z): a mesh takes sixteen decals, so a floor in one piece would show
/// no more footprints than that.
pub const GROUND_PIECE: f32 = 6.0;
pub const GROUND_CORNER: [f32; 2] = [-12.0, GARDEN_END];
/// The side of the square its weights are painted once over, from the same
/// corner: the yard and the garden together are this long in z.
pub const GROUND_SIDE: f32 = 30.0;
/// The north wall between the yard and the garden stands at this z.
pub const NORTH_WALL: f32 = -12.0;
/// How tall and how thick the walls are.
pub const WALL_HEIGHT: f32 = 3.0;
pub const WALL_THICKNESS: f32 = 0.5;
/// The doorway in the north wall: from x to x, and its height.
pub const DOORWAY: [f32; 2] = [5.4, 6.6];
pub const DOORWAY_HEIGHT: f32 = 2.4;
/// The door: the gap it keeps at its hinge, its width, height and
/// thickness, and how high it hangs above the floor. The hinge runs up
/// the middle of its edge, so the gap is more than half its thickness:
/// its back corner clears the jamb all the way round to 90°, where at
/// 3 cm it met the wall at 40° (stage 179b).
pub const DOOR_GAP: f32 = 0.06;
pub const DOOR_SIZE: [f32; 3] = [1.12, 2.3, 0.1];
pub const DOOR_LIFT: f32 = 0.03;
/// The door's panel: its middle, on the yard's face of the north wall
/// east of the doorway — a centimetre off it — and its size.
pub const DOOR_PANEL: [f32; 3] = [7.3, 1.4, NORTH_WALL + WALL_THICKNESS / 2.0 + 0.01];
pub const DOOR_PANEL_SIZE: [f32; 2] = [0.6, 0.4];

/// The fountain: its centre, its basin's radii and height, its column.
pub const FOUNTAIN: [f32; 2] = [-6.0, 2.0];
pub const BASIN: [f32; 3] = [1.3, 1.6, 0.6];
pub const COLUMN: [f32; 2] = [0.22, 1.5];

/// The TV against the east wall: its body's box, and where its screen
/// faces the yard from.
pub const TV_BODY: ([f32; 3], [f32; 3]) = ([11.4, 0.9, 3.0], [11.75, 2.3, 5.0]);
pub const TV_SCREEN: [f32; 3] = [11.39, 1.6, 4.0];

/// The torch on the east wall: where its bracket meets the wall, and where
/// its flame burns.
pub const TORCH: [f32; 3] = [12.0, 1.7, -4.0];
pub const TORCH_FLAME: [f32; 3] = [11.68, 2.14, -4.0];

/// Where the player starts, its capsule's centre: the game's first spawn
/// point (`courtyard::SPAWN_POINTS`), which the camera is placed behind.
pub const START: [f32; 3] = [0.0, 0.9, 8.0];

/// The tower in the garden's west end, against the west and far walls:
/// from x to x, its two lanes' z (the far lane, then the near one), and
/// how deep its landings are along x. Its flights switch back up the
/// lanes: the near lane west from the ground, the far lane east, and so
/// on, four flights to the top floor.
pub const TOWER_X: [f32; 2] = [-12.0, -3.0];
pub const TOWER_LANES: [[f32; 2]; 2] = [[-18.0, -16.5], [-16.5, -15.0]];
pub const LANDING: f32 = 1.5;
/// How high each flight climbs, and how many there are: the top floor is
/// their product up, 16.2 m.
pub const FLIGHT_RISE: f32 = 4.05;
pub const FLIGHTS: usize = 4;
/// How thick the tower's floors and flights are, how thick its walls, and
/// how high its parapets stand over the top floor.
pub const SLAB: f32 = 0.3;
pub const TOWER_WALL: f32 = 0.3;
pub const PARAPET: f32 = 1.0;
/// The doorway at the tower's foot, in its east wall, under the second
/// landing: how high.
pub const TOWER_DOOR: f32 = 2.6;

/// The tower's top floor, its height.
pub const fn tower_top() -> f32 {
    FLIGHT_RISE * FLIGHTS as f32
}
/// The crates' centres, each a 1 m cube resting on the floor.
pub const CRATES: [[f32; 3]; 3] = [[0.0, 0.5, 3.5], [3.0, 0.5, 0.5], [4.1, 0.5, 0.5]];
/// The gems: the first between the start and the first crate, the second
/// on the tower's top floor, the last behind the door.
pub const GEMS: [[f32; 3]; 4] = [
    [0.0, 0.8, 6.0],
    [-11.0, 17.0, -15.75],
    [9.0, 0.8, -6.0],
    [6.0, 0.8, -15.0],
];
/// Mira, the NPC, beside the fountain: her feet.
pub const MIRA: [f32; 3] = [-3.4, 0.0, 0.8];

/// Which way the sun's light travels: down, towards the north-west.
pub fn sun_direction() -> [f32; 3] {
    let (yaw, pitch) = sun_angles();
    [
        -yaw.sin() * pitch.cos(),
        pitch.sin(),
        -yaw.cos() * pitch.cos(),
    ]
}

/// The sun light's yaw and pitch, radians: it looks down its −Z.
pub fn sun_angles() -> (f32, f32) {
    (0.5, -0.9)
}
