//! What the shipped scene collides by: the level by its own node names
//! (stage 174), and colliders the scene places only on what moves, stands
//! or is taken — the crates, the door, Mira, the gems.

use std::collections::BTreeMap;

use fanalor_assets::AssetPath;
use fanalor_core::{App, Headless};
use fanalor_ecs::{Entity, World};
use fanalor_scene::hierarchy::parent_of;
use fanalor_scene::{Collider3D, ColliderShape3D, MeshInstance3D, Name};

use crate::{assets, layout, level, scene, tower};

fn name(world: &World, entity: Entity) -> String {
    world
        .get::<Name>(entity)
        .map_or_else(|| "?".to_owned(), |n| n.as_str().to_owned())
}

/// The topmost entity above `entity`, itself included.
fn top(world: &World, mut entity: Entity) -> Entity {
    while let Some(parent) = parent_of(world, entity) {
        entity = parent;
    }
    entity
}

#[test]
fn acceptance_3_the_scene_places_no_level_collider_the_level_s_names_do() {
    // The game's components registered, as the game loads the scene.
    let app = App::default()
        .with_asset_root(assets())
        .with_game(courtyard::Courtyard::default());
    let session = Headless::open(app, &AssetPath::new(scene::SCENE).expect("valid"))
        .expect("the scene loads");
    let world = session.world();

    // Each collider by the topmost entity it is under, and its shape. The
    // level's instance root is named after its file.
    let is_level = |owner: &str| owner.eq_ignore_ascii_case("level");
    let mut by_top: BTreeMap<String, Vec<(String, &'static str)>> = BTreeMap::new();
    for (entity, collider) in world.query::<Collider3D>() {
        let owner = name(world, top(world, entity));
        by_top
            .entry(owner)
            .or_default()
            .push((name(world, entity), collider.shape.kind()));
    }
    let placed: Vec<&String> = by_top
        .keys()
        .filter(|owner| {
            !(is_level(owner)
                || owner.starts_with("Crate ")
                || ["Door", "Mira"].contains(&owner.as_str())
                || owner.starts_with("Gem "))
        })
        .collect();
    assert_eq!(placed.len(), 0, "hand-placed level colliders: {placed:?}");

    // The level's: a box per solid and flight, the ground's two triangle
    // meshes, the basin's hull — and none of them drawn but the ground.
    let level = by_top
        .iter()
        .find_map(|(owner, colliders)| is_level(owner).then_some(colliders))
        .expect("the level collides");
    let count = |kind: &str| level.iter().filter(|(_, k)| *k == kind).count();
    let boxes = level::solids().len() + tower::flights().len();
    assert_eq!(count("Box"), boxes, "{level:?}");
    assert_eq!(count("Mesh"), 3, "{level:?}");
    assert_eq!(level.len(), boxes + 3);
    for (entity, collider) in world.query::<Collider3D>() {
        let drawn = world.get::<MeshInstance3D>(entity).is_some();
        let ground = matches!(collider.shape, ColliderShape3D::Mesh { convex: false, .. });
        if is_level(&name(world, top(world, entity))) {
            assert_eq!(drawn, ground, "{}", name(world, entity));
        }
    }
    assert!(
        level.iter().any(|(n, _)| n == "Fountain_01") && level.iter().any(|(n, _)| n == "Paving"),
        "named without their suffix and prefix: {level:?}"
    );
    assert_eq!(layout::FLIGHTS, tower::flights().len());
}
