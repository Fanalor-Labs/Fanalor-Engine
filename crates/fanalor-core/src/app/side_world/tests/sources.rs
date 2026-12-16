//! What a side world opens from: a scene read, a prefab, a model; and a
//! file that will not read.

use fanalor_assets::AssetPath;
use fanalor_ecs::World;
use fanalor_scene::{MeshInstance3D, Name};

use super::helpers::{courtyard, named};
use crate::app::headless::Headless;
use crate::app::side_world::{SideWorldError, SideWorldId, SideWorldSource};
use crate::app::App;

/// The side world `id`'s world.
fn world(app: &App, id: SideWorldId) -> &World {
    &app.side_worlds.get(id).expect("open").world
}

#[test]
fn every_source_opens_and_one_that_will_not_read_says_why() {
    let session = Headless::new(App::default().with_asset_root(courtyard()));
    let file = super::helpers::loaded(&session, |world: &mut World| {
        let thing = world.spawn();
        world.insert(thing, Name("Read thing".into()));
    });
    let mut app = session.into_app();
    let path = |p: &str| AssetPath::new(p).expect("valid");

    let read = app
        .open_side_world(&SideWorldSource::Loaded(file))
        .expect("a scene read opens");
    assert_eq!(named(world(&app, read), "Read thing").len(), 1);

    let player = app
        .open_side_world(&SideWorldSource::Prefab(path("prefabs/player.prefab.ron")))
        .expect("a prefab opens");
    assert!(
        world(&app, player).entity_count() > 1,
        "the player and its parts"
    );

    let model = app
        .open_side_world(&SideWorldSource::Prefab(path("models/character.gltf")))
        .expect("a model opens as its prefab");
    let meshes = world(&app, model)
        .components::<MeshInstance3D>()
        .map_or(0, |c| c.len());
    assert!(meshes > 0, "the model's meshes: {meshes}");

    let missing = path("prefabs/nowhere.prefab.ron");
    match app.open_side_world(&SideWorldSource::Prefab(missing.clone())) {
        Err(SideWorldError::Unreadable(said)) => assert_eq!(said, missing),
        other => panic!("a missing prefab: {other:?}"),
    }
    assert_eq!(app.side_worlds.len(), 3, "the three that opened");
    assert_ne!(read, player);
    assert_ne!(player, model);
}
