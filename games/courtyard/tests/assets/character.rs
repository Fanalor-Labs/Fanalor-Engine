//! `models/character.gltf`: a small humanoid the player walks as — blocks
//! bound rigidly to eleven joints, a foot under each shin for its leg's IK
//! to reach with, a hand under each forearm, and three looping clips,
//! `Idle`, `Walk` and `Run` — and its import settings, which loop them and
//! put a footfall event where each foot comes down in `Walk` and `Run`
//! (`footfalls.rs`).
//! Made here with `fanalor-testkit`'s `GltfBuilder`, so CC0 by
//! construction.

use courtyard::animate::{RUN_SECONDS, WALK_SECONDS};
use fanalor_assets::ModelImport;
use fanalor_testkit::gltf::{primitive, translation, GltfBuilder};

mod clips;
mod footfalls;
mod imports;

use clips::{add_clip, CLIPS};
use footfalls::footfalls;

/// Where the model is, under the asset root.
pub const MODEL: &str = "models/character.gltf";

/// How long `Idle` lasts, seconds: one breath.
pub const IDLE_SECONDS: f32 = 2.0;
/// How tall the character stands, metres: the top of its head.
pub const CHARACTER_HEIGHT: f32 = 1.74;

/// The joints, parents before children: name, parent (an index into this
/// list), and translation from the parent at bind, metres. Y up, the
/// character facing +Z (glTF's front), so its left is +X.
const JOINTS: [(&str, Option<usize>, [f32; 3]); 11] = [
    ("Hips", None, [0.0, 0.95, 0.0]),
    ("Spine", Some(0), [0.0, 0.07, 0.0]),
    ("Head", Some(1), [0.0, 0.44, 0.0]),
    ("UpperArmL", Some(1), [0.24, 0.40, 0.0]),
    ("ForearmL", Some(3), [0.0, -0.28, 0.0]),
    ("UpperArmR", Some(1), [-0.24, 0.40, 0.0]),
    ("ForearmR", Some(5), [0.0, -0.28, 0.0]),
    ("ThighL", Some(0), [0.09, -0.05, 0.0]),
    ("ShinL", Some(7), [0.0, -0.42, 0.0]),
    ("ThighR", Some(0), [-0.09, -0.05, 0.0]),
    ("ShinR", Some(9), [0.0, -0.42, 0.0]),
];

/// The tips of the limbs: name, the joint it hangs from (an index into
/// [`JOINTS`]) and translation from it, metres. Nodes, not joints: nothing
/// is skinned to them and no clip keys them, so they go where their joint
/// takes them. A foot is the middle of a sole, under its ankle, and ends a
/// leg's two-bone IK (`courtyard::feet`, stage 176); a hand is the end of
/// a forearm's block, what a ragdoll's forearm is sized by (stage 177).
const TIPS: [(&str, usize, [f32; 3]); 4] = [
    ("FootL", 8, [0.0, -0.48, 0.0]),
    ("FootR", 10, [0.0, -0.48, 0.0]),
    ("HandL", 4, [0.0, -0.28, 0.0]),
    ("HandR", 6, [0.0, -0.28, 0.0]),
];

/// The three materials, linear base colours: shirt, trousers, skin.
const MATERIALS: [(&str, [f32; 3]); 3] = [
    ("Shirt", [0.08, 0.25, 0.6]),
    ("Trousers", [0.12, 0.1, 0.08]),
    ("Skin", [0.8, 0.55, 0.4]),
];

/// The blocks: lower and upper corner in bind space, the joint that moves
/// it, and the material.
const BLOCKS: [([f32; 3], [f32; 3], usize, usize); 14] = [
    // Trousers: pelvis, thighs, shins, feet.
    ([-0.17, 0.84, -0.11], [0.17, 1.02, 0.11], 0, 1),
    ([0.02, 0.48, -0.075], [0.16, 0.9, 0.075], 7, 1),
    ([0.025, 0.07, -0.065], [0.155, 0.48, 0.065], 8, 1),
    ([0.02, 0.0, -0.08], [0.16, 0.07, 0.15], 8, 1),
    ([-0.16, 0.48, -0.075], [-0.02, 0.9, 0.075], 9, 1),
    ([-0.155, 0.07, -0.065], [-0.025, 0.48, 0.065], 10, 1),
    ([-0.16, 0.0, -0.08], [-0.02, 0.07, 0.15], 10, 1),
    // Shirt: torso, upper arms.
    ([-0.19, 1.02, -0.115], [0.19, 1.46, 0.115], 1, 0),
    ([0.19, 1.12, -0.055], [0.29, 1.44, 0.055], 3, 0),
    ([-0.29, 1.12, -0.055], [-0.19, 1.44, 0.055], 5, 0),
    // Skin: head, nose (which way it faces), forearms.
    ([-0.12, 1.46, -0.12], [0.12, CHARACTER_HEIGHT, 0.12], 2, 2),
    ([-0.025, 1.56, 0.12], [0.025, 1.61, 0.16], 2, 2),
    ([0.2, 0.86, -0.045], [0.28, 1.14, 0.045], 4, 2),
    ([-0.28, 0.86, -0.045], [-0.2, 1.14, 0.045], 6, 2),
];

