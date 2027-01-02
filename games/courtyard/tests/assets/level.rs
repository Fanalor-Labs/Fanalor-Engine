//! `models/level.glb`: the ground, the walls
//! with the doorway, the tower and its flights (`tower.rs`), the fountain
//! and its water, the TV's body. The ground is drawn in squares, each a
//! primitive of one mesh, through `materials/ground.material.ron`, which
//! the model's import settings (`level.glb.import.ron`) put in its
//! material's place. The level collides by its node names (stage
//! 174): the paving and the garden are `-colonly`, two boxes' triangles,
//! so nobody trips where two squares meet; each wall,
//! each of the tower's floors and walls, each flight (turned by its node)
//! and the TV's body is a `UBX_` box (`solids`, `tower::flights`); the
//! fountain's basin a `UCX_Fountain_01` hull. Each is named for the render
//! mesh it collides for (`UBX_Tower_12` the tower's), so each stands for
//! that mesh's collision and none is said to pair with nothing. The scene
//! places no collider of its own for the level.

use fanalor_testkit::gltf::GltfBuilder;

use crate::layout::*;
use crate::mesh::{collision_node, material, node, Mesh};
use crate::tower;

/// A solid box of the level: its least and greatest corners.
pub type Solid = ([f32; 3], [f32; 3]);

/// The walls, as boxes: drawn, and each a collider.
pub fn walls() -> Vec<Solid> {
    let (h, t) = (WALL_HEIGHT, WALL_THICKNESS);
    let [x, z] = YARD;
    let north = (NORTH_WALL - t / 2.0, NORTH_WALL + t / 2.0);
    vec![
        // South, east, west and the garden's far wall.
        ([-x - t, 0.0, z], [x + t, h, z + t]),
        ([x, 0.0, GARDEN_END - t], [x + t, h, z]),
        ([-x - t, 0.0, GARDEN_END - t], [-x, h, z]),
        ([-x - t, 0.0, GARDEN_END - t], [x + t, h, GARDEN_END]),
        // The north wall either side of the doorway, and over it.
        ([-x, 0.0, north.0], [DOORWAY[0], h, north.1]),
        ([DOORWAY[1], 0.0, north.0], [x, h, north.1]),
        (
            [DOORWAY[0], DOORWAY_HEIGHT, north.0],
            [DOORWAY[1], h, north.1],
        ),
    ]
}

/// Every solid box of the level a `UBX_` node collides as: the walls,
/// the tower's floors and walls, the TV's body. The floor is the paving's
/// and the garden's triangles, the fountain's basin a hull, the tower's
/// flights tilted boxes ([`tower::flights`]).
pub fn solids() -> Vec<Solid> {
    let mut solids = walls();
    solids.extend(tower::solids());
    solids.push(TV_BODY);
    solids
}

/// `solids` as `UBX_<name>_NN` nodes, numbered from 1: the render mesh
/// `name`'s own collision.
fn boxes(builder: &mut GltfBuilder, name: &str, solids: &[Solid]) {
    for (i, &(min, max)) in solids.iter().enumerate() {
        let mut block = Mesh::default();
        block.block(min, max);
        collision_node(builder, &box_name(name, i + 1), &block, [0.0; 3], 0.0);
    }
}

/// The `n`th of the render mesh `name`'s boxes: `UBX_Tower_03`.
fn box_name(name: &str, n: usize) -> String {
    format!("UBX_{name}_{n:02}")
}

/// The ground's material in the file, which the import settings replace.
pub const GROUND: &str = "Ground";

/// The ground's top as squares of [`GROUND_PIECE`], their texture
/// coordinates 0 to 1 over [`GROUND_SIDE`] metres from [`GROUND_CORNER`].
fn ground_squares() -> Vec<Mesh> {
    let [left, back] = GROUND_CORNER;
    let count = |metres: f32| (metres / GROUND_PIECE).round() as usize;
    let mut squares = Vec::new();
    for row in 0..count(YARD[1] - back) {
        for column in 0..count(YARD[0] - left) {
            let x0 = left + column as f32 * GROUND_PIECE;
            let z0 = back + row as f32 * GROUND_PIECE;
            let (x1, z1) = (x0 + GROUND_PIECE, z0 + GROUND_PIECE);
            let corners = [[x0, 0.0, z1], [x1, 0.0, z1], [x1, 0.0, z0], [x0, 0.0, z0]];
            let mut square = Mesh::default();
            square.quad(corners, [0.0, 1.0, 0.0]);
            square.uvs = corners
                .map(|[x, _, z]| [(x - left) / GROUND_SIDE, (z - back) / GROUND_SIDE])
                .to_vec();
            squares.push(square);
        }
    }
    squares
}

