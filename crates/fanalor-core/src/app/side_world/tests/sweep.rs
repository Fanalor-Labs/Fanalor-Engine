//! A side world let go whole: its entities when dropped, the models only
//! it named before the next frame draws — and not one it still names when
//! the scene changes.

use std::cell::Cell;
use std::rc::Rc;

use fanalor_assets::{AssetPath, Meshes};
use fanalor_ecs::World;
use fanalor_scene::{Camera3D, Name};

use super::helpers::{courtyard, ready, target};
use super::SIZE;
use crate::app::headless::Headless;
use crate::app::side_world::SideWorldSource;
use crate::app::App;

/// The courtyard's player prefab, and the model it names.
fn player() -> (SideWorldSource, AssetPath) {
    let prefab = AssetPath::new("prefabs/player.prefab.ron").expect("valid");
    let model = AssetPath::new("models/character.gltf").expect("valid");
    (SideWorldSource::Prefab(prefab), model)
}

#[test]
fn fifty_side_worlds_made_and_dropped_leave_the_app_as_it_was() {
    let mut session = Headless::new(App::default().with_asset_root(courtyard()));
    let kept = session.world_mut().spawn();
    session.world_mut().insert(kept, Name("Kept".into()));
    if ready(session.screenshot(16, 16)).is_none() {
        return;
    }
    let mut app = session.into_app();
    let (player, character) = player();
    let entities = app.world.entity_count();
    // The built-in meshes: what is stored with no model loaded.
    let meshes = |app: &mut App| app.world3d.meshes.get_or_insert_with(Meshes::new).len();
    let before = meshes(&mut app);
    let output = target(&app, 16);
    let mut kept_stores = None;
    for round in 0..50 {
        let side = app.open_side_world(&player).expect("opens");
        assert!(app.draw_side_world(side, &output), "round {round} drawn");
        assert!(
            app.world3d.has_model(&character),
            "round {round}: the model it names loaded"
        );
        assert!(
            meshes(&mut app) > before,
            "round {round}: its meshes stored"
        );
        assert!(app.drop_side_world(side), "round {round} open");
        assert!(!app.drop_side_world(side), "round {round}: once only");
        assert!(!app.draw_side_world(side, &output), "round {round}: gone");
        // Let go before that draw drew nothing: the next frame's sweep.
        assert!(!app.world3d.has_model(&character), "round {round}: let go");
        assert_eq!(meshes(&mut app), before, "round {round}: its meshes out");
        // Images and the model's materials stay, as a scene change keeps
        // them, keyed by path: none more after the first round.
        let stores = (
            app.textures.as_ref().map(|t| t.len()),
            app.materials.as_ref().map(|m| m.len()),
        );
        assert_eq!(*kept_stores.get_or_insert(stores), stores, "round {round}");
    }
    assert_eq!(app.side_worlds.len(), 0);
    assert_eq!(app.world.entity_count(), entities);
    assert!(app.world.is_alive(kept));
    assert_eq!(app.world3d.models().map_or(0, |m| m.len()), 0);
}

#[test]
fn a_dropped_side_worlds_models_go_at_the_next_frame_not_before() {
    let mut session = Headless::new(App::default().with_asset_root(courtyard()));
    let (player, character) = player();
    let side = session.open_side_world(&player).expect("opens");
    let Some(drawn) = ready(session.side_world_screenshot(side, SIZE, SIZE)) else {
        return;
    };
    assert!(drawn.is_some(), "open, so drawn");
    assert!(session.app().world3d.has_model(&character), "loaded");
    // Dropped as a UI frame drops it: the entities now, the model kept
    // for a side world opened before the next frame to name.
    assert!(session.drop_side_world(side));
    assert_eq!(session.app().side_worlds.len(), 0);
    assert!(
        session.app().world3d.has_model(&character),
        "kept until the frame"
    );
    let again = session.open_side_world(&player).expect("opens");
    ready(session.screenshot(16, 16)).expect("the device made");
    assert!(
        session.app().world3d.has_model(&character),
        "named again before the frame: kept"
    );
    assert!(session.drop_side_world(again));
    ready(session.screenshot(16, 16)).expect("the device made");
    assert!(
        !session.app().world3d.has_model(&character),
        "named by none at the frame: let go"
    );
}

#[test]
fn a_scene_change_keeps_a_model_an_open_side_world_names() {
    let change = Rc::new(Cell::new(false));
    let asked = change.clone();
    let main = AssetPath::new("scenes/main.ron").expect("valid");
    let app = App::default()
        .with_asset_root(courtyard())
        .with_update(move |tick| {
            if asked.replace(false) {
                tick.load_scene(&main);
            }
        });
    let mut session = Headless::new(app);
    // A camera, so the frame draws in 3D and its models load.
    let world: &mut World = session.world_mut();
    let camera = world.spawn();
    world.insert(camera, Camera3D::default());
    let (player, character) = player();
    let side = session.open_side_world(&player).expect("opens");
    let Some(drawn) = ready(session.side_world_screenshot(side, SIZE, SIZE)) else {
        return;
    };
    assert!(drawn.is_some(), "open, so drawn");
    assert!(session.app().world3d.has_model(&character), "loaded");
    change.set(true);
    session.step(1, 1.0 / 60.0);
    assert!(!change.get(), "the tick asked for the change");
    assert!(
        !session.app().world.is_alive(camera),
        "the scene changed: the old one swept"
    );
    assert!(
        session.app().world3d.has_model(&character),
        "the side world still names it"
    );
    ready(session.screenshot(16, 16)).expect("the device made");
    assert!(
        session.app().world3d.has_model(&character),
        "and drawn after"
    );
}