/// The model's text and its import settings' path and text, as shipped.
pub fn files() -> Vec<(String, Vec<u8>)> {
    let settings = ModelImport::path_for(&fanalor_assets::AssetPath::new(MODEL).expect("valid"));
    vec![
        (MODEL.to_owned(), character_gltf().into_bytes()),
        (
            settings.as_str().to_owned(),
            character_import().into_bytes(),
        ),
    ]
}

/// The model: a 1.74 m figure standing on the origin, facing +Z, made of
/// fourteen blocks (shirt, trousers and skin, lit), each moved by one
/// joint alone. Two root nodes: the body, and the hips with the other ten
/// joints under them, a foot under each shin and a hand under each forearm
/// ([`TIPS`]). Its clips loop — first and last keys equal — and key
/// every joint's rotation and the hips' translation, linearly: `Idle` (2 s,
/// breathing), `Walk` ([`WALK_SECONDS`] a stride) and `Run`
/// ([`RUN_SECONDS`] a stride, leaning in) — the lengths the game counts
/// its footfalls by.
pub fn character_gltf() -> String {
    let mut builder = GltfBuilder::new();
    add_character(&mut builder);
    builder.to_gltf()
}

/// Its import settings: the three clips loop (glTF says nothing of it),
/// and `Walk` and `Run` say a footfall where each foot is lowest, playing
/// the footstep at that foot.
pub fn character_import() -> String {
    let events = CLIPS
        .iter()
        .filter(|clip| clip.name != "Idle")
        .map(|clip| (clip.name.to_owned(), footfalls(clip)))
        .collect();
    let settings = ModelImport {
        looping: ["Idle", "Walk", "Run"].map(String::from).into(),
        events,
        ..ModelImport::default()
    };
    settings.file_text().expect("valid settings")
}

