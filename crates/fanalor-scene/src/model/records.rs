//! A model's outline as the scene file its instances are spawned from.

use std::collections::HashSet;

use fanalor_assets::fanalor_gltf::{Outline, Skin};
use fanalor_assets::{AnimationLabel, AssetPath, ModelImport};
use fanalor_ecs::World;
use fanalor_render::glam::Vec3;

use super::node_names::NodeNames;
use super::record_path::{child_id, import_id, root_id, sibling_segments};
use crate::format::{ComponentRegistry, SceneError, SceneFile};
use crate::{AnimationPlayer, Parent, SceneId, Transform3D};

mod node;

pub use node::colliders_from_names;
use node::Build;

/// What the record holding the import scale is called.
pub const IMPORT_NAME: &str = "Import";

/// The prefab file a model is: one record per node, under one root.
///
/// - **The root** is the model itself, named after the file (`crate` for
///   `models/crate.glb`), at the identity — its transform is an instance's
///   placement, which a sync never touches, so nothing the file says is
///   put there. A model with animations gives it an `AnimationPlayer` of
///   the first, not playing (Godot's imported `AnimationPlayer`): ticking
///   `playing`, or a game's `play`, plays it, and the timeline shows it.
/// - **The import record** (`Import`, [`super::record_path::import_id`])
///   is the root's one child and every top node's parent, scaled by the
///   import scale — Godot's import root. The scale lives on no node of the
///   file, so an instance overriding a top node's transform still takes a
///   new scale, and one overriding the import record's keeps its own.
/// - **A node** is a record with its `Name`, its `Transform3D` (the file's
///   TRS), its `MeshInstance3D` for its mesh's first primitive, its light
///   and its camera ([`super::parts`]; their ranges and planes, in metres,
///   scaled by the import scale too). Each further primitive is a child
///   record at the identity carrying only its `MeshInstance3D`.
/// - **A node named for collision** (stage 174,
///   [`super::collision_name`]) — `Wall-col`, `UBX_Wall_01` — is named
///   without its suffix or prefix, keeps its path's id, and collides as its
///   name says: `-col` and `-convcol` beside its `MeshInstance3D`, the
///   others with none (never drawn); a `UBX_`, `USP_` or `UCP_` node a
///   shape fitted to its mesh's declared bounds. The import settings'
///   `colliders` apply to every other node.
/// - **A skinned node**'s primitives each carry a [`Skin3D`](crate::Skin3D)
///   of `skins` — the file's, read with its buffers — whose root is the
///   model's root and whose joints are their nodes' paths from it, as a
///   clip names them (`Import/Hip/Knee`): each instance binds its own
///   joints. A joint a path cannot reach (a sibling of the same name) is
///   written by its name alone, held with the mesh, warned once.
/// - **A mesh instance** names its primitive's sub-asset path
///   (`models/crate.glb#Mesh0/Primitive0`) and its material's
///   (`#Material1`) — or the import settings' material for that name.
/// - **Every record's id** is its node's path ([`super::record_path`]).
///   Two records with one id — a hash collision, which the paths' rules
///   leave no other way to — refuse the file, rather than spawn one part
///   for two nodes.
///
/// Every value is written as its component writes it, through
/// `registry`, so a sync compares the file with an instance exactly.
pub fn scene_file(
    model: &AssetPath,
    outline: &Outline,
    skins: &[Skin],
    import: &ModelImport,
    registry: &ComponentRegistry,
) -> Result<SceneFile, SceneError> {
    let (file, warnings) = scene_file_and_warnings(model, outline, skins, import, registry)?;
    for warning in warnings {
        log::warn!("{warning}");
    }
    Ok(file)
}

/// [`scene_file`], and what it would warn about instead of warning: each
/// line once for the whole model.
pub(crate) fn scene_file_and_warnings(
    model: &AssetPath,
    outline: &Outline,
    skins: &[Skin],
    import: &ModelImport,
    registry: &ComponentRegistry,
) -> Result<(SceneFile, Vec<String>), SceneError> {
    let skinned = outline.nodes.iter().any(|n| n.skin.is_some());
    let mut build = Build {
        model,
        outline,
        skins,
        joint_paths: if skinned {
            crate::keyframes::import::node_paths(outline, import.collision_names)
        } else {
            Vec::new()
        },
        names: NodeNames::of(outline, import.collision_names),
        import,
        world: World::new(),
        made: Vec::new(),
        ids: HashSet::new(),
        no_range: 0,
        cameras_fixed: 0,
        joints_unnamed: 0,
        skins_unread: 0,
        named_without_mesh: 0,
        capsules_lying: 0,
        unbounded: 0,
        thickened: 0,
    };
    let root = build.spawn(root_id(), model_name(model), Transform3D::default())?;
    if !outline.animations.is_empty() {
        let mut player = AnimationPlayer::new(AnimationLabel::of(model, 0, &outline.animations));
        player.playing = false;
        build.world.insert(root, player);
    }
    let scaled = build.spawn(
        import_id(),
        IMPORT_NAME.to_owned(),
        Transform3D {
            scale: Vec3::splat(import.scale),
            ..Transform3D::default()
        },
    )?;
    build.world.insert(scaled, Parent::new(root_id()));

    // Each node once, however a broken file lists it: the parser refuses a
    // node tree that is not a forest, and this guards the walk anyway.
    let mut placed = vec![false; outline.nodes.len()];
    let tops: Vec<usize> = outline
        .roots
        .iter()
        .copied()
        .filter(|&n| n < outline.nodes.len())
        .collect();
    // (node, its id, its parent's id, its depth under the root): ids built a
    // segment at a time. A top node is two down: the root, the import.
    let mut stack: Vec<(usize, SceneId, SceneId, u32)> = Vec::new();
    push_children(&mut stack, outline, &tops, import_id(), 2);
    while let Some((index, id, parent, depth)) = stack.pop() {
        if std::mem::replace(&mut placed[index], true) {
            continue;
        }
        let node = &outline.nodes[index];
        build.node(index, id, parent, depth)?;
        let children: Vec<usize> = node
            .children
            .iter()
            .copied()
            .filter(|&c| c < outline.nodes.len())
            .collect();
        push_children(&mut stack, outline, &children, id, depth + 1);
    }

    let mut entities = Vec::with_capacity(build.made.len());
    for &entity in &build.made {
        let record = crate::format::record::record_entity(&build.world, registry, entity)
            .expect("every entity made here carries a SceneId");
        entities.push(record?);
    }
    let file = SceneFile {
        version: crate::format::save::VERSION,
        entities,
    };
    Ok((file, build.warnings()))
}

/// Pushes `children` of the record `parent` onto `stack`, last first so
/// they pop in the file's order, each with its id and `depth`.
fn push_children(
    stack: &mut Vec<(usize, SceneId, SceneId, u32)>,
    outline: &Outline,
    children: &[usize],
    parent: SceneId,
    depth: u32,
) {
    let segments = sibling_segments(children.iter().map(|&c| outline.nodes[c].name.as_deref()));
    for (&child, segment) in children.iter().zip(segments).rev() {
        stack.push((child, child_id(parent, &segment), parent, depth));
    }
}

/// The model's root entity's name: the file's, without folder or extension.
pub fn model_name(model: &AssetPath) -> String {
    let file = model.as_str().rsplit('/').next().unwrap_or(model.as_str());
    file.rsplit_once('.')
        .map_or(file, |(stem, _)| stem)
        .to_owned()
}
