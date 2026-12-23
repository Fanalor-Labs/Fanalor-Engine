//! Skinning's CPU side and its upload: fifty characters of 64 joints each,
//! every joint an entity, posed from their transforms into joint palettes
//! by the draw list's rebuild (culled by their posed bounds, each drawn
//! alone) and written to the device in one buffer, as a frame does.

use fanalor_assets::{AssetPath, MeshPath, Meshes};
use fanalor_ecs::{Entity, World};
use fanalor_render::glam::{Affine3A, Mat4, Quat, Vec3};
use fanalor_render::render3d::{
    JointPalettes3D, MeshData3D, SkinVertex3D, SurfaceLayouts, Vertex3D, View3D,
};
use fanalor_scene::hierarchy::{resolve_parents, set_parent};
use fanalor_scene::{DrawList3D, MeshInstance3D, Name, SceneId, Skin3D, Transform3D};

use super::{Bench, Outcome};
use crate::harness::{iter, measure, Config};

mod pieces;

/// How many characters.
const CHARACTERS: usize = 50;
/// A chain of joints per limb under the root joint: 1 + 7 × 9 = 64.
const LIMBS: usize = 7;
const PER_LIMB: usize = 9;

pub(super) fn benches() -> Vec<Bench> {
    let mut benches = vec![Bench::new(
        "skinning3d/pose-upload/50x64",
        30.0,
        pose_and_upload,
    )];
    benches.extend(pieces::benches());
    benches
}

fn spawn(world: &mut World, name: String, parent: Option<Entity>, at: Transform3D) -> Entity {
    let e = world.spawn();
    world.insert(e, SceneId::new());
    world.insert(e, Name::new(name));
    world.insert(e, at);
    if let Some(parent) = parent {
        set_parent(world, e, parent).expect("a plain reparent");
    }
    e
}

/// A strip of 64 rungs, each held by its own joint: a palette the mesh
/// names all of.
fn body() -> MeshData3D {
    let joints = 1 + LIMBS * PER_LIMB;
    let mut vertices = Vec::new();
    let mut skin = Vec::new();
    for j in 0..joints {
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
    for i in 0..joints as u32 - 1 {
        let (a, b, c, d) = (2 * i, 2 * i + 1, 2 * i + 2, 2 * i + 3);
        indices.extend([a, b, c, c, b, d]);
    }
    MeshData3D {
        vertices,
        indices,
        skin,
    }
}

/// `CHARACTERS` rigs in a row in front of the eye, each a root joint and
/// its limbs, bent a little at every joint, and the skinned body beside
/// them naming its joints by path.
fn crowd(mesh: &MeshPath) -> World {
    let mut world = World::new();
    for c in 0..CHARACTERS {
        let x = (c as f32 - CHARACTERS as f32 / 2.0) * 0.6;
        let rig = spawn(
            &mut world,
            format!("Rig{c}"),
            None,
            Transform3D::from_translation(Vec3::new(x, -1.0, -12.0)),
        );
        let root = spawn(
            &mut world,
            "Root".to_owned(),
            Some(rig),
            Transform3D::default(),
        );
        let mut joints = vec!["Root".to_owned()];
        let mut binds = vec![Mat4::IDENTITY.to_cols_array()];
        for limb in 0..LIMBS {
            let mut parent = root;
            let mut path = "Root".to_owned();
            for k in 0..PER_LIMB {
                let name = format!("L{limb}J{k}");
                parent = spawn(
                    &mut world,
                    name.clone(),
                    Some(parent),
                    Transform3D {
                        translation: Vec3::new(0.0, 0.05, 0.0),
                        rotation: Quat::from_rotation_z(0.05),
                        ..Transform3D::default()
                    },
                );
                path = format!("{path}/{name}");
                joints.push(path.clone());
                binds.push(Mat4::IDENTITY.to_cols_array());
            }
        }
        let body = spawn(
            &mut world,
            "Body".to_owned(),
            Some(rig),
            Transform3D::default(),
        );
        world.insert(body, MeshInstance3D::new(mesh.clone()));
        world.insert(
            body,
            Skin3D {
                root: 1,
                joints,
                inverse_binds: binds,
            },
        );
    }
    resolve_parents(&mut world);
    world
}

/// Each iteration rebuilds the draw list — every character's palette
/// posed from its joints' world matrices, its posed bounds culled — and
/// uploads the palettes into the buffer kept from the last.
fn pose_and_upload(config: &Config) -> Outcome {
    let Some(gpu) = fanalor_render::GpuContext::headless(1, 1) else {
        return Outcome::Skipped("no GPU adapter".to_owned());
    };
    let (device, queue) = (gpu.device(), gpu.queue());
    let layouts = SurfaceLayouts::new(device, queue);
    let mut meshes = Meshes::new();
    let path = AssetPath::new("models/crowd.glb#Mesh0/Primitive0").expect("a valid path");
    if let Err(e) = meshes.insert_file(&path, body()) {
        return Outcome::Skipped(format!("the body will not draw: {e}"));
    }
    let world = crowd(&MeshPath::File(path));
    let view = View3D::perspective(Affine3A::IDENTITY, 1.0, 16.0 / 9.0, 0.1, Some(100.0));
    let mut list = DrawList3D::default();
    let mut palettes = JointPalettes3D::new("bench joint palettes");
    let stats = measure(
        config,
        1,
        iter(|| {
            list.rebuild(&world, &view, &mut meshes, None, None);
            palettes.upload(device, queue, &layouts.skin, &list.skins);
            queue.submit([]);
            // Lets the device free the writes' staging, as a frame's
            // submission would.
            let _ = gpu.poll(fanalor_render::wgpu::PollType::Poll);
            list.skins.len()
        }),
    );
    if list.skins.len() != CHARACTERS {
        // The posing broke, not the machine: a failure `--compare` reports.
        return Outcome::Failed(format!(
            "{} of {CHARACTERS} characters were posed",
            list.skins.len()
        ));
    }
    stats.into()
}
