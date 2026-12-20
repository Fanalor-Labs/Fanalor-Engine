//! The 0.5 dogfood script on a 3D project, through the bridge: the editor
//! started on no scene opens an empty one in the 3D view; on a scene, a
//! glTF model is placed, moved, played over and stopped, and both edits
//! undone; a 3D entity holding a model is cut into a prefab, instanced back
//! beside itself, saved and opened again with nothing lost or doubled.
//!
//! Launches the editor, so it needs a display and a GPU adapter; ignored by
//! default. Under Xvfb with a software Vulkan driver:
//!
//!   xvfb-run -a cargo test -p fanalor-editor --test place3d -- --ignored

mod common;

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use common::{call, launch, launch_on, launch_with, project_with, wait_for, WAIT};
use fanalor_bridge::{BridgeClient, Command, DragPoint};
use fanalor_testkit::Scratch;
use serde_json::Value;

/// A cart: a root with a body under it and a wheel under that.
const YARD: &str = r#"(version: 2, entities: [
(id: "019fe500-0000-7000-8000-000000000162", components: {"Name": "Cart", "Transform3D": (translation:(1.0,0.0,-2.0),rotation:(0.0,0.0,0.0,1.0),scale:(1.0,1.0,1.0))}),
(id: "019fe500-0000-7000-8000-000000000163", components: {"Name": "Body", "Parent": "019fe500-0000-7000-8000-000000000162", "Transform3D": (translation:(0.0,0.5,0.0),rotation:(0.0,0.0,0.0,1.0),scale:(2.0,0.5,1.0)), "MeshInstance3D": (mesh:"builtin:cube",color:(0.8,0.3,0.1,1.0))}),
(id: "019fe500-0000-7000-8000-000000000164", components: {"Name": "Wheel", "Parent": "019fe500-0000-7000-8000-000000000163", "Transform3D": (translation:(0.8,-0.5,0.5),rotation:(0.0,0.0,0.0,1.0),scale:(0.3,0.3,0.3)), "MeshInstance3D": (mesh:"builtin:sphere",color:(0.1,0.1,0.1,1.0))})
])"#;

/// What the yard holds before anything is placed.
const CART: usize = 3;

/// A 3D project — `editor.ron` says so — holding the engine's two-quad
/// glTF model, and no 2D demo's checker texture.
fn project(name: &str) -> (Scratch, PathBuf) {
    let (dir, assets) = project_with(name, YARD);
    let model = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/models/pair.gltf");
    std::fs::create_dir_all(assets.join("models")).expect("models");
    std::fs::copy(model, assets.join("models/pair.gltf")).expect("the model");
    std::fs::write(dir.join("editor.ron"), "(version: 1, default_view: D3)").expect("settings");
    (dir, assets)
}

fn status(client: &mut BridgeClient) -> Value {
    call(client, Command::Status)
}

fn entities(client: &mut BridgeClient) -> usize {
    status(client)["entities"].as_u64().expect("a count") as usize
}

fn instantiate(client: &mut BridgeClient, path: &str, at: [f32; 3], parent: Option<&str>) -> Value {
    call(
        client,
        Command::Instantiate {
            path: path.to_owned(),
            at: Some(DragPoint::D3(at)),
            parent: parent.map(str::to_owned),
        },
    )
}

/// The Transform3D `entity` has now, as the bridge writes it.
fn transform_of(client: &mut BridgeClient, entity: &str) -> String {
    let read = call(client, Command::Read);
    read["entities"]
        .as_array()
        .expect("entities")
        .iter()
        .find(|e| e["id"] == entity)
        .and_then(|e| e["components"]["Transform3D"].as_str())
        .unwrap_or_else(|| panic!("{entity} has a Transform3D: {read}"))
        .to_owned()
}

/// Asks for the status until `until` holds, or `WAIT` passes.
fn status_until(client: &mut BridgeClient, until: impl Fn(&Value) -> bool) -> Value {
    let start = Instant::now();
    loop {
        let status = status(client);
        if until(&status) || start.elapsed() > WAIT {
            return status;
        }
        std::thread::sleep(Duration::from_millis(200));
    }
}

#[test]
#[ignore = "launches the editor: needs a display and a GPU adapter"]
fn a_3d_project_started_on_no_scene_opens_an_empty_one_in_3d() {
    let (_project, assets) = project("place3d-empty");
    let (editor, mut client) = launch_on(&assets, None);
    let status = status_until(&mut client, |s| s["view"] == "3D");
    assert_eq!(status["view"], "3D", "{status}");
    assert_eq!(status["scene"], Value::Null, "{status}");
    assert_eq!(
        status["entities"],
        0,
        "no 2D demo in a project without its texture: {status}\n{}",
        editor.log()
    );
}

