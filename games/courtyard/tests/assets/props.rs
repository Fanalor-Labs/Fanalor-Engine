//! `models/crate.glb` and `models/door.glb`, what the player pushes, their
//! bodies and colliders the scene's, on each instance's root; and
//! `models/torch.glb`, which only hangs there.

use fanalor_testkit::gltf::GltfBuilder;

use crate::layout::{DOOR_SIZE, TORCH, TORCH_FLAME};
use crate::mesh::{material, node, Mesh};

/// A 1 m crate about its origin: the box, and a darker band round its
/// middle and edges standing proud by a centimetre.
pub fn crate_glb() -> Vec<u8> {
    let mut builder = GltfBuilder::new();
    let wood = material(&mut builder, "Wood", [0.36, 0.2, 0.08], 0.8);
    let band = material(&mut builder, "Band", [0.16, 0.08, 0.03], 0.7);
    let mut body = Mesh::default();
    body.cuboid([-0.5; 3], [0.5; 3]);
    let mut bands = Mesh::default();
    let (w, p) = (0.08, 0.51);
    // Round the middle, and down each upright edge.
    bands.cuboid([-p, -w / 2.0, -p], [p, w / 2.0, p]);
    for (x, z) in [(-1.0, -1.0), (-1.0, 1.0), (1.0, -1.0), (1.0, 1.0)] {
        let (cx, cz) = (x * (0.5 - w / 2.0 + 0.01), z * (0.5 - w / 2.0 + 0.01));
        bands.cuboid(
            [cx - w / 2.0, -p, cz - w / 2.0],
            [cx + w / 2.0, p, cz + w / 2.0],
        );
    }
    node(
        &mut builder,
        "Box",
        &[(wood, &body), (band, &bands)],
        [0.0; 3],
    );
    builder.to_glb()
}

/// The door, its origin on the hinge at the bottom: it spans `x` from 0 to
/// its width, `y` from 0 to its height, centred on `z`. A brass handle on
/// both faces near its free edge.
pub fn door_glb() -> Vec<u8> {
    let mut builder = GltfBuilder::new();
    let wood = material(&mut builder, "Door", [0.2, 0.09, 0.04], 0.7);
    let brass = material(&mut builder, "Brass", [0.6, 0.42, 0.12], 0.35);
    let [w, h, t] = DOOR_SIZE;
    let mut slab = Mesh::default();
    slab.cuboid([0.0, 0.0, -t / 2.0], [w, h, t / 2.0]);
    let mut handle = Mesh::default();
    let x = w - 0.14;
    handle.cuboid(
        [x - 0.05, 0.98, -t / 2.0 - 0.06],
        [x + 0.05, 1.04, t / 2.0 + 0.06],
    );
    node(
        &mut builder,
        "Slab",
        &[(wood, &slab), (brass, &handle)],
        [0.0; 3],
    );
    builder.to_glb()
}

/// The torch on the east wall, its origin where its bracket meets the wall:
/// an iron plate and arm, a wooden shaft, and an iron cup with coals under
/// where the flame burns.
pub fn torch_glb() -> Vec<u8> {
    let mut builder = GltfBuilder::new();
    let iron = material(&mut builder, "Iron", [0.05, 0.05, 0.055], 0.5);
    let wood = material(&mut builder, "Shaft", [0.2, 0.11, 0.05], 0.8);
    let coals = builder.add_material_json(
        r#"{"name":"Coals","pbrMetallicRoughness":{"baseColorFactor":[0.1,0.02,0.01,1],"metallicFactor":0,"roughnessFactor":1},"emissiveFactor":[1,0.28,0.04],"extensions":{"KHR_materials_emissive_strength":{"emissiveStrength":3}}}"#,
    );
    builder.uses("KHR_materials_emissive_strength");
    // How far out from the wall the shaft stands, and how high its cup is.
    let out = TORCH_FLAME[0] - TORCH[0];
    let cup = TORCH_FLAME[1] - TORCH[1];
    let mut metal = Mesh::default();
    metal.cuboid([-0.03, -0.14, -0.06], [0.0, 0.14, 0.06]);
    metal.cuboid([out, -0.02, -0.02], [0.0, 0.02, 0.02]);
    metal.ring([out, 0.0], 0.055, 0.085, [cup - 0.14, cup - 0.02], 10);
    let mut shaft = Mesh::default();
    shaft.ring([out, 0.0], 0.0, 0.03, [-0.22, cup - 0.1], 8);
    let mut embers = Mesh::default();
    embers.ring([out, 0.0], 0.0, 0.055, [cup - 0.14, cup - 0.04], 10);
    node(
        &mut builder,
        "Torch",
        &[(iron, &metal), (wood, &shaft), (coals, &embers)],
        [0.0; 3],
    );
    builder.to_glb()
}
