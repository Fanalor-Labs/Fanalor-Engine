//! Where everything in the courtyard is, in metres: one place the level's
//! geometry, its colliders and the scene are all placed from.

/// The yard's floor, x and z: a 24 m square about the origin.
pub const YARD: [f32; 2] = [12.0, 12.0];
/// The garden behind the north wall runs from it to this z.
pub const GARDEN_END: f32 = -18.0;
/// The north wall between the yard and the garden stands at this z.
pub const NORTH_WALL: f32 = -12.0;
/// How tall and how thick the walls are.
pub const WALL_HEIGHT: f32 = 3.0;
pub const WALL_THICKNESS: f32 = 0.5;
/// The doorway in the north wall: from x to x, and its height.
pub const DOORWAY: [f32; 2] = [5.4, 6.6];
pub const DOORWAY_HEIGHT: f32 = 2.4;
/// The door: the gap it keeps at its hinge, its width, height and
/// thickness, and how high it hangs above the floor.
pub const DOOR_GAP: f32 = 0.03;
pub const DOOR_SIZE: [f32; 3] = [1.12, 2.3, 0.1];
pub const DOOR_LIFT: f32 = 0.03;

/// The fountain: its centre, its basin's radii and height, its column.
pub const FOUNTAIN: [f32; 2] = [-6.0, 2.0];
pub const BASIN: [f32; 3] = [1.3, 1.6, 0.6];
pub const COLUMN: [f32; 2] = [0.22, 1.5];

/// The TV against the east wall: its body's box, and where its screen
/// faces the yard from.
pub const TV_BODY: ([f32; 3], [f32; 3]) = ([11.4, 0.9, 3.0], [11.75, 2.3, 5.0]);
pub const TV_SCREEN: [f32; 3] = [11.39, 1.6, 4.0];

/// Where the player starts, its capsule's centre.
pub const START: [f32; 3] = [0.0, 0.9, 8.0];
/// The crates' centres, each a 1 m cube resting on the floor.
pub const CRATES: [[f32; 3]; 3] = [[0.0, 0.5, 3.5], [3.0, 0.5, 0.5], [4.1, 0.5, 0.5]];
/// The gems: the first between the start and the first crate, the last
/// behind the door.
pub const GEMS: [[f32; 3]; 4] = [
    [0.0, 0.8, 6.0],
    [-9.0, 0.8, 9.0],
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