/// A game's project opened with `--game` and no scene — as Fanalor Hub
/// opens every project — whose assets hold the checker the engine's demo
/// names, as every game `new-game` makes does: an empty scene, not the
/// demo's three sprites (stage 186).
#[test]
#[ignore = "launches the editor: needs a display and a GPU adapter"]
fn a_game_opened_with_no_scene_shows_no_demo_though_it_has_the_checker() {
    let (project, assets) = project("place3d-game-no-demo");
    let checker = "sprites/checker.png";
    let engine = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
    std::fs::create_dir_all(assets.join("sprites")).expect("sprites");
    std::fs::copy(engine.join(checker), assets.join(checker)).expect("the checker");
    let manifest = project.join("game.build.ron");
    std::fs::write(
        &manifest,
        r#"(version: 1, name: "Demo Test", assets: "assets")"#,
    )
    .expect("the manifest");
    let manifest = manifest.to_string_lossy().into_owned();
    let filter = std::env::var("RUST_LOG").unwrap_or_else(|_| "info".to_owned());
    let (editor, mut client) = launch_with(&assets, &["--game", &manifest], &filter);
    let status = status_until(&mut client, |s| !s["view"].is_null());
    assert_eq!(status["scene"], Value::Null, "{status}");
    assert_eq!(
        status["entities"],
        0,
        "the engine's demo greeted a game: {status}\n{}",
        editor.log()
    );
}

#[test]
#[ignore = "launches the editor: needs a display and a GPU adapter"]
fn a_model_placed_moved_played_and_undone_then_cut_into_a_prefab() {
    let (_project, assets) = project("place3d");
    let (editor, mut client) = launch(&assets);
    wait_for(&mut client, "Cart");
    assert_eq!(status(&mut client)["view"], "3D");
    call(
        &mut client,
        Command::ViewCamera3D {
            position: Some([6.0, 4.0, 6.0]),
            target: Some([0.0, 0.0, 0.0]),
            projection: None,
        },
    );
    call(
        &mut client,
        Command::Snap {
            enabled: Some(false),
            step: None,
            angle: None,
            scale: None,
            align: None,
        },
    );

    // Placed, as the asset browser's drop places it.
    let placed = instantiate(&mut client, "models/pair.gltf", [3.0, 0.0, 0.0], None);
    let model = placed["root"].as_str().expect("its root").to_owned();
    let parts = placed["entities"].as_u64().expect("a count") as usize;
    assert!(parts > 1, "a root and its meshes: {placed}");
    assert_eq!(entities(&mut client), CART + parts);
    assert_eq!(status(&mut client)["selection"][0], model.as_str());

    // Moved along X with the gizmo.
    call(
        &mut client,
        Command::Drag {
            entity: model.clone(),
            tool: "move".to_owned(),
            from: [3.0, 0.0, 0.0].into(),
            to: [4.0, 0.7, 0.3].into(),
            axis: Some("x".to_owned()),
            space: Some("global".to_owned()),
        },
    );
    let moved = transform_of(&mut client, &model);
    assert!(moved.contains("translation:(4.0,0.0,0.0)"), "{moved}");

    // Played over, and stopped: the authored scene comes back as it was.
    call(&mut client, Command::Play);
    let playing = status_until(&mut client, |s| s["play"] == "Playing");
    assert_eq!(playing["play"], "Playing", "{playing}");
    call(&mut client, Command::Stop);
    let stopped = status_until(&mut client, |s| s["play"] == "Editing");
    assert_eq!(stopped["play"], "Editing", "{stopped}");
    assert_eq!(transform_of(&mut client, &model), moved);

    // Undone: the move, then the placing.
    call(&mut client, Command::Undo);
    let back = transform_of(&mut client, &model);
    assert!(back.contains("translation:(3.0,0.0,0.0)"), "{back}");
    call(&mut client, Command::Undo);
    let undone = status(&mut client);
    assert_eq!(undone["entities"], CART, "{undone}");
    assert_eq!(undone["undo"], Value::Null, "{undone}");
    assert_eq!(undone["unsaved_changes"], false, "{undone}");

    // The model put on the cart, and the cart cut into a prefab: the file
    // holds the model as an instance of its own file, and the cart becomes
    // an instance of the new one.
    instantiate(
        &mut client,
        "models/pair.gltf",
        [0.0, 1.5, 0.0],
        Some("Cart"),
    );
    let made = call(
        &mut client,
        Command::PrefabCreate {
            entity: "Cart".to_owned(),
        },
    );
    assert_eq!(made["prefab"], "Cart.prefab.ron", "{made}");
    let text = std::fs::read_to_string(assets.join("Cart.prefab.ron")).expect("written");
    assert!(
        text.contains(r#"source:Path("models/pair.gltf")"#),
        "{text}"
    );
    let one = CART + parts;
    assert_eq!(entities(&mut client), one);

    // Instanced back beside itself, saved, and opened again: two carts,
    // each with one model — a sync of the cut one does not give it a
    // second copy of the model it holds.
    let again = instantiate(&mut client, "Cart.prefab.ron", [4.0, 0.0, 0.0], None);
    assert_eq!(again["entities"], one, "{again}");
    assert_eq!(entities(&mut client), 2 * one);
    call(&mut client, Command::Save { path: None });
    call(
        &mut client,
        Command::Open {
            path: "scenes/box.ron".to_owned(),
            discard_changes: false,
        },
    );
    let reopened = status_until(&mut client, |s| s["entities"].as_u64() > Some(0));
    assert_eq!(
        reopened["entities"],
        2 * one,
        "{reopened}; the editor logged:\n{}",
        editor.log()
    );
    assert!(
        !editor
            .log()
            .contains("names a record its prefab no longer has"),
        "{}",
        editor.log()
    );
}
