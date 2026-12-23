//! Equipment skinned to one skeleton (#250): a hundred characters, each a
//! skeleton of 30 joints up to nine names deep and six pieces — body,
//! chest, legs, boots, gloves, helm — whose `Skin3D`s name the same
//! joints. Times the draw list's rebuild alone: the CPU side of posing,
//! no device. Its joints are found once and kept; the `reparent` variant
//! moves a sword between two characters' hands each frame, so every
//! skin's joints are found again each rebuild — the frame of a world
//! whose hierarchy changes (a spawn, a ragdoll, a replicated entity).

use fanalor_assets::{AssetPath, MeshPath, Meshes};
use fanalor_ecs::{Entity, World};
use fanalor_render::glam::{Affine3A, Mat4, Quat, Vec3};
use fanalor_render::render3d::{MeshData3D, SkinVertex3D, Vertex3D, View3D};
use fanalor_scene::hierarchy::{resolve_parents, set_parent};
use fanalor_scene::{DrawList3D, MeshInstance3D, Name, SceneId, Skin3D, Transform3D};

use crate::harness::{iter, measure, Config};
use crate::suite::{Bench, Outcome};

/// How many characters.
const CHARACTERS: usize = 100;
/// The pieces each wears, each a skinned mesh of its own.
const PIECES: [&str; 6] = ["Body", "Chest", "Legs", "Boots", "Gloves", "Helm"];

/// The skeleton: each joint's name and its parent's place in this list
/// (`None`: under `Armature`, the character's child). Thirty joints, the
/// deepest — a finger — nine names from the character.
const SKELETON: [(&str, Option<usize>); 30] = [
    ("Hips", None),
    ("Spine", Some(0)),
    ("Chest", Some(1)),
    ("Neck", Some(2)),
    ("Head", Some(3)),
    ("Jaw", Some(4)),
    ("HeadEnd", Some(4)),
    ("Tail", Some(0)),
    ("Shoulder.L", Some(2)),
    ("UpperArm.L", Some(8)),
    ("LowerArm.L", Some(9)),
    ("Hand.L", Some(10)),
    ("Thumb.L", Some(11)),
    ("Index.L", Some(11)),
    ("Shoulder.R", Some(2)),
    ("UpperArm.R", Some(14)),
    ("LowerArm.R", Some(15)),
    ("Hand.R", Some(16)),
    ("Thumb.R", Some(17)),
    ("Index.R", Some(17)),
    ("UpperLeg.L", Some(0)),
    ("LowerLeg.L", Some(20)),
    ("Foot.L", Some(21)),
    ("Toe.L", Some(22)),
    ("ToeEnd.L", Some(23)),
    ("UpperLeg.R", Some(0)),
    ("LowerLeg.R", Some(25)),
    ("Foot.R", Some(26)),
    ("Toe.R", Some(27)),
    ("ToeEnd.R", Some(28)),
];

pub(super) fn benches() -> Vec<Bench> {
    vec![
        Bench::new("skinning3d/pose/100x6x30", 30.0, |config| {
            pose(config, false)
        }),
        Bench::new("skinning3d/pose-reparent/100x6x30", 30.0, |config| {
            pose(config, true)
        }),
    ]
}

fn spawn(world: &mut World, name: &str, parent: Option<Entity>, at: Transform3D) -> Entity {
    let e = world.spawn();
    world.insert(e, SceneId::new());
    world.insert(e, Name::new(name));
    world.insert(e, at);
    if let Some(parent) = parent {
        set_parent(world, e, parent).expect("a plain reparent");
    }
    e
}

/// A strip with a rung held by each joint: a palette the piece names all
/// of.
fn piece() -> MeshData3D {
    let mut vertices = Vec::new();
    let mut skin = Vec::new();
    for j in 0..SKELETON.len() {
        for x in [-0.1, 0.1] {
            vertices.push(Vertex3D {
                position: [x, j as f32 * 0.05, 0.0],
                normal: [0.0, 0.0, 1.0],
                uv: [0.0; 2],
                tangent: [1.0, 0.0, 0.0, 1.0],
            });
            skin.push(SkinVertex3D::new([j as u16, 0, 0, 0], [1.0, 0.0, 0.0, 0.0]));
        }
    }
    let mut indices = Vec::new();
    for i in 0..SKELETON.len() as u32 - 1 {
        let (a, b, c, d) = (2 * i, 2 * i + 1, 2 * i + 2, 2 * i + 3);
        indices.extend([a, b, c, c, b, d]);
    }
    MeshData3D {
        vertices,
        indices,
        skin,
    }
}