/// The character added to `builder`: materials, the body's mesh, its
/// skin, its nodes and its clips.
fn add_character(builder: &mut GltfBuilder) {
    let materials: Vec<usize> = MATERIALS
        .iter()
        .map(|(name, [r, g, b])| {
            builder.add_material_json(format!(
                r#"{{"name":"{name}","pbrMetallicRoughness":{{"baseColorFactor":[{r:?},{g:?},{b:?},1.0],"metallicFactor":0.0,"roughnessFactor":0.8}}}}"#
            ))
        })
        .collect();
    let primitives: Vec<String> = materials
        .iter()
        .enumerate()
        .map(|(m, &material)| add_blocks(builder, m, material))
        .collect();
    let mesh = builder.add_mesh("Body", &primitives);

    let at = bind_positions();
    let body = builder.node_count();
    let first = body + 1;
    let joints: Vec<usize> = (first..first + JOINTS.len()).collect();
    let binds: Vec<[f32; 16]> = at
        .iter()
        .map(|p| translation([-p[0], -p[1], -p[2]]))
        .collect();
    let binds = builder.add_mat4(&binds);
    let list: Vec<String> = joints.iter().map(usize::to_string).collect();
    let skin = builder.add_skin_json(format!(
        r#"{{"name":"Character","joints":[{}],"skeleton":{first},"inverseBindMatrices":{binds}}}"#,
        list.join(",")
    ));
    builder.add_node_json(format!(r#"{{"name":"Body","mesh":{mesh},"skin":{skin}}}"#));
    let tips = first + JOINTS.len();
    for (j, (name, _, [x, y, z])) in JOINTS.iter().enumerate() {
        let joints = JOINTS
            .iter()
            .enumerate()
            .filter(|(_, (_, parent, _))| *parent == Some(j))
            .map(|(c, _)| first + c);
        let ends = TIPS
            .iter()
            .enumerate()
            .filter(|(_, (_, parent, _))| *parent == j)
            .map(|(t, _)| tips + t);
        let children: Vec<String> = joints.chain(ends).map(|c| c.to_string()).collect();
        let children = if children.is_empty() {
            String::new()
        } else {
            format!(r#","children":[{}]"#, children.join(","))
        };
        builder.add_node_json(format!(
            r#"{{"name":"{name}","translation":[{x:?},{y:?},{z:?}]{children}}}"#
        ));
    }
    for (name, _, [x, y, z]) in TIPS {
        builder.add_node_json(format!(
            r#"{{"name":"{name}","translation":[{x:?},{y:?},{z:?}]}}"#
        ));
    }
    for clip in &CLIPS {
        add_clip(builder, clip, &joints);
    }
}

/// The blocks of material `m` as one skinned primitive drawn through
/// `material`: four corners a face, so each face is flat-lit; joints and
/// weights a byte each.
fn add_blocks(builder: &mut GltfBuilder, m: usize, material: usize) -> String {
    let mut positions = Vec::new();
    let mut normals = Vec::new();
    let mut joints = Vec::new();
    let mut indices = Vec::new();
    for &(low, high, joint, _) in BLOCKS.iter().filter(|block| block.3 == m) {
        for (normal, corners) in faces(low, high) {
            let base = u16::try_from(positions.len()).expect("a few hundred corners");
            positions.extend(corners);
            normals.extend([normal; 4]);
            joints.extend([joint as u8; 4]);
            indices.extend([base, base + 1, base + 2, base, base + 2, base + 3]);
        }
    }
    let count = positions.len();
    let positions = builder.add_positions(&positions);
    let normals = builder.add_vec3(&normals);
    // A byte each, the smallest glTF allows: one joint at full weight.
    let joints: Vec<u8> = joints.iter().flat_map(|&j| [j, 0, 0, 0]).collect();
    let view = builder.add_view(&joints);
    let joints = builder.add_accessor_json(format!(
        r#"{{"bufferView":{view},"componentType":5121,"count":{count},"type":"VEC4"}}"#
    ));
    let view = builder.add_view(&[255, 0, 0, 0].repeat(count));
    let weights = builder.add_accessor_json(format!(
        r#"{{"bufferView":{view},"componentType":5121,"normalized":true,"count":{count},"type":"VEC4"}}"#
    ));
    let indices = builder.add_indices(&indices);
    primitive(
        &[
            ("POSITION", positions),
            ("NORMAL", normals),
            ("JOINTS_0", joints),
            ("WEIGHTS_0", weights),
        ],
        Some(indices),
        Some(material),
    )
}

/// Each joint's position at bind, in the model's space: its parents'
/// translations summed (nothing is turned at bind).
fn bind_positions() -> Vec<[f32; 3]> {
    let mut at: Vec<[f32; 3]> = Vec::with_capacity(JOINTS.len());
    for (_, parent, [x, y, z]) in JOINTS {
        let base = parent.map_or([0.0; 3], |p| at[p]);
        at.push([base[0] + x, base[1] + y, base[2] + z]);
    }
    at
}

/// A block's six faces: each its outward normal and four corners,
/// counter-clockwise seen from outside.
fn faces(low: [f32; 3], high: [f32; 3]) -> Vec<([f32; 3], [[f32; 3]; 4])> {
    // For a face along axis `n` (sign `s`), the tangents `u`, `v` with
    // u × v = n: (Y, Z) for X, (Z, X) for Y, (X, Y) for Z — swapped for
    // the negative side.
    let pick = |axis: usize, high_side: bool| if high_side { high[axis] } else { low[axis] };
    let mut out = Vec::with_capacity(6);
    for n in 0..3 {
        for positive in [true, false] {
            let (mut u, mut v) = ((n + 1) % 3, (n + 2) % 3);
            if !positive {
                std::mem::swap(&mut u, &mut v);
            }
            let corner = |su: bool, sv: bool| {
                let mut p = [0.0; 3];
                p[n] = pick(n, positive);
                p[u] = pick(u, su);
                p[v] = pick(v, sv);
                p
            };
            let mut normal = [0.0; 3];
            normal[n] = if positive { 1.0 } else { -1.0 };
            out.push((
                normal,
                [
                    corner(false, false),
                    corner(true, false),
                    corner(true, true),
                    corner(false, true),
                ],
            ));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_block_is_on_its_joint_s_side_and_hangs_from_it() {
        // A block is moved by its joint alone: a left arm's block on the
        // left (+X), a middle one in the middle, and none starting more
        // than a hand's breadth above the joint that carries it (a foot hangs
        // from the shin; the nose sits on the face).
        let at = bind_positions();
        for (low, high, joint, _) in BLOCKS {
            let (x, y) = (at[joint][0], at[joint][1]);
            let middle = (low[0] + high[0]) / 2.0;
            let side = |v: f32| if v.abs() < 0.01 { 0 } else { v.signum() as i32 };
            assert_eq!(side(middle), side(x), "{} for {low:?}", JOINTS[joint].0);
            assert!(low[1] <= y + 0.12, "{} for {low:?}", JOINTS[joint].0);
        }
    }

    #[test]
    fn a_face_s_corners_wind_counter_clockwise_round_its_normal() {
        for (normal, [a, b, c, _]) in faces([0.0; 3], [1.0, 2.0, 3.0]) {
            let e1 = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
            let e2 = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
            let cross = [
                e1[1] * e2[2] - e1[2] * e2[1],
                e1[2] * e2[0] - e1[0] * e2[2],
                e1[0] * e2[1] - e1[1] * e2[0],
            ];
            let dot: f32 = (0..3).map(|i| cross[i] * normal[i]).sum();
            assert!(dot > 0.0, "{normal:?}");
        }
    }
}
