//! An instance kept in step with its file: what a sync changes, what it
//! keeps, and what an instance saved before parts becomes.

use fanalor_render::glam::Vec2;

use super::*;
use crate::format::{to_scene_file, SceneFile};
use crate::hierarchy::{children_of, set_parent};
use crate::name::Name;
use crate::prefab::spawn;
use crate::prefab::{sync_source, Prefabs};
use crate::{PointLight2D, Sprite2D, Transform2D};
use fanalor_assets::AssetPath;

fn registry() -> ComponentRegistry {
    ComponentRegistry::with_defaults()
}

fn source() -> AssetPath {
    AssetPath::new("coin.ron").expect("valid")
}

fn named(world: &mut World, name: &str, at: Vec2) -> Entity {
    let entity = world.spawn();
    world.insert(entity, SceneId::new());
    world.insert(entity, Name::new(name));
    world.insert(entity, Transform2D::from_translation(at));
    entity
}

/// The authoring world of a coin: a red root with a light, and a glow
/// under it.
struct Authoring {
    world: World,
    coin: Entity,
    glow: Entity,
}

fn authoring() -> Authoring {
    let mut world = World::new();
    let coin = named(&mut world, "coin", Vec2::ZERO);
    world.insert(coin, Sprite2D::new([1.0, 0.0, 0.0, 1.0]));
    world.insert(coin, PointLight2D::default());
    let glow = named(&mut world, "glow", Vec2::new(0.0, 0.2));
    world.insert(glow, Sprite2D::default().with_sort_order(1));
    set_parent(&mut world, glow, coin).expect("a plain reparent");
    Authoring { world, coin, glow }
}

/// The prefab `world` saves as, read back through pretty-printed text as a
/// file on disk would be — so its values are not in a world's own spelling.
fn prefab_of(world: &World) -> Prefab {
    let file = to_scene_file(world, &registry()).expect("saves");
    let text = ron::ser::to_string_pretty(&file, fanalor_assets::pretty_ron()).expect("writes");
    let file: SceneFile = ron::from_str(&text).expect("reads");
    Prefab::new(file)
        .expect("this build's version")
        .with_source(source())
}

fn instance(world: &mut World, prefab: &Prefab, at: Vec2) -> Entity {
    spawn(
        world,
        &registry(),
        prefab,
        Transform2D::from_translation(at),
    )
    .expect("spawns")
    .root()
    .expect("one root")
}

fn child_named(world: &World, parent: Entity, name: &str) -> Option<Entity> {
    children_of(world, parent)
        .into_iter()
        .find(|&c| world.get::<Name>(c).is_some_and(|n| n.as_str() == name))
}

mod edits;
mod joints;
mod kept;