/// `CHARACTERS` in a ten by ten field in front of the eye, each its
/// skeleton under `Armature` and its six pieces beside it, every piece's
/// `Skin3D` naming the thirty joints by path from the character. Answers
/// each character's right hand too.
fn crowd(mesh: &MeshPath) -> (World, Vec<Entity>) {
    let mut world = World::new();
    let mut joints = Vec::new();
    for (name, parent) in SKELETON {
        let path = match parent {
            Some(p) => format!("{}/{name}", joints[p]),
            None => format!("Armature/{name}"),
        };
        joints.push(path);
    }
    let binds = vec![Mat4::IDENTITY.to_cols_array(); SKELETON.len()];
    let mut hands = Vec::with_capacity(CHARACTERS);
    for c in 0..CHARACTERS {
        let at = Vec3::new((c % 10) as f32 - 4.5, -1.0, -8.0 - (c / 10) as f32);
        let character = spawn(
            &mut world,
            &format!("Character{c}"),
            None,
            Transform3D::from_translation(at),
        );
        let armature = spawn(
            &mut world,
            "Armature",
            Some(character),
            Transform3D::default(),
        );
        let mut placed: Vec<Entity> = Vec::new();
        for (name, parent) in SKELETON {
            let parent = parent.map_or(armature, |p| placed[p]);
            let bent = Transform3D {
                translation: Vec3::new(0.0, 0.05, 0.0),
                rotation: Quat::from_rotation_z(0.05),
                ..Transform3D::default()
            };
            placed.push(spawn(&mut world, name, Some(parent), bent));
        }
        let hand = SKELETON.iter().position(|(name, _)| *name == "Hand.R");
        hands.extend(hand.map(|h| placed[h]));
        for name in PIECES {
            let piece = spawn(&mut world, name, Some(character), Transform3D::default());
            world.insert(piece, MeshInstance3D::new(mesh.clone()));
            world.insert(
                piece,
                Skin3D {
                    root: 1,
                    joints: joints.clone(),
                    inverse_binds: binds.clone(),
                },
            );
        }
    }
    resolve_parents(&mut world);
    (world, hands)
}

/// Each iteration rebuilds the draw list: every piece's palette posed
/// from its joints, its posed bounds culled. With `reparent`, a sword
/// first changes hands.
fn pose(config: &Config, reparent: bool) -> Outcome {
    let mut meshes = Meshes::new();
    let path = AssetPath::new("models/piece.glb#Mesh0/Primitive0").expect("a valid path");
    if let Err(e) = meshes.insert_file(&path, piece()) {
        return Outcome::Skipped(format!("the piece will not draw: {e}"));
    }
    let (mut world, hands) = crowd(&MeshPath::File(path));
    let [first, second, ..] = hands[..] else {
        return Outcome::Failed("no two hands to pass a sword between".to_owned());
    };
    let sword = spawn(&mut world, "Sword", Some(first), Transform3D::default());
    let mut held = first;
    let view = View3D::perspective(Affine3A::IDENTITY, 1.0, 16.0 / 9.0, 0.1, Some(100.0));
    let mut list = DrawList3D::default();
    let stats = measure(
        config,
        1,
        iter(|| {
            if reparent {
                held = if held == first { second } else { first };
                set_parent(&mut world, sword, held).expect("a plain reparent");
            }
            list.rebuild(&world, &view, &mut meshes, None, None);
            list.skins.len()
        }),
    );
    let pieces = CHARACTERS * PIECES.len();
    if list.skins.len() != pieces {
        // The posing broke, not the machine: a failure `--compare` reports.
        return Outcome::Failed(format!(
            "{} of {pieces} pieces were posed",
            list.skins.len()
        ));
    }
    stats.into()
}