/// The level's file.
pub fn glb() -> Vec<u8> {
    let mut builder = GltfBuilder::new();
    let ground = material(&mut builder, GROUND, [0.3, 0.26, 0.2], 0.9);
    let stone = material(&mut builder, "Stone", [0.3, 0.28, 0.26], 0.85);
    let water = material(&mut builder, "Water", [0.05, 0.18, 0.32], 0.08);
    let dark = material(&mut builder, "Casing", [0.02, 0.02, 0.025], 0.4);

    // The ground: its top is y = 0. Drawn in squares, collided whole.
    let squares = ground_squares();
    let squares: Vec<(usize, &Mesh)> = squares.iter().map(|square| (ground, square)).collect();
    node(&mut builder, "Ground", &squares, [0.0; 3]);
    let [x, z] = YARD;
    let mut yard = Mesh::default();
    yard.cuboid([-x, -0.5, NORTH_WALL], [x, 0.0, z]);
    let mut garden = Mesh::default();
    garden.cuboid([-x, -0.5, GARDEN_END], [x, 0.0, NORTH_WALL]);
    collision_node(&mut builder, "Paving-colonly", &yard, [0.0; 3], 0.0);
    collision_node(&mut builder, "Garden-colonly", &garden, [0.0; 3], 0.0);

    let mut walls_mesh = Mesh::default();
    for (min, max) in walls() {
        walls_mesh.cuboid(min, max);
    }
    node(&mut builder, "Walls", &[(stone, &walls_mesh)], [0.0; 3]);
    boxes(&mut builder, "Walls", &walls());

    let mut tower_mesh = Mesh::default();
    for (min, max) in tower::solids() {
        tower_mesh.cuboid(min, max);
    }
    for flight in tower::flights() {
        tower_mesh.tilted(flight.centre(), flight.half_extents(), flight.angle());
    }
    node(&mut builder, "Tower", &[(stone, &tower_mesh)], [0.0; 3]);
    boxes(&mut builder, "Tower", &tower::solids());
    // Each flight a box about its node, the node turned up its slope: the
    // tower's boxes after its solids.
    let solids = tower::solids().len();
    for (i, flight) in tower::flights().iter().enumerate() {
        let [hx, hy, hz] = flight.half_extents();
        let mut block = Mesh::default();
        block.block([-hx, -hy, -hz], [hx, hy, hz]);
        collision_node(
            &mut builder,
            &box_name("Tower", solids + i + 1),
            &block,
            flight.centre(),
            flight.angle(),
        );
    }

    // The fountain about its own origin, placed at its centre.
    let [inner, outer, height] = BASIN;
    let mut basin = Mesh::default();
    basin.ring([0.0, 0.0], inner, outer, [0.0, height], 16);
    basin.ring([0.0, 0.0], 0.0, COLUMN[0], [0.0, COLUMN[1]], 8);
    basin.ring([0.0, 0.0], 0.25, 0.5, [COLUMN[1] - 0.15, COLUMN[1]], 12);
    let mut pool = Mesh::default();
    pool.ring([0.0, 0.0], 0.0, inner, [0.0, height - 0.15], 16);
    let [fx, fz] = FOUNTAIN;
    node(
        &mut builder,
        "Fountain",
        &[(stone, &basin), (water, &pool)],
        [fx, 0.0, fz],
    );
    // The basin's hull: its outer wall, as high as its rim.
    let mut hull = Mesh::default();
    hull.ring([0.0, 0.0], 0.0, outer, [0.0, height], 16);
    collision_node(&mut builder, "UCX_Fountain_01", &hull, [fx, 0.0, fz], 0.0);

    let mut tv = Mesh::default();
    tv.cuboid(TV_BODY.0, TV_BODY.1);
    node(&mut builder, "TV", &[(dark, &tv)], [0.0; 3]);
    boxes(&mut builder, "TV", &[TV_BODY]);
    builder.to_glb()
}
