//! Stage 174: a node named for collision is its entity's name less the
//! suffix, and a clip finds it — and what is under it — by that name.

use fanalor_ecs::World;
use fanalor_render::glam::Vec3;
use fanalor_testkit::gltf::{primitive, GltfBuilder};
use fanalor_testkit::{scratch_root, Scratch};

use super::super::super::{advance, AnimationClips, AnimationPlayer};
use super::path;
use crate::format::ComponentRegistry;
use crate::prefab::{self, Prefabs};
use crate::{Name, Transform3D};

const LIFT: &str = "models/lift.gltf";

/// `Lift-col`, a platform drawn and collided by its triangles, holding
/// `Rail`; `Rise` moves the lift up 2 m and the rail 1 m along x over a
/// second.
fn write(root: &Scratch, import: Option<&str>) {
    let mut b = GltfBuilder::new();
    let positions = b.add_positions(&[[0.0; 3], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]]);
    let indices = b.add_indices(&[0, 1, 2]);
    let mesh = b.add_mesh(
        "Deck",
        &[primitive(&[("POSITION", positions)], Some(indices), None)],
    );
    b.add_node_json(format!(
        r#"{{"name":"Lift-col","mesh":{mesh},"children":[1]}}"#
    ));
    b.add_node_json(r#"{"name":"Rail"}"#);
    let times = b.add_scalars(&[0.0, 1.0]);
    let rise = b.add_vec3(&[[0.0; 3], [0.0, 2.0, 0.0]]);
    let slide = b.add_vec3(&[[0.0; 3], [1.0, 0.0, 0.0]]);
    b.add_animation_json(format!(
        r#"{{"name":"Rise","samplers":[
            {{"input":{times},"output":{rise}}},{{"input":{times},"output":{slide}}}],
          "channels":[
            {{"sampler":0,"target":{{"node":0,"path":"translation"}}}},
            {{"sampler":1,"target":{{"node":1,"path":"translation"}}}}]}}"#
    ));
    std::fs::create_dir_all(root.join("models")).expect("the folder");
    std::fs::write(root.join(LIFT), b.to_gltf()).expect("written");
    if let Some(import) = import {
        std::fs::write(root.join(format!("{LIFT}.import.ron")), import).expect("written");
    }
}

/// The lift placed and played for a second: each named entity's
/// translation.
fn played(root: &Scratch, names: [&str; 2]) -> [Vec3; 2] {
    let mut prefabs = Prefabs::new(root.to_path_buf());
    let handle = prefabs.load(&path(LIFT));
    let mut world = World::new();
    let spawned = prefab::spawn(
        &mut world,
        &ComponentRegistry::with_defaults(),
        prefabs.get(handle),
        Transform3D::default(),
    )
    .expect("spawns");
    let model = spawned.root().expect("one root");
    world.get_mut::<AnimationPlayer>(model).expect("p").playing = true;
    let mut clips = AnimationClips::new(root.to_path_buf());
    advance(&mut world, &mut clips, 1.0);
    names.map(|name| {
        let entity = world
            .query::<Name>()
            .find(|(_, n)| n.as_str() == name)
            .map(|(e, _)| e)
            .unwrap_or_else(|| panic!("no {name}"));
        world.get::<Transform3D>(entity).expect("t").translation
    })
}

#[test]
fn a_clip_moves_a_col_node_named_without_its_suffix_and_its_child() {
    let root = scratch_root();
    write(&root, None);
    let mut clips = AnimationClips::new(root.to_path_buf());
    let rise = clips.load(&path(&format!("{LIFT}#Animation/Rise")));
    let targets: Vec<&str> = clips
        .get(rise)
        .tracks
        .iter()
        .map(|t| t.target.as_str())
        .collect();
    assert_eq!(targets, ["Import/Lift", "Import/Lift/Rail"]);

    let [lift, rail] = played(&root, ["Lift", "Rail"]);
    assert!((lift - Vec3::new(0.0, 2.0, 0.0)).length() < 1e-5, "{lift}");
    assert!((rail - Vec3::new(1.0, 0.0, 0.0)).length() < 1e-5, "{rail}");
}

#[test]
fn with_names_not_read_a_clip_moves_the_node_by_its_files_name() {
    let root = scratch_root();
    write(&root, Some("(collision_names: false)"));
    let [lift, rail] = played(&root, ["Lift-col", "Rail"]);
    assert!((lift - Vec3::new(0.0, 2.0, 0.0)).length() < 1e-5, "{lift}");
    assert!((rail - Vec3::new(1.0, 0.0, 0.0)).length() < 1e-5, "{rail}");
}
